use super::*;
fn review_case(indoor: Indoor, n: f64, fans: usize) -> BTreeMap<String, Outcome> {
    let cfg = Audit {
        indoor,
        ..Default::default()
    };
    cfg.validate().unwrap();
    let mut a = Assess {
        cfg: &cfg,
        report: Review::default(),
        ref_id: "1367",
    };
    audit(&mut a, true, Some(n), fans);
    let mut map = BTreeMap::new();
    for q in a.report.checks {
        assert!(valid_id(&q.id));
        assert_eq!(q.source, "1367");
        assert!(map.insert(q.id, q.outcome).is_none());
    }
    map
}
#[test]
fn product_and_room_thresholds() {
    use limits::*;
    assert_eq!(ROOM.len(), 20);
    assert_eq!(LIQUID.len(), 15);
    for list in [ROOM, LIQUID] {
        let mut keys = BTreeSet::new();
        for &r in list {
            assert!(keys.insert(r.code));
            assert_eq!(r.evaluate(None), Outcome::Missing);
            assert_eq!(r.evaluate(Some(Reading::Value(r.max))), Outcome::Failed);
            assert_eq!(r.evaluate(Some(Reading::Under { lt: r.max })), Outcome::Met);
            assert_eq!(
                r.evaluate(Some(Reading::Under { lt: r.max + 1. })),
                Outcome::Review
            );
        }
    }
    for method in Category::Wood.methods() {
        let r = product(Category::Wood, *method)[0];
        assert_eq!(r.evaluate(Some(Reading::Value(r.max))), Outcome::Met);
        assert_eq!(
            r.evaluate(Some(Reading::Value(r.max + 0.001))),
            Outcome::Failed
        );
    }
    let tvoc = product(Category::Insulation, Method::Air)[1];
    assert_eq!(tvoc.max, 300.);
    assert_eq!(tvoc.evaluate(Some(Reading::Value(300.))), Outcome::Met);
    assert_eq!(
        Reading::parse("< 0,25").unwrap(),
        Some(Reading::Under { lt: 0.25 })
    );
    for v in ["-3", "NaN", "inf", "<<1", "<0", "abc", "0,4.0"] {
        assert!(Reading::parse(v).is_err());
    }
}
#[test]
fn routes_and_age() {
    use products::recent;
    assert_eq!(recent(date("2024-02-29"), date("2027-02-28")), Some(true));
    assert_eq!(recent(date("2024-02-29"), date("2027-03-01")), Some(false));
    assert_eq!(recent(date("2026-03-02"), date("2026-03-01")), Some(false));
    assert_eq!(recent(None, date("2026-03-01")), None);
    let mut list = Indoor {
        alternating: BTreeSet::new(),
        submitted: "2026-02-01".into(),
        start: "2026-02-01".into(),
        assessment: "2026-12-11".into(),
        products: vec![Product {
            id: 1,
            name: "W1".into(),
            category: Category::Liquid,
            issued: "2023-12-11".into(),
            values: BTreeMap::from([("75-07-0".into(), Reading::Value(150.))]),
            ..Default::default()
        }],
        units: vec![
            Unit {
                id: 1,
                name: "EG".into(),
                route: Route::Products,
                products: BTreeSet::from([1]),
                complete: true,
                ..Default::default()
            },
            Unit {
                id: 2,
                name: "OG".into(),
                route: Route::Measurement,
                requested: BTreeSet::from(["75-07-0".into(), "71-43-2".into()]),
                rooms: vec![Sample {
                    id: 3,
                    name: "Room".into(),
                    method: Sampling::Active,
                    values: BTreeMap::from([("75-07-0".into(), Reading::Value(150.))]),
                }],
                ..Default::default()
            },
            Unit {
                id: 4,
                name: "DG".into(),
                route: Route::Mechanical,
                ..Default::default()
            },
        ],
    };
    let results = review_case(list.clone(), 3., 0);
    for (id, expected) in [
        ("units", Outcome::Met),
        ("submission", Outcome::Failed),
        ("p1-age", Outcome::Met),
        ("p1-75-07-0", Outcome::Met),
        ("p1-declaration", Outcome::Document),
        ("u2-r3-75-07-0", Outcome::Failed),
        ("u2-r3-71-43-2", Outcome::Missing),
        ("u2-agency", Outcome::Document),
        ("u2-report", Outcome::Document),
        ("u4-route", Outcome::Failed),
    ] {
        assert_eq!(results[&format!("nature-air-{id}")], expected, "{id}");
    }
    list.start = "2026-02-02".into();
    list.products[0].seal = "FR A+".into();
    let updates = review_case(list.clone(), 4., 1);
    assert_eq!(updates["nature-air-units"], Outcome::Failed);
    assert_eq!(updates["nature-air-submission"], Outcome::Met);
    assert_eq!(updates["nature-air-u4-route"], Outcome::Review);
    assert!(!updates.contains_key("nature-air-p1-71-43-2"));
    assert_eq!(updates["nature-air-p1-75-07-0"], Outcome::Met);
    let p = &mut list.products[0];
    p.seal = "FR A".into();
    assert!(p.validate().is_err());
    p.seal.clear();
    p.method = Method::Gas;
    assert!(p.validate().is_err());
    p.method = Method::Chamber;
    list.units[1].id = 1;
    assert!(list.validate().is_err());
    list.units[1].id = 2;
    list.units[1].requested.insert("999".into());
    assert!(list.validate().is_err());
}
