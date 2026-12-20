//! Horizontal liquid-only similarity test. Boundary data and initial
//! conditions are the same as --uptake. Different meshes in space and time,
//! with both sides of the physical 15 mm readout at 177 mm exactly aligned.
//! No reference profiles or source coefficients are read by the solver.
use super::*;
use serde_json::{Value, json};
use std::borrow::Cow;
use std::path::Path;

fn grid(nx: usize) -> Vec<f64> {
    // 0, 4.5, 19.5, ..., 589.5, 600 mm. Equal subdivisions of each interval.
    let mut x = vec![0.];
    x.extend((0..40).map(|k| (4.5 + 15. * k as f64) * 0.001));
    x.push(0.6);
    let mut y = vec![0.];
    for r in x.windows(2) {
        for i in 1..=nx {
            y.push(if i == nx {
                r[1]
            } else {
                r[0] + (r[1] - r[0]) * i as f64 / nx as f64
            });
        }
    }
    // A metre-scale tail matters for the pine curve at the similarity
    // time used here. Guard cells beyond 0.6 m refine with the rest of
    // the grid. The last boundary is always closed, 3 m from the inlet.
    for j in 1..=24 * nx {
        let r = j as f64 / (24 * nx) as f64;
        y.push(0.6 + 0.3 * r + 2.1 * r * r);
    }
    y
}
fn plane_average(x: &[f64], y: &[f64]) -> f64 {
    let mut v = 0.;
    for (r, avg) in x.windows(2).zip(y) {
        let size = (r[1].min(0.1845) - r[0].max(0.1695)).max(0.);
        v += size / 0.015 * avg;
    }
    v
}

pub fn profile(
    file: &Path,
    index: usize,
    nx: usize,
    nt: usize,
    scale: f64,
    second: bool,
) -> Result<Value> {
    use anyhow::Context;
    let p = Project::read(file)?;
    ensure!(
        index < p.materials.len()
            && (1..=64).contains(&nx)
            && (1..=256).contains(&nt)
            && (10.0..=1.0e10).contains(&scale)
            && scale / (20. * nt as f64).powi(2) > 1e-6,
        "Materialnummer, Zellzahl, Zeitschritt oder Bezugszeit ungültig"
    );
    let mut q = super::uptake::test_project(&p, index, 32, false)?;
    q.sdirk2 = second;
    q.hydraulic_newton = true;
    q.reuse_tangent = true;
    q.axes[0] = grid(nx);
    q.cells = vec![Some(0); q.axes[0].len() - 1];
    q.refinement_axes = [true, false, false];
    q.moving_front = p.moving_front;
    let mut d = Domain::new(&q, false)?;
    let mut y = d.initial(20., 50.);
    let w0 = y[0];
    let start = d.totals(&y);
    let loads = d.loads(None, 0., 0.);
    let mut total = Balance::default();
    let mut previous = 0.;
    let mut ticks = 0;
    let mut samples = Vec::new();
    let mut speed = Vec::new();
    const OUTPUT: [usize; 10] = [5, 10, 14, 16, 17, 18, 19, 20, 21, 22];
    for j in 1..=22 * nt {
        let t = scale * (j as f64 / (20. * nt as f64)).powi(2);
        let dt = t - previous;
        d.adapt_front(&q, &mut y, &loads, false)?;
        ticks += if second {
            d.sdirk_at(&mut y, dt, &mut total, |_| Cow::Borrowed(&loads))
        } else {
            d.controlled(&mut y, &loads, dt, &mut total)
        }
        .with_context(|| format!("t={previous} s bis {t} s"))?;
        previous = t;
        if j < 10 * nt && j != 5 * nt {
            continue;
        }
        let f = d.fields(&y);
        let w = f.iter().map(|(_, a)| a.water).collect::<Vec<_>>();
        let rh = f.iter().map(|(_, a)| a.rh).collect::<Vec<_>>();
        let live;
        let x = if d.movement.is_some() {
            live = std::iter::once(0.)
                .chain(d.leaves.iter().map(|u| u.hi[0]))
                .collect::<Vec<_>>();
            &live
        } else {
            &q.axes[0]
        };
        let pw = plane_average(x, &w);
        let pr = plane_average(x, &rh);
        speed.push([t, pw, pr]);
        if j % nt != 0 || !OUTPUT.contains(&(j / nt)) {
            continue;
        }
        let temp = f.iter().map(|(_, a)| (a.t - 20.).abs()).fold(0., f64::max);
        let storage = d.totals(&y);
        samples.push(json!({"j":j/nt,"t_s":t,"water":w,"rh":rh,"probe":[pw,pr],
            "uptake_kg_m2":storage[0]-start[0],"last_change":w.last().unwrap()-w0,
            "mass_error":storage[0]-start[0]-total.mass,
            "energy_error":(storage[1]-start[1]-total.heat_mj)*MEGA,"temperature_error":temp}));
        if d.movement.is_some() {
            samples.last_mut().unwrap()["x"] = json!(x);
        }
    }
    let mut output = json!({"scale_s":scale,"initial":w0,"material":index,"nx":nx,"nt":nt,
        "second":second,"steps":ticks,"calls":22*nt,"x":q.axes[0],"iterations":d.iterations.get(),
        "samples":samples,"probe":speed});
    if let Some(stats) = d.movement {
        output["movement"] = json!(stats);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_integral_of_linear_profiles() {
        for n in [1, 2, 4, 8, 16, 32, 64] {
            let x = grid(n);
            assert_eq!(x.len(), 65 * n + 1);
            let mut inside = 0;
            let v = x
                .windows(2)
                .map(|r| {
                    let z = 0.5 * (r[0] + r[1]);
                    if z > 0.1695 && z < 0.1845 {
                        inside += 1;
                    }
                    1.5 + 2. * z
                })
                .collect::<Vec<_>>();
            assert_eq!(inside, n);
            assert!((plane_average(&x, &v) - (1.5 + 2. * 0.177)).abs() < 1e-13);
        }
    }
}
