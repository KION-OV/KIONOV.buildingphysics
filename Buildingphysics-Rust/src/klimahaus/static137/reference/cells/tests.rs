use super::*;
use kionov_rechenblatt::Fault;
use std::io::{Cursor, Write};
use zip::{ZipWriter, write::SimpleFileOptions};

const MAIN: &str = r#"
<c r="A1"><f>1+1</f><v>2</v></c>
<c r="B1" t="str"><f>""</f><v/></c>
<c r="C1" t="b"><f>1=1</f><v>1</v></c>
<c r="D1" t="e"><f>1/0</f><v>#DIV/0!</v></c>
<c r="E1" t="str"><f>"test"</f><v>test</v></c>
<c r="F1"><f>Aux!A1</f><v>3</v></c>
"#;
const AUX: &str = r#"<c r="A1"><f>1+2</f><v>3</v></c><c r="B1"><f>3+4</f><v>7</v></c>"#;

fn workbook(main: &str, aux: &str, swap: bool) -> Book {
    named_workbook(main, aux, swap, "Aux")
}
fn named_workbook(main: &str, aux: &str, swap: bool, name: &str) -> Book {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let mut put = |name: &str, text: &str| {
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(text.as_bytes()).unwrap();
    };
    if main.contains(r#" cm="1""#) {
        put(
            "xl/metadata.xml",
            r#"<metadata>
          <metadataTypes><metadataType name="XLDAPR"/></metadataTypes>
          <futureMetadata name="XLDAPR"><bk><dynamicArrayProperties fDynamic="1"/></bk></futureMetadata>
          <cellMetadata><bk><rc t="1" v="0"/></bk></cellMetadata>
        </metadata>"#,
        );
    }
    let (a, b) = if swap { (name, "Main") } else { ("Main", name) };
    put(
        "xl/workbook.xml",
        &format!(
            r#"<workbook xmlns:r="urn:id"><sheets><sheet name="{a}" r:id="w1"/><sheet name="{b}" r:id="w2"/></sheets></workbook>"#
        ),
    );
    put(
        "xl/_rels/workbook.xml.rels",
        r#"<Relationships><Relationship Id="w1" Target="worksheets/a.xml"/><Relationship Id="w2" Target="worksheets/b.xml"/></Relationships>"#,
    );
    put(
        "xl/styles.xml",
        "<styleSheet><cellXfs><xf/></cellXfs></styleSheet>",
    );
    for (name, sheet) in [("xl/worksheets/a.xml", a), ("xl/worksheets/b.xml", b)] {
        let body = if sheet == "Main" { main } else { aux };
        put(
            name,
            &format!(r#"<worksheet><sheetData><row r="1">{body}</row></sheetData></worksheet>"#),
        );
    }
    Book::read(archive.finish().unwrap()).unwrap()
}
fn run(main: &str, aux: &str, expected: usize) -> Result<Audit> {
    // Deliberately stale template cache. The reference must match 1+1, never 91.
    let native = workbook(&MAIN.replace("<v>2</v>", "<v>91</v>"), AUX, false);
    let mut e = native.calculation();
    for k in native.formula_keys().filter(|k| k.sheet == 0) {
        e.value(k);
    }
    let values = e.into_results().collect::<Vec<_>>();
    assert_eq!(values.len(), 7);
    let other = workbook(main, aux, true);
    let sheet = Section {
        sheet: "Main".into(),
        formulas: expected,
        numeric: 2,
        unavailable: 1,
        engine_errors: 0,
    };
    audit(&native, &values, &[sheet], &other)
}

#[test]
fn separate_empty_strings_and_worksheet_errors_without_counting_them_as_values() {
    let a = run(MAIN, &AUX.replace("<v>7</v>", "<v>100</v>"), 6).unwrap();
    assert!(a.matches());
    assert_eq!(a.sheets.len(), 2);
    assert_eq!(a.sheets[0].expected, Some(6));
    assert_eq!(a.sheets[1].expected, None);
    let c = &a.total;
    assert_eq!(
        (c.evaluated, c.values(), c.blank, c.same_errors),
        (7, 5, 1, 1)
    );
    assert_eq!((c.numbers, c.booleans, c.texts, c.rounded), (3, 1, 1, 0));
    assert!(run(MAIN, AUX, 7).is_err());
    let json = serde_json::to_string(&a).unwrap();
    assert!(!json.contains("Aux!") && !json.contains("test"));
    assert!(serde_json::from_str::<Audit>(&json).unwrap().matches());
}
#[test]
fn changed_helper_and_sheet_structure_block_a_match() {
    let change = run(MAIN, &AUX.replace("<v>3</v>", "<v>4</v>"), 6).unwrap();
    assert!(!change.matches());
    let x = &change.sheets[1].examples[0];
    assert_eq!(
        (x.address.as_str(), x.reason, x.difference),
        ("A1", Reason::Value, Some(-1.))
    );
    let body = MAIN
        .replace("<f>1+1</f>", "")
        .replace("<v/>", "")
        .replace("t=\"b\"", "t=\"n\"")
        .replace("#DIV/0!", "#N/A");
    let extra = format!(r#"{body}<c r="G1"><f>42</f><v>42</v></c>"#);
    let a = run(&extra, AUX, 6).unwrap();
    assert!(!a.matches());
    assert_eq!(a.total.differences(), 5);
    assert_eq!(a.total.missing_formula, 1);
    assert_eq!(
        (
            a.total.missing_expressions(),
            a.total.additional_expressions()
        ),
        (1, 1)
    );
    assert_eq!((a.total.missing_spill, a.total.additional_spill), (0, 0));
    assert_eq!(a.total.missing_cache, 1);
    assert_eq!(a.total.additional_formula, 1);
    assert_eq!(a.total.changed, 2);
    assert_eq!(a.total.evaluated, 7);
    assert_eq!(
        a.sheets[0]
            .examples
            .iter()
            .map(|f| f.address.as_str())
            .collect::<Vec<_>>(),
        ["A1", "B1", "C1", "D1", "G1"]
    );
}
#[test]
fn dynamic_ranges_compare_output_cells_separately_from_their_formula() -> Result<()> {
    // The same anchor can expand from D1 to D1:F1 or shrink back to D1.
    let short = r#"<c r="A1"><v>1</v></c><c r="B1"><v>2</v></c><c r="C1"><v>3</v></c>
        <c r="D1" cm="1"><f t="array" ref="D1">IF(B1=2,A1:C1,A1)</f><v>1</v></c>"#;
    let long = short.replace(r#"ref="D1""#, r#"ref="D1:F1""#)
        + r#"<c r="E1"><f/><v>2</v></c><c r="F1"><v>3</v></c>"#;
    let local = workbook(short, "", false);
    let compact = workbook(short, "", true);
    let expanded = workbook(&long, "", true);
    let section = |n| {
        [Section {
            sheet: "Main".into(),
            formulas: n,
            numeric: n,
            unavailable: 0,
            engine_errors: 0,
        }]
    };
    let evaluate = |book: &Book| {
        let mut calc = book.calculation();
        assert_eq!(
            calc.value(book.key("Main", "D1").unwrap()),
            Value::Number(1.)
        );
        calc.into_results().collect::<Vec<_>>()
    };
    let three = evaluate(&local);
    assert_eq!(three.len(), 3);
    assert!(audit(&local, &three, &section(3), &expanded)?.matches());
    for proof in [
        audit(&local, &three, &section(3), &compact)?,
        audit(
            &local,
            &three,
            &section(3),
            &SavedResults::capture(&compact)?,
        )?,
    ] {
        let c = &proof.total;
        assert_eq!((c.evaluated, c.differences()), (3, 2));
        assert_eq!(
            (c.missing_formula, c.missing_spill, c.missing_expressions()),
            (2, 2, 0)
        );
        assert!(!proof.matches());
        let items = &proof.sheets[0].examples;
        assert_eq!((&*items[0].address, &*items[1].address), ("E1", "F1"));
        assert!(items.iter().all(|x| x.reason == Reason::MissingSpill));
        let encoded = serde_json::to_string(&proof)?;
        assert_eq!(serde_json::from_str::<Audit>(&encoded)?.total, proof.total);
    }

    let reduced = workbook(&long.replace("<v>2</v>", "<v>0</v>"), "", false);
    let one = evaluate(&reduced);
    assert_eq!(one.len(), 1);
    assert!(audit(&reduced, &one, &section(1), &compact)?.matches());
    let calculated = SavedResults::from_run(&local, three.into_boxed_slice())?;
    for proof in [
        audit(&reduced, &one, &section(1), &expanded)?,
        audit(
            &reduced,
            &one,
            &section(1),
            &SavedResults::capture(&expanded)?,
        )?,
        audit(&reduced, &one, &section(1), &calculated)?,
    ] {
        let c = &proof.total;
        assert_eq!((c.evaluated, c.differences()), (1, 2));
        assert_eq!(
            (
                c.additional_formula,
                c.additional_spill,
                c.additional_expressions()
            ),
            (2, 2, 0)
        );
        assert!(!proof.matches());
        assert!(
            proof.sheets[0]
                .examples
                .iter()
                .all(|x| x.reason == Reason::AdditionalSpill)
        );
    }
    Ok(())
}

#[test]
fn numeric_tolerance_never_converts_types_or_masks_engine_failures() {
    let a = run(&MAIN.replace("<v>2</v>", "<v>2.00000001</v>"), AUX, 6).unwrap();
    assert!(a.matches());
    assert_eq!(a.total.rounded, 1);
    assert!(
        !run(&MAIN.replace("<v>2</v>", "<v>2.000001</v>"), AUX, 6)
            .unwrap()
            .matches()
    );
    assert_eq!(
        classify(&Value::from(false), Some(&Value::Number(0.))),
        State::Problem(Reason::Value)
    );
    let bad = Value::Error(Fault::Budget);
    assert_eq!(classify(&bad, Some(&bad)), State::Problem(Reason::Engine));
}
#[test]
fn report_every_discrepancy_but_bound_samples_in_address_order() {
    let mut body = MAIN.to_owned();
    for col in ('G'..='Z').rev() {
        body.push_str(&format!(r#"<c r="{col}1"><f>1</f><v>1</v></c>"#));
    }
    let a = run(&body, AUX, 6).unwrap();
    assert_eq!(a.total.additional_formula, 20);
    assert_eq!(a.sheets[0].examples.len(), LIMIT);
    assert_eq!(a.sheets[0].examples[0].address, "G1");
    assert_eq!(a.sheets[0].examples[LIMIT - 1].address, "N1");
}

#[test]
fn full_helpers_include_unreferenced_addresses_and_reject_incomplete_runs() {
    let source = named_workbook("", AUX, false, "Report");
    let other = named_workbook("", AUX, true, "Report");
    let mut calc = source.calculation();
    let sections = report::evaluate_sections(&source, &mut calc);
    assert!(sections.is_empty());
    let cells = calc.into_results().collect::<Vec<_>>();
    let proof = audit(&source, &cells, &sections, &other).unwrap();
    assert!(proof.matches());
    assert_eq!(proof.sheets.len(), 1);
    assert_eq!(proof.sheets[0].sheet, "Report");
    assert_eq!(proof.sheets[0].expected, None);
    assert!(proof.sheets[0].complete_helper);
    assert_eq!(proof.sheets[0].counts.evaluated, 2);
    assert!(audit(&source, &cells[..1], &sections, &other).is_err());
    let extra = format!(r#"{AUX}<c r="C1"><f>8+1</f><v>9</v></c>"#);
    let other = named_workbook("", &extra.replace("<v>7</v>", "<v>8</v>"), true, "Report");
    let proof = audit(&source, &cells, &sections, &other).unwrap();
    assert!(!proof.matches());
    assert_eq!(proof.total.additional_formula, 1);
    assert_eq!(proof.total.changed, 1);
    assert_eq!(proof.sheets[0].examples[0].address, "B1");
    assert_eq!(proof.sheets[0].examples[1].address, "C1");
    let admin = named_workbook("", AUX, false, "DB");
    let mut calc = admin.calculation();
    assert!(report::evaluate_sections(&admin, &mut calc).is_empty());
    assert_eq!(calc.calculated(), 0);
}
