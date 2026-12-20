//! Opt-in 1-D research runs only. Positive carrier flow follows increasing x.
//! The Newton matrix is differenced on the same upwind flux as the residual.
use super::*;
use crate::{material::Material, project::uniform};
use serde_json::{Value, json};
use std::path::Path;
const L_F: f64 = 333_550.;
const C_ICE: f64 = 2100.;
const RHO_D: f64 = 1.243;
const C_D: f64 = 1005.;

#[derive(Clone, Copy)]
pub(super) enum Air {
    Dry(f64),
    Volume(f64),
}
impl Air {
    pub(super) fn forward(self) -> bool {
        match self {
            Air::Dry(j) | Air::Volume(j) => j > 0.,
        }
    }
    pub(super) fn flux(self, t: f64, pv: f64) -> [f64; 2] {
        let (g, h) = match self {
            Air::Dry(j) => {
                let g = j * 0.62198 * pv / (101325. - pv);
                (g, j * C_D * t + g * (LATENT + CV * t))
            }
            // Simplified volumetric convention for inter-program benchmarks.
            Air::Volume(q) => {
                let g = q * pv / (461.5 * (273.15 + t));
                (g, q * RHO_D * C_D * t + g * LATENT)
            }
        };
        [g, h / MEGA]
    }
}

impl Domain {
    fn set_air(&mut self, flow: Air) -> Result<()> {
        let (Air::Dry(j) | Air::Volume(j)) = flow;
        ensure!(j.is_finite() && j.abs() <= 0.1, "Ungültiger Luftstrom");
        if j == 0. {
            self.air = None;
            return Ok(());
        }
        // No side branches, sealed end faces, holes, or hanging nodes.
        ensure!(
            self.faces.len() == 2
                && self.faces.iter().any(|s| s.bc == 0 && s.i == 0)
                && self
                    .faces
                    .iter()
                    .any(|s| s.bc == 1 && s.i + 1 == self.cells.len())
                && self.edges.len() + 1 == self.cells.len()
                && self.edges.iter().all(|e| e.axis == 0
                    && e.b == e.a + 1
                    && (e.area - self.faces[0].area).abs() < 1e-10),
            "Luftstrom erfordert eine durchgehende 1D-Schichtfolge und zwei offene Stirnflächen"
        );
        self.air = Some(flow);
        Ok(())
    }
    pub fn set_dry_air_flux(&mut self, j: f64) -> Result<()> {
        self.set_air(Air::Dry(j))
    }
    pub fn set_volume_air_flux(&mut self, q: f64) -> Result<()> {
        self.set_air(Air::Volume(q))
    }
    // Constant ice pressure, linearized Clapeyron suction [Pa], T relative to 0 °C.
    pub(super) fn unfrozen(&self, i: usize, t: f64, w: f64) -> f64 {
        if t >= 0. {
            return w;
        }
        w.min(self.materials[self.cells[i].material].storage(-1000. * L_F * t / 273.15))
    }
    pub(super) fn fusion_energy(&self, i: usize, t: f64, w: f64) -> f64 {
        let ice = w - self.unfrozen(i, t, w);
        ice * ((C_ICE - CW) * t - L_F) / MEGA
    }
    pub(super) fn invert_fusion(&self, i: usize, y: &[f64], sensible: f64) -> f64 {
        // Bound by the all-liquid and all-solid limiting temperatures.
        if self.unfrozen(i, sensible, y[0]) >= y[0] {
            return sensible;
        }
        let mut lo =
            sensible.min((y[1] * MEGA + y[0] * L_F) / (self.cells[i].capacity + C_ICE * y[0]));
        let mut hi = 0.;
        for _ in 0..50 {
            let t = 0.5 * (lo + hi);
            if self.state_energy(i, t, y[0]) < y[1] {
                lo = t
            } else {
                hi = t
            }
        }
        (lo + hi) * 0.5
    }
}

fn column(n: usize, thickness: f64, m: Material) -> Result<Project> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.contacts.clear();
    p.overrides.clear();
    p.is_3d = false;
    p.gravity = false;
    p.axes = [uniform(thickness, n), vec![0., 1.], vec![0., 1.]];
    p.cells = vec![Some(0); n];
    p.materials = vec![m];
    p.physics = crate::project::Physics::coupled();
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    for b in &mut p.boundaries[..2] {
        *b = Boundary::new(Kind::Indoor);
    }
    Ok(p)
}
fn darcy(dp: f64, thickness: f64, k: f64) -> f64 {
    RHO_D * k * dp / (1.81e-5 * thickness)
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub hours: usize,
    pub left_c: f64,
    pub right_c: f64,
    pub left_rh_pct: f64,
    pub right_rh_pct: f64,
    pub pressure_pa: f64,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Experiment {
    pub material: String,
    pub cells: usize,
    pub thickness_m: f64,
    pub initial_c: f64,
    pub initial_kg_m3: f64,
    pub permeability_m2: f64,
    pub ice: bool,
    pub steps_per_hour: usize,
    pub stages: Vec<Stage>,
}
pub fn climate_run(input: &Path) -> Result<Value> {
    experiment(serde_json::from_slice(&std::fs::read(input)?)?)
}
pub fn experiment(v: Experiment) -> Result<Value> {
    ensure!(
        (1..=240).contains(&v.cells)
            && (0.005..=1.).contains(&v.thickness_m)
            && (-40. ..=50.).contains(&v.initial_c)
            && (0. ..=1e-8).contains(&v.permeability_m2)
            && (1..=120).contains(&v.steps_per_hour)
            && (1..=100).contains(&v.stages.len())
            && v.stages.iter().all(|s| (1..=8760).contains(&s.hours))
            && v.stages.iter().map(|s| s.hours).sum::<usize>() <= 8760,
        "Laborparameter außerhalb des Bereichs"
    );
    let mat: Material = match v.material.as_str() {
        "WF" => serde_json::from_str(include_str!("../Kapillar/WF.json"))?,
        "CS" => serde_json::from_str(include_str!("../Kapillar/CS.json"))?,
        "MW" => serde_json::from_str(include_str!("../Kapillar/MW.json"))?,
        _ => bail!("Labor unterstützt WF, CS und MW"),
    };
    let p = column(v.cells, v.thickness_m, mat)?;
    let mut d = Domain::new(&p, false)?;
    d.freezing = v.ice;
    let w = v.initial_kg_m3;
    ensure!(
        (d.materials[0].dry..=d.materials[0].wet).contains(&w),
        "Wassergehalt außerhalb der Retention"
    );
    let mut y = vec![w, d.state_energy(0, v.initial_c, w)].repeat(v.cells);
    d.reset_history(&y);
    let initial = d.totals(&y);
    let mut budget = Balance::default();
    let mut hourly = Vec::new();
    let mut steps = 0;
    let mut peak = 0_f64;
    let mut worst = [0_f64; 2];
    let mut end_ice = 0.;
    let mut min_t = v.initial_c;
    for (stage, s) in v.stages.iter().enumerate() {
        ensure!(
            [s.left_c, s.right_c]
                .iter()
                .all(|x| (-40. ..=50.).contains(x))
                && [s.left_rh_pct, s.right_rh_pct]
                    .iter()
                    .all(|x| (0.01..=100.).contains(x))
                && s.pressure_pa.abs() <= 500.,
            "Ungültiges Klima in Phase {}",
            stage + 1
        );
        let mut loads = d.loads(None, 0., 0.);
        loads[0].t = s.left_c;
        loads[1].t = s.right_c;
        loads[0].rh = s.left_rh_pct / 100.;
        loads[1].rh = s.right_rh_pct / 100.;
        let j = darcy(s.pressure_pa, v.thickness_m, v.permeability_m2);
        d.set_dry_air_flux(j)?;
        for _ in 0..s.hours {
            for _ in 0..v.steps_per_hour {
                steps += d.advance(&mut y, &loads, 3600. / v.steps_per_hour as f64, &mut budget)?;
            }
            let mut profile = Vec::new();
            end_ice = 0.;
            for (i, c) in d.cells.iter().enumerate() {
                let t = d.temperature(i, &y[2 * i..]);
                ensure!(
                    (-65. ..=80.).contains(&t),
                    "Temperatur außerhalb des Laborbereichs"
                );
                let w = y[2 * i];
                let liquid = if v.ice { d.unfrozen(i, t, w) } else { w };
                end_ice += c.volume * (w - liquid);
                min_t = min_t.min(t);
                profile.push([t, liquid, w - liquid]);
            }
            peak = peak.max(end_ice);
            let z = d.totals(&y);
            worst[0] = worst[0].max((z[0] - initial[0] - budget.mass).abs());
            worst[1] = worst[1].max((z[1] - initial[1] - budget.heat_mj).abs() * MEGA);
            hourly.push(json!({"h":hourly.len()+1,"stage":stage+1,"dry_kg_m2s":j,"ice_kg_m2":end_ice,"water_kg_m2":z[0],"energy_MJ_m2":z[1],"profile":profile}));
        }
    }
    let balance_ok = worst[0] < 1e-5 && worst[1] < 2.;
    Ok(
        json!({"config":v,"profile_columns":["T_C","liquid_kg_m3","ice_kg_m3"],"peak_hourly_ice_kg_m2":peak,
        "final_ice_kg_m2":end_ice,"min_hourly_c":min_t,"accepted_steps":steps,"max_mass_defect_kg_m2":worst[0],
        "max_heat_defect_J_m2":worst[1],"balance_ok":balance_ok,"hourly":hourly,"experimental":true}),
    )
}

pub fn climate_audit() -> Result<Value> {
    let mut m: Material = serde_json::from_str(include_str!("../Kapillar/WF.json"))?;
    // Prescribe independent unfrozen-water knot of 10 kg/m³ at -5 °C.
    m.retention = vec![
        [0., 500.],
        [(1. + 333550000_f64 * 5. / 273.15).log10(), 10.],
        [12., 0.],
    ];
    m.liquid = vec![[0., -55.], [1000., -55.]];
    m.vapor = Some(m.liquid.clone());
    m.lambda_dry = 0.5;
    m.lambda_slope = 0.;
    m.lambda_temperature_slope = 0.;
    m.density = 500.;
    m.heat_capacity = 1000.;
    let mut p = column(1, 0.1, m.clone())?;
    p.boundaries[0] = Boundary::new(Kind::Fixed);
    p.boundaries[1] = Boundary::new(Kind::Sealed);
    let mut d = Domain::new(&p, false)?;
    let sealed_guard = d.set_dry_air_flux(1e-5).is_err();
    d.freezing = true;
    let mut err_t = 0_f64;
    let mut previous = f64::NEG_INFINITY;
    let mut monotone = true;
    for i in -400..=200 {
        let t = i as f64 / 10.;
        let e = d.state_energy(0, t, 60.);
        monotone &= e > previous;
        previous = e;
        err_t = err_t.max((d.temperature(0, &[60., e]) - t).abs());
    }
    // Backward Euler with a single cell, k/(L/2) = 10 W/m²K.
    // Choose forcing duration from the independent enthalpy difference.
    let warm = (500000. + 4180. * 60.) * 5.;
    let frozen = (500000. + 4180. * 10. + 2100. * 50.) * (-5.) - 333550. * 50.;
    let dt = (warm - frozen) * 0.1 / 100.;
    let mut loads = d.loads(None, 0., 0.);
    let mut y = vec![60., warm / MEGA];
    let mut b = Balance::default();
    loads[0].t = -15.;
    let cold_steps = d.advance(&mut y, &loads, dt, &mut b)?;
    let cold = d.temperature(0, &y);
    let ice = y[0] - d.unfrozen(0, cold, y[0]);
    loads[0].t = 15.;
    let warm_steps = d.advance(&mut y, &loads, dt, &mut b)?;
    let thaw = d.temperature(0, &y);
    let err_h = b.heat_mj.abs() * MEGA;
    let mut rates = Vec::new();
    let mut adv_ok = true;
    for sign in [-1., 1.] {
        let p = column(8, 0.1, m.clone())?;
        let mut a = Domain::new(&p, false)?;
        let mut l = a.loads(None, 0., 0.);
        let y = a.initial(15., 50.);
        let inlet = usize::from(sign < 0.);
        l[inlet].t = 25.;
        l[inlet].rh = 0.8;
        let z0 = a.rates(&y, &l).1;
        let j = darcy(sign * 10., 0.1, 1.81e-11);
        a.set_dry_air_flux(j)?;
        let z = a.rates(&y, &l).1;
        let ratio = |p: f64| 0.62198 * p / (101325. - p);
        let x = ratio(0.8 * saturation(25.));
        let x0 = ratio(0.5 * saturation(15.));
        let g = 0.0001243 * (x - x0);
        let h = 0.0001243
            * (1005. * 10. + x * (2500800. + 1850. * 25.) - x0 * (2500800. + 1850. * 15.));
        let dg = (z.mass - z0.mass - g).abs();
        let dh = ((z.heat_mj - z0.heat_mj) * MEGA - h).abs();
        a.set_volume_air_flux(sign * 1e-4)?;
        let volumetric = a.rates(&y, &l).1;
        let gv = 1e-4 / 461.5 * (0.8 * saturation(25.) / 298.15 - 0.5 * saturation(15.) / 288.15);
        let dv = (volumetric.mass - z0.mass - gv).abs();
        let hv = ((volumetric.heat_mj - z0.heat_mj) * MEGA
            - (1.243e-4 * 1005. * 10. + gv * 2500800.))
            .abs();
        a.set_dry_air_flux(j)?;
        let mut trial = y.clone();
        let mut balance = Balance::default();
        for _ in 0..12 {
            a.advance(&mut trial, &l, 300., &mut balance)?;
        }
        let start = a.totals(&y);
        let end = a.totals(&trial);
        let closure = [
            (end[0] - start[0] - balance.mass).abs(),
            (end[1] - start[1] - balance.heat_mj).abs() * MEGA,
        ];
        adv_ok &= dg < 1e-12
            && dh < 1e-6
            && dv < 1e-12
            && hv < 1e-6
            && closure[0] < 1e-7
            && closure[1] < 0.1;
        rates.push(json!({"j":j,"g_error":dg,"q_error":dh,"vol_g_error":dv,"vol_q_error":hv,"mass_error_kg":closure[0],"heat_error_j":closure[1]}));
    }
    let pass = adv_ok
        && monotone
        && sealed_guard
        && cold_steps == 1
        && warm_steps == 1
        && err_t < 1e-8
        && (cold + 5.).abs() < 1e-6
        && (thaw - 5.).abs() < 1e-6
        && (ice - 50.).abs() < 1e-5
        && err_h < 0.05;
    Ok(
        json!({"passed":pass,"summary":format!("Frost {cold:.4} °C, Eis {ice:.3} kg/m³, Auftauen {thaw:.4} °C, Luft in beiden Richtungen"),
        "air":rates,"sealed_guard":sealed_guard,"monotone":monotone,"inverse_error_K":err_t,"cold_c":cold,"thaw_c":thaw,"ice_kg_m3":ice,"steps":[cold_steps,warm_steps],"cycle_error_J_m2":err_h}),
    )
}
