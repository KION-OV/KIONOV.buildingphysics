//! Equilibrium sorption cycle. Uses the same scanning law as the bulk solver.
//! Each entry [T in C, RH in percent] is a measured exposure, not a water
//! content. Durations do not enter this quasi-static material comparison.
use crate::{material::Properties, project::Project};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::path::Path;

fn pressure(m: &Properties, w: f64, prev: [f64; 2]) -> f64 {
    if m.spec.adsorption.is_empty() {
        m.suction(w)
    } else {
        m.scanning_pressure(w, prev)
    }
}

fn at(m: &Properties, prev: [f64; 2], t: f64, rh: f64) -> Result<([f64; 2], f64)> {
    ensure!(
        t.is_finite() && (-60. ..=90.).contains(&t) && rh.is_finite() && (0. ..=100.).contains(&rh),
        "Ungültige Sorptionsstufe"
    );
    let kelvin = 461500. * (t + 273.15);
    let s = -kelvin * (0.01 * rh).ln();
    let mut lo = m.dry;
    let mut hi = m.wet;
    for _ in 0..72 {
        let w = 0.5 * (lo + hi);
        if pressure(m, w, prev) > s {
            lo = w
        } else {
            hi = w
        }
    }
    let w = if rh == 0. {
        m.dry
    } else if rh == 100. {
        m.wet
    } else {
        0.5 * (lo + hi)
    };
    let actual = 100. * (-pressure(m, w, prev) / kelvin).exp();
    ensure!(
        (rh - actual).abs() < 1e-6,
        "Sollfeuchte außerhalb der Kennlinie"
    );
    let state = if m.spec.adsorption.is_empty() {
        [w, 0.]
    } else {
        m.scan(w, prev)
    };
    Ok((state, actual))
}

pub fn audit(project: &Path, index: usize, steps: &Path) -> Result<Value> {
    let p = Project::read(project)?;
    let spec = p.materials.get(index).context("Materialindex fehlt")?;
    ensure!(spec.air_gap.is_none(),"Luft besitzt keine Sorptionskurve.");
    let m = Properties::new(spec.clone(), false)?;
    ensure!(
        p.physics.kelvin && !m.multiple() && m.rpm.is_none() && !p.pore_ice,
        "Stufentest setzt Kelvin-Bezug und Einzelkurve oder einfache Hysterese ohne Eis voraus"
    );
    let schedule: Vec<[f64; 2]> = serde_json::from_slice(&std::fs::read(steps)?)?;
    ensure!(
        !schedule.is_empty() && schedule[0][1] == 0.,
        "Beim trockenen Anfangszustand beginnen"
    );
    let mut prev = [m.dry, 0.];
    let mut points = vec![];
    for [t, rh] in schedule {
        let (state, actual) = at(&m, prev, t, rh)?;
        points.push(
            json!({"T_C":t,"target_rh":rh,"actual_rh":actual,"water_kg_m3":state[0],
              "water_mass_pct":100.*(state[0]-m.dry)/spec.density,"adsorption_weight":state[1]}),
        );
        prev = state;
    }
    Ok(json!({"name":spec.name,"source":spec.source,"points":points}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reversal_is_continuous() -> Result<()> {
        let mut spec = Project::demo()?.materials[0].clone();
        spec.retention = vec![[0., 160.], [8., 70.], [12., 0.]];
        spec.adsorption = vec![[0., 160.], [8., 45.], [12., 0.]];
        spec.scan_span = 10.;
        let m = Properties::new(spec, false)?;
        let (dry, _) = at(&m, [0., 0.], 25., 0.)?;
        let (up, _) = at(&m, dry, 25., 60.)?;
        let (peak, _) = at(&m, up, 25., 90.)?;
        let (down, _) = at(&m, peak, 25., 60.)?;
        let (same, _) = at(&m, down, 25., 60.)?;
        assert!(down[0] > up[0] && peak[0] > down[0]);
        assert!((down[0] - same[0]).abs() < 1e-9);
        assert!(at(&m, dry, 25., 110.).is_err());
        Ok(())
    }
}
