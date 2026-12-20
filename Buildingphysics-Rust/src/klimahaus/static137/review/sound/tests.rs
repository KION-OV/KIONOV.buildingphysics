use super::*;
fn check(cfg: &Audit, c: &Case, usage: usize) -> BTreeMap<String, Outcome> {
    cfg.validate().unwrap();
    let mut a = Assess {
        cfg,
        report: Review::default(),
        ref_id: "1367",
    };
    audit(&mut a, c, usage);
    let mut out = BTreeMap::new();
    for q in a.report.checks {
        assert_eq!(q.source, "1367");
        assert!(valid_id(&q.id));
        assert!(
            out.insert(q.id.trim_start_matches("nature-").to_owned(), q.outcome)
                .is_none()
        );
    }
    out
}
fn measurement(c: &Case, n: u32, k: Kind, v: f64) -> Measurement {
    Measurement {
        id: n,
        kind: k,
        room: c.model.zones[0].id.clone(),
        unit: "U1".into(),
        source: if k == Kind::Facade { "AW" } else { "U2" }.into(),
        separate: true,
        night: true,
        open: true,
        exposed: true,
        db: Some(v),
        ..Default::default()
    }
}
#[test]
fn detached_requires_sleeping_room_and_survey() -> Result<()> {
    use Outcome::*;
    let p = Project::new_room("D", 9., 4., 3.)?;
    let c = &p.cases[0];
    let mut m = Audit::default();
    m.measures.insert("facade_db".into(), 44.);
    let r = check(&m, c, 2);
    assert_eq!(r["sound-detached"], Missing);
    assert_eq!(r["sound-facades"], Missing);
    assert_eq!(r["facade_db"], Met);
    let sample = measurement(c, 1, Kind::Facade, 40.);
    m.sound = Survey {
        detached: Some(true),
        facades: vec!["AW".into()],
        samples: vec![sample],
        complete: true,
        ..Default::default()
    };
    let r = check(&m, c, 2);
    assert_eq!(r["sound-facades"], Met);
    assert!(!r.contains_key("sound-floor-0") && !r.contains_key("facade_db"));
    assert_eq!(r["sound"], Document);
    m.sound.samples[0].db = Some(39.99);
    m.sound.samples[0].night = false;
    let r = check(&m, c, 2);
    assert_eq!(r["sound-m1"], Failed);
    assert_eq!(r["sound-m1-site"], Missing);
    assert_eq!(r["sound-facades"], Missing);
    m.sound.samples[0].night = true;
    m.sound.samples[0].open = false;
    assert_eq!(check(&m, c, 2)["sound-m1-site"], Missing);
    m.sound.samples[0].open = true;
    m.sound.samples[0].room = "removed".into();
    assert_eq!(check(&m, c, 2)["sound-m1-site"], Missing);
    m.sound.detached = Some(false);
    assert_eq!(check(&m, c, 2)["sound-floor-0"], Missing);
    Ok(())
}
#[test]
fn thresholds_and_nonresidential_scopes() -> Result<()> {
    use Outcome::*;
    let p = Project::new_room("D", 9., 4., 3.)?;
    let c = &p.cases[0];
    for (usage, bounds) in [
        (2, [40., 50., 50., 58., 32., 35.]),
        (3, [40., 50., 50., 58., 32., 35.]),
        (1, [42., 55., 55., 55., 32., 35.]),
        (6, [40., 55., 55., 53., 28., 33.]),
        (8, [45., 55., 55., 53., 28., 34.]),
    ] {
        let cat = Category::from_usage(usage);
        for (i, k) in KINDS.into_iter().enumerate() {
            let rule = cat.limits(k).unwrap();
            let raw = bounds[i];
            assert_eq!(rule.check(None), Missing);
            if i == 3 && matches!(usage, 6 | 8) {
                assert_eq!(rule.check(Some(1.)), Review);
                assert_eq!(rule.check(Some(90.)), Review);
                continue;
            }
            assert_eq!(rule.check(Some(raw)), Met);
            assert_eq!(
                rule.check(Some(raw + if i < 3 { -0.01 } else { 0.01 })),
                Failed
            );
        }
    }
    for usage in [5, 13, 14, 15, 16] {
        let r = check(&Audit::default(), c, usage);
        assert_eq!(r.len(), 1);
        assert_eq!(r["sound-category"], Exception);
    }
    assert_eq!(check(&Audit::default(), c, 4)["sound-category"], Review);
    assert_eq!(check(&Audit::default(), c, 0)["sound-category"], Missing);
    Ok(())
}
#[test]
fn floor_and_typology_and_plant_coverage_are_independent() -> Result<()> {
    use Outcome::*;
    let p = Project::new_room("D", 9., 4., 3.)?;
    let c = &p.cases[0];
    let mut a = Audit::default();
    a.sound = Survey {
        detached: Some(true), // Invalid for multifamily. Must never suppress floor checks.
        facades: vec!["AW".into(), "Holz".into()],
        sources: vec![Source {
            name: "Lift".into(),
            kind: Kind::Periodic,
        }],
        complete: true,
        samples: KINDS
            .into_iter()
            .enumerate()
            .map(|(i, k)| measurement(c, i as u32 + 1, k, 55.))
            .collect(),
        ..Default::default()
    };
    a.sound.samples[5].common = true;
    a.sound.samples[5].source = "Lift".into();
    let r = check(&a, c, 3);
    assert_eq!(r["sound-facades"], Missing);
    assert_eq!(r["sound-source-1"], Met);
    assert_eq!(r["sound-floor-0"], Met);
    assert_eq!(r["sound-m6"], Failed);
    a.sound.samples[4].unit = "U3".into();
    assert_eq!(check(&a, c, 3)["sound-floor-0"], Missing);
    a.sound.samples[4].unit = "U2".into();
    assert_eq!(check(&a, c, 3)["sound-m5-site"], Missing);
    a.sound.samples[5].kind = Kind::Continuous;
    assert_eq!(check(&a, c, 3)["sound-source-1"], Missing);
    a.sound.samples[1].id = 1;
    assert!(a.validate().is_err());
    Ok(())
}
