use super::*;
#[test]
fn distance_checks_every_site_and_uses_inclusive_limits() {
    for (material, limit, count) in [
        (Material::Stone, 200., 3),
        (Material::Brick, 500., 4),
        (Material::Wood, 500., 3),
    ] {
        let mut p = Product {
            material,
            regional: true,
            ..Product::default()
        };
        assert_eq!(p.distance_check(), Outcome::Missing);
        for i in 0..count {
            p.distances[i] = Some(limit);
        }
        p.validate().unwrap();
        assert_eq!(p.distance_check(), Outcome::Met);
        assert!(p.flags()[1]);
        for i in 0..count {
            p.distances[i] = Some(limit + 0.001);
            assert_eq!(p.distance_check(), Outcome::Failed);
            assert!(!p.flags()[1]);
            p.distances[i] = Some(limit);
        }
    }
    let mut p = Product {
        material: Material::Brick,
        certificate: Certificate::Fsc,
        ..Product::default()
    };
    assert!(!p.qualifies());
    p.material = Material::Wood;
    assert!(p.qualifies());
}
#[test]
fn file_types_and_claims_are_separate() {
    let key = "AW01@1/material/Z";
    let p = Proof::Epd.id(key);
    let image = Proof::Photo.id(key);
    assert!(valid_id(&p) && valid_id(&image) && p != image);
    assert!(!accepts(&p, "blatt.jpg") && accepts(&image, "foto.png"));
    assert!(accepts(&p, "beleg.pdf") && !accepts(&image, "m.csv"));
    assert_ne!(p, Proof::Epd.id("AW01@2/material/Z"));
}
#[test]
fn life_cycle_uses_whole_points_before_and_after_the_bonus() {
    for (mean, score, bonus, end) in [
        (410.923586, 410., -28.427261, 381.),
        (251.0581, 251., -0.149739, 250.),
        (253.1593, 253., -0.149739, 252.),
        (-14.1075, -14., -1.147636748, -15.),
        (-14.1075, -14., -100., -114.),
        (28.2, 28., -28.427261, 0.),
    ] {
        let mut v = BTreeMap::new();
        for (k, x) in [
            ("K26", 100.),
            ("K28", 200.),
            ("K30", 300.),
            ("K34", 200.),
            ("L26", mean - 10.),
            ("L28", mean),
            ("L30", mean + 10.),
            ("L34", score),
            ("K43", bonus),
            ("K47", 0.),
            ("K49", bonus),
            ("K53", 200. + bonus),
            ("L53", end),
        ] {
            v.insert(k.to_owned(), x);
        }
        assert_eq!(reconcile(&v), (true, false));
        for k in ["K26", "K34", "L28", "L34", "K53", "L53"] {
            let mut bad = v.clone();
            *bad.get_mut(k).unwrap() += 3.;
            assert!(!reconcile(&bad).0, "{k}");
            bad.remove(k);
            assert!(!reconcile(&bad).0);
        }
        v.insert("L53".into(), end + 0.01);
        assert!(!reconcile(&v).0);
    }
}
#[test]
fn capped_negative_bonus_is_a_credit() {
    let mut v: BTreeMap<String, f64> = serde_json::from_str(
        r#"{"K26":280,"K28":280,"K30":281.2,"L26":315,"L28":314,"L30":315,"K43":-60,"K47":-71,"K49":-100,"K34":280.4,"L34":314,"K53":180.4,"L53":214}"#,
    )
    .unwrap();
    assert_eq!(reconcile(&v), (true, true));
    v.insert("K49".into(), -131.);
    assert_eq!(reconcile(&v), (false, true));
    v.insert("K49".into(), 100.);
    assert!(!reconcile(&v).0);
}
fn matrix() -> Result<()> {
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let study = Study::open(Path::new(&source))?;
    let p = &study.project;
    let preset: Preset =
        serde_json::from_slice(&std::fs::read("Beispiel/KlimaHaus-Nature-Produkte.json")?)?;
    let t = Template::load(None)?;
    for (idx, c) in p.cases.iter().enumerate() {
        let cfg = &preset.variants[&c.name];
        let run = calculate(&t, p, c, cfg, false)?;
        let b = run.result.review.products.as_ref().unwrap();
        assert!(b.reconciled, "{:?}", b.values);
        assert_eq!(b.score("L53"), Some([268., 391.][idx]));
        assert_eq!(
            b.status(),
            Outcome::Document,
            "{:?}",
            b.positions
                .iter()
                .filter(|v| !matches!(v.outcome(), Outcome::Met | Outcome::Document))
                .collect::<Vec<_>>()
        );
        assert_eq!(b.certificates(), [1, 3][idx]);
        assert_eq!(b.regional(), [1, 3][idx]);
        let tally = b.tally.as_ref().unwrap();
        assert!(tally.equal, "{tally:?}");
        assert_eq!(tally.secondary(), [1, 4][idx]);
        assert_eq!(tally.certified.count, [3, 8][idx]);
        assert_eq!(tally.regional.count, [7, 6][idx]);
        assert!((tally.certified.area - [50.465, 30.2289][idx]).abs() < 1e-7);
        assert!((tally.regional.area - [97.4725, 3.7639][idx]).abs() < 1e-7);
        assert!(b.unmapped.is_empty() && b.unused.is_empty());
        assert!(b.evidence().0 == 0 && b.evidence().1 > 0);
        let timber = b
            .positions
            .iter()
            .find(|v| v.key == "AW02@1/material/T")
            .unwrap();
        assert_eq!(timber.certificate.len(), 2);
        if idx == 0 {
            assert!(
                run.plan.fields.contains_key("3!AR18") && run.plan.fields.contains_key("3!AR24")
            );
            assert!(run.plan.fields.contains_key("4!AS16"));
            let mut denied = cfg.clone();
            let brick = denied
                .audit
                .products
                .products
                .get_mut("AW01@1/material/Z")
                .unwrap();
            brick.distances[2] = Some(500.01);
            brick.expires = "2029-03-01".into();
            let second = calculate(&t, p, c, &denied, false)?;
            assert!(!second.plan.fields.contains_key("4!AS16"));
            let review = second.result.review.products.as_ref().unwrap();
            let q = review
                .positions
                .iter()
                .find(|v| v.key == "AW01@1/material/Z")
                .unwrap();
            assert_eq!(q.issues["distance"], Outcome::Failed);
            assert_eq!(q.issues["validity"], Outcome::Failed);
            denied.fields.insert("4!AS16".into(), true.into());
            denied.fields.insert("4!V16".into(), true.into());
            let second = calculate(&t, p, c, &denied, false)?;
            let review = second.result.review.products.as_ref().unwrap();
            assert_eq!(review.unused, ["4!V16"]);
            assert!(
                review
                    .positions
                    .iter()
                    .any(|q| q.issues.contains_key("manual"))
            );
        }
    }
    Ok(())
}
#[test]
#[ignore = "local ProCasaClima template and Haus am Hof"]
fn regional_and_certified_products() {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(matrix)
        .unwrap()
        .join()
        .unwrap()
        .unwrap();
}
