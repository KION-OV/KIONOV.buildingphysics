use kionov_buildingphysics::{
    engine::{
        Cancel,
        joint_hygro::{self as ham, Settings, Status},
    },
    library::{
        components::Catalogue,
        joints::{Body, Kind::*},
    },
    model::*,
    store,
    study::Study,
    weather::Weather,
};
use serde_json::Value;
fn setup(c: &mut Case) -> anyhow::Result<()> {
    let lib = Catalogue::parse(include_bytes!("../fixtures/Tampere/Bibliothek.json")).unwrap();
    let mut b = c.parts.clone();
    for slot in c.model.slots() {
        let id = match slot.key.chars().next().unwrap() {
            'B' => "HAM-B",
            'D' => "H-D",
            _ => continue,
        };
        b.set(&slot.key, lib.iter().find(|p| p.part.id == id).unwrap())
            .unwrap();
    }
    c.set_parts(b)?;
    c.ham_details = Some(Settings {
        windows: true,
        frame: 0,
        base: true,
        cantilever: true,
        ..Default::default()
    });
    Ok(())
}
#[test]
fn hof_details() -> anyhow::Result<()> {
    let mut s = Study::sample();
    let root = store::local().join("tests").join(store::unique());
    let initial = ham::preview(&s.project, 0)?;
    assert_eq!(
        initial
            .rows
            .iter()
            .filter(|q| matches!(q.status, Status::Ready))
            .count(),
        12
    );
    setup(&mut s.project.cases[0])?;
    let a = ham::calculate(&s.project, 0, &root, &Cancel::default(), |_, _| {})?;
    println!("hof {} / {} {:?}", a.count(), a.rows.len(), root);
    for k in [Jamb, Head, Sill, Ground] {
        let mut n = 0;
        for r in a.rows.iter().filter(|q| q.line.kind == k) {
            let v = r
                .reading()
                .unwrap_or_else(|| panic!("{k:?} {:?}", r.status));
            assert!(v.balance_kg.abs() < 1e-5 && v.balance_j.abs() < 0.2);
            let p: Value = serde_json::from_slice(&std::fs::read(
                root.join(&v.run).join("input/project.hygro.json"),
            )?)?;
            let bc = p["overrides"].as_object().unwrap();
            assert_eq!(bc.values().any(|b| b["kind"] == "Fixed"), k == Ground);
            if k == Sill || k == Head {
                assert!(
                    bc.values().any(|b| b["kind"] == "Outdoor"
                        && b["tilt"] == if k == Head { 180. } else { 0. })
                );
            }
            n += 1;
        }
        assert_eq!(
            n,
            match k {
                Ground => 12,
                Jamb => 30,
                _ => 15,
            }
        );
    }
    s.accept_survey(a)?;
    s.save(&root.join("Details.kionovbp"))?;
    let mut s = Study::open(&root.join("Details.kionovbp"))?;
    assert!(s.survey(0).is_some());
    s.project.cases[0].ham_details.as_mut().unwrap().offset = 0.9;
    assert!(s.survey(0).is_none());
    assert!(
        ham::preview(&s.project, 0)?
            .rows
            .iter()
            .filter(|r| r.line.kind == Jamb)
            .all(|r| matches!(r.status, Status::Open(_)))
    );
    Ok(())
}
#[test]
fn balcony() -> anyhow::Result<()> {
    let mut p = Project::new_block("B", 5., 4., 3., 1, 2)?;
    p.weather = Weather::example();
    p.weather_site = p.weather_key();
    let c = &mut p.cases[0];
    setup(c)?;
    c.moisture.hours = 3;
    c.model.shell.levels = (0..2)
        .map(|i| kionov_buildingphysics::library::joints::Storey {
            id: format!("E{i}"),
            name: format!("E{i}"),
            z: i as f64 * 3.,
            clear: 3.,
            slab: 0.2,
            outline: vec![[0., 0.], [5., 0.], [5., 4.], [0., 4.]],
        })
        .collect();
    c.model.shell.bodies.push(Body {
        id: "B1".into(),
        kind: "slab".into(),
        name: "Balkon".into(),
        floor: None,
        z: 3.,
        depth: 0.2,
        ring: vec![[1., -1.68], [4., -1.68], [4., 1.], [1., 1.]],
        holes: vec![],
        pitch: 0.,
        normal: [0., 1.],
        ridge: 0.,
        area: 8.04,
    });
    let root = store::local().join("tests").join(store::unique());
    let a = ham::calculate(&p, 0, &root, &Cancel::default(), |_, _| {})?;
    let q = a.rows.iter().find(|q| q.line.kind == Balcony).unwrap();
    let r = q.reading().unwrap_or_else(|| panic!("{:?}", q.status));
    let v: Value = serde_json::from_slice(&std::fs::read(
        root.join(&r.run).join("input/project.hygro.json"),
    )?)?;
    assert!(
        (v["axes"][0]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_f64()
            .unwrap()
            - 2.86)
            .abs()
            < 1e-7
    );
    for tilt in [0., 90., 180.] {
        assert!(
            v["overrides"]
                .as_object()
                .unwrap()
                .values()
                .any(|b| b["kind"] == "Outdoor" && b["tilt"] == tilt)
        );
    }
    Ok(())
}

#[test]
fn linked_details_keep_assumptions_but_drop_stale_results() -> anyhow::Result<()> {
    use kionov_buildingphysics::library::components::Bindings;
    use serde_json::json;
    let dir = store::local().join("tests").join(store::unique());
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("Test.bp-plan.json");
    let mut plan: Value =
        serde_json::from_slice(include_bytes!("../fixtures/Plan-BZ-Synthetisch.json"))?;
    plan["meta"] = json!({"uid":"test-sections","project":"Hof","code":"BP"});
    plan["commit"] = json!({"number":1});
    let catalog = Catalogue::parse(include_bytes!("../fixtures/Tampere/Bibliothek.json")).unwrap();
    let mut b = Bindings::default();
    for q in Study::sample().case().model.slots() {
        let id = match q.key.chars().next().unwrap() {
            'W' => "H-W1",
            'B' => "HAM-B",
            _ => continue,
        };
        b.set(&q.key, catalog.iter().find(|r| r.part.id == id).unwrap())
            .unwrap();
    }
    plan["parts"] = json!(b);
    std::fs::write(&path, serde_json::to_vec(&plan)?)?;
    let mut s = Study::open(&path)?;
    s.project.site.oriented = true;
    s.project.weather = Weather::example();
    s.project.weather_site = s.project.weather_key();
    let c = &mut s.project.cases[0];
    c.moisture.hours = 3;
    c.ham_details = Some(Settings {
        windows: true,
        frame: 0,
        base: true,
        ..Default::default()
    });
    let first = ham::calculate(&s.project, 0, &dir, &Cancel::default(), |_, _| {})?;
    assert_eq!(first.count(), 84);
    let stamp = first.stamp.clone();
    s.accept_survey(first)?;
    b.set(
        "W-2",
        catalog.iter().find(|r| r.part.id == "HAM-A2").unwrap(),
    )
    .unwrap();
    plan["commit"]["number"] = json!(2);
    plan["parts"] = json!(b);
    std::fs::write(&path, serde_json::to_vec(&plan)?)?;
    assert!(s.refresh()?);
    assert!(s.survey(0).is_none());
    assert!(s.case().ham_details.as_ref().unwrap().windows);
    let next = ham::calculate(&s.project, 0, &dir, &Cancel::default(), |_, _| {})?;
    assert_ne!(stamp, next.stamp);
    assert_eq!(next.count(), 84);
    let read = next
        .rows
        .iter()
        .find(|r| r.line.kind == Jamb && r.line.parts[0] == "W-2")
        .unwrap()
        .reading()
        .unwrap();
    let input: Value = serde_json::from_slice(&std::fs::read(
        dir.join(&read.run).join("input/project.hygro.json"),
    )?)?;
    assert!(
        input["materials"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["name"].as_str().unwrap().contains("FI A2"))
    );
    Ok(())
}
