use super::*;
fn choice(p: &Project) -> Result<Settings> {
    let mut cfg = Settings::default();
    let mut pick = Selection {
        variant: Some(p.cases[0].name.clone()),
        ..Default::default()
    };
    pick.bind(p, &p.cases[1], &cfg)?;
    cfg.phase = Some(pick);
    Ok(cfg)
}
#[test]
fn no_implicit_demolition_and_no_stale_assignment() -> Result<()> {
    let mut p = Project::sample();
    assert!(prepare(&p, &p.cases[1], &Settings::default())?.is_none());
    let cfg = choice(&p)?;
    let check = prepare(&p, &p.cases[1], &cfg)?.unwrap();
    assert!((check.added.wall_m3 - 0.036).abs() < 1e-8);
    assert!((check.removed.wall_m3 - 0.144).abs() < 1e-8);
    assert!(prepare(&p, &p.cases[0], &cfg).is_err());
    let stamp = static137::stamp(&p, &p.cases[1], &cfg);
    p.cases[0].model.revision.push('b');
    assert!(prepare(&p, &p.cases[1], &cfg).is_err());
    assert_ne!(stamp, static137::stamp(&p, &p.cases[1], &cfg));
    Ok(())
}
#[test]
fn replace_existing_window_only_once() -> Result<()> {
    let mut p = Project::sample();
    p.cases[1].model = p.cases[0].model.clone();
    let mut cfg = choice(&p)?;
    cfg.phase.as_mut().unwrap().replace.insert("F-21".into());
    let r = prepare(&p, &p.cases[1], &cfg)?.unwrap();
    assert_eq!(r.removed.wall_m3, 0.);
    assert_eq!(r.added.wall_m3, 0.);
    assert!((r.added.opening_m2 - 3.).abs() < 1e-8);
    assert!((r.removed.opening_m2 - 3.).abs() < 1e-8);
    Ok(())
}
#[test]
fn native_snapshot_requires_consistent_hosts() -> Result<()> {
    let p = Project::sample();
    let mut baseline = Baseline::capture(&p.cases[0])?;
    assert!(!Baseline::parse(&serde_json::to_value(&baseline)?)?.empty());
    let target = baseline.0[0]
        .doc
        .items
        .iter_mut()
        .find(|q| !q.wall())
        .unwrap();
    target.host = 0;
    assert!(Baseline::parse(&serde_json::to_value(&baseline)?).is_err());
    Ok(())
}
#[test]
fn partially_overlapping_walls_are_split() -> Result<()> {
    let p = Project::sample();
    let single = |id: u32, x: f64, end: f64, thick: f64| {
        Baseline(vec![Floor {
            uid: "storey/0".into(),
            z: 0.,
            doc: model::Doc {
                items: vec![Part {
                    id,
                    kind: "wall".into(),
                    a: Pt { x, y: 0. },
                    b: Pt { x: end, y: 0. },
                    height: 3.,
                    thick,
                    sill: 0.,
                    host: 0,
                    back_swing: false,
                    assembly: String::new(),
                }],
            },
            keys: [(id, format!("item/{id}"))].into(),
        }])
    };
    let r = compare::run(
        &Selection::default(),
        &p.cases[1],
        &single(1, 0., 5., 0.3),
        &single(2, 7., 1., 0.4),
    )?;
    assert!((r.retained.wall_m3 - 3.6).abs() < 1e-8);
    assert!((r.removed.wall_m3 - 0.9).abs() < 1e-8);
    assert!((r.added.wall_m3 - 3.6).abs() < 1e-8);
    assert!(r.review.contains("W-2"));
    Ok(())
}
