use kionov_buildingphysics::{
    engine::{Cancel, acoustic, light},
    model::*,
};
#[test]
fn luz() {
    let mut p = Project::sample();
    let stop = Cancel::default();
    let m = light::calculate(&p, &p.cases[0], 3, &stop).unwrap();
    let b = light::calculate(&p, &p.cases[1], 3, &stop).unwrap();
    println!("A {:?} B {:?}", m.total.stats(), b.total.stats());
    assert!(m.total.stats().1 > 0.);
    assert!(m.reflected.stats().1 > 0.);
    p.cases[0].optics.bounces = 0;
    let flat = light::calculate(&p, &p.cases[0], 3, &stop).unwrap();
    assert!(m.total.stats().1 > flat.total.stats().1);
    p.cases[0].optics.transmittance = 0.;
    let dark = light::calculate(&p, &p.cases[0], 3, &stop).unwrap();
    assert_eq!(dark.total.stats().2, 0.);
}
#[test]
fn sound() {
    let p = Project::sample();
    let stop = Cancel::default();
    let m = acoustic::calculate(&p.cases[0], 3, &stop).unwrap();
    let b = acoustic::calculate(&p.cases[1], 3, &stop).unwrap();
    assert!(m.paths.len() >= 7);
    assert_eq!(m.paths[0].via, None);
    let ma = &m.bands[3];
    let mb = &b.bands[3];
    println!(
        "Rays {} T60: {:?} / {:?} s · ΔL = {:.1} dB · façade {:?} dB",
        m.rays,
        ma.rt,
        mb.rt,
        ma.plant.unwrap() - mb.plant.unwrap(),
        ma.composite
    );
    assert!(ma.rt.unwrap() > mb.rt.unwrap());
    assert!(ma.plant > mb.plant);
    assert!(ma.impact.is_some() && ma.air.is_some() && ma.outdoor.is_some());
    for band in m.bands {
        assert!(band.decay.windows(2).all(|s| s[1] <= s[0]));
        assert_eq!(band.decay[0], 0.)
    }
}
#[test]
fn no_fabricated_data() {
    let p = Project::new_room("Leer", 4., 5., 3.).unwrap();
    assert!(acoustic::calculate(&p.cases[0], 0, &Cancel::default()).is_err())
}
