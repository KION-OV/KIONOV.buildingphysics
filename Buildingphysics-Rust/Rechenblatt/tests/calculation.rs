use kionov_rechenblatt::{Book, Fault, Value};
use std::io::{Cursor, Write};
use zip::{ZipWriter, write::SimpleFileOptions};

// Synthetic, deliberately stale cache on every expression.
fn fixture(data: &str) -> Book {
    fixture_with(data, "")
}
fn fixture_with(data: &str, settings: &str) -> Book {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, s: &str| {
        z.start_file(name, SimpleFileOptions::default()).unwrap();
        z.write_all(s.as_bytes()).unwrap();
    };
    add(
        "xl/workbook.xml",
        r#"<workbook xmlns:r="urn:rid"><sheets><sheet name="Test" r:id="w1"/></sheets><definedNames><definedName name="INPUTS">Test!$A$1:$A$3</definedName></definedNames></workbook>"#,
    );
    add(
        "xl/_rels/workbook.xml.rels",
        r#"<Relationships><Relationship Id="w1" Target="worksheets/sheet1.xml"/></Relationships>"#,
    );
    add(
        "xl/styles.xml",
        r#"<styleSheet><cellXfs><xf/><xf><protection locked="0"/></xf></cellXfs></styleSheet>"#,
    );
    add(
        "xl/metadata.xml",
        r#"<metadata>
      <metadataTypes><metadataType name="OTHER"/><metadataType name="XLDAPR"/></metadataTypes>
      <futureMetadata name="XLDAPR">
        <bk><dynamicArrayProperties fDynamic="0"/></bk>
        <bk><dynamicArrayProperties fDynamic="1"/></bk>
      </futureMetadata>
      <cellMetadata><bk><rc t="2" v="0"/></bk><bk><rc t="2" v="1"/></bk></cellMetadata>
    </metadata>"#,
    );
    add(
        "xl/worksheets/sheet1.xml",
        &format!(
            r#"<worksheet><sheetData>
    <row r="1"><c r="A1" s="1"><v>2</v></c><c r="B1" t="inlineStr"><is><t>West</t></is></c><c r="C1" s="1"/></row>
    <row r="2"><c r="A2"><v>5</v></c><c r="B2" t="inlineStr"><is><t>Nord</t></is></c></row>
    <row r="3"><c r="A3"><v>7</v></c><c r="B3" t="inlineStr"><is><t>Süd</t></is></c></row>
    {data}</sheetData>{settings}</worksheet>"#
        ),
    );
    let bytes = z.finish().unwrap().into_inner();
    Book::read(Cursor::new(bytes)).unwrap()
}
#[test]
fn dynamic_ranges_follow_the_current_inputs_in_both_directions() {
    // The metadata type is second in the table. The first dynamic record is
    // disabled. Neither the cell index nor the metadata type is hard-coded.
    let b = fixture_with(
        r#"<row r="4"><c r="C4" cm="2"><f t="array" ref="C4">IF(A1=2,A1:A3,A1)</f><v>91</v></c>
        <c r="E4"><f>C6+C5</f><v>91</v></c></row>
        <row r="7"><c r="C7" cm="2"><f t="array" ref="C7:C9">IF(A1=2,A1,A1:A3)</f><v>91</v></c></row>
        <row r="8"><c r="C8"><v>99</v></c></row><row r="9"><c r="C9"><v>99</v></c></row>"#,
        "",
    );
    let key = |a| b.key("Test", a).unwrap();
    for addr in ["C4", "C7", "E4"] {
        assert!(b.is_expression(key(addr)));
    }
    assert!(b.is_formula(key("C8")));
    for addr in ["A1", "C5", "C8", "C9"] {
        assert!(!b.is_expression(key(addr)));
    }
    let mut e = b.calculation();
    assert_eq!(e.value(key("E4")), Value::Number(12.));
    assert_eq!(e.value(key("C4")), Value::Number(2.));
    assert_eq!(e.value(key("C6")), Value::Number(7.));
    assert_eq!(e.value(key("C9")), Value::Empty);
    assert_eq!(e.value(key("C7")), Value::Number(2.));
    assert_eq!(e.calculated(), 5);
    e.set(key("A1"), Value::from(4.)).unwrap();
    assert_eq!(e.value(key("C5")), Value::Empty);
    assert_eq!(e.value(key("C6")), Value::Empty);
    assert_eq!(e.value(key("C9")), Value::Number(7.));
    assert_eq!(e.value(key("C8")), Value::Number(5.));
    assert_eq!(e.value(key("C7")), Value::Number(4.));
    assert_eq!(e.value(key("E4")), Value::Number(0.));
    assert_eq!(e.calculated(), 5);
}

#[test]
fn dynamic_rectangle_and_fixed_array_are_distinct() {
    let b = fixture_with(
        r#"<row r="4"><c r="A4" cm="2"><f t="array" ref="A4">A1:B3</f></c>
        <c r="D4" cm="1"><f t="array" ref="D4">A1:B3</f></c>
        <c r="G4"><f t="array" ref="G4:G5">A1:B3</f></c></row>"#,
        "",
    );
    let mut e = b.calculation();
    let mut value = |a| e.value(b.key("Test", a).unwrap());
    assert_eq!(value("B6"), Value::from("Süd"));
    assert_eq!(value("A5"), Value::from(5.));
    assert_eq!(value("D4"), Value::from(2.));
    assert_eq!(value("D5"), Value::Empty);
    assert_eq!(value("G4"), Value::from(2.));
    assert_eq!(value("G5"), Value::from(5.));
    assert_eq!(value("H5"), Value::Empty);
    assert_eq!(e.calculated(), 9);
}

#[test]
fn no_partial_spill_into_occupied_or_merged_cells() {
    let b = fixture_with(
        r#"<row r="4"><c r="A4" cm="2"><f t="array" ref="A4">A1:A3</f></c>
       <c r="B4" cm="2"><f t="array" ref="B4">A1:A3</f></c>
       <c r="E4" cm="2"><f t="array" ref="E4">A1:A3</f></c></row>
       <row r="6"><c r="A6" s="1"><v>8</v></c><c r="E6"><f>""</f><v/></c></row>"#,
        r#"<mergeCells><mergeCell ref="B6:C6"/></mergeCells>"#,
    );
    let key = |a| b.key("Test", a).unwrap();
    let mut e = b.calculation();
    for a in ["A4", "B4", "E4"] {
        assert_eq!(e.value(key(a)), Value::Error(Fault::Spill));
    }
    assert_eq!(e.value(key("A5")), Value::Empty);
    assert_eq!(e.value(key("A6")), Value::Number(8.));
    e.set(key("A6"), Value::Empty).unwrap();
    assert_eq!(e.value(key("A6")), Value::Number(7.));
    assert_eq!(e.value(key("A5")), Value::Number(5.));
    assert!(e.first_failure().is_none());
}

#[test]
fn each_validation_range_can_supply_list_values() {
    let b = fixture_with(
        "",
        r#"<dataValidations>
        <dataValidation type="list" sqref="C1"><formula1>INPUTS</formula1></dataValidation>
        <dataValidation type="list" sqref="C1"><formula1>$B$1:$B$3</formula1></dataValidation>
        </dataValidations>"#,
    );
    let mut e = b.calculation();
    let k = b.key("Test", "C1").unwrap();
    assert!(e.allowed(k, &Value::from("Nord")).unwrap());
    assert!(e.allowed(k, &Value::from(5.)).unwrap());
    assert!(!e.allowed(k, &Value::from("Ost")).unwrap());
}
#[test]
fn merged_value_has_one_editable_anchor() {
    let b = fixture_with(
        r#"<row r="4"><c r="A4" s="1"/><c r="B4" s="1"/></row>
        <row r="5"><c r="A5" s="1"/><c r="B5" s="1"/></row>"#,
        r#"<mergeCells><mergeCell ref="A4:B5"/></mergeCells>"#,
    );
    assert!(b.editable(b.key("Test", "A4").unwrap()));
    for k in ["B4", "A5", "B5"] {
        let k = b.key("Test", k).unwrap();
        assert!(!b.editable(k));
        assert!(b.calculation().set(k, 4.0.into()).is_err());
    }
}
fn formulas(cases: &[(&str, Value)]) {
    let mut raw = String::new();
    for (i, (formula, _)) in cases.iter().enumerate() {
        let n = i + 4;
        let f = quick_xml::escape::escape(*formula);
        raw.push_str(&format!(
            r#"<row r="{n}"><c r="C{n}"><f>{f}</f><v>999</v></c></row>"#
        ))
    }
    let b = fixture(&raw);
    let mut eval = b.calculation();
    for (i, (formula, target)) in cases.iter().enumerate() {
        let v = eval.value(b.key("Test", &format!("C{}", i + 4)).unwrap());
        assert!(
            v.same(target, 1e-8, 1e-10),
            "{formula} gave {v:?} instead of {target:?}"
        );
    }
}
#[test]
fn shared_and_input_changes() {
    let b = fixture(
        r#"
    <row r="4"><c r="C4" s="1"><f t="shared" si="0" ref="C4:C5">$A1*2+A$3</f><v>999</v></c></row>
    <row r="5"><c r="C5"><f t="shared" si="0"/><v>999</v></c></row>
    <row r="6"><c r="C6"><f t="array" ref="C6:C8">A1:A3*3</f><v>999</v></c></row>"#,
    );
    let key = |s| b.key("Test", s).unwrap();
    let mut e = b.calculation();
    e.compare(true);
    assert_eq!(e.value(key("C4")), 11f64.into());
    assert_eq!(e.value(key("C5")), 17f64.into());
    assert_eq!(e.value(key("C7")), 15f64.into());
    assert_eq!(e.value(key("C8")), 21f64.into());
    assert_eq!(e.difference_count(), 4);
    assert!(e.set(key("C4"), 1f64.into()).is_err());
    assert!(e.set(key("A2"), 2f64.into()).is_err());
    e.set(key("A1"), 4f64.into()).unwrap();
    assert_eq!(e.value(key("C4")), 15f64.into());
    assert_eq!(b.stored(key("C4")), 999f64.into());
    assert_eq!(b.stored(key("A1")), 2f64.into());
}
#[test]
fn identify_metadata_formula_without_evaluating_it() {
    let b = fixture(
        r#"<row r="9">
        <c r="A9" t="e"><f>CELL("nomefile")</f><v>#VALUE!</v></c>
        <c r="B9" t="e"><v>#VALUE!</v></c>
        <c r="C9" t="e"><f>CELL("filename")</f><v>#VALUE!</v></c>
        <c r="D9"><f t="array" ref="D9">CELL("nomefile")</f><v>9</v></c>
    </row>"#,
    );
    let at = |s| b.key("Test", s).unwrap();
    let expr = r#"CELL("nomefile")"#;
    assert!(b.matches_formula(at("A9"), expr));
    assert_eq!(b.stored(at("A9")), Value::Error(Fault::Value));
    for x in ["A1", "B9", "C9", "D9", "E9"] {
        assert!(!b.matches_formula(at(x), expr), "{x}");
    }
}

#[test]
fn export_text_rounds_the_recalculated_number_only_once() {
    // All cached cells in this fixture contain 999. The decimal text crosses
    // a significant-digit boundary if COSH is rounded as one library call.
    formulas(&[
        (r#""a="&COSH(61/15)"#, "a=29,1896160399995".into()),
        (r#""b="&COSH(-142/15)"#, "b=6460,87148253966".into()),
        (r#""c="&COSH(175/101)"#, "c=2,91628208575788".into()),
        (
            r#""d="&(SIN(228/101)*SINH(228/101))"#,
            "d=3,65573604686555".into(),
        ),
        (r#""e="&COS(262/101)"#, "e=-0,853811266954709".into()),
        ("SINH(1E-12)/1E-12", 1.0.into()),
        ("COSH(711)", Value::Error(Fault::Num)),
    ]);
}

#[test]
fn numeric_and_arrays() {
    formulas(&[
        ("SUM(INPUTS)", 14f64.into()),
        ("SUMPRODUCT(A1:A3,A1:A3)", 78f64.into()),
        ("AVERAGEIF(A1:A3,\">2,01\")", 6f64.into()),
        ("SUMIF(B1:B3,\"n*\",A1:A3)", 5f64.into()),
        ("COUNTIFS(A1:A3,\">3\",B1:B3,\"<>Nord\")", 1f64.into()),
        ("IF(FALSE,1/0,5%)", 0.05.into()),
        ("ROUND(-1.35,1)", (-1.4).into()),
        ("ROUNDUP(-1.001,2)", (-1.01).into()),
        ("MOD(-7,3)", 2f64.into()),
        ("SUM(OFFSET(A1,1,0,2,1))", 12f64.into()),
        ("INDEX(INPUTS,MATCH(\"nord\",B1:B3,0))", 5f64.into()),
        ("VLOOKUP(5,A1:B3,2,FALSE)", "Nord".into()),
        ("LOOKUP(6,A1:A3,B1:B3)", "Nord".into()),
        ("_xlfn.XLOOKUP(7,INPUTS,B1:B3)", "Süd".into()),
        ("INDIRECT(\"Test!A\"&2)", 5f64.into()),
        ("_xlfn.AGGREGATE(15,6,A1:A3/(A1:A3>3),1)", 5f64.into()),
        ("ISBLANK(C1)", true.into()),
        ("LEN(\"Größe\")", 5f64.into()),
        ("IFERROR(0/0,\"x\")", "x".into()),
        ("REGEXEXTRACT(\"12 kWh\",\"[0-9]+\")", "12".into()),
        ("MONTH(60)", 2f64.into()),
        ("ROW(B3)", 3f64.into()),
    ]);
}
#[test]
fn first_true_condition_and_elementwise_ifs() {
    formulas(&[
        (r#"_xlfn.IFS(A1=2,"OK",A1<4,"2")"#, "OK".into()),
        (r#"IFS(FALSE,1/0,TRUE,5,TRUE,6)"#, 5f64.into()),
        (r#"IFS(TRUE,"",1/0,7)"#, "".into()),
        ("IFS(A1=0,3)", Fault::Na.into()),
        ("IFNA(IFS(FALSE,3),0)", 0f64.into()),
        (r#"IFS("bad",2,TRUE,4)"#, Fault::Value.into()),
        ("IFS(TRUE,1/0,TRUE,5)", Fault::Div0.into()),
        ("IFS(TRUE,C1)", 0f64.into()),
        ("IFS(FALSE,4,TRUE)", Fault::Value.into()),
    ]);
    let b = fixture(
        r#"<row r="4"><c r="C4" cm="2"><f t="array" ref="C4:C6">_xlfn.IFS(A1:A3=2,A1:A3*3,A1:A3=5,1)</f><v>99</v></c></row>"#,
    );
    let mut c = b.calculation();
    for (a, v) in [
        ("C4", 6f64.into()),
        ("C5", 1f64.into()),
        ("C6", Fault::Na.into()),
    ] {
        assert_eq!(c.value(b.key("Test", a).unwrap()), v);
    }
    assert!(c.first_failure().is_none());
}

#[test]
fn missing_implementation_never_silently_substituted() {
    formulas(&[
        (
            "IFERROR(UNIMPLEMENTED(1),5)",
            Fault::Unsupported("UNIMPLEMENTED".into()).into(),
        ),
        ("C5+1", Fault::Cycle.into()),
        ("IF(TRUE,1,C6)", 1f64.into()),
        (
            "[external.xlsx]Sheet!A1",
            Fault::Unsupported("external reference".into()).into(),
        ),
        ("IFERROR(INDIRECT(\"1+2\"),0)", 0f64.into()),
    ]);
}

#[test]
#[ignore = "optional synthetic Excel arithmetic table"]
fn values_from_blank_workbook() {
    let path = std::env::var("KIONOV_TEST_POWERS").unwrap();
    let raw = std::fs::read_to_string(path).unwrap();
    let mut cases = Vec::new();
    let mut rows = String::new();
    for (i, line) in raw.lines().enumerate() {
        let a = line
            .split_ascii_whitespace()
            .map(|x| x.parse::<f64>().unwrap())
            .collect::<Vec<_>>();
        let [x, y, z, other, _, _, lg, ey, _, _] = a[..] else {
            panic!()
        };
        assert_eq!(z, other);
        let r = i + 4;
        rows.push_str(&format!(r#"<row r="{r}"><c r="A{r}"><v>{x}</v></c><c r="B{r}"><v>{y}</v></c><c r="C{r}"><f>A{r}^B{r}</f><v>999</v></c><c r="D{r}"><f>POWER(A{r},B{r})</f><v>999</v></c><c r="E{r}"><f>LN(A{r})</f><v>999</v></c><c r="F{r}"><f>EXP(B{r})</f><v>999</v></c></row>"#));
        cases.push([z, z, lg, ey]);
    }
    let b = fixture(&rows);
    let mut eval = b.calculation();
    let mut counts = [0usize; 4];
    let mut max = [0u64; 4];
    let mut details = vec![];
    for (i, expected) in cases.iter().enumerate() {
        for (j, col) in ["C", "D", "E", "F"].iter().enumerate() {
            let key = b.key("Test", &format!("{col}{}", i + 4)).unwrap();
            let x = eval.value(key).number().unwrap();
            let err = x.to_bits().abs_diff(expected[j].to_bits());
            if err > 0 {
                counts[j] += 1;
                max[j] = max[j].max(err);
                if counts[j] < 3 {
                    details.push((key.address(), x, expected[j], err));
                }
            }
        }
    }
    println!("POWERS {} {counts:?} {max:?} {details:?}", cases.len());
    assert_eq!(cases.len(), 704);
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[2..], [0, 0]);
    assert!(counts[0] <= 1 && max.into_iter().all(|n| n <= 1));
}

#[test]
fn operator_and_power_agree_on_domain_and_rounding() {
    // Measured with a separate, blank Excel workbook. C contains a stale
    // cached result, so returning stored results would fail every check.
    let cases: [(&str, &str, Value); 13] = [
        ("0.1", "4", 0.00010000000000000005.into()),
        ("2", "-0.5", (1. / 2f64.sqrt()).into()),
        ("2.01", "4.2", 18.768235366966525.into()),
        ("150000.32", "4.2", 5.490187533495833e21.into()),
        ("810123.45", "-1.23", 5.4010975307153015e-8.into()),
        ("0", "0", Fault::Num.into()),
        ("0", "-2", Fault::Div0.into()),
        ("0", "0.5", 0f64.into()),
        ("-8", "0.5", Fault::Num.into()),
        ("-8", "2/3", Fault::Num.into()),
        ("-2", "-3", (-0.125).into()),
        ("2", "1024", Fault::Num.into()),
        ("2", "-1024", 0f64.into()),
    ];
    let rows = cases.iter().enumerate().map(|(i, (x, y, _))| {
        let r = i+4;
        format!(r#"<row r="{r}"><c r="C{r}"><f>({x})^({y})</f><v>999</v></c><c r="D{r}"><f>POWER({x},{y})</f><v>999</v></c></row>"#)
    }).collect::<String>();
    let b = fixture(&rows);
    let mut calc = b.calculation();
    for (i, (x, y, expected)) in cases.iter().enumerate() {
        for col in ["C", "D"] {
            let key = b.key("Test", &format!("{col}{}", i + 4)).unwrap();
            let result = calc.value(key);
            assert_eq!(&result, expected, "{col} {x} to {y}");
        }
    }
    formulas(&[
        ("(-8)^(1/3)", (-2.).into()),
        ("POWER(-8,-1/3)", (-0.5).into()),
        ("POWER(1,1E100)", 1f64.into()),
    ]);
}

#[test]
fn cancellation_depends_on_the_last_operation_and_left_operand() {
    // Measured with a blank Excel workbook. Compare exactly, since even a
    // single bit in a denominator changes the branch taken by IFERROR.
    let u = f64::EPSILON;
    let cases = [
        ("1-(1+7*2^-52)", 0.),
        ("1-(1+8*2^-52)", -8. * u),
        ("(1-(1+2^-52))", -u),
        ("1-(1+2^-52)+0", -u),
        ("1+(-(1+2^-52))", 0.),
        ("IF(TRUE,1-(1+2^-52),0)", -u),
        ("1-(1-15*2^-53)", 0.),
        ("(1-15*2^-53)-1", -7.5 * u),
        ("1-(1-16*2^-53)", 8. * u),
        ("-1-(-1-2^-52)", 0.),
        ("SUM(1,-(1+2^-52))", 0.),
        ("SUM(1,-(1+2^-52),0)", -u),
        ("AVERAGE(1,-(1+2^-52))", 0.),
        ("1*SUM(1,-(1+2^-52))", 0.),
        ("SUM(1-(1+2^-52))", -u),
        ("1E-40-0", 1e-40),
        ("0-1E-40", -1e-40),
        ("IFERROR(42/C4,0)", 0.),
        ("1.5-1-0.5", 0.),
        ("2^60-(2^60+7*2^8)", 0.),
        ("2^-20-(2^-20+8*2^-72)", -8. * 2f64.powi(-72)),
    ];
    let rows = cases
        .iter()
        .enumerate()
        .map(|(i, (formula, _))| {
            let r = i + 4;
            format!(r#"<row r="{r}"><c r="C{r}"><f>{formula}</f><v>999</v></c></row>"#)
        })
        .collect::<String>();
    let b = fixture(&rows);
    let mut calc = b.calculation();
    for (i, (formula, n)) in cases.iter().enumerate() {
        let key = b.key("Test", &format!("C{}", i + 4)).unwrap();
        assert_eq!(calc.value(key), Value::Number(*n), "{formula}");
    }
}

#[test]
fn legacy_intersection_errors_are_visible_to_error_handlers() {
    // No implicit intersection for row 4, column E or a row above the range.
    // The corresponding array expression must still visit all three inputs.
    let b = fixture(
        r#"<row r="4"><c r="A4"><f>ISERROR(A1:A3)</f></c>
        <c r="B4"><f>SUM(IF(ISERROR(A1:A3),9,A1:A3))</f></c>
        <c r="C4"><f t="array" ref="C4">SUM(IF(ISERROR(A1:A3),9,A1:A3))</f></c>
        <c r="D4"><f>IFERROR(A1:A3,8)</f></c>
        <c r="E4"><f>ISERR(A1:B1)</f></c>
        <c r="F4"><f>ISNA(A1:A3)</f></c>
        <c r="G4"><f>ISNUMBER(A1:A3)</f></c>
        <c r="H4"><f>ISERROR(A6:A7)</f></c>
        <c r="I4"><f>ISERROR(J1:K1)</f></c>
        <c r="J4"><f>A1:A3+1</f></c>
        <c r="K4"><f>IFERROR(0+A1:A4,8)</f></c></row>"#,
    );
    let mut e = b.calculation();
    let mut cell = |a| e.value(b.key("Test", a).unwrap());
    assert_eq!(cell("A4"), Value::Bool(true));
    assert_eq!(cell("B4"), Value::Number(9.));
    assert_eq!(cell("C4"), Value::Number(14.));
    assert_eq!(cell("D4"), Value::Number(8.));
    assert_eq!(cell("E4"), Value::Bool(true));
    assert_eq!(cell("F4"), Value::Bool(false));
    assert_eq!(cell("G4"), Value::Bool(false));
    assert_eq!(cell("H4"), Value::Bool(true));
    assert_eq!(cell("I4"), Value::Bool(true));
    assert_eq!(cell("J4"), Value::Error(Fault::Value));
    assert_eq!(cell("K4"), Value::Number(1.));
}

#[test]
fn copying_literals_does_not_import_formulas_or_cached_values() {
    let model = fixture(
        r#"<row r="4"><c r="A4" s="1"><v>9</v></c><c r="B4"><f>IFERROR(A4,123)</f><v>999</v></c><c r="C4" s="1"><v>4</v></c></row>"#,
    );
    let key = |s: &str| model.key("Test", s).unwrap();
    let mut c = model.calculation();
    let from = fixture(
        r#"<row r="4"><c r="A4" t="e"><v>#N/A</v></c><c r="B4"><f>2+3</f><v>999</v></c><c r="C4"><f>7+8</f><v>9</v></c></row>"#,
    );
    assert_eq!(c.value(key("B4")), Value::Number(9.));
    assert!(c.set(key("A4"), Value::Error(Fault::Na)).is_err());
    assert_eq!(
        c.copy_literal(&from, key("A4")).unwrap(),
        Value::Error(Fault::Na)
    );
    assert_eq!(c.value(key("B4")), Value::Number(123.));
    assert!(c.copy_literal(&from, key("B4")).is_err());
    assert!(c.copy_literal(&from, key("C4")).is_err());
    assert_eq!(c.value(key("C4")), Value::Number(4.));
    let other = fixture(r#"<row r="4"><c r="A4"><v>7</v></c></row>"#);
    assert_eq!(
        c.copy_literal(&other, key("A4")).unwrap(),
        Value::Number(7.)
    );
    assert_eq!(c.value(key("B4")), Value::Number(7.));
    assert_eq!(
        c.copy_literal(&model, key("A4")).unwrap(),
        Value::Number(9.)
    );
    assert_eq!(c.value(key("B4")), Value::Number(9.));
    assert_eq!(c.copy_literal(&other, key("C4")).unwrap(), Value::Empty);
    assert_eq!(c.value(key("C4")), Value::Empty);
}

#[test]
fn same_results_do_not_certify_the_formula() {
    use kionov_rechenblatt::FormulaDifference;
    let a = fixture(
        r#"<row r="4"><c r="A4"><f>A1+2</f><v>4</v></c><c r="B4"><f>A1*2</f><v>4</v></c></row>"#,
    );
    let b = fixture(
        r#"<row r="4"><c r="A4"><f>A1*2</f><v>4</v></c><c r="B4"><v>4</v></c><c r="C4"><f>4</f><v>4</v></c></row>"#,
    );
    let c = fixture(
        r#"<row r="4"><c r="A4"><f>A1+2</f><v>55</v></c><c r="B4"><f>A1*2</f><v>33</v></c></row>"#,
    );
    let k = a.key("Test", "A4").unwrap();
    assert_eq!(a.calculation().value(k), b.calculation().value(k));
    let r = a.compare_formulas(&b);
    assert_eq!(
        (r.expected, r.changed, r.missing, r.additional, r.overlaps),
        (2, 1, 1, 1, 0)
    );
    assert_eq!(r.differences(), 3);
    assert_eq!(r.names.expected, 1);
    assert_eq!(r.examples["Test"][0], (k, FormulaDifference::Changed));
    assert_eq!(a.compare_formulas(&c).differences(), 0);
}

#[test]
fn size_of_a_spill_is_not_a_formula_change() {
    let a = fixture(r#"<row r="4"><c r="A4" cm="2"><f t="array" ref="A4">A1:A3</f></c></row>"#);
    let b = fixture(
        r#"<row r="4"><c r="A4" cm="2"><f t="array" ref="A4:A6">A1:A3</f></c></row><row r="5"><c r="A5"><f/><v>5</v></c></row>"#,
    );
    let c = fixture(
        r#"<row r="4"><c r="A4" cm="2"><f t="array" ref="A4:A6">A1:A3</f></c></row><row r="5"><c r="A5"><f>2+3</f><v>5</v></c></row>"#,
    );
    let d = fixture(r#"<row r="4"><c r="A4"><f t="array" ref="A4:A6">A1:A3</f></c></row>"#);
    let r = a.compare_formulas(&b);
    assert_eq!(
        (
            r.expected,
            r.spill_outputs,
            r.other_spill_outputs,
            r.differences()
        ),
        (1, 0, 2, 0)
    );
    assert_eq!(b.compare_formulas(&a).differences(), 0);
    assert_eq!(b.compare_formulas(&c).overlaps, 1);
    assert_eq!(c.compare_formulas(&b).overlaps, 1);
    let r = b.compare_formulas(&d);
    assert_eq!((r.changed, r.additional), (1, 2));
    assert_eq!(d.compare_formulas(&b).missing, 2);
}

#[test]
fn compare_shared_offsets_without_using_excel_group_numbers() {
    let a = fixture(
        r#"<row r="4"><c r="A4"><f t="shared" si="0" ref="A4:B4">$A1</f></c><c r="B4"><f t="shared" si="0"/></c></row>"#,
    );
    let b = fixture(
        r#"<row r="4"><c r="A4"><f t="shared" si="7" ref="A4:B4">$A1</f></c><c r="B4"><f t="shared" si="7"/></c></row>"#,
    );
    let c = fixture(r#"<row r="4"><c r="A4"><f>$A1</f></c><c r="B4"><f>$A1</f></c></row>"#);
    assert_eq!(a.compare_formulas(&b).differences(), 0);
    let r = a.compare_formulas(&c);
    assert_eq!(r.changed, 1);
    assert_eq!(
        r.examples["Test"][0].1,
        kionov_rechenblatt::FormulaDifference::Origin
    );
}

#[test]
fn repeated_range_extrema_follow_edited_values_and_do_not_mix_scopes() {
    let book = fixture(
        r#"
  <row r="4"><c r="A4" s="1"><v>-3</v></c>
  <c r="C4"><f>MIN(A1:A128)</f></c>
  <c r="D4"><f>MAX(A1:A128)</f></c>
  <c r="E4"><f>MAX(A1:A129)</f></c>
  <c r="F4"><f>MIN(A1:A128,-50)</f></c>
  <c r="G4"><f>MIN(B1:B128)</f></c>
  <c r="H4"><f>MAX(B1:B128)</f></c>
  <c r="I4"><f>AGGREGATE(4,6,A1:A130)</f></c>
  <c r="J4"><f>MAX(A1:A130)</f></c>
  <c r="K4"><f>MIN(A1:A130)</f></c></row>
  <row r="129"><c r="A129"><v>123</v></c></row>
  <row r="130"><c r="A130" t="e"><v>#N/A</v></c></row>"#,
    );
    let key = |s: &str| book.key("Test", s).unwrap();
    let mut c = book.calculation();
    for (addr, v) in [
        ("C4", -3.),
        ("D4", 7.),
        ("E4", 123.),
        ("F4", -50.),
        ("G4", 0.),
        ("H4", 0.),
        ("I4", 123.),
    ] {
        assert_eq!(c.value(key(addr)), Value::Number(v), "{addr}");
    }
    assert_eq!(c.value(key("J4")), Value::Error(Fault::Na));
    assert_eq!(c.value(key("K4")), Value::Error(Fault::Na));
    c.set(key("A4"), Value::Number(12.)).unwrap();
    assert_eq!(c.value(key("D4")), Value::Number(12.));
    assert_eq!(c.value(key("C4")), Value::Number(2.));
    c.set(key("A1"), Value::Empty).unwrap();
    assert_eq!(c.value(key("C4")), Value::Number(5.));
    assert_eq!(c.value(key("D4")), Value::Number(12.));
}

#[test]
fn extrema_do_not_leak_between_dynamic_arrays() {
    let b = fixture(
        r#"<row r="4"><c r="E4" cm="2"><f t="array" ref="E4">IF(A1=2,A1:A3,A1)</f></c>
 <c r="F4"><f>MAX(E4:E71)</f></c><c r="G4"><f>MIN(E4:E71)</f></c></row>"#,
    );
    let k = |s: &str| b.key("Test", s).unwrap();
    let mut c = b.calculation();
    assert_eq!(c.value(k("F4")), Value::Number(7.));
    assert_eq!(c.value(k("G4")), Value::Number(2.));
    c.set(k("A1"), Value::Number(3.)).unwrap();
    assert_eq!(c.value(k("G4")), Value::Number(3.));
    assert_eq!(c.value(k("F4")), Value::Number(3.));
}

#[test]
fn conditional_index_reuses_rows_but_rechecks_other_criteria_and_outputs() {
    let b = fixture(
        r#"
 <row r="4"><c r="A4" s="1"><v>5</v></c><c r="B4"><v>8</v></c>
  <c r="C4"><f>COUNTIFS(A1:A128,5,B1:B128,8)</f></c>
  <c r="D4"><f>COUNTIF(A1:A128,"=5")</f></c>
  <c r="E4"><f>SUMIF(A1:A128,5,B1:B128)</f></c>
  <c r="F4"><f>SUMIF(A1:A128,5)</f></c>
  <c r="G4"><f>COUNTIF(A1:A128,"&gt;5")</f></c>
  <c r="H4"><f>SUMIFS(B1:B128,A1:A128,5,B1:B128,"&lt;8")</f></c>
  <c r="I4"><f>AVERAGEIF(A1:A128,5,B1:B128)</f></c>
  <c r="J4"><f>COUNTIF(A1:A129,5)</f></c>
  <c r="K4"><f>COUNTIF(A1:A128,2)</f></c>
  <c r="L4"><f>COUNTIF(A1:A128,123)</f></c>
  <c r="M4"><f>SUMIF(A1:A128,123,B1:B128)</f></c>
 </row>
 <row r="5"><c r="A5" t="inlineStr"><is><t>5</t></is></c><c r="B5"><v>4</v></c></row>
 <row r="129"><c r="A129"><v>5</v></c></row>"#,
    );
    let key = |s: &str| b.key("Test", s).unwrap();
    let mut c = b.calculation();
    for (addr, v) in [
        ("C4", 1.),
        ("D4", 3.),
        ("E4", 12.),
        ("F4", 10.),
        ("G4", 1.),
        ("H4", 4.),
        ("I4", 6.),
        ("J4", 4.),
        ("K4", 1.),
        ("L4", 0.),
        ("M4", 0.),
    ] {
        assert_eq!(c.value(key(addr)), Value::Number(v), "{addr}");
    }
    c.set(key("A4"), Value::Number(2.)).unwrap();
    for (addr, v) in [("D4", 2.), ("C4", 0.), ("K4", 2.), ("E4", 4.), ("I4", 4.)] {
        assert_eq!(c.value(key(addr)), Value::Number(v), "{addr}");
    }
}

#[test]
fn conditional_errors_do_not_leave_a_truncated_list_of_rows() {
    let b = fixture(
        r#"
 <row r="4"><c r="A4"><v>5</v></c><c r="B4" t="e"><v>#N/A</v></c>
 <c r="C4"><f>SUMIF(A1:A128,5,B1:B128)</f></c>
 <c r="D4"><f>COUNTIF(A1:A128,5)</f></c>
 <c r="E4"><f>SUMIF(A1:A128,5)</f></c></row>
 <row r="128"><c r="A128"><v>5</v></c></row>"#,
    );
    let key = |s: &str| b.key("Test", s).unwrap();
    let mut c = b.calculation();
    assert_eq!(c.value(key("C4")), Value::Error(Fault::Na));
    assert_eq!(c.value(key("D4")), Value::Number(3.));
    assert_eq!(c.value(key("E4")), Value::Number(15.));
}

#[test]
fn lookup_reuses_only_the_row_and_preserves_search_order() {
    let b = fixture(
        r#"
 <row r="4"><c r="A4" s="1"><v>7</v></c><c r="B4"><v>14</v></c>
 <c r="C4"><f>LOOKUP(7,A1:A128)</f></c>
 <c r="D4"><f>LOOKUP(7,A1:A128,B1:B128)</f></c>
 <c r="E4"><f>LOOKUP(6,A1:A128,B1:B128)</f></c>
 <c r="F4"><f>LOOKUP(7,A1:A129,B1:B129)</f></c>
 <c r="G4"><f>LOOKUP(8,A1:A129,B1:B129)</f></c>
 <c r="H4"><f>MATCH(7,A1:A128,0)</f></c>
 <c r="I4"><f>COUNTIF(A1:A128,7)</f></c>
 </row>
 <row r="129"><c r="A129"><v>7</v></c><c r="B129"><v>18</v></c></row>"#,
    );
    let key = |s: &str| b.key("Test", s).unwrap();
    let mut c = b.calculation();
    for (addr, v) in [
        ("C4", 7.),
        ("D4", 14.),
        ("F4", 18.),
        ("G4", 18.),
        ("H4", 3.),
        ("I4", 2.),
    ] {
        assert_eq!(c.value(key(addr)), Value::Number(v), "{addr}");
    }
    assert_eq!(c.value(key("E4")), Value::from("Nord"));
    c.set(key("A4"), Value::Number(8.)).unwrap();
    assert_eq!(c.value(key("D4")), Value::from("Süd"));
    assert_eq!(c.value(key("G4")), Value::Number(18.));
}

#[test]
fn same_cell_formulas_require_matching_names_tables_order_and_epoch() {
    fn layout(local: &str, body: &str, caption: &str, settings: &str, flip: bool) -> Book {
        let mut z = ZipWriter::new(Cursor::new(Vec::new()));
        let mut add = |path: &str, s: &str| {
            z.start_file(path, SimpleFileOptions::default()).unwrap();
            z.write_all(s.as_bytes()).unwrap();
        };
        let mut sheets = [
            r#"<sheet name="A" r:id="w1"/>"#,
            r#"<sheet name="B" r:id="w2"/>"#,
        ];
        if flip {
            sheets.reverse();
        }
        add(
            "xl/workbook.xml",
            &format!(
                r#"<workbook xmlns:r="urn:rid"><workbookPr {settings}/><sheets>{}{}</sheets>
          <definedNames><definedName name="INPUTS" {local}>{body}</definedName>
          <definedName name="_xlnm.Print_Area">{caption}</definedName></definedNames></workbook>"#,
                sheets[0], sheets[1]
            ),
        );
        add(
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships><Relationship Id="w1" Target="worksheets/sheet1.xml"/><Relationship Id="w2" Target="worksheets/sheet2.xml"/></Relationships>"#,
        );
        add(
            "xl/worksheets/sheet1.xml",
            r#"<worksheet><sheetData><row r="1"><c r="A1"><f>SUM(INPUTS)</f><v>0</v></c></row></sheetData></worksheet>"#,
        );
        add(
            "xl/worksheets/sheet2.xml",
            r#"<worksheet><sheetData/></worksheet>"#,
        );
        add(
            "xl/worksheets/_rels/sheet1.xml.rels",
            r#"<Relationships><Relationship Id="t" Type="urn:/table" Target="../tables/t.xml"/></Relationships>"#,
        );
        add(
            "xl/tables/t.xml",
            &format!(
                r#"<table name="LIST" ref="B1:B4"><tableColumns><tableColumn name="{caption}"/></tableColumns></table>"#
            ),
        );
        Book::read(Cursor::new(z.finish().unwrap().into_inner())).unwrap()
    }
    let a = layout("", "A!B2:B4", "Volume", "", false);
    let b = layout("", "A!B2:B3", "Area", r#"date1904="true""#, false);
    let r = a.compare_formulas(&b);
    assert_eq!(
        (r.expected, r.changed, r.names.expected, r.tables.expected),
        (1, 0, 1, 1)
    );
    assert_eq!(
        (
            r.names.changed,
            r.tables.changed,
            r.date_system_equal,
            r.differences()
        ),
        (1, 1, false, 3)
    );
    let c = layout(r#"localSheetId="0""#, "A!B2:B4", "Volume", "", false);
    let r = a.compare_formulas(&c);
    assert_eq!(
        (r.names.missing, r.names.additional, r.differences()),
        (1, 1, 2)
    );
    let d = layout("", "A!B2:B4", "Volume", "", true);
    let r = a.compare_formulas(&d);
    assert_eq!(
        (r.expected, r.changed, r.missing, r.additional),
        (1, 0, 0, 0)
    );
    assert!(!r.sheet_order_equal);
    assert!(r.differences() > 0);
}

#[test]
fn extension_list_targets_can_follow_the_nested_formula() {
    use kionov_rechenblatt::Control;
    let b = fixture_with(
        "",
        r#"
    <dataValidations><dataValidation type="list" sqref="C3"><formula1>INPUTS</formula1></dataValidation></dataValidations>
    <extLst><ext xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"
      xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">
      <x14:dataValidations>
        <x14:dataValidation type="list">
          <x14:formula1><xm:f>'Test'!$B$1:$B$3</xm:f></x14:formula1>
          <xm:sqref>C1:C3 D1</xm:sqref>
        </x14:dataValidation>
        <x14:dataValidation type="whole">
          <x14:formula1><xm:f>42</xm:f></x14:formula1>
          <xm:sqref>E1</xm:sqref>
        </x14:dataValidation>
        <x14:dataValidation type="list">
          <xm:sqref>D2:D3</xm:sqref>
          <x14:formula1><xm:f>"N&amp;S,Ost"</xm:f></x14:formula1>
          <x14:formula2><xm:f>"West"</xm:f></x14:formula2>
        </x14:dataValidation>
      </x14:dataValidations>
    </ext></extLst>"#,
    );
    let mut c = b.calculation();
    let key = |s| b.key("Test", s).unwrap();
    for a in ["C1", "C2", "C3", "D1"] {
        assert_eq!(b.control(key(a)), Some(Control::List));
        assert_eq!(c.allowed(key(a), &Value::from("Nord")), Ok(true));
        assert_eq!(c.allowed(key(a), &Value::from("Ost")), Ok(false));
        assert_eq!(c.allowed(key(a), &Value::Number(5.)), Ok(a == "C3"));
    }
    assert_eq!(
        c.options(key("D2")),
        Ok(vec![Value::from("N&S"), Value::from("Ost")])
    );
    assert_eq!(c.allowed(key("D3"), &Value::from("West")), Ok(false));
    assert_eq!(b.control(key("C4")), None);
    assert_eq!(b.control(key("E1")), None);
    assert_eq!(c.calculated(), 0);
}

#[test]
fn adjacent_extension_validations_never_share_ranges_or_expressions() {
    let b = fixture_with(
        "",
        r#"<ext xmlns:a="urn:validation" xmlns:b="urn:excel">
      <a:dataValidation type="list"><a:formula1><b:f>INPUTS</b:f></a:formula1></a:dataValidation>
      <a:dataValidation type="list"><b:sqref>C1</b:sqref></a:dataValidation>
      <a:dataValidation type="list"><a:formula1><b:f>Test!B1</b:f></a:formula1><b:sqref>C2:C3</b:sqref></a:dataValidation>
    </ext>"#,
    );
    let mut c = b.calculation();
    let key = |s| b.key("Test", s).unwrap();
    assert_eq!(b.control(key("C1")), None);
    assert_eq!(c.options(key("C2")), Ok(vec![Value::from("West")]));
    assert_eq!(c.options(key("C3")), Ok(vec![Value::from("Nord")]));
}

#[test]
fn the_control_layout_is_independent_of_cached_cells() {
    let book = |f: &str| {
        fixture_with(
            "",
            &format!(
                r#"<ext xmlns:a="urn:validation" xmlns:b="urn:excel">
      <a:dataValidation type="list"><a:formula1><b:f>{f}</b:f></a:formula1><b:sqref>C1:C2 D2</b:sqref></a:dataValidation>
    </ext>"#
            ),
        )
    };
    let before = book("INPUTS");
    let other = book("Test!$B$1:$B$3");
    let blank = fixture("");
    let same = before.compare_formulas(&book("INPUTS"));
    assert_eq!(same.controls.expected, 2);
    assert_eq!(same.differences(), 0);
    let delta = before.compare_formulas(&other);
    assert_eq!(delta.differences(), 2);
    assert_eq!(delta.controls.changed, 2);
    assert_eq!(delta.changed, 0);
    assert_eq!(delta.examples["Test"][0].0.address(), "C1");
    assert_eq!(before.compare_formulas(&blank).controls.missing, 2);
    assert_eq!(blank.compare_formulas(&before).controls.additional, 2);
}
