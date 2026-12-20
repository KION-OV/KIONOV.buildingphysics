//! Constant-temperature horizontal water uptake from a saturated face.
//! This is a constitutive and numerical check. No fitted absorption coefficient
//! enters the solver. With vapour suppressed, the comparison problem is a
//! scalar Richards equation, solved here through the coupled production path.
use super::*;
use anyhow::Context;
use serde_json::{Value, json};
use std::path::Path;

pub(super) fn test_project(p: &Project, material: usize, n: usize, vapor: bool) -> Result<Project> {
    let mut m = p.materials[material].clone();
    ensure!(
        m.air_gap.is_none()
            && !m.has_pools()
            && m.adsorption.is_empty()
            && m.dynamic_tau.is_none()
            && m.redistribution.is_empty()
            && m.drying.is_empty()
            && m.adsorption_tau.is_empty()
            && m.rpm.is_none(),
        "Nur einwertige Kennlinien für den Ähnlichkeitsvergleich"
    );
    if !vapor {
        m.vapor = Some(vec![[0., -50.], [1200., -50.]]);
    }
    let mut q = Project::demo()?;
    q.is_3d = false;
    q.physics.faces = true;
    q.physics.thermal = true;
    q.physics.kelvin = true;
    q.gravity = false;
    q.materials = vec![m];
    q.layers.clear();
    q.contacts.clear();
    q.probes.clear();
    q.zones.clear();
    q.overrides.clear();
    q.regions.clear();
    q.axes = [
        (0..=n)
            .map(|k| 0.6 * (k as f64 / n as f64).powi(2))
            .collect(),
        vec![0., 1.],
        vec![0., 1.],
    ];
    q.cells = vec![Some(0); n];
    q.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    let mut b = Boundary::new(Kind::Fixed);
    b.t = 20.;
    b.rh = 100.;
    b.weather = false;
    q.boundaries[0] = b;
    Ok(q)
}

fn specimen(p: &Project, material: usize, n: usize, vapor: bool) -> Result<Value> {
    let q = test_project(p, material, n, vapor)?;
    let name = &q.materials[0].name;
    let d = Domain::new(&q, false)?;
    let mut y = d.initial(20., 50.);
    let w0 = y[0];
    let start = d.totals(&y);
    let mut previous = 0.;
    let mut total = Balance::default();
    let mut samples = Vec::new();
    let mut steps = 0;
    let loads = d.loads(None, 0., 0.);
    let mut time_step = 0.005_f64;
    let mut min_step = f64::INFINITY;
    for t in [10., 30., 60., 120., 300., 600., 1200., 1800., 2400., 3600.] {
        while t - previous > 1e-8 {
            let duration = time_step.min(t - previous);
            steps += d
                .controlled(&mut y, &loads, duration, &mut total)
                .with_context(|| format!("{name}, t={previous} s, dt={duration} s"))?;
            min_step = min_step.min(duration);
            previous += duration;
            time_step *= 1. + 3.0 / n as f64;
        }
        let stored = d.totals(&y);
        let mass = stored[0] - start[0];
        let last = y[y.len() - 2] - w0;
        let temp = d
            .fields(&y)
            .iter()
            .map(|(_, f)| (f.t - 20.).abs())
            .fold(0., f64::max);
        samples.push(
            json!({"t_s":t,"water_kg_m2":mass,"coefficient":mass/t.sqrt(),
            "mass_residual":mass-total.mass,"heat_residual":(stored[1]-start[1]-total.heat_mj)*MEGA,
            "back_change_kg_m3":last,"max_temperature_change_K":temp}),
        );
    }
    Ok(
        json!({"name":name,"id":material,"cells":n,"initial_kg_m3":w0,
        "vapor":vapor,"steps":steps,"min_nominal_dt":min_step,"samples":samples}),
    )
}

pub fn audit(file: &Path, index: usize, n: usize, vapor: bool) -> Result<Value> {
    let p = Project::read(file)?;
    ensure!(
        index < p.materials.len() && (16..=240).contains(&n),
        "Ungültige Materialnummer oder Zellzahl"
    );
    specimen(&p, index, n, vapor)
}
