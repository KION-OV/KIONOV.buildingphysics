use kionov_buildingphysics::{
    engine::{
        Cancel,
        joint_hygro::{Status, calculate, preview},
    },
    library::{
        components::{Bindings, Catalogue},
        joints::Kind,
    },
    model::*,
    report, store,
    study::Study,
    weather::Weather,
};
use serde_json::{Value, json};
use std::path::PathBuf;
fn root() -> PathBuf {
    store::local().join("tests").join(store::unique())
}
fn with_parts(c: &mut Case) {
    let catalog = Catalogue::parse(include_bytes!("../fixtures/Hygro-Aufbauten.json")).unwrap();
    let mut b = Bindings::default();
    for q in c.model.slots() {
        let Some(item) = catalog.iter().find(|x| x.part.kind == q.kind) else {
            continue;
        };
        b.set(&q.key, if q.key == "W-2" { &catalog[1] } else { item })
            .unwrap();
    }
    c.set_parts(b).unwrap();
    c.moisture.hours = 3;
    c.moisture.output_hours = 1;
}
#[test]
fn assigned_sections() -> anyhow::Result<()> {
    let mut p = Project::new_block("HAM", 5., 4., 3., 2, 2)?;
    p.weather = Weather::example();
    p.weather_site = p.weather_key();
    with_parts(&mut p.cases[0]);
    let root = root();
    let s = calculate(&p, 0, &root, &Cancel::default(), |_, _| {})?;
    for r in &s.rows {
        assert!(!matches!(r.status, Status::Failed(_)), "{:?}", r.status);
        if r.line.kind == Kind::Ground {
            assert!(r.reading().is_none())
        }
    }
    for k in [Kind::Corner, Kind::Partition, Kind::Roof, Kind::Slab] {
        let row = s
            .rows
            .iter()
            .find(|r| r.line.kind == k && r.reading().is_some())
            .unwrap_or_else(|| {
                panic!(
                    "{k:?} {:?}",
                    s.rows
                        .iter()
                        .filter(|r| r.line.kind == k)
                        .map(|r| &r.status)
                        .collect::<Vec<_>>()
                )
            });
        let v = row.reading().unwrap();
        let raw: Value = serde_json::from_slice(&std::fs::read(
            root.join(&v.run).join("input/project.hygro.json"),
        )?)?;
        assert!(!row.standard && raw["cells"].as_array().unwrap().iter().any(Value::is_null));
        let bc = raw["overrides"].as_object().unwrap();
        assert!(bc.values().any(|b| b["kind"] == "Indoor"));
        assert!(bc.values().any(|b| b["kind"] == "Outdoor"));
        assert_eq!(
            bc.values()
                .any(|b| b["kind"] == "Outdoor" && b["tilt"] == 0.),
            k == Kind::Roof
        );
        assert!(v.balance_kg.abs() < 1e-6 && v.balance_j.abs() < 0.1);
    }
    Ok(())
}
#[test]
fn linked_plan_and_weather() -> anyhow::Result<()> {
    let path = root();
    std::fs::create_dir_all(&path)?;
    let cad = path.join("Test.bp-plan.json");
    let mut src: Value = serde_json::from_slice(include_bytes!("../fixtures/Plan-BZ-Synthetisch.json"))?;
    src["meta"] = json!({"uid":"test-ham","project":"Hof","code":"BP"});
    src["commit"] = json!({"number":1});
    std::fs::write(&cad, serde_json::to_vec(&src)?)?;
    let mut s = Study::open(&cad)?;
    let p = &mut s.project;
    p.site.oriented = true;
    p.weather = Weather::example();
    p.weather_site = p.weather_key();
    let initial = preview(p, 1)?;
    assert_eq!(initial.rows.len(), 120);
    assert!(
        initial
            .rows
            .iter()
            .all(|r| matches!(r.status, Status::Open(_)))
    );
    let c = &mut p.cases[1];
    let mut b = Bindings::default();
    let catalog = Catalogue::parse(include_bytes!("../fixtures/Hygro-Aufbauten.json")).unwrap();
    for q in c.model.slots().iter().filter(|q| q.key.starts_with("W-")) {
        b.set(&q.key, &catalog[usize::from(q.key == "W-2")])
            .unwrap();
    }
    c.set_parts(b)?;
    c.moisture.hours = 3;
    c.moisture.output_hours = 1;
    let r = calculate(p, 1, &path, &Cancel::default(), |_, _| {})?;
    assert_eq!(r.count(), 12, "{:?}", r.rows[0]);
    let a = r
        .rows
        .iter()
        .find(|q| q.line.parts.contains(&"W-2".to_string()) && q.reading().is_some())
        .unwrap();
    let v = a.reading().unwrap();
    let raw: Value = serde_json::from_slice(&std::fs::read(
        path.join(&v.run).join("input/project.hygro.json"),
    )?)?;
    assert!(raw["cells"].as_array().unwrap().contains(&json!(2)));
    let mut az = raw["overrides"]
        .as_object()
        .unwrap()
        .values()
        .filter(|b| b["kind"] == "Outdoor")
        .map(|b| b["azimuth"].as_f64().unwrap() as i32)
        .collect::<Vec<_>>();
    az.sort();
    az.dedup();
    assert_eq!(az.len(), 2);
    s.accept_survey(r.clone())?;
    s.selected = 1;
    s.save(&path.join("haus.kionovbp"))?;
    let mut s = Study::open(&path.join("haus.kionovbp"))?;
    assert_eq!(s.survey(1).unwrap().count(), 12);
    report::export(&s, &path.join("it"), Lang::It)?;
    assert!(path.join("it/Umidita-nodi-IT.csv").exists());
    s.project.cases[1].moisture.room_rh += 1.;
    assert!(s.survey(1).is_none());
    assert!(s.accept_survey(r.clone()).is_err());
    s.project.cases[1].moisture.room_rh -= 1.;
    src["commit"]["number"] = json!(2);
    src["model"]["zones"][0]["name"] = json!("Archiv Nord");
    std::fs::write(&cad, serde_json::to_vec(&src)?)?;
    assert!(s.accept_survey(r).is_err());
    assert!(s.refresh()?);
    assert!(s.survey(1).is_none());
    assert!(
        preview(&s.project, 1)?
            .rows
            .iter()
            .any(|r| matches!(r.status, Status::Ready))
    );
    Ok(())
}
#[test]
fn incomplete_and_stop() -> anyhow::Result<()> {
    let mut p = Project::sample();
    let root = root();
    let stop = Cancel::default();
    assert!(calculate(&p, 0, &root, &stop, |_, _| stop.stop()).is_err());
    let all_open = |p: &Project| {
        preview(p, 0)
            .unwrap()
            .rows
            .iter()
            .all(|r| matches!(r.status, Status::Open(_)))
    };
    p.cases[0].fabric.layers[0].mu += 0.1;
    assert!(all_open(&p));
    p = Project::sample();
    p.weather.hours[0].wdr_mm = Some(1.);
    assert!(all_open(&p));
    p = Project::sample();
    p.site.oriented = false;
    assert!(all_open(&p));
    p = Project::sample();
    p.cases[0].model.stale = true;
    assert!(all_open(&p));
    p = Project::sample();
    p.cases[0].moisture.output_hours = 0;
    assert!(all_open(&p));
    Ok(())
}
