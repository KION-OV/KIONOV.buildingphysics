use super::*;
use crate::project::uniform;
use serde_json::{Value, json};

// Reference values are from sheet 1 of KU Leuven dataset 1, DOI 10.5281/zenodo.10998834.
// Use independent constants for the analytic references, not Domain::state_capacity.
const DRY_CS: f64 = 269.8300066270645 * 1160.;
const LAMBDA: f64 = 0.07672314713175377;
const WIDTH: f64 = 0.1;

fn slab(n: usize) -> Result<Project> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = false;
    p.gravity = false;
    p.axes = [uniform(WIDTH, n), vec![0., 1.], vec![0., 1.]];
    p.cells = vec![Some(0); n];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.boundaries[0] = Boundary::new(Kind::Fixed);
    p.boundaries[0].t = 30.;
    p.materials = vec![serde_json::from_str(include_str!("../Kapillar/CS.json"))?];
    // Isolate sensible heat: hold conductivity fixed, disable moisture flow.
    let m = &mut p.materials[0];
    m.thermal_table = None;
    m.lambda_dry = LAMBDA;
    m.lambda_slope = 0.;
    m.lambda_temperature_slope = 0.;
    m.adsorption.clear();
    m.slow_fraction = 0.;
    m.liquid = vec![[0., -55.], [1000., -55.]];
    m.vapor = Some(m.liquid.clone());
    Ok(p)
}

// 10 cm plate, initially at 10 °C. Step to 30 °C on one face, insulated back.
// The mean temperature follows the integrated sine series for mixed BCs.
fn heating(w: f64) -> Result<(Value, f64, bool)> {
    let capacity = DRY_CS + 4180. * w;
    let duration = 7200.;
    let fo = LAMBDA * duration / (capacity * WIDTH * WIDTH);
    let series = (0..60)
        .map(|k| {
            let z = ((k as f64 + 0.5) * std::f64::consts::PI).powi(2);
            2. * (-fo * z).exp() / z
        })
        .sum::<f64>();
    let reference = 30. - 20. * series;
    let mut runs = Vec::new();
    let mut errors = Vec::new();
    let mut ok = true;
    let mut fine = 0.;
    for (n, steps) in [(24, 100), (48, 400)] {
        let p = slab(n)?;
        let d = Domain::new(&p, false)?;
        let mut y = vec![w, 10. * capacity / 1e6].repeat(n);
        d.reset_history(&y);
        let loads = d.loads(None, 0., 0.);
        let mut b = Balance::default();
        for _ in 0..steps {
            d.advance(&mut y, &loads, duration / (steps as f64), &mut b)?;
        }
        let fields = d.fields(&y);
        fine = fields.iter().map(|(_, f)| f.t).sum::<f64>() / (n as f64);
        let err = (fine - reference).abs();
        let closure = (b.heat_mj * 1e6 - (fine - 10.) * WIDTH * capacity).abs();
        let drift = fields
            .iter()
            .map(|(_, f)| (f.water - w).abs())
            .fold(0., f64::max);
        errors.push(err);
        ok &= closure < 0.5 && drift < 1e-8;
        runs.push(
            json!({"cells":n,"steps":steps,"mean_C":fine,"abs_error_K":err,
            "water_drift_kg_m3":drift,"sensible_balance_J_m2":closure}),
        );
    }
    ok &= errors[1] < 0.008 && errors[1] < 0.4 * errors[0];
    Ok((
        json!({"passed":ok,"w_kg_m3":w,"capacity_J_m3K":capacity,"analytic_mean_C":reference,"runs":runs}),
        fine,
        ok,
    ))
}

pub fn thermal_audit() -> Result<Value> {
    let (dry, td, okd) = heating(0.)?;
    let (wet, tw, okw) = heating(20.)?;
    // One control volume, no moisture transport. Resistances in series:
    // alpha=10 W/(m² K), half-cell 0.05 m, lambda=0.5 W/mK. The radiative
    // input is imposed on the outside of the half-cell, not at its centre.
    let mut p = slab(1)?;
    p.boundaries[0] = Boundary::new(Kind::Indoor);
    p.boundaries[0].h = 10.;
    p.boundaries[0].t = 30.;
    p.boundaries[0].rh = 10.;
    p.materials[0].lambda_dry = 0.5;
    let d = Domain::new(&p, false)?;
    let y = d.initial(10., 50.);
    let mut loads = d.loads(None, 0., 0.);
    let q0 = d.rates(&y, &loads).1.heat_mj * 1e6;
    loads[0].radiation = 40.;
    let q1 = d.rates(&y, &loads).1.heat_mj * 1e6;
    // Isothermal vapour exchange at 20 °C, no capillary transfer.
    // 2,537,800 J/kg vapour enthalpy less 83,600 J/kg liquid enthalpy
    // leaves 2,454,200 J/kg to heat or cool the solid and stored water.
    let mut p = slab(1)?;
    p.boundaries[0].t = 20.;
    p.materials[0].vapor = Some(vec![[0., -10.], [1000., -10.]]);
    let d = Domain::new(&p, false)?;
    let y = d.initial(20., 50.);
    let mut loads = d.loads(None, 0., 0.);
    let mut latent = Vec::new();
    let mut ok = okd && okw && td > tw && (q0 - 100.).abs() < 1e-6 && (q1 - 120.).abs() < 1e-6;
    for rh in [0.3, 0.7] {
        loads[0].rh = rh;
        let (rate, b) = d.rates(&y, &loads);
        let g = 1e-10 * 2337.1457380453116 * (rh - 0.5) / 0.05;
        let sensible = (rate[1] * 1e6 - 83600. * rate[0]) * WIDTH;
        let expected = 2454200. * g;
        ok &= (b.mass - g).abs() < 1e-13
            && (b.heat_mj * 1e6 - 2537800. * g).abs() < 1e-6
            && (sensible - expected).abs() < 1e-6;
        latent.push(json!({"RH":rh,"vapor_flux_kg_m2s":b.mass,"sensible_W_m2":sensible,"analytic_W_m2":expected}));
    }
    let mut lab = json!({});
    for m in crate::validation::dynamic_materials()? {
        let (cv, ld, lw) = match m.name.as_str() {
            "CS" => (DRY_CS, 0.0767231471, 0.0806542306),
            "MW" => (53.9 * 850., 0.0344015312, 0.0407148294),
            "WF" => (101.40411081168133 * 2100., 0.0373561854, 0.0406269343),
            _ => continue,
        };
        let tab = m
            .thermal_table
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("λ-Tabelle fehlt"))?;
        let w = tab.w97;
        let mut p = slab(1)?;
        p.materials[0] = m.clone();
        let d = Domain::new(&p, false)?;
        let a = d.state_capacity(0, 0.);
        let b = d.state_capacity(0, w);
        let l0 = m.conductivity(19.93, 0.);
        let l1 = m.conductivity(19.93, w);
        ok &= (a - cv).abs() < 0.1
            && (b - cv - 4180. * w).abs() < 0.1
            && (l0 - ld).abs() < 1e-6
            && (l1 - lw).abs() < 1e-6;
        lab[&m.name] = json!({"dry_J_m3K":a,"at_w97_J_m3K":b,"w97_kg_m3":w,"lambda_dry_19_93":l0,"lambda_wet_19_93":l1});
    }
    ensure!(
        lab.as_object().unwrap().len() == 3,
        "Labormaterialien unvollständig"
    );
    Ok(
        json!({"passed":ok,"summary":format!("10 cm CS nach 2 h bei konstantem λ · trocken {td:.3} °C · mit 20 kg/m³ Wasser {tw:.3} °C · Wärmestrom {q0:.2} / {q1:.2} W/m²"),
      "dry_plate":dry,"wet_plate":wet,"KU_Leuven":lab,"heat_flux_without_SW_W_m2":q0,"heat_flux_with_SW_W_m2":q1,
      "vapor_enthalpy":latent}),
    )
}
