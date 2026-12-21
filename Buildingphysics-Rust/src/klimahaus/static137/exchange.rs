//! Read-only audit of a user-supplied ProCasaClima export. The data exchange
//! workbook stores input records, while result comparisons use the XLSM.
use super::*;
pub mod companion;
mod contents;
pub mod imported;
mod layout;
pub mod outgoing;
pub mod proof;
mod records;
pub mod reexport;
pub mod route;
pub use layout::Layout;

pub fn cost_field(key: &str) -> bool {
    layout::economic(key)
}

const VERSION_SHEET: &str = "Export Vers.";
const DATA: &str = "Daten";
const BUILD: &str = "Konstruktionen";
#[derive(Serialize, Deserialize)]
pub struct Audit {
    pub schema: String,
    pub version: String,
    #[serde(default)]
    pub layout: Layout,
    pub project: String,
    pub sha256: String,
    pub fields: usize,
    pub compared: usize,
    pub type_labels: BTreeMap<String, String>,
    pub different: Vec<String>,
    pub unmapped: Vec<String>,
    pub errors: BTreeMap<String, String>,
    pub cells: BTreeMap<String, String>,
}
impl Audit {
    pub fn compatible(&self) -> bool {
        self.compared > 0 && self.different.is_empty()
    }
    pub fn require_match(&self) -> Result<()> {
        ensure!(
            self.compatible(),
            "Exportwerte stimmen nicht überein / Dati esportati diversi · {}",
            self.different
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        );
        Ok(())
    }
}
/// Address pairs, never translated labels. Keep fields omitted by the exchange
/// format explicit, including a type's localized display text and its index.
fn destination(key: &str) -> Option<(&'static str, String)> {
    let (page, addr) = key.rsplit_once('!')?;
    let (col, row) = addr.split_at(addr.find(|c: char| c.is_ascii_digit())?);
    let r = row.parse::<usize>().ok()?;
    let map = |sheet: &'static str, c: &str, n: usize| Some((sheet, format!("{c}{n}")));
    let cols = |sheet: &'static str, src: &str, dst: &str, n: usize| {
        if col.len() != 1 {
            return None;
        }
        let at = src.find(col)?;
        map(sheet, dst.get(at..at + 1)?, n)
    };
    if let Some(layer) = page.parse::<usize>().ok().filter(|x| (1..=30).contains(x)) {
        let t = (layer - 1) * 20;
        return match (col, r) {
            ("AG", 6) => map(BUILD, "C", t + 1),
            ("B", 6) => map(BUILD, "E", t + 1),
            ("AR", 15..=27) => map(BUILD, "O", t + r - 13),
            ("AS", 15..=27) => map(BUILD, "P", t + r - 13),
            (_, 15..=27) => cols(BUILD, "DKLMNOPQRST", "DEFGHIJKLMN", t + r - 13),
            ("S", 35 | 37 | 39 | 41) => map(BUILD, "P", t + 15 + (r - 35) / 2),
            (_, 35 | 37 | 39 | 41) => cols(
                BUILD,
                "EFGHIJKLMNOPQ",
                "CDEFGHIJKLMNO",
                t + 15 + (r - 35) / 2,
            ),
            (_, 43) => cols(BUILD, "EFGHIJKLMNOPQ", "CDEFGHIJKLMNO", t + 19),
            _ => None,
        };
    }
    match (page, col, r) {
        (GENERAL, "E", 13..=51) => map(DATA, "C", r - 11),
        (GENERAL, "C", 12) => map(DATA, "C", 406),
        (GENERAL, "F", 12) => map(DATA, "C", 407),
        (OBJECT, "I", 6..=8) => map(DATA, "C", r + 36),
        (OBJECT, "F", 9..=13) => map(DATA, "C", r + 36),
        (OBJECT, "I", 15..=17) | (OBJECT, "G", 18) => map(DATA, "C", r + 35),
        (OBJECT, "J", 8) => map(DATA, "D", 44),
        (OBJECT, "I", 20) => map(DATA, "C", 54),
        (OBJECT, "F", 21..=23) => map(DATA, "C", r + 34),
        (OBJECT, "G", 21) => map(DATA, "D", 55),
        (OBJECT, "F", 30) => map(DATA, "C", 58),
        (OBJECT, "F", 32 | 33) => map(DATA, "C", r + 27),
        (OBJECT, "F", 35 | 36) => map(DATA, "C", r + 26),
        (OBJECT, _, 39..=50) => cols(DATA, "EFG", "CDE", r + 24),
        (OBJECT, "F", 28) => map(DATA, "C", 405),
        (AIR, "J", 7 | 8) => map(DATA, "C", r + 68),
        (AIR, _, 11..=186) => {
            // Normal groups on either side of three longer heat-pump
            // groups. The output list is contiguous, the input blocks are not.
            let (idx, &start) = services::VENT_ROWS
                .iter()
                .enumerate()
                .rev()
                .find(|(_, b)| **b as usize <= r + 1)?;
            let k = r + 1 - start as usize;
            let unit = match idx {
                0..=2 => 77 + idx * 9,
                3..=5 => 104 + (idx - 3) * 14,
                _ => 146 + (idx - 6) * 9,
            };
            let line = unit + k;
            match (services::thermo(idx), col, k) {
                (_, "E", 0)
                | (_, "D", 1)
                | (_, "G", 2..=6)
                | (false, "G", 7..=8)
                | (true, "G", 11..=13)
                | (true, "I", 7) => map(DATA, "C", line),
                (_, "I", 1) => map(DATA, "E", line),
                (true, "E", 8..=10) => map(DATA, "C", line),
                (true, "G", 8..=10) => map(DATA, "D", line),
                _ => None,
            }
        }
        (OUTSIDE, _, 8..=107) => cols(DATA, "CDEFGHIJKL", "BCDEFGHIJK", r + 201),
        ("boden-terr", _, 8..=38) => cols(DATA, "CDE", "BCD", r + 301),
        (FLOOR, _, 8..=38) => cols(DATA, "CDEF", "BCDE", r + 332),
        ("innen-int", _, 8..=38) => cols(DATA, "CDE", "BCD", r + 363),
        // Nature product values and the actual linked bonus flags. The
        // frame has an extra column, the spacer has no bonus pair.
        (WINDOWS, "AB", 8..=19) => map(WINDOWS, "L", r - 7),
        (WINDOWS, "AC", 8..=19) => map(WINDOWS, "M", r - 7),
        (WINDOWS, "AB", 23..=34) => map(WINDOWS, "N", r - 10),
        (WINDOWS, "AC", 23..=34) => map(WINDOWS, "O", r - 10),
        (WINDOWS, _, 8..=19) => cols(WINDOWS, "DKLNOPQR", "CDEFGHIJ", r - 7),
        (WINDOWS, _, 23..=34) => cols(WINDOWS, "DJLNOPQR", "CDFGHIJK", r - 10),
        (WINDOWS, _, 38..=43) => cols(WINDOWS, "DLNOPQR", "CEFGHIJ", r - 13),
        (WINDOWS, _, 47..=197) => cols(WINDOWS, "ABCDEFGHI", "BCDEFGHIJ", r - 16),
        (DOORS, _, 7..=12) => cols(WINDOWS, "EIKLMNO", "BCEFGHI", r + 359),
        (DOORS, _, 15..=45) => cols(WINDOWS, "BCDEFG", "BCDEFG", r + 357),
        (DOORS, _, 54..=59) => cols(WINDOWS, "EI", "BC", r + 349),
        (DOORS, _, 62..=92) => cols(WINDOWS, "BCDEFG", "BCDEFG", r + 347),
        (SHADE, "AL", 7) => map(WINDOWS, "B", 182),
        (SHADE, _, 12..=162) => cols(WINDOWS, "DEFGJKLMNOPQRS", "BCDEFGHIJKLMNO", r + 171),
        (ground::SHEET, "G", 9 | 10) => map(ground::SHEET, "B", r - 8),
        (BRIDGE, _, 12..=42) => cols(BRIDGE, "CDE", "BCD", r - 11),
        _ => records::record(page, col, r),
    }
}
struct Export {
    book: Book,
    sha256: String,
    version: String,
    project: String,
    layout: Layout,
}
fn open_xlsx(path: &Path) -> Result<Export> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("xlsx")),
        "XLSX"
    );
    let bytes = store::read(path, 64)?;
    contents::check(&bytes)?;
    Book::check_xlsx(std::io::Cursor::new(&bytes))?;
    let sha256 = store::hash(&bytes);
    let book = Book::read(std::io::Cursor::new(bytes))?;
    for name in [
        DATA,
        BUILD,
        WINDOWS,
        HEAT,
        COOL,
        BRIDGE,
        DHW,
        SOLAR,
        LIGHT,
        "Wkw-idrico",
        services::auxiliary::SHEET,
        "BACS",
        ground::SHEET,
        "CO2",
        layout::COSTS,
        VERSION_SHEET,
    ] {
        ensure!(book.sheet_id(name).is_some(), "ProCasaClima · {name}");
    }
    let val = |sheet: &str, addr: &str| -> Result<Value> {
        let k = book.key(sheet, addr)?;
        ensure!(!book.is_formula(k), "XLSX · {sheet}!{addr}");
        Ok(book.stored(k))
    };
    let software = val(VERSION_SHEET, "C1")?.to_string();
    let version = val(VERSION_SHEET, "C2")?.to_string();
    let project = val(DATA, "C2")?.to_string();
    ensure!(
        software.trim() == "ProCasaClima 2022"
            && version.split([':', ' ']).next_back() == Some(VERSION),
        "ProCasaClima 1.3.7 · {version}"
    );
    ensure!(!project.trim().is_empty(), "Projekt / Progetto");
    let layout = Layout::detect(&book, &version)?;
    for key in book.cells() {
        ensure!(!book.is_formula(key), "XLSX · {}", book.label(key));
    }
    Ok(Export {
        book,
        sha256,
        version,
        project,
        layout,
    })
}

// P6 is an editable description of the construction selected in AG6.
// The XLSX contains just the numeric type, shared by those two observations.
fn type_label(
    t: &Template,
    book: &Book,
    eval: &mut Calculation<'_>,
    id: &str,
) -> Result<Option<(String, Value, Value)>> {
    if let Some(part) = id.strip_suffix("!P6")
        && let Some((sheet, addr)) = destination(&format!("{part}!AG6"))
        && sheet == BUILD
    {
        let k = book.key(sheet, &addr)?;
        ensure!(!book.is_formula(k), "XLSX · {sheet}!{addr}");
        if let Value::Number(code) = book.stored(k)
            && code.fract() == 0.
            && (1.0..=50.).contains(&code)
        {
            let text = eval.value(
                t.book
                    .key("Faktoren, Tabellen", &format!("B{}", 29 + code as usize))?,
            );
            ensure!(
                matches!(&text,Value::Text(v) if !v.is_empty()),
                "Bauteiltyp / Tipo di elemento · {code}"
            );
            return Ok(Some((book.label(k), code.into(), text)));
        }
    }
    Ok(None)
}
pub fn inspect(t: &Template, path: &Path, fields: &Fields) -> Result<Audit> {
    inspect_book(t, path, fields).map(|(audit, _)| audit)
}

fn inspect_book(t: &Template, path: &Path, fields: &Fields) -> Result<(Audit, Book)> {
    let Export {
        book,
        sha256,
        version,
        project,
        layout,
    } = open_xlsx(path)?;
    let val = |sheet: &str, addr: &str| -> Result<Value> {
        let k = book.key(sheet, addr)?;
        ensure!(!book.is_formula(k), "XLSX · {sheet}!{addr}");
        Ok(book.stored(k))
    };
    ensure!(
        fields
            .get(&format!("{GENERAL}!E13"))
            .is_some_and(|i| matches!(i,Input::Text(s) if s==&project && !s.trim().is_empty())),
        "Projekt oder Variante des Exports / Progetto o variante dell’esportazione"
    );
    let mut audit = Audit {
        schema: "kionov.klimahaus.xlsx/1".into(),
        layout,
        version,
        project,
        sha256,
        fields: fields.len(),
        compared: 0,
        type_labels: BTreeMap::new(),
        different: vec![],
        unmapped: vec![],
        errors: BTreeMap::new(),
        cells: BTreeMap::new(),
    };
    for k in book.cells() {
        if let Value::Error(e) = book.stored(k) {
            audit.errors.insert(book.label(k), e.to_string());
        }
    }
    let mut labels = t.book.calculation();
    let mut targets = BTreeSet::new();
    for (id, input) in fields {
        let Some((sheet, addr)) = layout.destination(id) else {
            if let Some((addr, _, text)) = type_label(t, &book, &mut labels, id)? {
                if !input.value().same(&text, 0., 0.) {
                    audit.different.push(id.clone());
                }
                audit.type_labels.insert(id.clone(), addr);
                continue;
            }
            audit.unmapped.push(id.clone());
            continue;
        };
        let exported = val(sheet, &addr)?;
        let local = input.value();
        let loc = format!("{sheet}!{addr}");
        ensure!(
            targets.insert(loc.clone()),
            "Doppelte Zuordnung / Duplicato · {loc}"
        );
        if !(local.same(&exported, 1e-8, 1e-10) || local.is_empty() && exported.is_empty()) {
            audit.different.push(id.clone());
        }
        audit.cells.insert(id.clone(), loc);
        audit.compared += 1;
    }
    // An identically named variant with extra costs does not match.
    // The Excel export uses A for labels, and B from row 1977 for the
    // separate report. Neither contains project cost inputs.
    for key in book
        .cells()
        .filter(|k| book.sheets()[k.sheet as usize] == layout::COSTS)
    {
        if layout == Layout::Excel
            && !key
                .address()
                .strip_prefix('B')
                .and_then(|n| n.parse::<u32>().ok())
                .is_some_and(|n| (1..=1976).contains(&n))
        {
            continue;
        }
        let label = book.label(key);
        let value = book.stored(key);
        if !targets.contains(&label) && !value.is_empty() && !matches!(value, Value::Error(_)) {
            audit.different.push(format!("+{label}"));
        }
    }
    if layout == Layout::Excel {
        let name = format!("{DATA}!{}", layout::PUBLIC_RECORD);
        if !targets.contains(&name) && !val(DATA, layout::PUBLIC_RECORD)?.is_empty() {
            audit.different.push(format!("+{name}"));
        }
    }
    // Heating can be absent from a draft. Explicit values added on export
    // must not be hidden just because their inputs are not in the draft.
    // Inactive template switches and the default carrier are not additions.
    for address in district::CELLS.into_iter().chain(["L197", "J198"]) {
        let Some((sheet, cell)) = layout.destination(&format!("{HEAT}!{address}")) else {
            continue;
        };
        let name = format!("{sheet}!{cell}");
        if targets.contains(&name) {
            continue;
        }
        let sent = val(sheet, &cell)?;
        let default = t.book.stored(t.book.key(HEAT, address)?);
        if !sent.is_empty() && !sent.same(&default, 1e-8, 1e-10) {
            audit.different.push(format!("+{name}"));
        }
    }
    // The monthly profiles are optional. A recorded zero (closed month)
    // is distinct from a blank, even for an otherwise identical export.
    for index in 0..12 {
        for (src, dest) in [("E", "C"), ("F", "D"), ("G", "E")] {
            let addr = format!("{dest}{}", 63 + index);
            let name = format!("{DATA}!{addr}");
            if targets.contains(&name) {
                continue;
            }
            let key = t.book.key(OBJECT, &format!("{src}{}", 39 + index))?;
            if !t.book.is_formula(key)
                && t.book.stored(key).is_empty()
                && !val(DATA, &addr)?.is_empty()
            {
                audit.different.push(format!("+{name}"));
            }
        }
    }
    // A project with fewer rows must not claim the same envelope as another
    // project merely because their names and all common records match.
    for (sheet, column, begin, end) in [
        (DATA, "D", 209, 308),
        (DATA, "D", 309, 339),
        (DATA, "D", 340, 370),
        (WINDOWS, "C", 31, 181),
        (WINDOWS, "B", 372, 439),
        (BRIDGE, "C", 1, 31),
    ] {
        for n in begin..=end {
            let addr = format!("{column}{n}");
            let key = format!("{sheet}!{addr}");
            if targets.contains(&key) {
                continue;
            }
            let extra = val(sheet, &addr)?;
            if !extra.is_empty()
                && !extra.same(&Value::Number(0.), 0., 0.)
                && !extra.to_string().trim().is_empty()
            {
                audit.different.push(format!("+{key}"));
            }
        }
    }
    Ok((audit, book))
}

pub fn attach(
    s: &mut Study,
    t: &Template,
    incoming: &BTreeMap<String, PathBuf>,
    key: &str,
) -> Result<()> {
    ensure!(matches!(key, "doc-04" | "doc-20"), "XLSX");
    let p = &s.project;
    let mut cases = p.cases.clone();
    for (name, file) in incoming {
        ensure!(
            p.cases.iter().filter(|c| &c.name == name).count() == 1,
            "Variante · {name}"
        );
        let c = cases.iter_mut().find(|c| &c.name == name).unwrap();
        let mut settings = Settings::for_case(p, c);
        let run = plan(t, p, c, &settings)?;
        let report = inspect(t, file, &run.fields)?;
        report.require_match()?;
        let record = review::Record::import(file, &review::scope(p, c, &settings))?;
        ensure!(record.sha256 == report.sha256, "Stand / Revisione · {name}");
        let current = settings.audit.evidence.entry(key.into()).or_default();
        current.retain(|d| d.scope != record.scope);
        current.push(record);
        settings.audit.validate()?;
        c.kh_static = Some(settings);
    }
    s.project.cases = cases;
    Ok(())
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Summary {
    #[serde(default)]
    pub layout: Layout,
    #[serde(default)]
    pub unmapped_costs: usize,
    #[serde(default)]
    pub market_rate_unmapped: bool,
    pub phase: String,
    pub name: String,
    pub sha256: String,
    pub compared: usize,
    pub type_labels: usize,
    pub unmapped: usize,
    pub different: usize,
    pub errors: BTreeMap<String, String>,
    pub issue: Option<String>,
}
impl Summary {
    pub fn warning(&self) -> bool {
        self.different > 0 || !self.errors.is_empty() || self.issue.is_some() || self.unmapped > 0
    }
    pub fn label(&self, l: Lang) -> String {
        let phase = if self.phase == "doc-04" {
            l.t("Antrag", "Domanda")
        } else {
            l.t("Endstand", "Finale")
        };
        format!("{phase}   /   {}", self.name)
    }
    pub fn message(&self, l: Lang) -> String {
        if let Some(msg) = &self.issue {
            return msg.clone();
        }
        let mut msg = format!(
            "{}   /   {} {}   /   {} {}   /   {} {}   /   {} {}",
            self.layout.label(l),
            self.compared,
            l.t("Felder", "campi"),
            self.type_labels,
            l.t("Typnamen über Kennung", "nomi da codice"),
            self.unmapped,
            l.t("ohne Zuordnung", "non associati"),
            self.different,
            l.t("abweichend", "diversi")
        );
        if self.market_rate_unmapped {
            msg.push_str(l.t(
                "   /   Marktzins D22 fehlt im Launcher-Format",
                "   /   Tasso di mercato D22 assente nel formato del launcher",
            ));
        } else if self.unmapped_costs > 0 {
            msg.push_str(&format!(
                "   /   {} {}",
                self.unmapped_costs,
                l.t(
                    "Kostenfelder ohne Zuordnung",
                    "campi di costo non associati"
                )
            ));
        }
        for (addr, v) in self.errors.iter().take(6) {
            msg.push_str(&format!("   /   {addr} {v}"));
        }
        if self.errors.len() > 6 {
            msg.push_str(&format!("   + {}", self.errors.len() - 6));
        }
        msg
    }
}
pub(super) fn summaries(
    t: &Template,
    settings: &Settings,
    fields: &Fields,
    scope: &str,
) -> Vec<Summary> {
    let mut out = vec![];
    for key in ["doc-04", "doc-20"] {
        for record in settings.audit.evidence.get(key).into_iter().flatten() {
            let mut item = Summary {
                layout: Layout::default(),
                unmapped_costs: 0,
                market_rate_unmapped: false,
                phase: key.into(),
                name: record.name.clone(),
                sha256: record.sha256.clone(),
                compared: 0,
                type_labels: 0,
                unmapped: 0,
                different: 0,
                errors: BTreeMap::new(),
                issue: None,
            };
            if record.scope != scope {
                item.issue = Some("Stand geändert / Revisione diversa".into());
            } else {
                match record.file().and_then(|path| inspect(t, &path, fields)) {
                    Ok(v) => {
                        item.layout = v.layout;
                        item.unmapped_costs =
                            v.unmapped.iter().filter(|k| layout::economic(k)).count();
                        item.market_rate_unmapped = v.layout == Layout::Launcher
                            && v.unmapped.iter().any(|k| k == "Daten-Dati!D22");
                        item.compared = v.compared;
                        item.type_labels = v.type_labels.len();
                        item.unmapped = v.unmapped.len();
                        item.different = v.different.len();
                        item.errors = v.errors;
                    }
                    Err(e) => item.issue = Some(e.to_string()),
                }
            }
            out.push(item);
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn construction_helper_has_no_xlsx_destination() {
        for row in 193..=207 {
            for col in ["E", "G", "H", "I", "AM"] {
                let key = format!("Konstruktionen!{col}{row}");
                for layout in [Layout::Excel, Layout::Launcher] {
                    assert!(layout.destination(&key).is_none());
                }
            }
        }
    }

    #[test]
    fn address_ranges_have_defined_limits() {
        for (src, want) in [
            ("Lüftung - ventilazione!G43", "Daten!C103"),
            ("Lüftung - ventilazione!E52", "Daten!C104"),
            ("Lüftung - ventilazione!I53", "Daten!E105"),
            ("Lüftung - ventilazione!I59", "Daten!C111"),
            ("Lüftung - ventilazione!G65", "Daten!C117"),
            ("Lüftung - ventilazione!G101", "Daten!C145"),
            ("Lüftung - ventilazione!E106", "Daten!C146"),
            ("Lüftung - ventilazione!I179", "Daten!E201"),
            ("Lüftung - ventilazione!G186", "Daten!C208"),
            ("2!E37", "Konstruktionen!C36"),
            ("30!S41", "Konstruktionen!P598"),
            ("Fenster-finestre!B47", "Fenster-finestre!C31"),
            ("Fenster-finestre!A47", "Fenster-finestre!B31"),
            ("Türen-porte!G45", "Fenster-finestre!G402"),
            ("2!AR21", "Konstruktionen!O28"),
            ("2!AS21", "Konstruktionen!P28"),
            ("6!AR24", "Konstruktionen!O111"),
            ("30!AS27", "Konstruktionen!P594"),
            ("Fenster-finestre!N8", "Fenster-finestre!F1"),
            ("Fenster-finestre!R19", "Fenster-finestre!J12"),
            ("Fenster-finestre!AB8", "Fenster-finestre!L1"),
            ("Fenster-finestre!AC19", "Fenster-finestre!M12"),
            ("Fenster-finestre!N23", "Fenster-finestre!G13"),
            ("Fenster-finestre!R34", "Fenster-finestre!K24"),
            ("Fenster-finestre!AB23", "Fenster-finestre!N13"),
            ("Fenster-finestre!AC34", "Fenster-finestre!O24"),
            ("Fenster-finestre!N38", "Fenster-finestre!F25"),
            ("Fenster-finestre!R43", "Fenster-finestre!J30"),
            ("Türen-porte!K7", "Fenster-finestre!E366"),
            ("Türen-porte!O12", "Fenster-finestre!I371"),
            ("Türen-porte!E54", "Fenster-finestre!B403"),
            ("Türen-porte!I59", "Fenster-finestre!C408"),
            ("Türen-porte!B62", "Fenster-finestre!B409"),
            ("Türen-porte!G92", "Fenster-finestre!G439"),
            ("Verschattung-ombreggiatura!AL7", "Fenster-finestre!B182"),
            ("Verschattung-ombreggiatura!D12", "Fenster-finestre!B183"),
            ("Verschattung-ombreggiatura!J162", "Fenster-finestre!F333"),
            ("WB-PT!D42", "WB-PT!C31"),
            ("T-diff!E8", "Daten!D340"),
        ] {
            let (page, target) = destination(src).unwrap();
            assert_eq!(format!("{page}!{target}"), want);
        }
        for invalid in [
            "Lüftung - ventilazione!G66",
            "Lüftung - ventilazione!G102",
            "Lüftung - ventilazione!G187",
            "0!E37",
            "31!E37",
            "2!P6",
            "WB-PT!E43",
            "Fenster-finestre!XFD47",
            "Fenster-finestre!AB38",
            "Fenster-finestre!R35",
            "30!AR28",
            "1!AS14",
            "Türen-porte!K13",
            "Türen-porte!E46",
            "Türen-porte!E61",
            "Türen-porte!G93",
        ] {
            assert!(destination(invalid).is_none());
        }
    }
    #[test]
    fn service_layout_has_no_collisions() {
        let mut reverse = BTreeMap::new();
        for sheet in [
            HEAT,
            COOL,
            DHW,
            SOLAR,
            LIGHT,
            services::auxiliary::SHEET,
            "Wkw-idrico",
            "BACS",
            OBJECT,
            AIR,
            SHADE,
            DOORS,
            WINDOWS,
            ground::SHEET,
        ] {
            for col in 'A'..='Z' {
                for r in 1..=201 {
                    let k = format!("{sheet}!{col}{r}");
                    if let Some(pos) = destination(&k) {
                        assert_eq!(reverse.insert(pos, k.clone()), None, "{k}");
                    }
                }
            }
        }
        for (s, k, out) in [
            (HEAT, "J124", "E54"),
            (HEAT, "L60", "C38"),
            (HEAT, "H161", "D75"),
            (HEAT, "J177", "C91"),
            (HEAT, "J198", "C99"),
            (DHW, "H45", "C22"),
            (DHW, "J46", "E23"),
            (DHW, "L54", "D26"),
            (DHW, "J65", "C37"),
            (COOL, "K28", "D16"),
            (COOL, "L6", "C1"),
            (COOL, "J96", "C51"),
            (COOL, "H70", "C38"),
            (SOLAR, "G16", "C11"),
            (LIGHT, "I12", "C4"),
            ("BACS", "V51", "C29"),
            (services::auxiliary::SHEET, "J44", "F33"),
            (services::auxiliary::SHEET, "E85", "C64"),
            (services::auxiliary::SHEET, "J101", "F74"),
            ("Wkw-idrico", "B16", "C3"),
            ("Wkw-idrico", "I48", "C28"),
            ("Wkw-idrico", "C61", "C38"),
        ] {
            assert_eq!(reverse.get(&(s, out.to_owned())), Some(&format!("{s}!{k}")));
        }
        for (s, k) in [
            (HEAT, "I124"),
            (HEAT, "L25"),
            (DHW, "H46"),
            (COOL, "L8"),
            ("BACS", "V44"),
            ("BACS", "V54"),
            ("Wkw-idrico", "G14"),
            (ground::SHEET, "C19"),
        ] {
            assert!(destination(&format!("{s}!{k}")).is_none());
        }
    }
    /// Local interoperability fixture. Only the publicly visible data that
    /// changed in a controlled import is compared, never any workbook code.
    #[test]
    #[ignore = "controlled full cost matrix and its official Launcher XLSX"]
    fn launcher_cost_matrix() -> Result<()> {
        let study = std::env::var("KIONOV_KH_ALL_COSTS")?;
        let source = std::env::var("KIONOV_KH_ALL_XLSX")?;
        let s = crate::study::Study::open(Path::new(&study))?;
        ensure!(
            s.project.sample && s.project.uid == "DEMO-HUELLE-6",
            "Test project"
        );
        let c = s
            .project
            .cases
            .iter()
            .find(|c| c.name == "A")
            .context("A")?;
        let t = Template::load(None)?;
        let mut p = plan(&t, &s.project, c, &Settings::for_case(&s.project, c))?;
        let (audit, export) = inspect_book(&t, Path::new(&source), &p.fields)?;
        assert_eq!(audit.layout, Layout::Launcher);
        assert_eq!(p.fields.keys().filter(|k| cost_field(k)).count(), 1965);
        assert_eq!(audit.cells.keys().filter(|k| cost_field(k)).count(), 1964);
        assert_eq!(
            audit
                .unmapped
                .iter()
                .filter(|k| cost_field(k))
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["Daten-Dati!D22"]
        );
        assert_eq!(audit.errors.len(), 1);
        assert_eq!(audit.errors["Costi-Benefici!B546"], "#N/A");
        // The archived cost matrix predates the signed elevation correction.
        // Its 262 m municipal altitude was also copied to the difference.
        // Never allow this regression in the current production plan.
        let delta = format!("{OBJECT}!G18");
        assert_eq!(p.fields[&delta].number(), Some(0.));
        assert_eq!(audit.cells[&delta], "Daten!C53");
        let historical = export.stored(export.key("Daten", "C53")?);
        assert!(matches!(historical, Value::Number(262.)));
        assert_eq!(audit.different, [delta.clone(), format!("{SOLAR}!J40")]);
        assert!(audit.require_match().is_err());

        // Recreate only that historic input in this disposable test map.
        // All 1,964 transferable cost fields must continue to agree
        // within the normal typed comparison. The solar loss remains visible.
        p.fields.insert(delta, Input::from_value(historical)?);
        let old = inspect(&t, Path::new(&source), &p.fields)?;
        assert_eq!(old.different, [format!("{SOLAR}!J40")]);
        assert!(old.require_match().is_err());
        let omitted = "Investition-Investimento!E7";
        assert!(p.fields.remove(omitted).is_some());
        let altered = inspect(&t, Path::new(&source), &p.fields)?;
        assert!(altered.different.iter().any(|d| d == "+Costi-Benefici!B26"));
        Ok(())
    }
    #[test]
    #[ignore = "controlled XLSX and its independent launcher import"]
    fn launcher_transfer() {
        let (Ok(source), Ok(target), Ok(baseline)) = (
            std::env::var("KIONOV_KH_XLSX_SAMPLE"),
            std::env::var("KIONOV_KH_XLSM_SAMPLE"),
            std::env::var("KIONOV_KH_XLSM_BASELINE"),
        ) else {
            return;
        };
        let t = Template::load(None).unwrap();
        let read = |path: String| {
            Book::read(std::io::Cursor::new(
                store::read(Path::new(&path), 80).unwrap(),
            ))
            .unwrap()
        };
        let before = read(baseline);
        let after = read(target);
        let mut fields = Fields::new();
        for key in t.book.inputs().filter(|k| t.allowed_input(*k)) {
            let label = t.book.label(key);
            if destination(&label).is_none() {
                continue;
            }
            let (sheet, addr) = label.rsplit_once('!').unwrap();
            let v = after.stored(after.key(sheet, addr).unwrap());
            let old = before.stored(before.key(sheet, addr).unwrap());
            if !v.same(&old, 1e-8, 1e-10)
                && !v.is_empty()
                && let Ok(value) = Input::from_value(v)
            {
                fields.insert(label, value);
            }
        }
        let audit = inspect(&t, Path::new(&source), &fields).unwrap();
        let differences: Vec<_> = audit
            .different
            .iter()
            .filter(|x| !x.starts_with('+'))
            .collect();
        eprintln!(
            "{} mapped · {:?} · {} more entries",
            audit.compared,
            differences,
            audit.different.len() - differences.len()
        );
        assert!(audit.compared >= 200);
        assert_eq!(
            audit.cells.get(&format!("{SHADE}!S12")).unwrap(),
            "Fenster-finestre!O183"
        );
        assert_eq!(
            audit.cells.get(&format!("{DOORS}!F62")).unwrap(),
            "Fenster-finestre!F409"
        );
        assert!(!audit.compatible());
        assert!(differences.contains(&&format!("{DHW}!J46")));
    }
}
