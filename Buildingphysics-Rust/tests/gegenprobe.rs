use kionov_buildingphysics::{
    engine::{Cancel, acoustic, thermal},
    model::Project,
};

fn check(key: &str, v: f64, reference: f64) {
    println!("{key} actual {v:.9} reference {reference:.9}");
    assert!((v - reference).abs() < 1e-8, "{key}");
}

#[test]
fn single_layer_box() -> anyhow::Result<()> {
    let mut c = Project::new_room("Box", 5., 4., 3.)?.cases.remove(0);
    let f = &mut c.fabric;
    f.strip = None;
    f.layers.truncate(1);
    f.layers[0].mm = 200.;
    f.layers[0].conductivity = 0.5;
    f.rsi = 0.13;
    f.rse = 0.04;
    f.inside = 20.;
    f.outside = 0.;
    f.psi = 0.;
    f.chi = 0.;
    f.floor_u = 0.2;
    f.roof_u = 0.1;
    f.uw = 1.2;
    let h = thermal::heat(&c)?;
    check("U", h.u, 1. / 0.57);
    check("flux", h.flux, 20. / 0.57);
    check("outside_surface", h.interfaces[0], 0.8 / 0.57);
    check("inside_surface", h.interfaces[1], 20. - 2.6 / 0.57);
    check("opaque", h.opaque, 51.);
    check("envelope", h.envelope, 94.);
    check("H", h.h, 51. / 0.57 + 3.6 + 6.);
    Ok(())
}

#[test]
fn acoustic_energy_and_time() -> anyhow::Result<()> {
    let c = Project::sample().cases.remove(0);
    let s = acoustic::calculate(&c, 3, &Cancel::default())?;
    let d = s
        .source
        .iter()
        .zip(s.receiver)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f64>()
        .sqrt();
    let direct = s.paths.iter().find(|p| p.via.is_none()).unwrap();
    check("direct_ms", direct.arrival_ms, d / 0.343);
    check(
        "direct_dB",
        direct.strength_db,
        -10. * (4. * std::f64::consts::PI * d * d).log10(),
    );
    for b in &s.bands {
        check("Sabine", b.diffuse_s, 0.161 * s.volume / b.area);
        let x = b.plant_air.unwrap();
        let y = b.plant_solid.unwrap();
        check(
            "plant",
            b.plant.unwrap(),
            x.max(y) + 10. * (1. + 10f64.powf(-0.1 * (x - y).abs())).log10(),
        );
        check("paths", b.path_share.unwrap().iter().sum(), 1.);
    }
    Ok(())
}

#[test]
fn directional_weather() {
    let mut hour = Project::sample().weather.hours.remove(0);
    hour.rain = 5.;
    hour.wind = 4.;
    hour.direction = 270.;
    hour.wdr_mm = None;
    check("rain windward", hour.rain_load(270., 1., 0.5), 2.);
    check("rain oblique", hour.rain_load(330., 1., 0.5), 1.);
    check("rain sheltered", hour.rain_load(90., 1., 0.5), 0.);
    hour.wdr_mm = Some(0.7);
    check("measured override", hour.rain_load(90., 1., 0.5), 0.7);
    hour.dni = Some(800.);
    hour.ghi = Some(740.);
    hour.dhi = Some(100.);
    let sun = glam::DVec3::new(0.6, 0., 0.8);
    check("east solar", hour.solar_vertical(sun, 90.), 604.);
    check("west solar", hour.solar_vertical(sun, 270.), 124.);
}

#[test]
fn facade_transmission_and_absorption() -> anyhow::Result<()> {
    let mut c = Project::new_room("Facade", 5., 4., 3.)?.cases.remove(0);
    c.fabric.layers.last_mut().unwrap().finish = None;
    assert!(acoustic::calculate(&c, 0, &Cancel::default()).is_err());
    let a = &mut c.sound;
    a.provenance = "Analytischer Kontrollraum, synthetische Eingaben".into();
    a.absorption = [0.1; 7];
    a.ceiling_fraction = 1.;
    a.ceiling = [0.6; 7];
    a.floor = [0.2; 7];
    a.partition = [50.; 7];
    a.glazing = [30.; 7];
    a.lining_db = 0.;
    a.glass_db = 0.;
    a.flank = None;
    a.flank_db = 60.;
    a.path_delta = [0.; 4];
    a.present = [true; 7];
    a.outside = [70.; 7];
    let s = acoustic::calculate(&c, 0, &Cancel::default())?;
    let b = &s.bands[3];
    // 51 m² wall, 3 m² glazing and 20 m² each of floor and ceiling.
    check("absorption", b.area, 5.1 + 0.18 + 4. + 12.);
    let tau = (51e-5_f64 + 3e-3) / 54. + 1e-6;
    check("composite", b.composite.unwrap(), -10. * tau.log10());
    check(
        "indoor",
        b.outdoor.unwrap(),
        10. * (1e7 * tau * 54. / 21.28).log10(),
    );
    c.sound.present[0] = false;
    let missing = acoustic::calculate(&c, 0, &Cancel::default())?;
    assert!(
        missing
            .bands
            .iter()
            .all(|b| b.glass.is_none() && b.outdoor.is_none() && b.composite.is_none())
    );
    Ok(())
}
