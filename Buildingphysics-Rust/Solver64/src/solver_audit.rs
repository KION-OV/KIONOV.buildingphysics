// Numerical verification independent of the face-wise Jacobian and sparse solve.
// The dense reference intentionally shares the model's rates, not its derivatives.
use super::*;
use crate::project::{Contact, uniform};
use anyhow::Context;
use serde_json::{Value, json};

fn max_abs(v: impl Iterator<Item = f64>) -> f64 {
    v.map(|x| {
        if x.is_finite() {
            x.abs()
        } else {
            f64::INFINITY
        }
    })
    .fold(0., f64::max)
}

// Central differences of the complete system, including structural zeroes.
fn full_jacobian(d: &Domain, y: &[f64], loads: &[Load], dt: f64) -> Vec<Vec<f64>> {
    let n = y.len();
    let mut jac = vec![vec![0.; n]; n];
    for j in 0..n {
        let h = 2e-6 * y[j].abs().max(1.);
        let mut shift = y.to_vec();
        shift[j] = y[j] + h;
        let plus = d.rates(&shift, loads).0;
        shift[j] = y[j] - h;
        let minus = d.rates(&shift, loads).0;
        for i in 0..n {
            jac[i][j] = if i == j { 1. } else { 0. };
            jac[i][j] -= dt * (plus[i] - minus[i]) / (2. * h);
        }
    }
    jac
}

// Partial pivoting on the tiny reference problem. No ILU or Krylov iteration.
fn dense(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Result<Vec<f64>> {
    let n = b.len();
    for i in 0..n {
        let p = (i..n)
            .max_by(|&j, &k| a[j][i].abs().total_cmp(&a[k][i].abs()))
            .unwrap();
        ensure!(a[p][i].abs() > 1e-14, "Singuläre Referenzmatrix");
        a.swap(p, i);
        b.swap(p, i);
        for j in i + 1..n {
            let f = a[j][i] / a[i][i];
            for k in i + 1..n {
                a[j][k] -= f * a[i][k];
            }
            b[j] -= f * b[i];
        }
    }
    for i in (0..n).rev() {
        let trailing = (i + 1..n).map(|k| a[i][k] * b[k]).sum::<f64>();
        b[i] = (b[i] - trailing) / a[i][i];
    }
    Ok(b)
}

fn coupled() -> Result<Value> {
    let mut p = Project::demo()?;
    p.is_3d = true;
    p.gravity = true;
    p.layers.clear();
    p.axes = [vec![0., 0.02, 0.055], uniform(0.06, 2), uniform(0.05, 2)];
    p.cells = (0..8).map(|i| Some(i % 2)).collect();
    p.zones = vec![crate::tree::Zone {
        lo: [0.; 3],
        hi: [0.015; 3],
        depth: 1,
    }];
    p.contacts = vec![Contact {
        pair: [0, 1],
        thermal: 0.012,
        vapor: 1.2e8,
        liquid: 1e12,
    }];
    // Distinct contact-free interfaces besides the prescribed 0/1 contact.
    p.cells[7] = Some(2);
    // Smooth portions of synthetic storage and conductivity curves, away from
    // switching points. Distinct states exercise both upwind directions.
    for (i, m) in p.materials.iter_mut().enumerate() {
        m.adsorption.clear();
        m.retention = vec![[0., 185.], [6., 140.], [9., 1.], [10., 0.]];
        m.liquid = vec![[0., -16.5], [185., -15.]];
        m.vapor = Some(vec![[0., -10.5], [185., -11.2]]);
        m.lambda_dry = 0.28 + 0.07 * i as f64;
        m.lambda_slope = 0.001;
        m.lambda_temperature_slope = 0.0007;
    }
    let d = Domain::new(&p, false)?;
    ensure!(
        d.cells.len() == 15,
        "Unerwartete Größe des Octree-Prüfnetzes"
    );
    let mut loads = d.loads(None, 0., 0.);
    loads[0].t = 8.;
    loads[0].rh = 0.83;
    loads[0].radiation = 16.;
    loads[0].available = 1.5e-6;
    loads[0].incident = 3e-6;
    loads[1].t = 24.;
    loads[1].rh = 0.47;
    let mut initial = d.initial(19., 60.);
    for (i, u) in initial.chunks_exact_mut(2).enumerate() {
        u[0] = 45.1234 + 1.317 * ((7 * i) % 15) as f64;
        u[1] = d.state_energy(i, 16.43 + 0.338 * i as f64, u[0]);
    }
    d.reset_history(&initial);
    let dt = 90.;
    let sparse = d.jacobian(&initial, &loads, dt);
    let central = full_jacobian(&d, &initial, &loads, dt);
    let n = initial.len();
    let mut expanded = vec![vec![0.; n]; n];
    for i in 0..n {
        for (&j, &a) in d.matrix.cols[i].iter().zip(&sparse[i]) {
            expanded[i][j] = a;
        }
    }
    let jac_error = max_abs(
        central
            .iter()
            .flatten()
            .zip(expanded.iter().flatten())
            .map(|(x, y)| (x - y) / (1. + x.abs())),
    );
    let exact: Vec<_> = (0..n).map(|j| (1.37 * j as f64 + 0.5).sin()).collect();
    let b: Vec<f64> = expanded
        .iter()
        .map(|row| row.iter().zip(&exact).map(|(a, x)| a * x).sum())
        .collect();
    let x = d
        .matrix
        .solve(&sparse, &b)
        .context("BiCGSTAB im Prüffall")?;
    let linear_error = max_abs(x.iter().zip(&exact).map(|(a, b)| a - b));
    let residual = |y: &[f64]| {
        d.rates(y, &loads)
            .0
            .iter()
            .enumerate()
            .map(|(i, f)| initial[i] - y[i] + dt * f)
            .collect::<Vec<_>>()
    };
    let (step, _) = d
        .step(&initial, &loads, dt)
        .context("Newton-Schritt im Prüffall")?;
    let mut reference = initial.clone();
    for _ in 0..12 {
        let r = residual(&reference);
        if max_abs(r.iter().copied()) < 1e-11 {
            break;
        }
        let delta = dense(full_jacobian(&d, &reference, &loads, dt), r)?;
        for (u, du) in reference.iter_mut().zip(delta) {
            *u += du;
        }
    }
    let state_error = |j| {
        max_abs(
            step.iter()
                .zip(&reference)
                .skip(j)
                .step_by(2)
                .map(|(u, v)| u - v),
        )
    };
    let water_error = state_error(0);
    let energy_error = state_error(1);
    let be = max_abs(residual(&step).into_iter());
    let direct = max_abs(residual(&reference).into_iter());
    Ok(json!({
        "passed":jac_error<2e-5 && linear_error<1e-6 && be<2e-8 && direct<1e-10 && water_error<1e-7 && energy_error<1e-7 && d.bounds(&step)==0.,
        "cells":n/2,"entries_checked":n*n,"dt_s":dt,"max_abs_jacobian_delta_over_1_plus_abs_reference":jac_error,
        "max_linear_solution_error":linear_error,"max_step_delta_kg_m3":water_error,"max_step_delta_MJ_m3":energy_error,
        "max_implicit_residual":be,"max_reference_residual":direct
    }))
}

// Closed two-cell diffusion has one nonzero eigenvalue -2D/dx². Over one
// decay time, the normalized jump is exp(-1), or (1+1/n)^(-n) for BE.
fn order_check() -> Result<Value> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.gravity = false;
    p.physics = Default::default();
    p.is_3d = false;
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    let dx = 0.02;
    p.axes = [uniform(2. * dx, 2), vec![0., 1.], vec![0., 1.]];
    p.cells = vec![Some(0); 2];
    p.materials.truncate(1);
    let m = &mut p.materials[0];
    m.retention = vec![[0., 185.], [6., 140.], [9., 1.], [10., 0.]];
    m.adsorption.clear();
    m.vapor = Some(vec![[0., -50.], [185., -50.]]);
    let mut d = Domain::new(&p, false)?;
    let diffusion = 1.5e-7;
    d.set_exact_diffusion(diffusion);
    let loads = d.loads(None, 0., 0.);
    let time = dx * dx / (2. * diffusion);
    let init = [
        40.,
        d.state_energy(0, 0., 40.),
        80.,
        d.state_energy(1, 0., 80.),
    ];
    let mut errors = vec![];
    let mut discrete = 0_f64;
    let mut balance = 0_f64;
    for n in [8, 16, 32, 64] {
        let mut y = init.to_vec();
        for _ in 0..n {
            y = d
                .step(&y, &loads, time / n as f64)
                .context("Diffusionsschritt im Zweizelltest")?
                .0;
        }
        let ratio = (y[2] - y[0]) / (init[2] - init[0]);
        errors.push((ratio - (-1_f64).exp()).abs());
        discrete = discrete.max((ratio - (1. + 1. / n as f64).powi(-n)).abs());
        balance = balance.max((d.totals(&y)[0] - d.totals(&init)[0]).abs());
    }
    let order: Vec<_> = errors.windows(2).map(|v| (v[0] / v[1]).log2()).collect();
    Ok(json!({
        "passed":order.iter().all(|v|(0.9..1.1).contains(v)) && discrete<1e-7 && balance<1e-10,
        "steps":[8,16,32,64],"absolute_decay_factor_error":errors,"observed_order":order,
        "max_discrete_decay_factor_error":discrete,"max_mass_drift_kg":balance
    }))
}

pub fn solver_audit() -> Result<Value> {
    let nonlinear = coupled()?;
    let time = order_check()?;
    Ok(json!({
        "passed":nonlinear["passed"]==true && time["passed"]==true,
        "summary":format!("900 Jacobi-Einträge geprüft · Abweichung zur direkten Newton-Lösung {:.2e} kg/m³ · Zeitordnung {:.3}",
                 nonlinear["max_step_delta_kg_m3"].as_f64().unwrap_or(f64::NAN),
                 time["observed_order"][2].as_f64().unwrap_or(f64::NAN)),
        "coupled_3d":nonlinear,"two_cell_time":time
    }))
}

pub fn kinetic_audit() -> Result<Value> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = false;
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.axes = [vec![0., 0.1], vec![0., 1.], vec![0., 1.]];
    p.cells = vec![Some(0)];
    p.materials.truncate(1);
    p.materials[0].slow_fraction = 0.25;
    p.materials[0].relaxation_h = 1.;
    let d = Domain::new(&p, false)?;
    let mut y = d.initial(20., 50.);
    let w = y[0];
    d.delayed[0].set(0.);
    let exact = 0.25 * w * (1. - (1. + 60_f64 / (3600. * 0.75)).powi(-60));
    let before = d.totals(&y);
    let load = d.loads(None, 0., 0.);
    let mut b = Balance::default();
    for _ in 0..60 {
        d.advance(&mut y, &load, 60., &mut b)?;
    }
    let q = d.delayed[0].get();
    let err = (q - exact).abs();
    let end = d.totals(&y);
    Ok(
        json!({"passed":err<1e-10 && before==end && q>0.,"summary":format!("Geschlossene Probe · Speicherfehler {:.2e} kg/m³",err),"q":q,"discrete_solution":exact,"mass_change":end[0]-before[0],"energy_change":end[1]-before[1]}),
    )
}
