mod metadata;
mod structure;
use crate::{
    Fault, Value,
    syntax::{self, Coord, Expr},
    value::Res,
};
use anyhow::{Context, Result, ensure};
use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};
use roxmltree::Document;
use std::{
    collections::{HashMap, HashSet},
    io::{Read, Seek},
    sync::{Arc, OnceLock},
};
pub use structure::{DefinitionSummary, FormulaDifference, FormulaSummary};
use zip::ZipArchive;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    pub sheet: u16,
    pub row: u32,
    pub col: u32,
}
impl Key {
    pub fn address(self) -> String {
        syntax::address(self.row, self.col)
    }
    pub fn at(self, r: u32, c: u32) -> Self {
        Self {
            row: self.row + r,
            col: self.col + c,
            ..self
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Formula {
    pub idx: u32,
    pub dr: i32,
    pub dc: i32,
    pub array: bool,
    pub dynamic: bool,
}
pub(crate) struct Cell {
    pub stored: Value,
    pub formula: Option<Formula>,
}
pub(crate) struct Table {
    pub start: Key,
    pub end: Key,
    pub headings: u32,
    pub totals: u32,
    pub columns: Vec<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    List,
    Dropdown,
    Checkbox,
    Radio,
}
pub(crate) struct Choices {
    pub start: Key,
    pub end: Key,
    pub kind: Control,
    pub list: Option<Expression>,
}
pub(crate) struct Expression {
    source: Arc<str>,
    parsed: OnceLock<Res<Expr>>,
}
impl Expression {
    fn new(s: &str) -> Self {
        Self {
            source: s.into(),
            parsed: OnceLock::new(),
        }
    }
    pub fn tree(&self) -> Res<&Expr> {
        self.parsed
            .get_or_init(|| syntax::parse(&self.source))
            .as_ref()
            .map_err(Clone::clone)
    }
}
#[derive(Default)]
pub struct Book {
    pub(crate) cells: HashMap<Key, Cell>,
    pub(crate) formulas: Vec<Expression>,
    formula_conflicts: HashSet<Key>,
    pub(crate) names: HashMap<(Option<u16>, Arc<str>), Expression>,
    pub(crate) limits: Vec<(u32, u32)>,
    pub(crate) date1904: bool,
    pub(crate) dynamic: HashMap<u16, Vec<Key>>,
    pub(crate) merged: HashMap<u16, Vec<(Key, Key)>>,
    pub(crate) tables: HashMap<String, Table>,
    choices: Vec<Choices>,
    sheets: Vec<String>,
    by_name: HashMap<String, u16>,
    open: HashSet<Key>,
}
const FILE_MAX: usize = 80 * 1024 * 1024;
fn xml<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Result<String> {
    let mut data = String::new();
    let stream = zip.by_name(name)?;
    ensure!(stream.size() <= FILE_MAX as u64, "Oversized Open XML part");
    stream.take(FILE_MAX as u64 + 1).read_to_string(&mut data)?;
    ensure!(data.len() <= FILE_MAX, "Oversized Open XML part");
    Ok(data)
}
fn attr<'a>(e: &'a BytesStart<'_>, name: &[u8]) -> Result<Option<String>> {
    if let Some(a) = e.try_get_attribute(name)? {
        Ok(Some(std::str::from_utf8(&a.value)?.to_owned()))
    } else {
        Ok(None)
    }
}
fn content<'a>(r: &mut Reader<&'a [u8]>, e: &BytesStart<'_>) -> Result<String> {
    let s = r.read_text(e.name())?;
    let raw = s.decode()?;
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    Ok(quick_xml::escape::unescape(&normalized)?.into_owned())
}
fn key(sheet: u16, s: &str) -> Result<Key> {
    let c = Coord::parse(s)
        .filter(|c| c.row > 0 && c.col > 0)
        .context("Invalid cell address")?;
    Ok(Key {
        sheet,
        row: c.row,
        col: c.col,
    })
}
#[derive(Default)]
struct Pending {
    id: Option<Key>,
    typ: String,
    editable: bool,
    raw: Option<String>,
    expr: Option<String>,
    shared: Option<u32>,
    array: Option<String>,
    dynamic: bool,
}
impl Book {
    /// Structural check for a macro-free SpreadsheetML attachment. It cannot
    /// identify the producer of a workbook or validate project certification.
    pub fn check_xlsx<R: Read + Seek>(input: R) -> Result<()> {
        let mut zip = ZipArchive::new(input)?;
        ensure!(zip.len() <= 16_384, "Too many workbook parts");
        let mut parts = HashSet::new();
        let mut total = 0u64;
        for i in 0..zip.len() {
            let part = zip.by_index_raw(i)?;
            total = total.saturating_add(part.size());
            let name = part.name().to_ascii_lowercase();
            ensure!(
                part.enclosed_name().is_some()
                    && !name.ends_with("vbaproject.bin")
                    && !name.contains("/macrosheets/")
                    && parts.insert(name),
                "Invalid XLSX"
            );
        }
        ensure!(total < 768 * 1024 * 1024, "Workbook exceeds size limit");
        let types = xml(&mut zip, "[Content_Types].xml")?;
        let root = Document::parse(&types)?;
        let mut main = false;
        for node in root.descendants().filter(|n| n.is_element()) {
            let kind = node.attribute("ContentType").unwrap_or_default();
            let lower = kind.to_ascii_lowercase();
            ensure!(
                !lower.contains("vba") && !lower.contains("macro"),
                "Invalid XLSX content type"
            );
            if node.attribute("PartName") == Some("/xl/workbook.xml") {
                main = kind
                    == "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";
            }
        }
        ensure!(main, "Missing XLSX workbook");
        let workbook = xml(&mut zip, "xl/workbook.xml")?;
        let sheets = Document::parse(&workbook)?;
        let relxml = xml(&mut zip, "xl/_rels/workbook.xml.rels")?;
        let rel = Document::parse(&relxml)?;
        let mut any = false;
        for sheet in sheets.descendants().filter(|n| n.has_tag_name("sheet")) {
            let id = sheet
                .attributes()
                .find(|a| a.name() == "id")
                .context("Sheet id")?
                .value();
            let binding = rel
                .descendants()
                .find(|n| {
                    n.has_tag_name("Relationship")
                        && n.attribute("Id") == Some(id)
                        && n.attribute("TargetMode") != Some("External")
                })
                .context("Missing worksheet")?;
            let target = binding.attribute("Target").context("Sheet path")?;
            let file = target
                .strip_prefix('/')
                .map(str::to_string)
                .unwrap_or_else(|| format!("xl/{target}"));
            ensure!(
                zip.index_for_name(&file).is_some(),
                "Missing worksheet part"
            );
            any |= binding
                .attribute("Type")
                .is_some_and(|s| s.ends_with("/worksheet"));
        }
        ensure!(any, "Missing XLSX sheet");
        Ok(())
    }
    pub fn open(path: &std::path::Path) -> Result<Self> {
        Self::read(std::io::BufReader::new(std::fs::File::open(path)?))
    }
    pub fn read<R: Read + Seek>(input: R) -> Result<Self> {
        let mut zip = ZipArchive::new(input)?;
        ensure!(zip.len() <= 16_384, "Too many workbook parts");
        let mut total = 0u64;
        for i in 0..zip.len() {
            total = total.saturating_add(zip.by_index_raw(i)?.size());
        }
        ensure!(total < 768 * 1024 * 1024, "Workbook exceeds size limit");
        let mut book = Self::default();
        let dynamic_ids = if zip.index_for_name("xl/metadata.xml").is_some() {
            metadata::dynamic_indices(&xml(&mut zip, "xl/metadata.xml")?)?
        } else {
            HashSet::new()
        };
        let data = xml(&mut zip, "xl/workbook.xml")?;
        let root = Document::parse(&data)?;
        let relxml = xml(&mut zip, "xl/_rels/workbook.xml.rels")?;
        let rel = Document::parse(&relxml)?;
        let targets: HashMap<_, _> = rel
            .descendants()
            .filter(|n| {
                n.has_tag_name("Relationship") && n.attribute("TargetMode") != Some("External")
            })
            .filter_map(|n| Some((n.attribute("Id")?, n.attribute("Target")?)))
            .collect();
        let mut strings = Vec::new();
        if zip.index_for_name("xl/sharedStrings.xml").is_some() {
            let src = xml(&mut zip, "xl/sharedStrings.xml")?;
            let doc = Document::parse(&src)?;
            for item in doc.descendants().filter(|n| n.has_tag_name("si")) {
                let s: String = item
                    .descendants()
                    .filter(|n| n.has_tag_name("t"))
                    .filter_map(|n| n.text())
                    .collect();
                strings.push(Value::from(s));
            }
        }
        let mut inputs = HashSet::new();
        if zip.index_for_name("xl/styles.xml").is_some() {
            let src = xml(&mut zip, "xl/styles.xml")?;
            let doc = Document::parse(&src)?;
            if let Some(xfs) = doc.descendants().find(|n| n.has_tag_name("cellXfs")) {
                for (idx, xf) in xfs.children().filter(|n| n.has_tag_name("xf")).enumerate() {
                    if xf.children().any(|n| {
                        n.has_tag_name("protection")
                            && matches!(n.attribute("locked"), Some("0" | "false"))
                    }) {
                        inputs.insert(idx);
                    }
                }
            }
        }
        book.date1904 = root.descendants().any(|n| {
            n.has_tag_name("workbookPr") && matches!(n.attribute("date1904"), Some("1" | "true"))
        });
        for n in root.descendants().filter(|n| n.has_tag_name("definedName")) {
            if let (Some(name), Some(body)) = (n.attribute("name"), n.text()) {
                if name.starts_with("_xlnm.") || name.starts_with("_xleta.") {
                    continue;
                }
                let local = n.attribute("localSheetId").map(str::parse).transpose()?;
                book.names
                    .insert((local, name.to_uppercase().into()), Expression::new(body));
            }
        }
        for sheet in root.descendants().filter(|n| n.has_tag_name("sheet")) {
            let id = sheet
                .attributes()
                .find(|a| a.name() == "id")
                .context("Missing worksheet relation")?
                .value();
            let name = sheet.attribute("name").context("Missing sheet name")?;
            let t = targets.get(id).context("External or missing sheet")?;
            let path = if t.starts_with('/') {
                t[1..].to_string()
            } else {
                format!("xl/{t}")
            };
            ensure!(
                book.sheets.len() < 1024 && !path.contains(".."),
                "Invalid sheet reference"
            );
            let idx = book.sheets.len() as u16;
            book.sheets.push(name.to_string());
            book.limits.push((1, 1));
            ensure!(
                book.by_name.insert(name.to_uppercase(), idx).is_none(),
                "Duplicate sheet name"
            );
            if path.starts_with("xl/worksheets/") {
                let src = xml(&mut zip, &path)?;
                book.load_sheet(idx, &src, &strings, &inputs, &dynamic_ids)
                    .with_context(|| format!("Reading {name}"))?;
                let rel_path = format!(
                    "xl/worksheets/_rels/{}.rels",
                    path.rsplit('/').next().unwrap()
                );
                if zip.index_for_name(&rel_path).is_some() {
                    let data = xml(&mut zip, &rel_path)?;
                    let rel = Document::parse(&data)?;
                    for link in rel.descendants().filter(|n| {
                        n.attribute("Type")
                            .is_some_and(|s| s.ends_with("/ctrlProp"))
                    }) {
                        let filename = link
                            .attribute("Target")
                            .and_then(|s| s.rsplit('/').next())
                            .context("Control")?;
                        let raw = xml(&mut zip, &format!("xl/ctrlProps/{filename}"))?;
                        let control = Document::parse(&raw)?;
                        let node = control.root_element();
                        let Some(field) = node.attribute("fmlaLink") else {
                            continue;
                        };
                        let Ok(start) = key(idx, field) else { continue };
                        let kind = match node.attribute("objectType") {
                            Some("Drop") => Control::Dropdown,
                            Some("CheckBox") => Control::Checkbox,
                            Some("Radio") => Control::Radio,
                            _ => continue,
                        };
                        let list = node.attribute("fmlaRange").map(Expression::new);
                        book.choices.push(Choices {
                            start,
                            end: start,
                            kind,
                            list,
                        });
                    }
                    for link in rel
                        .descendants()
                        .filter(|n| n.attribute("Type").is_some_and(|s| s.ends_with("/table")))
                    {
                        let target = link.attribute("Target").context("Missing table")?;
                        let filename = target
                            .rsplit('/')
                            .next()
                            .context("Missing table filename")?;
                        let table_src = xml(&mut zip, &format!("xl/tables/{filename}"))?;
                        let table_doc = Document::parse(&table_src)?;
                        let t = table_doc.root_element();
                        let title = t
                            .attribute("displayName")
                            .or_else(|| t.attribute("name"))
                            .context("Missing table name")?;
                        let (a, b) = t
                            .attribute("ref")
                            .and_then(|s| s.split_once(':'))
                            .context("Invalid table reference")?;
                        let start = key(idx, a)?;
                        let end = key(idx, b)?;
                        let headings = t
                            .attribute("headerRowCount")
                            .unwrap_or("1")
                            .parse::<u32>()?;
                        let totals = t
                            .attribute("totalsRowCount")
                            .unwrap_or("0")
                            .parse::<u32>()?;
                        let columns: Vec<_> = t
                            .descendants()
                            .filter(|n| n.has_tag_name("tableColumn"))
                            .filter_map(|n| n.attribute("name").map(str::to_uppercase))
                            .collect();
                        ensure!(
                            start.row <= end.row
                                && start.col <= end.col
                                && headings <= 1
                                && totals <= 1
                                && end.row + 1 - start.row >= headings + totals
                                && columns.len() as u32 == end.col - start.col + 1,
                            "Invalid table"
                        );
                        book.tables.insert(
                            title.to_uppercase(),
                            Table {
                                start,
                                end,
                                headings,
                                totals,
                                columns,
                            },
                        );
                    }
                }
            }
        }
        Ok(book)
    }
    /// A legacy list stores its ranges in an attribute and its expression
    /// directly in formula1. In the Excel 2010 extension the two are child
    /// elements (formula1/f and sqref). Keep the expression attached to the
    /// enclosing validation even when the range follows the formula.
    fn list_validation(
        &mut self,
        r: &mut Reader<&[u8]>,
        tag: &BytesStart<'_>,
        idx: u16,
    ) -> Result<()> {
        let mut ranges = attr(tag, b"sqref")?;
        let inline = ranges.is_some();
        let mut formula = false;
        let mut body = None;
        loop {
            match r.read_event()? {
                Event::Start(ref e) => match e.local_name().as_ref() {
                    b"formula1" if inline => body = Some(content(r, e)?),
                    b"formula1" => formula = true,
                    b"f" if formula => body = Some(content(r, e)?),
                    b"sqref" if !inline => ranges = Some(content(r, e)?),
                    _ => (),
                },
                Event::End(e) if e.name() == tag.name() => break,
                Event::End(e) if e.local_name().as_ref() == b"formula1" => formula = false,
                Event::Eof => anyhow::bail!("Incomplete data validation"),
                _ => (),
            }
        }
        let (Some(ranges), Some(body)) = (ranges, body) else {
            return Ok(());
        };
        for address in ranges.split_whitespace() {
            let (a, b) = address.split_once(':').unwrap_or((address, address));
            if let (Ok(start), Ok(end)) = (key(idx, a), key(idx, b)) {
                self.choices.push(Choices {
                    start,
                    end,
                    kind: Control::List,
                    list: Some(Expression::new(&body)),
                });
            }
        }
        Ok(())
    }
    fn load_sheet(
        &mut self,
        idx: u16,
        src: &str,
        strings: &[Value],
        inputs: &HashSet<usize>,
        dynamic_ids: &HashSet<usize>,
    ) -> Result<()> {
        let mut r = Reader::from_str(src);
        let mut cell = Pending::default();
        let mut shared: HashMap<u32, (Key, u32)> = HashMap::new();
        let mut arrays = Vec::new();
        let mut merges = Vec::new();
        let mut in_sheet = false;
        loop {
            let ev = r.read_event()?;
            let empty = matches!(ev, Event::Empty(_));
            match ev {
                Event::Start(ref e) | Event::Empty(ref e) => {
                    match e.local_name().as_ref() {
                        b"mergeCell" => {
                            let address = attr(e, b"ref")?.context("Missing merged range")?;
                            if let Some((a, b)) = address.split_once(':') {
                                let (start, end) = (key(idx, a)?, key(idx, b)?);
                                ensure!(
                                    start.row <= end.row && start.col <= end.col,
                                    "Invalid merged range"
                                );
                                merges.push((start, end));
                            }
                        }
                        b"dataValidation"
                            if !empty && attr(e, b"type")?.as_deref() == Some("list") =>
                        {
                            self.list_validation(&mut r, e, idx)?;
                        }
                        b"sheetData" => in_sheet = true,
                        b"c" if in_sheet => {
                            cell = Pending::default();
                            for a in e.attributes().with_checks(false) {
                                let a = a?;
                                match a.key.as_ref() {
                                    b"r" => {
                                        cell.id = Some(key(idx, std::str::from_utf8(&a.value)?)?)
                                    }
                                    b"cm" => {
                                        cell.dynamic = dynamic_ids.contains(
                                            &std::str::from_utf8(&a.value)?.parse::<usize>()?,
                                        )
                                    }
                                    b"t" => cell.typ = std::str::from_utf8(&a.value)?.to_owned(),
                                    b"s" => {
                                        cell.editable = inputs.contains(
                                            &std::str::from_utf8(&a.value)?.parse::<usize>()?,
                                        )
                                    }
                                    _ => {}
                                }
                            }
                            if empty && !cell.editable {
                                cell.id = None;
                                continue;
                            }
                        }
                        b"f" if cell.id.is_some() => {
                            let t = attr(e, b"t")?;
                            match t.as_deref() {
                                Some("shared") => {
                                    cell.shared = Some(
                                        attr(e, b"si")?
                                            .context("Missing shared formula key")?
                                            .parse()?,
                                    )
                                }
                                Some("array") => {
                                    cell.array =
                                        Some(attr(e, b"ref")?.context("Missing array range")?)
                                }
                                Some("normal") | None => (),
                                _ => anyhow::bail!("Unsupported formula category"),
                            }
                            cell.expr = Some(if empty {
                                String::new()
                            } else {
                                content(&mut r, e)?
                            });
                        }
                        b"v" if cell.id.is_some() => {
                            cell.raw = Some(if empty {
                                String::new()
                            } else {
                                content(&mut r, e)?
                            })
                        }
                        b"t" if cell.id.is_some() && cell.typ == "inlineStr" && !empty => {
                            cell.raw
                                .get_or_insert_with(String::new)
                                .push_str(&content(&mut r, e)?);
                        }
                        _ => (),
                    }
                    if !empty || e.local_name().as_ref() != b"c" {
                        continue;
                    }
                }
                Event::End(e) if e.local_name().as_ref() == b"sheetData" => {
                    in_sheet = false;
                    continue;
                }
                Event::End(e) if e.local_name().as_ref() == b"c" && in_sheet => (),
                Event::Eof => break,
                _ => continue,
            }
            let Some(k) = cell.id.take() else { continue };
            let lim = &mut self.limits[idx as usize];
            lim.0 = lim.0.max(k.row);
            lim.1 = lim.1.max(k.col);
            let formula = if let Some(source) = cell.expr.take() {
                let array = cell.array.is_some();
                if let Some(region) = cell.array.take() {
                    if let Some((_, end)) = region.split_once(':') {
                        arrays.push((k, key(idx, end)?));
                    }
                }
                let (base, id) = if source.is_empty() && cell.shared.is_some() {
                    let si = cell.shared.context("Empty formula")?;
                    *shared.get(&si).context("Unknown shared formula")?
                } else {
                    let id = self.formulas.len() as u32;
                    ensure!(id < 1_000_000, "Too many expressions");
                    self.formulas.push(Expression::new(&source));
                    if let Some(si) = cell.shared {
                        shared.insert(si, (k, id));
                    }
                    (k, id)
                };
                let dynamic = array && cell.dynamic;
                if dynamic {
                    self.dynamic.entry(idx).or_default().push(k);
                }
                Some(Formula {
                    dynamic,
                    idx: id,
                    dr: k.row as i32 - base.row as i32,
                    dc: k.col as i32 - base.col as i32,
                    array,
                })
            } else {
                None
            };
            if cell.editable && formula.is_none() {
                self.open.insert(k);
            }
            let stored = match (cell.typ.as_str(), cell.raw.take()) {
                (_, None) => Value::Empty,
                ("str" | "inlineStr", Some(s)) => Value::from(s),
                (_, Some(s)) if s.is_empty() => Value::Empty,
                ("s", Some(s)) => strings
                    .get(s.parse::<usize>()?)
                    .context("Invalid string identifier")?
                    .clone(),
                ("b", Some(s)) => Value::from(s == "1" || s == "true"),
                ("e", Some(s)) => Value::from(Fault::from_str(&s)),
                ("n" | "", Some(s)) => Value::from(s.parse::<f64>()?),
                _ => Value::Error(Fault::Unsupported("cell type".into())),
            };
            if formula.is_some() || !stored.is_empty() {
                ensure!(self.cells.len() < 4_000_000, "Too many cells");
                if let Some(previous) = self.cells.insert(k, Cell { stored, formula })
                    && (previous.formula.is_some() || formula.is_some())
                {
                    self.formula_conflicts.insert(k);
                }
            }
        }
        // Excel retains the anchor's value, even if a style marks every
        // cell inside the merge as unlocked. Never offer the shadows for input.
        if self.dynamic.contains_key(&idx) && !merges.is_empty() {
            self.merged.insert(idx, merges.clone());
        }
        let mut covered = 0u64;
        for (start, end) in merges {
            covered = covered.saturating_add(
                u64::from(end.row - start.row + 1) * u64::from(end.col - start.col + 1),
            );
            ensure!(covered <= 8_000_000, "Merged area limit");
            for row in start.row..=end.row {
                for col in start.col..=end.col {
                    let id = Key {
                        sheet: idx,
                        row,
                        col,
                    };
                    if id != start {
                        self.open.remove(&id);
                    }
                }
            }
        }
        let mut total = 0u64;
        for (start, end) in arrays {
            let mut f = self.cells[&start].formula.context("Invalid array")?;
            ensure!(
                start.row <= end.row && start.col <= end.col,
                "Invalid array bounds"
            );
            total += (end.row - start.row + 1) as u64 * (end.col - start.col + 1) as u64;
            ensure!(total < 2_000_000, "Array size limit");
            for row in start.row..=end.row {
                for col in start.col..=end.col {
                    let id = Key {
                        sheet: idx,
                        row,
                        col,
                    };
                    if id != start
                        && self
                            .cells
                            .get(&id)
                            .and_then(|c| c.formula)
                            .is_some_and(|existing| {
                                !self.formulas[existing.idx as usize].source.is_empty()
                            })
                    {
                        self.formula_conflicts.insert(id);
                    }
                    f.dr = (row - start.row) as i32;
                    f.dc = (col - start.col) as i32;
                    self.open.remove(&id);
                    self.cells
                        .entry(id)
                        .or_insert(Cell {
                            stored: Value::Empty,
                            formula: None,
                        })
                        .formula = Some(f);
                }
            }
        }
        Ok(())
    }
    pub fn sheet_id(&self, name: &str) -> Option<u16> {
        self.by_name.get(&name.to_uppercase()).copied()
    }
    /// Whether this workbook counts serial dates from 1904-01-01.
    pub fn uses_1904_calendar(&self) -> bool {
        self.date1904
    }
    pub fn sheets(&self) -> &[String] {
        &self.sheets
    }
    pub fn key(&self, name: &str, coord: &str) -> Result<Key> {
        key(
            self.sheet_id(name)
                .with_context(|| format!("Unknown worksheet {name}"))?,
            coord,
        )
    }
    pub fn label(&self, k: Key) -> String {
        format!(
            "{}!{}",
            self.sheets
                .get(k.sheet as usize)
                .map(String::as_str)
                .unwrap_or("?"),
            k.address()
        )
    }
    pub fn editable(&self, k: Key) -> bool {
        self.open.contains(&k) && !self.is_formula(k)
    }
    pub(crate) fn controls(&self, k: Key) -> impl Iterator<Item = &Choices> {
        self.choices.iter().rev().filter(move |x| {
            x.start.sheet == k.sheet
                && (x.start.row..=x.end.row).contains(&k.row)
                && (x.start.col..=x.end.col).contains(&k.col)
        })
    }
    pub(crate) fn choices(&self, k: Key) -> Option<&Choices> {
        self.controls(k).next()
    }
    pub fn control(&self, k: Key) -> Option<Control> {
        self.choices(k).map(|x| x.kind)
    }
    pub fn inputs(&self) -> impl Iterator<Item = Key> + '_ {
        self.open.iter().copied()
    }
    /// Identify an exact, ordinary expression for read-only diagnostics.
    /// No template text or cached value is returned to the caller.
    pub fn matches_formula(&self, k: Key, expected: &str) -> bool {
        !self.formula_conflicts.contains(&k)
            && self.cells.get(&k).and_then(|c| c.formula).is_some_and(|f| {
                f.dr == 0
                    && f.dc == 0
                    && !f.array
                    && !f.dynamic
                    && self
                        .formulas
                        .get(f.idx as usize)
                        .is_some_and(|formula| formula.source.as_ref() == expected)
            })
    }
    pub fn is_formula(&self, k: Key) -> bool {
        self.cells.get(&k).is_some_and(|c| c.formula.is_some())
    }
    /// A fixed expression, including a dynamic array's anchor. A result in a
    /// neighboring spill cell is not a second expression.
    pub fn is_expression(&self, k: Key) -> bool {
        self.cells
            .get(&k)
            .and_then(|c| c.formula)
            .is_some_and(|f| !structure::spill(f))
    }
    /// Formula cells with a fixed address. Saved spill members follow the
    /// dynamic anchor and may be absent or have a different size on recalculation.
    pub fn expression_keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.cells
            .iter()
            .filter_map(|(k, c)| c.formula.filter(|f| !structure::spill(*f)).map(|_| *k))
    }
    pub fn formula_keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.cells.iter().filter_map(|(k, c)| c.formula.map(|_| *k))
    }
    pub fn cells(&self) -> impl Iterator<Item = Key> + '_ {
        self.cells.keys().copied()
    }
    /// Stored values are exposed for independent comparison and display only.
    pub fn stored(&self, k: Key) -> Value {
        self.cells
            .get(&k)
            .map(|c| c.stored.clone())
            .unwrap_or_default()
    }
    pub fn calculation(&self) -> crate::Calculation<'_> {
        crate::Calculation::new(self)
    }
}
