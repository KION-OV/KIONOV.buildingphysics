use super::*;
#[test]
fn overhang_ratio_and_winter_orientation() {
    let mut m = Device {
        kind: Kind::Projection,
        top: Projection {
            depth: 2.5,
            gap: 0.25,
        },
        ..Default::default()
    };
    assert_eq!(m.winter(Some(4), 1., 2.), Some(false));
    m.top.depth += 0.001;
    for dir in 0..8 {
        assert_eq!(m.winter(Some(dir), 1., 2.), Some((2..=6).contains(&dir)));
    }
    assert_eq!(m.winter(None, 1., 2.), None);
    m.top = Projection::default();
    m.left = Projection {
        depth: 1.02,
        gap: 0.,
    };
    assert_eq!(m.winter(Some(3), 1., 3.), Some(true));
    assert_eq!(m.winter(Some(3), 1.2, 3.), Some(false));
    assert_eq!(
        [0., 22.49, 22.5, -45., 315., 337.51, 360.].map(direction),
        [0, 0, 1, 7, 7, 0, 0]
    );
}
#[test]
fn invalid_properties_block_the_transfer() {
    let mut m = Device {
        kind: Kind::Exterior,
        transmission: Some(0.7),
        absorption: Some(0.31),
        ..Default::default()
    };
    assert!(m.validate(1).is_err());
    m.absorption = Some(0.3);
    assert!(m.validate(1).is_ok());
    m.kind = Kind::Fixed;
    assert!(m.validate(1).is_err());
    m = Device {
        kind: Kind::Fixed,
        gtot: Some(1.001),
        ..Default::default()
    };
    assert!(m.validate(1).is_err());
}

fn sample(d: &Device) -> Entry {
    Entry {
        id: 1,
        zone: 1,
        row: Some(47),
        direction: Some(4),
        azimuth: Some(180.),
        kind: d.kind,
        winter_shade: Some(false),
        g: Some(0.5),
        closed: d.gtot,
        winter: Some(0.45),
        summer: Some(0.22),
        limit: d.kind.limit(),
        outcome: Outcome::Missing,
        requirement: Outcome::Missing,
        reasons: Vec::new(),
    }
}
#[test]
fn system_test_and_application_are_independent() {
    use Outcome::{Exception, Failed, Met, Missing};
    let mut m = Device {
        kind: Kind::Sealed,
        gtot: Some(0.2),
        sealed: Sealed {
            panes: Some(3),
            coating: Coating::ThreeFive,
            outer_g: None,
            warm_edge: Some(true),
            reflection: Some(0.8),
            lab: Some(true),
            monitored: Some(true),
        },
        ..Default::default()
    };
    let run = |m: &Device| {
        let mut e = sample(m);
        assessment::qualify(&mut e, m, true, Some(0.5));
        e
    };
    assert_eq!(run(&m).outcome, Met);
    m.sealed.coating = Coating::TwoFive;
    assert_eq!(run(&m).outcome, Missing);
    m.sealed.outer_g = Some(0.4);
    assert_eq!(run(&m).outcome, Met);
    m.sealed.panes = Some(2);
    m.sealed.reflection = Some(0.7999);
    m.sealed.lab = Some(false);
    let mut e = run(&m);
    assert_eq!(e.outcome, Failed);
    assert_eq!(e.reasons, ["panes", "reflection", "lab"]);
    assert_eq!(
        assessment::application(true, false, Some(false), &e, &m),
        Missing
    );
    m.replaced = Some(false);
    assert_eq!(
        assessment::application(true, false, Some(false), &e, &m),
        Exception
    );
    assert_eq!(
        assessment::application(false, false, Some(false), &e, &m),
        Failed
    );
    e.direction = Some(0);
    assert_eq!(
        assessment::application(false, false, Some(false), &e, &m),
        Exception
    );
    e.direction = Some(7);
    assert_eq!(
        assessment::application(false, false, Some(false), &e, &m),
        Failed
    );
    assert_eq!(
        assessment::application(false, false, Some(true), &e, &m),
        Exception
    );
    assert_eq!(
        assessment::application(false, true, Some(false), &e, &m),
        Exception
    );
}
#[test]
fn projection_requires_separate_proof() {
    use Outcome::{Exception, Failed, Met, Missing};
    let mut d = Device {
        kind: Kind::Projection,
        top: Projection {
            depth: 3.,
            gap: 0.1,
        },
        ..Default::default()
    };
    let run = |d: &Device, det: bool, u: f64| {
        let mut e = sample(d);
        e.summer = Some(u);
        assessment::qualify(&mut e, d, det, Some(0.5));
        e.outcome
    };
    assert_eq!(run(&d, false, 0.2), Missing);
    assert_eq!(run(&d, true, 0.22), Met);
    assert_eq!(run(&d, true, 0.22001), Failed);
    d.obstruction = Projection { depth: 3., gap: 2. };
    assert_eq!(run(&d, true, 0.2), Missing);
    for (cold, below, substitute, status) in [
        (false, Some(true), false, Met),
        (false, Some(false), false, Failed),
        (true, Some(false), false, Exception),
        (false, Some(false), true, Exception),
        (false, None, true, Missing),
    ] {
        assert_eq!(assessment::cooling(cold, below, substitute), status);
    }
}
