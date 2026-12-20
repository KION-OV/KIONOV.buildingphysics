use kionov_buildingphysics::{
    engine::{Cancel, thermal::*},
    model::*,
};
#[test]
fn ungestoerte_platte() {
    let mut c = Project::sample().cases.remove(0);
    c.detail.strip_mm = 0.;
    c.detail.anchor_mm = 0.;
    let plane = heat(&c).unwrap();
    let b = bridge(&c, &Cancel::default()).unwrap();
    assert!(b.psi.abs() < 1e-7);
    assert!(b.chi.unwrap().abs() < 1e-7);
    assert!((b.field.surface_min - plane.interfaces.last().unwrap()).abs() < 1e-6);
    assert!((b.factor - (1. - plane.u * c.fabric.rsi)).abs() < 1e-6);
}
#[test]
fn geometrie() {
    let mut c = Project::sample().cases.remove(0);
    let stop = Cancel::default();
    c.detail.resolution = 12;
    let a = bridge(&c, &stop).unwrap();
    c.detail.resolution = 24;
    let b = bridge(&c, &stop).unwrap();
    println!(
        "Ψ coarse {:.5} fine {:.5} · χ {:.5} / {:.5} · inner {:.3} / {:.3} °C",
        a.psi,
        b.psi,
        a.chi.unwrap(),
        b.chi.unwrap(),
        a.field.surface_min,
        b.field.surface_min
    );
    assert!(a.chi.unwrap() > 0. && b.psi > 0.);
    assert!((b.field.q_inner - b.field.q_outer).abs() < 2e-6);
    c.detail.three_d = false;
    let r = bridge(&c, &stop).unwrap();
    assert_eq!(r.field.shape()[2], 1);
    assert!((r.psi - b.psi).abs() < 1e-9);
    assert!(r.chi.is_none());
    stop.stop();
    assert!(bridge(&c, &stop).is_err());
}
