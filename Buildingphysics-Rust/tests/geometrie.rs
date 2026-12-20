use kionov_buildingphysics::{
    engine::{Cancel, acoustic, light},
    model::*,
    store,
    study::*,
};
#[test]
fn measured_openings() -> anyhow::Result<()> {
    let mut m = Model::room(4., 5., 3.)?;
    let g = OpeningSize {
        offset: 0.2,
        width: 1.,
        height: 1.75,
        sill: 0.85,
    };
    m.change_opening(1, g)?;
    assert!((m.faces[2].opaque - 10.25).abs() < 1e-8);
    assert!((m.faces[2].offset(m.opening(1).unwrap().1) - 0.2).abs() < 1e-8);
    let original = store::fingerprint(&m);
    for size in [
        g,
        OpeningSize { offset: 3.1, ..g },
        OpeningSize {
            offset: 2.,
            height: 3.,
            ..g
        },
    ] {
        assert!(m.new_window(2, 2, size).is_err());
        assert_eq!(original, store::fingerprint(&m));
    }
    let space = m.faces[2].window_gap(3.).unwrap();
    m.new_window(2, 2, space)?;
    m.validate()?;
    assert!((m.faces[2].opaque - (10.25 - space.width * space.height)).abs() < 1e-8);
    let second = store::fingerprint(&m);
    assert!(m.change_opening(1, space).is_err());
    assert_eq!(second, store::fingerprint(&m));
    assert!(m.new_window(1, 1, g).is_err());
    assert_eq!(second, store::fingerprint(&m));
    let mut p = Project::sample();
    let m = &mut p.cases[1].model;
    let index = m
        .faces
        .iter()
        .position(|f| f.wall == 5 && f.outside() && f.window_gap(m.zones[f.from].height).is_some())
        .unwrap();
    let f = &m.faces[index];
    let size = f.window_gap(m.zones[f.from].height).unwrap();
    m.new_window(index, 777, size)?;
    m.validate()?;
    Ok(())
}
#[test]
fn finish_changes_only_relevant_topics() -> anyhow::Result<()> {
    let mut s = Study::sample();
    s.preset()?;
    s.selected = 1;
    let Some(Output::Light(a)) = s.output(Method::Light) else {
        panic!()
    };
    let first = a.total.stats().1;
    let Some(Output::Sound(a)) = s.output(Method::Sound) else {
        panic!()
    };
    let before = a.bands[3].rt.unwrap();
    let c = &mut s.project.cases[1];
    c.fabric.layers.last_mut().unwrap().finish = Some(Finish {
        reflectance: 0.85,
        alpha: [0.54; 7],
        source: "Kontrollfläche".into(),
    });
    for method in [Method::Heat, Method::Bridge, Method::Energy] {
        assert!(s.output(method).is_some())
    }
    for method in [Method::Light, Method::Sound] {
        assert!(s.output(method).is_none())
    }
    let e = light::calculate(&s.project, s.case(), s.zone, &Cancel::default())?
        .total
        .stats()
        .1;
    let t = acoustic::calculate(s.case(), s.zone, &Cancel::default())?.bands[3]
        .rt
        .unwrap();
    println!("Interior finish · daylight {first:.3} → {e:.3} lx · T30 {before:.5} → {t:.5} s");
    assert!(e > first && t < before);
    Ok(())
}
