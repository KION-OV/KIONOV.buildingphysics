use super::*;
#[test]
fn table_a5_and_nonstandard_period() {
    use Kind::*;
    for (kind, f) in [
        (Sealed, 0.5),
        (Plant, 0.5),
        (Leaky, 0.8),
        (Vented, 1.),
        (Open, 1.),
        (Heated, 0.),
        (Conventional, 0.),
        (OtherUse, 0.2),
        (Occasional, 0.5),
    ] {
        let choice = Choice {
            kind,
            ..Default::default()
        };
        assert_eq!(choice.factor().unwrap(), Some(f));
    }
    let mut choice = Choice {
        kind: Individual,
        temperature: Some(14.),
        outside: Some(-4.),
        ..Default::default()
    };
    assert!(choice.check().is_err());
    choice.different_period = true;
    assert_eq!(choice.factor().unwrap(), Some(0.25));
    for (t, e) in [
        (20., -3.),
        (14., 20.),
        (-2., -1.),
        (f64::NAN, -12.),
        (13., f64::NEG_INFINITY),
    ] {
        choice.temperature = Some(t);
        choice.outside = Some(e);
        assert!(choice.check().is_err());
    }
}
#[test]
fn explicit_eligibility_and_renovation() {
    let mut q = Choice {
        kind: Kind::Occasional,
        ..Default::default()
    };
    assert!(q.check().is_err());
    q.intermittent = true;
    assert!(q.check().is_err());
    q.independent = true;
    assert!(q.check().is_ok());
    for k in 0..10 {
        assert_eq!(q.renovation_allowed(k), matches!(k, 3 | 4 | 8));
    }
    q.renovation = true;
    for k in 0..10 {
        assert_eq!(q.renovation_allowed(k), matches!(k, 2 | 3 | 4 | 7 | 8));
    }
    q.kind = Kind::Enclosed;
    assert!(q.check().is_err());
    q.eligible = true;
    assert!(q.check().is_ok() && q.factor().unwrap().is_none());
}
#[test]
#[ignore = "uses the synthetic annual test study"]
fn two_spaces_and_changed_class() -> Result<()> {
    let t = Template::load(None)?;
    let study = Study::open(Path::new(&std::env::var("KIONOV_KH_REFERENCE")?))?;
    let p = &study.project;
    let c = &p.cases[0];
    let mut cfg = Settings::for_case(p, c);
    let id = |i: usize| c.model.zones[i - 1].id.clone();
    cfg.adjacent.insert(
        id(1),
        Choice {
            kind: Kind::Leaky,
            ..Default::default()
        },
    );
    cfg.adjacent.insert(
        id(2),
        Choice {
            kind: Kind::OtherUse,
            ..Default::default()
        },
    );
    let scope = review::scope(p, c, &cfg);
    let out = plan(&t, p, c, &cfg)?;
    let same = out
        .partitions
        .iter()
        .filter(|v| v.source == "I-7")
        .collect::<Vec<_>>();
    assert_eq!(same.len(), 2, "{:?}", out.partitions);
    assert_ne!(same[0].code, same[1].code);
    for link in &same {
        let f = if link.room == Some(1) { 0.8 } else { 0.2 };
        assert_eq!(link.requested, Some(f));
        assert_eq!(
            out.fields[&format!("{FLOOR}!F{}", link.row)].number(),
            Some(f)
        );
    }
    cfg.fields
        .insert(format!("{FLOOR}!F{}", same[0].row), 0.34.into());
    assert!(plan(&t, p, c, &cfg).is_err());
    cfg.fields.clear();
    cfg.adjacent.get_mut(&id(1)).unwrap().kind = Kind::Occasional;
    assert!(validate(c, &cfg).is_err());
    assert_ne!(review::scope(p, c, &cfg), scope);
    cfg.adjacent.remove(&id(2));
    cfg.adjacent.insert(
        id(1),
        Choice {
            kind: Kind::Enclosed,
            eligible: true,
            ..Default::default()
        },
    );
    cfg.gauge = Some(crate::klimahaus::geometry::Gauge {
        foundation: crate::klimahaus::geometry::Foundation::Raft,
        ..Default::default()
    });
    let inv = crate::klimahaus::derive_with(p, c, &cfg)?;
    assert!((inv.totals.contour_m3 - 673.2176352).abs() < 1e-6);
    assert!((inv.totals.net_m3 - 391.2023).abs() < 1e-7);
    assert!(heated(&thermal(c, &cfg).model, 0));
    assert!(!heated(&occupied(c, &cfg).model, 0));
    assert!(heated(&c.model, 0));
    cfg.adjacent.insert("old".into(), Choice::default());
    assert!(validate(c, &cfg).is_err());
    Ok(())
}
