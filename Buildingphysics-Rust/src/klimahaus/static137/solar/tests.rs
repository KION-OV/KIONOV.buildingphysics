use super::*;
use placement::installation;
fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Pt> {
    vec![
        Pt { x, y },
        Pt { x: x + w, y },
        Pt { x: x + w, y: y + h },
        Pt { x, y: y + h },
    ]
}
fn roof() -> Roof {
    Roof {
        floor: 1,
        rings: vec![rect(0., 0., 12., 8.)],
        ridges: vec![Ridge {
            normal: [0., 1.],
            ridge: 4.,
            tilt: 35.,
        }],
        dormers: vec![],
        north: Some(0.),
        footprint: Some(96.),
    }
}
fn array() -> Array {
    Array {
        rows: 2,
        columns: 3,
        tilt: 35.,
        flush: Some(true),
        ..Default::default()
    }
}
fn survey() -> Survey {
    Survey {
        arrays: vec![array()],
        projected: true,
        ..Default::default()
    }
}

fn sized(roof: &Roof, q: &Survey, required: f64) -> Balance {
    let layout = arrange(roof, q).unwrap();
    let mut b = Balance {
        pv: true,
        inputs: q
            .inputs(layout.footprint)
            .unwrap()
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
        layout: Some(layout),
        ..Default::default()
    };
    b.requirement(
        true,
        1000. * required / roof.footprint.unwrap(),
        b.cell("G42"),
        roof.footprint,
        false,
    );
    b
}
#[test]
fn extension_uses_only_the_missing_whole_modules_and_preserves_every_previous_position() {
    let mut q = survey();
    q.confirmed = true;
    q.setback = 0.02;
    q.arrays.push(Array {
        kind: Kind::Thermal,
        columns: 2,
        rows: 1,
        peak_w: None,
        ..array()
    });
    let mut roof = roof();
    roof.dormers.push(rect(9., 0.4, 1.5, 2.4));
    let b = sized(&roof, &q, 3.55);
    assert_eq!(b.extension_count(&q, 0, 0), Some(3));
    let e = b.extend(&q, 0, 0, true).unwrap();
    assert_eq!(e.added, 3);
    assert_eq!(e.first, 2);
    assert!(!e.survey.confirmed && q.confirmed);
    assert_eq!(&e.survey.arrays[..2], q.arrays);
    assert!((e.kw - 3.6).abs() < 1e-8);
    let next = arrange(&roof, &e.survey).unwrap();
    assert_eq!(next.fields[..2], b.layout.as_ref().unwrap().fields);
    for a in &next.fields[e.first..] {
        assert!(a.module.center.is_some());
        assert_eq!(a.kind, Kind::Pv);
        assert_eq!(a.installation, Outcome::Met);
        assert!(a.points.iter().all(|p| p.y <= 3.98 + 1e-7));
        assert!(roof.dormers.iter().all(|p| !polygon::overlap(&a.points, p)));
    }
    assert_eq!(e.survey, b.extend(&q, 0, 0, true).unwrap().survey);
    assert_eq!(b.extension_count(&q, 0, 1), None);
    assert!(b.extend(&e.survey, 0, 0, true).is_err());
    let mut wrong = q.clone();
    wrong.arrays[0].peak_w = Some(320.);
    assert!(b.extend(&wrong, 0, 0, true).is_err());
}
#[test]
fn rotation_is_optional_and_never_changes_azimuth_or_peak() {
    let mut r = roof();
    r.rings = vec![rect(0., 0., 2.55, 5.6)];
    r.ridges[0].ridge = 2.8;
    r.footprint = Some(2.55 * 5.6);
    let mut q = survey();
    q.arrays[0] = Array {
        columns: 2,
        rows: 1,
        width: 1.1,
        length: 2.,
        gap_x: 0.02,
        gap_y: 0.02,
        ..array()
    };
    q.setback = 0.02;
    let b = sized(&r, &q, 1.1);
    assert!(b.extend(&q, 0, 0, false).is_err());
    let e = b.extend(&q, 0, 0, true).unwrap();
    assert_eq!((e.added, e.turned), (1, 1));
    let a = &e.survey.arrays[1];
    let m = &q.arrays[0];
    assert_eq!((a.width, a.length), (m.length, m.width));
    assert_eq!(
        (a.azimuth, a.tilt, a.peak_w, a.net_m2),
        (m.azimuth, m.tilt, m.peak_w, m.net_m2)
    );
    assert!(sized(&r, &q, 1.3).extend(&q, 0, 0, true).is_err());
}
#[test]
fn extension_rejects_exemptions_stale_inputs_and_incomplete_roofs() {
    let q = survey();
    let mut b = sized(&roof(), &q, 3.);
    assert_eq!(b.extension_count(&q, 0, 0), Some(2));
    assert!(b.extend(&q, 1, 0, true).is_err());
    b.limits[0].exception = true;
    assert!(b.extend(&q, 0, 0, true).is_err());
    b.limits[0].exception = false;
    b.limits[0].joint = true;
    assert!(b.extend(&q, 0, 0, true).is_err());
    b.limits[0].joint = false;
    b.inputs.insert("G42".into(), Input::Number(1.));
    assert!(b.extend(&q, 0, 0, true).is_err());
    let mut b = sized(&roof(), &q, 2.);
    assert!(b.extend(&q, 0, 0, true).is_err());
    b.layout = None;
    assert!(b.extend(&q, 0, 0, true).is_err());
}

#[test]
fn projected_union_respects_courtyards_overhangs_and_crossing_edges() {
    let a = rect(0., 0., 10., 10.);
    let mut hole = rect(2., 2., 6., 6.);
    hole.reverse();
    let b = rect(5., 0., 7., 10.);
    assert_eq!(projection::area([&a, &a, &hole]), Some(100.));
    assert_eq!(projection::area([&a, &hole]), Some(64.));
    assert_eq!(projection::area([&a, &hole, &b]), Some(102.));
    let a = vec![
        Pt { x: 0., y: 0. },
        Pt { x: 4., y: 0. },
        Pt { x: 4., y: 4. },
    ];
    let b = vec![
        Pt { x: 0., y: 0. },
        Pt { x: 4., y: 0. },
        Pt { x: 0., y: 4. },
    ];
    assert_eq!(projection::area([&a, &b]), Some(12.));
    assert_eq!(projection::area([&hole]), None);
}
#[test]
fn slope_fields_feed_controls_with_percent_efficiency_and_horizontal_projection() {
    let mut q = survey();
    q.arrays.push(Array {
        kind: Kind::Thermal,
        columns: 2,
        rows: 1,
        peak_w: None,
        ..array()
    });
    let l = arrange(&roof(), &q).unwrap();
    let a = &l.fields[0];
    assert_eq!(a.id, "PV-01");
    assert_eq!(a.count, 6);
    assert_eq!(a.modules(true).len(), 6);
    assert_eq!(l.fields[1].id, "ST-02");
    assert_eq!(a.installation, Outcome::Met);
    assert!((a.projected_m2 - 12. * 35f64.to_radians().cos()).abs() < 1e-8);
    assert!(!polygon::overlap(&a.points, &l.fields[1].points));
    let data: BTreeMap<_, _> = q.inputs(l.footprint).unwrap().into_iter().collect();
    for (key, n) in [
        ("G41", 20.),
        ("G42", 2.4),
        ("G40", 12.),
        ("G8", 2.),
        ("G7", 2.),
        ("J40", 96.),
    ] {
        assert_eq!(data[key], Input::Number(n))
    }
    assert_eq!(data["L6"], Input::Flag(true));
    assert_eq!(data["L35"], Input::Flag(true));
    q.arrays.push(Array {
        azimuth: 90.,
        ..array()
    });
    assert!(q.validate().is_err());
}
#[test]
fn a_ridge_opening_dormer_or_fixed_group_cannot_be_crossed() {
    let mut q = survey();
    let mut r = roof();
    q.arrays[0].center = Some(Pt { x: 4., y: 3. });
    assert!(arrange(&r, &q).is_err());
    q.arrays[0].center = Some(Pt { x: 4., y: 2. });
    assert!(arrange(&r, &q).is_ok());
    r.dormers.push(rect(3., 1., 0.8, 0.5));
    assert!(arrange(&r, &q).is_err());
    let mut hole = r.dormers.pop().unwrap();
    hole.reverse();
    r.rings.push(hole);
    assert!(arrange(&r, &q).is_err());
    r.rings.pop();
    q.arrays.push(q.arrays[0].clone());
    assert!(arrange(&r, &q).is_err());
    q.arrays[0].center = None;
    assert!(arrange(&r, &q).is_ok());
    r.north = None;
    assert!(arrange(&r, &q).is_err());
    r.north = Some(90.);
    assert!(arrange(&r, &q).is_err());
    for a in &mut q.arrays {
        a.azimuth = -90.;
    }
    assert!(arrange(&r, &q).is_ok());
    q.setback = 0.5;
    assert!(arrange(&r, &q).is_err());
}
#[test]
fn flat_roof_distinguishes_parapet_and_no_parapet() {
    let mut r = roof();
    r.ridges.clear();
    let mut q = survey();
    q.arrays[0].tilt = 5.;
    assert!(arrange(&r, &q).is_err());
    q.flat = Some(true);
    assert_eq!(
        arrange(&r, &q).unwrap().fields[0].installation,
        Outcome::Missing
    );
    let a = &mut q.arrays[0];
    a.parapet = Some(false);
    a.highest_m = Some(0.3);
    assert_eq!(installation(a, false), Outcome::Met);
    a.highest_m = Some(0.3001);
    assert_eq!(installation(a, false), Outcome::Failed);
    a.highest_m = Some(0.1);
    assert_eq!(installation(a, false), Outcome::Failed);
    a.parapet = Some(true);
    a.highest_m = None;
    a.parapet_m = Some(0.45);
    a.middle_m = Some(0.45);
    assert_eq!(installation(a, false), Outcome::Met);
    a.middle_m = Some(0.45001);
    assert_eq!(installation(a, false), Outcome::Failed);
}
#[test]
fn exact_limits_are_independent_of_display_and_of_the_exception_path() {
    let mut b = Balance::default();
    b.requirement(false, 55., Some(5.), Some(95.3296), false);
    b.requirement(true, 60., Some(5.5), Some(95.3296), false);
    b.requirement(false, 50., Some(5.), Some(100.), false);
    b.requirement(false, 55., Some(4.), Some(100.), true);
    assert_eq!(b.limits[0].outcome, Outcome::Failed);
    assert_eq!(b.limits[1].outcome, Outcome::Failed);
    assert!((b.limits[0].gap.unwrap() - 0.243128).abs() < 1e-8);
    assert!((b.limits[1].gap.unwrap() - 0.219776).abs() < 1e-8);
    assert_eq!(b.limits[2].outcome, Outcome::Met);
    assert_eq!(b.limits[3].outcome, Outcome::Exception);
    b.values.insert("J41".to_string(), Input::Number(99999.));
    b.inputs.insert("J40".to_string(), Input::Number(100.));
    assert!(b.program_kw().is_none());
}
#[test]
fn workbook_status_never_replaces_area_or_nature_limits() {
    let mut b = Balance::default();
    b.values
        .insert("G45".into(), Input::Text("Soddisfatto".into()));
    assert!(b.program_note(Lang::De).is_none());
    b.requirement(false, 50., Some(4.4), Some(95.3296), false);
    b.requirement(true, 60., Some(4.4), Some(95.3296), false);
    let note = b.program_note(Lang::De).unwrap();
    assert!(note.contains("0,366480 kWp (Art. 4.4)") && note.contains("1,319776 kWp (Nature 1.2)"));
    assert!(b.program_note(Lang::It).unwrap().contains("superficie"));
    assert_eq!(b.status(), "Soddisfatto");
    b.limits.clear();
    b.requirement(false, 50., Some(5.), Some(100.), false);
    b.requirement(true, 60., Some(6.), Some(100.), false);
    assert!(b.program_note(Lang::It).is_none());
    b.values
        .insert("G45".into(), Input::Text("Non soddisfatto".into()));
    assert!(
        b.program_note(Lang::It)
            .unwrap()
            .contains("non soddisfatto")
    );
    b.limits.clear();
    b.requirement(false, 50., Some(4.), Some(95.), true);
    b.requirement(true, 60., Some(4.), None, false);
    assert!(b.program_note(Lang::De).is_none());
    b.values
        .insert("G45".into(), Input::Text("Soddisfatto".into()));
    assert!(b.program_note(Lang::De).is_none());
    b.requirement(true, 60., Some(6. - 1e-9), Some(100.), false);
    assert!(b.program_note(Lang::De).unwrap().contains("< 0,000001 kWp"));
    b.values
        .insert("G45".into(), Input::Text("Nessun requisito".into()));
    assert!(
        b.program_note(Lang::De)
            .unwrap()
            .contains("keine Anforderung")
    );
    b.values.remove("G45");
    assert!(b.program_note(Lang::De).is_none());
}

#[test]
fn monthly_direct_use_and_returned_electricity_are_distinct() {
    let mut m = Month {
        month: 1,
        generated: Some(200.),
        demand: Some(300.),
        surplus: Some(0.),
        returned: Some(90.),
        services: [Some(40.); 5],
        potential: Some(11.),
        thermal_demand: Some(8.),
        allocation: None,
    };
    assert!(m.pv_ok());
    assert_eq!(m.grid(), Some(100.));
    assert_eq!(m.thermal_used(), Some(8.));
    m.returned = Some(100.001);
    assert!(!m.pv_ok());
    m.returned = Some(100.);
    m.services[1] = None;
    assert!(!m.pv_ok());
}
