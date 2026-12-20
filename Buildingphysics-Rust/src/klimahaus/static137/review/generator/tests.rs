use super::*;
fn check(d: &Reading, name: &str) -> Option<Outcome> {
    d.checks
        .iter()
        .find(|f| f.id == format!("gen-{}-{name}", d.id))
        .unwrap()
        .outcome
}
#[test]
fn applied_once_and_by_temperature() {
    let q = Choice {
        rated: Some(30.),
        source: Source::Raw,
        fan: Some(true),
        warm: Some(8.),
        cold: Some(8.),
        cools: Some(true),
        cooling: Some(5.),
        ..Default::default()
    };
    let c = Summary {
        repair: true,
        zone: "F".into(),
        ..Default::default()
    };
    let mut r = Reading {
        kind: Kind::Electric,
        sink: Sink::Water,
        medium: Medium::Air,
        rated: q.rated,
        dhw: Some(true),
        ..Default::default()
    };
    for (a, b, raw) in [
        (7., 55., 1.9),
        (-7., 55., 2.2),
        (-7., 35., 3.),
        (7., 35., 6.),
    ] {
        r.points.push(Point {
            source: Some(a),
            delivery: Some(b),
            input: Some(raw),
            effective: Some(raw * read::factor(q.source)),
            address: "test".into(),
        });
    }
    pump::check(&mut r, &q, &c);
    assert_eq!(check(&r, "nominal"), Some(Outcome::Met));
    assert_eq!(check(&r, "cold"), Some(Outcome::Failed));
    assert_eq!(check(&r, "frost"), Some(Outcome::Met));
    assert_eq!(check(&r, "hot"), Some(Outcome::Missing));
    assert_eq!(check(&r, "cooling"), Some(Outcome::Met));
    assert_eq!(check(&r, "derating"), Some(Outcome::Review));
    assert_eq!(check(&r, "compressor"), None);
    assert_eq!(read::factor(Source::Adjusted), 1.);
}
#[test]
fn boiler_strict_and_advice() {
    let q = Choice {
        full: Some(97.),
        part: Some(94.01),
        modulating: Some(true),
        ..Default::default()
    };
    let mut d = Reading {
        kind: Kind::GasCondensing,
        rated: Some(100.),
        dhw: Some(false),
        supply: Some(45.),
        back: Some(60.),
        mono: Some(true),
        shutter: Some(true),
        ..Default::default()
    };
    combustion::boiler(&mut d, &q);
    assert_eq!(check(&d, "full"), Some(Outcome::Failed));
    assert_eq!(check(&d, "part"), Some(Outcome::Met));
    assert_eq!(check(&d, "control"), Some(Outcome::Failed));
    assert_eq!(check(&d, "return"), None);
}
#[test]
fn biomass_basis_and_bunker() {
    for (kind, p, efficiency, pass) in [
        (Kind::Stove, 30., 85., true),
        (Kind::Biomass, 500., 89., false),
        (Kind::Biomass, 501., 89., true),
    ] {
        let mut d = Reading {
            kind,
            rated: Some(p),
            ..Default::default()
        };
        let q = Choice {
            full: Some(efficiency),
            bunker: Some(0.9 * p),
            ..Default::default()
        };
        combustion::biomass(&mut d, &q, true, false);
        assert_eq!(check(&d, "full"), Some(passed(pass)));
        assert_eq!(check(&d, "bunker"), Some(Outcome::Failed));
        d.checks.clear();
        combustion::biomass(&mut d, &q, false, true);
        assert_eq!(check(&d, "bunker"), None);
    }
}
#[test]
fn reject_invalid_dates_and_identifiers() {
    for (k, date, ok) in [
        ("K1", "2024-02-29", true),
        ("K2", "2025-02-29", false),
        ("X-1", "", true),
        ("X-001", "", false),
        ("WP", "", false),
    ] {
        let mut s = Survey::default();
        s.units.insert(
            k.into(),
            Choice {
                installed: date.into(),
                ..Default::default()
            },
        );
        assert_eq!(s.validate().is_ok(), ok);
    }
}

#[test]
fn optional_firing_does_not_invalidate_previous_studies() {
    let old: Choice = serde_json::from_str("{\"rated\": 20}").unwrap();
    let mut shape = serde_json::to_value(&old).unwrap();
    assert!(shape.get("firing").is_none());
    shape["firing"] = serde_json::json!(22.);
    let new: Choice = serde_json::from_value(shape.clone()).unwrap();
    assert_eq!(new.firing, Some(22.));
    assert_eq!(serde_json::to_value(&new).unwrap(), shape);
}
