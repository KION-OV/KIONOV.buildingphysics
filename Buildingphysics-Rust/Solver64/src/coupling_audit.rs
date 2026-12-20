//! Independent tests with analytically prescribed storage and boundary loads.
//! See Balkenkopf/Gleichungspruefung.md. Formulae here deliberately do not call
//! the solver's material evaluation, vapour pressure, flux or energy methods.
use super::*;
use serde_json::{Value, json};
use std::f64::consts::{LN_10, PI, TAU};
#[path = "multiaxial.rs"]
mod multiaxial;
pub(crate) fn multi_time() -> Result<Value> {
    multiaxial::study()
}

const LENGTH: f64 = 0.24;
const DURATION: f64 = 2400.;
const C0: f64 = 1_200_000.;
const C40: f64 = C0 + 4180. * 40.;
const H_SLOPE: f64 = 3. * C40 + 20. * 4180. * 6.;
const LA: [f64; 3] = [1., 0.65, 1.3];
const LV: [f64; 3] = [1., 1.4, 0.5];
const LL: [f64; 3] = [1., 0.3, 1.7];
const H: f64 = 12.;
const BETA: f64 = 6e-8;
const DELTA: f64 = 1.5e-10;
const THICK: f64 = 0.03;
const PERIOD: f64 = 43200.;

fn setup(dim: usize, n: usize, local: bool) -> Result<Project> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = dim == 3;
    p.gravity = false;
    p.physics = crate::project::Physics::coupled();
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.axes = std::array::from_fn(|j| {
        if j < dim {
            (0..=n).map(|k| LENGTH * k as f64 / n as f64).collect()
        } else {
            vec![0., 1.]
        }
    });
    p.cells = vec![Some(0); n.pow(dim as u32)];
    if local {
        p.zones = vec![crate::tree::Zone {
            lo: [0.; 3],
            hi: [LENGTH * 0.5, LENGTH, 1.],
            depth: 1,
        }];
    }
    p.materials.truncate(1);
    let mat = &mut p.materials[0];
    mat.density = 1200.;
    mat.heat_capacity = 1000.;
    mat.lambda_dry = 0.45;
    mat.lambda_slope = 0.001;
    mat.lambda_temperature_slope = 0.002;
    mat.thermal_table = None;
    mat.lambda_by_rh = false;
    mat.lambda_rh.clear();
    mat.adsorption.clear();
    mat.thermal_axes = LA;
    mat.liquid_axes = LL;
    mat.vapor_axes = LV;
    mat.retention = vec![[0., 192.], [9.6, 0.]];
    mat.liquid = [0., 192.]
        .into_iter()
        .map(|w| [w, -13. + 0.015 * (w - 40.)])
        .collect();
    mat.vapor = Some(
        [0., 192.]
            .into_iter()
            .map(|w| [w, (4e-11_f64).log10() - 0.004 * (w - 40.)])
            .collect(),
    );
    Ok(p)
}

#[derive(Clone, Copy)]
struct Given {
    state: [f64; 2],
    fields: [f64; 3],
    source: [f64; 2],
}
fn ps(t: f64) -> f64 {
    610.5 * (17.2694 * t / (237.29 + t)).exp()
}
fn reference(x: [f64; 3], time: f64, dim: usize) -> Given {
    let k = PI / LENGTH;
    let c = x.map(|r| (k * r).cos());
    let mode = c[..dim].iter().product::<f64>();
    let amp = 1. - 0.4 * time / DURATION;
    let f = amp * mode;
    let df_dt = -0.4 * mode / DURATION;
    let w = 40. + 6. * f;
    let cap = C0 + 4180. * w;
    let energy = 20. * C40 + H_SLOPE * f;
    let t = energy / cap;
    // A prime denotes differentiation w.r.t. the dimensionless mode f.
    let dt = (H_SLOPE - 4180. * 6. * t) / cap;
    let ddt = -2. * 4180. * 6. * dt / cap;
    let s = 10_f64.powf(9.6 - 0.05 * w) - 1.;
    let ds = -0.3 * LN_10 * (1. + s);
    let dds = -0.3 * LN_10 * ds;
    let kelvin = 461_500. * (t + 273.15);
    let dk = 461_500. * dt;
    let ddk = 461_500. * ddt;
    let phi = (-s / kelvin).exp();
    let pv = phi * ps(t);
    let a = 17.2694 * 237.29 / (237.29 + t).powi(2);
    let dlog = a * dt - ds / kelvin + s * dk / kelvin.powi(2);
    let d2log = a * (ddt - 2. * dt * dt / (237.29 + t)) - dds / kelvin
        + (2. * ds * dk + s * ddk) / kelvin.powi(2)
        - 2. * s * dk.powi(2) / kelvin.powi(3);
    let dp = pv * dlog;
    let ddp = pv * (d2log + dlog * dlog);
    let lambda = 0.45 + 0.001 * w + 0.002 * (t - 20.);
    let dlambda = 0.006 + 0.002 * dt;
    let kl = 10_f64.powf(-13. + 0.015 * (w - 40.) + 247.8 * (1. / 153.15 - 1. / (133.15 + t)));
    let dkl = kl * LN_10 * (6. * 0.015 + 247.8 * dt / (133.15 + t).powi(2));
    let kv = 4e-11 * 10_f64.powf(-0.004 * (w - 40.)) * ((273.15 + t) / 293.15).powf(0.81);
    let dkv = kv * (-6. * 0.004 * LN_10 + 0.81 * dt / (273.15 + t));
    let mut m = 6. * df_dt;
    let mut q = H_SLOPE * df_dt;
    for j in 0..dim {
        let mut grad = -k * (k * x[j]).sin() * amp;
        for l in 0..dim {
            if j != l {
                grad *= c[l];
            }
        }
        let lap = -k * k * f;
        let l = LL[j] * kl * ds;
        let dl = LL[j] * (dkl * ds + kl * dds);
        let v = -LV[j] * kv * dp;
        let dv = -LV[j] * (dkv * dp + kv * ddp);
        let heat = -LA[j] * lambda * dt + 4180. * t * l + (2_500_800. + 1850. * t) * v;
        let dh = -LA[j] * (dlambda * dt + lambda * ddt)
            + 4180. * (dt * l + t * dl)
            + 1850. * dt * v
            + (2_500_800. + 1850. * t) * dv;
        m += (l + v) * lap + (dl + dv) * grad.powi(2);
        q += heat * lap + dh * grad.powi(2);
    }
    Given {
        state: [w, energy * 1e-6],
        fields: [t, phi * 100., w],
        source: [m, q * 1e-6],
    }
}
fn error(
    actual: [f64; 3],
    expected: [f64; 3],
    weight: f64,
    rms: &mut [f64; 3],
    peak: &mut [f64; 3],
) {
    for j in 0..3 {
        let delta = actual[j] - expected[j];
        rms[j] += weight * delta * delta;
        peak[j] = peak[j].max(delta.abs());
    }
}
fn space(dim: usize, n: usize, local: bool, steps: usize) -> Result<Value> {
    let p = setup(dim, n, local)?;
    sample_space(dim, n, local, steps, p)
}
fn sample_space(dim: usize, n: usize, local: bool, steps: usize, p: Project) -> Result<Value> {
    let dom = Domain::new(&p, false)?;
    let loads = dom.loads(None, 0., 0.);
    let x = dom
        .leaves
        .iter()
        .map(|l| std::array::from_fn(|j| 0.5 * (l.lo[j] + l.hi[j])))
        .collect::<Vec<_>>();
    let mut y = x
        .iter()
        .flat_map(|&r| reference(r, 0., dim).state)
        .collect::<Vec<_>>();
    let mut expected = dom.totals(&y);
    let dt = DURATION / steps as f64;
    let volume = dom.cells.iter().map(|c| c.volume).sum::<f64>();
    for r in 1..=steps {
        for (i, &loc) in x.iter().enumerate() {
            let e = reference(loc, r as f64 * dt, dim);
            for j in 0..2 {
                y[2 * i + j] += dt * e.source[j];
                expected[j] += dom.cells[i].volume * dt * e.source[j];
            }
        }
        let Some((next, _)) = dom.step(&y, &loads, dt) else {
            bail!("Ortsprüfung {dim}D n={n}, Schritt {r} nicht konvergiert");
        };
        y = next;
    }
    let mut peak = [0.; 3];
    let mut rms = [0.; 3];
    for (i, &loc) in x.iter().enumerate() {
        error(
            dom.observe(&y, i),
            reference(loc, DURATION, dim).fields,
            dom.cells[i].volume / volume,
            &mut rms,
            &mut peak,
        );
    }
    let done = dom.totals(&y);
    let drift = [
        (done[0] - expected[0]) / volume,
        1e6 * (done[1] - expected[1]) / volume,
    ];
    Ok(
        json!({"dim":dim,"local":local,"cells":dom.cells.len(),"n":n,"steps":steps,"dt_s":dt,
        "max":peak,"rmse":rms.map(f64::sqrt),"balance_kg_m3_J_m3":drift}),
    )
}

// Specify exactly solvable one-volume storage dynamics. Determine the
// forcing from independent constitutive relations, NOT from the discrete rates.
fn oscillator(time: f64) -> Result<(Given, [f64; 2])> {
    let b = TAU / PERIOD;
    let f = (time * b).sin();
    let df = b * (time * b).cos();
    let w = 40. + 0.65 * f;
    let t = 20. + 3. * f;
    let cap = C0 + 4180. * w;
    let s = 10_f64.powf(9.6 - 0.05 * w) - 1.;
    let phi = (-s / (461500. * (273.15 + t))).exp();
    let pv = phi * ps(t);
    let g = 0.65 * df * THICK;
    let heat = 3. * cap * df * THICK + g * 4180. * t;
    // Each resistance uses its own upwind vapour enthalpy.
    let upstream = |inside: f64, h: f64| {
        let net = heat - 2_500_800. * g;
        if g >= 0. {
            (net + h * inside) / (h + 1850. * g)
        } else {
            inside + (net - 1850. * g * inside) / h
        }
    };
    let ts = upstream(t, 2. * 0.45 / THICK);
    let ta = upstream(ts, H);
    let pvs = pv + g * 0.5 * THICK / DELTA;
    let pa = pvs + g / BETA;
    let rh = pa / ps(ta);
    ensure!(
        pvs > 0. && pvs < ps(ts) && rh > 0. && rh < 1.,
        "Unphysikalischer Prüfrand bei {time}s"
    );
    Ok((
        Given {
            state: [w, cap * t * 1e-6],
            fields: [t, phi * 100., w],
            source: [g, heat],
        },
        [ta, rh],
    ))
}
fn time_case(n: usize) -> Result<Value> {
    time_method(n, false, 2)
}
fn time_method(n: usize, second: bool, dim: usize) -> Result<Value> {
    let mut p = setup(1, 1, false)?;
    p.sdirk2 = second;
    p.is_3d = dim == 3;
    if second {
        p.component_balance = true;
        p.flux_probes = vec![crate::project::FluxProbe {
            name: "x0".into(),
            under_coating: false,
            axis: 0,
            lo: [0.; 3],
            hi: [0., 1., 1.],
        }];
    }
    p.axes[0][1] = THICK;
    let m = &mut p.materials[0];
    m.lambda_slope = 0.;
    m.lambda_temperature_slope = 0.;
    m.liquid = vec![[0., -45.], [192., -45.]];
    m.vapor = Some(vec![[0., DELTA.log10()], [192., DELTA.log10()]]);
    p.physics.thermal = false;
    p.boundaries[0] = Boundary {
        h: H,
        beta: BETA,
        ..Boundary::new(Kind::Indoor)
    };
    let dom = Domain::new(&p, false)?;
    let mut loads = dom.loads(None, 0., 0.);
    let mut y = oscillator(0.)?.0.state.to_vec();
    let mut predicted = dom.totals(&y);
    let initial = predicted;
    let mut transferred = Balance::default();
    let mut peak = [0.; 3];
    let mut rms = [0.; 3];
    let dt = PERIOD / n as f64;
    let mut exact_peak = [0_f64; 2];
    let mut ambient = [1., 0.];
    for i in 1..=n {
        let (e, [t, rh]) = oscillator(i as f64 * dt)?;
        loads[0].t = t;
        loads[0].rh = rh;
        ambient = [rh.min(ambient[0]), rh.max(ambient[1])];
        // Detect an algebraic error separately from the integrated error.
        let (_, exact) = dom.rates(&e.state, &loads);
        exact_peak[0] = exact_peak[0].max((exact.mass - e.source[0]).abs());
        exact_peak[1] = exact_peak[1].max((exact.heat_mj * 1e6 - e.source[1]).abs());
        if second {
            let at_stage = (i - 1) as f64 * dt + sdirk::GAMMA * dt;
            let (_, [ta, phi]) = oscillator(at_stage)?;
            let mut first = loads.clone();
            first[0].t = ta;
            first[0].rh = phi;
            let accepted = dom.sdirk_at(&mut y, dt, &mut transferred, |s| {
                std::borrow::Cow::Borrowed(if s == dt { &loads } else { &first })
            })?;
            ensure!(
                accepted == 1 && dom.solve_statistics().sdirk_steps == i as u64,
                "Unplanmäßige Rückkehr zu Euler bei Schritt {i}"
            );
            predicted = [
                initial[0] + transferred.mass,
                initial[1] + transferred.heat_mj,
            ];
        } else {
            let Some((next, transfer)) = dom.step(&y, &loads, dt) else {
                bail!("Zeittest n={n} Schritt {i} nicht konvergiert");
            };
            y = next;
            predicted[0] += dt * transfer.mass;
            predicted[1] += dt * transfer.heat_mj;
        }
        error(
            dom.observe(&y, 0),
            e.fields,
            1. / n as f64,
            &mut rms,
            &mut peak,
        );
    }
    let done = dom.totals(&y);
    let drift = [
        (done[0] - predicted[0]) / THICK,
        (done[1] - predicted[1]) * 1e6 / THICK,
    ];
    if second {
        let q = dom.flux_values()[0];
        let parts = dom.heat_inventory(&y).unwrap().cumulative.total();
        for [water, heat] in [q, [parts.mass(), parts.energy()]] {
            ensure!(
                (water - transferred.mass).abs() < 2e-10
                    && (heat - transferred.heat_mj * MEGA).abs() < 1e-4,
                "Gewichte der Stufenbilanz weichen ab."
            );
        }
    }
    Ok(
        json!({"steps":n,"dt_s":dt,"max":peak,"rmse":rms.map(f64::sqrt),
        "balance_kg_m3_J_m3":drift,"peak_flux_error_kg_m2_s_W_m2":exact_peak,"ambient_RH":ambient}),
    )
}

fn check(cases: Vec<Value>) -> Result<Value> {
    let mut previous: Option<[f64; 3]> = None;
    let mut passed = true;
    let mut orders = vec![];
    for v in &cases {
        let error: [f64; 3] = serde_json::from_value(v["rmse"].clone())?;
        if let Some(old) = previous {
            let order: [f64; 3] = std::array::from_fn(|j| (old[j] / error[j]).log2());
            passed &= order.iter().all(|p| p.is_finite() && *p > 0.6);
            orders.push(order);
        }
        let b: [f64; 2] = serde_json::from_value(v["balance_kg_m3_J_m3"].clone())?;
        passed &= b[0].abs() < 1e-6 && b[1].abs() < 1.0;
        if let Some(q) = v.get("peak_flux_error_kg_m2_s_W_m2") {
            let g: [f64; 2] = serde_json::from_value(q.clone())?;
            passed &= g[0] < 1e-12 && g[1] < 1e-6;
        }
        previous = Some(error);
    }
    Ok(json!({"passed":passed,"cases":cases,"orders":orders}))
}

pub(crate) fn verify_time() -> Result<Value> {
    let mut cases = Vec::new();
    let mut pass = true;
    for dim in [2, 3] {
        for second in [false, true] {
            let mut v = check(
                [24, 48, 96, 192, 384]
                    .into_iter()
                    .map(|n| time_method(n, second, dim))
                    .collect::<Result<Vec<_>>>()?,
            )?;
            let orders: Vec<[f64; 3]> = serde_json::from_value(v["orders"].clone())?;
            let minimum = if second { 1.85 } else { 0.90 };
            let ok = v["passed"] == true && orders.iter().flatten().all(|&x| x >= minimum);
            v["passed"] = json!(ok);
            pass &= ok;
            cases.push(
                json!({"dimension":dim,"method":if second {"SDIRK2"}else{"Euler"},
                   "min_order":minimum,"verification":v}),
            );
        }
    }
    Ok(json!({"passed":pass,"metrics":["T_K","RH_pp","w_kg_m3"],
        "period_s":PERIOD,"gamma":sdirk::GAMMA,"runs":cases}))
}
#[test]
fn sdirk_order_and_weighted_wet_enthalpy() -> Result<()> {
    let v = verify_time()?;
    assert_eq!(v["passed"], true, "{v}");
    Ok(())
}
fn mobility() -> Result<Value> {
    let p = setup(1, 1, false)?;
    let mut rows = Vec::new();
    let mut passed = true;
    for exponent in [0., 0.4, -0.5, -1., -1. - 1e-9, -1.7, -3.5] {
        let mut mat = p.materials[0].clone();
        mat.liquid = [0., 192.]
            .into_iter()
            .map(|w| [w, -13. + exponent * (9.6 - 0.05 * w)])
            .collect();
        let m = Properties::new(mat, false)?;
        let mut primitive = 0_f64;
        let mut derivative = 0_f64;
        let mut average = 0_f64;
        let mut positive = true;
        let mut tests = 0;
        let mut column = 0_f64;
        for i in 1..=240 {
            let a = 10f64.powf(9.25 * i as f64 / 240.) - 1.;
            let k = 1e-13 * (1. + a).powf(exponent);
            let power = 1. + exponent;
            let f = if power == 0. {
                1e-13 * a.ln_1p()
            } else {
                1e-13 * (power * a.ln_1p()).exp_m1() / power
            };
            let (g, d) = m.potential_derivative(a);
            primitive = primitive.max(((f - g) / f).abs());
            derivative = derivative.max(((k - d) / k).abs());
            for step in [0., 1e-14, 1e-9, 1e-4, 0.01, 0.2, 0.95] {
                let b = a * (1. + step);
                let ratio = (b - a) / (1. + a);
                let expected = if ratio == 0. {
                    k
                } else if power == 0. {
                    k * ratio.ln_1p() / ratio
                } else {
                    k * (power * ratio.ln_1p()).exp_m1() / (power * ratio)
                };
                let actual = m.hydraulic_mean(a, b);
                positive &= actual > 0. && actual == m.hydraulic_mean(b, a);
                average = average.max((actual / expected - 1.).abs());
                let head = 9810. * 0.02;
                // Scale by unsigned pressure excursion including potential head.
                column = column.max(
                    (((b - a) - head) * (actual - expected) / (expected * ((b - a).abs() + head)))
                        .abs(),
                );
                tests += 1;
            }
        }
        let ok =
            positive && primitive < 1e-9 && derivative < 1e-9 && average < 1e-9 && column < 1e-9;
        passed &= ok;
        rows.push(json!({"power":exponent,"mean_rel":average,"primitive_rel":primitive,"slope_rel":derivative,
                         "gravity_rel":column,"positive_symmetric":positive,"combinations":tests,"passed":ok}));
    }
    Ok(json!({"passed":passed,"cases":rows}))
}

fn directional(dim: usize, n: usize, axis: usize, normal: usize, average: bool) -> Result<Value> {
    let mut p = setup(dim, n, true)?;
    p.storage_trace = average;
    p.refinement_axes = std::array::from_fn(|j| j == axis);
    p.zones[0].hi = std::array::from_fn(|j| {
        if j == normal {
            LENGTH * 0.5
        } else if j < dim {
            LENGTH
        } else {
            1.
        }
    });
    sample_space(dim, n, true, 8, p)
}

pub(crate) fn trace_space() -> Result<Value> {
    let mut all = vec![];
    let mut valid = true;
    for dim in [2, 3] {
        for tangent in 0..dim {
            for normal in 0..dim {
                if tangent == normal {
                    continue;
                }
                for projected in [false, true] {
                    let mut cases = Vec::new();
                    for n in [4usize, 8, 16] {
                        cases.push(directional(dim, n, tangent, normal, projected)?);
                    }
                    let summary = check(cases)?;
                    valid &= summary["passed"] == true;
                    all.push(json!({"dim":dim,"tangent":tangent,"normal":normal,
                         "storage_trace":projected,"verification":summary}));
                }
            }
        }
    }
    Ok(
        json!({"passed":valid,"limits":{"minimum_order":0.6,"balance_kg_m3_J_m3":[1e-6,1.]},
              "metrics":["T_K","RH_pp","w_kg_m3"],"series":all}),
    )
}
#[test]
fn directional_smooth_field_converges_with_both_traces() -> Result<()> {
    for mode in [false, true] {
        let study = check(vec![
            directional(2, 4, 0, 1, mode)?,
            directional(2, 8, 0, 1, mode)?,
        ])?;
        assert_eq!(study["passed"], true, "{study}");
    }
    Ok(())
}
pub fn audit() -> Result<Value> {
    let mut rows = Vec::new();
    let t = check(
        [24, 48, 96, 192, 384]
            .into_iter()
            .map(time_case)
            .collect::<Result<Vec<_>>>()?,
    )?;
    let m = mobility()?;
    let mut pass = t["passed"] == true && m["passed"] == true;
    for dim in [2, 3] {
        for local in [false, true] {
            let mut cases = Vec::new();
            for n in [4usize, 8, 16] {
                cases.push(space(dim, n, local, 8)?);
            }
            let check = check(cases)?;
            pass &= check["passed"] == true;
            rows.push(json!({"dim":dim,"local":local,"verification":check}));
        }
    }
    Ok(
        json!({"passed":pass,"limits":{"minimum_order":0.6,"balance_kg_m3_J_m3":[1e-6,1.],
                 "flux_kg_m2_s_W_m2":[1e-12,1e-6],"hydraulic_relative":1e-9},
        "metrics":["T_K","RH_pp","w_kg_m3"],"time":t,"hydraulic":m,"space":rows}),
    )
}
#[test]
fn closed_form_permeability_integral() -> Result<()> {
    let v = mobility()?;
    assert_eq!(v["passed"], true, "{v}");
    Ok(())
}
#[test]
fn separate_orders() -> Result<()> {
    let t = check(vec![time_case(48)?, time_case(96)?])?;
    assert_eq!(t["passed"], true, "{t}");
    let x = check(vec![space(2, 4, true, 8)?, space(2, 8, true, 8)?])?;
    assert_eq!(x["passed"], true, "{x}");
    Ok(())
}
