//! The fixed 2x2 torque balance, a hydrostatic column and the 3D power
//! identity are verification. Compare dimensionless velocity and heat flux
//! against de Vahl Davis (square) and Tric et al. (cube). Benchmark numbers
//! refer to the heated wall with radiation and humidity switched off.
use super::*;
use crate::{material::Material, project::uniform};
const L: f64 = 0.010;
fn grid(nx: usize, ny: usize, nz: usize) -> Result<Project> {
    let mut p = Project::demo()?;
    p.name = "Auftrieb · quadratische Kammer".into();
    p.circulation = true;
    p.gravity = true;
    p.is_3d = nz > 1;
    p.layers.clear();
    p.contacts.clear();
    p.zones.clear();
    p.overrides.clear();
    let mut m = Material::still_air(0, 1000. * L);
    m.air_gap.as_mut().unwrap().emissivities = [0.; 2];
    m.lambda_temperature_slope = 0.;
    m.lambda_dry = MU * m.heat_capacity / 0.71;
    p.materials = vec![m];
    p.axes = [
        uniform(L, nx),
        uniform(L, ny),
        if nz > 1 { uniform(L, nz) } else { vec![0., 1.] },
    ];
    p.cells = vec![Some(0); nx * ny * nz];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    Ok(p)
}
fn fields(d: &Domain, thermal: impl Fn(f64, f64, f64) -> (f64, f64)) -> Vec<f64> {
    let mut y = Vec::new();
    for (i, c) in d.leaves.iter().enumerate() {
        let x = |k: usize| (c.lo[k] + c.hi[k]) / (2. * L);
        let (t, vp) = thermal(x(0), x(1), x(2));
        let w = vp / (RV * (t + 273.15));
        y.extend([w, d.state_energy(i, t, w)]);
    }
    y
}
fn diagram() -> Result<Value> {
    let d = Domain::new(&grid(2, 2, 1)?, false)?;
    let c = d.cavity.as_ref().unwrap();
    let mut examples = Vec::new();
    let mut err = 0_f64;
    for (dt, dp) in [(1., 0.), (-1., 0.), (0., 800.), (-0.2, 500.)] {
        let y = fields(&d, |x, _, _| {
            if x < 0.5 {
                (20. + dt, 500. + dp)
            } else {
                (20., 500.)
            }
        });
        let f = d.locals(&y);
        let q = c.volumes(&f);
        let lift = G * (c.density * dt / TR + (RV / RD - 1.) * dp / (RV * TR));
        // Four equal edges, all with speed u. Viscous dissipation is
        // 8 mu u² longitudinal, 8 transverse, 8 no-slip wall. Driving
        // power is delta(force density) * (L/2)^2 * u per unit depth.
        let u = lift * (L * 0.5).powi(2) / (24. * MU);
        let mut defect = 0_f64;
        for (face, &vol) in c.faces.iter().zip(&q) {
            let want = if (face.axis == 1 && d.leaves[face.a].lo[0] == 0.)
                || (face.axis == 0 && d.leaves[face.a].lo[1] > 0.)
            {
                u
            } else {
                -u
            };
            defect = defect.max((vol / face.area - want).abs());
        }
        err = err.max(defect);
        examples.push(json!({"delta_temperature":dt,"delta_pressure_vapor":dp,"analytic_speed":u,"max_abs_error":defect,"audit":c.summary(&d,&f)}));
    }
    Ok(json!({"cases":examples,"max_speed_error":err,"passed":err<1e-12}))
}
fn irregular() -> Result<Value> {
    let mut p = grid(6, 5, 4)?;
    p.axes[0] = vec![0., 0.0007, 0.002, 0.005, 0.007, 0.009, L];
    p.axes[1] = vec![0., 0.001, 0.002, 0.005, 0.008, L];
    // Internal solid obstacle and a re-entrant corner.
    for i in [8, 38, 10, 40, 70, 100, 100 + 6] {
        p.cells[i] = None;
    }
    let d = Domain::new(&p, false)?;
    let c = d.cavity.as_ref().unwrap();
    let still = fields(&d, |_, y, _| (21. - y * 10., 1200. - 100. * y));
    let zero = c.summary(&d, &d.locals(&still));
    let y = fields(&d, |x, y, z| (18. + x + 2. * y - z, 900. - 200. * x * z));
    let field = d.locals(&y);
    let s = c.summary(&d, &field);
    let mut rates = vec![0.; y.len()];
    c.transport(&d, &field, &mut rates);
    let mass: f64 = rates.iter().step_by(2).sum();
    let heat: f64 = rates.iter().skip(1).step_by(2).sum::<f64>() * MEGA;
    let passed = zero.peak_speed_m_s < 1e-12
        && s.peak_speed_m_s > 1e-6
        && s.max_volume_defect_m3_s < 1e-16
        && s.dissipation_w > 0.
        && s.work_error_w < 1e-9 * s.dissipation_w
        && mass.abs() < 1e-16
        && heat.abs() < 1e-9;
    Ok(
        json!({"hydrostatic":zero,"buoyancy":s,"net_heat_w":heat,"net_moisture_kg_s":mass,"passed":passed}),
    )
}
fn square(n: usize, momentum: bool, ra: f64) -> Result<Value> {
    benchmark(n, momentum, ra, false)
}
fn midline(
    d: &Domain,
    field: &[Local],
    length: f64,
    alpha: f64,
    axis: usize,
    n: usize,
) -> Result<[f64; 3]> {
    // At even n the normal velocities are stored on the midplane itself.
    let c = d.cavity.as_ref().unwrap();
    let mut u = vec![f64::NAN; n];
    for (f, q) in c.faces.iter().zip(c.volumes(field)) {
        let a = &d.leaves[f.a];
        if f.axis != axis || (a.hi[axis] / length - 0.5).abs() > 1e-10 {
            continue;
        }
        let j = (a.lo[1 - axis] * n as f64 / length).round() as usize;
        u[j] = q * length / (f.area * alpha);
    }
    ensure!(
        u.iter().all(|v| v.is_finite()),
        "Unvollständige Mittellinie"
    );
    let (j, &peak) = u
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap();
    let ym = if j == 0 { -peak } else { u[j - 1] };
    let yp = if j + 1 == n { -peak } else { u[j + 1] };
    let a = 0.5 * (ym + yp) - peak;
    let b = 0.5 * (yp - ym);
    let at = if a < 0. {
        (-0.5 * b / a).clamp(-0.5, 0.5)
    } else {
        0.
    };
    Ok([
        peak + (a * at + b) * at,
        (j as f64 + 0.5 + at) / n as f64,
        peak,
    ])
}
pub fn reference(n: usize, ra: f64, dim: usize) -> Result<Value> {
    ensure!(
        (dim == 2 || dim == 3) && n >= 4 && n <= if dim == 2 { 80 } else { 48 },
        "Referenz benötigt 2D oder 3D mit gerader Auflösung 4–80 bzw. 4–48"
    );
    benchmark(n, true, ra, dim == 3)
}
fn benchmark(n: usize, momentum: bool, ra: f64, cube: bool) -> Result<Value> {
    ensure!(
        n % 2 == 0 && (ra == 1000. || ra == 10000.),
        "Unbekannter Referenzfall"
    );
    let mut p = grid(n, n, if cube { n } else { 1 })?;
    p.momentum = momentum;
    let length = L * (ra / 1000.).cbrt();
    for axis in 0..if cube { 3 } else { 2 } {
        p.axes[axis] = uniform(length, n);
    }
    p.materials[0].air_gap.as_mut().unwrap().thickness_mm = length * 1000.;
    let m = &p.materials[0];
    let alpha = m.lambda_dry / (m.density * m.heat_capacity);
    let nu = MU / m.density;
    let dt = ra * TR * nu * alpha / (G * length.powi(3));
    for (i, sign) in [1., -1.].into_iter().enumerate() {
        let mut b = Boundary::new(Kind::Fixed);
        b.t = 20. + sign * dt * 0.5;
        b.rh = 0.01;
        p.boundaries[i] = b;
    }
    let d = Domain::new(&p, false)?;
    let mut y = fields(&d, |x, _, _| (20. + dt * (0.5 - x * L / length), 0.));
    let start = d.totals(&y);
    let mut budget = Balance::default();
    let mut loads = d.loads(None, 0., 0.);
    // The dry analytical limit has zero partial pressure on both plates.
    for load in &mut loads {
        load.rh = 0.;
    }
    let mut delta = f64::INFINITY;
    let mut steps = 0;
    for _ in 0..50 {
        let old = d.locals(&y);
        steps += d.advance(&mut y, &loads, 0.5 * length * length / alpha, &mut budget)?;
        delta = d
            .locals(&y)
            .iter()
            .zip(&old)
            .map(|(a, b)| (a.t - b.t).abs())
            .fold(0., f64::max);
        if std::env::var_os("HYGRO3D_CAVITY_TRACE").is_some() {
            eprintln!("Ra {ra} n {n} steps {steps} delta {delta:.7} K");
        }
        if delta < 1e-6 {
            break;
        }
    }
    let field = d.locals(&y);
    let q = |j| {
        d.faces
            .iter()
            .filter(|s| s.bc == j)
            .map(|s| d.boundary_flux(s, field[s.i], &loads)[1] * MEGA)
            .sum::<f64>()
    };
    let norm = dt * m.lambda_dry * if cube { length } else { 1. };
    let hot = q(0) / norm;
    let cold = -q(1) / norm;
    let energy = (d.totals(&y)[1] - start[1] - budget.heat_mj) * MEGA;
    let c = d.cavity.as_ref().unwrap().summary(&d, &field);
    let reference = match (cube, ra == 1000.) {
        (true, true) => 1.070,
        (true, false) => 2.054,
        (false, true) => 1.117,
        (false, false) => 2.238,
    };
    let velocity = if cube {
        Value::Null
    } else {
        let reference_u = if ra == 1000. {
            [3.649, 0.813]
        } else {
            [16.178, 0.823]
        };
        let reference_v = if ra == 1000. {
            [3.697, 0.178]
        } else {
            [19.617, 0.119]
        };
        let u = midline(&d, &field, length, alpha, 0, n)?;
        let v = midline(&d, &field, length, alpha, 1, n)?;
        let relative = (u[0] / reference_u[0] - 1.)
            .abs()
            .max((v[0] / reference_v[0] - 1.).abs());
        let position = (u[1] - reference_u[1])
            .abs()
            .max((v[1] - reference_v[1]).abs());
        json!({"u_y_at_x_half":u,"v_x_at_y_half":v,"reference_u":reference_u,"reference_v":reference_v,
            "relative":relative,"position":position,"within":relative<=0.03&&position<=0.03})
    };
    let stationary = delta < 1e-5 && (hot - cold).abs() < 1e-4;
    let within = stationary
        && (hot / reference - 1.).abs() <= 0.02
        && (cube || velocity["within"] == true)
        && energy.abs() < 1e-3
        && c.inertia_residual_sqrt_w.is_finite()
        && c.max_volume_defect_m3_s < 1e-13;
    Ok(
        json!({"n":n,"dimension":if cube{3}else{2},"steps":steps,"momentum":momentum,"Ra":ra,"reference_Nu0":reference,"Pr":nu/alpha,"delta_t":dt,
        "max_change_k":delta,"hot_Nu":hot,"cold_Nu":cold,"delta_Nu_wall":hot-reference,
        "defect_j":energy,"flow":c,"stationary":stationary,"velocity":velocity,"within":within}),
    )
}
fn vent(n: usize) -> Result<Project> {
    use crate::project::AirPort;
    let mut p = grid(1, n, 1)?;
    p.boundaries[4] = Boundary::new(Kind::Outdoor);
    p.boundaries[4].weather = false;
    p.boundaries[5] = Boundary::new(Kind::Indoor);
    p.component_balance = true;
    for j in 0..2 {
        let y = if n == 1 {
            L * 0.5
        } else {
            L * (0.1 + 0.8 * j as f64)
        };
        let mut a = AirPort::slit(format!("Anschluss {j}"), [L * 0.5, y, 0.5], 4 + j);
        a.reference_y = 0.5 * L;
        p.air_ports.push(a);
    }
    Ok(p)
}
fn slit_audit() -> Result<Value> {
    // One well-mixed cell with two identical openings in series.
    // The inflow is prescribed by the upstream reservoir. For vapour
    // and enthalpy in the unsaturated regime, implicit Euler gives
    // y1=(y0+a*y_in)/(1+a), a=dt |Q|/V. No transport boundary in 2D.
    let mut cases = Vec::new();
    let mut passed = true;
    for dp in [-1.2, 1.2] {
        for zeta in [0., 1.5] {
            let mut p = vent(1)?;
            p.air_ports[0].pressure_pa = dp;
            for x in &mut p.air_ports {
                x.zeta = zeta;
            }
            p.boundaries[4].t = 26.;
            p.boundaries[4].rh = 55.;
            p.boundaries[5].t = 16.;
            p.boundaries[5].rh = 65.;
            let rho = p.materials[0].density;
            let cap = p.materials[0].heat_capacity * rho;
            let d = Domain::new(&p, false)?;
            let l = d.loads(None, 0., 0.);
            let mut y = fields(&d, |_, _, _| (20., 900.));
            let original = y.clone();
            let (mut budget, dt) = (Balance::default(), 10.);
            let steps = d.advance(&mut y, &l, dt, &mut budget)?;
            let (t, rh, j) = if dp > 0. {
                (26., 0.55, 0)
            } else {
                (16., 0.65, 1)
            };
            let v = rh * saturation(t) / (RV * (273.15 + t));
            let h = cap * t + (LATENT + CV * t) * v;
            let r = 2. * (12. * MU * 0.10 / (1e-4 * 1e-6));
            let k = zeta * rho / 1e-8;
            let q = 2. * dp.abs() / (r + (r * r + 4. * k * dp.abs()).sqrt());
            let a = q * dt / (L * L);
            let want_w = (original[0] + a * v) / (1. + a);
            let want_h = (original[1] * MEGA + a * h) / (1. + a);
            let c = d.cavity.as_ref().unwrap();
            let f = d.locals(&y);
            let flows = c.air_flows(&f, &l);
            let stats = c.summary_at(&d, &f, &l);
            let meter = d.heat_inventory(&y).unwrap().cumulative;
            let mt = meter.total();
            let q_error = (flows[j].inlet_m3_s / q - 1.).abs();
            let w_error = (want_w - y[0]).abs();
            let h_error = (want_h - y[1] * MEGA).abs();
            let dw = (y[0] - original[0]) * L * L;
            let dh = (y[1] - original[1]) * L * L * MEGA;
            let ok = steps == 1
                && q_error < 1e-8
                && w_error < 1e-9
                && h_error < 0.003
                && stats.work_error_w < 1e-12
                && (flows[j].pressure_loss_pa - 0.6).abs() < 1e-8
                && stats.max_volume_defect_m3_s < 1e-15
                && (budget.air_in_m3 - q * dt).abs() < 1e-12
                && (budget.air_out_m3 - q * dt).abs() < 1e-12
                && (budget.advected_vapor_kg - dw).abs() < 1e-12
                && (budget.advected_heat_j - dh).abs() < 1e-6
                && (budget.mass - dw).abs() < 1e-12
                && (budget.heat_mj * MEGA - dh).abs() < 1e-6
                && (mt.mass() - dw).abs() < 1e-12
                && (mt.energy() - dh).abs() < 1e-6
                && (mt.air_in_m3 - q * dt).abs() < 1e-12
                && (mt.air_out_m3 - q * dt).abs() < 1e-12
                && (meter.outside.vapor_kg * dp) > 0.
                && (meter.inside.vapor_kg * dp) < 0.;
            passed &= ok;
            cases.push(json!({"pressure_pa":dp,"zeta":zeta,"steps":steps,"expected_m3_s":q,"error_rate_relative":q_error,
                "error_water_kg_m3":w_error,"error_energy_j_m3":h_error,"flows":flows,"balance":budget,
                "accumulated":meter,"flow_summary":stats,"passed":ok}));
        }
    }
    Ok(json!({"passed":passed,"cases":cases}))
}
pub fn audit(full: bool) -> Result<Value> {
    let ports = slit_audit()?;
    let torque = diagram()?;
    let body = irregular()?;
    let mut seq = Vec::new();
    let mut passed = ports["passed"] == true && torque["passed"] == true && body["passed"] == true;
    for ra in [1000., 10000.] {
        for motion in [false, true] {
            for n in [8, 16, 32] {
                let v = square(n, motion, ra)?;
                if motion && n == 32 {
                    passed &= v["within"] == true
                }
                if std::env::var_os("HYGRO3D_PROGRESS").is_some() {
                    eprintln!(
                        "Ra {ra} 2D {n} motion {motion} Nu {} U {}",
                        v["hot_Nu"], v["velocity"]["relative"]
                    );
                }
                seq.push(v);
            }
        }
        let levels: &[usize] = if !full {
            &[4, 6, 8]
        } else if ra == 1000. {
            &[4, 6, 8, 12, 16]
        } else {
            &[4, 6, 8, 12, 16, 24, 32]
        };
        for &n in levels {
            let v = benchmark(n, true, ra, true)?;
            if n == *levels.last().unwrap() {
                passed &= v["within"] == true
            }
            if std::env::var_os("HYGRO3D_PROGRESS").is_some() {
                eprintln!("Ra {ra} 3D {n} Nu {}", v["hot_Nu"]);
            }
            seq.push(v);
        }
    }
    passed &= seq.iter().all(|v| v["stationary"] == true);
    Ok(
        json!({"slits":ports,"torque":torque,"geometry":body,"cavity":seq,
        "reference":["https://doi.org/10.1002/fld.1650030305","https://doi.org/10.1016/S0017-9310(00)00037-5"],
        "limits":{"Nu0_relative":0.02,"speed_relative_2d":0.03,"position_2d":0.03,"balance_j":1e-3},
        "full":full,"scope":"Analytische Fugenströmung mit Dampf und Wärme. Trockene, laminare Konvektion in geschlossenen Hohlräumen bei Ra 1000 und 10000. Stokes ist eine Vergleichsvariante. Für die Ergebnisgrenzen zählt das feinste Netz mit Trägheit.",
        "passed":passed}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coupled_air_sparse_permutation_retains_momentum_and_volume() -> Result<()> {
        for ports in [false, true] {
            let mut p = grid(5, 6, 4)?;
            p.momentum = true;
            if ports {
                use crate::project::AirPort;
                p.boundaries[0] = Boundary::new(Kind::Indoor);
                p.boundaries[1] = Boundary::new(Kind::Indoor);
                for k in 0..2 {
                    let mut a = AirPort::slit(
                        format!("Fuge {k}"),
                        [0.001 + 0.008 * k as f64, 0.001 + 0.008 * k as f64, 0.004],
                        k,
                    );
                    a.pressure_pa = 0.03 * k as f64;
                    p.air_ports.push(a);
                }
            }
            p.cells[5 * (6 + 2) + 1] = None;
            let old = Domain::new(&p, false)?;
            p.coupled_air = true;
            let new = Domain::new(&p, false)?;
            let y = fields(&old, |x, y, z| {
                (17. + 5. * x - 2. * y, 1200. + 90. * x - 30. * z)
            });
            let l = old.loads(None, 0., 0.);
            let c = old.cavity.as_ref().unwrap();
            let d = new.cavity.as_ref().unwrap();
            let a = c.volumes_at(&old.locals(&y), &l);
            let b = d.volumes_at(&new.locals(&y), &l);
            assert_eq!(a.len(), b.len());
            assert!(a.iter().any(|q| q.abs() > 1.0e-10));
            for (x, y) in a.iter().zip(&b) {
                assert!((x - y).abs() < 2.0e-15, "{x} {y}");
            }
            let s = d.summary_at(&new, &new.locals(&y), &l);
            assert!(
                s.factor_entries >= s.modes
                    && s.max_volume_defect_m3_s < 1.0e-14
                    && s.work_error_w.abs() < 1.0e-12
            );
        }
        Ok(())
    }
    #[test]
    fn coupled_air_velocity_derivative_at_small_and_large_peclet() -> Result<()> {
        let d = Domain::new(&grid(2, 2, 1)?, false)?;
        let c = d.cavity.as_ref().unwrap();
        let f = &c.faces[0];
        let field = d.locals(&fields(&d, |x, y, _| {
            (12. + 15. * x + 3. * y, 340. + 830. * x + 50. * y)
        }));
        let (a, b) = (field[f.a], field[f.b]);
        let scale = f.area * RV * TR / (f.da / a.vapor + f.db / b.vapor);
        for pe in [
            -1800., -50.1, -13., -2., -0.1, -0.01, -1e-5, 0., 1e-7, 1e-2, 0.12, 2., 5., 30., 150.,
            3e4_f64,
        ] {
            let q = pe * scale;
            let h = 2e-6 * q.abs().max(scale * 0.02);
            let u = c.advect(f, q + h, a, b);
            let v = c.advect(f, q - h, a, b);
            let exact = c.advective_slope(f, q, a, b);
            for j in 0..2 {
                let fd = (u[j] - v[j]) / (2. * h);
                assert!(
                    (fd - exact[j]).abs() < 5e-7 * fd.abs().max(1e-6),
                    "{pe} {j} {fd} {}",
                    exact[j]
                );
            }
        }
        Ok(())
    }
    #[test]
    fn coupled_air_recovers_an_independent_thermal_direction() -> Result<()> {
        // Differentiate the *full* heat/moisture residual by solving the
        // flow problem at two perturbed states. Recover the imposed vector
        // through a single analytic augmented step at the centre state.
        for (mut p, momentum, dt) in [
            (grid(4, 5, 1)?, false, 0.2),
            (grid(4, 3, 2)?, true, 0.2),
            (vent(7)?, true, 0.2),
            (grid(16, 16, 1)?, true, 0.01),
        ] {
            p.momentum = momentum;
            p.coupled_air = true;
            if !p.air_ports.is_empty() {
                p.air_ports[0].pressure_pa = 0.035;
                p.boundaries[4].t = 26.;
                p.boundaries[4].rh = 50.;
                p.air_ports[0].length_mm = 10.;
                p.air_ports[1].length_mm = 10.;
            }
            let d = Domain::new(&p, false)?;
            let l = d.loads(None, 0., 0.);
            let state = |h: f64| {
                fields(&d, |x, y, z| {
                    let z = if p.is_3d { z } else { 0. };
                    (
                        14. + 5. * x + 1.5 * y + z + h * (x - 0.4 * y + 0.6 * z),
                        730. + 200. * y - 50. * x + h * (40. * x + 10. * z - 55. * y),
                    )
                })
            };
            let delta = 0.003;
            let y = state(0.);
            let u = state(delta);
            let v = state(-delta);
            let (a, _) = d.rates(&u, &l);
            let (b, _) = d.rates(&v, &l);
            let target: Vec<_> = (0..y.len()).map(|i| (u[i] - v[i]) / (2. * delta)).collect();
            let rhs: Vec<_> = (0..y.len())
                .map(|i| target[i] - dt * (a[i] - b[i]) / (2. * delta))
                .collect();
            let mut stats = IterationStats::default();
            let mut on = true;
            let result = d
                .newton_direction(&y, &l, dt, &[], &rhs, &mut stats, &mut on, 1e-8)
                .unwrap();
            assert!(on && stats.air_corrections == 1 && stats.air_linear_fallbacks == 0);
            for j in 0..2 {
                let pairs = (j..y.len()).step_by(2);
                let error = pairs
                    .clone()
                    .map(|i| (result[i] - target[i]).powi(2))
                    .sum::<f64>();
                let norm = pairs.map(|i| target[i].powi(2)).sum::<f64>();
                assert!(
                    (error / norm).sqrt() < 1.5e-4,
                    "{} cells, {j}: {}",
                    d.cells.len(),
                    (error / norm).sqrt()
                );
            }
        }
        Ok(())
    }
    #[test]
    fn coupled_air_slit_flow_closes_both_ledgers() -> Result<()> {
        let mut p = vent(4)?;
        p.coupled_air = true;
        p.momentum = true;
        p.boundaries[4].t = 24.;
        p.air_ports[0].pressure_pa = 0.2;
        p.air_ports[0].gap_mm = 3.;
        p.air_ports[1].gap_mm = 3.;
        p.reuse_tangent = true;
        let d = Domain::new(&p, false)?;
        let y = fields(&d, |_, y, _| (19. + y, 850. + 120. * y));
        let l = d.loads(None, 0., 0.);
        let dt = 30.;
        let (next, budget) = d.step(&y, &l, dt).unwrap();
        assert!(d.solve_statistics().air_corrections > 0);
        let before = d.totals(&y);
        let after = d.totals(&next);
        assert!((after[0] - before[0] - dt * budget.mass).abs() < 2e-11);
        assert!((after[1] - before[1] - dt * budget.heat_mj).abs() < 2e-11);
        assert!((budget.air_in_m3 - budget.air_out_m3).abs() < 1e-13 && budget.air_in_m3 > 0.);
        p.circulation = false;
        p.momentum = false;
        p.air_ports.clear();
        assert!(Domain::new(&p, false).is_err());
        Ok(())
    }
    #[test]
    fn momentum_prediction_retains_full_residual_with_both_flow_directions() -> Result<()> {
        for pressure in [-0.06, 0.04] {
            let mut p = vent(9)?;
            p.momentum = true;
            p.coupled_air = true;
            p.boundaries[4].t = 26.;
            p.boundaries[4].rh = 60.;
            p.air_ports[0].pressure_pa = pressure;
            for eta in [0., 0.03] {
                p.air_inner_max = eta;
                p.air_predictor = false;
                let strict = Domain::new(&p, false)?;
                let start = fields(&strict, |_, y, _| (17. + 2. * y, 730. + 75. * y));
                let l = strict.loads(None, 0., 0.);
                let (ref_state, _) = strict.step(&start, &l, 10.).unwrap();
                p.air_predictor = true;
                let fast = Domain::new(&p, false)?;
                let (x, g) = fast.step(&start, &l, 10.).unwrap();
                let a = fast.solve_statistics();
                let m = a.momentum_work.unwrap();
                assert!(m.predictions > 0 && m.largest_ratio <= 1. && m.failures == 0);
                assert!(x.iter().zip(&ref_state).all(|(v, u)| (v - u).abs() < 5e-7));
                let check = Domain::new(&p, false)?;
                check.trial_dt.set(10.);
                let r = check.rates(&x, &l).0;
                let error = (0..x.len())
                    .map(|i| (x[i] - start[i] - 10. * r[i]).abs() * check.cells[i / 2].scale)
                    .fold(0., f64::max);
                assert!(error < 2e-8, "{error}");
                for (i, total) in check.totals(&x).iter().enumerate() {
                    assert!(
                        (total - check.totals(&start)[i] - 10. * [g.mass, g.heat_mj][i]).abs()
                            < 2e-10
                    );
                }
                let reset = fast.reset_statistics();
                assert_eq!(reset.momentum_work.unwrap().products, m.products);
                assert_eq!(fast.solve_statistics().momentum_work.unwrap().calls, 0);
            }
        }
        Ok(())
    }
    #[test]
    fn inexact_direction_still_meets_full_nonlinear_equations() -> Result<()> {
        for pressure in [-0.06, 0.04] {
            let mut p = vent(9)?;
            p.momentum = true;
            p.coupled_air = true;
            p.boundaries[4].t = 26.;
            p.boundaries[4].rh = 60.;
            p.air_ports[0].pressure_pa = pressure;
            let mut reference: Option<Vec<f64>> = None;
            for eta in [0., 1e-4, 0.01, 0.05] {
                p.air_inner_max = eta;
                let d = Domain::new(&p, false)?;
                let initial = fields(&d, |_, y, _| (17. + 2. * y, 730. + 75. * y));
                let l = d.loads(None, 0., 0.);
                let dt = 10.;
                let (x, b) = d.step(&initial, &l, dt).unwrap();
                let s = d.solve_statistics();
                assert!(s.air_corrections > 0 && s.air_max_residual_over_tolerance <= 1.);
                assert_eq!(s.air_relaxed == 0, eta == 0.);
                assert!(s.air_largest_forcing <= eta.max(1e-8));
                d.trial_dt.set(dt);
                let r = d.rates(&x, &l).0;
                let actual = (0..x.len())
                    .map(|i| (x[i] - initial[i] - dt * r[i]).abs() * d.cells[i / 2].scale)
                    .fold(0., f64::max);
                assert!(actual < 2e-8 && s.worst_converged_residual < 2e-8);
                let before = d.totals(&initial);
                let after = d.totals(&x);
                assert!((after[0] - before[0] - dt * b.mass).abs() < 2e-10);
                assert!((after[1] - before[1] - dt * b.heat_mj).abs() < 2e-10);
                if let Some(old) = &reference {
                    assert!(x.iter().zip(old).all(|(v, u)| (v - u).abs() < 5e-7));
                } else {
                    reference = Some(x);
                }
            }
            p.air_inner_max = 0.1;
            assert!(Domain::new(&p, false).is_err());
        }
        Ok(())
    }
    #[test]
    fn exact_fitting_from_diffusion_to_fast_advection() -> Result<()> {
        let d = Domain::new(&grid(2, 2, 1)?, false)?;
        let c = d.cavity.as_ref().unwrap();
        let f = &c.faces[0];
        let field = d.locals(&fields(&d, |x, _, _| {
            (20., if x < 0.5 { 200. } else { 1200. })
        }));
        let (a, b) = (field[f.a], field[f.b]);
        let conductance = f.area / (f.da / a.vapor + f.db / b.vapor);
        for pe in [1e-10_f64, 1e-5, 0.01, 0.5, 2., 5., 30., 190., 1e5] {
            let q = pe * RV * TR * conductance;
            let x = c.advect(f, q, a, b);
            let opposite = c.advect(f, -q, b, a);
            let exact =
                pe * conductance * (a.pressure - b.pressure * (-pe).exp()) / (-(-pe).exp_m1());
            let actual = x[0] + conductance * (a.pressure - b.pressure);
            assert!(
                (actual - exact).abs() < 2e-10 * exact.abs().max(1e-20),
                "{pe} {actual} {exact}"
            );
            assert_eq!(x[0], -opposite[0]);
            assert_eq!(x[1], -opposite[1]);
            assert!((0. ..=0.5).contains(&Network::downstream(pe)));
        }
        Ok(())
    }
    #[test]
    fn two_slits_in_series_mass_water_and_enthalpy() -> Result<()> {
        let r = slit_audit()?;
        for case in r["cases"].as_array().unwrap() {
            assert_eq!(case["passed"], true, "{case}");
        }
        Ok(())
    }
    #[test]
    fn stack_effect_and_pressure_reference() -> Result<()> {
        for layers in [2, 3, 7] {
            let mut p = vent(layers)?;
            p.momentum = true;
            for a in &mut p.air_ports {
                a.reference_y = 0.;
            }
            let d = Domain::new(&p, false)?;
            let l = d.loads(None, 0., 0.);
            let v = saturation(20.) * 0.5;
            let c = d.cavity.as_ref().unwrap();
            for (t, vp, sign) in [
                (20., v, 0.),
                (18., v, -1.),
                (21., v, 1.),
                (20., 0.75 * v, -1.),
                (20., 1.1 * v, 1.),
            ] {
                let f = d.locals(&fields(&d, |_, _, _| (t, vp)));
                let x = c.air_flows(&f, &l);
                let s = c.summary_at(&d, &f, &l);
                if sign == 0. {
                    assert!(x[0].inlet_m3_s.abs() < 1e-16, "{x:?}");
                } else {
                    assert!(
                        x[0].inlet_m3_s * sign > 0. && x[1].inlet_m3_s * sign < 0.,
                        "{x:?}"
                    );
                }
                assert!(
                    s.work_error_w.abs() < 1e-16 && s.max_volume_defect_m3_s < 1e-15,
                    "{s:?}"
                );
            }
        }
        Ok(())
    }
    #[test]
    fn hourly_slit_exchange_excludes_rejected_steps() -> Result<()> {
        let mut p = vent(1)?;
        p.climate.mode = crate::project::WeatherMode::Constant;
        p.climate.hours = 2;
        p.time_control = Some(Default::default());
        p.initial_t = 20.;
        p.initial_rh = 50.;
        p.air_ports[0].pressure_pa = 1.2;
        p.boundaries[4].t = 29.;
        p.boundaries[4].rh = 46.;
        p.step_minutes = 60.;
        let weather = Weather::load(&p.climate, &|_, _| Ok(()))?;
        let o = run(p, weather, &|_, _| Ok(()))?;
        let first = &o.readings[0];
        let last = o.readings.last().unwrap();
        let meter = last.components.as_ref().unwrap().cumulative.total();
        let v = last.air_flows[0].inlet_m3_s * 7200.;
        assert!(o.iterations.controller.unwrap().rejected_accuracy > 0);
        assert!(last.air_flows.len() == 2 && v > 0.);
        assert!((meter.air_in_m3 - v).abs() < 1e-10 && (meter.air_out_m3 - v).abs() < 1e-10);
        assert!((o.boundary_totals.air_in_m3 - v).abs() < 1e-10);
        assert!((meter.energy() - last.enthalpy_j + first.enthalpy_j).abs() < 1e-4);
        assert!((meter.mass() - last.water_kg + first.water_kg).abs() < 1e-10);
        Ok(())
    }
    #[test]
    fn disconnected_ports_rejected_and_separate_networks_balance() -> Result<()> {
        let mut p = vent(5)?;
        p.cells[2] = None;
        assert!(Domain::new(&p, false).is_err());
        for i in 0..2 {
            let mut b = p.air_ports[i].clone();
            b.name.push('+');
            b.pressure_pa = 1. + i as f64;
            p.air_ports.push(b);
        }
        let d = Domain::new(&p, false)?;
        let c = d.cavity.as_ref().unwrap();
        let f = d.locals(&fields(&d, |_, _, _| (19., 1100.)));
        let flows = c.air_flows(&f, &d.loads(None, 0., 0.));
        for i in 0..2 {
            assert!(
                flows[i + 2].inlet_m3_s > 0.
                    && (flows[i].inlet_m3_s + flows[i + 2].inlet_m3_s).abs() < 1e-15
            );
        }
        p.air_ports[0].xyz[1] = 0.005;
        assert!(Domain::new(&p, false).is_err());
        p.air_ports.clear();
        p.air_ports.push(vent(1)?.air_ports[0].clone());
        assert!(p.validate().is_err());
        Ok(())
    }
    #[test]
    fn discrete_torque_heat_and_vapor() -> Result<()> {
        let x = diagram()?;
        assert_eq!(x["passed"], true, "{x}");
        Ok(())
    }
    #[test]
    fn arbitrary_obstacles_and_hydrostatic_null() -> Result<()> {
        let x = irregular()?;
        assert_eq!(x["passed"], true, "{x}");
        Ok(())
    }
    #[test]
    fn reject_one_dimensional_cavity() -> Result<()> {
        assert!(Domain::new(&grid(1, 8, 1)?, false).is_err());
        Ok(())
    }
    #[test]
    fn cartesian_projection_equals_unstructured_cycle_solution() -> Result<()> {
        for (nx, ny, nz) in [(16, 18, 1), (8, 7, 5)] {
            for momentum in [false, true] {
                let mut p = grid(nx, ny, nz)?;
                p.momentum = momentum;
                p.axes[0] = uniform(1.3 * L, nx);
                let d = Domain::new(&p, false)?;
                let direct =
                    Network::build_using(&p, &d.leaves, &d.cells, &d.materials, &d.edges, false)?;
                let block = d.cavity.as_ref().unwrap();
                assert!(block.rectangular.is_some());
                let y = fields(&d, |x, y, z| {
                    (
                        17. + 5. * x - 2. * y + 0.001 * z,
                        550. + 130. * y * (1. + x),
                    )
                });
                let f = d.locals(&y);
                let q = direct.volumes(&f);
                let v = block.volumes(&f);
                let max = q.iter().map(|x| x.abs()).fold(0., f64::max);
                let err = q
                    .iter()
                    .zip(v)
                    .map(|(a, b)| {
                        assert!(b.is_finite());
                        (a - b).abs()
                    })
                    .fold(0., f64::max);
                assert!(max > 0. && err < max * 1e-7, "{nx} {momentum} {err} {max}");
                let report = block.summary(&d, &f);
                assert!(
                    report.max_volume_defect_m3_s < 1e-13
                        && report.work_error_w < report.dissipation_w * 1e-7,
                    "{report:?}"
                );
                let still = fields(&d, |_, y, _| (20. - 5. * y, 500. + 60. * y));
                assert!(block.summary(&d, &d.locals(&still)).peak_speed_m_s < 1e-10);
            }
        }
        Ok(())
    }
    #[test]
    fn asymmetric_momentum_conserves_power_and_water() -> Result<()> {
        let mut p = grid(5, 6, 3)?;
        p.momentum = true;
        let d = Domain::new(&p, false)?;
        let c = d.cavity.as_ref().unwrap();
        let y = fields(&d, |x, y, z| {
            (19. + x * 5. + y - 2. * z, 400. + 200. * x * z)
        });
        let f = d.locals(&y);
        let q = c.summary(&d, &f);
        assert!(q.inertia_iterations > 0 && q.inertia_iterations < 26);
        assert!(
            q.max_volume_defect_m3_s < 1e-14 && q.work_error_w < q.dissipation_w * 1e-8,
            "{q:?}"
        );
        let mut s = y.clone();
        let mut ledger = Balance::default();
        d.advance(&mut s, &d.loads(None, 0., 0.), 0.15, &mut ledger)?;
        let [w, h] = d.totals(&s);
        let [u, b] = d.totals(&y);
        assert!((w - u).abs() < 1e-13 && (h - b).abs() < 1e-12);
        Ok(())
    }
    #[test]
    fn velocity_samples_are_non_dimensional_and_oriented() -> Result<()> {
        let v = square(8, true, 1000.)?;
        let uv = &v["velocity"]["u_y_at_x_half"];
        let vv = &v["velocity"]["v_x_at_y_half"];
        assert!(uv[0].as_f64().unwrap() > 2. && uv[1].as_f64().unwrap() > 0.5);
        assert!(vv[0].as_f64().unwrap() > 2. && vv[1].as_f64().unwrap() < 0.5);
        assert!(square(7, true, 1000.).is_err());
        Ok(())
    }
    #[test]
    fn steady_room_heat_reaches_both_walls() -> Result<()> {
        let x = square(8, true, 1000.)?;
        assert_eq!(x["stationary"], true, "{x}");
        assert!(x["hot_Nu"].as_f64().unwrap() > 1.05);
        Ok(())
    }
}
