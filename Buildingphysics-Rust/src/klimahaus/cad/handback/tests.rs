use super::*;

fn source_plan(s: &Study, ix: usize) -> Result<Value> {
    let dir = std::env::temp_dir().join(format!("kh-{}", store::unique()));
    let file = working(s, &format!("KH-02-{ix}"), &dir, Lang::De)?;
    let v = serde_json::from_slice(&store::read(&file, 64)?)?;
    fs::remove_dir_all(dir)?;
    Ok(v)
}
fn study() -> Study {
    let mut study = Study::sample();
    study.project.uid = "DEMO-HUELLE-6".into();
    study
}
fn draft(s: &Study, v: &Value) -> Result<Draft> {
    from_project(s, v, store::fingerprint(v))
}
#[test]
fn edit_two_floors_and_remove_only_current_reference() -> Result<()> {
    let mut s = study();
    let mut cfg = static137::Settings::for_case(&s.project, s.case());
    cfg.surfaces_confirmed = true;
    cfg.reference = Some(static137::saved::Saved {
        sha256: "a".repeat(64),
        template: "b".repeat(64),
        inputs: "c".repeat(64),
        scope: "d".repeat(64),
    });
    for c in &mut s.project.cases {
        c.kh_static = Some(cfg.clone());
    }
    let mut p = source_plan(&s, 0)?;
    assert_eq!(p["format_version"], 1);
    let unchanged = draft(&s, &p)?;
    assert!(unchanged.review.empty());
    assert!(unchanged.apply(&mut s).is_err());
    let other = store::fingerprint(&s.project.cases[1]);
    let heat = crate::study::Method::Energy.stamp(&s.project, 0, 0);
    p["items"][2]["a"]["y"] = json!(-0.3);
    p["items"][2]["b"]["y"] = json!(-1.6);
    p["items"][2]["height"] = json!(1.25);
    p["items"][2]["sill"] = json!(1.1);
    p["items"][4]["height"] = json!(2.15);
    p["cad_ng"]["house"]["levels"][1]["plan"]["items"][2]["height"] = json!(1.4);
    let info = &mut p["cad_ng"]["rooms"]["records"][0]["info"];
    info["name"] = json!("Studio");
    info["usage"] = json!("Ufficio");
    let active = p["items"].take();
    let mut other_items = p["cad_ng"]["house"]["levels"][1]["plan"]["items"].take();
    other_items.as_array_mut().unwrap().reverse();
    p["cad_ng"]["house"]["levels"][0]["plan"]["items"] = active;
    p["cad_ng"]["house"]["levels"][1]["plan"]["items"] = json!([]);
    p["cad_ng"]["house"]["active"] = json!(1);
    p["items"] = other_items;
    p["identities"].as_array_mut().unwrap().reverse();
    let v = draft(&s, &p)?;
    assert_eq!(v.review.changes.len(), 3);
    assert_eq!(v.review.rooms.len(), 1);
    assert!(v.review.reference);
    assert_eq!(v.review.changes[0].id, 20);
    v.apply(&mut s)?;
    let c = s.case();
    let (f, op) = c.model.opening(20).unwrap();
    assert!((op.width() - 1.30).abs() < EPS && (op.area - 1.625).abs() < EPS);
    assert!((f.offset(op) - 0.30).abs() < EPS && op.sill == 1.1);
    assert_eq!(c.model.opening(13).unwrap().1.height, 2.15);
    assert!(c.model.zones[0].name.ends_with("Studio"));
    assert_eq!(c.model.zones[0].usage, "Ufficio");
    assert_ne!(heat, crate::study::Method::Energy.stamp(&s.project, 0, 0));
    assert_ne!(c.kh_static.as_ref().unwrap(), &cfg);
    assert!(!c.kh_static.as_ref().unwrap().surfaces_confirmed);
    assert!(c.kh_static.as_ref().unwrap().reference.is_none());
    assert_eq!(other, store::fingerprint(&s.project.cases[1]));
    assert!(draft(&s, &p).is_err());
    let next = source_plan(&s, 1)?;
    assert!(draft(&s, &next)?.review.empty());
    Ok(())
}

#[test]
fn reject_wrong_base_reused_id_host_and_overlaps() -> Result<()> {
    let mut s = study();
    let file = source_plan(&s, 0)?;
    s.selected = 1;
    assert!(draft(&s, &file).is_err());
    s.selected = 0;
    let before = store::fingerprint(&s);
    let check = |edit: fn(&mut Value)| {
        let mut p = file.clone();
        p["items"][2]["height"] = json!(1.15);
        edit(&mut p);
        assert!(draft(&s, &p).is_err());
        assert_eq!(before, store::fingerprint(&s));
    };
    check(|p| p["items"][2]["host"] = json!(1));
    check(|p| p["items"][2]["a"]["x"] = json!(8.01));
    check(|p| p["items"][2]["sill"] = json!(2.5));
    check(|p| p["items"][2]["kind"] = json!("door"));
    check(|p| p["items"][0]["height"] = json!(2.2));
    check(|p| p["items"][9]["b"]["x"] = json!(1.7));
    check(|p| p["cad_ng"]["house"]["levels"][0]["clear"] = json!(4.0));
    check(|p| p["cad_ng"]["rooms"]["records"][0]["state"] = json!("review"));
    check(|p| {
        p["identities"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|t| t["slot"] == "item/3")
            .unwrap()["token"] = json!(format!("k{}", "c".repeat(40)))
    });
    check(|p| p["cad_ng"]["meta"]["uid"] = json!("demo"));
    check(|p| {
        p["items"].as_array_mut().unwrap().remove(2);
    });
    let mut p = file;
    p["items"][2]["height"] = json!(1.15);
    let v = draft(&s, &p)?;
    s.project.cases[0].fabric.uw = 1.37;
    assert!(v.apply(&mut s).is_err());
    assert!(draft(&s, &p).is_err());
    Ok(())
}

#[test]
fn exchanging_windows_is_one_edit() -> Result<()> {
    let mut s = study();
    let mut file = source_plan(&s, 0)?;
    for key in ["a", "b"] {
        let v = file["items"][9][key].take();
        file["items"][9][key] = file["items"][10][key].take();
        file["items"][10][key] = v;
    }
    let pending = draft(&s, &file)?;
    assert_eq!(pending.review.changes.len(), 2);
    pending.apply(&mut s)?;
    let model = &s.case().model;
    assert_eq!(model.opening(21).unwrap().0.from, 4);
    assert_eq!(model.opening(22).unwrap().0.from, 3);
    model.validate()?;
    Ok(())
}

#[test]
fn exchange_within_same_room_has_no_transient_collision() -> Result<()> {
    let mut s = study();
    let mut file = source_plan(&s, 1)?;
    for key in ["a", "b"] {
        let v = file["items"][9][key].take();
        file["items"][9][key] = file["items"][10][key].take();
        file["items"][10][key] = v;
    }
    let mut bad = file.clone();
    bad["items"][10]["a"] = bad["items"][9]["a"].clone();
    bad["items"][10]["b"] = bad["items"][9]["b"].clone();
    assert!(draft(&s, &bad).is_err());
    let pending = draft(&s, &file)?;
    assert_eq!(pending.review.changes.len(), 2);
    pending.apply(&mut s)?;
    let model = &s.case().model;
    let (f, a) = model.opening(57).unwrap();
    let (g, b) = model.opening(58).unwrap();
    assert!(f.offset(a) > g.offset(b));
    Ok(())
}

#[test]
fn single_level_without_source_and_reverse_endpoints() -> Result<()> {
    let mut s = study();
    s.project.uid = "Einzelplan".into();
    s.project.sample = false;
    let mut file = source_plan(&s, 1)?;
    assert!(file["cad_ng"]["house"].is_null());
    let a = file["items"][2]["a"].take();
    file["items"][2]["a"] = file["items"][2]["b"].take();
    file["items"][2]["b"] = a;
    assert!(draft(&s, &file)?.review.empty());
    file["items"][2]["height"] = json!(1.1);
    let next = draft(&s, &file)?;
    assert_eq!(next.review.changes[0].floor, 1);
    next.apply(&mut s)?;
    Ok(())
}
