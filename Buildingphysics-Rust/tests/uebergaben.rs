use kionov_buildingphysics::{
    engine::{Cancel, acoustic, hygro},
    model::*,
    study::*,
};
const VALUES: &str = include_str!("../fixtures/Pruefdaten-Akustik.csv");
#[test]
fn product_and_missing_paths() -> anyhow::Result<()> {
    let mut p = Project::sample();
    let c = &mut p.cases[0];
    let stop = Cancel::default();
    let mut template = VALUES.to_owned();
    c.sound.import_bands(template.as_bytes())?;
    let first = acoustic::calculate(c, 3, &stop)?;
    for b in &first.bands {
        assert!((b.path_share.unwrap().iter().sum::<f64>() - 1.).abs() < 1e-10);
        let air = 10f64.powf(b.plant_air.unwrap() / 10.);
        let solid = 10f64.powf(b.plant_solid.unwrap() / 10.);
        assert!((b.plant.unwrap() - 10. * (air + solid).log10()).abs() < 1e-9);
    }
    template = template
        .lines()
        .enumerate()
        .map(|(i, line)| {
            let mut parts = line.split(',').collect::<Vec<_>>();
            if i > 0 {
                parts[6] = "";
                parts[10] = ""
            }
            parts.join(",")
        })
        .collect::<Vec<_>>()
        .join("\n");
    c.sound.import_bands(template.as_bytes())?;
    let b = acoustic::calculate(c, 3, &stop)?;
    assert!(
        b.bands
            .iter()
            .all(|v| v.plant.is_none() && v.impact.is_none() && v.air.is_some())
    );
    assert!(b.bands[3].rt.is_some());
    let invalid = VALUES.replacen(",64,78,", ",,78,", 1);
    assert!(c.sound.import_bands(invalid.as_bytes()).is_err());
    assert!(!c.sound.present[2]);
    Ok(())
}
#[test]
fn input_scopes() -> anyhow::Result<()> {
    let mut s = Study::sample();
    s.preset()?;
    s.project.cases[0].sound.target_s = 0.99;
    assert!(s.output(Method::Sound).is_some());
    s.project.cases[0].sound.absorption[3] = 0.1;
    assert!(s.output(Method::Sound).is_none());
    for method in [Method::Heat, Method::Bridge, Method::Energy, Method::Light] {
        assert!(s.output(method).is_some())
    }
    Ok(())
}
#[test]
#[ignore = "uses the pinned development solver with its own inputs"]
fn timestep() -> anyhow::Result<()> {
    let root = std::path::Path::new("Testlaeufe").join("Schrittweite");
    let mut p = Project::sample();
    let solver = hygro::Solver::local();
    let mut records = vec![];
    for dt in [30., 15., 7.5, 3.75, 1.875] {
        p.cases[0].moisture.step_min = dt;
        let v = hygro::run(&root, &solver, &p, &p.cases[0], &Cancel::default())?;
        let last = v.result.frames.last().unwrap();
        println!(
            "dt {dt} min · {} steps · final {:.9} kg · Δm {:.4e} kg · ΔQ {:.4e} J",
            v.result.accepted_steps,
            last.water_kg,
            v.result.water_balance_kg,
            v.result.heat_balance_j
        );
        assert!(v.result.water_balance_kg.abs() < 2e-5);
        records.push(v)
    }
    let err = |a: usize, b: usize| {
        let f = |i: usize| records[i].result.frames.last().unwrap();
        let q = f(a)
            .fields
            .iter()
            .flatten()
            .zip(f(b).fields.iter().flatten());
        let mut dt = 0.0_f64;
        let mut dr = 0.0_f64;
        for (x, y) in q {
            dt = dt.max((x.t - y.t).abs());
            dr = dr.max((x.rh - y.rh).abs())
        }
        (dt, dr, (f(a).water_kg - f(b).water_kg).abs())
    };
    let first = err(0, 1);
    let mid = err(1, 2);
    let next = err(2, 3);
    let last = err(3, 4);
    println!(
        "Max end-field deviation (K, RH points, kg) · 30/15 {first:?} · 15/7.5 {mid:?} · 7.5/3.75 {next:?} · 3.75/1.875 {last:?}"
    );
    // The sum of all cells can cancel opposite local errors. Check the two fields and
    // compare integrated water to the finest grid instead of imposing a monotone sum.
    for (a, b) in [(first, mid), (mid, next), (next, last)] {
        assert!(b.0 < a.0 && b.1 < a.1)
    }
    assert!(last.0 < 0.005 && last.1 < 0.04 && last.2 < 2.0e-5);
    assert!((0..4).all(|i| err(i, 4).2 < 2.0e-4));
    Ok(())
}
