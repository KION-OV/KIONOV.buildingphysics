use super::*;
#[test]
fn lower_doors_wall_limit_and_units() {
    let mut e = Entry {
        method: Method::Lower,
        separates: Some(true),
        perimeter_seal: Some(true),
        wall_u: Some(0.8),
        ..Default::default()
    };
    assert_eq!(e.applicability(1, 3, None), Some(true));
    assert_eq!(e.evidence(e.multiple(2, None)), Some(true));
    assert_eq!(e.evidence(e.multiple(3, None)), None);
    e.unit_doors = Some(false);
    assert_eq!(e.evidence(e.multiple(3, None)), Some(false));
    e.unit_doors = Some(true);
    assert_eq!(e.evidence(e.multiple(3, None)), Some(true));
    e.wall_u = Some(0.800001);
    assert_eq!(e.evidence(Some(false)), Some(false));
    e.wall_u = None;
    e.perimeter_seal = Some(false);
    assert_eq!(e.evidence(Some(true)), Some(false));
}
#[test]
fn upper_doors_renovation_single_and_terraced() {
    let mut e = Entry {
        method: Method::Upper,
        separates: Some(true),
        perimeter_seal: Some(true),
        ..Default::default()
    };
    assert_eq!(e.applicability(1, 2, None), Some(true));
    assert_eq!(e.applicability(6, 2, Some(2.)), Some(false));
    assert_eq!(e.applicability(1, 3, None), Some(false));
    e.row_house = true;
    assert_eq!(e.applicability(1, 3, Some(4.)), Some(true));
    assert_eq!(e.applicability(1, 1, None), Some(false));
    assert_eq!(e.applicability(4, 1, None), Some(true));
    assert_eq!(e.evidence(None), Some(true));
    e.separates = None;
    assert_eq!(e.evidence(None), None);
}
#[test]
fn no_door_only_for_renovations() {
    let mut e = Entry {
        method: Method::Open,
        open_lower: Some(true),
        ..Default::default()
    };
    for k in 1..=8 {
        assert_eq!(e.applicability(k, 2, None), Some(matches!(k, 3 | 4 | 8)));
    }
    e.renovation = true;
    for k in 1..=8 {
        assert_eq!(
            e.applicability(k, 2, None),
            Some(matches!(k, 2 | 3 | 4 | 7 | 8))
        );
    }
    assert_eq!(e.evidence(None), None);
    e.open_upper = Some(false);
    assert_eq!(e.evidence(None), Some(false));
    e.open_upper = Some(true);
    assert_eq!(e.evidence(None), Some(true));
}
#[test]
#[ignore = "uses the synthetic annual test study"]
fn projection_and_cad() {
    let mut s = Study::open(Path::new(&std::env::var("KIONOV_KH_REFERENCE").unwrap())).unwrap();
    super::super::apply(
        &mut s,
        include_bytes!("../../../../Beispiel/KlimaHaus-Treppenraum.json"),
    )
    .unwrap();
    for (n, c) in s.project.cases.iter().take(2).enumerate() {
        let p = &s.project;
        let mut cfg = Settings::for_case(p, c);
        let options = candidates(c, &cfg);
        let candidate = options
            .iter()
            .find(|r| r.lower == 2 && r.upper == 7)
            .unwrap();
        let initial = propose(p, c, &cfg, candidate).unwrap();
        assert_eq!(initial.stair, "ST-1");
        assert!(!initial.confirmed);
        assert!((area(&initial.points) - 1.12 * 4.08).abs() < 1e-8);
        let inv = crate::klimahaus::derive_with(p, c, &cfg).unwrap();
        let r = &inv.shafts[0];
        assert!((r.cut.unwrap() - 3.4944).abs() < 1e-7);
        assert!((r.area - 7.2).abs() < 1e-7);
        assert_eq!(r.open(), n == 1);
        let raw = cfg.shafts[0].clone();
        let expect = |q: &Settings| crate::klimahaus::derive_with(p, c, q);
        cfg.shafts[0].points = inv.openings.rows[0].points.clone();
        assert!(expect(&cfg).is_err(), "an opening is not a full flight");
        cfg.shafts[0].points = initial.points;
        assert!(expect(&cfg).is_ok());
        cfg.shafts.push(raw.clone());
        assert!(expect(&cfg).is_err());
        cfg.shafts.remove(0);
        cfg.shafts[0].points.clear();
        cfg.shafts[0].whole = true;
        let entire = expect(&cfg).unwrap();
        assert!((entire.shafts[0].area - r.available).abs() < 1e-7);
        cfg.shafts[0].stair.clear();
        assert!(expect(&cfg).is_err());
        cfg.shafts.clear();
        let original = expect(&cfg).unwrap();
        assert!((inv.totals.horizontal_m2 - original.totals.horizontal_m2).abs() < 1e-7);
        assert!((inv.totals.contour_m2 - original.totals.contour_m2).abs() < 1e-7);
        assert!((inv.totals.net_m3 - original.totals.net_m3).abs() < 1e-7);
        let old = original
            .surfaces
            .iter()
            .find(|v| v.source == r.key)
            .unwrap();
        let delta = if r.open() { (2. - old.u) * r.area } else { 0. };
        assert!((inv.totals.ua_w_k - original.totals.ua_w_k - delta).abs() < 1e-7);
    }
}
