//! Constant-head water uptake under laboratory conditions. User-supplied
//! non-hourly times are endpoints. All budgets and fluxes are accumulated
//! by the same production steps as the hourly weather simulations.
use super::*;
use anyhow::Context;
use serde_json::{Value, json};
use std::borrow::Cow;
use std::path::Path;

pub fn measure(file: &Path, clock: &Path) -> Result<Value> {
    let p = Project::read(file)?;
    let t: Vec<f64> = serde_json::from_slice(&std::fs::read(clock)?)
        .context("Messuhr muss eine JSON-Liste mit Sekunden ab Beginn sein.")?;
    sample(&p, &t)
}
fn sample(p: &Project, t: &[f64]) -> Result<Value> {
    ensure!(
        t.len() >= 2
            && t.len() <= 500_000
            && t[0] == 0.
            && t.last().unwrap() <= &315_576_000.
            && t.windows(2)
                .all(|v| v[1].is_finite() && v[1] - v[0] >= 1e-4),
        "Messzeiten in Sekunden müssen bei null beginnen und streng steigen."
    );
    ensure!(
        !p.probes.is_empty()
            && t.len().saturating_mul(p.probes.len() + p.flux_probes.len()) <= 1_000_000,
        "Der Laborlauf braucht Messstellen und erlaubt höchstens eine Million Ablesungen."
    );
    ensure!(
        p.time_control.is_none()
            && p.rain_time.is_none()
            && !p.circulation
            && p.climate.window().is_none(),
        "Laborlauf mit konstanter Last und vorgegebenen Zeitschritten erforderlich."
    );
    let mut d = Domain::new(p, false)?;
    ensure!(
        d.conditions
            .iter()
            .all(|b| matches!(b.kind, Kind::Sealed | Kind::Fixed)
                && !b.weather
                && b.profile_csv.is_empty()),
        "Für den Laborlauf nur feste oder geschlossene Ränder verwenden."
    );
    let mut state = d.from_layers(p)?;
    let loads = d.loads(None, 0., 0.);
    let mut gauges = observations::Gauges::prepare(&d, &p.probes)?;
    let mut revision = d.revision();
    let start = d.totals(&state);
    let mut budget = Balance::default();
    if let Some(y) = d.pressure_record(&state) {
        budget.interval.include(y, 0.);
    }
    let mut last = 0.;
    let mut n = 0;
    let mut data = Vec::new();
    let mut peak_t = 0.0_f64;
    let step = p.step_minutes * 60.;
    let mut smallest = f64::INFINITY;
    for &target in t {
        let width = target - last;
        let count = (width / step - 1e-11).ceil().max(0.) as usize;
        ensure!(
            count <= 10_000_000 && n < 20_000_000,
            "Zu viele Zeitschritte"
        );
        for j in 0..count {
            let dt = width / count as f64;
            smallest = smallest.min(dt);
            d.adapt_front(p, &mut state, &loads, false)?;
            n += if p.sdirk2 {
                d.sdirk_at(&mut state, dt, &mut budget, |_| Cow::Borrowed(&loads))
            } else {
                d.controlled(&mut state, &loads, dt, &mut budget)
            }
            .with_context(|| {
                format!(
                    "Laborlauf nach {:.6} s, Zeitschritt {dt:.6} s",
                    last + j as f64 * dt
                )
            })?;
        }
        let stamp =
            DateTime::<Utc>::UNIX_EPOCH + Duration::microseconds((target * 1e6).round() as i64);
        if revision != d.revision() {
            gauges = observations::Gauges::prepare(&d, &p.probes)?;
            revision = d.revision();
        }
        gauges.record(&d, &state, start, &budget, stamp, &loads, &mut data)?;
        d.log_resolution(&p.probes, &gauges, stamp);
        for (i, y) in state.chunks_exact(2).enumerate() {
            peak_t = peak_t.max((d.temperature(i, y) - p.initial_t).abs());
        }
        last = target;
        budget.interval = Default::default();
    }
    let area: f64 = d
        .faces
        .iter()
        .filter(|s| d.conditions[s.bc].kind == Kind::Fixed)
        .map(|s| s.area)
        .sum();
    ensure!(area > 0., "Laborlauf ohne Festwertrand");
    let mut output = json!({"name":p.name,"seconds":t,"epoch":"relative","cells":d.cells.len(),
        "max_step_s":step,"min_requested_s":smallest,"steps":n,"max_temperature_change_K":peak_t,
        "fixed_m2":area,"balance":budget,"iterations":d.iterations.get(),"readings":data,
        "probes":p.probes,"flux_probes":p.flux_probes});
    if let Some(s) = d.movement {
        output["movement"] = json!(s);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Probe;

    fn column(head: f64, dir: usize) -> Result<Project> {
        let mut p = Project::demo()?;
        p.is_3d = false;
        p.layers.clear();
        p.axes = [vec![0., 1.], vec![0., 1.], vec![0., 1.]];
        p.axes[dir] = vec![0., 0.005, 0.010, 0.015, 0.020];
        p.cells = vec![Some(0); 4];
        p.initial_t = 20.;
        p.initial_rh = 100.;
        p.physics.thermal = false;
        p.physics.faces = true;
        p.gravity = true;
        p.darcy_vertical = true;
        p.mixed_pressure = true;
        p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
        p.boundaries[2 * dir] = Boundary {
            head_mm: head,
            rh: 100.,
            ..Boundary::new(Kind::Fixed)
        };
        p.boundaries[2 * dir + 1] = Boundary {
            rh: 100.,
            ..Boundary::new(Kind::Fixed)
        };
        let m = &mut p.materials[0];
        m.retention = vec![[0., 160.], [3., 120.], [12., 0.]];
        m.liquid = vec![[0., -7.], [160., -7.]];
        m.vapor = Some(vec![[0., -50.], [1000., -50.]]);
        let mut centre = [0.5; 3];
        centre[dir] = 0.0025;
        p.probes = vec![Probe {
            cylinder_axis: None,
            material: Some(0),
            name: "Zulauf".into(),
            xyz: centre,
            size: [0.; 3],
        }];
        p.step_minutes = 1.;
        Ok(p)
    }
    #[test]
    fn exact_head_pressures_and_directional_darcy_fluxes() -> Result<()> {
        for axis in [0, 1] {
            for head in [2., 20., 50.] {
                let p = column(head, axis)?;
                let d = Domain::new(&p, false)?;
                let mut y = d.from_layers(&p)?;
                let mut b = Balance::default();
                let loads = d.loads(None, 0., 0.);
                d.advance(&mut y, &loads, 100., &mut b)?;
                let f = d.locals(&y);
                let j = 1e-7 * 9.81 * (head - if axis == 1 { 20. } else { 0. }) / 0.02;
                for (i, l) in d.leaves.iter().enumerate() {
                    let mid = (l.lo[axis] + l.hi[axis]) * 0.5;
                    let exact = 9.81 * head * (1. - mid / 0.02);
                    assert!(
                        (f[i].suction + exact).abs() < 2e-6,
                        "{mid} {exact} {}",
                        f[i].suction
                    );
                    assert!((f[i].t - 20.).abs() < 1e-7);
                }
                for face in &d.faces {
                    let q = d.external_transfer(face, f[face.i], &loads);
                    let want = if face.bc == 2 * axis { j } else { -j };
                    assert!((q[0] - want).abs() < 1e-10, "{} {} {}", face.bc, q[0], want);
                    assert!((q[1] * MEGA - want * CW * 20.).abs() < 1e-4);
                }
                assert!(b.mass.abs() < 1e-9);
            }
        }
        Ok(())
    }
    #[test]
    fn mixed_pressure_residual_limit_cannot_be_bypassed_by_subcycling() -> Result<()> {
        let p = column(0.00005, 0)?;
        let d = Domain::new(&p, false)?;
        for dt in [0.03, 0.25, 7.5] {
            let r = [1., -1., 1., -1.]
                .into_iter()
                .flat_map(|x| [x * 1.28e-7 * dt, 0.])
                .collect::<Vec<_>>();
            assert!(!d.pressure_budget_ok(&r, dt));
            let small = r.iter().map(|x| x * 1e-4).collect::<Vec<_>>();
            assert!(d.pressure_budget_ok(&small, dt));
        }
        // Initially saturated horizontal sample. A short enough step
        // would have accepted the unbalanced inlet without any update.
        let mut y = d.from_layers(&p)?;
        let mut budget = Balance::default();
        let loads = d.loads(None, 0., 0.);
        d.advance(&mut y, &loads, 0.0005, &mut budget)?;
        let f = d.locals(&y);
        for face in &d.faces {
            let q = d.external_transfer(face, f[face.i], &loads);
            let want = if face.bc == 0 { 1. } else { -1. } * 1e-7 * 9.81 * 0.00005 / 0.02;
            assert!((q[0] - want).abs() < 1e-11, "{} {want}", q[0]);
        }
        Ok(())
    }

    #[test]
    fn jacobian_stays_on_the_retention_segment() -> Result<()> {
        let p = column(0., 0)?;
        let d = Domain::new(&p, false)?;
        let m = &d.materials[0];
        let eps = |x| m.retention_increment(x, 5e-6);
        for x in [119.9999995, 159.9999995, 160.] {
            assert!(eps(x) < 0.);
            assert!((x + eps(x)).is_finite());
        }
        for x in [0., 120., 120.0000001, 160.000001] {
            assert!(eps(x) > 0.);
        }
        Ok(())
    }

    #[test]
    fn timed_readings_use_all_elapsed_seconds_and_reject_bad_inputs() -> Result<()> {
        let mut p = column(2., 1)?;
        let d = sample(&p, &[0., 0.125, 1., 92., 154.1])?;
        assert_eq!(d["steps"], 6);
        assert_eq!(d["readings"].as_array().unwrap().len(), 5);
        assert!(
            (d["readings"][4]["pressure_interval"]["elapsed_s"]
                .as_f64()
                .unwrap()
                - 62.1)
                .abs()
                < 1e-9
        );
        assert!(sample(&p, &[0., 1., 1.]).is_err());
        assert!(sample(&p, &[1., 2.]).is_err());
        p.boundaries[2].rh = 98.;
        assert!(p.validate().is_err());
        p.boundaries[2].rh = 100.;
        p.mixed_pressure = false;
        assert!(p.validate().is_err());
        p.mixed_pressure = true;
        p.boundaries[2].head_mm = -2.;
        assert!(p.validate().is_err());
        Ok(())
    }
}
