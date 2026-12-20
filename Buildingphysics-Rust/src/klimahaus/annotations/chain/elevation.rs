//! In a section the abscissa is a distance along the cut. For a facade
//! it is distance along that facade, also for oblique walls. Each depth
//! plane already has a separate view, so a return can never hide a jamb.
use super::*;

pub(crate) const BASE: f64 = 21.;
pub(crate) const STEP: f64 = 26.;
pub(crate) fn sheet(shapes: &[Shape], gross: bool) -> (DVec2, DVec2, f64) {
    let (a, b) = shapes
        .iter()
        .filter(|s| !s.annotation())
        .flat_map(|s| &s.points)
        .fold(
            (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p.v()), hi.max(p.v())),
        );
    let need = ((b.x - a.x) / 344.).max((b.y - a.y) / 316.) * 72000. / 25.4;
    (a, b, super::super::scale(need, gross))
}

fn intervals(mut pts: Vec<f64>, refs: &[Part]) -> Option<Vec<Part>> {
    pts.sort_by(f64::total_cmp);
    pts.dedup_by(|a, b| (*a - *b).abs() < EPS);
    let mut parts = Vec::new();
    for pair in pts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b - a < MIN {
            return None;
        }
        // Jambs of windows stacked over a door can subdivide its width.
        // Attribute a span only if exactly one complete opening matches.
        let mut matches = refs
            .iter()
            .filter(|p| (p.a - a).abs() < EPS && (p.b - b).abs() < EPS);
        let id = match (matches.next(), matches.next()) {
            (Some(p), None) => p.id.as_str(),
            _ => "interval",
        };
        parts.push(Part::new(a, b, id));
    }
    Some(parts)
}

fn row(shapes: &[&Shape], section: bool) -> Option<Vec<Part>> {
    let mut extent = vec![];
    let mut refs = vec![];
    for s in shapes {
        let a = s.points[0].x;
        let b = s.points[1].x;
        if matches!(s.layer, "KH-WINDOW" | "KH-DOOR") {
            refs.push(Part::new(a, b, &s.label));
        } else if matches!(s.layer, "KH-WALL" | "KH-OUTER" | "KH-COLD" | "KH-ZONE") {
            extent.push((a.min(b), a.max(b)));
        }
    }
    extent.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut ticks = Vec::new();
    if section {
        for (a, b) in extent {
            ticks.extend([a, b]);
        }
    } else {
        // Collinear wall pieces often meet at a partition. Dimension the
        // facade outline, including disconnected wings and real reveals.
        let mut groups: Vec<(f64, f64)> = Vec::new();
        for (a, b) in extent {
            if let Some(last) = groups.last_mut()
                && a <= last.1 + EPS
            {
                last.1 = last.1.max(b);
            } else {
                groups.push((a, b));
            }
        }
        for (a, b) in groups {
            ticks.extend([a, b]);
        }
    }
    for p in &refs {
        ticks.extend([p.a, p.b]);
    }
    intervals(ticks, &refs)
}

pub(in crate::klimahaus) fn draw(views: &mut [views::View], gross: bool) -> bool {
    let mut missing = false;
    for view in views {
        let (lo, hi, scale) = sheet(&view.shapes, gross);
        let u = scale * 25.4 / 72000.;
        let mut floors: BTreeMap<usize, Vec<&Shape>> = BTreeMap::new();
        let mut vertical = vec![];
        for s in &view.shapes {
            if s.annotation() || s.layer == "KH-CLEAR" || s.points.len() < 2 {
                continue;
            }
            floors.entry(s.floor).or_default().push(s);
            vertical.extend(s.points.iter().map(|p| p.y));
        }
        let Some(&first) = floors.keys().next() else {
            continue;
        };
        if hi.x - lo.x < MIN || hi.y - lo.y < MIN {
            missing = true;
            continue;
        }
        let mut out = Vec::new();
        let totals = Line {
            floor: first,
            name: "width",
            dir: DVec2::X,
            out: DVec2::Y,
            base: hi.y,
            u,
        };
        let rises = Line {
            floor: first,
            name: "height",
            dir: DVec2::Y,
            out: -DVec2::X,
            base: -lo.x,
            u,
        };
        totals.draw(&[Part::new(lo.x, hi.x, "total")], 20., &mut out);
        rises.draw(&[Part::new(lo.y, hi.y, "total")], 57., &mut out);
        match intervals(vertical, &[]) {
            Some(parts) if parts.len() > 1 => Line {
                name: "heights",
                ..rises
            }
            .draw(&parts, 31., &mut out),
            None => missing = true,
            _ => {}
        }
        let mut n = 0;
        for (&floor, shapes) in floors.iter().rev() {
            let Some(parts) = row(shapes, view.cut_y_m.is_some()) else {
                missing = true;
                continue;
            };
            if parts.is_empty()
                || (parts.len() == 1
                    && (parts[0].a - lo.x).abs() < EPS
                    && (parts[0].b - hi.x).abs() < EPS
                    && parts[0].id == "interval")
            {
                continue;
            }
            let base = Line {
                floor,
                name: "level",
                dir: DVec2::X,
                out: -DVec2::Y,
                base: -lo.y,
                u,
            };
            base.draw(&parts, BASE + STEP * n as f64, &mut out);
            n += 1;
        }
        view.shapes.extend(out);
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_reference_is_not_a_window_width() {
        let ticks = vec![4., 6., 2., 2., 5., 0.];
        let op = vec![
            Part::new(0., 2., "F-2"),
            Part::new(2., 6., "T-5"),
            Part::new(4., 5., "F-4"),
            Part::new(4., 5., "F-8"),
        ];
        let pieces = intervals(ticks, &op).unwrap();
        assert_eq!(pieces.len(), 4);
        assert_eq!(pieces[0].id, "F-2");
        assert!(pieces[1..].iter().all(|p| p.id == "interval"));
        assert!(intervals(vec![1., 1.0001, 2.], &[]).is_none());
    }
    #[test]
    fn floor_marks_do_not_change_elevation_extents() -> Result<()> {
        let mut p = Project::sample();
        p.uid = "DEMO-HUELLE-6".into();
        let inv = derive(&p, &p.cases[0])?;
        assert!(inv.views.len() >= 7);
        for view in &inv.views {
            let (lo, hi, scale) = sheet(&view.shapes, false);
            let dimension = |name: &str| {
                view.shapes
                    .iter()
                    .filter(|s| identity(s).is_some_and(|(key, _, _)| key == name))
                    .map(|s| s.points[0].v().distance(s.points[1].v()))
                    .sum::<f64>()
            };
            assert!((dimension("width") - (hi.x - lo.x)).abs() < EPS);
            assert!((dimension("height") - (hi.y - lo.y)).abs() < EPS);
            assert!((dimension("heights") - (hi.y - lo.y)).abs() < EPS);
            assert!(scale > 0.);
        }
        Ok(())
    }
}
