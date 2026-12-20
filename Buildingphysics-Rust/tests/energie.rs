use kionov_buildingphysics::{
    engine::{Cancel, energy, thermal},
    model::*,
    weather::Weather,
};
#[test]
fn statische_bilanz() {
    let mut p = Project::new_room("Probe", 6., 4., 3.).unwrap();
    p.weather = Weather::example();
    p.weather_site = p.weather_key();
    for h in &mut p.weather.hours {
        h.t = 0.;
        h.rh = 60.;
        h.dni = Some(0.);
        h.ghi = Some(0.);
        h.dhi = Some(0.)
    }
    let c = &mut p.cases[0];
    c.usage.ground = 0.;
    c.usage.occupancy = 0.;
    c.usage.watt_per_m2 = 0.;
    c.usage.air_change = 0.;
    let watts = thermal::heat(c).unwrap().h * 20.;
    let r = energy::calculate(&p, &p.cases[0], &Cancel::default()).unwrap();
    assert!((r.heat - watts * 24. / 1000.).abs() < 1e-9);
    assert_eq!(r.cool, 0.);
    assert_eq!(r.zones[0][23].co2, 420.);
    assert!(r.imbalance_wh < 1e-6);
}
#[test]
fn zonen() {
    let mut p = Project::sample();
    let r = energy::calculate(&p, &p.cases[0], &Cancel::default()).unwrap();
    assert_eq!(r.zones.len(), 9);
    assert!(r.heat > 0.);
    assert!(r.imbalance_wh < 1e-4);
    p.cases[1].usage.free_floating = true;
    let s = energy::calculate(&p, &p.cases[1], &Cancel::default()).unwrap();
    assert_eq!(s.heat + s.cool, 0.);
    assert!(s.zones[1][21].air < 20.);
    assert!(s.imbalance_wh < 1e-4);
}
