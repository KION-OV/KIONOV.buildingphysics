use kionov_buildingphysics::{model::*, weather::*};
#[test]
fn beispiel() {
    let p = Project::sample();
    p.validate().unwrap();
    assert_eq!(p.cases[0].model.zones.len(), 9);
    for (c, fa, wa) in [(&p.cases[0], 3., 22.8), (&p.cases[1], 3.3, 22.5)] {
        let (f, o) = c.model.opening(21).unwrap();
        assert!(c.model.zones[f.from].name.starts_with("0.04"));
        assert!((o.area - fa).abs() < 1e-8);
        assert!((c.model.wall_stats(5).1 - wa).abs() < 1e-8)
    }
    let q = Project::import_study(
        &serde_json::from_str(include_str!("../fixtures/Import-Pilot.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(q.cases[1].model.opening(21).unwrap().1.sill, 0.85);
}
#[test]
fn grenzen() {
    let mut p = Project::new_room("Eigenes Bauteil", 4., 5., 3.).unwrap();
    p.validate().unwrap();
    assert!(p.cases[1].model.resize(1, 14., 1.).is_err());
    p.add_variant(1).unwrap();
    assert_eq!(p.cases[2].name, "C");
    p.cases[1].model.stale = true;
    assert!(p.cases[1].model.ready().is_err());
    let mut v: serde_json::Value = serde_json::from_str(HOF).unwrap();
    v["model"]["faces"][0]["from"] = 999.into();
    assert!(Project::from_plan(&serde_json::to_vec(&v).unwrap()).is_err())
}
#[test]
fn klima() {
    let mut p = Project::sample();
    let w = &p.weather;
    assert_eq!(w.hours.len(), 24);
    assert!((w.aggregate(&p.cases[0].moisture)[0].rain - 57.7).abs() < 0.01);
    let b = w.csv(0, 24).unwrap();
    assert_eq!(Weather::from_csv("x", &b).unwrap().hours.len(), 24);
    let mut gap = w.clone();
    gap.hours.remove(4);
    assert!(gap.validate().is_err());
    p.site = Site::preset("AT");
    assert!(p.check_weather().is_err());
    assert!(sun_vector(0., 0., 81, 12.).z > 0.99)
}
