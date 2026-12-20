use kionov_buildingphysics::{
    engine::{Cancel, acoustic, energy, light, thermal},
    model::*,
    store,
    study::*,
    weather::*,
};
use std::path::Path;
#[test]
fn parallel_and_contact() -> anyhow::Result<()> {
    let mut c = Project::new_detail("Detail")?.cases.remove(0);
    c.fabric.strip = Some(Strip {
        layer: 1,
        fraction: 0.2,
        conductivity: 0.2,
        density: 600.,
        capacity: 1200.,
    });
    let f = &c.fabric;
    let r = f.rsi + f.rse + 0.300 / f.layers[0].conductivity;
    let expected = 0.8 / (r + 0.06 / f.layers[1].conductivity) + 0.2 / (r + 0.06 / 0.2);
    let h = thermal::heat(&c)?;
    assert!((expected - h.u).abs() < 1e-10);
    c.detail.anchor_mm = 0.;
    c.detail.strip_mm = 0.;
    let a = thermal::bridge(&c, &Cancel::default())?;
    let q = a.field.q_inner;
    c.detail.refine = true;
    let b = thermal::bridge(&c, &Cancel::default())?;
    assert!(b.field.t.len() > a.field.t.len());
    assert!((b.field.q_inner - q).abs() < 0.03 * q.abs());
    c.detail.inserts.push(Insert {
        label: "Punkt".into(),
        from_mm: [0., 78., 197.],
        to_mm: [360., 108., 221.],
        local_3d: true,
        conductivity: 14.5,
    });
    let other = thermal::bridge(&c, &Cancel::default())?;
    assert!(other.chi.unwrap() > 0. && other.field.q_inner > q);
    assert!((other.psi - b.psi).abs() < 1e-10);
    c.detail.inserts[0].to_mm[0] = 400.;
    assert!(thermal::bridge(&c, &Cancel::default()).is_err());
    Ok(())
}
#[test]
fn through_wall_flux() -> anyhow::Result<()> {
    let mut c = Project::new_detail("Flux")?.cases.remove(0);
    c.detail.strip_mm = 0.;
    c.detail.anchor_mm = 0.;
    let f = &c.fabric;
    let target = f.u() * (f.inside - f.outside);
    let b = thermal::bridge(&c, &Cancel::default())?;
    for i in 0..b.field.t.len() {
        for axis in 0..3 {
            let q = b.field.flux(i, axis, f.inside, f.outside, f.rsi, f.rse);
            assert!(
                (q - if axis == 0 { target } else { 0. }).abs() < 1e-5,
                "{q} vs {target}"
            )
        }
    }
    Ok(())
}
#[test]
fn spatial_convergence() -> anyhow::Result<()> {
    let mut c = Project::sample().cases.remove(0);
    let stop = Cancel::default();
    let mut results = vec![];
    for n in [8, 16, 24, 32] {
        c.detail.resolution = n;
        let b = thermal::bridge(&c, &stop)?;
        println!(
            "N={n} cells={} psi={:.7} chi={:.7} min={:.6} °C |ΔQ|={:.4e}",
            b.field.t.len(),
            b.psi,
            b.chi.unwrap(),
            b.field.surface_min,
            (b.field.q_inner - b.field.q_outer).abs()
        );
        assert!(b.field.residual < 1e-9);
        results.push(b)
    }
    let err = |a: usize, b: usize| (results[a].psi - results[b].psi).abs();
    assert!(err(2, 3) < err(0, 3));
    assert!(err(2, 3) < 0.008);
    Ok(())
}
#[test]
fn rays_and_reference() -> anyhow::Result<()> {
    let mut p = Project::new_room("Kontrolle", 5., 4., 3.)?;
    let c = &mut p.cases[0];
    let mut a = Acoustics::default();
    a.source = [0.25, 0.5, 0.5];
    a.receiver = [0.75, 0.5, 0.5];
    a.absorption = [0.18; 7];
    a.ceiling = [0.18; 7];
    a.floor = [0.18; 7];
    a.rays = 4096;
    c.sound = a;
    let d = acoustic::calculate(c, 0, &Cancel::default())?;
    let direct = &d.paths[0];
    assert!((direct.arrival_ms - 2500. / 343.).abs() < 1e-9);
    let analytic = (2.5f64.powi(2) + 3f64.powi(2)).sqrt();
    assert!(
        d.paths
            .iter()
            .any(|v| v.via.is_some() && (v.length - analytic).abs() < 1e-7)
    );
    let count = d.paths.len();
    assert_eq!(count, 7);
    let h = &d.bands[3];
    assert!(h.air.is_none() && h.impact.is_none());
    let mean_abs = 0.18 * (2. * (5. * 4. + 5. * 3. + 4. * 3.) - 0.4 * 3.);
    let eyring = 0.161 * 60. / (-94. * (1.0_f64 - mean_abs / 94.).ln());
    let result = h.rt.unwrap();
    println!("Shoebox · Eyring={eyring:.6} s · ray T30={result:.6} s · paths={count}");
    assert!((result - eyring).abs() < 0.12 * eyring);
    let mut last = None;
    for n in [256, 1024, 4096] {
        p.cases[0].optics.bounces = 0;
        p.cases[0].optics.rays = n;
        p.cases[0].optics.sky_lux = 10000.;
        p.cases[0].optics.sun_lux = 0.;
        p.cases[0].optics.resolution = 8;
        let m = light::calculate(&p, &p.cases[0], 0, &Cancel::default())?;
        let mean = m.total.stats().1;
        println!("Daylight · rays={n} · mean={mean:.6} lx");
        if n == 4096 {
            let diff: f64 = mean - last.unwrap_or(0.);
            assert!(diff.abs() < mean * 0.1);
        }
        last = Some(mean);
    }
    Ok(())
}
#[test]
fn window_edge_and_weather_dependency() -> anyhow::Result<()> {
    let mut p = Project::sample();
    let c = &mut p.cases[1];
    c.fabric.edge_auto = true;
    c.fabric.psi = 0.17;
    let a = c.edge_length();
    let m = thermal::heat(c)?;
    c.model.resize(21, 2.1, 0.85)?;
    assert!((c.edge_length() - a + 0.2).abs() < 1e-8);
    let b = thermal::heat(c)?;
    assert!((b.h - m.h + 0.2 * c.fabric.psi + 0.15 * (c.fabric.uw - c.fabric.u())).abs() < 1e-8);
    let mut s = Study::new(p);
    s.preset()?;
    s.project.site.city = "Test".into();
    assert!(s.output(Method::Energy).is_none());
    assert!(s.output(Method::Bridge).is_some());
    assert!(s.output(Method::Sound).is_some());
    Ok(())
}
#[test]
fn long_series() -> anyhow::Result<()> {
    let mut p = Project::new_room("30 Jahre", 4., 5., 3.)?;
    let mut w = Weather::example();
    let mut h = w.hours[0].clone();
    h.time = "1990-01-01T01:00:00Z".parse()?;
    h.t = 18.;
    h.wind = 2.;
    h.rain = 0.25;
    h.rh = 60.;
    h.ghi = Some(0.);
    h.dni = Some(0.);
    h.dhi = Some(0.);
    w.hours.clear();
    let end = "2020-01-01T00:00:00Z".parse::<chrono::DateTime<chrono::Utc>>()?;
    while h.time <= end {
        w.hours.push(h.clone());
        h.time += chrono::Duration::hours(1)
    }
    w.validate()?;
    let a = w.aggregate(&p.cases[0].moisture);
    assert_eq!(a.len(), 360);
    let n = w.hours.len();
    assert_eq!(n, 262968);
    let bytes = w.csv(0, n)?;
    p.weather = Weather::from_csv("synthetic", &bytes)?;
    p.weather_site = p.weather_key();
    let energy = energy::calculate(&p, &p.cases[0], &Cancel::default())?;
    assert_eq!(energy.hours, n);
    assert_eq!(energy.monthly.len(), 360);
    println!(
        "30 years · {n} h · {} months · {:.5e} Wh",
        a.len(),
        energy.imbalance_wh
    );
    Ok(())
}
#[test]
#[ignore = "uses the existing local three-year reference, without changing it"]
fn era5_archive() -> anyhow::Result<()> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../Hygro3D/fixtures/Bozen-ERA5-2020-2022.csv");
    let mut p = Project::sample();
    p.weather = Weather::from_csv("ERA5 2020–2022", &store::read(&source, 128)?)?;
    p.weather_site = p.weather_key();
    let months = p.weather.aggregate(&p.cases[0].moisture);
    let e = energy::calculate(&p, &p.cases[0], &Cancel::default())?;
    println!(
        "ERA5 · {} hours · {} zones · {} months · heating {:.2} kWh · residual {:.4e} Wh",
        e.hours,
        e.zones.len(),
        e.monthly.len(),
        e.heat,
        e.imbalance_wh
    );
    assert_eq!(months.len(), 36);
    assert_eq!(e.zones.len(), 9);
    assert!(e.imbalance_wh < 1.);
    Ok(())
}
