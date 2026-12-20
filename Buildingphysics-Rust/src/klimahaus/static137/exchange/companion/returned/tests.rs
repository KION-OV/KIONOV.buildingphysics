use super::*;

#[test]
fn separate_cell_types_and_tolerance_bands() {
    let states = [
        State::compare(&Value::Empty, &Value::Empty),
        State::compare(&Value::Empty, &Value::from(false)),
        State::compare(&Value::from(false), &Value::from(0.)),
        State::compare(&Value::from("0"), &Value::from(0.)),
        State::compare(&Value::from(100.), &Value::from(100. + 1e-10)),
        State::compare(&Value::from(0.), &Value::from(0.)),
    ];
    let n = Counts::of(states.into_iter());
    assert_eq!(
        (n.total(), n.different, n.empty, n.exact, n.within_tolerance),
        (6, 3, 1, 1, 1)
    );
}

#[test]
fn stored_and_recalculated_values_remain_distinguishable() {
    let r = ResultRow {
        reading: Reading {
            id: "global_cost".into(),
            xlsm: "A!B3".into(),
            de: "Gesamtkosten".into(),
            it: "Costo globale".into(),
            unit: "€",
            calculated: Cell::new(Value::from(4251.789)),
        },
        imported: Cell::new(Value::from(4251.789)),
        stored: Cell::new(Value::from(4251.780)),
        delta: Some(0.),
        state: State::Exact,
        cache: State::Different,
    };
    assert!(r.attention());
    for l in [Lang::De, Lang::It] {
        let [a, b] = r.values(l);
        assert_eq!(a, b);
        let [a, b] = r.cache_values(l);
        assert_ne!(a, b);
    }
    let raw = serde_json::to_value(&r).unwrap();
    assert_eq!(raw["cache"], "different");
    assert_eq!(raw["state"], "exact");
    assert_eq!(raw["imported"]["value"], raw["calculated"]["value"]);
    assert_ne!(raw["imported"]["value"], raw["stored"]["value"]);
}

#[test]
#[ignore = "uses the pinned R-A export, supplement, import and template. No original workbook is needed"]
fn compare_paired_import_without_access_to_the_original() -> Result<()> {
    let t = Template::load(None)?;
    let path = |key: &str| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .with_context(|| key.to_owned())
    };
    let x = path("KIONOV_KH_HEAT_R_EXPORT_A")?;
    let c = path("KIONOV_KH_STUDY_COMPANION")?;
    let imported = path("KIONOV_KH_TEST_PAIRED_IMPORT_R")?;
    let root = path("KIONOV_KH_TEST_DIR")?;
    std::fs::create_dir_all(&root)?;
    let out = root.join("Importkontrolle");
    let r = check(&t, &x, &c, &imported, None, &out, Lang::De)?;
    assert!(!r.original_checked && !r.approved && !r.within_tolerance);
    assert!(r.stored_within_tolerance);
    assert_eq!(r.inputs.total(), 29752);
    assert_eq!((r.inputs.different, r.metrics.different), (135, 8));
    assert_eq!(r.metrics.total(), 154);
    assert_eq!(
        (r.formulas.total.evaluated, r.formulas.total.differences()),
        (811598, 464)
    );
    assert!(r.cached_formulas.matches());
    assert!(
        r.fields
            .iter()
            .any(|v| v.xlsm == proof::SOLAR_AREA && v.provider == Some(Provider::Companion))
    );
    assert!(
        r.results
            .iter()
            .any(|v| v.reading.id == "pv_verification" && v.state == State::Exact)
    );
    // For R-A the PV area is absent but there is no PV requirement. All
    // eight changed metrics are monetary. Nature B has a different rule.
    let mut changed: Vec<_> = r
        .results
        .iter()
        .filter(|v| v.state == State::Different)
        .map(|v| &v.reading.id[..])
        .collect();
    changed.sort_unstable();
    assert_eq!(
        changed,
        [
            "aux_cost",
            "cool_cost",
            "global_cost",
            "heat_cost",
            "light_cost",
            "owner_cost",
            "user_cost",
            "water_cost"
        ]
    );
    let global = r
        .results
        .iter()
        .find(|r| r.reading.id == "global_cost")
        .unwrap();
    assert_eq!(global.cache, State::Exact);
    assert!((global.delta.unwrap() + 108268.34380195962).abs() < 1e-6);
    let mut stale = r.binding;
    stale.export_sha256 = "b".repeat(64);
    let next = root.join("Stale");
    assert!(check(&t, &x, &c, &imported, Some(&stale), &next, Lang::It).is_err());
    assert!(!next.exists());
    assert!(check(&t, &x, &c, &imported, None, &out, Lang::It).is_err());
    Ok(())
}
