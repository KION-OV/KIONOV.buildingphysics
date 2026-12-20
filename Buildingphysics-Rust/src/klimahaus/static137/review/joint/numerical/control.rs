//! Same triangulation, two material assignments. The comparison changes
//! only the strip below grade; no adjustment to the heat-loss reference
//! or to the annual result belongs to this test.
use super::*;
use crate::{
    klimahaus::static137::{Template, adjacent, calculate},
    study::Study,
};
use std::path::Path;

#[test]
#[ignore = "local licensed workbook and separate F2 example"]
fn only_the_buried_strip_changes() -> Result<()> {
    let Ok(path) = std::env::var("KIONOV_KH_RAFT_TEST") else {
        return Ok(());
    };
    // Historical regression only. This study used a 262 m elevation
    // difference in addition to the 262 m municipal reference.
    control(path, 524., [13.62704, 14.36082, 15.14738, 10.06310])
}

#[test]
#[ignore = "local licensed workbook and A.11 design at municipal elevation"]
fn buried_strip_at_municipal_elevation() -> Result<()> {
    control(
        std::env::var("KIONOV_KH_LOCAL_A11")?,
        262.,
        [14.157254, 14.830374, 15.547009, 10.795646],
    )
}

fn control(path: String, elevation: f64, expected: [f64; 4]) -> Result<()> {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(move || check(Path::new(&path), elevation, expected))?
        .join()
        .expect("F2")
}
fn check(path: &Path, elevation: f64, expected: [f64; 4]) -> Result<()> {
    let study = Study::open(path)?;
    let t = Template::load(None)?;
    let p = &study.project;
    let c = p
        .cases
        .iter()
        .find(|c| c.name == "B")
        .context("Haus am Hof B")?;
    let cfg = Settings::for_case(p, c);
    let set = calculate(&t, p, c, &cfg, false)?.result;
    assert_eq!(set.elevation.reference_m, Some(262.));
    assert_eq!(set.elevation.building_m, Some(elevation));
    let s = set.review.joints.context("F2")?;
    let view = adjacent::thermal(c, &cfg);
    let source = Source::new(&view, &cfg, Lang::De);
    let mut unassigned = cfg.clone();
    unassigned.audit.joints.rafts.clear();
    let other = Source::new(&view, &unassigned, Lang::De);
    let readings = &set.review.ground;
    let mut failed = readings.clone();
    let ix = failed
        .iter()
        .position(|f| f.link.detail == Some(14))
        .context("F2 reading")?;
    let cancel = Cancel::default();
    for (id, expected) in ["J-0045", "J-0047", "J-0051", "J-0120"]
        .into_iter()
        .zip(expected)
    {
        let r = s.rows.iter().find(|r| r.link.id == id).context(id)?;
        let face = cfg.audit.joints.proof(&r.link).face;
        assert!(other.prepare(&s, r, face, readings).is_err());
        assert!(source.prepare(&s, r, face, &[]).is_err());
        for k in 0..6 {
            failed[ix] = readings[ix].clone();
            let f = &mut failed[ix];
            match k {
                0 => f.depth = Some(0.5),
                1 => f.speed = Some(0.1),
                2 => f.matched = false,
                3 => f.perimeter = Some(44.),
                4 => f.hg_water = Some(111.),
                _ => f.width = Some(0.45),
            }
            assert!(source.prepare(&s, r, face, &failed).is_err(), "{k}");
        }
        let m = source.prepare(&s, r, face, readings)?;
        let mut bare_s = m.surface.clone();
        let mut bare_l = m.loss.clone();
        for b in [&mut bare_s, &mut bare_l] {
            let lambda = b.regions.iter().find(|v| v.id == "S").context("S")?.lambda;
            let mut cells = b.regions.iter_mut().filter(|v| v.id == "P");
            let strip = cells.next().context("P")?;
            assert!((strip.lambda - 0.04).abs() < 1e-10 && (lambda - 2.).abs() < 1e-10);
            strip.lambda = lambda;
            assert!(cells.next().is_none());
        }
        let rerun = |d: &Section| d.refine(0.04, 4, &cancel).map(|p| p.0);
        let b = rerun(&bare_s)?;
        let h = rerun(&bare_l)?;
        let q = m.solve(&cancel)?.result;
        assert!(b.converged && h.converged && q.converged);
        assert_eq!(b.fine.elements, q.temperature.fine.elements);
        assert_eq!(h.fine.elements, q.heat.fine.elements);
        let before = b.fine.surface.c;
        let after = q.temperature.fine.surface.c;
        let lb = h.fine.flux.context("Φ0")?.l2d_w_mk;
        let la = q.heat.fine.flux.context("Φ")?.l2d_w_mk;
        println!(
            "F2 {id} · {before:.6} → {after:.6} °C · ΔT {:+.6} K · L2D {lb:.6} → {la:.6} W/(mK)",
            after - before
        );
        assert!(before < after && la < lb && (after - expected).abs() < 1e-4);
        assert!(b.coarse.surface.c < q.temperature.coarse.surface.c);
    }
    Ok(())
}

#[test]
#[ignore = "uses the synthetic wall and threshold supports at municipal elevation"]
fn support_identity_and_stale_layers() -> Result<()> {
    let path = std::env::var("KIONOV_KH_LOCAL_SUPPORT")?;
    let mut study = Study::open(Path::new(&path))?;
    let signature = |study: &Study| {
        let p = &study.project;
        let c = &p.cases[1];
        let cfg = Settings::for_case(p, c);
        let view = adjacent::thermal(c, &cfg);
        let inv = view.junctions_for(Some(&cfg));
        details::identities(&view, &inv, Some(&cfg))
    };
    let schedule = |study: &Study| {
        let p = &study.project;
        let inv = crate::klimahaus::derive(p, &p.cases[1])?;
        Ok::<_, anyhow::Error>(details::derive(study, 1, &inv, Lang::De))
    };
    let original = signature(&study);
    let drawing = schedule(&study)?;
    let count = |d: &details::Schedule| {
        d.details
            .iter()
            .filter(|q| q.layers.iter().any(|b| b.id == "T"))
            .map(|q| q.count)
            .sum::<usize>()
    };
    assert_eq!(original.len(), 120);
    assert_eq!(count(&drawing), 13);
    for (wall, n) in [(true, 12), (false, 1)] {
        let mut next = study.clone();
        let q = next.project.cases[1]
            .kh_static
            .as_mut()
            .context("B")?
            .audit
            .joints
            .rafts
            .get_mut("BP01@2")
            .context("BP01")?;
        let t = if wall {
            &mut q.wall_support
        } else {
            &mut q.door_support
        };
        t.as_mut().context("T")?.lambda = 0.16;
        let current = signature(&next);
        assert_eq!(current.len(), 120);
        let mut changed = 0;
        for ((x, y), loc) in original.iter().zip(current.iter()).zip(&drawing.lines) {
            let targeted = loc.line.kind == if wall { Kind::Ground } else { Kind::Threshold };
            assert_eq!(x.token != y.token, targeted, "{}", loc.id);
            assert_eq!(x.place != y.place, targeted, "{}", loc.id);
            if targeted {
                changed += 1;
            }
        }
        assert_eq!(changed, n);
    }
    let slab = study.project.cases[1]
        .parts
        .products
        .get_mut("BP01@2")
        .context("BP01")?;
    slab.part.layers[2].mm += 1.;
    let after = signature(&study);
    assert_eq!(
        after
            .iter()
            .zip(&original)
            .filter(|(a, b)| a.token != b.token)
            .count(),
        13
    );
    let stale = schedule(&study)?;
    assert_eq!(count(&stale), 0);
    for site in stale
        .details
        .iter()
        .filter(|q| matches!(q.kind, Kind::Ground | Kind::Threshold))
    {
        assert!(
            site.note.iter().any(|v| v.contains("Auflager prüfen")),
            "{:?}",
            site.note
        );
    }
    Ok(())
}
