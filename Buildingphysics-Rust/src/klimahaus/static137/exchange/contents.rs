//! Validate the two observed ProCasaClima 1.3.7 data packages before the
//! general workbook reader collects cells in a map. An ambiguous reference
//! must never silently select the first or the last of two different values.
use super::*;
use roxmltree::{Document, Node};
use std::io::{Cursor, Read};

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

fn document(xml: &str) -> Result<Document<'_>> {
    Ok(Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            nodes_limit: 500_000,
            ..Default::default()
        },
    )?)
}

fn elements<'a, 'b>(n: Node<'a, 'b>) -> impl Iterator<Item = Node<'a, 'b>> {
    n.children().filter(Node::is_element)
}

fn worksheet(root: Node<'_, '_>, page: &str) -> Result<()> {
    ensure!(root.has_tag_name((MAIN, "worksheet")), "XLSX · {page}");
    let mut data = None;
    for node in root.descendants().filter(Node::is_element) {
        let parent = |tag| node.parent().is_some_and(|p| p.has_tag_name((MAIN, tag)));
        let allowed = match node.tag_name().name() {
            "sheetData" => parent("worksheet") && data.replace(node).is_none(),
            "row" => parent("sheetData"),
            "c" => parent("row"),
            "v" => parent("c"),
            "worksheet" => node == root,
            "dimension" | "sheetViews" | "sheetFormatPr" | "pageMargins" | "sheetView"
            | "selection" | "pane" | "cols" | "col" => true,
            _ => false,
        };
        ensure!(
            allowed && node.tag_name().namespace() == Some(MAIN),
            "XLSX · {page} · {} · {}",
            node.parent()
                .and_then(|p| p.attribute("r"))
                .unwrap_or_default(),
            node.tag_name().name()
        );
    }
    let mut last = 0;
    for row in elements(data.context("XLSX · sheetData")?) {
        let r = row.attribute("r").context("XLSX · row")?;
        let n = r.parse::<u32>()?;
        ensure!(
            row.has_tag_name("row") && n > last && n <= 1_048_576 && !r.starts_with(['0', '+']),
            "XLSX · {page} · Zeile prüfen / Verificare riga · {r}"
        );
        last = n;
        let mut seen = BTreeSet::new();
        for cell in elements(row) {
            let at = cell.attribute("r").context("XLSX · c")?;
            let col = at.strip_suffix(r).unwrap_or_default();
            ensure!(
                cell.has_tag_name("c")
                    && (1..=3).contains(&col.len())
                    && col.bytes().all(|b| b.is_ascii_uppercase())
                    && (col.len() < 3 || col <= "XFD")
                    && seen.insert(col),
                "XLSX · {page}!{at} · Zelladresse prüfen / Verificare indirizzo"
            );
            let mut values = elements(cell);
            let Some(v) = values.next() else { continue };
            ensure!(
                v.has_tag_name("v")
                    && elements(v).next().is_none()
                    && values.next().is_none()
                    && v.children().count() <= 1,
                "XLSX · {page}!{at} · Mehrdeutiger Wert / Valore ambiguo"
            );
            let value = v.text().unwrap_or_default();
            let valid = match cell.attribute("t").unwrap_or("n") {
                "b" => matches!(value, "0" | "1" | "false" | "true"),
                "n" => value.parse::<f64>().is_ok_and(f64::is_finite),
                "s" => value.parse::<u32>().is_ok(),
                "str" | "e" => true,
                _ => false,
            };
            ensure!(
                valid,
                "XLSX · {page}!{at} · Zelltyp prüfen / Verificare tipo di dato"
            );
        }
    }
    Ok(())
}

fn relationships(
    root: Node<'_, '_>,
    book: bool,
    sheets: usize,
) -> Result<BTreeMap<String, String>> {
    ensure!(
        root.has_tag_name((PACKAGE, "Relationships")),
        "XLSX · .rels"
    );
    let mut expected = BTreeMap::new();
    if book {
        for (target, kind) in [
            ("styles.xml", "styles"),
            ("theme/theme1.xml", "theme"),
            ("sharedStrings.xml", "sharedStrings"),
        ] {
            expected.insert(target.to_owned(), format!("{OFFICE}/{kind}"));
        }
        for i in 1..=sheets {
            expected.insert(
                format!("worksheets/sheet{i}.xml"),
                format!("{OFFICE}/worksheet"),
            );
        }
    } else {
        expected.insert(
            "docProps/core.xml".to_owned(),
            format!("{PACKAGE}/metadata/core-properties"),
        );
        expected.insert(
            "docProps/app.xml".to_owned(),
            format!("{OFFICE}/extended-properties"),
        );
        expected.insert(
            "xl/workbook.xml".to_owned(),
            format!("{OFFICE}/officeDocument"),
        );
    }
    let mut targets = BTreeMap::new();
    for rel in elements(root) {
        let id = rel.attribute("Id").context("XLSX · Id")?;
        let path = rel.attribute("Target").context("XLSX · Target")?;
        let kind = rel.attribute("Type").context("XLSX · Type")?;
        ensure!(
            rel.has_tag_name((PACKAGE, "Relationship"))
                && elements(rel).next().is_none()
                && rel.attribute("TargetMode").is_none_or(|v| v == "Internal")
                && expected.remove(path).as_deref() == Some(kind)
                && !id.is_empty()
                && targets.insert(id.to_owned(), path.to_owned()).is_none(),
            "XLSX · Verknüpfung prüfen / Verificare collegamento · {id}"
        );
    }
    ensure!(expected.is_empty(), "XLSX · .rels");
    targets.retain(|_, path| path.starts_with("worksheets/"));
    Ok(targets)
}

fn sheets(
    root: Node<'_, '_>,
    mut targets: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    ensure!(root.has_tag_name((MAIN, "workbook")), "XLSX · workbook");
    let mut pages = BTreeMap::new();
    let mut ids = BTreeSet::new();
    for node in root.descendants().filter(Node::is_element) {
        match node.tag_name().name() {
            "sheet" => {
                let name = node.attribute("name").context("XLSX · name")?;
                let sheet = node
                    .attribute("sheetId")
                    .context("XLSX · sheetId")?
                    .parse::<u32>()?;
                let id = node.attribute((OFFICE, "id")).context("XLSX · r:id")?;
                let path = targets
                    .remove(id)
                    .context("XLSX · Tabellenblatt / Foglio")?;
                ensure!(
                    node.has_tag_name((MAIN, "sheet"))
                        && node.parent().is_some_and(
                            |p| p.has_tag_name((MAIN, "sheets")) && p.parent() == Some(root)
                        )
                        && node.attributes().filter(|a| a.name() == "id").count() == 1
                        && sheet > 0
                        && ids.insert(sheet)
                        && pages
                            .insert(format!("xl/{path}"), name.to_owned())
                            .is_none(),
                    "XLSX · {name}"
                );
            }
            "definedName" | "externalReference" | "oleObject" => {
                bail!("XLSX · {}", node.tag_name().name())
            }
            _ => {}
        }
    }
    ensure!(
        targets.is_empty(),
        "XLSX · Unvollständige Datei / File incompleto"
    );
    Ok(pages)
}

pub(super) fn check(raw: &[u8]) -> Result<()> {
    let mut zip = zip::ZipArchive::new(Cursor::new(raw))?;
    let count = match zip.len() {
        25 => 16,
        26 => 17,
        _ => bail!("XLSX · Unerwarteter Inhalt / Contenuto inatteso"),
    };
    let mut read = |name: &str| -> Result<String> {
        let part = zip
            .by_name(name)
            .with_context(|| format!("XLSX · {name}"))?;
        let limit = if name.starts_with("xl/worksheets/") || name == "xl/sharedStrings.xml" {
            16 * 1024 * 1024
        } else {
            2 * 1024 * 1024
        };
        ensure!(part.size() <= limit, "XLSX · {name}");
        let mut xml = String::new();
        part.take(limit + 1).read_to_string(&mut xml)?;
        ensure!(xml.len() as u64 <= limit, "XLSX · {name}");
        Ok(xml)
    };
    for name in [
        "[Content_Types].xml",
        "xl/theme/theme1.xml",
        "xl/styles.xml",
        "xl/sharedStrings.xml",
        "docProps/core.xml",
        "docProps/app.xml",
    ] {
        let xml = read(name)?;
        let doc = document(&xml)?;
        if name == "xl/sharedStrings.xml" {
            ensure!(
                doc.root_element().has_tag_name((MAIN, "sst")),
                "XLSX · {name}"
            );
            for entry in elements(doc.root_element()) {
                let mut values = elements(entry);
                ensure!(
                    entry.has_tag_name((MAIN, "si"))
                        && values.next().is_some_and(|t| t.has_tag_name((MAIN, "t"))
                            && elements(t).next().is_none()
                            && t.children().count() <= 1)
                        && values.next().is_none(),
                    "XLSX · {name}"
                );
            }
        }
    }
    let links = |xml: &str, book| relationships(document(xml)?.root_element(), book, count);
    links(&read("_rels/.rels")?, false)?;
    let targets = links(&read("xl/_rels/workbook.xml.rels")?, true)?;
    let manifest = read("xl/workbook.xml")?;
    let pages = sheets(document(&manifest)?.root_element(), targets)?;
    for (name, page) in pages {
        let xml = read(&name)?;
        worksheet(document(&xml)?.root_element(), &page)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn data(xml: &str) -> Result<()> {
        let s = format!(r#"<worksheet xmlns="{MAIN}"><sheetData>{xml}</sheetData></worksheet>"#);
        worksheet(document(&s)?.root_element(), "Daten")
    }
    #[test]
    fn typed_literal_is_unique_and_belongs_to_its_row() {
        let good = r#"<row r="26"><c r="B26"><v>3.9E-2</v></c><c r="C26" t="b"><v>0</v></c></row>"#;
        assert!(data(good).is_ok());
        assert!(data(&format!("{good}{good}")).is_err());
        for c in [
            r#"<c r="B026"><v>1</v></c>"#,
            r#"<c r="C27"/>"#,
            r#"<c r="B26"/><c r="B26"><v>0.039</v></c>"#,
            r#"<c r="B26"><f>1+1</f><v>2</v></c><c r="B26"><v>0.039</v></c>"#,
            r#"<c r="B26"><v>4</v><v>0.039</v></c>"#,
            r#"<c r="B26"><v>NaN</v></c>"#,
            r#"<c r="B26" t="b"><v>2</v></c>"#,
            r#"<c r="B26" t="b"><v>FALSE</v></c>"#,
            r#"<c r="B26" t="b"><v>1<!--split-->0</v></c>"#,
        ] {
            assert!(data(&format!(r#"<row r="26">{c}</row>"#)).is_err(), "{c}");
        }
    }

    #[test]
    fn a_worksheet_has_one_link_and_one_target() {
        let body = format!(
            r#"<Relationships xmlns="{PACKAGE}">
            <Relationship Id="t" Target="theme/theme1.xml" Type="{OFFICE}/theme"/>
            <Relationship Id="s" Target="styles.xml" Type="{OFFICE}/styles"/>
            <Relationship Id="ss" Target="sharedStrings.xml" Type="{OFFICE}/sharedStrings"/>
            <Relationship Id="one" Target="worksheets/sheet1.xml" Type="{OFFICE}/worksheet"/>
            <Relationship Id="two" Target="worksheets/sheet2.xml" Type="{OFFICE}/worksheet"/>
            </Relationships>"#
        );
        let parse = |s: &str| relationships(document(s).unwrap().root_element(), true, 2);
        assert_eq!(parse(&body).unwrap().len(), 2);
        for flaw in [
            body.replace("two", "one"),
            body.replace("sheet2", "sheet1"),
            body.replace("/worksheet\"", "/styles\""),
            body.replace("Id=\"two\"", "Id=\"two\" TargetMode=\"External\""),
        ] {
            assert!(parse(&flaw).is_err());
        }
    }
}
