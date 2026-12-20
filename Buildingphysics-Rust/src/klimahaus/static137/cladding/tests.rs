use super::*;
use crate::study::Method;
fn fixture() -> Result<(Study, Preset)> {
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let study = Study::open(Path::new(&source))?;
    let preset: Preset =
        serde_json::from_slice(&std::fs::read("Beispiel/KlimaHaus-Hinterlueftung.json")?)?;
    Ok((study, preset))
}
fn matrix() -> Result<()> {
    let (mut study, preset) = fixture()?;
    let t = Template::load(None)?;
    for (i, c) in study.project.cases.iter().enumerate() {
        let settings = &preset.variants[&c.name];
        let run = calculate(&t, &study.project, c, settings, false)?;
        let summary = run.result.review.cladding.as_ref().unwrap();
        assert!(
            summary.verified(),
            "{:?}",
            summary
                .rows
                .iter()
                .filter(|v| !v.check())
                .collect::<Vec<_>>()
        );
        assert_eq!(summary.rows.iter().filter(|q| q.active()).count(), 2);
        let mut active = c.clone();
        active.kh_static = Some(settings.clone());
        let local = Local::for_case(&active)?;
        assert_eq!(local.0.len(), 2);
        for row in summary.rows.iter().filter(|q| q.active()) {
            assert_eq!(row.outside(), i + 1);
            assert!(row.outside_mass() > 0.);
            let r = row.resistance.unwrap();
            assert!(r.upper + 1e-8 >= r.lower && r.rsi == r.rse);
            let u = *local
                .0
                .iter()
                .find(|((id, b), _)| b.key(id) == row.key)
                .unwrap()
                .1;
            assert!((r.u - u).abs() < 1e-10);
        }
        let expected = [4494.616737683076, 5178.602542172648][i];
        assert!((run.result.num("heat").unwrap() - expected).abs() < 1e-6);
        let mut reference = settings.clone();
        reference.cladding.clear();
        reference.types.clear();
        let other = calculate(&t, &study.project, c, &reference, false)?;
        let inv = run.result.review.materials.as_ref().unwrap();
        assert!(inv.verified());
        assert_eq!(
            inv.specific,
            other.result.review.materials.as_ref().unwrap().specific
        );
        assert_ne!(other.result.num("heat"), run.result.num("heat"));
        let mut mismatch = settings.clone();
        mismatch.types.clear();
        assert!(validate(c, &mismatch).is_err());
        let mut invalid = settings.clone();
        invalid.cladding.values_mut().next().unwrap().outside = usize::MAX;
        assert!(validate(c, &invalid).is_err());
        let mut raw = settings.clone();
        raw.cladding.clear();
        for row in summary.rows.iter().filter(|q| q.active()) {
            for ply in row.layers.iter().filter(|q| q.excluded) {
                raw.fields.insert(ply.field.clone(), true.into());
            }
        }
        let manual = calculate(&t, &study.project, c, &raw, false)?;
        assert!(manual.plan.issues.iter().any(|q| q == "cladding-manual"));
        assert!(!manual.result.review.cladding.as_ref().unwrap().verified());
        assert_eq!(manual.plan.fields, run.plan.fields);
        assert_eq!(manual.result.num("heat"), run.result.num("heat"));
    }
    let stamps =
        |p: &Project| [Method::Heat, Method::Energy, Method::Light].map(|m| m.stamp(p, 0, 0));
    let before = stamps(&study.project);
    study.project.cases[0].kh_static = Some(preset.variants["A"].clone());
    let after = stamps(&study.project);
    assert_ne!(before[0], after[0]);
    assert_ne!(before[1], after[1]);
    assert_eq!(before[2], after[2]);
    let c = &mut study.project.cases[0];
    let cfg = c.kh_static.as_mut().unwrap();
    let x = cfg.cladding.get_mut("AW02@1").unwrap();
    let source = &c.parts.products["AW02@1"];
    let mut m = source.materials["T"].clone();
    m.name = "Cladding".into();
    x.extra.push(Extra {
        material: m,
        mm: 13.,
    });
    let full = x.whole(source, "AW02@1")?;
    assert_eq!(full.part.layers.len(), source.part.layers.len() + 1);
    let active = effective(source, cfg, "AW02@1", 2)?;
    assert_eq!(active.part.layers.len() + 1, source.part.layers.len());
    active.check().map_err(anyhow::Error::msg)?;
    assert_eq!(stamps(&study.project), after);
    Ok(())
}
#[test]
#[ignore = "uses the local 1.3.7 template and Haus am Hof"]
fn ventilated_walls_roofs_and_additions() {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(matrix)
        .unwrap()
        .join()
        .unwrap()
        .unwrap();
}
#[test]
fn select_only_ventilated_exterior_boundaries() {
    for code in [2, 4, 6, 8] {
        assert!(ventilated(code));
        let (rsi, rse) = films(code).unwrap();
        assert_eq!(rsi, rse);
    }
    for code in [1, 3, 5, 7, 9, 13, 16, 27, 31] {
        assert!(!ventilated(code));
    }
    assert!(!supported(Boundary::Buried) && !supported(Boundary::Partition));
}
