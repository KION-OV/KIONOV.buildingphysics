use super::*;
pub fn rpm_audit() -> Result<serde_json::Value> {
    let test = crate::rpm::audit()?;
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = false;
    p.axes = [vec![0., 0.02, 0.04], vec![0., 1.], vec![0., 1.]];
    p.cells = vec![Some(0), Some(1)];
    p.physics = crate::project::Physics::coupled();
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.materials.truncate(1);
    let first = p.materials[0].clone();
    p.materials.push(first);
    for (i, m) in p.materials.iter_mut().enumerate() {
        m.retention = vec![[0., 32.], [7., 7.], [8., 3.], [10., 0.]];
        m.rpm = Some(crate::rpm::Spec {
            knots: vec![[-10., 0., 0.], [-8., 2., 4.], [-7., 6., 8.], [0., 32., 32.]],
            shares: [0.125, 0.375, 0.625, 0.875],
            seed: i as f64,
            previous: None,
            freeze: false,
            vapor_by_water: false,
            binding: None,
        });
    }
    let d = Domain::new(&p, false)?;
    let mut y = d.initial(20., 60.);
    let start = y.clone();
    let initial = d.rpm.clone();
    let mut l = d.loads(None, 0., 0.);
    let mut b = Balance::default();
    d.advance(&mut y, &l, 3600., &mut b)?;
    let err = start
        .iter()
        .zip(&y)
        .map(|(a, b)| (a - b).abs())
        .fold(0., f64::max);
    let equal = d
        .fields(&y)
        .iter()
        .all(|(_, v)| (v.t - 20.).abs() < 1e-9 && (v.rh - 60.).abs() < 1e-9);
    p.boundaries[0] = Boundary::new(Kind::Indoor);
    let alt = Domain::new(&p, false)?;
    let mut state = alt.initial(20., 60.);
    l = alt.loads(None, 0., 0.);
    l[0].rh = 0.25;
    let trial = alt.step(&state, &l, 30.);
    let untouched = initial == alt.rpm && trial.is_some();
    let begin = alt.totals(&state);
    let mut budget = Balance::default();
    for rh in [0.25, 0.89, 0.41, 0.70] {
        l[0].rh = rh;
        alt.controlled(&mut state, &l, 300., &mut budget)?;
    }
    let end = alt.totals(&state);
    let dm = (end[0] - begin[0] - budget.mass).abs();
    let de = (end[1] - begin[1] - budget.heat_mj).abs() * 1e6;
    d.copy_layer_history(0, &alt, 0, 2)?;
    let moved = d.rpm == alt.rpm && alt.rpm[0].get().turns > 0;
    let passed = test["passed"] == true
        && err < 1e-8
        && equal
        && (start[0] - start[2]).abs() > 0.1
        && untouched
        && moved
        && dm < 1e-6
        && de < 1.;
    Ok(
        serde_json::json!({"passed":passed,"operator":test,"sealed_drift":err,"equal_rh":equal,"different_water":start[2]-start[0],"trial_read_only":untouched,"history_moved":moved,"water_residual":dm,"heat_residual_j":de}),
    )
}

pub fn binding_audit() -> Result<serde_json::Value> {
    use crate::project::{Layer, LayerStart};
    let mut p = Project::demo()?;
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.is_3d = true;
    p.physics = crate::project::Physics::coupled();
    p.layers = [(0.10, 10.), (0.25, 22.)]
        .into_iter()
        .map(|(mass, t)| Layer {
            material: 0,
            name: "Probe".into(),
            mm: 20.,
            cells: 2,
            start: Some(LayerStart {
                t,
                kg_m2: Some(mass),
                rh: 50.,
            }),
        })
        .collect();
    p.rebuild_layers(0.1, 2, 0.2, 2)?;
    p.zones.push(crate::tree::Zone {
        lo: [0., 0., 0.],
        hi: [0.02, 0.05, 0.1],
        depth: 1,
    });
    let m = &mut p.materials[0];
    m.retention = vec![[0., 40.], [7., 20.], [8., 4.], [10., 0.]];
    let binding = crate::rpm::Binding {
        extra: 88000.,
        full: 8.,
        end: 17.,
    };
    m.rpm = Some(crate::rpm::Spec {
        binding: Some(binding),
        knots: vec![
            [-10., 0., 0.],
            [-8., 3., 5.],
            [-7., 19., 21.],
            [0., 40., 40.],
        ],
        seed: 0.,
        previous: None,
        freeze: false,
        vapor_by_water: false,
        shares: [0.125, 0.375, 0.625, 0.875],
    });
    m.redistribution = vec![[0., -16.], [40., -16.]];
    m.drying = vec![[0., -17.], [40., -17.]];
    let d = Domain::new(&p, false)?;
    let mut state = d.from_layers(&p)?;
    let mut err = 0_f64;
    let mut dm = 0_f64;
    for (i, (id, f)) in d.fields(&state).into_iter().enumerate() {
        let left = id % 4 < 2;
        err = err.max((f.t - if left { 10. } else { 22. }).abs());
        dm = dm.max((f.water - if left { 5. } else { 12.5 }).abs());
        let delta = d.state_energy(i, 20., f.water + 1e-5) - d.state_energy(i, 20., f.water - 1e-5);
        let q = if left { 88000. } else { 44000. };
        ensure!(
            (delta * 1e6 / 2e-5 - (CW * 20. - q)).abs() < 0.01,
            "Falsche Ableitung der Bindungsenthalpie"
        );
    }
    let initial = d.totals(&state);
    let mut b = Balance::default();
    let loads = d.loads(None, 0., 0.);
    d.controlled(&mut state, &loads, 30., &mut b)?;
    let end = d.totals(&state);
    let moisture = (end[0] - initial[0]).abs();
    let heat = (end[1] - initial[1]).abs() * 1e6;
    let mut roundtrip = 0_f64;
    for t in [-20., 0., 20., 30.] {
        for rh in [0.35, 0.67, 0.80, 0.93, 0.999] {
            let trial = d.initial(t, rh * 100.);
            let f = d.fields(&trial)[0].1;
            roundtrip = roundtrip.max((f.rh - 100. * rh).abs());
        }
    }
    let mut bad = p.clone();
    bad.layers[0].start.as_mut().unwrap().kg_m2 = Some(0.9);
    let rejected = d.from_layers(&bad).is_err();
    let passed = rejected
        && err < 1e-10
        && dm < 1e-10
        && (initial[0] - 0.35 * 0.02).abs() < 1e-10
        && roundtrip < 1e-8
        && heat < 0.1
        && moisture < 1e-8;
    Ok(
        serde_json::json!({"passed":passed,"mass_kg":initial[0],"residual_kg":moisture,"residual_j":heat,
      "max_T":err,"max_w":dm,"rh_error_pp":roundtrip,"rejected":rejected,"leaves":d.leaves.len()}),
    )
}
