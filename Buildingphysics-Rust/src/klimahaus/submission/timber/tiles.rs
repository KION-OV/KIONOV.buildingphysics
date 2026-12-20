//! Fixed 1:100 views for Annex 11. Never shrink a large view to an arbitrary
//! denominator, and never close a clipped contour with an invented wall.
use super::super::*;

pub(super) const OVERLAP: f64 = 1.;
pub(super) fn count(length: f64, capacity: f64) -> usize {
    if length <= capacity + 1e-8 {
        1
    } else {
        1usize.saturating_add(((length - capacity) / (capacity - OVERLAP)).ceil() as usize)
    }
}

fn range(origin: f64, length: f64, capacity: f64, index: usize, n: usize) -> (f64, f64) {
    if n == 1 {
        return (origin, length);
    }
    // Evenly distribute the spare space without changing the model scale.
    let width = (length + OVERLAP * (n - 1) as f64) / n as f64;
    (
        origin + (width - OVERLAP) * index as f64,
        width.min(capacity),
    )
}

pub(super) fn tile(
    world: Box2,
    capacity: DVec2,
    col: usize,
    row: usize,
    nx: usize,
    ny: usize,
) -> Box2 {
    let (x, w) = range(world.x, world.w, capacity.x, col, nx);
    let (y, h) = range(world.y, world.h, capacity.y, ny - 1 - row, ny);
    Box2::new(x, y, w, h)
}

fn inside(p: DVec2, b: Box2) -> bool {
    p.x >= b.x - 1e-8 && p.y >= b.y - 1e-8 && p.x <= b.x + b.w + 1e-8 && p.y <= b.y + b.h + 1e-8
}

fn segment(p: DVec2, q: DVec2, clip: Box2) -> Option<(DVec2, DVec2)> {
    let mut lower: f64 = 0.;
    let mut upper: f64 = 1.;
    let d = q - p;
    for (a, v, start, length) in [(p.x, d.x, clip.x, clip.w), (p.y, d.y, clip.y, clip.h)] {
        if v.abs() < 1e-12 {
            if a < start || a > start + length {
                return None;
            }
        } else {
            let x = (start - a) / v;
            let y = (start + length - a) / v;
            lower = lower.max(x.min(y));
            upper = upper.min(x.max(y));
        }
    }
    if lower >= upper || (upper - lower) * d.length() <= 1e-8 {
        return None;
    }
    Some((p + d * lower, p + d * upper))
}

pub(super) fn cropped(data: &Sketch, b: Box2, tiled: bool) -> Sketch {
    let mut out = Sketch::default();
    let mut cropped_dimensions = std::collections::BTreeSet::new();
    for p in &data.paths {
        if p.points.iter().all(|v| inside(v.v(), b)) {
            out.path(
                &p.key,
                p.layer,
                p.points.clone(),
                p.closed,
                p.ink,
                p.fill,
                p.stroke,
            );
        } else {
            // A dimension spanning the join retains its two real endpoints
            // only in the single-storey drawing. Its clipped fragment can be
            // an extension line, never a new, shorter CAD dimension.
            let layer = if matches!(p.layer, "KH-CHAIN" | "KH-SIZE" | "KH-DIM") {
                cropped_dimensions.insert(p.key.as_str());
                "KH-EXTEND"
            } else {
                p.layer
            };
            let n = p.points.len();
            for i in 0..if p.closed { n } else { n.saturating_sub(1) } {
                if let Some((x, y)) = segment(p.points[i].v(), p.points[(i + 1) % n].v(), b) {
                    out.path(
                        &p.key,
                        layer,
                        vec![x.into(), y.into()],
                        false,
                        p.ink,
                        None,
                        p.stroke,
                    );
                }
            }
        }
    }
    out.tags.extend(
        data.tags
            .iter()
            .filter(|v| (!tiled || inside(v.1, b)) && !cropped_dimensions.contains(v.0.as_str()))
            .cloned(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage_does_not_depend_on_the_bounds_of_visible_lines() {
        let world = Box2::new(-8., 3., 130., 57.);
        let cap = DVec2::new(54., 29.);
        let (nx, ny) = (count(world.w, cap.x), count(world.h, cap.y));
        assert_eq!((nx, ny), (3, 2));
        let a = tile(world, cap, 0, 0, nx, ny);
        let b = tile(world, cap, 1, 1, nx, ny);
        let end = tile(world, cap, 2, 1, nx, ny);
        assert!(a.x == world.x && (a.y + a.h - 60.).abs() < 1e-9);
        assert!((end.x + end.w - 122.).abs() < 1e-9 && end.y == 3.);
        assert!((a.x + a.w - b.x - OVERLAP).abs() < 1e-9);
        assert!((b.y + b.h - a.y - OVERLAP).abs() < 1e-9);
        assert!(a.w <= cap.x && a.h <= cap.y);
        assert_eq!(count(cap.x, cap.x), 1);
    }
    #[test]
    fn clipped_dimension_stays_a_line() {
        let mut s = Sketch::default();
        let a = DVec2::new(1., 1.);
        let b = DVec2::new(6., 1.);
        s.path(
            "size",
            "KH-SIZE",
            vec![a.into(), b.into()],
            false,
            Ink::Accent,
            None,
            0.2,
        );
        s.tag("size", ((a + b) * 0.5).into(), "5,00", Ink::Accent);
        let part = cropped(&s, Box2::new(0., 0., 4., 4.), true);
        assert!(part.tags.is_empty());
        assert_eq!(part.paths[0].layer, "KH-EXTEND");
        assert_eq!(part.paths[0].points[1].v(), DVec2::new(4., 1.));
        let full = cropped(&s, Box2::new(0., 0., 7., 4.), false);
        assert_eq!(full.tags.len(), 1);
        assert_eq!(full.paths[0].layer, "KH-SIZE");
    }
    #[test]
    fn no_invented_boundary_and_no_change_of_direction() {
        let b = Box2::new(0., 0., 4., 4.);
        assert_eq!(
            segment(DVec2::new(6., 3.), DVec2::new(-1., 3.), b),
            Some((DVec2::new(4., 3.), DVec2::new(0., 3.)))
        );
        assert!(segment(DVec2::new(-1., 0.), DVec2::new(0., 0.), b).is_none());
        let mut s = Sketch::default();
        s.path(
            "room",
            "KH-ZONE",
            Box2::new(-2., 1., 4., 2.).corners(),
            true,
            Ink::Main,
            Some(Ink::Light),
            0.2,
        );
        let part = cropped(&s, b, true);
        assert_eq!(part.paths.len(), 3);
        assert!(
            part.paths
                .iter()
                .all(|p| !p.closed && p.fill.is_none() && p.points.len() == 2)
        );
    }
}
