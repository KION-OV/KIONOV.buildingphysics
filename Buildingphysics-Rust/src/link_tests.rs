use super::*;
use crate::{
    engine::Cancel,
    study::{Method, calculate},
};
fn fixture() -> Study {
    let p = Project::from_plan(HOF.as_bytes()).unwrap();
    let mut s = Study::new(p.clone());
    s.link = Some(Link {
        ansicht: None,
        path: "test.kplan".into(),
        base: p,
        revision: 1,
        stamp: None,
        changed: false,
        issue: None,
    });
    s
}
fn next(s: &Study) -> Project {
    let mut p = s.link.as_ref().unwrap().base.clone();
    p.source = "next".into();
    p
}
#[test]
fn window_preserves_variant_and_detail() {
    let mut s = fixture();
    s.project.cases[1].usage.shade = 0.43;
    s.project.cases[1].model.resize(21, 2.1, 0.9).unwrap();
    let mut p = next(&s);
    for c in &mut p.cases {
        c.fabric.uw = 0.81;
        c.model.resize(24, 1.0, 0.85).unwrap();
    }
    for method in [Method::Heat, Method::Bridge] {
        let r = calculate(&s.project, 0, 0, method, Path::new("."), &Cancel::default()).unwrap();
        assert!(s.insert(r));
    }
    assert!(s.apply_plan(p.clone(), 2).unwrap());
    assert_eq!(s.records.len(), 1);
    assert!(s.output(Method::Bridge).is_some());
    assert_eq!(s.project.cases[1].usage.shade, 0.43);
    for (i, c) in s.project.cases.iter().enumerate() {
        assert_eq!(c.fabric.uw, 0.81);
        assert!((c.model.opening(24).unwrap().1.width() - 1.).abs() < 1e-8);
        assert!((c.model.opening(21).unwrap().1.width() - [2., 2.1][i]).abs() < 1e-8);
    }
    assert!(!s.apply_plan(p, 2).unwrap());
}
#[test]
fn atomic_conflict_and_recovery() {
    let mut s = fixture();
    s.project.cases[1].model.resize(21, 2.1, 0.9).unwrap();
    let mut p = next(&s);
    for c in &mut p.cases {
        c.model.resize(21, 2.2, 0.9).unwrap();
    }
    let before = store::fingerprint(&s);
    assert!(s.apply_plan(p.clone(), 2).is_err());
    assert_eq!(before, store::fingerprint(&s));
    s.project.cases[1].model = s.project.cases[0].model.clone();
    assert!(s.apply_plan(p, 2).unwrap());
    let mut p = next(&s);
    p.uid = "another".into();
    assert!(s.apply_plan(p, 3).is_err());
    assert!(s.apply_plan(next(&s), 1).is_err());
}
#[test]
fn overlapping_material_edits_are_not_lost() {
    let mut s = fixture();
    s.project.cases[1].fabric.uw = 0.85;
    let mut p = next(&s);
    p.cases[0].fabric.uw = 0.72;
    assert!(s.apply_plan(p, 2).is_err());
    assert_eq!(s.project.cases[1].fabric.uw, 0.85);
}
