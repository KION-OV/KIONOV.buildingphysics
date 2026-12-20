use super::*;
use static137::parcel::{Area, Spec};

fn ring(start: f64, end: f64, y: f64, top: f64) -> Vec<Pt> {
    vec![
        Pt { x: start, y },
        Pt { x: end, y },
        Pt { x: end, y: top },
        Pt { x: start, y: top },
    ]
}
fn study() -> Study {
    let mut study = Study::sample();
    study.project.uid = "DEMO-HUELLE-6".into();
    let mut cfg = static137::Settings::for_case(&study.project, study.case());
    cfg.surfaces_confirmed = true;
    cfg.audit.facts.insert("water_verified".into());
    let mut left = ring(-20., -12., -24., -20.);
    left.insert(1, Pt { x: -18., y: -24. });
    cfg.parcel = Some(Plot {
        name: "Probe".into(),
        boundary: ring(-50., 50., -50., 50.),
        auto_roof: Some(16),
        remainder: Some(14),
        areas: vec![
            Area {
                row: 17,
                ring: left,
                name: "Stein".into(),
                roof: false,
            },
            Area {
                row: 17,
                ring: ring(-12., -8., -24., -20.),
                name: "Weg".into(),
                roof: false,
            },
            Area {
                row: 0,
                ring: ring(32., 34., 32., 34.),
                name: "Wald".into(),
                roof: false,
            },
        ],
        types: BTreeMap::from([
            (16, Spec { kind: 7, route: 4 }),
            (17, Spec { kind: 5, route: 1 }),
        ]),
    });
    cfg.reference = Some(static137::saved::Saved {
        sha256: "a".repeat(64),
        template: "b".repeat(64),
        inputs: "c".repeat(64),
        scope: "d".repeat(64),
    });
    for c in &mut study.project.cases {
        c.kh_static = Some(cfg.clone())
    }
    study
}
fn work(s: &Study) -> Result<Value> {
    let dir = std::env::temp_dir().join(format!("kh-{}", store::unique()));
    let file = crate::klimahaus::cad::working(s, "KH-30-0", &dir, Lang::It)?;
    let v = serde_json::from_slice(&store::read(&file, 64)?)?;
    fs::remove_dir_all(dir)?;
    Ok(v)
}
fn move_at(v: &mut Value, x: f64, y: f64, dx: f64, dy: f64) {
    let mut count = 0;
    for line in v["items"].as_array_mut().unwrap() {
        for k in ["a", "b"] {
            let p = &mut line[k];
            if p["x"] == x && p["y"] == -y {
                p["x"] = json!(x + dx);
                p["y"] = json!(-y - dy);
                count += 1;
            }
        }
    }
    assert!(count >= 2)
}
fn draft(s: &Study, v: &Value) -> Result<Draft> {
    super::super::from_project(s, v, store::fingerprint(v))
}
#[test]
fn shared_edges_reversal_and_unchanged_energy() -> Result<()> {
    let mut s = study();
    let mut v = work(&s)?;
    let other = s.project.cases[1].clone();
    let energy = crate::study::Method::Energy.stamp(&s.project, 0, 0);
    for line in v["items"].as_array_mut().unwrap() {
        let a = line["a"].take();
        line["a"] = line["b"].take();
        line["b"] = a;
    }
    v["items"].as_array_mut().unwrap().reverse();
    v["identities"].as_array_mut().unwrap().reverse();
    assert!(draft(&s, &v)?.review.empty());
    move_at(&mut v, -12., -24., 1., 0.);
    move_at(&mut v, -12., -20., 1., 0.);
    move_at(&mut v, -18., -24., 0., -1.);
    move_at(&mut v, 50., 50., 1., 0.);
    move_at(&mut v, 34., 34., 1., 0.);
    let d = draft(&s, &v)?;
    let p = d.review.parcel.as_ref().unwrap();
    assert!(d.review.reference);
    assert_eq!(p.patches.len(), 3);
    assert_eq!(p.points.len(), 7);
    assert_eq!(p.before.total_m2, 10000.);
    assert_eq!(p.after.total_m2, 10050.);
    assert_eq!(p.before.excluded_m2, 4.);
    assert_eq!(p.after.excluded_m2, 5.);
    assert_eq!(p.after.allocated[&17], 52.5);
    assert_eq!(p.patches[0].before_m2, 32.);
    assert_eq!(p.patches[0].after_m2, 40.5);
    assert_eq!(p.patches[1].after_m2, 12.);
    d.apply(&mut s)?;
    let cfg = s.case().kh_static.as_ref().unwrap();
    assert!(cfg.surfaces_confirmed && cfg.reference.is_none() && !cfg.audit.has("water_verified"));
    assert_eq!(energy, crate::study::Method::Energy.stamp(&s.project, 0, 0));
    assert_eq!(
        store::fingerprint(&other),
        store::fingerprint(&s.project.cases[1])
    );
    assert!(draft(&s, &v).is_err());
    assert!(draft(&s, &work(&s)?)?.review.empty());
    Ok(())
}

#[test]
fn wrong_variant_broken_loops_reused_ids_and_overlaps() -> Result<()> {
    let mut s = study();
    let clean = work(&s)?;
    s.selected = 1;
    assert!(draft(&s, &clean).is_err());
    s.selected = 0;
    let reject = |v: &Value| assert!(draft(&s, v).is_err());
    let mut v = clean.clone();
    v["items"][0]["a"]["x"] = json!(-55.);
    reject(&v);
    v = clean.clone();
    let token = v["identities"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["slot"] == "item/1")
        .unwrap();
    token["token"] = json!("new-line");
    reject(&v);
    v = clean.clone();
    v["items"].as_array_mut().unwrap().remove(0);
    reject(&v);
    v = clean.clone();
    move_at(&mut v, 32., 32., -80., -80.);
    move_at(&mut v, 34., 32., -80., -80.);
    reject(&v);
    v = clean.clone();
    move_at(&mut v, 34., 34., 20., 0.);
    reject(&v);
    v = clean.clone();
    let q = derive(&s.project, s.case())?.parcel.unwrap();
    let a = q
        .parts
        .iter()
        .find(|p| p.role == Role::Projection)
        .unwrap()
        .geometry
        .outer[0];
    move_at(&mut v, a.x, a.y, 0.2, 0.);
    reject(&v);
    v = clean;
    move_at(&mut v, 50., 50., 1., 0.);
    let before = store::fingerprint(&s);
    let d = draft(&s, &v)?;
    s.project.cases[0].kh_static.as_mut().unwrap().reference = None;
    assert_ne!(before, store::fingerprint(&s));
    let at = store::fingerprint(&s);
    assert!(d.apply(&mut s).is_err());
    assert_eq!(at, store::fingerprint(&s));
    Ok(())
}
