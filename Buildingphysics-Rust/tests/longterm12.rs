use kionov_buildingphysics::{
    engine::{Cancel, joint_hygro as ham},
    store,
    study::Study,
    weather::Weather,
};
use std::path::Path;
#[test]
#[ignore = "uses the local Bozen ERA5 2020–2022 archive"]
fn bozen_36_months() -> anyhow::Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../Hygro3D/fixtures/Bozen-ERA5-2020-2022.csv");
    let mut p = Study::sample().project;
    p.weather = Weather::from_csv("Bozen ERA5 2020–2022", &store::read(&path, 128)?)?;
    p.weather_site = p.weather_key();
    let m = &mut p.cases[0].moisture;
    m.period_start = 0;
    m.hours = p.weather.hours.len();
    m.output_hours = 24;
    m.step_min = 60.;
    m.nx = 10;
    assert_eq!(m.hours, 26304);
    let root = Path::new("Testlaeufe/Bozen12");
    let v = ham::calculate_one(&p, 0, 0, root, &Cancel::default())?;
    println!(
        "{} periods {} incident {} absorbed {} delta {} balance {}",
        v.run,
        v.periods.len(),
        v.incident_kg,
        v.rain_kg,
        v.delta_kg,
        v.balance_kg
    );
    assert_eq!(v.stride, 27);
    assert_eq!(v.periods.len(), 36);
    assert!(v.incident_kg > 0. && v.rain_kg > 0.);
    assert!(v.periods.iter().any(|q| q.drying_kg > 0.));
    assert!((v.periods.iter().map(ham::Period::delta).sum::<f64>() - v.delta_kg).abs() < 1e-8);
    for q in &v.periods {
        assert!((q.wetting_kg - q.drying_kg - q.delta()).abs() < 1e-8);
    }
    store::write(
        &root.join(&v.run).join("months.json"),
        &serde_json::to_vec_pretty(&v)?,
    )?;
    Ok(())
}
