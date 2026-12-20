use kionov_buildingphysics::{
    model::*,
    rules::{self, State},
    study::Study,
};
#[test]
fn contexts_of_each_subject() -> anyhow::Result<()> {
    let mut count = 0;
    for package in rules::all(Lang::De) {
        let base = Site::preset(&package.code);
        for (idx, id) in rules::IDS.iter().enumerate() {
            assert!(package.subjects.iter().any(|val| val == id));
            let mut site = base.clone();
            let note = Note {
                source: "Prüfquelle".to_string(),
                edition: "Beispiel 2026".to_string(),
                clause: "§ X".to_string(),
                ..Default::default()
            };
            assert_eq!(
                rules::state(package, &site, idx, Some(&note)),
                State::Missing
            );
            for area in &package.areas {
                site.region = area.clone();
                site.date = "2024-02-29".into();
                assert_eq!(rules::state(package, &site, idx, None), State::Unreviewed);
                assert_eq!(rules::state(package, &site, idx, Some(&note)), State::Draft);
                assert_ne!(site.key(), site.key_at("future edition"));
                let mut broken = note.clone();
                broken.edition.clear();
                assert_eq!(
                    rules::state(package, &site, idx, Some(&broken)),
                    State::Missing
                );
                let mut changed = site.clone();
                changed.kind = "renovation".into();
                assert_ne!(site.key(), changed.key());
                changed = site.clone();
                changed.use_case = "office".into();
                assert_ne!(site.key(), changed.key());
                changed = site.clone();
                changed.date = "2024-03-01".into();
                assert_ne!(site.key(), changed.key());
                site.date = "2025-02-29".into();
                assert_eq!(
                    rules::state(package, &site, idx, Some(&note)),
                    State::Missing
                );
            }
            site.date = "2024-12-31".into();
            site.region = "--".into();
            assert_eq!(
                rules::state(package, &site, idx, Some(&note)),
                State::Outside
            );
            site.region = package.areas[0].clone();
            site.country = if site.country == "AT" { "IT" } else { "AT" }.into();
            assert_eq!(
                rules::state(package, &site, idx, Some(&note)),
                State::Outside
            );
            count += 1;
        }
        println!(
            "{} · {} · {} regions · 13 open topics",
            package.code,
            package.edition,
            package.areas.len()
        );
    }
    assert_eq!(count, 39);
    Ok(())
}
#[test]
fn immutable_reference_and_new_study() -> anyhow::Result<()> {
    let mut s = Study::sample();
    s.preset()?;
    s.selected = 1;
    let mut next = s.baseline();
    next.validate()?;
    assert!(next.records.is_empty());
    assert_ne!(s.project.uid, next.project.uid);
    next.project.cases[1].model.resize(21, 2.1, 0.9)?;
    for (c, area) in [
        (&s.project.cases[0], 3.),
        (&s.project.cases[1], 3.3),
        (&next.project.cases[0], 3.3),
        (&next.project.cases[1], 3.15),
    ] {
        assert!((c.model.opening(21).unwrap().1.area - area).abs() < 1e-10)
    }
    for _ in 0..130 {
        next.project.add_variant(0)?;
    }
    assert_eq!(next.project.cases.len(), 132);
    next.validate()?;
    Ok(())
}
