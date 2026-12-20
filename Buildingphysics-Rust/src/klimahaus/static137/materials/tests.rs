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
