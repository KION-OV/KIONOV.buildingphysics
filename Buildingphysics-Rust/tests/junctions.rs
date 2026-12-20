use kionov_buildingphysics::{
    engine::{thermal, thermal::junction_mesh::estimate},
    junctions::Rule,
    library::joints::{Body, Kind::*},
    model::*,
    study::Method,
};
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} <> {b}");
}
fn cube() -> Case {
    Case::new("Box", Model::room(5., 4., 3.).unwrap())
}
#[test]
fn cube_perimeter_and_balance() {
    let mut c = cube();
    let inv = c.junctions();
    assert!(inv.graph.issues.is_empty());
    assert_eq!(inv.open, 16);
    near(inv.graph.length(), 55.);
    let baseline = thermal::heat(&c).unwrap().h;
    c.fabric.edge_auto = true;
    c.fabric.psi = 0.9;
    c.fabric.chi = 0.22;
    c.bridges.active = true;
    assert!(thermal::heat(&c).is_err());
    for key in inv.keys {
        c.bridges.values.insert(
            key,
            Rule {
                source: "Test".into(),
                psi: 0.1,
            },
        );
    }
    near(thermal::heat(&c).unwrap().h, baseline + 5.5 + 0.22);
    let a = c.junctions();
    near(a.soil[0], 1.8);
    near(a.air[0], 3.7);
    c.model.resize(1, 1.2, 0.9).unwrap();
    near(c.bridge_h().unwrap(), 5.34 + 0.22);
    c.fabric.layers[0].mm += 1.;
    assert!(c.bridge_h().is_err());
}
#[test]
fn two_floors_and_partitions() {
    let p = Project::new_block("B", 5., 4., 3., 2, 2).unwrap();
    let c = &p.cases[0];
    let inv = c.junctions();
    assert!(inv.graph.issues.is_empty());
    let len = |k| {
        inv.graph
            .lines
            .iter()
            .filter(|l| l.kind == k)
            .map(|l| l.metres)
            .sum::<f64>()
    };
    near(len(Corner), 24.);
    near(len(Partition), 12.);
    near(len(Slab), 28.);
    near(len(Ground), 28.);
    near(len(Roof), 28.);
    near(len(Reentrant), 0.);
    near(inv.graph.length(), 148.);
}
#[test]
fn split_window_and_threshold() {
    let mut c = cube();
    let mut f = c.model.faces[2].clone();
    let mut b = f.clone();
    f.b.x = 2.5;
    b.a.x = 2.5;
    f.openings[0].a.x = 2.5;
    b.openings[0].b.x = 2.5;
    c.model.faces[2] = f;
    c.model.faces.push(b);
    near(c.junctions().graph.length(), 55.);
    for o in c.model.faces.iter_mut().flat_map(|f| &mut f.openings) {
        o.kind = "door".into();
        o.sill = 0.;
    }
    let g = c.junctions().graph;
    near(g.length(), 53.);
    assert_eq!(g.lines.iter().filter(|l| l.kind == Threshold).count(), 1);
}
#[test]
fn gable_exact_integrals() {
    let r = Body {
        id: "r".into(),
        name: "R".into(),
        kind: "roof".into(),
        floor: Some(0),
        z: 3.,
        depth: 0.3,
        ring: vec![[0., 0.], [5., 0.], [5., 4.], [0., 4.]],
        holes: vec![],
        pitch: 45.,
        normal: [0., 1.],
        ridge: 2.,
        area: 20. * 2f64.sqrt(),
    };
    near(r.extra([0., 0.], [0., 4.], 3.), 4.);
    near(
        r.volume([[0., 0.], [5., 0.], [5., 4.]], 0.) + r.volume([[0., 0.], [0., 4.], [5., 4.]], 0.),
        80.,
    );
    let mut c = cube();
    c.model.shell.bodies.push(r);
    c.model.shell.boundary.insulated_roof = Some("r".into());
    near(
        c.junctions()
            .graph
            .lines
            .iter()
            .filter(|l| l.kind == Roof)
            .map(|l| l.metres)
            .sum(),
        10. + 8. * 2f64.sqrt(),
    );
}
#[test]
fn plan_l_shape() {
    let p = Project::from_plan(include_bytes!("../Beispiel/Plan/Stand-2.bp-plan.json")).unwrap();
    let c = &p.cases[0];
    let g = c.junctions().graph;
    println!(
        "Plan {} lines, {} m, {:?}",
        g.lines.len(),
        g.length(),
        g.issues
    );
    assert!(g.issues.is_empty());
    for (k, n) in [
        (Corner, 10),
        (Reentrant, 2),
        (Head, 15),
        (Jamb, 30),
        (Sill, 15),
        (Threshold, 1),
        (DoorJamb, 2),
    ] {
        assert_eq!(g.lines.iter().filter(|v| v.kind == k).count(), n, "{k:?}");
    }
    for k in [Roof, Ground, Slab, Threshold, Partition] {
        println!(
            "{k:?} {}",
            g.lines
                .iter()
                .filter(|v| v.kind == k)
                .map(|l| l.metres)
                .sum::<f64>()
        );
    }
    for k in [Roof, Slab] {
        near(
            g.lines
                .iter()
                .filter(|v| v.kind == k)
                .map(|l| l.metres)
                .sum(),
            40.,
        );
    }
    near(
        g.lines
            .iter()
            .filter(|v| matches!(v.kind, Ground | Threshold))
            .map(|l| l.metres)
            .sum(),
        40.,
    );
    for k in [Corner, Reentrant, Partition, Roof] {
        let e = g
            .lines
            .iter()
            .filter(|l| l.kind == k)
            .find_map(|l| estimate(c, l))
            .unwrap();
        println!("{k:?} {e:?}");
        assert!(e.imbalance < 1e-5 && e.delta.abs() < 0.03);
    }
}
#[test]
fn corner_symmetry_and_refresh() {
    let c = cube();
    let g = c.junctions().graph;
    let l = &g.lines[0];
    let m = estimate(&c, l).unwrap();
    println!("corner {m:?}");
    assert!(m.factor > 0. && m.factor < 1. && m.delta.abs() < 0.01 && m.imbalance < 1e-6);
    let d = c.fabric.layers.iter().map(|l| l.mm * 0.001).sum::<f64>();
    near(m.l2d - m.psi, (2. + d) * c.fabric.u());
    let mut p = Project::new_room("P", 5., 4., 3.).unwrap();
    let stamp = Method::Heat.stamp(&p, 0, 0);
    p.cases[0].bridges.active = true;
    assert_ne!(stamp, Method::Heat.stamp(&p, 0, 0));
}

#[test]
fn assigned_lines_honour_soil_and_unheated_zone() {
    use kionov_buildingphysics::{
        engine::{Cancel, energy},
        weather::Weather,
    };
    let mut p = Project::new_room("Balance", 5., 4., 3.).unwrap();
    p.weather = Weather::example();
    p.weather_site = p.weather_key();
    for h in &mut p.weather.hours {
        h.t = 0.;
        h.rh = 60.;
        h.dni = Some(0.);
        h.ghi = Some(0.);
        h.dhi = Some(0.);
    }
    let c = &mut p.cases[0];
    c.usage.ground = 10.;
    c.usage.occupancy = 0.;
    c.usage.watt_per_m2 = 0.;
    c.usage.air_change = 0.;
    let calc = |p: &Project| energy::calculate(p, &p.cases[0], &Cancel::default()).unwrap();
    let base = calc(&p);
    let c = &mut p.cases[0];
    c.fabric.psi = 1.;
    c.fabric.edge_auto = true;
    c.bridges.active = true;
    for key in c.junctions().keys {
        c.bridges.values.insert(
            key,
            Rule {
                source: "TEST".into(),
                psi: 0.1,
            },
        );
    }
    let r = calc(&p);
    near(r.heat - base.heat, (1.8 * 10. + 3.7 * 20.) * 24. / 1000.);
    let c = &mut p.cases[0];
    c.bridges.active = false;
    c.model
        .shell
        .boundary
        .unheated
        .insert(c.model.zones[0].id.clone());
    let free = calc(&p);
    near(free.heating_area, 0.);
    near(free.heat, 0.);
    near(free.cool, 0.);
}
#[test]
fn profile_edit_invalidates_scheduled_heat() {
    let mut p =
        Project::from_plan(include_bytes!("../Beispiel/Plan/Stand-2.bp-plan.json")).unwrap();
    let c = &mut p.cases[0];
    c.bridges.active = true;
    for key in c.junctions().keys {
        c.bridges.values.insert(
            key,
            Rule {
                source: "TEST".into(),
                psi: 0.02,
            },
        );
    }
    assert!(c.checked_lines().is_ok());
    let old = Method::Heat.stamp(&p, 0, 0);
    let c = &mut p.cases[0];
    let id = c.parts.assignments["I-7"].clone();
    c.parts.products.get_mut(&id).unwrap().part.layers[0].mm += 1.;
    assert!(c.checked_lines().is_err());
    assert_ne!(old, Method::Heat.stamp(&p, 0, 0));
}
