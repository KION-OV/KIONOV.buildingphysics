use super::*;
#[test]
fn nature_flow_rounds_the_design_once_and_keeps_reference_capacity_separate() {
    let v = Reading {
        number: 1,
        kind: Kind::Central,
        volume: Some(439.6031000000001),
        flow: Some(160.),
        count: Some(1.),
        maximum: Some(300.),
        reference: Some(210.),
        ..Default::default()
    };
    let x = v.nature_flow().unwrap();
    assert!((x.minimum - 175.84124).abs() < 1e-8);
    assert!((x.shortfall - 15.84124).abs() < 1e-8);
    assert_eq!(x.effective_reference, Some(210.));
    assert_eq!(x.trial_gross, Some(176.));
    let mut met = v.clone();
    met.flow = Some(176.);
    let y = met.nature_flow().unwrap();
    assert_eq!(y.shortfall, 0.);
    assert_eq!(y.trial_gross, None);
    met.volume = Some(440.);
    met.flow = Some(175.99);
    assert_eq!(met.nature_flow().unwrap().trial_gross, Some(176.));
}

#[test]
fn nature_flow_compares_only_effective_flows_for_alternating_groups() {
    let v = Reading {
        number: 2,
        kind: Kind::Alternating,
        count: Some(4.),
        volume: Some(201.25),
        flow: Some(60.),
        reference: Some(45.),
        maximum: Some(70.),
        ..Default::default()
    };
    let p = v.nature_flow().unwrap();
    assert_eq!(p.minimum, 80.5);
    assert_eq!(p.shortfall, 20.5);
    assert_eq!(p.effective_reference, Some(90.));
    assert_eq!(p.trial_gross, Some(161.));
    for (count, reference, maximum) in [
        (Some(1.), Some(180.), Some(300.)),
        (Some(4.), Some(40.), Some(70.)),
        (Some(4.), Some(45.), Some(64.)),
        (Some(4.), None, Some(70.)),
        (Some(4.), Some(45.), None),
        (Some(4.5), Some(45.), Some(70.)),
        (None, Some(45.), Some(70.)),
    ] {
        let x = Reading {
            count,
            reference,
            maximum,
            ..v.clone()
        };
        assert_eq!(x.nature_flow().unwrap().trial_gross, None);
    }
    for volume in [Some(0.), Some(-1.), Some(f64::NAN), None] {
        assert!(
            Reading {
                volume,
                ..v.clone()
            }
            .nature_flow()
            .is_none()
        );
    }
    for flow in [Some(0.), Some(-1.), Some(f64::INFINITY), None] {
        assert!(Reading { flow, ..v.clone() }.nature_flow().is_none());
    }
}

#[test]
#[ignore = "uses the public agency list from a local file"]
fn public_device_tables() -> Result<()> {
    let p = std::env::var("KIONOV_KH_VMC")?;
    let list = Catalogue::read(Path::new(&p))?;
    println!(
        "VMC {} products {} points {:?}",
        list.products,
        list.points.len(),
        list.skipped
    );
    assert_eq!(list.products, 148);
    let t = Template::load(None)?;
    let study = Study::open(Path::new(&std::env::var("KIONOV_KH_REFERENCE")?))?;
    let c = &study.project.cases[0];
    let cfg = Settings::for_case(&study.project, c);
    let base = plan(&t, &study.project, c, &cfg)?;
    assert_eq!(list.points.len(), 359);
    for p in &list.points {
        let mut settings = cfg.clone();
        let hp = p.kind == Kind::Pump;
        let key = if hp { 4 } else { 1 };
        let row = services::VENT_ROWS[key - 1];
        let mut out = base.clone();
        settings.audit.mechanical.devices.insert(
            key as u8,
            Unit {
                kind: p.kind,
                source: Source::Catalogue,
                point: Some(p.clone()),
                ..Default::default()
            },
        );
        feed::apply(&t, &mut out, &settings, c)?;
        let addr = |col: char, n: u32| format!("{AIR}!{col}{}", row + n);
        let id = format!("{AIR}!E{}", row - 1);
        assert_eq!(out.fields[&id].display(), p.title);
        assert_eq!(
            out.fields[&addr('G', if hp { 10 } else { 5 })].number(),
            Some(p.specific)
        );
        assert_eq!(
            out.fields[&addr('G', if hp { 4 } else { 2 })].number(),
            p.recovery
        );
        if hp {
            for (i, pair) in p.heat.unwrap().iter().enumerate() {
                assert_eq!(out.fields[&addr('E', 7 + i as u32)].number(), Some(pair[0]));
                assert_eq!(out.fields[&addr('G', 7 + i as u32)].number(), Some(pair[1]));
            }
        } else {
            assert_eq!(out.fields[&addr('G', 4)].number(), p.latent);
        }
        let q = settings.audit.capacity(key - 1, false);
        assert_eq!(q, Some(p.reference));
        assert_eq!(
            flow::available(&settings.audit, key - 1, Some(2.)),
            Some(p.reference * p.kind.factor() * 2.)
        );
    }
    assert!(list.skipped.is_empty());
    for kind in [
        Kind::Central,
        Kind::Continuous,
        Kind::Alternating,
        Kind::Pump,
    ] {
        let group = list
            .points
            .iter()
            .filter(|p| p.kind == kind)
            .collect::<Vec<_>>();
        assert!(!group.is_empty());
        assert!(group.iter().all(|p| p.reference > 0. && p.specific > 0.));
        if kind == Kind::Pump {
            assert!(group.iter().all(|p| p.heat.is_some()));
        }
    }
    Ok(())
}

fn state(v: &Reading, code: &str) -> Option<Outcome> {
    v.checks
        .iter()
        .find(|f| f.id == format!("vmc-{}-{code}", v.number))
        .and_then(|f| f.outcome)
}
fn run(g: &Summary, q: &Unit, stage: Stage) -> Reading {
    let p = Project::new_room("D", 9., 4., 3.).unwrap();
    let mut v = Reading {
        stage,
        number: 1,
        kind: q.kind(),
        source: q.source,
        count: Some(2.),
        flow: Some(120.),
        volume: Some(200.),
        hours: Some(12.),
        expected: q.expected(g.usage),
        recovery: Some(60.),
        specific: Some(0.36),
        bypass: Some(false),
        ..Default::default()
    };
    v.evaluate(g, q, &p.cases[0], true, &Audit::default());
    v
}
#[test]
fn existing_non_residential_retrofits() {
    let g = Summary {
        usage: 1,
        ..Default::default()
    };
    let mut q = Unit {
        kind: Kind::Central,
        previous_recovery: Some(false),
        bypass: Some(true),
        ..Default::default()
    };
    for (cross, point, state_) in [
        (true, 79.99, Outcome::Failed),
        (true, 80., Outcome::Met),
        (false, 59.9, Outcome::Failed),
        (false, 60., Outcome::Met),
    ] {
        q.counter_cross = Some(cross);
        q.balanced_point = Some(point);
        let v = run(&g, &q, Stage::Retained);
        assert_eq!(state(&v, "balanced-point"), Some(state_));
        assert_eq!(state(&v, "retrofit"), Some(Outcome::Met));
        assert_eq!(state(&v, "energy"), Some(Outcome::Missing));
        assert_eq!(state(&v, "hours"), Some(Outcome::Met));
    }
    q.previous_recovery = Some(true);
    q.recovery_checked = Some(false);
    let v = run(&g, &q, Stage::Retained);
    assert_eq!(state(&v, "operational"), Some(Outcome::Failed));
    assert_eq!(state(&v, "balanced-point"), None);
    assert_eq!(state(&v, "retrofit"), None);
}
#[test]
fn normal_operation_and_climate_exception() {
    let mut q = Unit {
        kind: Kind::Central,
        bypass: Some(false),
        levels: Some(3),
        ..Default::default()
    };
    assert_eq!(q.expected(1), Some(12.));
    assert_eq!(q.expected(2), Some(24.));
    assert_eq!(q.expected(15), Some(8.));
    assert_eq!(q.expected(16), None);
    let mut group = Summary {
        new: true,
        dwelling: true,
        zone: "E".into(),
        usage: 2,
        ..Default::default()
    };
    let v = run(&group, &q, Stage::Installed);
    assert_eq!(state(&v, "bypass"), Some(Outcome::Failed));
    assert_eq!(state(&v, "levels"), Some(Outcome::Met));
    assert_eq!(state(&v, "hours"), Some(Outcome::Failed));
    group.zone = "F".into();
    q.hours = Hours::Sensors;
    assert_eq!(
        state(&run(&group, &q, Stage::Installed), "hours"),
        Some(Outcome::Missing)
    );
    q.sensors = Some(true);
    let v = run(&group, &q, Stage::Installed);
    assert_eq!(state(&v, "bypass"), None);
    assert_eq!(state(&v, "hours"), Some(Outcome::Met));
    q.kind = Kind::Continuous;
    q.opposed = Some(false);
    let v = run(&group, &q, Stage::Installed);
    assert_eq!(state(&v, "lamellae"), Some(Outcome::Failed));
    assert_eq!(Kind::Continuous.fallback(), Some((50., 30.)));
    assert_eq!(Kind::Alternating.fallback(), Some((20., 20.)));
}
#[test]
fn building_coverage_and_no_duplicate_room() {
    let mut g = Summary {
        new: true,
        dwelling: true,
        usage: 3,
        units: Some(4),
        rows: vec![Reading {
            count: Some(2.),
            kind: Kind::Central,
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut q = Survey {
        equipped: Some(2),
        all_building: Some(false),
        ..Default::default()
    };
    g.coverage(&q);
    assert!(g.checks.is_empty());
    q.all_building = Some(true);
    g.coverage(&q);
    assert_eq!(g.checks[0].outcome, Some(Outcome::Failed));
    g.checks.clear();
    g.new = false;
    g.coverage(&q);
    assert!(g.checks.is_empty());
    let d = Unit {
        kind: Kind::Alternating,
        zones: BTreeSet::from(["r1".into()]),
        ..Default::default()
    };
    q.devices.insert(1, d.clone());
    assert!(q.validate().is_ok());
    q.devices.insert(2, d);
    assert!(q.validate().is_err());
    q.devices.remove(&2);
    q.devices.get_mut(&1).unwrap().kind = Kind::Pump;
    assert!(q.validate().is_err());
}
