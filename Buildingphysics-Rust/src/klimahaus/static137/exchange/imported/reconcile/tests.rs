use super::*;
fn field(key: &str, src: Input) -> Field {
    Field {
        xlsm: key.into(),
        xlsx: None,
        original: Cell {
            value: Some(src),
            error: None,
        },
        sent: None,
        type_label: None,
        received: Cell::new(Value::Empty),
        state: State::Different,
        export_status: None,
    }
}
#[test]
fn local_export_trials_never_authorize_an_excel_write() {
    for source in [Source::XlsxArea, Source::XlsxPublicUse] {
        assert!(Action::try_from(source).is_err());
    }
}
#[test]
fn empty_text_is_distinct_from_a_missing_cell_and_zero() {
    for (name, slot) in [("C12", "C406"), ("F12", "C407")] {
        let v = Input::Text(String::new());
        let mut f = field(&format!("{GENERAL}!{name}"), v.clone());
        f.xlsx = Some(format!("Daten!{slot}"));
        f.sent = Some(Cell::new(Value::Empty));
        f.export_status = Some(Status::Default);
        assert!(entry(&f, Action::EmptyText, &v).is_ok());
        assert!(entry(&f, Action::Types, &v).is_err());
        assert!(entry(&f, Action::EmptyText, &Input::Text(" ".into())).is_err());
        for v in [
            Value::Bool(false),
            Value::Number(0.),
            Value::from(" "),
            Value::from(""),
            Value::from("Test"),
        ] {
            f.received = Cell::new(v.clone());
            assert!(!empty_text(&f));
            f.received = Cell::new(Value::Empty);
            f.sent = Some(Cell::new(v));
            assert!(!empty_text(&f));
        }
        f.sent = Some(Cell::new(Value::Empty));
        f.xlsx = Some("Daten!C405".into());
        assert!(!empty_text(&f));
        f.xlsx = Some(format!("Daten!{slot}"));
        f.original = Cell::new(Value::from(" "));
        assert!(!empty_text(&f));
    }
}

#[test]
fn explicit_false_must_survive_the_export() {
    for (xlsm, xlsx) in [
        ("AB19", "L12"),
        ("AC19", "M12"),
        ("AB34", "N24"),
        ("AC34", "O24"),
    ] {
        let mut f = field(&format!("Fenster-finestre!{xlsm}"), Input::Flag(false));
        f.xlsx = Some(format!("Fenster-finestre!{xlsx}"));
        f.sent = Some(Cell::new(Value::Bool(false)));
        f.export_status = Some(Status::Equal);
        assert!(window(&f));
        let x = entry(&f, Action::Windows, &Input::Flag(false)).unwrap();
        assert_eq!(x.value, Input::Flag(false));
        for v in [
            Value::Bool(true),
            Value::Number(0.),
            Value::Empty,
            Value::from("false"),
        ] {
            f.sent = Some(Cell::new(v));
            assert!(!window(&f));
        }
        f.sent = Some(Cell::new(Value::Bool(false)));
        f.received = Cell::new(Value::Number(0.));
        assert!(!window(&f));
        assert!(entry(&f, Action::Windows, &Input::Flag(false)).is_err());
        f.received = Cell::new(Value::Empty);
        f.xlsx = Some("Fenster-finestre!M13".into());
        assert!(!window(&f));
    }
}
#[test]
fn never_clear_a_partial_or_different_block() {
    let mut fields = vec![];
    for col in 'G'..='M' {
        for y in [19, 20] {
            let mut f = field(&format!("calc boden-terr(det)!{col}{y}"), Input::Blank);
            f.received = Cell {
                value: None,
                error: Some("#N/A".into()),
            };
            assert!(ground(&f));
            fields.push(f);
        }
    }
    assert!(!complete_block(&fields, 14));
    for n in [6, 7] {
        let mut f = field(&format!("calc boden-terr(det)!G{n}"), Input::Number(2.));
        f.received = Cell::new(Value::Number(2.));
        f.state = State::Equal;
        fields.push(f);
    }
    assert!(complete_block(&fields, 14));
    assert!(!complete_block(&fields, 13));
    fields[14].received = Cell::new(Value::Number(1.));
    assert!(!complete_block(&fields, 14));
    fields[14].received = Cell::new(Value::Number(2.));
    fields[4].received.error = Some("#VALUE!".into());
    assert!(!complete_block(&fields, 14));
    fields[4].received.error = Some("#N/A".into());
    fields[4].original = Cell::new(Value::Bool(false));
    assert!(!ground(&fields[4]));
    fields[4].original = Cell::new(Value::Empty);
    fields[4].xlsm = "calc boden-terr(det)!N19".into();
    assert!(!ground(&fields[4]));
}
#[test]
fn no_formulas_no_duplicates_no_other_export_error() {
    for v in ["=1+1", " -1", " +1", " @A1", "'ABC", "Test\n2", ""] {
        assert!(!allowed_value(&Input::from(v)));
    }
    assert!(!allowed_value(&Input::Number(f64::NAN)));
    let mut seen = BTreeMap::new();
    let f = field("Daten-Dati!D22", Input::Number(0.04));
    let e = entry(&f, Action::MarketRate, &Input::Number(0.04)).unwrap();
    assert_eq!(e.bits, Some(format!("{:016X}", 0.04_f64.to_bits())));
    add(&mut seen, e.clone()).unwrap();
    assert!(add(&mut seen, e).is_err());
    let mut errors = BTreeMap::new();
    assert!(export_ok(Layout::Launcher, &errors));
    errors.insert("Costi-Benefici!B546".into(), "#N/A".into());
    assert!(export_ok(Layout::Launcher, &errors));
    errors.insert("Costi-Benefici!B545".into(), "#N/A".into());
    assert!(!export_ok(Layout::Launcher, &errors));
}

#[test]
fn separate_formats_only_allow_the_observed_error() {
    assert!(format_ok(Layout::Excel, "versione: 1.3.7"));
    assert!(!format_ok(Layout::Excel, "versione: 1.3.6"));
    assert!(!format_ok(Layout::Launcher, "versione: 1.3.7"));
    for (key, value, allowed) in [
        ("Daten!B402", "#VALUE!", Some(Layout::Excel)),
        ("Costi-Benefici!B546", "#N/A", Some(Layout::Launcher)),
        ("Daten!B402", "#N/A", None),
        ("Daten!B403", "#VALUE!", None),
        ("Costi-Benefici!B546", "#VALUE!", None),
    ] {
        let errors = BTreeMap::from([(key.to_owned(), value.to_owned())]);
        for layout in [Layout::Excel, Layout::Launcher] {
            assert_eq!(export_ok(layout, &errors), Some(layout) == allowed);
        }
    }
}

#[test]
fn restore_electric_switch_and_blank_power_only_as_a_pair() {
    let mut switch = field(ELECTRIC_OFF, Input::Flag(false));
    switch.xlsx = Some("Heizanlagen - Riscaldamento!C98".into());
    switch.sent = Some(Cell::new(Value::Bool(false)));
    switch.export_status = Some(Status::Equal);
    let mut power = field(POWER, Input::Blank);
    power.xlsx = Some("Heizanlagen - Riscaldamento!C99".into());
    power.sent = Some(Cell::new(Value::Empty));
    power.received = Cell::new(Value::Bool(false));
    assert!(electric_pair(&switch, &power));
    assert!(entry(&power, Action::ClearPower, &Input::Blank).is_ok());
    assert!(entry(&switch, Action::ElectricOff, &Input::Flag(false)).is_ok());
    for v in [
        Value::Bool(true),
        Value::Number(0.),
        Value::Number(7.875),
        Value::Empty,
    ] {
        power.received = Cell::new(v);
        assert!(!electric_pair(&switch, &power));
    }
    power.received = Cell::new(Value::Bool(false));
    power.original = Cell::new(Value::Number(0.));
    assert!(!electric_pair(&switch, &power));
    power.original = Cell::new(Value::Empty);
    power.sent = Some(Cell::new(Value::Bool(false)));
    assert!(!electric_pair(&switch, &power));
    power.sent = Some(Cell::new(Value::Empty));
    switch.xlsx = Some("Heizanlagen - Riscaldamento!C97".into());
    assert!(!electric_pair(&switch, &power));
}

#[test]
#[ignore = "real macro export and IMPORTA from the same synthetic variant, optionally make a separate Excel copy"]
fn direct_import_preserves_costs_and_energy() -> Result<()> {
    let v = std::env::var("KIONOV_KH_DIRECT_CASE")?;
    let (n, changed, lang) = match v.as_str() {
        "A" => (7, 19, Lang::De),
        "B" => (8, 22, Lang::It),
        _ => bail!("A/B"),
    };
    let path = |key: &str| {
        std::env::var_os(format!("KIONOV_KH_{key}_{v}"))
            .map(PathBuf::from)
            .context("fixture")
    };
    let t = Template::load(None)?;
    let f = Files {
        original: path("HEAT_R_SOURCE")?,
        export: path("MACRO")?,
        imported: path("DIRECT")?,
    };
    let r = compare_with(&t, Some(&f.original), &f.export, &f.imported)?;
    assert_eq!(r.layout, Layout::Excel);
    assert_eq!(r.project, format!("KIONOV Hof R Solar {v}"));
    let a = r.roundtrip.as_ref().unwrap();
    let costs = a.costs.as_ref().unwrap();
    assert_eq!(
        (a.equal, a.different, a.changed, a.export_differences),
        (154, 0, n, 0)
    );
    assert_eq!(
        (costs.original, costs.exported_equal, costs.warning()),
        (109, 109, false)
    );
    assert_eq!(costs.original_total, costs.imported_total);
    let p = prepare(&r)?;
    assert_eq!((p.entries.len(), p.changed_formulas), (n, changed));
    assert_eq!(
        p.entries
            .iter()
            .filter(|x| x.action == Action::EmptyText)
            .count(),
        2
    );
    assert_eq!(
        p.entries
            .iter()
            .filter(|x| x.action == Action::Types)
            .count(),
        n - 2
    );
    assert!(p.entries.iter().all(|e| !e.action.clears()));
    let dir = PathBuf::from(std::env::var_os("KIONOV_KH_TEST_DIR").context("test folder")?);
    std::fs::create_dir_all(&dir)?;
    let report = dir.join("Import");
    r.write_localized(&report, lang)?;
    if let Some(copy) = std::env::var_os(format!("KIONOV_KH_SEPARATE_{v}")) {
        let proof = verify_copy(&t, &f, &p, Path::new(&copy), &dir.join("Kontrolle"), lang)?;
        assert_eq!(
            (proof.fields_after, proof.cells_after, proof.results_after),
            (0, 0, 0)
        );
        assert_eq!((proof.usable_results, proof.cells_evaluated), (154, 811598));
        assert!(proof.reopened.is_none() && proof.excel_build.is_none());
    }
    #[cfg(windows)]
    if std::env::var("KIONOV_KH_VERIFY_DIRECT_COPY").as_deref() == Ok("Excel") {
        let copy = create_copy(&t, &f, &p, &dir.join("Kopie"), lang)?;
        assert_eq!(
            (copy.fields_after, copy.cells_after, copy.results_after),
            (0, 0, 0)
        );
        assert!(copy.reopened.is_some());
    }
    Ok(())
}

#[test]
#[ignore = "requires two local synthetic 17-sheet Excel exports and the licensed template"]
fn deriving_both_excel_plans() {
    let path = |key: &str| PathBuf::from(std::env::var_os(format!("KIONOV_KH_{key}")).unwrap());
    let t = Template::load(Some(&path("TEMPLATE"))).unwrap();
    for (v, n) in [("A", 26), ("B", 27)] {
        let original = path(&format!("SOURCE_{v}"));
        let export = path(&format!("TRANSFER_{v}"));
        let returned = path(&format!("RETURNED_{v}"));
        let mut r = compare_with(&t, Some(&original), &export, &returned).unwrap();
        let p = prepare(&r).unwrap();
        assert_eq!(p.project, format!("KIONOV Haus am Hof {v}"));
        assert_eq!(p.layout, Layout::Excel);
        let labels = r.cost_block.as_ref().unwrap();
        assert!(matches!(
            labels,
            CostBlock::ExcelLabels {
                from: 27,
                to: 546,
                ..
            }
        ));
        for l in [Lang::De, Lang::It] {
            let text = labels.note(l);
            assert!(
                text.contains("Investition-Investimenti")
                    && text.contains("Investition-Investimento")
            )
        }
        let info = r.file_name_check.as_ref().unwrap();
        assert_eq!(info.export_cell, "Daten!B402");
        for language in [Lang::De, Lang::It] {
            let note = info.note(language);
            assert!(
                ["DB!A1", "DB!B1", "nomefile", "#VALUE!"]
                    .iter()
                    .all(|s| note.contains(s))
            );
        }
        assert_eq!(r.errors["Daten!B402"], "#VALUE!");
        assert_eq!((p.entries.len(), p.exported(), p.cleared()), (n, 5, 16));
        assert_eq!(p.changed_results, 0);
        assert!(p.changed_formulas > 0);
        assert!(p.entries.iter().any(|e| e.action == Action::ClearPower));
        let f = r
            .roundtrip
            .as_mut()
            .unwrap()
            .fields
            .iter_mut()
            .find(|f| f.xlsm == POWER)
            .unwrap();
        f.received = Cell::new(Value::Number(0.));
        assert!(prepare(&r).is_err());
    }
}

#[test]
#[ignore = "requires three local synthetic Launcher files and the licensed template"]
fn deriving_a_plan_from_actual_launcher_files() {
    let template = std::env::var_os("KIONOV_KH_COPY_TEST_TEMPLATE").unwrap();
    let t = Template::load(Some(Path::new(&template))).unwrap();
    let file =
        |tag: &str| PathBuf::from(std::env::var_os(format!("KIONOV_KH_COPY_TEST_{tag}")).unwrap());
    let r = compare_with(
        &t,
        Some(&file("SOURCE")),
        &file("EXPORT"),
        &file("RETURNED"),
    )
    .unwrap();
    let p = prepare(&r).unwrap();
    assert_eq!(p.entries.len(), r.roundtrip.as_ref().unwrap().changed);
    assert_eq!(p.cleared(), 15);
    assert!(r.file_name_check.is_none());
    if r.roundtrip
        .as_ref()
        .is_some_and(|a| a.fields.iter().any(|f| f.xlsm == proof::RATE))
    {
        let c = r.cost_block.as_ref().unwrap();
        for l in [Lang::De, Lang::It] {
            let note = c.note(l);
            assert!(
                ["B546", "I158", "B66", "D22", "3,9 %"]
                    .iter()
                    .all(|v| note.contains(v))
            )
        }
    }
    assert!(!p.approved && !p.written);
    package::check(
        &store::read(&t.path, 64).unwrap(),
        &store::read(&file("RETURNED"), 64).unwrap(),
    )
    .unwrap();

    // None of the four source artifacts can establish an independent copy.
    let files = Files {
        original: file("SOURCE"),
        export: file("EXPORT"),
        imported: file("RETURNED"),
    };
    let dir = std::env::temp_dir().join(format!("bp-{}", store::unique()));
    for path in [&files.original, &files.export, &files.imported, &t.path] {
        assert!(verify_copy(&t, &files, &p, path, &dir, Lang::De).is_err());
        assert!(!dir.exists());
    }
    let mut stale = p.clone();
    stale.original_sha256 = p.import_sha256.clone();
    assert!(files.check(&t, &stale).is_err());
    let mut swapped = files.clone();
    std::mem::swap(&mut swapped.original, &mut swapped.imported);
    assert!(swapped.check(&t, &p).is_err());
    p.export(&dir, Lang::De).unwrap();
    let data = std::fs::read(dir.join("Ergaenzungsplan.json")).unwrap();
    assert_eq!(data, serde_json::to_vec_pretty(&p).unwrap());
    assert!(p.export(&dir, Lang::It).is_err());
    assert_eq!(
        data,
        std::fs::read(dir.join("Ergaenzungsplan.json")).unwrap()
    );
    for name in ["Ergaenzungsplan.json", "Ergaenzungsplan.csv"] {
        std::fs::remove_file(dir.join(name)).unwrap();
    }
    std::fs::remove_dir(&dir).unwrap();
    let mut bad = r;
    bad.errors
        .insert("Costi-Benefici!B10".into(), "#VALUE!".into());
    assert!(prepare(&bad).is_err());
    bad.errors.remove("Costi-Benefici!B10");
    bad.structure.formulas.changed = 1;
    assert!(prepare(&bad).is_err());
    bad.structure.formulas.changed = 0;
    bad.roundtrip.as_mut().unwrap().cache_missing = 1;
    assert!(prepare(&bad).is_err());
    bad.roundtrip.as_mut().unwrap().cache_missing = 0;
    // A stale saved value must block the plan even if aggregate counts look current.
    for original in [true, false] {
        let reading = |r: &mut Report, state: Option<bool>| {
            let v = &mut r.roundtrip.as_mut().unwrap().results[0];
            if original {
                v.original.cache_matches = state;
            } else {
                v.received.cache_matches = state;
            }
        };
        for state in [None, Some(false)] {
            reading(&mut bad, state);
            assert!(prepare(&bad).is_err());
        }
        reading(&mut bad, Some(true));
        assert!(prepare(&bad).is_ok());
    }
    bad.roundtrip
        .as_mut()
        .unwrap()
        .cells
        .replay
        .as_mut()
        .unwrap()
        .total
        .changed = 1;
    assert!(prepare(&bad).is_err());
}
