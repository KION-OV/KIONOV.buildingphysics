use kionov_buildingphysics::{
    model::*,
    report,
    rules::{self, State},
    store,
    study::*,
};
#[test]
fn areas_and_scopes() {
    for (i, pkg) in rules::all(Lang::De).iter().enumerate() {
        let mut site = Site::preset(COUNTRIES[i]);
        let key = site.key();
        assert_eq!(pkg.subjects.len(), 13);
        assert_eq!(pkg.code, COUNTRIES[i]);
        assert_eq!(rules::state(pkg, &site, 0, None), State::Missing);
        site.region = pkg.areas[0].clone();
        assert_ne!(site.key(), key);
        for j in 0..SUBJECTS.len() {
            assert_eq!(rules::state(pkg, &site, j, None), State::Unreviewed)
        }
        let mut note = Note::default();
        note.source = "Quelle".into();
        assert_eq!(rules::state(pkg, &site, 0, Some(&note)), State::Missing);
        note.edition = "Test".into();
        note.clause = "B".into();
        assert_eq!(rules::state(pkg, &site, 0, Some(&note)), State::Draft);
        let mut other = site.clone();
        other.country = COUNTRIES[(i + 1) % 3].into();
        assert_eq!(rules::state(pkg, &other, 0, Some(&note)), State::Outside);
        let k = site.key();
        site.date = "2024-02-29".into();
        assert!(site.validate().is_ok());
        assert_ne!(k, site.key());
        site.date = "2023-02-29".into();
        assert!(site.validate().is_err());
        assert_eq!(rules::state(pkg, &site, 0, Some(&note)), State::Missing);
    }
}
#[test]
fn pure_component() -> anyhow::Result<()> {
    let mut s = Study::new(Project::new_detail("Schichttest")?);
    s.preset()?;
    assert_eq!(s.records.len(), 4);
    assert!(s.output(Method::Energy).is_none());
    assert!(s.output(Method::Light).is_none());
    let Some(Output::Heat(h)) = s.output(Method::Heat) else {
        panic!()
    };
    assert!((h.u - h.h).abs() < 1e-10);
    assert!((h.opaque - 1.).abs() < 1e-10);
    assert!(
        report::metrics(&s, 0, Lang::De)
            .iter()
            .all(|q| q.subject.unwrap() <= 2)
    );
    Ok(())
}
#[test]
fn source_filter_and_stale_records() -> anyhow::Result<()> {
    let mut s = Study::sample();
    s.preset()?;
    s.selected = 1;
    s.project.cases[1].model.resize(21, 2.1, 0.9)?;
    let mut n = Note {
        source: "do not print this note".into(),
        ..Default::default()
    };
    let key = s.project.site.key();
    s.project
        .notes
        .entry(key.clone())
        .or_default()
        .insert(7, n.clone());
    n.include = true;
    n.source = "public annotation".into();
    s.project.notes.entry(key).or_default().insert(5, n);
    let dir = std::path::PathBuf::from("target").join(format!("Testbericht-{}", store::unique()));
    report::export(&s, &dir, Lang::It)?;
    assert!(report::export(&s, &dir, Lang::De).is_err());
    let json = std::fs::read_to_string(dir.join("Relazione-IT.json"))?;
    assert!(!json.contains("do not print this note"));
    assert!(json.contains("public annotation"));
    let doc: serde_json::Value = serde_json::from_str(&json)?;
    assert_eq!(doc["approved"], false);
    assert_eq!(doc["calculations"].as_array().unwrap().len(), 6);
    let pdf = std::fs::read(dir.join("Relazione-IT.pdf"))?;
    assert!(pdf.starts_with(b"%PDF-1.7"));
    assert!(pdf.ends_with(b"%%EOF\n"));
    assert!(dir.join("Relazione-IT.csv").is_file());
    Ok(())
}
#[test]
fn pilot_notes() -> anyhow::Result<()> {
    let mut v: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/Import-Pilot.json"))?;
    v["targetMs"] = serde_json::Value::Null;
    v["notes"]["RT"] = serde_json::json!({"source":"Prüfprotokoll Ω","edition":"1","include":true});
    let p = Project::import_study(&v)?;
    assert_eq!(p.notes[&p.site.key()][&7].source, "Prüfprotokoll Ω");
    assert!(p.check_weather().is_ok());
    assert!((p.cases[0].model.opening(21).unwrap().1.area - 3.).abs() < 1e-10);
    v["context"]["revision"] = "B".into();
    assert!(Project::import_study(&v).is_err());
    Ok(())
}
