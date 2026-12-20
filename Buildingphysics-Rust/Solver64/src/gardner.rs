//! Exact transient solution of the gravity Richards equation in 2D and 3D.
//! u = exp(-alpha s), w = B u, K = K0 u, G = rho g, beta = alpha G.
//! j = -BD (grad u + beta u e_y), D = K0/(B alpha).
//! The solution is an exponential steady column with constant vertical
//! flux plus a decaying transverse cosine mode. No manufactured sources.
//! The fixed-temperature heat equation must be satisfied by the actual
//! sensible enthalpy flux carried by the moving liquid at T0.
//!
//! The spatial check uses the exact *time-discrete* amplitude for
//! backward Euler. Its continuous counterpart is reported separately.
use super::*;
use serde_json::{Value, json};
use std::f64::consts::PI;
const B: f64 = 200.;
const L: f64 = 0.20;
const G: f64 = 9810.;
const BETA: f64 = 2. / L;
const ALPHA: f64 = BETA / G;
const DIFF: f64 = 1e-7;
const K0: f64 = B * ALPHA * DIFF;
const TIME: f64 = 3600.;
const T0: f64 = 20.;

fn hydro(y: f64) -> f64 {
    0.25 + 0.45 * (-BETA * y).exp()
}
fn u(r: [f64; 3], amp: f64, dim: usize) -> f64 {
    let [x, y, z] = r;
    let c = if dim == 3 { (PI * z / L).cos() } else { 1. };
    hydro(y) + 0.23 * amp * (-0.5 * BETA * y).exp() * (PI * x / L).cos() * (PI * y / L).sin() * c
}
fn domain(dim: usize, n: usize, local: bool, knots: usize, darcy: bool) -> Result<Domain> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = dim == 3;
    p.gravity = true;
    p.darcy_vertical = darcy;
    p.reuse_tangent = true;
    p.physics = crate::project::Physics::coupled();
    p.axes = std::array::from_fn(|j| {
        if j < dim {
            (0..=n).map(|i| L * i as f64 / n as f64).collect()
        } else {
            vec![0., 1.]
        }
    });
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    for (f, y) in [(2, 0.), (3, L)] {
        let pressure = -hydro(y).ln() / ALPHA;
        p.boundaries[f] = Boundary {
            t: T0,
            rh: 100. * (-pressure / (461500. * (T0 + 273.15))).exp(),
            ..Boundary::new(Kind::Fixed)
        };
    }
    p.cells = vec![Some(0); n.pow(dim as u32)];
    if local {
        p.zones = vec![crate::tree::Zone {
            lo: [0.; 3],
            hi: [L * 0.5, L, 1.],
            depth: 1,
        }];
    }
    p.materials.truncate(1);
    let m = &mut p.materials[0];
    m.retention.clear();
    m.liquid.clear();
    m.vapor = Some(vec![[0., -50.], [B, -50.]]);
    m.liquid_axes = [1.; 3];
    for i in 0..=knots {
        // span of alpha*s covers u=1 down to exp(-3). The dry
        // continuation below the test range is never evaluated.
        let z = 3. * i as f64 / knots as f64;
        let w = B * (-z).exp();
        m.retention.push([(1. + z / ALPHA).log10(), w]);
        m.liquid.push([w, (K0 * (-z).exp()).log10()]);
    }
    m.liquid.push([0., -30.]);
    m.liquid.reverse();
    m.retention.push([10., 0.]);
    Domain::new(&p, false)
}
fn run(
    dim: usize,
    n: usize,
    local: bool,
    steps: usize,
    knots: usize,
    darcy: bool,
) -> Result<Value> {
    ensure!(
        (2..=3).contains(&dim)
            && (2..=64).contains(&n)
            && n % 2 == 0
            && (1..=256).contains(&steps)
            && (16..=8192).contains(&knots),
        "Prüfraster oder Stützstellenzahl ungültig"
    );
    let start = std::time::Instant::now();
    let d = domain(dim, n, local, knots, darcy)?;
    let dt = TIME / steps as f64;
    let rate = DIFF * (dim as f64 * (PI / L).powi(2) + 0.25 * BETA * BETA);
    let discrete = (1. + dt * rate).powi(-(steps as i32));
    let continuous = (-TIME * rate).exp();
    let x = d
        .leaves
        .iter()
        .map(|l| std::array::from_fn(|j| 0.5 * (l.lo[j] + l.hi[j])))
        .collect::<Vec<_>>();
    let volume = d.cells.iter().map(|c| c.volume).sum::<f64>();
    let mut y = d.initial(T0, 50.);
    for (i, &r) in x.iter().enumerate() {
        let w = B * u(r, 1., dim);
        y[2 * i] = w;
        y[2 * i + 1] = d.state_energy(i, T0, w);
    }
    d.reset_history(&y);
    let mut expected = d.totals(&y);
    let loads = d.loads(None, 0., 0.);
    let mut temp = 0_f64;
    let mut water_range = [B, 0.];
    for k in 0..steps {
        let Some((next, b)) = d.step(&y, &loads, dt) else {
            bail!("Richards-Prüfung {dim}D n={n} lokal={local}, Zeitschritt {k} fehlgeschlagen")
        };
        expected[0] += dt * b.mass;
        expected[1] += dt * b.heat_mj;
        for (i, f) in next.chunks_exact(2).enumerate() {
            temp = temp.max((d.temperature(i, f) - T0).abs());
            water_range[0] = water_range[0].min(f[0]);
            water_range[1] = water_range[1].max(f[0]);
        }
        y = next;
    }
    let errors = |amplitude| {
        let mut squared = 0.;
        let mut peak = 0_f64;
        for (i, &r) in x.iter().enumerate() {
            let e = y[2 * i] - B * u(r, amplitude, dim);
            squared += e * e * d.cells[i].volume;
            peak = peak.max(e.abs());
        }
        [(squared / volume).sqrt(), peak]
    };
    let done = d.totals(&y);
    let balance = [
        (done[0] - expected[0]) / volume,
        1e6 * (done[1] - expected[1]) / volume,
    ];
    let spatial = errors(discrete);
    let duration = start.elapsed().as_secs_f64();
    let ok = balance[0].abs() <= 1e-6
        && balance[1].abs() <= 1.
        && temp < 1e-5
        && water_range[0] > B * (-3_f64).exp()
        && water_range[1] < B
        && spatial.iter().all(|x| x.is_finite());
    Ok(
        json!({"dim":dim,"n":n,"local":local,"darcy":darcy,"cells":d.cells.len(),"steps":steps,
        "knots":knots,"dt_s":dt,"seconds":duration,"iterations":d.solve_statistics(),"discrete":discrete,
        "continuous":continuous,"spatial_rmse_kg_m3":spatial[0],"spatial_max_kg_m3":spatial[1],
        "total_rmse_kg_m3":errors(continuous)[0],"total_max_kg_m3":errors(continuous)[1],
        "temperature_peak_k":temp,"balance_kg_m3_J_m3":balance,"water_span_kg_m3":water_range,"passed_balance":ok}),
    )
}

pub fn audit(
    dim: usize,
    n: usize,
    local: bool,
    steps: usize,
    knots: usize,
    darcy: bool,
) -> Result<Value> {
    run(dim, n, local, steps, knots, darcy)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gardner_mode_converges_on_the_actual_faces() -> Result<()> {
        for (dim, local) in [(2, true), (3, false)] {
            let mut last = f64::INFINITY;
            for n in [4, 8] {
                let r = run(dim, n, local, 2, 96, true)?;
                let error = r["spatial_rmse_kg_m3"].as_f64().unwrap();
                assert!(r["passed_balance"] == true && error < last * 0.65, "{r}");
                last = error;
            }
        }
        Ok(())
    }
}
