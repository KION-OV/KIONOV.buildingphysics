use kionov_buildingphysics::{
    engine::{Cancel, acoustic, energy, light, thermal},
    library::{Library, components::*},
    model::{Acoustics, Case, Lang, Project},
    store,
    study::{self, Method, Study},
    weather::Weather,
};
use serde_json::{Value, json};
use std::fs;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} <> {b}");
}
fn spec(id: &str) -> Spec {
    Catalogue::examples()
        .into_iter()
        .find(|e| e.part.id == id)
        .unwrap()
}
fn template() -> Value {
    let mut v: Value =
        serde_json::from_slice(include_bytes!("../fixtures/Plan-BZ-Synthetisch.json")).unwrap();
    v["meta"] = json!({"uid":"house-6","project":"Haus mit mehreren Aufbauten","code":"BP-6"});
    v["commit"] = json!({"number":1});
    v
}
fn serialize(x: impl serde::Serialize) -> Vec<u8> {
    serde_json::to_vec(&x).unwrap()
}
fn house() -> Project {
    let mut p = Project::from_plan(&serialize(template())).unwrap();
    p.site.oriented = true;
    p.weather = Weather::example();
    p.weather_site = p.weather_key();
    for c in &mut p.cases {
        c.sound = Acoustics::default();
        c.sound.rays = 128;
        c.optics.rays = 128;
        c.optics.resolution = 8;
        let mut b = Bindings::default();
        for (k, t) in c.model.inventory().0 {
            let id = match t.kind {
                Kind::Wall => {
                    if k == "W-1" {
                        "AW02"
                    } else {
                        "AW01"
                    }
                }
                Kind::Partition => "IW01",
                Kind::Window => "FE01",
                Kind::Door => continue,
                Kind::Roof => "DA01",
                Kind::Floor => "BP01",
                Kind::Slab => "GD01",
            };
            b.set(&k, &spec(id)).unwrap();
        }
        c.set_parts(b).unwrap();
    }
    p
}
fn replace(c: &mut Case, key: &str, spec: &Spec) {
    let mut b = c.parts.clone();
    b.apply(
        &c.model.inventory(),
        &[key.to_string()].into_iter().collect(),
        Some(spec),
    )
    .unwrap();
    c.set_parts(b).unwrap();
}
fn thermal_run(p: &Project) -> thermal::Heat {
    thermal::heat(&p.cases[0]).unwrap()
}

#[test]
fn material_library_roundtrip_and_validation() {
    let list = Catalogue::parse(include_bytes!("../../Bibliothek/Bauteile.json")).unwrap();
    assert!(
        Kind::ALL
            .iter()
            .all(|k| list.iter().any(|e| e.part.kind == *k))
    );
    let book = Catalogue::from_specs(&list).unwrap();
    let dir = std::env::temp_dir().join(store::unique());
    fs::create_dir(&dir).unwrap();
    let path = dir.join("Haus.json");
    book.save(&path).unwrap();
    let round = Catalogue::load(&path).unwrap();
    assert_eq!(round.len(), list.len());
    assert!(list.iter().all(|s| round.contains(s)));
    assert!(book.save(&path).is_err());
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
    let v1 = Catalogue::parse(include_bytes!("../../Bibliothek/Beispiele.json")).unwrap();
    near(v1[0].opaque_u(), spec("AW01").opaque_u());
    let original = serde_json::to_value(book).unwrap();
    for (field, val) in [
        ("/hz/0", json!(60)),
        ("/components/0/layers/0/mm", json!(-1)),
        ("/components/0/layers/0/material", json!("absent")),
        ("/components/0/rsi", json!(0)),
        ("/components/0/acoustic_source", Value::Null),
        ("/components/0/r_db/3", json!(151)),
        ("/components/0/ln_db", json!(vec![55; 7])),
        ("/components/1/id", json!("AW01")),
        ("/materials/A/lambda", json!(-2)),
    ] {
        let mut v = original.clone();
        if field.ends_with("ln_db") {
            v["components"][0]["ln_db"] = val;
        } else {
            *v.pointer_mut(field).unwrap_or_else(|| panic!("{field}")) = val;
        }
        assert!(Catalogue::parse(&serialize(v)).is_err(), "{field}");
    }
    let mut stack = spec("AW02");
    assert_eq!(stack.part.layers.len(), 9);
    stack.part.layers[3].parallel.as_mut().unwrap().fraction = 1.1;
    assert!(stack.check().is_err());
    let mut stack = spec("AW02");
    stack.part.layers.resize(33, stack.part.layers[0].clone());
    assert!(stack.check().is_err());
    let mut w = spec("FE01");
    let win = w.part.window.as_mut().unwrap();
    assert!(win.pane(0.19, 1.).is_err());
    win.tau = 1.1;
    assert!(w.check().is_err());
}

#[test]
fn per_element_thermal_balance_with_parallel_path() {
    let mut p = house();
    let c = &p.cases[0];
    let inv = c.model.inventory();
    assert_eq!(
        inv.0.values().filter(|s| s.kind != Kind::Door).count(),
        c.parts.assignments.len()
    );
    assert_eq!(inv.0.values().filter(|s| s.kind == Kind::Wall).count(), 12);
    assert_eq!(inv.0.values().filter(|s| s.kind == Kind::Slab).count(), 5);
    assert_eq!(inv.0.values().filter(|s| s.kind == Kind::Roof).count(), 4);
    near(
        inv.0["W-1"].area,
        c.model
            .faces
            .iter()
            .filter(|f| f.wall == 1)
            .map(|f| f.opaque)
            .sum(),
    );
    let masonry = 1. / (0.13 + 0.04 + 0.010 / 0.8 + 0.160 / 0.036 + 0.175 / 0.42 + 0.015 / 0.7);
    let common = 0.13
        + 0.04
        + 0.008 / 0.71
        + 0.060 / 0.042
        + 0.016 / 0.135
        + 0.0002 / 0.25
        + 0.0388 / 0.13
        + 0.037 / 0.31;
    let timber = 0.86 / (common + 0.2 / 0.036) + 0.14 / (common + 0.2 / 0.13);
    near(c.fabric.u(), timber);
    let floor = 1.
        / (0.17
            + 0.14 / 0.035
            + 0.004 / 0.2
            + 0.25 / 2.2
            + 0.025 / 0.04
            + 0.065 / 1.4
            + 0.012 / 1.1);
    let roof = 1.
        / (0.1
            + 0.04
            + 0.045 / 1.6
            + 0.005 / 0.2
            + 0.22 / 0.035
            + 0.001 / 0.25
            + 0.2 / 2.2
            + 0.015 / 0.7);
    let mut wall = 0.;
    let mut aw = 0.;
    let mut hf = 0.;
    let mut whole = 0.;
    for f in c.model.faces.iter().filter(|f| f.to.is_none()) {
        wall += f.opaque * if f.wall == 1 { timber } else { masonry };
        aw += f.opaque;
        whole += f.gross;
        for o in &f.openings {
            if o.window() {
                let x = o.width() - 0.190;
                let y = o.height - 0.190;
                hf += x * y * 0.61 + (o.area - x * y) * 1.05 + 2. * (x + y) * 0.038;
            } else {
                hf += o.area * c.fabric.door_u;
            }
        }
    }
    for d in c
        .model
        .horizontal
        .iter()
        .filter(|d| !d.junction && d.to.is_none())
    {
        whole += d.area;
        hf += d.area * if d.top { roof } else { floor };
    }
    let h = thermal_run(&p);
    near(h.h, wall + hf);
    near(h.u, wall / aw);
    near(h.envelope, whole);
    near(h.components.iter().map(|d| d.h).sum(), h.h);
    assert!(
        !h.components
            .iter()
            .any(|d| d.key.starts_with("D-") || d.key.starts_with("I-"))
    );
    println!(
        "A={whole} U={} H={} surfaces={}",
        h.u,
        h.h,
        h.components.len()
    );
    let key = Method::Energy.stamp(&p, 0, 0);
    let c = &mut p.cases[0];
    c.select_part("W-2").unwrap();
    near(c.fabric.u(), masonry);
    let h2 = thermal_run(&p);
    near(h.h, h2.h);
    near(h.u, h2.u);
    assert_ne!(h.interfaces, h2.interfaces);
    assert_eq!(
        key,
        Method::Energy.stamp(&p, 0, 0),
        "Detail selection must not change zone simulation"
    );
    let id = "W-1";
    replace(&mut p.cases[0], id, &spec("AW01"));
    near(thermal_run(&p).h - h.h, inv.0[id].area * (masonry - timber));
}

#[test]
fn coupled_floor_energy_and_solar_gain() {
    let mut p = house();
    let run = |p: &Project| energy::calculate(p, &p.cases[0], &Cancel::default()).unwrap();
    let base = run(&p);
    let z = |e: &energy::Energy, j: usize| e.zones[j].iter().map(|t| t.solar).sum::<f64>();
    assert!(z(&base, 0) > 0.);
    let mut zero = spec("FE01");
    zero.part.revision = 2;
    zero.part.window.as_mut().unwrap().g = 0.;
    let heat_stamp = Method::Heat.stamp(&p, 0, 0);
    let light_stamp = Method::Light.stamp(&p, 0, 0);
    let energy_stamp = Method::Energy.stamp(&p, 0, 0);
    replace(&mut p.cases[0], "F-18", &zero);
    let dark = run(&p);
    near(z(&dark, 0), 0.);
    near(z(&dark, 1), z(&base, 1));
    assert_ne!(Method::Energy.stamp(&p, 0, 0), energy_stamp);
    assert_eq!(Method::Heat.stamp(&p, 0, 0), heat_stamp);
    assert_eq!(Method::Light.stamp(&p, 0, 0), light_stamp);
    for hour in &mut p.weather.hours {
        hour.t = 0.;
        hour.rh = 60.;
        hour.dni = Some(0.);
        hour.ghi = Some(0.);
        hour.dhi = Some(0.);
    }
    let c = &mut p.cases[0];
    c.usage.ground = 0.;
    c.usage.occupancy = 0.;
    c.usage.watt_per_m2 = 0.;
    c.usage.air_change = 0.;
    let h = thermal_run(&p);
    let q = run(&p);
    near(q.heat, h.h * 0.020 * q.hours as f64);
    assert!(q.imbalance_wh < 1e-5);
    // Opposite set points force a flow through the common slab. The U change
    // redistributes the load equally and oppositely. No extra exterior area.
    let c = &mut p.cases[0];
    let mut upper = c.usage.clone();
    upper.heat = 21.;
    upper.start_t = 21.;
    c.per_zone.insert(c.model.zones[5].id.clone(), upper);
    let d = c
        .model
        .horizontal
        .iter()
        .find(|d| d.from == 0 && d.to == Some(5))
        .unwrap();
    let key = c.model.slab_key(d);
    let a = d.area;
    let h0 = Method::Heat.stamp(&p, 0, 0);
    let x = run(&p);
    replace(&mut p.cases[0], &key, &spec("GD02"));
    let y = run(&p);
    assert_eq!(h0, Method::Heat.stamp(&p, 0, 0));
    let delta = (spec("GD02").opaque_u() - spec("GD01").opaque_u()) * a / 1000.;
    near(y.zones[5][0].heat - x.zones[5][0].heat, delta);
    near(y.zones[0][0].heat - x.zones[0][0].heat, -delta);
    near(y.heat, x.heat);
}

#[test]
fn glazing_frame_and_tau_are_local() {
    let mut p = house();
    let run = |p: &Project, z| {
        light::calculate(p, &p.cases[0], z, &Cancel::default())
            .unwrap()
            .total
            .stats()
            .1
    };
    let base = run(&p, 0);
    let other = run(&p, 1);
    assert!(base > 0. && other > 0.);
    let stamps =
        [Method::Heat, Method::Sound, Method::Energy, Method::Light].map(|m| m.stamp(&p, 0, 0));
    let mut w = spec("FE01");
    w.part.revision = 2;
    w.part.window.as_mut().unwrap().tau *= 0.5;
    replace(&mut p.cases[0], "F-18", &w);
    near(run(&p, 0), 0.5 * base);
    near(run(&p, 1), other);
    let next =
        [Method::Heat, Method::Sound, Method::Energy, Method::Light].map(|m| m.stamp(&p, 0, 0));
    assert_eq!(&stamps[..3], &next[..3]);
    assert_ne!(stamps[3], next[3]);
    w.part.revision = 3;
    w.part.window.as_mut().unwrap().frame_mm = 0.;
    replace(&mut p.cases[0], "F-18", &w);
    assert!(run(&p, 0) > 0.5 * base);
    w.part.revision = 4;
    w.part.window.as_mut().unwrap().tau = 0.;
    replace(&mut p.cases[0], "F-18", &w);
    near(run(&p, 0), 0.);
}

#[test]
fn octave_transmission_absorption_and_missing_paths() {
    let mut p = house();
    let run = |p: &Project| acoustic::calculate(&p.cases[0], 0, &Cancel::default()).unwrap();
    let c = &p.cases[0];
    let result = run(&p);
    let q = &result.bands[3];
    let db = |w: f64| 10. * w.log10();
    let transmission = |d: f64| 10f64.powf(-d / 10.);
    let total = 16.8 + 9.75;
    let expected =
        (16.8 * transmission(40.) + 6.525 * transmission(47.) + 3.225 * transmission(32.)) / total;
    near(q.composite.unwrap(), -db(expected + transmission(55.)));
    near(q.glass.unwrap(), 32.);
    near(
        q.outdoor.unwrap(),
        64. - q.composite.unwrap() + db(total / q.area),
    );
    let a = 16.8 * 0.07
        + 6.525 * 0.06
        + 3.225 * 0.05
        + (16.8 + 9.75) * 0.07
        + c.model.zones[0].area * (0.03 + 0.06);
    near(q.area, a);
    near(q.impact.unwrap(), 55. + db(10. / a));
    assert!(q.air.is_none(), "unrated door on the largest separation");
    assert_eq!(result.above, Some(5));
    let heat = Method::Heat.stamp(&p, 0, 0);
    let sound = Method::Sound.stamp(&p, 0, 0);
    let mut pane = spec("FE01");
    pane.part.revision = 2;
    pane.part.r_db.as_mut().unwrap()[3] -= 10.;
    replace(&mut p.cases[0], "F-18", &pane);
    let changed = run(&p);
    near(changed.bands[3].glass.unwrap(), 22.);
    near(
        changed.bands[2].composite.unwrap(),
        result.bands[2].composite.unwrap(),
    );
    assert!(changed.bands[3].composite < q.composite);
    assert_ne!(sound, Method::Sound.stamp(&p, 0, 0));
    assert_eq!(heat, Method::Heat.stamp(&p, 0, 0));
    pane.part.revision = 3;
    pane.part.r_db = None;
    replace(&mut p.cases[0], "F-18", &pane);
    assert!(
        run(&p)
            .bands
            .iter()
            .all(|b| b.composite.is_none() && b.outdoor.is_none() && b.glass.is_none())
    );
    let mut d = spec("GD01");
    d.part.ln_db = None;
    d.part.revision = 2;
    let m = &p.cases[0].model;
    let k = deck(&m.zones[0].id, Some(&m.zones[5].id), true);
    replace(&mut p.cases[0], &k, &d);
    assert!(run(&p).bands.iter().all(|b| b.impact.is_none()));
}

#[test]
fn transaction_rejects_bad_geometry_and_incomplete_walls() {
    let mut p = house();
    let c = &mut p.cases[0];
    let inv = c.model.inventory();
    let before = c.parts.clone();
    assert!(
        c.parts
            .apply(
                &inv,
                &["W-1".into(), "F-18".into()].into_iter().collect(),
                Some(&spec("AW02"))
            )
            .is_err()
    );
    assert_eq!(before, c.parts);
    assert!(
        c.parts
            .apply(
                &inv,
                &["W-2".into()].into_iter().collect(),
                Some(&spec("AW04"))
            )
            .is_err()
    );
    assert_eq!(before, c.parts);
    let mut collision = spec("AW01");
    collision.part.layers[0].mm += 1.;
    collision.part.layers[1].mm -= 1.;
    assert!(c.parts.set("W-2", &collision).is_err());
    let mut missing = before.clone();
    missing.assignments.remove("W-2");
    missing.prune();
    c.set_parts(missing).unwrap();
    assert!(thermal::heat(c).unwrap_err().to_string().contains("W-2"));
    assert!(energy::calculate(&p, &p.cases[0], &Cancel::default()).is_err());
    let mut orphan = before.clone();
    orphan.set("W-9999", &spec("AW01")).unwrap();
    assert!(p.cases[0].set_parts(orphan).is_err());
    p.cases[0].set_parts(before).unwrap();
    p.cases[0].fabric.layers[0].mm += 0.1;
    assert!(p.cases[0].validate().is_err());
}

#[test]
fn old_wall_revisions_migrate_to_individual_walls_and_survive_save() {
    let mut v = template();
    let a = Library::examples()[0].clone();
    let mut b = a.clone();
    b.wall.revision = 2;
    b.materials[1].lambda = 0.052;
    for id in [1, 2, 3, 4, 5, 6, 37, 38, 39, 40, 41, 42] {
        v["catalog"][id.to_string()] = json!(if id == 1 { &a } else { &b });
    }
    let p = Project::from_plan(&serialize(&v)).unwrap();
    assert!(p.mixed());
    let h = thermal_run(&p);
    let inv = p.cases[0].model.inventory();
    let ratio = inv.0["W-1"].area / h.opaque;
    near(
        h.u,
        ratio * Spec::old(&a).opaque_u() + (1. - ratio) * Spec::old(&b).opaque_u(),
    );
    let mut s = Study::new(p);
    s.selected = 1;
    s.project.cases[1].set_parts(Bindings::default()).unwrap();
    let base = s.baseline();
    assert!(base.project.catalog.is_empty());
    let dir = std::env::temp_dir().join(store::unique());
    fs::create_dir(&dir).unwrap();
    let file = dir.join("migration.kionovbp");
    s.save(&file).unwrap();
    let opened = Study::open(&file).unwrap();
    assert!(opened.project.cases[1].parts.is_empty());
    near(thermal_run(&opened.project).h, h.h);
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn revision_refresh_keeps_local_overrides_per_element_and_rejects_conflict() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(store::unique());
    fs::create_dir(&dir)?;
    let file = dir.join("Haus.bp-plan.json");
    let dest = dir.join("Studie.kionovbp");
    let mut p = house();
    let mut v = template();
    v["parts"] = json!(p.cases[0].parts);
    fs::write(&file, serialize(&v))?;
    let mut s = Study::open(&file)?;
    replace(&mut s.project.cases[1], "W-1", &spec("AW03"));
    let e = study::calculate(&s.project, 0, 0, Method::Heat, &dir, &Cancel::default())?;
    assert!(s.insert(e));
    s.save(&dest)?;
    replace(&mut p.cases[0], "W-1", &spec("AW01"));
    replace(&mut p.cases[0], "F-18", &spec("FE03"));
    v["parts"] = json!(p.cases[0].parts);
    v["commit"]["number"] = json!(2);
    fs::write(&file, serialize(&v))?;
    let mut current = Study::open(&dest)?;
    current.linked_ok()?;
    assert_eq!(current.link.as_ref().unwrap().revision, 2);
    let cases = &current.project.cases;
    assert_eq!(cases[0].parts, p.cases[0].parts);
    assert_eq!(cases[1].parts.get("W-1"), Some(&spec("AW03")));
    assert_eq!(cases[1].parts.get("F-18"), Some(&spec("FE03")));
    assert!(current.output(Method::Heat).is_none());
    assert_eq!(s.link.as_ref().unwrap().revision, 1);
    // A changed target must not be silently deleted while B still overrides it.
    p.cases[0].parts.assignments.remove("W-1");
    p.cases[0].parts.prune();
    v["parts"] = json!(p.cases[0].parts);
    v["commit"]["number"] = json!(3);
    fs::write(&file, serialize(v))?;
    let key = store::fingerprint(&current.project);
    assert!(current.refresh().is_err());
    assert!(current.linked_ok().is_err());
    assert_eq!(key, store::fingerprint(&current.project));
    fs::remove_file(file)?;
    fs::remove_file(dest)?;
    fs::remove_dir(dir)?;
    Ok(())
}

#[test]
fn reports_include_per_element_area_and_version() {
    let mut s = Study::new(house());
    let dir = std::env::temp_dir().join(store::unique());
    fs::create_dir(&dir).unwrap();
    let h = thermal_run(&s.project);
    let rec = study::calculate(&s.project, 0, 0, Method::Heat, &dir, &Cancel::default()).unwrap();
    assert!(s.insert(rec));
    for (l, report, surfaces) in [
        (Lang::De, "Arbeitsbericht-DE", "Bauteile-DE"),
        (Lang::It, "Relazione-IT", "Elementi-IT"),
    ] {
        let d = dir.join(report);
        kionov_buildingphysics::report::export(&s, &d, l).unwrap();
        let data: Value =
            serde_json::from_slice(&fs::read(d.join(format!("{report}.json"))).unwrap()).unwrap();
        let rows = data["components"].as_array().unwrap();
        near(rows.iter().filter_map(|r| r["h"].as_f64()).sum(), h.h);
        assert!(
            rows.iter()
                .any(|r| r["product"] == "AW02@1" && r["key"] == "W-1")
        );
        assert!(
            rows.iter()
                .any(|r| r["product"] == "GD01@1" && r["h"].is_null())
        );
        assert!(
            fs::read_to_string(d.join(format!("{surfaces}.csv")))
                .unwrap()
                .contains("AW02@1")
        );
        assert_eq!(data["approved"], false);
        let all = Catalogue::load(&d.join(l.t("Bauteilbibliothek.json", "Libreria-elementi.json")))
            .unwrap();
        assert_eq!(all.len(), s.case().parts.products.len());
        assert!(
            all.iter()
                .all(|e| s.case().parts.products.get(&e.part.key()) == Some(e))
        );
        let bands =
            fs::read_to_string(d.join(l.t("Schallwerte-DE.csv", "Dati-acustici-IT.csv"))).unwrap();
        assert_eq!(bands.lines().count(), 1 + 7 * all.len());
        assert!(bands.contains("GD01@1;500;52,00000;55,00000;"));
        let plies = fs::read_to_string(d.join(l.t("Schichten-DE.csv", "Strati-IT.csv"))).unwrap();
        assert!(plies.contains(l.t("Parallel", "Parallelo")));
        for f in fs::read_dir(&d).unwrap() {
            fs::remove_file(f.unwrap().path()).unwrap();
        }
        fs::remove_dir(d).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}

#[test]
fn doors_have_independent_octave_and_heat_data() {
    let mut p = house();
    let m = &p.cases[0].model;
    let (a, b) = (m.opening(13).unwrap().1.area, m.opening(14).unwrap().1.area);
    let exterior = spec("TE01");
    let interior = spec("TI01");
    let h = thermal_run(&p);
    let heat = Method::Heat.stamp(&p, 0, 0);
    replace(&mut p.cases[0], "T-14", &interior);
    near(h.h, thermal_run(&p).h);
    assert_eq!(Method::Heat.stamp(&p, 0, 0), heat);
    let q = acoustic::calculate(&p.cases[0], 0, &Cancel::default()).unwrap();
    let band = &q.bands[3];
    let direct = ((16.8 - b) * 10f64.powf(-3.9) + b * 10f64.powf(-2.4)) / 16.8;
    let total = direct + 10f64.powf(-5.5);
    near(
        band.air.unwrap(),
        -10. * total.log10() + 10. * (band.area / 16.8).log10(),
    );
    near(band.path_share.unwrap()[0], direct / total);
    let missing = acoustic::calculate(&p.cases[0], 2, &Cancel::default()).unwrap();
    assert!(missing.bands[3].composite.is_none());
    replace(&mut p.cases[0], "T-13", &exterior);
    let complete = acoustic::calculate(&p.cases[0], 2, &Cancel::default()).unwrap();
    assert!(complete.bands[3].composite.is_some());
    near(
        thermal_run(&p).h - h.h,
        a * (1.3 - p.cases[0].fabric.door_u),
    );
}

#[test]
fn aligned_parallel_layers_are_resolved_in_balance_and_mesh() {
    let mut p = house();
    let c = &mut p.cases[0];
    replace(c, "W-1", &spec("AW05"));
    let common =
        0.13 + 0.04 + 0.008 / 0.71 + 0.060 / 0.042 + 0.016 / 0.135 + 0.0002 / 0.25 + 0.037 / 0.31;
    let hand = 0.1 / (common + 0.2388 / 0.13)
        + 0.04 / (common + 0.2 / 0.13 + 0.0388 / 0.036)
        + 0.86 / (common + 0.2388 / 0.036);
    near(c.fabric.u(), hand);
    near(spec("AW05").opaque_u(), hand);
    c.detail.strip_mm = 0.;
    c.detail.anchor_mm = 0.;
    c.detail.resolution = 5;
    c.detail.three_d = false;
    let result = thermal::bridge(c, &Cancel::default()).unwrap();
    near(result.reference_u, hand);
    for frac in [0.1, 0.14] {
        let edge = c.detail.width * 0.5 * (1. - frac);
        assert!(result.field.axes[1].iter().any(|v| (v - edge).abs() < 1e-8));
    }
    assert!(result.field.residual < 1e-5);
    c.fabric.extra_strips[0].conductivity *= 2.;
    assert!(c.verify_parts().is_err());
}

#[test]
fn free_study_and_single_detail_accept_individual_depths_but_linked_cad_stays_fixed() {
    let mut p = Project::new_block("Gemischt", 6., 4., 3., 2, 2).unwrap();
    let c = &mut p.cases[1];
    let inv = c.model.assignment_targets();
    let mut b = Bindings::default();
    for (key, t) in &inv.0 {
        let id = match t.kind {
            Kind::Wall if key == "W-1" => "AW04",
            Kind::Wall if key == "W-3" => "AW05",
            Kind::Wall => "AW01",
            Kind::Partition => "IW02",
            Kind::Window => "FE02",
            Kind::Door => "TI01",
            Kind::Roof => "DA02",
            Kind::Floor => "BP01",
            Kind::Slab => "GD02",
        };
        b.apply(&inv, &[key.clone()].into_iter().collect(), Some(&spec(id)))
            .unwrap();
    }
    c.set_parts(b).unwrap();
    let view = c.model.inventory();
    near(view.0["W-1"].mm.unwrap(), 300.);
    near(view.0["I-2"].mm.unwrap(), 120.);
    near(view.0["W-3"].mm.unwrap(), 360.);
    assert_eq!(c.model.zones.iter().map(|z| z.volume).sum::<f64>(), 288.);
    assert_eq!(c.model.deck_rows().len(), 6);
    let mut expected = 0.;
    let mut area = 0.;
    for t in view.0.values().filter(|t| t.kind == Kind::Wall) {
        let s = c.parts.get(&t.key).unwrap();
        expected += t.area * s.opaque_u();
        area += t.area;
    }
    let h = thermal::heat(c).unwrap();
    near(h.u, expected / area);
    c.select_part("W-3").unwrap();
    near(thermal::heat(c).unwrap().h, h.h);
    assert_eq!(c.fabric.strips().count(), 2);
    assert!(p.cases[0].parts.is_empty());
    near(p.cases[0].model.inventory().0["W-1"].mm.unwrap(), 360.);
    let path = std::env::temp_dir().join(format!("{}.kionovbp", store::unique()));
    let mut s = Study::new(p);
    s.selected = 1;
    s.save(&path).unwrap();
    let re = Study::open(&path).unwrap();
    fs::remove_file(path).unwrap();
    near(thermal::heat(re.case()).unwrap().h, h.h);
    assert_eq!(s.case().parts, re.case().parts);
    let mut v = template();
    v["model"]["free_depth"] = json!(true);
    let imported = Project::from_plan(&serialize(v)).unwrap();
    let c = &imported.cases[0];
    assert!(!c.model.free_depth);
    assert!(
        spec("AW04")
            .u(&c.model.assignment_targets().0["W-1"])
            .is_err()
    );
    let mut detail = Project::new_detail("1 m²").unwrap();
    let c = &mut detail.cases[1];
    let mut b = Bindings::default();
    b.set("W-1", &spec("AW04")).unwrap();
    c.set_parts(b).unwrap();
    let h = thermal::heat(c).unwrap();
    near(h.envelope, 1.);
    near(h.h, spec("AW04").opaque_u());
    c.set_parts(Bindings::default()).unwrap();
    near(c.model.faces[0].thickness, 0.36);
}

#[test]
fn one_window_cut_by_two_segments_has_one_frame_and_one_perimeter() {
    let mut p = Project::new_room("Geteiltes Fenster", 6., 5., 3.).unwrap();
    let c = &mut p.cases[0];
    let mut b = Bindings::default();
    b.set("F-1", &spec("FE01")).unwrap();
    c.set_parts(b).unwrap();
    c.fabric.edge_auto = true;
    c.fabric.psi = 0.07;
    let h = thermal::heat(c).unwrap();
    let orig = c.window_data().unwrap()[&1];
    near(c.window_perimeter(), 7.);
    let mut left = c.model.faces[2].clone();
    let right = &mut c.model.faces[2];
    right.b.x = 3.;
    left.a.x = 3.;
    right.openings[0].a.x = 3.;
    left.openings[0].b.x = 3.;
    left.token.push_str("-2");
    for f in [&mut left, right] {
        f.gross /= 2.;
        f.opaque /= 2.;
        f.openings[0].area /= 2.;
    }
    c.model.faces.push(left);
    c.validate().unwrap();
    near(c.window_perimeter(), 7.);
    near(c.window_data().unwrap()[&1].clear, orig.clear);
    near(c.window_data().unwrap()[&1].uw, orig.uw);
    let next = thermal::heat(c).unwrap();
    near(h.h, next.h);
    assert_eq!(c.model.wall_rows().len(), 4);
    assert_eq!(next.components.iter().filter(|r| r.key == "F-1").count(), 1);
    near(c.model.inventory().0["F-1"].area, 3.);
}

#[test]
fn section_change_keeps_active_heat_and_detaching_restores_the_original_profile()
-> anyhow::Result<()> {
    let mut study = Study::new(Project::new_room("Arbeitsstand", 5., 4., 3.)?);
    study.selected = 1;
    let c = &mut study.project.cases[1];
    c.fabric.layers[0].mm = 33.2;
    c.fabric.rsi = 0.124;
    let backup = c.wall_key();
    let mut b = Bindings::default();
    for id in 1..=4 {
        b.set(
            &wall(id, true),
            &spec(if id == 1 { "AW05" } else { "AW04" }),
        )
        .unwrap();
    }
    c.set_parts(b)?;
    let dir = std::env::temp_dir();
    let rec = study::calculate(&study.project, 1, 0, Method::Heat, &dir, &Cancel::default())?;
    assert!(study.insert(rec));
    let report = |s: &Study| match s.output(Method::Heat).unwrap() {
        study::Output::Heat(h) => (h.h, h.u, h.mass, h.interfaces.len()),
        _ => unreachable!(),
    };
    let a = report(&study);
    let path = dir.join(format!("{}.kionovbp", store::unique()));
    study.save(&path)?;
    let mut s = Study::open(&path)?;
    fs::remove_file(path)?;
    s.select_section("W-2")?;
    let b = report(&s);
    near(a.0, b.0);
    near(a.1, b.1);
    assert_ne!(a.2, b.2);
    assert_ne!(a.3, b.3);
    let after = store::fingerprint(&s.project);
    assert!(s.select_section("F-1").is_err());
    assert_eq!(after, store::fingerprint(&s.project));
    let c = &mut s.project.cases[1];
    c.fabric.outside = -12.;
    c.set_parts(Bindings::default())?;
    assert_eq!(c.wall_key(), backup);
    near(c.fabric.rsi, 0.124);
    near(c.fabric.outside, -12.);
    assert!(s.output(Method::Heat).is_none());
    s.validate()?;
    Ok(())
}

#[test]
fn different_material_values_under_one_supplier_code_roundtrip_without_overwrite() {
    // M is a catalogue-local material identifier. Only the versioned assembly
    // provides the context that makes the code unambiguous in this building.
    let mut p = house();
    let mut custom = spec("AW01");
    custom.part.revision = 2;
    custom.materials.get_mut("M").unwrap().lambda = 0.041;
    replace(&mut p.cases[0], "W-1", &custom);
    let s = Study::new(p);
    let out = std::env::temp_dir().join(store::unique());
    kionov_buildingphysics::report::export(&s, &out, Lang::De).unwrap();
    let mut restored = std::collections::BTreeMap::new();
    let mut count = 0;
    for f in fs::read_dir(&out).unwrap() {
        let path = f.unwrap().path();
        if path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("Bauteilbibliothek-")
        {
            count += 1;
            for e in Catalogue::load(&path).unwrap() {
                assert!(restored.insert(e.part.key(), e).is_none());
            }
        }
        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(out).unwrap();
    assert!(count >= 2);
    assert_eq!(restored, s.case().parts.products);
    near(restored["AW01@2"].materials["M"].lambda, 0.041);
    near(restored["AW01@1"].materials["M"].lambda, 0.036);
}

#[test]
fn legacy_refresh_updates_inherited_and_preserves_local_unbound_profiles() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(store::unique());
    fs::create_dir(&dir)?;
    let file = dir.join("Haus.bp-plan.json");
    let mut v = template();
    // Start from an unassigned plan. Give variant B a custom free wall.
    fs::write(&file, serialize(&v))?;
    let mut linked = Study::open(&file)?;
    linked.project.cases[1].fabric.layers[1].conductivity = 0.073;
    for revision in 2..=3 {
        let mut entry = Library::examples()[0].clone();
        entry.wall.revision = revision;
        entry.materials[1].lambda = if revision == 2 { 0.036 } else { 0.048 };
        for id in [1, 2, 3, 4, 5, 6, 37, 38, 39, 40, 41, 42] {
            v["catalog"][id.to_string()] = json!(entry);
        }
        v["commit"]["number"] = json!(revision);
        fs::write(&file, serialize(&v))?;
        assert!(linked.refresh()?);
        let fresh = Study::open(&file)?;
        let mut cases = linked.project.cases.clone();
        assert_eq!(json!(cases[0]), json!(fresh.project.cases[0]));
        for c in &mut cases {
            near(c.fabric.layers[1].conductivity, entry.materials[1].lambda);
            c.set_parts(Bindings::default())?;
        }
        near(
            cases[0].fabric.layers[1].conductivity,
            entry.materials[1].lambda,
        );
        assert_eq!(cases[0].active_wall(), Some(&entry));
        near(cases[1].fabric.layers[1].conductivity, 0.073);
        assert!(cases[1].active_wall().is_none());
    }
    v.as_object_mut().unwrap().remove("catalog");
    v["commit"]["number"] = json!(4);
    fs::write(&file, serialize(&v))?;
    assert!(linked.refresh()?);
    let fresh = Study::open(&file)?;
    assert_eq!(
        json!(linked.project.cases[0]),
        json!(fresh.project.cases[0])
    );
    near(linked.project.cases[1].fabric.layers[1].conductivity, 0.073);
    fs::remove_file(file)?;
    fs::remove_dir(dir)?;
    Ok(())
}
