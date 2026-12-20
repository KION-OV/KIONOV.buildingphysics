use super::*;

/// Two 4 x 4 m axis rectangles, 20 cm partitions and 36 cm enclosing walls.
fn pair() -> (Case, Measurement) {
    let p = Project::new_room("D", 4., 4., 3.).unwrap();
    let mut c = p.cases[0].clone();
    let m = &mut c.model;
    m.free_depth = false;
    let mut right = m.zones[0].clone();
    right.id = "room/2".into();
    for p in right.contour.iter_mut().chain(&mut right.axes) {
        p.x += 4.;
    }
    m.zones.push(right);
    let mut other = m.faces.clone();
    other.pop(); // left wall shared with the first room
    for f in &mut other {
        f.from = 1;
        f.wall += 4;
        f.a.x += 4.;
        f.b.x += 4.;
        f.openings.clear();
    }
    m.faces[1].to = Some(1);
    m.faces[1].thickness = 0.2;
    m.faces.extend(other);
    let q = Measurement {
        id: 1,
        zones: m.zones.iter().map(|z| z.id.clone()).collect(),
        internal_m3: Some(90.),
        flow_m3h: Some(180.),
        ..Default::default()
    };
    (c, q)
}

#[test]
fn no_subtraction_for_inner_partition_or_substitution_of_reported_volume() {
    let (c, mut q) = pair();
    let p = derive(&c, &q).unwrap();
    let volume = 7.64 * 3.64 * 3.;
    assert!((p.total_m3 - volume).abs() < 1e-8);
    assert!((p.difference_m3.unwrap() - (90. - volume)).abs() < 1e-8);
    assert_eq!(q.from_flow(), Some(2.));
    assert_eq!(p.floors[0].rooms, vec![1, 2]);
    q.internal_m3 = None;
    assert!(derive(&c, &q).unwrap().difference_m3.is_none());
    assert_eq!(q.from_flow(), None);
    assert_eq!(q.n50(), None);
}

#[test]
fn dividing_wall_is_a_boundary_on_either_side_when_testing_one_room() {
    let (c, mut q) = pair();
    for (i, z) in c.model.zones.iter().enumerate() {
        q.zones = BTreeSet::from([z.id.clone()]);
        let p = derive(&c, &q).unwrap();
        assert_eq!(p.floors[0].rooms, vec![i + 1]);
        assert!((p.total_m3 - 3.72 * 3.64 * 3.).abs() < 1e-8);
    }
}

#[test]
fn no_prism_from_missing_rooms_stale_geometry_or_uneven_heights() {
    let (mut c, mut q) = pair();
    let error = |c: &Case, q: &Measurement| derive(c, q).unwrap_err();
    q.zones.insert("missing".into());
    assert_eq!(error(&c, &q), Reason::Rooms);
    q.zones.remove("missing");
    c.model.stale = true;
    assert_eq!(error(&c, &q), Reason::Model);
    c.model.stale = false;
    c.model.zones[1].height = 3.01;
    assert_eq!(error(&c, &q), Reason::Height);
    c.model.zones[1].height = 3.;
    c.model.zones[1].inside = false;
    assert_eq!(error(&c, &q), Reason::Rooms);
    c.model.zones[1].inside = true;
    let mut extra = c.model.faces[0].clone();
    extra.thickness += 0.1;
    c.model.faces.push(extra);
    assert_eq!(error(&c, &q), Reason::Contour);
    c.model.faces.pop();
    c.model.faces.pop();
    assert_eq!(error(&c, &q), Reason::Contour);
}
