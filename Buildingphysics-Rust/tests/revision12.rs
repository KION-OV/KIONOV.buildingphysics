use kionov_buildingphysics::{
    engine::{Cancel, joint_hygro as ham},
    store,
    study::Study,
};
#[test]
fn reuse_verified_sections_only() -> anyhow::Result<()> {
    let mut p = Study::sample().project;
    p.cases[0].moisture.hours = 3;
    let root = store::local().join("tests").join(store::unique());
    let run = |p: &kionov_buildingphysics::model::Project, prev| {
        ham::calculate_revision(p, 0, &root, &Cancel::default(), prev, |_, _| {})
    };
    let a = run(&p, None)?;
    let b = run(&p, Some(&a))?;
    assert_eq!(b.count(), 12);
    assert!(
        b.rows
            .iter()
            .filter_map(ham::Row::reading)
            .all(|r| r.reused)
    );
    let old = b.rows.iter().find_map(ham::Row::reading).unwrap();
    let file = root.join(&old.run).join("result.json");
    std::fs::write(&file, b"invalid")?;
    let c = run(&p, Some(&b))?;
    assert_eq!(c.count(), 12);
    assert!(
        c.rows
            .iter()
            .filter_map(ham::Row::reading)
            .any(|r| !r.reused)
    );
    assert!(
        c.rows
            .iter()
            .filter_map(ham::Row::reading)
            .any(|r| r.reused)
    );
    p.cases[0].moisture.room_rh = 44.;
    let d = run(&p, Some(&c))?;
    assert_eq!(d.count(), 12);
    assert!(
        d.rows
            .iter()
            .filter_map(ham::Row::reading)
            .all(|r| !r.reused)
    );
    Ok(())
}

#[test]
fn installation_by_window_and_revision() -> anyhow::Result<()> {
    use kionov_buildingphysics::library::joints::Kind::*;
    let mut study = ham::installation_example()?;
    let root = store::local().join("tests").join(store::unique());
    let c = &mut study.project.cases[1];
    c.moisture.hours = 3;
    c.ham_details.as_mut().unwrap().gap_curve = None;
    let pending = ham::preview(&study.project, 1)?;
    assert_eq!(
        pending
            .rows
            .iter()
            .filter(
                |r| matches!(&r.status,ham::Status::Open(reason) if reason.contains("Montagefuge"))
            )
            .count(),
        60
    );
    study.project.cases[1]
        .ham_details
        .as_mut()
        .unwrap()
        .gap_curve = Some(1);
    let initial = ham::calculate(&study.project, 1, &root, &Cancel::default(), |_, _| {})?;
    for r in &initial.rows {
        if r.reading().is_none() {
            println!("{:?} {:?}", r.line.parts, r.status);
        }
    }
    assert_eq!(initial.count(), 120);
    let id = *study.case().model.window_details.keys().next().unwrap();
    let part = format!("F-{id}");
    let target = initial
        .rows
        .iter()
        .find(|r| r.line.kind == Jamb && r.line.parts[1] == part)
        .unwrap();
    let data = target.reading().unwrap().fields(&root)?;
    let spec = &study.case().model.window_details[&id];
    let axes = &data.project["axes"];
    for mm in [spec.recess - 3., spec.recess, spec.recess + spec.frame] {
        assert!(
            axes[0]
                .as_array()
                .unwrap()
                .iter()
                .any(|q| (q.as_f64().unwrap() * 1000. - mm).abs() < 0.001)
        );
    }
    assert!(
        data.project["materials"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["name"].as_str().unwrap().contains("Isover"))
    );
    study.project.cases[1]
        .model
        .window_details
        .get_mut(&id)
        .unwrap()
        .recess += 7.;
    let updated = ham::calculate_revision(
        &study.project,
        1,
        &root,
        &Cancel::default(),
        Some(&initial),
        |_, _| {},
    )?;
    assert_eq!(updated.count(), 120);
    for row in &updated.rows {
        assert_eq!(row.reading().unwrap().reused, row.line.parts[1] != part);
    }
    Ok(())
}

#[test]
fn linked_window_changes_only_four_lines() -> anyhow::Result<()> {
    use serde_json::{Value, json};
    let root = store::local().join("tests").join(store::unique());
    std::fs::create_dir_all(&root)?;
    let path = root.join("D02.bp-plan.json");
    let template = ham::installation_example()?;
    let c = template.case();
    let mut plan: Value =
        serde_json::from_slice(include_bytes!("../fixtures/Plan-BZ-Synthetisch.json"))?;
    plan["meta"] = json!({"uid":"BP12","project":"Haus am Hof","code":"BP"});
    plan["parts"] = json!(c.parts);
    plan["model"]["window_details"] = json!(c.model.window_details);
    plan["commit"] = json!({"number":1});
    std::fs::write(&path, serde_json::to_vec(&plan)?)?;
    let mut s = Study::open(&path)?;
    s.project.site.oriented = true;
    s.project.weather = kionov_buildingphysics::weather::Weather::example();
    s.project.weather_site = s.project.weather_key();
    s.project.cases[0].ham_details = c.ham_details.clone();
    s.project.cases[0].moisture.hours = 3;
    let a = ham::calculate(&s.project, 0, &root, &Cancel::default(), |_, _| {})?;
    assert_eq!(a.count(), 120);
    s.accept_survey(a)?;
    let id = c.model.window_details.keys().next().unwrap().to_string();
    plan["model"]["window_details"][&id]["recess"] = json!(139.);
    plan["commit"]["number"] = json!(2);
    std::fs::write(&path, serde_json::to_vec(&plan)?)?;
    assert!(s.refresh()?);
    assert!(s.survey(0).is_none());
    let b = ham::calculate_revision(
        &s.project,
        0,
        &root,
        &Cancel::default(),
        s.joint_runs.first(),
        |_, _| {},
    )?;
    assert_eq!(b.count(), 120);
    assert_eq!(
        b.rows
            .iter()
            .filter_map(ham::Row::reading)
            .filter(|v| v.reused)
            .count(),
        116
    );
    Ok(())
}
#[test]
fn recorded_curves_and_timing() -> anyhow::Result<()> {
    use kionov_buildingphysics::{engine::hygro, library::components::Catalogue};
    let catalogue =
        Catalogue::parse(include_bytes!("../fixtures/Tampere/Bibliothek.json")).unwrap();
    let mut n = 0;
    for comp in catalogue.iter().filter(|c| c.part.id.starts_with("FI-")) {
        let m = &comp.materials[&comp.part.id];
        assert_eq!(
            hygro::CURVES
                .iter()
                .filter(|v| v["source"] == m.source)
                .count(),
            1
        );
        n += 1;
    }
    assert_eq!(n, 20);
    assert_eq!(hygro::output_stride(26304, 24, 500), 27);
    assert_eq!(hygro::output_stride(26304, 24, 2000), 53);
    assert_eq!(hygro::output_stride(24, 3, 2000), 3);
    Ok(())
}
