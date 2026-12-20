use super::*;
fn profile(degrees: f64) -> Profile {
    Profile {
        base_m: -1.,
        top_m: 5.,
        normal: [1., 0.],
        ridge_m: 2.,
        pitch_deg: degrees,
    }
}
fn ring(x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<Pt> {
    vec![
        Pt { x: x0, y: y0 },
        Pt { x: x1, y: y0 },
        Pt { x: x1, y: y1 },
        Pt { x: x0, y: y1 },
    ]
}
#[test]
fn ridge_and_courtyard_in_every_direction() {
    for degrees in [0_f64, 35., -30.] {
        for theta in 0..360 {
            let angle = (theta as f64).to_radians();
            let n = DVec2::from_angle(angle);
            let rot = |pts: Vec<Pt>| {
                pts.iter()
                    .map(|p| Pt::from(n.rotate(p.v())))
                    .collect::<Vec<_>>()
            };
            let outer = rot(ring(0., 4., 0., 6.));
            let hole = rot(ring(1., 3., 1., 3.));
            let p = Profile {
                normal: n.to_array(),
                ..profile(degrees)
            };
            let mut list = vec![];
            section(&[&outer, &hole], p, None, &mut list).unwrap();
            assert!(
                list.iter()
                    .all(|q| degrees == 0. || q.strip.x1 <= 2. + 1e-8 || q.strip.x0 >= 2. - 1e-8)
            );
            let volume: f64 = list.iter().map(|x| x.volume_m3).sum();
            let area: f64 = list.iter().map(|x| x.projection_m2).sum();
            assert!((area - 20.).abs() < 1e-7);
            assert!(
                (volume - (120. - 22. * degrees.to_radians().tan())).abs() < 1e-7,
                "{theta} {degrees} {volume}"
            );
        }
    }
}
#[test]
fn concurrent_depth_and_height_changes() {
    let ring = [
        Pt { x: 0., y: 0. },
        Pt { x: 2., y: 0. },
        Pt { x: 2., y: 4. },
    ];
    let mut list = vec![];
    section(&[&ring], profile(45.), Some(4), &mut list).unwrap();
    // 0..2 integral of 2x * (4+x). A mean height of five is incorrect.
    assert_eq!(list.len(), 1);
    assert!((list[0].volume_m3 - 64. / 3.).abs() < 1e-9);
    assert_eq!(list[0].room, Some(4));
}
#[test]
fn invalid_height_does_not_create_a_quantity() {
    let mut list = vec![];
    assert!(section(&[&ring(-5., 1., 0., 3.)], profile(45.), None, &mut list).is_none());
    assert!(list.is_empty());
}
