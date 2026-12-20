//! Exact drainage, piezometric head and saturated/unsaturated flux checks.
use super::*;
use crate::tree::Zone;
use serde_json::{Value, json};

const G: f64 = 9810.;
fn soil() -> Result<Project> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = false;
    p.gravity = true;
    p.darcy_vertical = true;
    p.mixed_pressure = true;
    p.physics.thermal = false;
    p.axes = [vec![0., 0.12], vec![0., 0.02], vec![0., 1.]];
    p.cells = vec![Some(0)];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.boundaries[3] = Boundary::new(Kind::Fixed);
    let mut m = p.materials[0].clone();
    m.retention = vec![[0., 160.], [3., 120.], [12., 0.]];
    m.liquid = vec![[0., -7.], [160., -7.]];
    m.vapor = Some(vec![[0., -50.], [1000., -50.]]);
    m.liquid_axes = [1.; 3];
    p.materials = vec![m];
    Ok(p)
}
fn wet_load(d: &Domain) -> Vec<Load> {
    let mut a = d.loads(None, 0., 0.);
    for b in &mut a {
        b.t = 20.;
        b.rh = 1.;
    }
    a
}
fn switch() -> Result<Value> {
    let p = soil()?;
    let d = Domain::new(&p, false)?;
    // One finite volume, impermeable base and imposed head at the top.
    // Impose a known initially unsaturated state, cross to positive
    // pressure in a single time step and drain back to another known w.
    let height = 0.02;
    let area = 0.12;
    let h = G * height * 0.5;
    let dt = 300.;
    let k = 1e-7;
    let w = 159.5;
    let mut y = vec![w, d.state_energy(0, 20., w)];
    let mut loads = wet_load(&d);
    let mut budget = Balance::default();
    let before = d.totals(&y);
    let mut rows = vec![];
    let mut worst: f64 = 0.;
    let mut peak_mass: f64 = 0.;
    let mut peak_heat: f64 = 0.;
    let mut peak_t: f64 = 0.;
    let mut record = |y: &[f64], w: f64, p: f64, b: &Balance| -> Result<()> {
        let expected = area * height * w;
        let now = d.totals(y);
        let m_error = (expected - now[0])
            .abs()
            .max((now[0] - before[0] - b.mass).abs());
        let h_error = (now[1] - before[1] - b.heat_mj).abs() * MEGA;
        let f = d.locals(y)[0];
        let err = (f.suction + p).abs();
        peak_mass = peak_mass.max(m_error);
        peak_heat = peak_heat.max(h_error);
        worst = worst.max(err);
        peak_t = peak_t.max((f.t - 20.).abs());
        let field = d.fields(y)[0].1;
        let reading = d.observe(y, 0);
        ensure!(
            field.rh <= 100.
                && field.water <= 160.
                && field.water == reading[2]
                && (reading[2] - w).abs() < 2e-7
                && (field.rh - reading[1]).abs() < 1e-9,
            "Messwert am aktiven Sättigungsrand"
        );
        rows.push(
            json!({"w":field.water,"p_pa":-f.suction,"target_pa":p,"rh":field.rh,
            "T":f.t,"balance_kg":m_error,"balance_j":h_error}),
        );
        Ok(())
    };
    for missing in [160. - w, 0.] {
        let pressure = h - missing * height * height / (2. * dt * k);
        ensure!(pressure > 0., "Fehler im Prüffall");
        ensure!(
            d.advance(&mut y, &loads, dt, &mut budget)? == 1,
            "Wiederanlauf bei Druckwechsel"
        );
        record(&y, 160., pressure, &budget)?;
    }
    let dry = 158.;
    let s = d.materials[0].suction(dry);
    let s_air = s + h + (160. - dry) * height * height / (2. * dt * k);
    loads[3].rh = (-s_air / d.kelvin(20.)).exp();
    ensure!(
        d.advance(&mut y, &loads, dt, &mut budget)? == 1,
        "Wiederanlauf bei Entlastung"
    );
    record(&y, dry, -s, &budget)?;
    let passed = worst < 5e-5
        && peak_mass < 5e-10
        && peak_heat < 5e-4
        && peak_t < 2e-7
        && (budget.peak_liquid_pressure_pa - h).abs() < 5e-5
        && (budget.pressurized_m3_s - 2. * dt * height * area).abs() < 1e-12;
    Ok(
        json!({"kind":"switch","passed":passed,"max_pressure_error_pa":worst,
        "max_mass_error_kg":peak_mass,"max_heat_error_j":peak_heat,"max_t_error_k":peak_t,
        "pressurized_m3_s":budget.pressurized_m3_s,"steps":rows}),
    )
}
fn layered(dim: usize, local: bool, dt: f64) -> Result<Value> {
    let mut p = soil()?;
    p.is_3d = dim == 3;
    let k0 = 1e-8_f64;
    let k1 = 1e-7_f64;
    let middle = 0.01;
    let height = 0.04;
    p.boundaries[2] = Boundary::new(Kind::Fixed);
    p.axes[0] = vec![0., 0.03, 0.06, 0.09];
    p.axes[1] = vec![0., middle, 0.025, height];
    if p.is_3d {
        p.axes[2] = vec![0., 0.02, 0.04];
    }
    let mut other = p.materials[0].clone();
    // Different storage and scalar conductivity, with the contrast in
    // the vertical direction implemented by a conductivity multiplier.
    other.retention[0][1] = 200.;
    p.materials[0].liquid_axes[1] = k0 / k1;
    p.materials.push(other);
    p.cells = (0..if p.is_3d { 18 } else { 9 })
        .map(|i| Some(usize::from(i % 9 >= 3)))
        .collect();
    if local {
        // Split the central column tangentially to the horizontal interface,
        // keeping all centre heights equal. The exact solution is independent
        // of both horizontal coordinates.
        p.refinement_axes = [true, false, p.is_3d];
        p.zones = vec![Zone {
            lo: [0.031, 0.012, 0.001],
            hi: [0.059, 0.024, 0.019],
            depth: 2,
        }];
    }
    let d = Domain::new(&p, false)?;
    let mut y = d.initial(20., 100.);
    let loads = wet_load(&d);
    let mut budget = Balance::default();
    let initial = d.totals(&y);
    let j = -G * height / (middle / k0 + (height - middle) / k1);
    let steps = d.advance(&mut y, &loads, dt, &mut budget)?;
    let water = d.totals(&y);
    let f = d.locals(&y);
    let mut dp: f64 = 0.;
    let mut max_t: f64 = 0.;
    let mut max_j: f64 = 0.;
    let mut max_q: f64 = 0.;
    for (i, c) in d.leaves.iter().enumerate() {
        let z = (c.lo[1] + c.hi[1]) * 0.5;
        let s = G * z + j * (z.min(middle) / k0 + (z - middle).max(0.) / k1);
        ensure!(s < 0., "Beispiel muss vollständig gesättigt sein");
        dp = dp.max((f[i].suction - s).abs());
        max_t = max_t.max((f[i].t - 20.).abs());
    }
    for (id, e) in d.edges.iter().enumerate() {
        let (a, b) = d.face_pair(id, &f, None);
        let v = d.flux(e, a, b);
        let target = if e.axis == 1 { e.dz.signum() * j } else { 0. };
        max_j = max_j.max((v[0] / e.area - target).abs());
        max_q = max_q.max((v[1] * MEGA / e.area - target * CW * 20.).abs());
    }
    let dm = (water[0] - initial[0]).abs().max(budget.mass.abs());
    let de = (water[1] - initial[1]).abs().max(budget.heat_mj.abs()) * MEGA;
    let passed = steps == 1
        && dm < 1e-9
        && de < 1e-3
        && max_t < 2e-7
        && dp < 0.002
        && max_j < 2e-9
        && max_q < 2e-4
        && (budget.max_pressurized_m3 - d.leaves.iter().map(|v| v.volume()).sum::<f64>()).abs()
            < 1e-12;
    Ok(
        json!({"kind":"layered","dimension":dim,"local":local,"dt_s":dt,"steps":steps,
        "passed":passed,"cells":f.len(),"flux_kg_m2s":j,"max_pressure_error_pa":dp,
        "peak_pressure_pa":budget.peak_liquid_pressure_pa,"max_t_error_k":max_t,
        "balance_kg":dm,"balance_j":de,"max_mass_flux_error":max_j,"max_heat_flux_error":max_q}),
    )
}
// From s0 < 0 to s1 > 0. Integrate exactly ds/du = h + jL/K(s),
// K=K0 in the flooded part and K0/(1+s) above it. The transition
// occupies the prescribed fraction x of the distance.
fn across() -> Result<Value> {
    let mut m = soil()?.materials[0].clone();
    m.liquid = vec![[0., -20.], [120., -11.], [160., -8.]];
    let m = Properties::new(m, false)?;
    let k = 1e-8;
    let mut worst: f64 = 0.;
    let mut derivative: f64 = 0.;
    let mut count = 0;
    for h in [0_f64, 1., 32., 196.2, 981.] {
        for r in [-4_f64, -0.002, 0., 0.07, 0.8, 3.] {
            if h + r <= 0. {
                continue;
            }
            for x in [0.01_f64, 0.2, 0.5, 0.97, 0.999] {
                let s0 = -x * (h + r);
                let u = 1. - x;
                let b = |q: f64| {
                    let len = 1. + s0 / (h + q);
                    if q == 0. {
                        h * len
                    } else {
                        (h + q) * (q * len).exp_m1() / q
                    }
                };
                let s1 = if r == 0. {
                    h * u
                } else {
                    (h + r) * (r * u).exp_m1() / r
                };
                let (q, slope) = m.vertical_transfer(s0, s1, h);
                let rev = m.vertical_transfer(s1, s0, -h).0;
                let err = (q / k - r).abs().max((rev / k + r).abs()) / (1. + r.abs());
                // Finite differences of the exact inverse solution only.
                let e = 1e-6 * (h + r).min(1.);
                let exact = 2. * e * k / (b(r + e) - b(r - e));
                let derr = (slope / exact - 1.).abs();
                ensure!(
                    err.is_finite() && derr.is_finite(),
                    "Nichtendlicher Vorzeichendurchgang"
                );
                worst = worst.max(err);
                derivative = derivative.max(derr);
                count += 2;
            }
        }
    }
    Ok(
        json!({"kind":"partial","count":count,"max_scaled_error":worst,
        "max_relative_slope_error":derivative,"passed":worst<5e-8 && derivative<1e-5}),
    )
}
// Saturated two-layer column supplied by a water film. Both exposed
// boundaries are at atmospheric pressure. Outflow below and runoff
// above are independently determined from the series resistance.
fn rainfall() -> Result<Value> {
    let mut p = soil()?;
    p.axes[1] = vec![0., 0.01, 0.04];
    p.cells = vec![Some(0), Some(1)];
    p.materials.push(p.materials[0].clone());
    p.materials[0].liquid_axes[1] = 0.1;
    p.boundaries[2] = Boundary::new(Kind::Indoor);
    p.boundaries[3] = Boundary::new(Kind::Outdoor);
    p.boundaries[3].film_capacity = 0.05;
    let d = Domain::new(&p, false)?;
    let mut y = d.initial(20., 100.);
    let mut l = wet_load(&d);
    for a in &mut l {
        a.radiation = 0.;
        a.measured_lw = true;
    }
    let area = 0.12;
    let j = G * 0.04 / (0.01 / 1e-8 + 0.03 / 1e-7);
    let pressure = 0.005 * (j / 1e-8 - G);
    let dt = 600.;
    l[3].available = 2. * j;
    l[3].incident = 2. * j;
    let start = d.totals(&y);
    let mut b = Balance::default();
    ensure!(
        d.advance(&mut y, &l, dt, &mut b)? == 1,
        "Sprung unter Beregnung"
    );
    let end = d.totals(&y);
    let through = j * dt * area;
    let film = 0.05 * area;
    let de = (end[1] - start[1] - b.heat_mj).abs() * MEGA;
    let dm = (end[0] - start[0] - b.mass).abs();
    let err = (b.peak_liquid_pressure_pa - pressure).abs();
    let dq = (b.rain_in - through)
        .abs()
        .max((b.condensate_out - through).abs())
        .max((b.film_change - film).abs())
        .max((b.runoff - (2. * through - film)).abs());
    let passed = err < 0.002
        && dm < 1e-9
        && de < 1e-3
        && dq < 1e-9
        && (b.film_energy_mj * MEGA - film * 20. * CW).abs() < 1e-4
        && (b.interval.peak.max_pa - pressure).abs() < 0.002
        && b.interval.active_s == dt;
    Ok(
        json!({"kind":"rainfall","passed":passed,"target_pa":pressure,"peak_pa":b.peak_liquid_pressure_pa,
              "balance_kg":dm,"balance_j":de,"max_flow_error_kg":dq,"through_kg":through,
              "incident_kg":b.rain_incident,"intake_kg":b.rain_in,"drain_kg":b.condensate_out,"total_runoff_kg":b.runoff,
              "film_kg":b.film_change,"film_energy_j":b.film_energy_mj*MEGA}),
    )
}

pub(crate) fn audit() -> Result<Value> {
    let mut cases = vec![switch()?, across()?, rainfall()?];
    for dim in [2, 3] {
        for local in [false, true] {
            for dt in [30., 3600.] {
                cases.push(layered(dim, local, dt)?);
            }
        }
    }
    Ok(json!({"passed":cases.iter().all(|v|v["passed"]==true),"cases":cases}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rain_pressure_and_bottom_drainage() -> Result<()> {
        let r = rainfall()?;
        assert_eq!(r["passed"], true, "{r}");
        Ok(())
    }
    #[test]
    fn head_is_never_counted_as_water_or_heat() -> Result<()> {
        let r = switch()?;
        assert_eq!(r["passed"], true, "{r}");
        Ok(())
    }
    #[test]
    fn exact_saturated_wetting_front_in_both_directions() -> Result<()> {
        let r = across()?;
        assert_eq!(r["passed"], true, "{r}");
        Ok(())
    }
    #[test]
    fn exact_stationary_pressure_and_flow_under_gravity() -> Result<()> {
        for dim in [2, 3] {
            for local in [false, true] {
                for dt in [30., 3600.] {
                    let r = layered(dim, local, dt)?;
                    assert_eq!(r["passed"], true, "{r}");
                }
            }
        }
        Ok(())
    }
    #[test]
    fn graph_requires_the_saturated_endpoint_and_ordinary_retention() -> Result<()> {
        let mut p = soil()?;
        p.pore_ice = true;
        assert!(p.validate().is_err());
        p.pore_ice = false;
        p.physics.faces = false;
        assert!(p.validate().is_err());
        p.physics.faces = true;
        p.materials[0].retention[0][0] = 0.1;
        assert!(Domain::new(&p, false).is_err());
        Ok(())
    }
}
