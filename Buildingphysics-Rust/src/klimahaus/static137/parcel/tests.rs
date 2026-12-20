use super::*;
fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Pt> {
    vec![
        Pt { x, y },
        Pt { x: x + w, y },
        Pt { x: x + w, y: y + h },
        Pt { x, y: y + h },
    ]
}
fn base() -> Plot {
    Plot {
        name: "Test".into(),
        boundary: rect(-1., -1., 12., 12.),
        auto_roof: Some(16),
        remainder: Some(14),
        areas: Vec::new(),
        types: BTreeMap::from([(16, Spec { kind: 7, route: 5 })]),
    }
}
fn patch(row: u32, ring: Vec<Pt>) -> Area {
    Area {
        row,
        ring,
        name: "Test".into(),
        roof: false,
    }
}
#[test]
fn offset_floors_and_courtyard() -> Result<()> {
    let mut courtyard = rect(2., 2., 4., 4.);
    courtyard.reverse();
    let mut plot = base();
    plot.areas.push(patch(15, rect(3., 3., 1., 1.)));
    let rings = [rect(0., 0., 8., 8.), courtyard, rect(5., 4., 5., 4.)];
    let l = plot.layout(0, &rings)?;
    // 48 on the ground floor, 8 outside and 2 over the courtyard.
    assert_eq!(l.projection_m2, 58.);
    assert_eq!(l.allocated[&14], 85.);
    assert_eq!(l.allocated[&15], 1.);
    assert_eq!(
        l.parts
            .iter()
            .filter(|q| q.role == Role::Projection)
            .count(),
        1
    );
    let roof = &l.parts[0].geometry;
    assert_eq!(roof.holes.len(), 1);
    for p in &l.parts {
        let g = &p.geometry;
        let area = Region::from_ring(&g.outer)?;
        let marker =
            Region::from_ring(&rect(g.center.x - 0.001, g.center.y - 0.001, 0.002, 0.002))?;
        assert!(!marker.subtract(&area).occupied());
        for ring in &g.holes {
            assert!(!Region::from_ring(ring)?.intersects(&marker));
        }
    }
    Ok(())
}
#[test]
fn exclusions_and_shared_edges_are_not_overlaps() -> Result<()> {
    let mut plot = base();
    let rings = [rect(0., 0., 8., 8.)];
    plot.areas.push(patch(0, rect(9., -1., 2., 12.)));
    plot.areas.push(patch(15, rect(8., 0., 1., 8.)));
    plot.areas.push(patch(15, rect(8., 8., 1., 1.)));
    let l = plot.layout(0, &rings)?;
    assert_eq!(l.area_m2, 144.);
    assert_eq!(l.excluded_m2, 24.);
    assert_eq!(l.reference_m2, 120.);
    assert_eq!(l.allocated[&14], 47.);
    assert_eq!(l.allocated[&15], 9.);
    assert!((l.sealed_m2 - 66.4).abs() < 1e-8);
    let mut p = plot.clone();
    p.areas[0].name.clear();
    assert!(p.layout(0, &rings).is_err());
    p = plot.clone();
    p.areas[1].ring[0].x -= 0.001;
    assert!(p.layout(0, &rings).is_err());
    p = plot.clone();
    p.remainder = None;
    assert!(p.layout(0, &rings).is_err());
    p = plot.clone();
    p.areas[2].ring[0].y -= 0.1;
    assert!(p.layout(0, &rings).is_err());
    p = plot.clone();
    p.areas[0].ring[1].x += 0.1;
    assert!(p.layout(0, &rings).is_err());
    plot.boundary.swap(1, 2);
    assert!(plot.layout(0, &rings).is_err());
    Ok(())
}
#[test]
fn traced_roofs_with_eaves_and_multiple_covers() -> Result<()> {
    let mut plot = base();
    plot.auto_roof = None;
    let rings = [rect(0., 0., 8., 8.)];
    plot.types.insert(17, Spec { kind: 8, route: 4 });
    for (row, x) in [(16, -0.5), (17, 4.)] {
        let mut a = patch(row, rect(x, -0.5, 4.5, 9.));
        a.roof = true;
        plot.areas.push(a);
    }
    let l = plot.layout(1, &rings)?;
    assert_eq!(l.projection_m2, 64.);
    assert_eq!(l.roofs_m2, 81.);
    assert_eq!(l.allocated[&16], 40.5);
    assert_eq!(l.allocated[&14], 63.);
    plot.areas[1].roof = false;
    assert!(plot.layout(1, &rings).is_err());
    plot.areas[1].roof = true;
    plot.areas[0].ring[1].x -= 0.1;
    assert!(plot.layout(1, &rings).is_err());
    Ok(())
}
#[test]
fn touching_corner_and_no_manual_area_conflict() -> Result<()> {
    let mut q = base();
    q.remainder = None;
    q.boundary = rect(0., 0., 8., 8.);
    q.areas.push(patch(15, rect(0., 0., 4., 4.)));
    q.areas.push(patch(15, rect(4., 4., 4., 4.)));
    let l = q.layout(0, &[rect(0., 4., 4., 4.), rect(4., 0., 4., 4.)])?;
    assert_eq!(l.projection_m2, 32.);
    assert_eq!(l.allocated[&15], 32.);
    for addr in ["I14", "G16", "B32", "I32"] {
        assert!(linked(&format!("{SHEET}!{addr}")));
    }
    for addr in ["G14", "B15", "B52", "I45", "I33", "H16"] {
        assert!(!linked(&format!("{SHEET}!{addr}")));
    }
    Ok(())
}
