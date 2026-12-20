use kionov_buildingphysics::{
    engine::{Cancel, energy, light},
    model::*,
    store,
    study::Study,
    weather::Weather,
};
use std::f64::consts::PI;

/// Uniform sky, zero interreflection, vertical rectangular opening. Independent
/// integration of L cos(theta) cos(phi) / r² over the visible aperture.
#[test]
fn diffuse_aperture() -> anyhow::Result<()> {
    let mut p = Project::new_room("Kontrollraum", 5., 5., 3.)?;
    p.site.oriented = true;
    let c = &mut p.cases[0];
    c.optics.sun_lux = 0.;
    c.optics.sky_lux = 12000.;
    c.optics.workplane = 0.8;
    c.optics.transmittance = 0.7;
    c.optics.bounces = 0;
    c.optics.rays = 8192;
    c.optics.resolution = 5;
    c.usage.shade = 0.;
    let res = light::calculate(&p, &p.cases[0], 0, &Cancel::default())?;
    let mut expected = 0.;
    let mut max_error = 0.0_f64;
    let mut sq = 0.;
    for y in 0..5 {
        let d = 4.5 - y as f64;
        for x in 0..5 {
            let xp = x as f64 + 0.5;
            // Built-in rectangular test room has its window at y=5,
            // x in [1.5, 3.5], z in [0.9, 2.4]. Integrate z analytically,
            // then the horizontal coordinate by the antiderivative atan.
            let term = |height: f64| {
                let a = (d * d + height * height).sqrt();
                d / (2. * a) * (((3.5 - xp) / a).atan() - ((1.5 - xp) / a).atan())
            };
            let exact = 0.7 * 12000. / PI * (term(0.1) - term(1.6));
            let value = res.total.values[5 * y + x].unwrap();
            let err = (value - exact).abs();
            sq += err * err;
            max_error = max_error.max(err);
            expected += exact;
        }
    }
    expected /= 25.;
    let mean = res.total.stats().1;
    println!(
        "Aperture closed form {expected:.5} lx · tracing {mean:.5} lx · RMSE {:.4} lx · Max {max_error:.4} lx",
        (sq / 25.).sqrt()
    );
    assert!(
        (mean - expected).abs() < 2.5
            && max_error < 14.
            && res.direct.stats().2 == 0.
            && res.reflected.stats().2 == 0.
    );
    Ok(())
}

#[test]
fn zone_against_closed_form() -> anyhow::Result<()> {
    let mut p = Project::new_room("Bilanz", 5., 4., 3.)?;
    p.site.oriented = true;
    p.weather = Weather::example();
    p.weather_site = p.weather_key();
    for hour in &mut p.weather.hours {
        hour.t = 0.;
        hour.rh = 40.;
        hour.ghi = Some(0.);
        hour.dhi = Some(0.);
        hour.dni = Some(0.);
    }
    let c = &mut p.cases[0];
    c.fabric.psi = 0.;
    c.fabric.chi = 0.;
    let u = &mut c.usage;
    u.start_hour = 0;
    u.end_hour = 24;
    u.air_change = 0.3;
    u.night_air = 0.;
    u.recovery = 0.;
    u.occupancy = 2.;
    u.watt_per_m2 = 0.;
    u.ground = 0.;
    u.heat = 20.;
    u.start_t = 20.;
    u.free_floating = false;
    let ua = c.fabric.u() * 51.
        + c.fabric.uw * 3.
        + 20. * (c.fabric.floor_u + c.fabric.roof_u)
        + 0.335 * 60. * 0.3;
    let exact = (ua * 20. - 150.) * 24. / 1000.;
    let e = energy::calculate(&p, &p.cases[0], &Cancel::default())?;
    let co2 = 420. + 2. * 18000. / 60. / 0.3 * (1. - (-24.0_f64 * 0.3).exp());
    println!(
        "24h · analytic heating {exact:.8} kWh · simulated {:.8} kWh · CO₂ {co2:.4} ppm",
        e.heat
    );
    assert!(
        (e.heat - exact).abs() < 1e-8 && e.cool < 1e-12 && (e.zones[0][23].co2 - co2).abs() < 1e-6
    );
    Ok(())
}

#[test]
fn atomic_write_recovery() -> anyhow::Result<()> {
    use std::io::Write;
    let d = std::path::Path::new("target").join(format!("atomic-{}", store::unique()));
    std::fs::create_dir_all(&d)?;
    let path = d.join("Prüfung à.kionovbp");
    let s = Study::sample();
    s.save(&path)?;
    let original = store::file_hash(&path)?;
    let fail = store::atomic_file(&path, |w| {
        w.write_all(b"partial output")?;
        anyhow::bail!("interrupted")
    });
    assert!(fail.is_err());
    assert_eq!(original, store::file_hash(&path)?);
    assert_eq!(Study::open(&path)?.project.name, s.project.name);
    assert_eq!(d.read_dir()?.count(), 1);
    std::fs::remove_file(path)?;
    std::fs::remove_dir(d)?;
    Ok(())
}

#[test]
fn free_cooling_convergence() -> anyhow::Result<()> {
    let mut p = Project::new_room("Freie Auskühlung", 5., 4., 3.)?;
    p.weather = Weather::example();
    p.weather_site = p.weather_key();
    for hour in &mut p.weather.hours {
        hour.t = 0.;
        hour.rh = 40.;
        hour.ghi = Some(0.);
        hour.dhi = Some(0.);
        hour.dni = Some(0.);
    }
    let c = &mut p.cases[0];
    c.fabric.psi = 0.;
    c.fabric.chi = 0.;
    let u = &mut c.usage;
    u.air_change = 0.;
    u.night_air = 0.;
    u.occupancy = 0.;
    u.watt_per_m2 = 0.;
    u.ground = 0.;
    u.start_t = 20.;
    u.free_floating = true;
    u.capacity = 150.;
    let ua = c.fabric.u() * 51. + c.fabric.uw * 3. + 20. * (c.fabric.floor_u + c.fabric.roof_u);
    let capacity = 150. * 20. / 3.6 + 0.335 * 60.;
    let exact = 20. * (-24. * ua / capacity).exp();
    let mut previous = 1e9;
    for steps in [1, 2, 4, 8] {
        p.cases[0].energy_steps = steps;
        let e = energy::calculate(&p, &p.cases[0], &Cancel::default())?;
        let value = e.zones[0].last().unwrap().air;
        let diff = (value - exact).abs();
        println!(
            "dt {} min · T(24) {value:.6} °C · exact {exact:.6} °C · error {diff:.6} K",
            60. / steps as f64
        );
        assert!(
            diff < previous * 0.55
                && e.hours == 24
                && e.free_zone_hours == 24
                && e.heat == 0.
                && e.cool == 0.
        );
        previous = diff;
    }
    assert!(previous < 0.05);
    Ok(())
}

#[test]
fn block_and_shared_contacts() -> anyhow::Result<()> {
    use kionov_buildingphysics::engine::{acoustic, thermal};
    let mut p = Project::new_block("Bürogebäude", 5., 4., 3., 3, 2)?;
    p.weather = Weather::example();
    p.weather_site = p.weather_key();
    let c = &mut p.cases[1];
    c.sound = Acoustics::default();
    let m = &c.model;
    assert_eq!(m.zones.len(), 6);
    assert_eq!(m.horizontal.len(), 9);
    assert_eq!(m.faces.iter().filter(|f| !f.outside()).count(), 4);
    assert_eq!(m.openings().count(), 6);
    let h = thermal::heat(c)?;
    assert_eq!(h.openings, 18.);
    assert_eq!(h.envelope, 348.);
    let a = acoustic::calculate(c, 0, &Cancel::default())?;
    assert_eq!(a.adjacent, Some(1));
    assert_eq!(a.above, Some(3));
    let result = energy::calculate(&p, &p.cases[1], &Cancel::default())?;
    assert_eq!(result.zones.len(), 6);
    assert!(result.imbalance_wh < 1e-4);
    println!(
        "Generated block · 6 zones · envelope {:.2} m² · heat {:.4} kWh · residual {:.4e} Wh",
        h.envelope, result.heat, result.imbalance_wh
    );
    Ok(())
}
