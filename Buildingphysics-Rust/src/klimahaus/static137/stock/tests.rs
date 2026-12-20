use super::*;
use review::Outcome::{Failed, Met, Missing, Review};

#[test]
fn annex_conductivities_and_periods() {
    use Material::*;
    for ((value, start), expected) in [
        ((Fibre, None), 0.045),
        ((Foam, None), 0.040),
        ((Pur, None), 0.030),
        ((Loose, None), 0.050),
        ((Bound, None), 0.12),
        ((Board, None), 0.21),
        ((LightScreed, None), 0.50),
        ((Plaster, None), 1.),
        ((Mortar, None), 1.4),
        ((Reinforced, None), 2.3),
        ((Stone, None), 2.3),
        ((Solid, None), 0.9),
        ((Sandstone, Some(1958)), 1.3),
        ((Twin, Some(1918)), 0.97),
        ((Twin, Some(1919)), 0.72),
        ((HollowConcrete, Some(1957)), 0.68),
        ((HollowConcrete, Some(1958)), 0.61),
        ((HollowConcrete, Some(1968)), 0.61),
        ((HollowConcrete, Some(1969)), 0.57),
        ((Perforated, Some(1968)), 0.60),
        ((Perforated, Some(1969)), 0.44),
        ((Perforated, Some(1978)), 0.44),
        ((Perforated, Some(1979)), 0.37),
        ((Perforated, Some(1999)), 0.37),
        ((Perforated, Some(2000)), 0.18),
        ((Clay, Some(1969)), 0.38),
        ((Aerated, Some(1979)), 0.23),
    ] {
        assert_eq!(value.lambda(start, None), Some(expected));
    }
    for (mat, year) in [(Sandstone, 1957), (Clay, 1968), (Aerated, 1978)] {
        assert_eq!(mat.lambda(Some(year), None), None);
    }
    for m in [Database, Declaration, Report] {
        assert_eq!(m.lambda(None, None), None);
        assert_eq!(m.lambda(None, Some(f64::NAN)), None);
        assert_eq!(m.lambda(None, Some(0.034)), Some(0.034));
    }
    for (kind, maxima) in [
        (Position::Outside, [40., 60., 80., 80.]),
        (Position::Inside, [20.; 4]),
        (Position::Partition, [20.; 4]),
        (Position::Top, [20.; 4]),
        (Position::Bottom, [20., 20., 30., 40.]),
        (Position::Rafters, [80., 100., 120., 120.]),
    ] {
        assert_eq!(kind.limits_mm(None), None);
        assert_eq!(kind.limits_mm(Some(1989)), None);
        for (i, y) in [1990, 1998, 2004, 2026].into_iter().enumerate() {
            assert_eq!(kind.limits_mm(Some(y)), Some([maxima[i]; 2]));
        }
        for (i, y) in [1995, 2000, 2005].into_iter().enumerate() {
            assert_eq!(kind.limits_mm(Some(y)), Some([maxima[i], maxima[i + 1]]));
        }
    }
}
#[test]
fn glazing_and_doors() {
    assert_eq!(
        Door::ALL.iter().map(|d| d.ud()).collect::<Vec<_>>(),
        [2.5, 2.8, 2., 1.1, 1.6, 5.5, 2.2]
    );
    for (ty, year, g, ug) in [
        (Glass::DoubleClear, None, 0.75, &[3.3, 3.1, 2.8, 2.7][..]),
        (Glass::DoubleAir, Some(1995), 0.6, &[2.7, 2.4, 2., 1.8]),
        (Glass::DoubleArgon, Some(2000), 0.6, &[2.3, 2.1, 1.8, 1.7]),
        (Glass::TripleClear, Some(2000), 0.65, &[2.3, 2.1, 1.9]),
        (Glass::TripleAir, Some(2000), 0.5, &[1.8, 1.5, 1.2]),
        (Glass::TripleArgon, Some(2005), 0.5, &[1.5, 1.3, 1.0]),
    ] {
        if let Some(y) = year {
            assert_eq!(ty.values(Some(y - 1), 6.), None);
            assert_eq!(ty.values(None, 6.), None);
        }
        assert_eq!(ty.values(year, 5.999), None);
        for (i, d) in [6., 10., 14., 20.].into_iter().enumerate() {
            assert_eq!(ty.values(year, d), ug.get(i).map(|&u| (u, g)));
            assert_eq!(ty.values(year, d + 0.001), ug.get(i + 1).map(|&u| (u, g)));
        }
    }
    for gap in [20., 100.1, f64::NAN] {
        assert_eq!(Glass::Coupled.values(None, gap), None);
    }
    assert_eq!(Glass::Coupled.values(None, 20.01), Some((2.8, 0.75)));
    assert_eq!(Glass::Coupled.values(None, 100.), Some((2.8, 0.75)));
}
#[test]
fn frame_profiles() {
    for (gap, u) in [
        (0., 7.),
        (0.1, 4.),
        (4., 4.),
        (4.01, 3.6),
        (8., 3.6),
        (12., 3.2),
        (20., 2.8),
        (28., 2.6),
    ] {
        assert_eq!(Frame::Aluminium.uf(None, gap), Some(u));
    }
    for g in [-0.1, 28.001, f64::NAN] {
        assert_eq!(Frame::Aluminium.uf(None, g), None);
    }
    for (year, n, u) in [
        (1970, 1., 3.),
        (1980, 2., 2.5),
        (1980, 3., 2.5),
        (1990, 4., 2.),
    ] {
        assert_eq!(Frame::Pvc.uf(Some(year - 1), n), None);
        assert_eq!(Frame::Pvc.uf(Some(year), n), Some(u));
        assert_eq!(Frame::Pvc.uf(Some(year), n + 0.1), None);
    }
    for (size, soft, hard) in [
        (50., 1.8, 2.2),
        (60., 1.6, 2.),
        (70., 1.4, 1.8),
        (90., 1.2, 1.6),
        (110., 1., 1.3),
    ] {
        assert_eq!(Frame::Softwood.uf(None, size), Some(soft));
        assert_eq!(Frame::Hardwood.uf(None, size), Some(hard));
        assert_eq!(Frame::Hardwood.uf(None, size + 0.1), None);
    }
}

fn live() -> Result<()> {
    let src = PathBuf::from(std::env::var("KIONOV_KH_REFERENCE")?);
    let mut study = Study::open(&src)?;
    let saved = study.project.cases.clone();
    let template = Template::load(None)?;
    let raw = include_bytes!("../../../../Beispiel/KlimaHaus-Kennwerte.json");
    super::super::apply(&mut study, raw)?;
    let stamp = store::fingerprint(&study.project.cases);
    super::super::apply(&mut study, raw)?;
    assert_eq!(store::fingerprint(&study.project.cases), stamp);
    let p = &study.project;
    for (n, c) in p.cases.iter().take(2).enumerate() {
        let settings = Settings::for_case(p, c);
        let source = &saved[n];
        assert_eq!(base(c)?, source.parts);
        assert_eq!(c.parts.get("W-4"), source.parts.get("W-4"));
        assert_ne!(c.parts.get("W-2"), source.parts.get("W-2"));
        assert_eq!(c.parts.get("F-23"), source.parts.get("F-23"));
        assert_eq!(c.parts.get("F-20"), c.parts.get("F-22"));
        assert_eq!(
            c.parts.get("W-2").unwrap().materials["Z"].lambda,
            [0.37, 0.18][n]
        );
        let run = calculate(&template, p, c, &settings, false)?;
        assert!(run.result.annual_complete(), "{:?}", run.result.issues);
        let records = &run.result.review.stock;
        assert_eq!(records.len(), 5);
        assert_eq!(records[0].outcome, if n == 0 { Review } else { Met });
        for r in records {
            assert!(r.changes.iter().all(|q| !q.cells.is_empty()), "{r:?}");
        }
        let mut next = settings.clone();
        next.stock.items.clear();
        let cleared = prepare(c, &mut next)?;
        assert_eq!(cleared.parts, source.parts);
        assert!(next.stock.empty());
        let mut double = settings.clone();
        double.stock.items.push(settings.stock.items[0].clone());
        assert!(prepare(c, &mut double).is_err());
        let mut bad = settings.clone();
        bad.stock.items[3].targets.insert("W-4".into());
        assert!(prepare(c, &mut bad).is_err());
        let mut stale = c.clone();
        stale
            .parts
            .assignments
            .insert("W-2".into(), "AW01@1".into());
        assert!(attach::records(&stale, &settings.stock).is_err());
        assert_eq!(base(&stale)?, source.parts);
        bad = settings.clone();
        bad.stock.items[1].year = Some(1994);
        let bad_case = prepare(c, &mut bad)?;
        let blocked = calculate(&template, p, &bad_case, &bad, false)?;
        assert!(!blocked.result.annual_complete());
        assert!(blocked.result.issues.iter().any(|q| q == "stock-check"));
        let rec = &blocked.result.review.stock[1];
        assert_eq!(rec.outcome, Failed);
        assert_eq!(rec.insulation[0].mm, 60.);
        assert_eq!(rec.insulation[0].limits_mm, Some([40.; 2]));
        assert_eq!(
            bad_case.parts.get("W-38").unwrap().part.width(),
            source.parts.get("W-38").unwrap().part.width()
        );
        let mut q = settings.stock.items[1].clone();
        let original = &settings.stock.originals[&q.product];
        q.year = None;
        assert_eq!(create(original, &q)?.1.outcome, Missing);
        q.year = Some(1995);
        assert_eq!(create(original, &q)?.1.outcome, Failed);
        q.materials.get_mut("H").unwrap().measured = true;
        assert!(create(original, &q).is_err());
        q.materials.get_mut("H").unwrap().source = "Aufmaß".into();
        assert_eq!(create(original, &q)?.1.outcome, Met);
        let mut w = settings.stock.items[3].clone();
        let mut original = settings.stock.originals[&w.product].clone();
        original.part.window.as_mut().unwrap().declared_uw = Some(1.05);
        assert!(create(&original, &w).is_err());
        w.replace_uw = true;
        let (part, rec) = create(&original, &w)?;
        assert!(part.part.window.unwrap().declared_uw.is_none());
        assert_eq!(rec.outcome, Review);
    }
    Ok(())
}

#[test]
#[ignore = "uses the two local synthetic study cases and a 1.3.7 document"]
fn assignments_and_underlying_calculations() -> Result<()> {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(live)?
        .join()
        .unwrap()
}
