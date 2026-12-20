use super::*;
fn source(origin: Provider, name: &str, at: Option<&str>, value: Input) -> Position {
    Position {
        origin,
        xlsm: name.into(),
        xlsx: at.map(str::to_owned),
        value,
        different_from_template: true,
    }
}
fn scan(rows: Vec<(&str, Value)>, sources: &[Position]) -> Result<Inventory> {
    Inventory::scan(
        &["S".into(), "Empty".into()],
        rows.into_iter().map(|(name, v)| ("S", name.into(), v)),
        sources,
    )
}
#[test]
fn count_each_literal_once_and_keep_zero_separate_from_false() -> Result<()> {
    let rows = vec![
        ("S!B1", Value::from(false)),
        ("S!C1", Value::from("0")),
        ("S!D1", Value::from(0.)),
        ("S!E1", Value::from(-0.)),
        ("S!F1", Value::from(1e-12)),
        ("S!G1", Value::Empty),
        ("S!H1", Value::Error(kionov_rechenblatt::Fault::Value)),
        ("S!A1", Value::from(9.)),
    ];
    let sources = [
        source(Provider::Export, "1!AG6", Some("S!A1"), Input::Number(9.)),
        source(
            Provider::Type,
            "1!P6",
            Some("S!A1"),
            Input::Text("Typ".into()),
        ),
        source(Provider::Export, "T!A7", Some("S!E1"), Input::Number(0.)),
        source(Provider::Companion, "T!D7", None, Input::Number(0.)),
        source(Provider::Companion, "T!D8", None, Input::Flag(false)),
        source(Provider::Companion, "T!D9", None, Input::Text("0".into())),
        source(Provider::Companion, "T!D10", None, Input::Blank),
        source(
            Provider::Companion,
            "T!D11",
            None,
            Input::Number(9.00000000001),
        ),
    ];
    let report = scan(rows, &sources)?;
    assert_eq!(
        (report.populated, report.assigned, report.unassigned),
        (7, 2, 5)
    );
    assert_eq!(
        report.by_sheet["S"],
        Sheet {
            assigned: 2,
            numbers: 2,
            flags: 1,
            texts: 1,
            errors: 1
        }
    );
    assert_eq!(report.by_sheet["Empty"], Sheet::default());
    let h = report.supplements;
    assert_eq!(
        h["T!D7"],
        Occurrences {
            assigned: 1,
            unassigned: 1,
            example: None,
            rain_area: false
        }
    );
    assert_eq!(h["T!D8"].example.as_deref(), Some("S!B1"));
    assert_eq!(h["T!D9"].example.as_deref(), Some("S!C1"));
    assert!(!h.contains_key("T!D10"));
    assert_eq!(h["T!D11"], Occurrences::default());
    Ok(())
}
#[test]
fn identical_area_alone_cannot_identify_an_input() -> Result<()> {
    for (field, also, expected) in [
        ("Wkw-idrico!I16", false, true),
        ("Wkw-idrico!I16", true, false),
        ("Other!A1", false, false),
    ] {
        let n = Input::Number(95.3296);
        let mut rows = vec![("Wkw-idrico!E3", n.value())];
        if also {
            rows.push(("S!B2", n.value()))
        }
        let sources = [
            source(Provider::Export, field, Some("Wkw-idrico!E3"), n.clone()),
            source(Provider::Companion, proof::SOLAR_AREA, Some("Solar!C19"), n),
        ];
        let report = scan(rows, &sources)?;
        let item = &report.supplements[proof::SOLAR_AREA];
        assert_eq!(item.rain_area, expected);
        for l in [Lang::De, Lang::It] {
            assert_eq!(item.note(l).contains("Wkw-idrico!I16"), expected);
        }
    }
    Ok(())
}
#[test]
fn reject_duplicate_mismatched_and_ambiguous_mappings() {
    let x = || source(Provider::Export, "T!A2", Some("S!A1"), Input::Flag(false));
    let row = || ("S!A1", Value::from(false));
    assert!(scan(vec![], &[x()]).is_err());
    assert!(scan(vec![("S!A1", 0.0.into())], &[x()]).is_err());
    assert!(scan(vec![row()], &[x(), x()]).is_err());
    assert!(scan(vec![row(), row()], &[]).is_err());
}
#[test]
fn csv_omits_project_literals_and_escapes_sheet_names() -> Result<()> {
    let r = scan(vec![("=Bad!A1", Value::from("private-value"))], &[])?;
    for l in [Lang::De, Lang::It] {
        let text = String::from_utf8(r.csv(l)?)?;
        assert!(text.contains("'=Bad!A1;text;") && !text.contains("private-value"));
    }
    assert!(!serde_json::to_string(&r)?.contains("private-value"));
    Ok(())
}
