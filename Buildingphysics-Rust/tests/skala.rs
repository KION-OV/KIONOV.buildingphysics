//! Performance and memory guards with synthetic weather. No external files required.
use kionov_buildingphysics::{
    engine::{Cancel, energy},
    model::Project,
    store,
    study::{self, Method, Output, Study},
    weather::Weather,
};
use std::path::Path;
use std::time::Instant;

fn input(columns: usize, floors: usize, hours: usize) -> anyhow::Result<Project> {
    let mut p = Project::new_block("Größentest", 5., 4., 3., columns, floors)?;
    p.site.oriented = true;
    p.site.utc_offset = 0.;
    let mut w = Weather::example();
    let mut h = w.hours[0];
    h.time = "2021-01-01T01:00:00Z".parse()?;
    h.rh = 60.;
    h.rain = 0.;
    h.ghi = Some(0.);
    h.dni = Some(0.);
    h.dhi = Some(0.);
    w.hours.clear();
    for step in 0..hours {
        let phase = std::f64::consts::TAU * step as f64;
        h.t = 14. - 17. * (phase / 8760.).cos() - 3. * (phase / 24.).cos();
        w.hours.push(h);
        h.time += chrono::Duration::hours(1);
    }
    p.weather = Weather::from_csv("Synthetic · no radiation", &w.csv(0, hours)?)?;
    p.weather_site = p.weather_key();
    p.validate()?;
    Ok(p)
}

#[test]
#[ignore = "large local round trip, 420480 zone-hours"]
fn year_with_48_zones() -> anyhow::Result<()> {
    let mut s = Study::new(input(8, 6, 8760)?);
    let cancel = Cancel::default();
    let root = Path::new("Testlaeufe");
    let r = study::calculate(&s.project, 0, 0, Method::Energy, root, &cancel)?;
    let Output::Energy(e) = &r.result else {
        panic!("Energy")
    };
    assert_eq!((e.zones.len(), e.monthly.len(), e.hours), (48, 12, 8760));
    assert!(e.zones.iter().all(|z| z.len() == 8760));
    assert_eq!(e.monthly.iter().map(|m| m.hours).sum::<u32>(), 8760);
    for (total, monthly) in [
        (e.heat, e.monthly.iter().map(|m| m.heat).sum::<f64>()),
        (e.cool, e.monthly.iter().map(|m| m.cool).sum::<f64>()),
    ] {
        assert!(total > 0. && (total - monthly).abs() < total * 1e-8);
    }
    assert!(e.imbalance_wh.abs() < 0.5);
    println!(
        "48 zones · 8760 hours · 420480 zone-hours · {} ms · residual {:.4e} Wh",
        r.elapsed_ms, e.imbalance_wh
    );
    let before = store::fingerprint(&r);
    assert!(s.insert(r));
    let file = root.join(format!("Jahresprobe-{}.kionovbp", store::unique()));
    let start = Instant::now();
    s.save(&file)?;
    let saved = start.elapsed();
    let n = std::fs::metadata(&file)?.len();
    drop(s);
    let new_start = Instant::now();
    let restored = Study::open(&file)?;
    let loaded = new_start.elapsed();
    let check = restored.active(Method::Energy, 0, 0).unwrap();
    assert_eq!(before, store::fingerprint(check));
    println!(
        "Project · {n} bytes · save {} ms · open {} ms · complete record digest preserved",
        saved.as_millis(),
        loaded.as_millis()
    );
    std::fs::remove_file(file)?;
    Ok(())
}

#[test]
fn limit_and_cancellation() -> anyhow::Result<()> {
    let p = input(16, 24, 16_000)?;
    let err = energy::calculate(&p, &p.cases[0], &Cancel::default()).unwrap_err();
    assert!(err.to_string().contains("Zonenzahl"));
    let c = Cancel::default();
    c.stop();
    let small = input(3, 2, 24)?;
    assert!(energy::calculate(&small, &small.cases[0], &c).is_err());
    println!("384 zones · 16000 hours · 6144000 zone-hours refused · cancelled 6-zone job refused");
    Ok(())
}
