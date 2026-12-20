// Conditional CS/MW experiment. Do not mix imposed or imputed values with
// independent wall-validation scores. The reference trace tests the cut itself.
fn replay_slab(d: &Wa1, trace: &[[f64; 2]], shift: f64) -> Result<Value> {
    use crate::weather::Load;
    let n = 20;
    let mut p = slab([uniform(0.2, 2 * n), vec![0., 1.], vec![0., 1.]], false)?;
    let ms = cup_materials(75)?;
    p.materials = ["CS", "MW"]
        .iter()
        .map(|&name| ms.iter().find(|m| m.name == name).unwrap().clone())
        .collect();
    p.physics = crate::project::Physics::coupled();
    p.cells = (0..2 * n).map(|i| Some(i / n)).collect();
    p.boundaries[0] = Boundary::new(Kind::Fixed);
    p.boundaries[1] = Boundary::new(Kind::Indoor);
    p.boundaries[1].emissivity = 0.9;
    let mut domains = Vec::new();
    for coeff in d.coefficients {
        p.boundaries[1].h = coeff[1];
        p.boundaries[1].beta = coeff[3] * 1e-8;
        domains.push(Domain::new(&p, false)?);
    }
    let mut state = domains[0].initial(20., 50.);
    for i in 0..2 * n {
        state[2 * i] = d.measurements[0][9 + i / n].unwrap() / 0.1;
        state[2 * i + 1] = domains[0].state_energy(i, 20., state[2 * i]);
    }
    domains[0].reset_history(&state);
    domains[0].condition_locks(&state, 0.5)?;
    let start = domains[0].totals(&state);
    let load = |t, rh| Load {
        t,
        rh,
        incident: 0.,
        available: 0.,
        radiation: 0.,
        measured_lw: false,wind_ms:0.,absorbed_solar:0.,
    };
    let mut y = Vec::new();
    let mut budget = Balance::default();
    for (i, c) in d.climate.iter().enumerate() {
        if i == 747 {
            domains[1].transfer_history(&domains[0]);
        }
        let domain = &domains[usize::from(i >= 747)];
        let j = i.saturating_sub(1);
        let last = d.climate[j];
        for s in 0..2 {
            let z = if i == 747 { 1. } else { (s as f64 + 0.5) * 0.5 };
            let lerp = |a: f64, b: f64| a + z * (b - a);
            let mut forcing = domain.loads(None, 0., 0.);
            let rh = (lerp(trace[j][1], trace[i][1]) + shift) / 100.;
            ensure!(rh > 0. && rh <= 1., "RH3 außerhalb des Definitionsbereichs");
            forcing[0] = load(lerp(trace[j][0], trace[i][0]), rh);
            forcing[1] = load(lerp(last[1], c[1]), lerp(last[3], c[3]) / 100.);
            domain.advance(
                &mut state,
                &forcing,
                if i == 0 { 900. } else { 1800. },
                &mut budget,
            )?;
        }
        let (t, r) = domain.perfect_contact_sensor(&state, n);
        let mass = |l: usize| {
            state
                .chunks_exact(2)
                .skip(l * n)
                .take(n)
                .map(|a| a[0])
                .sum::<f64>()
                * 0.1
                / n as f64
        };
        y.push([t, r, mass(0), mass(1)]);
    }
    let end = domains[1].totals(&state);
    Ok(
        json!({"hourly":y,"shift_RH3_pp":shift,"mass_error_kg":end[0]-start[0]-budget.mass,"heat_error_j":1e6*(end[1]-start[1]-budget.heat_mj)}),
    )
}
pub fn replay_case(case: usize, base: &Value) -> Result<Value> {
    let d: Wa1 = serde_json::from_str(match case {
        2 => include_str!("../fixtures/wa2-ku-leuven.json"),
        3 => include_str!("../fixtures/wa3-ku-leuven.json"),
        _ => anyhow::bail!("WA2 oder WA3"),
    })?;
    let mut filled = vec![];
    let mut observed = vec![];
    for (i, row) in d.measurements.iter().enumerate() {
        let mut v = [0.; 2];
        for (k, key) in [2, 5].into_iter().enumerate() {
            v[k] = if let Some(x) = row[key] {
                x
            } else {
                if !filled.contains(&(i + 1)) {
                    filled.push(i + 1);
                }
                let a = (0..i).rev().find(|&j| d.measurements[j][key].is_some());
                let b = (i + 1..d.measurements.len()).find(|&j| d.measurements[j][key].is_some());
                let (Some(a), Some(b)) = (a, b) else {
                    anyhow::bail!("Randlücke")
                };
                ensure!(b - a <= 4, "Lücke über drei Stunden");
                let x = d.measurements[a][key].unwrap();
                x + (i - a) as f64 / (b - a) as f64 * (d.measurements[b][key].unwrap() - x)
            }
        }
        observed.push(v);
    }
    let model = base["hourly"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| [r[2].as_f64().unwrap(), r[5].as_f64().unwrap()])
        .collect::<Vec<_>>();
    ensure!(model.len() == observed.len(), "Zeitachse");
    Ok(
        json!({"columns":["T2_C","RH2_pct","MM_CS","MM_MW"],"interpolated_hours":filled,
        "measured":replay_slab(&d,&observed,0.)?,"minus":replay_slab(&d,&observed,-3.5)?,
        "plus":replay_slab(&d,&observed,3.5)?,"self_check":replay_slab(&d,&model,0.)?}),
    )
}
