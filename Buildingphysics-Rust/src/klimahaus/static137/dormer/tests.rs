use super::*;
use Outcome::{Exception, Failed, Met, Missing};

fn example() -> Projection {
    let s: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../Beispiel/KlimaHaus-Dachgauben.json"
    ))
    .unwrap();
    let entry: Entry =
        serde_json::from_value(s["variants"]["A"]["dormers"]["items"][0].clone()).unwrap();
    Projection {
        id: "DG-01".into(),
        room: 6,
        floor: 1,
        key: "k".into(),
        source: "s".into(),
        pitch: 35.,
        plan_deg: 180.,
        north: Some(0.),
        projected_m2: 3.36,
        patch_m2: 3.36 / 35f64.to_radians().cos(),
        roof_m2: 24.2,
        entry,
    }
}
#[test]
fn same_sides_and_unknown() {
    assert_eq!(
        assess::compare(Some(0.152), &[Some(0.152), Some(0.152)]),
        Met
    );
    assert_eq!(
        assess::compare(Some(0.152), &[Some(0.152), Some(0.151)]),
        Failed
    );
    assert_eq!(assess::compare(Some(0.152), &[None, Some(0.153)]), Failed);
    assert_eq!(assess::compare(Some(0.152), &[None]), Missing);
    assert_eq!(assess::compare(None, &[Some(0.152)]), Missing);
    assert_eq!(assess::compare(Some(0.152), &[]), Missing);
}
#[test]
fn cold_zone_north_and_rotation() {
    let mut p = example();
    let mut f = Glazing {
        protected: Some(false),
        ..Default::default()
    };
    assert_eq!(assess::glazing(&p, &f, 0, "E").shade, Failed);
    assert_eq!(
        assess::glazing(&p, &f, 0, "F").exception.as_deref(),
        Some("F")
    );
    for (angle, expect) in [
        (0., Exception),
        (22.49, Exception),
        (22.5, Failed),
        (45., Failed),
        (315., Failed),
        (337.5, Exception),
    ] {
        f.plan_deg = Some(angle);
        assert_eq!(assess::glazing(&p, &f, 0, "E").shade, expect);
    }
    p.north = Some(315.);
    f.plan_deg = Some(315.);
    let w = assess::glazing(&p, &f, 0, "E");
    assert_eq!(w.azimuth, Some(0.));
    assert_eq!(w.exception.as_deref(), Some("N"));
    p.north = None;
    assert_eq!(assess::glazing(&p, &f, 0, "E").shade, Missing);
    f.protected = Some(true);
    assert_eq!(assess::glazing(&p, &f, 0, "E").shade, Met);
}
#[test]
fn glazing_reference_and_units() {
    let mut p = example().entry;
    assert!(p.check().is_ok());
    p.windows[0].width = Some(0.7);
    assert!(p.check().is_err());
    p.windows[0].width = Some(1.2);
    p.windows[0].declaration.as_mut().unwrap().source.clear();
    assert!(p.check().is_err());
    p.windows[0].declaration = None;
    assert!(p.check().is_ok());
    p.unglazed = true;
    assert!(p.check().is_err());
    p.unglazed = false;
    p.windows[0].plan_deg = Some(360.);
    assert!(p.check().is_err());
    p.windows[0].plan_deg = None;
    p.windows[0].width = Some(-0.2);
    assert!(p.check().is_err());
    p.windows.clear();
    p.sides.push(Some(0.));
    assert!(p.check().is_err());
    p.sides.pop();
    p.reference.push('\n');
    assert!(p.check().is_err());
}
fn live() -> Result<()> {
    let src = PathBuf::from(std::env::var("KIONOV_KH_REFERENCE")?);
    let mut study = super::super::tests::dach::gable(&src, 35.)?;
    super::super::apply(
        &mut study,
        include_bytes!("../../../../Beispiel/KlimaHaus-Dachgauben.json"),
    )?;
    let t = Template::load(None)?;
    for (n, c) in study.project.cases.iter().take(2).enumerate() {
        let p = &study.project;
        let s = Settings::for_case(p, c);
        let mut bare = s.clone();
        bare.dormers = Survey::default();
        let base = calculate(&t, p, c, &bare, false)?;
        let run = calculate(&t, p, c, &s, false)?;
        assert_eq!(run.plan.fields, base.plan.fields);
        assert!(run.result.annual_complete(), "{:?}", run.result.issues);
        let data = run.result.review.dormers.as_ref().unwrap();
        assert_eq!(data.zone, "E");
        assert_eq!(data.outcome, Met, "{data:?}");
        assert_eq!(data.rows.len(), 2);
        let choice = s.audit.light_rooms.get(&s.dormers.items[0].room).unwrap();
        let std = review::daylight::geometry(c, 5, choice);
        let light = review::daylight::with_dormers(c, 5, choice, &s.dormers);
        assert_eq!(light.dormers.len(), 1 + n);
        assert!(
            (light.glass_m2.unwrap() - std.glass_m2.unwrap() - if n == 0 { 0.88 } else { 1.15 })
                .abs()
                < 1e-8
        );
        assert!(light.over_floor.is_some() && light.over_wall.is_none());
        let mut without = s.dormers.clone();
        without.items[0].windows[0].declaration = None;
        let open = review::daylight::with_dormers(c, 5, choice, &without);
        assert!(open.over_floor.is_none() && open.notes.iter().any(|n| n == "dormer-glass"));
        let mut planes = candidates(p, c, &s)?;
        assert_eq!(planes.len(), if n == 0 { 5 } else { 7 });
        let plane = planes.remove(0);
        let sample = proposal(&c.model, &Survey::default(), &plane).unwrap();
        assert!(plane.contains(&c.model, &sample.points) && !sample.confirmed);
        assert_eq!(
            data.rows[0].position.plan_deg,
            if n == 0 { 180. } else { 270. }
        );
        assert_eq!(
            data.rows[1].position.plan_deg,
            if n == 0 { 0. } else { 90. }
        );
        let mut survey = s.dormers.clone();
        let mut pos = run.plan.dormers.clone();
        let mut roof = run.result.review.opaque.clone().unwrap();
        let summary = |v: &Survey, items: &[Projection], r: &opaque::Summary| {
            read(v, items, Some(r)).unwrap()
        };
        survey.total = Some(3);
        assert_eq!(summary(&survey, &pos, &roof).count, Failed);
        survey.total = Some(2);
        survey.all_confirmed = false;
        assert_eq!(summary(&survey, &pos, &roof).outcome, Missing);
        survey.all_confirmed = true;
        roof.zone = "D".into();
        assert_eq!(summary(&survey, &pos, &roof).outcome, Failed);
        roof.zone = "E".into();
        pos[0].entry.windows[0].protected = Some(false);
        assert_eq!(summary(&survey, &pos, &roof).outcome, Failed);
        roof.zone = "F".into();
        assert_eq!(summary(&survey, &pos, &roof).outcome, Met);
        pos[0].entry.junction = None;
        assert_eq!(summary(&survey, &pos, &roof).outcome, Missing);
        pos[0].entry.junction = Some(false);
        assert_eq!(summary(&survey, &pos, &roof).outcome, Failed);
        let mut bad = s.clone();
        bad.dormers.items[1] = bad.dormers.items[0].clone();
        assert!(crate::klimahaus::derive_with(p, c, &bad).is_err());
        bad = s.clone();
        bad.dormers.items[1].room = c.model.zones[1].id.clone();
        assert!(crate::klimahaus::derive_with(p, c, &bad).is_err());
        bad = s.clone();
        bad.dormers.items[1].junction = Some(false);
        let denied = calculate(&t, p, c, &bad, false)?;
        assert!(
            !denied.result.annual_complete()
                && denied.result.issues.iter().any(|q| q == "dormer-check")
        );
    }
    Ok(())
}
#[test]
#[ignore = "uses the synthetic annual study and local 1.3.7"]
fn roof_climate_coverage_and_real_values() -> Result<()> {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(live)?
        .join()
        .unwrap()
}
