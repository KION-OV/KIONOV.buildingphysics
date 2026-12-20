//! Conservative gate for opening a local imported XLSM in desktop Excel.
//! Comparing local package metadata is NOT signature validation. VBA stays
//! disabled and Excel 4 macro sheets and entry points are rejected separately.
use super::*;
use std::io::{Cursor, Read};
use zip::ZipArchive;

const CHECKED_TEMPLATE: &str = "9d36c07ea0d4b921f4ff0dbef768fe9f82933a00fea8390b2c94ec68e9ddf9bc";
type Package<'a> = ZipArchive<Cursor<&'a [u8]>>;

fn members(z: &Package<'_>) -> Result<BTreeSet<String>> {
    let names = z.file_names().map(str::to_owned).collect::<BTreeSet<_>>();
    ensure!(
        names.len() == z.len()
            && names.contains("xl/vbaProjectSignature.bin")
            && names.contains("xl/vbaProjectSignatureAgile.bin")
            && names.contains("xl/vbaProjectSignatureV3.bin"),
        "XLSM · Signaturdaten / Dati della firma"
    );
    for name in &names {
        let lower = name.to_ascii_lowercase();
        ensure!(
            !lower.contains("macrosheet")
                && !lower.contains("dialogsheet")
                && !lower.contains("externallink")
                && !lower.contains("querytables/")
                && !lower.contains("activex/"),
            "XLSM · {name}"
        );
    }
    Ok(names)
}
fn read(z: &mut Package<'_>, name: &str) -> Result<Vec<u8>> {
    let f = z.by_name(name)?;
    const LIMIT: u64 = 32 * 1024 * 1024;
    ensure!(f.size() <= LIMIT, "XLSM · {name}");
    let mut bytes = Vec::new();
    f.take(LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= LIMIT, "XLSM · {name}");
    Ok(bytes)
}
fn enabled(v: Option<&str>) -> bool {
    !matches!(v, None | Some("false" | "0"))
}

fn passive_workbook(xml: &[u8]) -> Result<()> {
    let doc = roxmltree::Document::parse(std::str::from_utf8(xml)?)?;
    let mut seen = BTreeSet::new();
    for x in doc.descendants().filter(|x| x.is_element()) {
        match x.tag_name().name() {
            "externalReferences" | "externalReference" | "ddeLink" | "oleLink" => {
                bail!("XLSM · Verknüpfungen / Collegamenti")
            }
            "definedName" => {
                let name = x.attribute("name").unwrap_or_default();
                let short = name
                    .rsplit('.')
                    .next()
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                ensure!(
                    !matches!(
                        short.as_str(),
                        "auto_open" | "auto_close" | "auto_activate" | "auto_deactivate"
                    ) && !enabled(x.attribute("function"))
                        && !enabled(x.attribute("vbProcedure")),
                    "XLSM · Auto"
                );
                if enabled(x.attribute("xlm")) {
                    // The licensed 1.3.7 file uses three unresolved names.
                    // None may contain an expression or a second definition.
                    ensure!(
                        matches!(name, "_xleta.OR" | "_xleta.ROUNDDOWN" | "_xleta.VALUE")
                            && seen.insert(name)
                            && x.children().count() == 1
                            && x.text() == Some("#NAME?"),
                        "XLSM · XLM"
                    );
                }
            }
            _ => (),
        }
    }
    Ok(())
}
fn passive_connections(xml: &[u8]) -> Result<()> {
    let doc = roxmltree::Document::parse(std::str::from_utf8(xml)?)?;
    for c in doc
        .descendants()
        .filter(|x| x.is_element() && x.tag_name().name() == "connection")
    {
        ensure!(
            !enabled(c.attribute("refreshOnLoad")) && c.attribute("interval").unwrap_or("0") == "0",
            "XLSM · Aktualisierung / Aggiornamento"
        );
    }
    Ok(())
}

pub(super) fn check_parts(template: &[u8], import: &[u8]) -> Result<()> {
    let mut source = Package::new(Cursor::new(template))?;
    let mut z = Package::new(Cursor::new(import))?;
    let keys = members(&source)?;
    ensure!(
        keys == members(&z)?,
        "XLSM · Dateibestand / Contenuto del file"
    );
    for key in keys {
        if key.ends_with(".rels")
            || key == "[Content_Types].xml"
            || key == "xl/connections.xml"
            || ["xl/embeddings/", "customUI/", "xl/tables/"]
                .iter()
                .any(|p| key.starts_with(p))
        {
            ensure!(
                read(&mut source, &key)? == read(&mut z, &key)?,
                "XLSM · {key}"
            );
        }
    }
    passive_workbook(&read(&mut z, "xl/workbook.xml")?)?;
    passive_connections(&read(&mut z, "xl/connections.xml")?)
}
pub(super) fn check(template: &[u8], import: &[u8]) -> Result<()> {
    ensure!(
        store::hash(template) == CHECKED_TEMPLATE,
        "Vorlagenstand für Excel gesondert prüfen / Verificare la versione del modello per Excel"
    );
    check_parts(template, import)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_auto_refresh_and_xlm_entry_points() {
        let good =
            r#"<workbook><definedName name="_xleta.OR" xlm="1">#NAME?</definedName></workbook>"#;
        assert!(passive_workbook(good.as_bytes()).is_ok());
        for v in [
            good.replace("#NAME?", "1"),
            good.replace("_xleta.OR", "_xlnm.AuTo_Open"),
            good.replace("xlm=", "function="),
            good.replace("xlm=", "vbProcedure="),
            good.replace("</workbook>", "<externalReferences/></workbook>"),
            good.replace(
                "</workbook>",
                "<definedName xlm='true' name='_xleta.OR'>#NAME?</definedName></workbook>",
            ),
        ] {
            assert!(passive_workbook(v.as_bytes()).is_err());
        }
        assert!(
            passive_connections(b"<connections><connection interval='0'/></connections>").is_ok()
        );
        for attr in [
            "interval='1'",
            "refreshOnLoad='1'",
            "refreshOnLoad='true'",
            "refreshOnLoad='?'",
        ] {
            assert!(
                passive_connections(
                    format!("<connections><connection {attr}/></connections>").as_bytes()
                )
                .is_err()
            );
        }
        assert!(check(&[], &[]).is_err());
    }
}
