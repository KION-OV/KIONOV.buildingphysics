use super::*;
fn local(t: f64, r: f64) -> Local {
    Local {
        conserved: [0.; 2], // no storage projection in these constitutive tests
        t,
        pressure: r * saturation(t),
        suction: -KELVIN * r.ln(),
        k: 0.,
        potential: 0.,
        vapor: 1e-10,
        lambda: 0.1,
    }
}
fn close(a: f64, b: f64, s: f64) {
    assert!((a - b).abs() <= s, "{a:.15e} vs {b:.15e}, tolerance {s}");
}
#[test]
fn isothermal_and_isohumid_film() {
    for s in [Variant::SurfaceLow, Variant::SurfaceHigh] {
        let a = local(23., 0.9);
        let b = local(23., 0.5);
        let f = s.split("CS", a);
        let g = 5e-9;
        let z = correction(a, b.t, b.pressure, KELVIN, g, f, 0.);
        close(z[0] + z[1], 0., 1e-20);
        assert!(z[0] > 0.);
        let c = local(13., 0.9);
        let y = correction(a, c.t, c.pressure, KELVIN, g, f, 0.);
        close(y[0], 0., 1e-20);
        assert!(y[1] < 0.);
        assert_eq!(s.split("MW", a), 0.);
        assert_eq!(s.split("WF", a), f);
    }
}
#[test]
fn phase_and_mixing_suction_derivatives() {
    let a = local(23., 0.4);
    for r in [0.2, 0.65, 0.999] {
        let b = local(17., r);
        for (f, k) in [(0.23, 0.), (0., 2.8e-4)] {
            let at = |s: f64| {
                correction(
                    a,
                    b.t,
                    saturation(b.t) * (-s / KELVIN).exp(),
                    KELVIN,
                    2e-8,
                    f,
                    k,
                )
            };
            let d = at(b.suction)[2];
            let j = |s: f64| {
                let v = at(s);
                v[0] + v[1]
            };
            close((j(b.suction + 100.) - j(b.suction - 100.)) / 200., d, 1e-22);
        }
    }
}
#[test]
fn air_equals_opposed_moist_enthalpies() {
    let w = |f: Local| 0.622 * f.pressure / (101325. - f.pressure);
    let h = |f: Local| 1005. * f.t + w(f) * (LATENT + CV * f.t);
    let k = 1.2e-5;
    let a = local(25., 0.45);
    let b = local(15., 0.98);
    for (x, y) in [(a, b), (b, a), (a, a)] {
        let [_, v, _, q] = correction(x, y.t, y.pressure, KELVIN, 0., 0., k);
        close(v, k * (w(x) - w(y)), 1e-18);
        close(
            q + v * (LATENT + CV * upwind(v, x.t, y.t)),
            k * (h(x) - h(y)),
            1e-14,
        );
    }
    assert_eq!(Variant::AirHigh.mixing("CS"), 0.);
    assert_eq!(Variant::AirHigh.mixing("WF"), 0.);
}
#[test]
fn symmetric_wet_contact() {
    let dry = local(20., 0.1);
    let wet = local(20., 0.98);
    for s in [Variant::ContactLow, Variant::ContactHigh] {
        assert_eq!(s.contact(wet, dry), s.contact(dry, wet));
        for (a, b) in s.contact(dry, dry).into_iter().zip(s.contact(wet, wet)) {
            assert!(a > b && b > 0.);
        }
    }
    assert_eq!(Variant::Base.contact(wet, dry), [0.; 2]);
}
#[test]
fn junction_reverses_and_respects_foil() -> anyhow::Result<()> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.gravity = false;
    p.is_3d = false;
    p.axes = [vec![0., 0.005, 0.010, 0.015], vec![0., 1.], vec![0., 1.]];
    p.cells = vec![Some(0), Some(1), Some(2)];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.materials = crate::validation::scale_materials()?;
    let mut d = Domain::new(&p, false)?;
    assert_eq!(d.variant, Variant::Base);
    let mut y = d.initial(23., 80.);
    y[2..].copy_from_slice(&d.initial(15., 70.)[2..]);
    d.reset_history(&y);
    let f = d.locals(&y);
    let e = *d.edges.iter().find(|e| e.a == 0 && e.b == 1).unwrap();
    let rev = Link {
        a: e.b,
        b: e.a,
        da: e.db,
        db: e.da,
        ..e
    };
    let barrier = Link {
        contact: [0., 1e12, 1e30],
        ..e
    };
    let fixed = d.flux(&barrier, f[0], f[1]);
    let base = d.flux(&e, f[0], f[1]);
    for s in [
        Variant::SurfaceLow,
        Variant::SurfaceHigh,
        Variant::ContactLow,
        Variant::ContactHigh,
        Variant::AirLow,
        Variant::AirHigh,
    ] {
        d.variant = s;
        let q = d.flux(&e, f[0], f[1]);
        let back = d.flux(&rev, f[1], f[0]);
        close(q[0], -back[0], 2e-13);
        close(q[1], -back[1], 1e-12);
        assert_ne!(base, q);
        assert_eq!(d.flux(&barrier, f[0], f[1]), fixed);
    }
    Ok(())
}

#[test]
fn match_independently_integrated_gas_and_film_corrections() -> anyhow::Result<()> {
    // Match the thermal and mass correction, subtracting the independent
    // hydraulic law in each implementation. No wall measurement in this test.
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = false;
    p.gravity = false;
    p.physics = crate::project::Physics {
        faces: true,
        thermal: true,
        kelvin: true,
    };
    p.axes = [vec![0., 0.014, 0.04], vec![0., 1.], vec![0., 1.]];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.materials = crate::validation::scale_materials()?;
    let mut n = 0;
    for m in 0..3 {
        p.cells = vec![Some(m), Some(m)];
        let mut d = Domain::new(&p, false)?;
        let mut ref_q = [0.; 2];
        let mut input =
            csv::Reader::from_reader(include_bytes!("struktur-becher/pairs.csv").as_slice());
        for row in input.records() {
            let r = row?;
            let props = &d.materials[m];
            if r[0] != props.spec.name {
                continue;
            }
            let val = |i: usize| r[i].parse::<f64>().unwrap();
            let cell = |t: f64, phi: f64| {
                let suction = -d.kelvin(t) * phi.ln();
                let w = props.storage(suction);
                let (kv, kl) = d.transport(t);
                Local {
                    conserved: [w, 0.],
                    t,
                    pressure: phi * saturation(t),
                    suction,
                    k: kl * props.branch_k(w, false, false),
                    vapor: kv * props.vapor(w),
                    potential: props.potential(suction),
                    lambda: props.spec.lambda_at(t, w, phi),
                }
            };
            let (a, b) = (cell(val(3), val(4)), cell(val(5), val(6)));
            let mut e = d.edges[0];
            if &r[1] == "foil" {
                e.contact = [0., 37.52430654660913 / crate::material::DELTA_AIR, 1e30];
            }
            d.variant = Variant::Base;
            let base = d.flux(&e, a, b);
            d.variant = if val(2) == 0. {
                ref_q = [val(14), val(19)];
                Variant::Base
            } else if val(2) < 0.2 {
                Variant::SurfaceLow
            } else {
                Variant::SurfaceHigh
            };
            let trial = d.flux(&e, a, b);
            close(trial[0] - base[0], val(14) - ref_q[0], 1e-18);
            close((trial[1] - base[1]) * MEGA, val(19) - ref_q[1], 1e-10);
            n += 1;
        }
    }
    assert_eq!(n, 45);
    Ok(())
}
