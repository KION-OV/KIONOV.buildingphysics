use kionov_buildingphysics::{
    engine::{Cancel, acoustic, thermal},
    library::Library,
    model::Project,
    store,
    study::{Method, Study},
};
use serde_json::{Value, json};
use std::fs;

#[test]
fn shared_library_integrity() {
    let raw = include_bytes!("../../Bibliothek/Beispiele.json");
    let original: Value = serde_json::from_slice(raw).unwrap();
    let mut v = original.clone();
    v["materials"]["M"]["lambda"] = json!(0.045);
    let parsed = Library::parse(&serde_json::to_vec(&v).unwrap()).unwrap();
    assert_eq!(parsed[0].materials[1].lambda, 0.045);
    assert_eq!(parsed[1].materials[1].lambda, 0.045);
    for (path, value) in [
        ("/hz/2", json!(251)),
        ("/materials/M/lambda", json!(0)),
        ("/materials/I/alpha/3", json!(1.1)),
        ("/walls/0/r_source", json!(null)),
        ("/walls/1/id", json!("DEMO-01")),
        ("/walls/0/mm/2", json!(90)),
        ("/walls/0/layers/0", json!("I")),
        ("/walls/0/layers/3", json!("missing")),
    ] {
        let mut v = original.clone();
        *v.pointer_mut(path).unwrap() = value;
        assert!(
            Library::parse(&serde_json::to_vec(&v).unwrap()).is_err(),
            "{path}"
        );
    }
}
#[test]
fn independent_heat_and_facade_paths() -> anyhow::Result<()> {
    let mut p = Project::sample();
    let mut entry = Library::examples().remove(0);
    let c = &mut p.cases[0];
    c.set_wall(&entry)?;
    c.sound.provenance = "test".into();
    c.sound.present = [true; 7];
    c.sound.rays = 128;
    let h = thermal::heat(c)?;
    let u = 1. / (0.13 + 0.04 + 0.010 / 0.8 + 0.160 / 0.036 + 0.175 / 0.42 + 0.015 / 0.7);
    assert!((h.u - u).abs() < 1e-10);
    assert!((h.mass - (17. + 10.4 + 192.5 + 21.)).abs() < 1e-9);
    assert_eq!(c.acoustic_input().absorption[3], 0.06);
    let run = |p: &Project| acoustic::calculate(&p.cases[0], 0, &Cancel::default());
    let a = run(&p)?;
    let key = Method::Sound.stamp(&p, 0, 0);
    let thermal = Method::Heat.stamp(&p, 0, 0);
    entry.wall.r_db.as_mut().unwrap()[3] -= 15.;
    p.cases[0].set_wall(&entry)?;
    let b = run(&p)?;
    assert_ne!(key, Method::Sound.stamp(&p, 0, 0));
    assert_eq!(thermal, Method::Heat.stamp(&p, 0, 0));
    assert!(b.bands[3].composite.unwrap() < a.bands[3].composite.unwrap());
    assert_eq!(a.bands[2].composite, b.bands[2].composite);
    assert_eq!(a.bands[3].air, b.bands[3].air);
    assert_eq!(a.bands[3].impact, b.bands[3].impact);
    entry.wall.r_db = None;
    entry.wall.r_source = None;
    p.cases[0].set_wall(&entry)?;
    assert!(run(&p)?.bands.iter().all(|b| b.composite.is_none()));
    p.cases[0].fabric.layers[1].mm += 1.;
    assert!(p.cases[0].active_wall().is_none());
    assert!(run(&p)?.bands.iter().all(|b| b.composite.is_none()));
    println!(
        "u={} mass={} R500 {:?} -> {:?}",
        h.u, h.mass, a.bands[3].composite, b.bands[3].composite
    );
    Ok(())
}
#[test]
fn linked_revisions_and_local_variant() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(store::unique());
    fs::create_dir(&dir)?;
    let path = dir.join("Haus.bp-plan.json");
    let mut src: Value =
        serde_json::from_slice(include_bytes!("../fixtures/Plan-BZ-Synthetisch.json"))?;
    src["meta"] = json!({"uid":"catalog","project":"Haus","code":"BP-2"});
    let mut entry = Library::examples().remove(0);
    let mut ids = vec![];
    for face in src["model"]["faces"].as_array().unwrap() {
        if face["to"].is_null() {
            ids.push(face["wall"].to_string());
        }
    }
    assert!(ids.len() > 1);
    for face in src["model"]["faces"].as_array().unwrap() {
        if face["to"].is_null() {
            assert_eq!(face["thickness"], 0.36);
        }
    }
    for id in &ids {
        src["catalog"][id] = json!(entry);
    }
    src["commit"] = json!({"number":1});
    fs::write(&path, serde_json::to_vec(&src)?)?;
    let mut s = Study::open(&path)?;
    assert_eq!(s.project.cases[0].active_wall(), Some(&entry));
    s.project.cases[1].set_wall(&Library::examples()[2])?;
    let variant = s.project.cases[1].wall_key();
    let bp = dir.join("Test.kionovbp");
    s.save(&bp)?;
    entry.materials[1].lambda = 0.048;
    entry.wall.revision = 2;
    for id in &ids {
        src["catalog"][id] = json!(entry);
    }
    src["commit"]["number"] = json!(2);
    fs::write(&path, serde_json::to_vec(&src)?)?;
    let s = Study::open(&bp)?;
    assert_eq!(s.project.cases[0].active_wall(), Some(&entry));
    assert_eq!(variant, s.project.cases[1].wall_key());
    src["catalog"].as_object_mut().unwrap().remove(&ids[0]);
    let mixed = Project::from_plan(&serde_json::to_vec(&src)?)?;
    assert!(mixed.mixed());
    assert!(mixed.check_wall(&mixed.cases[0]).is_err());
    src["catalog"][&ids[0]] = json!(Library::examples()[1]);
    assert!(Project::from_plan(&serde_json::to_vec(&src)?).is_err());
    fs::remove_file(path)?;
    fs::remove_file(bp)?;
    fs::remove_dir(dir)?;
    Ok(())
}
