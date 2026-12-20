use kionov_buildingphysics::{
    engine::{Cancel, acoustic, energy, light, thermal},
    model::*,
    weather::Weather,
};
fn eq(v: f64, r: f64, e: f64) {
    assert!((v - r).abs() < e, "{v} vs {r}, tol {e}");
}
#[test]
fn mesh_series() -> anyhow::Result<()> {
    let mut c = Project::sample().cases.remove(0);
    for spatial in [false, true] {
        c.detail.three_d = spatial;
        c.detail.refine = false;
        for n in [6, 12, 24, 36, 48, 54, 60] {
            c.detail.resolution = n;
            let b = thermal::bridge(&c, &Cancel::default())?;
            let f = b.field;
            println!(
                "mesh {} {n} {:?} {} {:.8} {:.8} {:.7} {:.3e}",
                if spatial { 3 } else { 2 },
                f.shape(),
                f.t.len(),
                b.psi,
                b.chi.unwrap_or(0.),
                f.surface_min,
                (f.q_inner - f.q_outer).abs()
            );
            eq(f.q_inner, f.q_outer, 2e-6);
        }
    }
    Ok(())
}
#[test]
fn substitution() -> anyhow::Result<()> {
    let mut c = Project::sample().cases.remove(0);
    let f = &mut c.fabric;
    f.layers.truncate(1);
    f.layers[0].mm = 200.;
    f.layers[0].conductivity = 0.5;
    f.strip = None;
    f.rsi = 0.13;
    f.rse = 0.04;
    f.inside = 20.;
    f.outside = 0.;
    let d = &mut c.detail;
    d.width = 0.5;
    d.height = 0.5;
    d.end_insulation_mm = 0.;
    d.inserts.clear();
    d.strip_mm = 500.;
    d.strip_k = 1.;
    d.anchor_mm = 500.;
    d.anchor_k = 2.;
    d.three_d = true;
    for n in [6, 12, 24] {
        c.detail.resolution = n;
        let b = thermal::bridge(&c, &Cancel::default())?;
        eq(b.psi, 0.5 * (1. / 0.37 - 1. / 0.57), 1e-7);
        eq(b.chi.unwrap(), 0.25 * (1. / 0.27 - 1. / 0.37), 1e-7);
        eq(b.field.surface_min, 20. - 2.6 / 0.27, 1e-6);
        println!(
            "substitute {n} {:.8} {:.8} {:.7}",
            b.psi,
            b.chi.unwrap(),
            b.field.surface_min
        );
    }
    Ok(())
}
fn weather(p: &mut Project, t: f64) {
    p.weather = Weather::example();
    p.site.oriented = true;
    p.weather_site = p.weather_key();
    for h in &mut p.weather.hours {
        h.t = t;
        h.rh = 40.;
        h.ghi = Some(0.);
        h.dni = Some(0.);
        h.dhi = Some(0.);
    }
}
#[test]
fn coupled_rooms() -> anyhow::Result<()> {
    let mut p = Project::new_block("Pair", 5., 4., 3., 2, 1)?;
    weather(&mut p, 0.);
    let c = &mut p.cases[0];
    let f = &mut c.fabric;
    f.layers.truncate(1);
    f.layers[0].mm = 200.;
    f.layers[0].conductivity = 0.5;
    f.strip = None;
    f.rsi = 0.13;
    f.rse = 0.04;
    f.uw = 1.2;
    f.floor_u = 0.2;
    f.roof_u = 0.1;
    f.chi = 0.;
    f.psi = 0.;
    let u = &mut c.usage;
    u.start_t = 25.;
    u.capacity = 150.;
    u.free_floating = true;
    u.air_change = 0.;
    u.night_air = 0.;
    u.watt_per_m2 = 0.;
    u.occupancy = 0.;
    u.ground = 0.;
    let mut other = u.clone();
    other.start_t = 15.;
    c.per_zone.insert(c.model.zones[1].id.clone(), other);
    let h = 39. / 0.57 + 3.6 + 6.;
    let g = 12. / (0.26 + 0.18 / 0.8);
    let capacity = 150. * 20. / 3.6 + 60. * 0.335;
    let mut last = f64::INFINITY;
    for steps in [1, 2, 4, 8] {
        p.cases[0].energy_steps = steps;
        let e = energy::calculate(&p, &p.cases[0], &Cancel::default())?;
        let mut max = 0f64;
        for i in 0..24 {
            let t = (i + 1) as f64;
            let mean = 20. * (-h * t / capacity).exp();
            let skew = 5. * (-(h + 2. * g) * t / capacity).exp();
            for (j, ref_t) in [mean + skew, mean - skew].iter().enumerate() {
                max = max.max((e.zones[j][i].air - ref_t).abs());
            }
        }
        println!("two rooms {steps} max {max:.8} K");
        assert!(max < last);
        last = max;
    }
    assert!(last < 0.08);
    Ok(())
}
#[test]
fn humidity_pulse() -> anyhow::Result<()> {
    let mut p = Project::new_room("Humidity", 5., 4., 3.)?;
    weather(&mut p, 20.);
    let c = &mut p.cases[0];
    let u = &mut c.usage;
    u.initial_rh = 40.;
    u.air_change = 0.5;
    u.night_air = 0.;
    u.heat = 20.;
    u.cool = 20.;
    u.start_t = 20.;
    u.occupancy = 2.;
    u.start_hour = 0;
    u.end_hour = 24;
    u.ground = 20.;
    let e = energy::calculate(&p, &p.cases[0], &Cancel::default())?;
    for i in 0..24 {
        let x = 1. - (-0.5 * ((i + 1) as f64)).exp();
        let z = &e.zones[0][i];
        eq(z.co2, 420. + 1200. * x, 1e-6);
        eq(z.rh, 40. + 100. * 100. / 30. / 17.28 * x, 0.08);
    }
    println!(
        "humidity {:.5} CO2 {:.5}",
        e.zones[0][23].rh, e.zones[0][23].co2
    );
    Ok(())
}
#[test]
fn solar_mask() -> anyhow::Result<()> {
    let mut p = Project::new_room("Solar", 5., 5., 3.)?;
    p.site.lat = 46.5;
    p.site.lon = 0.;
    p.site.north = 180.;
    p.site.utc_offset = 0.;
    p.site.oriented = true;
    let mut count = 0;
    for shade in [0., 0.5, 1.] {
        let c = &mut p.cases[0];
        c.usage.shade = shade;
        let l = &mut c.optics;
        l.day = 81;
        l.hour = 12.;
        l.sun_lux = 80000.;
        l.sky_lux = 0.;
        l.transmittance = 0.7;
        l.bounces = 0;
        l.workplane = 0.8;
        l.resolution = 5;
        l.rays = 32;
        let v = light::calculate(&p, &p.cases[0], 0, &Cancel::default())?;
        for j in 0..25 {
            let d = 4.5 - (j / 5) as f64;
            // At 12 UTC on day 81 the sun is still east of south. In the
            // rotated room the ray shifts left, admitting the right jamb.
            let hit = matches!(j % 5, 2 | 3) && d < 1.6;
            let expected = if hit {
                56000. * (1. - shade) * 43.5f64.to_radians().sin()
            } else {
                0.
            };
            let actual = v.direct.values[j].unwrap();
            if actual > 0. {
                count += 1;
            }
            eq(
                actual,
                expected,
                if expected == 0. {
                    1e-6
                } else {
                    0.015 * expected
                },
            );
        }
        println!("solar {shade} {:?}", v.direct.values[22]);
    }
    assert_eq!(count, 8);
    Ok(())
}
#[test]
fn transmission_paths() -> anyhow::Result<()> {
    let c = Project::sample().cases.remove(0);
    let stop = Cancel::default();
    let base = acoustic::calculate(&c, 3, &stop)?;
    for k in 0..4 {
        let mut b = c.clone();
        match k {
            0 => b.sound.lining_db += 10.,
            1 => b.sound.path_delta.iter_mut().for_each(|d| *d += 10.),
            2 => b.sound.silencer_db += 10.,
            _ => b.sound.structure.iter_mut().for_each(|d| *d += 10.),
        }
        let d = acoustic::calculate(&b, 3, &stop)?;
        for (x, y) in base.bands.iter().zip(d.bands.iter()) {
            let share = x.path_share.unwrap()[0];
            let delta = if k < 2 {
                y.air.unwrap() - x.air.unwrap()
            } else {
                x.plant.unwrap() - y.plant.unwrap()
            };
            let weight = match k {
                0 => share,
                1 => 1. - share,
                2 => 10f64.powf((x.plant_air.unwrap() - x.plant.unwrap()) / 10.),
                _ => 10f64.powf((x.plant_solid.unwrap() - x.plant.unwrap()) / 10.),
            };
            eq(delta, -10. * (1. - 0.9 * weight).log10(), 1e-8);
            if x.hz == 500 {
                println!("path {k} 500Hz {delta:.5} dB");
            }
        }
    }
    Ok(())
}
