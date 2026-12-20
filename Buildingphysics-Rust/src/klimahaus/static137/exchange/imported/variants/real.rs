//! These exercises require user-supplied, saved 1.3.7 example workbooks.
use super::*;
use reconcile::Files;
use std::env::var_os;

fn fixture(letter: &str) -> Result<Files> {
    let path = |role: &str| {
        let key = format!("KIONOV_KH_{role}_{letter}");
        var_os(&key).map(PathBuf::from).context(key)
    };
    Ok(Files {
        original: path("SOURCE")?,
        export: path("EXPORT")?,
        imported: path("RETURNED")?,
    })
}

#[test]
#[ignore = "Two saved 1.3.7 imports of a synthetic project with identical export and different cost results"]
fn distinguishes_two_imports_of_exactly_the_same_export() -> Result<()> {
    let t = Template::load(None)?;
    let mut c = Comparison::read(&t, fixture("A")?, fixture("B")?)?;
    assert_eq!(c.kind, Kind::SameExport);
    assert_eq!(c.a.audit().different, 0);
    assert_eq!(c.b.audit().different, 8);
    assert!(c.a.audit().preview.is_none());
    let trial = c.b.audit().preview.as_ref().context("local preview")?;
    assert!(!trial.written && !trial.approved);
    assert!(trial.blocked.is_empty());
    assert_eq!(trial.changes.len(), 111);
    use roundtrip::preview::Source::{Transfer, XlsxArea, XlsxPublicUse};
    assert_eq!(
        trial
            .stages
            .iter()
            .map(|s| (s.source, s.added))
            .collect::<Vec<_>>(),
        [(Transfer, 109), (XlsxArea, 1), (XlsxPublicUse, 1)]
    );
    for stage in &trial.stages {
        assert_eq!(
            (stage.equal, stage.different, stage.errors, stage.empty),
            (154, 0, 0, 0)
        );
    }
    let declaration = &trial.changes[110];
    assert_eq!(declaration.xlsx.as_deref(), Some("Daten!E42"));
    assert_eq!(declaration.value, Input::Flag(true));
    assert!(reconcile::prepare(&c.b.report).is_err());
    assert_eq!(
        c.b.audit().costs.as_ref().unwrap().missing_after_export,
        109
    );
    assert!(
        matches!(c.cost, Effect::Returns {ref a, ref b} if a.as_ref().unwrap().cents==0 && b.as_ref().unwrap().cents < 0)
    );
    assert_ne!(c.b.audit().original_sha256, c.b.report.import_sha256);
    assert!(c.basis.original_same() && !c.basis.imported_same());
    assert!(c.headline(Lang::De).contains("XLSX"));
    let dest = PathBuf::from(var_os("KIONOV_KH_TEST_DIR").context("KIONOV_KH_TEST_DIR")?)
        .join(format!("Zwei-Importe-{}", store::unique()));
    c.write(&t, &dest, Lang::De)?;
    let json = std::fs::read(dest.join("Rueckimporte.json"))?;
    let data: serde_json::Value = serde_json::from_slice(&json)?;
    assert_eq!(data["kind"], "same_export");
    assert_eq!(data["cost"]["scope"], "returns");
    assert_eq!(data["b"]["costs"]["missing_in_import"], 109);
    assert_eq!(data["a"]["equal"], 154);
    assert_eq!(data["approved"], false);
    for path in [
        "Rueckimporte.pdf",
        "A/Importpruefung.pdf",
        "B/Importpruefung.pdf",
    ] {
        assert!(std::fs::read(dest.join(path))?.starts_with(b"%PDF-"));
    }
    let csv = std::fs::read(dest.join("Rueckimporte.csv"))?;
    assert_eq!(
        csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_reader(&csv[..])
            .records()
            .collect::<std::result::Result<Vec<_>, _>>()?
            .len(),
        154
    );
    assert!(c.write(&t, &dest, Lang::It).is_err());
    assert_eq!(std::fs::read(dest.join("Rueckimporte.json"))?, json);
    // Simulate a stale report without changing any source workbook.
    let report = std::sync::Arc::get_mut(&mut c.b.report).expect("only this test holds the report");
    report.import_sha256 = c.a.report.import_sha256.clone();
    let stale = dest.with_file_name(format!("Stale-{}", store::unique()));
    let failure = c.write(&t, &stale, Lang::De).unwrap_err();
    assert!(format!("{failure:#}").contains("Datei geändert"));
    assert!(!stale.exists());
    Ok(())
}
