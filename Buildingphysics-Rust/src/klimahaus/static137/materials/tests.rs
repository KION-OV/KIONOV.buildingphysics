use super::*;

#[test]
fn no_replacement_at_period_end() {
    for (years, n) in [
        (150., 0),
        (100., 0),
        (99.5, 1),
        (50., 1),
        (45., 2),
        (25., 3),
        (19., 5),
        (12.5, 7),
    ] {
        assert_eq!(replacements(years), Some(n));
    }
    for y in [0., -1., f64::NAN, f64::INFINITY] {
        assert_eq!(replacements(y), None);
    }
}
#[test]
fn stored_carbon_does_not_accumulate_on_replacement() {
    let i = Impact {
        gwp: -0.75,
        process: 0.5,
        ap: 0.01,
        penrt: 5.0,
    };
    assert_eq!(i.total(Part::Layer, 0), i);
    assert_eq!(i.total(Part::Layer, 3).values(), [0.75, 2., 0.04, 20.]);
    assert_eq!(i.total(Part::Door, 3).values(), [-3., 2., 0.04, 20.]);
}
#[test]
fn incomplete_quantities_are_not_zero() {
    let mut b = Balance::default();
    b.summarize(|_| Some(0.));
    assert!(!b.verified());
    assert!(b.lifecycle.is_none() && b.specific.is_none() && b.checks.iter().all(|c| !c.equal));
}

#[test]
fn icc_distance_is_signed_and_does_not_confirm_certification() {
    use contributions::distance;
    assert_eq!(distance(Lang::De, 514.), "264 Punkte über 250");
    assert_eq!(distance(Lang::De, 251.), "1 Punkt über 250");
    assert_eq!(distance(Lang::It, 389.), "139 punti sopra 250");
    assert_eq!(distance(Lang::It, 249.), "1 punto sotto 250");
    assert_eq!(distance(Lang::De, 250.), "Grenze erreicht");
    assert_eq!(distance(Lang::It, 250.), "Limite raggiunto");
    assert_eq!(distance(Lang::De, 248.), "2 Punkte unter 250");
}

#[test]
fn icc_uses_three_intensities_and_applies_offsets_only_once() {
    // Split the same envelope two ways, including a biogenic credit.
    let slab = Impact {
        gwp: 6000.,
        process: 6000.,
        ap: 10.,
        penrt: 80000.,
    };
    let frame = Impact {
        gwp: -600.,
        process: 1300.,
        ap: 4.,
        penrt: 10000.,
    };
    let net = 100.;
    let score = slab.add(frame).indices(net).unwrap();
    // PENRT = -5, GWP = 104, AP = -32.
    for (x, y) in score.into_iter().zip([-5., 104., -32.]) {
        assert!((x - y).abs() < 1e-10);
    }
    let part = slab.contribution(net).unwrap() + frame.contribution(net).unwrap();
    assert!((part - 20. - score.iter().sum::<f64>() / 3.).abs() < 1e-10);
    assert!(slab.indices(0.).is_none());
    assert!(frame.contribution(-5.).is_none());
    assert!(frame.indices(f64::INFINITY).is_none());
    assert!(
        Impact {
            ap: f64::NAN,
            ..frame
        }
        .contribution(net)
        .is_none()
    );
}

#[test]
fn icc_by_product_tracks_repeated_entries_and_withholds_partial_totals() {
    fn item(product: &str, i: Impact) -> Entry {
        Entry {
            key: format!("{product}/glass"),
            name: String::new(),
            part: Part::Glass,
            product: product.into(),
            location: "F".into(),
            source: String::new(),
            fields: Default::default(),
            unit: "m²".into(),
            quantity: 1.,
            area: Some(1.),
            thickness_mm: None,
            density: None,
            share: None,
            parallel: false,
            declared_years: Some(100.),
            applied_years: Some(100.),
            replacements: Some(0),
            separate_replacements: Some(0),
            factors: Some(i),
            production: Some(i),
            lifecycle: Some(i),
            separate: Some(i),
        }
    }
    let a = Impact {
        gwp: 3000.,
        process: 3000.,
        ap: 5.,
        penrt: 40000.,
    };
    let credit = Impact {
        gwp: -600.,
        process: 1300.,
        ap: 4.,
        penrt: 10000.,
    };
    let mut b = Balance {
        period: 100,
        entries: vec![item("A", a), item("B", credit), item("A", a)],
        heated: Some(100.),
        envelope: Some(15.),
        ..Balance::default()
    };
    b.summarize(|key| {
        Some(match key {
            "K7" => 15.,
            "K15" | "L15" => 5400.,
            "K17" | "L17" => 7300.,
            "K19" | "L19" => 14.,
            "K13" | "L13" => 90000.,
            "B22" => 54.,
            _ => unreachable!(),
        })
    });
    assert!(b.verified());
    let mut s = review::products::Summary {
        positions: vec![],
        unmapped: vec![],
        unused: vec![],
        tests: vec![],
        reconciled: true,
        capped: false,
        tally: None,
        values: [
            ("K26", -5.),
            ("L26", -5.),
            ("K28", 104.),
            ("L28", 104.),
            ("K30", -32.),
            ("L30", -32.),
            ("K34", 67. / 3.),
            ("L34", 22.),
            ("K43", -50.75),
            ("K47", 0.),
            ("K49", -50.75),
            ("K53", 67. / 3. - 50.75),
            ("L53", -28.),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect(),
    };
    let get = |s: &review::products::Summary| b.contributions(Some(s));
    let report = get(&s).unwrap();
    assert_eq!(report.groups.len(), 2);
    assert_eq!(report.groups[0].product, "A");
    assert_eq!(report.groups[0].members, [0, 2]);
    assert_eq!(report.groups[1].members, [1]);
    assert!(report.groups[0].points > report.groups[1].points);
    assert!((report.gross - 127. / 3.).abs() < 1e-10);
    assert_eq!(
        (report.before_bonus, report.bonus, report.icc),
        (22., -50.75, -28.)
    );
    assert!(b.contributions(None).is_none());
    for cell in [
        "K26", "L26", "K28", "L28", "K30", "L30", "K34", "L34", "K49", "K53", "L53",
    ] {
        let v = s.values.remove(cell).unwrap();
        assert!(get(&s).is_none(), "{cell}");
        s.values.insert(cell.into(), v + 0.001);
        assert!(get(&s).is_none(), "{cell}");
        s.values.insert(cell.into(), v);
    }
    s.reconciled = false;
    assert!(get(&s).is_none());
    s.reconciled = true;
    b.entries[0].lifecycle = Some(credit);
    assert!(b.contributions(Some(&s)).is_none());
    b.entries[0].lifecycle = None;
    assert!(b.contributions(Some(&s)).is_none());
}

fn synthetic() -> Result<()> {
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let study = Study::open(Path::new(&source))?;
    let p = &study.project;
    let preset: Preset =
        serde_json::from_slice(&std::fs::read("Beispiel/KlimaHaus-Umweltbilanz.json")?)?;
    let t = Template::load(None)?;
    for (idx, c) in p.cases.iter().enumerate() {
        let cfg = &preset.variants[&c.name];
        let run = calculate(&t, p, c, cfg, false)?;
        let b = run.result.review.materials.as_ref().unwrap();
        assert!(
            b.verified(),
            "{:?} · {:?} · {:?}",
            b.problems,
            b.missing(),
            b.checks
        );
        assert!(b.grouped() > 0);
        let eq = |x: f64, y: f64| assert!((x - y).abs() < 0.00001, "{x} ≠ {y}");
        eq(b.heated.unwrap(), 152.7692);
        eq(b.envelope.unwrap(), 382.7692);
        eq(b.opaque.unwrap() + b.openings.unwrap(), b.envelope.unwrap());
        eq(
            b.lifecycle.unwrap().gwp,
            [50144.34847904, 65149.44088276][idx],
        );
        eq(
            b.separate.unwrap().gwp,
            [51220.24707904, 62478.81881076][idx],
        );
        let frame = b.entries.iter().find(|e| e.part == Part::Frame).unwrap();
        assert_eq!(frame.applied_years, Some([50., 20.][idx]));
        assert_eq!(frame.declared_years, Some([40., 60.][idx]));
        // Repeated plaster and an alternate path must retain their own
        // source rows when an expert supplies cell-specific declarations.
        if idx == 0 {
            let mut varied = cfg.clone();
            for label in ["AW02@1/material/P", "AW02@1/material/T"] {
                let d = varied.environment.remove(label).unwrap();
                for slot in run.plan.products.iter().filter(|v| v.key == label) {
                    let mut data = d.values();
                    data[0] = (slot.row + 4) as f64;
                    data[1] += slot.row as f64 / 55.;
                    data[2] = data[1];
                    for (field, val) in slot.labels().into_iter().zip(data) {
                        varied.fields.insert(field, Input::Number(val));
                    }
                }
            }
            let new = calculate(&t, p, c, &varied, false)?;
            let n = new.result.review.materials.as_ref().unwrap();
            assert!(n.verified(), "{:?} · {:?}", n.problems, n.checks);
            let fields = |k: &str| {
                n.entries
                    .iter()
                    .filter(|v| v.key == k)
                    .map(|v| v.fields[0].clone())
                    .collect::<BTreeSet<_>>()
            };
            assert_eq!(fields("AW02@1/material/P").len(), 3);
            assert_eq!(fields("AW02@1/material/T").len(), 2);
            assert_ne!(b.specific, n.specific);
        }
        let mut incomplete = cfg.clone();
        incomplete.environment.remove(&frame.key);
        let other = calculate(&t, p, c, &incomplete, false)?;
        let m = other.result.review.materials.as_ref().unwrap();
        assert!(m.missing().contains(frame.key.as_str()));
        assert!(m.production.is_none() && m.specific.is_none() && !m.verified());
        assert!(other.result.issues.iter().any(|e| e == "missing-epd"));
        assert!(
            other
                .result
                .review
                .checks
                .iter()
                .any(|v| v.id == "gwp" && v.outcome == review::Outcome::Missing)
        );
    }
    Ok(())
}
#[test]
#[ignore = "local ProCasaClima template and Haus am Hof"]
fn independent_takeoff_and_missing_frame() {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(synthetic)
        .unwrap()
        .join()
        .unwrap()
        .unwrap();
}
