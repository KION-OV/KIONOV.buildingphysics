use kionov_buildingphysics::{
    engine::{
        Cancel,
        joint_hygro::{self as ham, Status},
    },
    library::joints::Kind::*,
    store,
};
#[test]
fn all_120_with_synthetic_details() -> anyhow::Result<()> {
    let s = ham::complete_example()?;
    let survey = ham::preview(&s.project, 1)?;
    for r in &survey.rows {
        if !matches!(r.status, Status::Ready) {
            println!("{:?} {:?}", r.line.parts, r.status)
        }
    }
    assert_eq!(
        survey
            .rows
            .iter()
            .filter(|r| matches!(r.status, Status::Ready))
            .count(),
        120
    );
    let root = store::local().join("tests").join(store::unique());
    let result = ham::calculate(&s.project, 1, &root, &Cancel::default(), |_, _| {})?;
    println!("{root:?}");
    for (k, n) in [
        (Partition, 11),
        (Roof, 10),
        (DoorHead, 1),
        (DoorJamb, 2),
        (Threshold, 1),
    ] {
        let rows = result
            .rows
            .iter()
            .filter(|r| r.line.kind == k)
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), n);
        for r in rows {
            let v = r.reading().unwrap_or_else(|| panic!("{:?}", r.status));
            let input: serde_json::Value = serde_json::from_slice(&std::fs::read(
                root.join(&v.run).join("input/project.hygro.json"),
            )?)?;
            let sides = input["overrides"].as_object().unwrap();
            assert_eq!(
                sides.values().any(|bc| bc["kind"] == "Fixed"),
                k == Threshold
            );
            let outside = sides
                .values()
                .filter(|bc| bc["kind"] == "Outdoor")
                .collect::<Vec<_>>();
            assert!(outside.iter().any(|bc| bc["tilt"] == 90.));
            if k == Roof || k == Threshold {
                assert!(outside.iter().any(|bc| bc["tilt"] == 0.));
            }
            if k == DoorHead {
                assert!(outside.iter().any(|bc| bc["tilt"] == 180.));
            }
            if k == Partition {
                assert_eq!(
                    r.bearings.len(),
                    if r.line.parts.len() == 3 { 2 } else { 1 }
                );
                for a in &r.bearings {
                    assert!(outside.iter().any(|bc| bc["azimuth"] == *a));
                }
            }
            assert!(v.balance_kg.abs() < 1e-5 && v.balance_j.abs() < 0.2);
        }
    }
    assert_eq!(result.count(), 120);
    Ok(())
}

#[test]
fn product_data_does_not_replace_curves() -> anyhow::Result<()> {
    for (index, n) in [(0, 60), (1, 1), (2, 16)] {
        let product = &ham::PRODUCTS[index];
        assert!(product.url.starts_with("https://"));
        assert!(!product.values.is_empty());
        let mut s = if index == 1 {
            ham::example(true)?
        } else {
            ham::complete_example()?
        };
        let stamp = ham::stamp(&s.project, 1);
        s.project.cases[1]
            .ham_details
            .as_mut()
            .unwrap()
            .products
            .push(product.id.clone());
        assert_ne!(stamp, ham::stamp(&s.project, 1));
        let survey = ham::preview(&s.project, 1)?;
        assert_eq!(
            survey
                .rows
                .iter()
                .filter(
                    |r| matches!(&r.status,Status::Open(reason) if reason.contains(&product.name))
                )
                .count(),
            n
        );
    }
    assert_eq!(
        ham::PRODUCTS[2].values[1],
        ("sd".into(), ">".into(), 200., "m".into())
    );
    Ok(())
}
#[test]
fn threshold_and_doors_need_explicit_inputs() -> anyhow::Result<()> {
    let mut s = ham::complete_example()?;
    for (doors, base, n) in [(false, true, 116), (true, false, 107)] {
        let h = s.project.cases[1].ham_details.as_mut().unwrap();
        h.doors = doors;
        h.base = base;
        let survey = ham::preview(&s.project, 1)?;
        assert_eq!(
            survey
                .rows
                .iter()
                .filter(|r| matches!(r.status, Status::Ready))
                .count(),
            n
        );
    }
    Ok(())
}

#[test]
fn plan_revision_checks_corner_and_keeps_door_model() -> anyhow::Result<()> {
    use kionov_buildingphysics::library::components::Bindings;
    use kionov_buildingphysics::{
        engine::joint_hygro::Settings, library::components::Catalogue, study::Study,
        weather::Weather,
    };
    use serde_json::{Value, json};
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
            'I' => "H-I120",
            'R' => "H-R",
            'D' => "H-D",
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
        doors: true,
        frame: 0,
        base: true,
        ..Default::default()
    });
    let first = ham::calculate(&s.project, 0, &dir, &Cancel::default(), |_, _| {})?;

    assert_eq!(first.count(), 120);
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
    assert!(s.case().ham_details.as_ref().unwrap().doors);
    let next = ham::preview(&s.project, 0)?;
    assert!(next.rows.iter().any(|r| r.line.kind == Partition
        && r.line.parts[1] == "I-10"
        && matches!(&r.status,Status::Open(e) if e.contains("Eckaufbau"))));
    Ok(())
}
