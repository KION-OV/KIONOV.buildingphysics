use super::*;
#[test]
fn exact_variant_only_no_implicit_first_case() {
    let mut p = Project::sample();
    p.cases.truncate(1);
    let id = format!("{GENERAL}!E13");
    // Only the original demonstration ID uses a shortened default title.
    p.uid = "DEMO-HUELLE-6".into();
    p.name = "Haus am Hof · Projekt".into();
    p.cases[0].kh_static = None;
    let title = format!("KIONOV Haus am Hof {}", p.cases[0].name);
    assert!(select(&p, &title).is_ok());
    let full = format!("KIONOV {} {}", p.name, p.cases[0].name);
    assert!(select(&p, &full).is_err());
    p.uid = "FOLGEPROJEKT".into();
    assert!(select(&p, &full).is_ok());
    assert!(select(&p, &title).is_err());
    p.uid = "DEMO-HUELLE-6".into();
    p.cases[0].kh_static = Some(Settings::default());
    assert!(select(&p, &full).is_ok());
    assert!(select(&p, &title).is_err());
    let mut s = Settings::default();
    s.fields.insert(id.clone(), Input::from("Haus A"));
    p.cases[0].kh_static = Some(s.clone());
    assert!(select(&p, &title).is_err());
    let mut second = p.cases[0].clone();
    second.name = "B".to_owned();
    p.cases.push(second);
    assert!(select(&p, "Haus A").is_err());
    s.fields.insert(id.clone(), Input::from("Haus B"));
    p.cases[1].kh_static = Some(s.clone());
    assert_eq!(select(&p, "Haus B").unwrap().name, "B");
    assert!(select(&p, "haus b").is_err());
    assert!(select(&p, "Haus B ").is_err());
    s.fields.insert(id, Input::from(1.0));
    p.cases[1].kh_static = Some(s);
    assert!(select(&p, "1").is_err());
}

#[test]
fn keep_sub_tolerance_deltas_but_never_coerce_types() {
    use State::*;
    let d = Row::new("x", Value::from(95.32959999999999), Value::from(95.3296));
    assert_eq!(d.state, WithinTolerance);
    assert!(d.delta.unwrap() > 0.);
    assert_eq!(d.values(Lang::De), ["95,32959999999999", "95,3296"]);
    let z = Value::from(0.);
    let cases = [
        (z.clone(), z.clone(), Exact),
        (z.clone(), Value::from(2e-8), Different),
        (Value::from(1e7), Value::from(1e7 + 0.0009), WithinTolerance),
        (z.clone(), Value::from(false), Different),
        (z.clone(), Value::from("0"), Different),
        (Value::Empty, z, Different),
        (Value::Empty, Value::from(""), Different),
        (Value::Empty, Value::Empty, Empty),
        (Value::from(""), Value::from(""), Empty),
    ];
    let rows: Vec<_> = cases
        .into_iter()
        .map(|(a, b, expect)| {
            let r = Row::new("S!K4", a, b);
            assert_eq!(r.state, expect);
            r
        })
        .collect();
    let totals = Counts::from_rows(&rows);
    assert_eq!(
        (
            totals.exact,
            totals.different,
            totals.empty,
            totals.within_tolerance
        ),
        (1, 5, 2, 1)
    );
}

#[test]
fn repeated_height_requires_review_on_both_platforms() {
    for l in [Lang::De, Lang::It] {
        let x =
            super::super::output::height_notice(l, Elevation::new(Some(262.), Some(262.))).unwrap();
        assert!(x.contains("524") && x.contains("G18"));
        assert!(
            super::super::output::height_notice(l, Elevation::new(Some(262.), Some(0.))).is_none()
        );
        assert!(
            super::super::output::height_notice(l, Elevation::new(Some(1520.), Some(-100.)))
                .is_none()
        );
    }
}

#[test]
fn strict_study_envelope() {
    let file = store::local().join(format!("{}-missing.kionovbp", store::unique()));
    assert!(read_study(&file).is_err());
    assert!(read_study(Path::new("plan.json")).is_err());
}

#[test]
#[ignore = "uses the pinned saved study, companion and local 1.3.7 template without Excel"]
fn study_and_full_pair_are_independent() -> Result<()> {
    let t = Template::load(None)?;
    let path = |s: &str| {
        std::env::var_os(s)
            .map(PathBuf::from)
            .with_context(|| s.to_owned())
    };
    let study = path("KIONOV_KH_STUDY_R")?;
    let x = path("KIONOV_KH_HEAT_R_EXPORT_A")?;
    let json = path("KIONOV_KH_STUDY_COMPANION")?;
    let dir = path("KIONOV_KH_TEST_DIR")?;
    std::fs::create_dir_all(&dir)?;
    let out = dir.join("Studie");
    let r = check(&t, &study, &x, &json, None, &out, Lang::De)?;
    assert_eq!(r.study_fields, 1051);
    assert!(!r.approved);
    assert_eq!(r.formulas.total.evaluated, 811598);
    assert_eq!(r.results.len(), 154);
    assert_eq!(r.project, "KIONOV Hof R Solar A");
    assert_eq!(r.inputs.within_tolerance, 7);
    assert_eq!(r.inputs.different, 0);
    assert_eq!(r.metrics.different, 0);
    assert_eq!(r.metrics.same_error + r.metrics.empty, 0);
    assert!(r.study_annual_complete);
    assert!(r.within_tolerance);
    println!(
        "BP-STUDY-PAIR {} {} {} {} {}",
        r.fields.len(),
        r.inputs.within_tolerance,
        r.metrics.within_tolerance,
        r.formulas.total.rounded,
        r.formulas.total.differences()
    );
    let mut wrong = r.binding.clone();
    wrong.companion_sha256 = "b".repeat(64);
    let invalid = dir.join("Wrong");
    assert!(check(&t, &study, &x, &json, Some(&wrong), &invalid, Lang::It).is_err());
    assert!(!invalid.exists());
    assert!(check(&t, &study, &x, &json, None, &out, Lang::It).is_err());
    Ok(())
}
