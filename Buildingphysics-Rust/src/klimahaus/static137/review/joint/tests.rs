use super::*;
use Outcome::{Exception, Failed, Met, Missing, Review as Pending};
use assessment::thermal;
pub(super) fn sample() -> (Summary, Link, Proof) {
    (
        Summary {
            checks_active: true,
            repair: false,
            gold: false,
            zone: "E".into(),
            coldest: Some(-2.),
            soil: None,
            ventilation: false,
            ventilation_capacity: None,
            heated_volume: Some(100.),
            balance: None,
            rows: vec![],
        },
        Link {
            id: "J-0001".into(),
            detail: "KH-11-001".into(),
            slab_key: None,
            plan_label: String::new(),
            token: "a".repeat(64),
            place: "b".repeat(64),
            kind: Kind::Sill,
            zones: vec![1],
            parts: vec!["W-1".into(), "F-1".into()],
            metres: 1.,
            ground: false,
            unheated: false,
            psi: Some(1.),
            origin: Origin::Fallback,
            source: String::new(),
            row: Some(12),
            resolution: None,
        },
        Proof {
            method: Method::Fem,
            reference: "test".into(),
            surface: Some(12.6),
            interior: Some(20.),
            exterior: Some(-2.),
            rsi: Some(0.25),
            rse: Some(0.04),
            validated: true,
            ..Default::default()
        },
    )
}
#[test]
fn threshold_and_gold() {
    let (mut s, q, mut d) = sample();
    let o = seals::Opening {
        special_sill: true,
        ..Default::default()
    };
    assert_eq!(
        thermal(&s, &q, &d, None, false, &mut vec![]),
        (Failed, Some(17.))
    );
    assert_eq!(
        thermal(&s, &q, &d, Some(&o), false, &mut vec![]),
        (Met, Some(12.6))
    );
    s.ventilation = true;
    s.gold = true;
    assert_eq!(
        thermal(&s, &q, &d, Some(&o), false, &mut vec![]),
        (Failed, Some(17.))
    );
    d.surface = Some(17.);
    assert_eq!(thermal(&s, &q, &d, Some(&o), false, &mut vec![]).0, Met);
    d.exterior = Some(-16.);
    assert_eq!(thermal(&s, &q, &d, None, false, &mut vec![]).0, Pending);
    d.exterior = Some(-2.);
    d.rsi = Some(0.13);
    assert_eq!(thermal(&s, &q, &d, None, false, &mut vec![]).0, Pending);
    d.face = Face::Horizontal;
    assert_eq!(thermal(&s, &q, &d, None, false, &mut vec![]).0, Met);
    d.method = Method::Catalogue;
    d.surface = None;
    d.comparable = true;
    assert_eq!(thermal(&s, &q, &d, None, false, &mut vec![]).0, Missing);
}
#[test]
fn zone_f_and_existing() {
    let (mut s, q, mut d) = sample();
    s.zone = "F".into();
    let o = seals::Opening {
        special_sill: true,
        ..Default::default()
    };
    assert_eq!(thermal(&s, &q, &d, Some(&o), false, &mut vec![]).0, Met);
    s.repair = true;
    assert_eq!(thermal(&s, &q, &d, Some(&o), false, &mut vec![]).0, Missing);
    d.work = Work::Renovated;
    assert_eq!(thermal(&s, &q, &d, Some(&o), false, &mut vec![]).0, Failed);
    d.impossible = true;
    d.best_practice = true;
    assert_eq!(thermal(&s, &q, &d, None, false, &mut vec![]).0, Exception);
    s.zone = "E".into();
    d.surface = Some(9.5);
    d.relative_humidity = Some(45.);
    assert_eq!(
        thermal(&s, &q, &d, None, true, &mut vec![]),
        (Exception, Some(9.5))
    );
    assert_eq!(thermal(&s, &q, &d, None, false, &mut vec![]).0, Failed);
    d.surface = Some(9.499);
    assert_eq!(thermal(&s, &q, &d, None, true, &mut vec![]).0, Failed);
    d.surface = Some(9.5);
    d.work = Work::New;
    assert_eq!(thermal(&s, &q, &d, None, true, &mut vec![]).0, Failed);
}
#[test]
fn active_protection_must_be_controlled() {
    let (mut s, q, mut d) = sample();
    d.method = Method::Electric;
    d.sensor = Some(true);
    d.watts_per_m = Some(15.);
    assert_eq!(thermal(&s, &q, &d, None, false, &mut vec![]).0, Pending);
    s.repair = true;
    d.work = Work::Renovated;
    assert_eq!(thermal(&s, &q, &d, None, false, &mut vec![]).0, Exception);
    d.watts_per_m = Some(15.001);
    assert_eq!(thermal(&s, &q, &d, None, false, &mut vec![]).0, Failed);
    d.watts_per_m = Some(12.);
    d.sensor = Some(false);
    assert_eq!(thermal(&s, &q, &d, None, false, &mut vec![]).0, Failed);
    d.method = Method::Water;
    assert_eq!(thermal(&s, &q, &d, None, false, &mut vec![]).0, Exception);
}
#[test]
fn per_place_overrides_a_family() {
    let (_, q, mut d) = sample();
    let mut s = Survey::default();
    s.types.insert(q.token.clone(), d.clone());
    assert_eq!(s.proof(&q), d);
    d.reference = "Other".into();
    s.places.insert(q.place.clone(), d.clone());
    assert_eq!(s.proof(&q), d);
    assert!(s.validate().is_ok());
    s.types.insert("KH-11-001".into(), d);
    assert!(s.validate().is_err());
}
