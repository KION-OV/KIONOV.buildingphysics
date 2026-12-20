//! Some old plan snapshots contain a net room area and wall axes only.
//! Recover the inner polygon if every offset is supported by a wall face.
//! Never resize a polygon to fit a number or turn a stair deduction into a
//! hole in the roof. An ambiguous boundary stays an unlocated quantity.
use super::*;
use crate::klimahaus::geometry::atria::polygon::{contained, simple};

const EPS: f64 = 1e-6;

/// Split a room edge where the aligned wall changes thickness. In particular,
/// an external wall can continue as a thinner partition past a recessed corner.
/// Gaps and overlapping faces of different thickness have no unique result.
fn offsets(a: DVec2, b: DVec2, walls: &[&Face]) -> Option<Vec<(DVec2, f64)>> {
    let v = (b - a).try_normalize()?;
    let len = a.distance(b);
    let mut runs = vec![];
    for w in walls {
        let p = w.a.v() - a;
        let q = w.b.v() - a;
        if v.perp_dot(p).abs() > EPS || v.perp_dot(q).abs() > EPS {
            continue;
        }
        let (x, y) = (p.dot(v), q.dot(v));
        let (lo, hi) = (x.min(y).max(0.), x.max(y).min(len));
        if hi - lo > EPS {
            runs.push((lo, hi, w.thickness * 0.5));
        }
    }
    runs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut parts = Vec::new();
    let mut end: f64 = 0.;
    let mut depth: f64 = 0.;
    for (lo, hi, d) in runs {
        if !d.is_finite() || d <= 0. || lo > end + EPS {
            return None;
        }
        if parts.is_empty() || (d - depth).abs() > EPS {
            if lo < end - EPS {
                return None;
            }
            parts.push((a + v * end, d));
            depth = d;
        }
        end = end.max(hi);
    }
    (!parts.is_empty() && end + EPS >= len).then_some(parts)
}

fn inset(axes: &[Pt], walls: &[&Face]) -> Option<Vec<Pt>> {
    if !simple(axes) {
        return None;
    }
    let n = axes.len();
    let mut lines = vec![];
    let mut orientation = 0.;
    let origin = axes[0].v();
    for (&p, &q) in axes.iter().zip(axes.iter().cycle().skip(1)).take(n) {
        let (a, b) = (p.v(), q.v());
        orientation += (a - origin).perp_dot(b - origin);
        let axis = (b - a).try_normalize()?;
        for (start, width) in offsets(a, b, walls)? {
            lines.push((start, axis, width));
        }
    }
    let side = orientation.signum();
    let mut joins = vec![];
    let n = lines.len();
    for (i, &(p, v, b)) in lines.iter().enumerate() {
        let (_, u, a) = lines[(i + n - 1) % n];
        let start = p + u.perp() * (a * side);
        let end = p + v.perp() * (b * side);
        let sine = u.perp_dot(v);
        if sine.abs() < 1e-10 {
            if u.dot(v) <= 0. {
                return None;
            }
            joins.push((start, end));
        } else {
            let at = start + u * ((end - start).perp_dot(v) / sine);
            joins.push((at, at));
        }
    }
    let mut points = vec![];
    for (i, &(left, right)) in joins.iter().enumerate() {
        if (joins[(i + 1) % n].0 - right).dot(lines[i].1) <= EPS {
            return None;
        }
        points.push(left.into());
        if left.distance(right) > EPS {
            points.push(right.into());
        }
    }
    (simple(&points) && contained(&points, axes)).then_some(points)
}

pub(crate) fn inside_group(
    m: &Model,
    rooms: &std::collections::BTreeSet<usize>,
) -> Option<Vec<Pt>> {
    let (axes, walls) = crate::klimahaus::geometry::group_axes(m, rooms)?;
    inset(&axes, &walls)
}

pub(crate) fn net_contour(m: &Model, i: usize) -> Option<Vec<Pt>> {
    contour(m, i, m.zones.get(i)?.area)
}

/// Older floor plans can store a net area with a stair already deducted,
/// but just the wall axes as the room contour. Require an actual CAD cut
/// fully inside a verified room, and account for its area exactly once.
pub(crate) fn before_stair(m: &Model, i: usize, cut: &[Pt]) -> Option<Vec<Pt>> {
    if !simple(cut) {
        return None;
    }
    let ring = contour(m, i, m.zones.get(i)?.area + area(cut))?;
    contained(cut, &ring).then_some(ring)
}

fn contour(m: &Model, i: usize, expected: f64) -> Option<Vec<Pt>> {
    let zone = m.zones.get(i)?;
    if simple(&zone.contour)
        && close(area(&zone.contour), expected)
        && contained(&zone.contour, zone.outline())
    {
        return Some(zone.contour.clone());
    }
    let walls = m
        .faces
        .iter()
        .filter(|w| w.from == i || w.to == Some(i))
        .collect::<Vec<_>>();
    let points = inset(zone.outline(), &walls)?;
    close(area(&points), expected).then_some(points)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ring() -> Vec<Pt> {
        [(0., 0.), (5.6, 0.), (5.6, 3.25), (0., 3.25)]
            .into_iter()
            .map(|(x, y)| Pt { x, y })
            .collect()
    }
    fn walls(p: &[Pt]) -> Vec<Face> {
        (0..p.len())
            .map(|i| Face {
                wall: i as u32,
                token: String::new(),
                from: 0,
                to: None,
                a: p[i],
                b: p[(i + 1) % p.len()],
                outward: Pt { x: 0., y: 0. },
                plan_angle_deg: 0.,
                thickness: if matches!(i, 0 | 3) { 0.36 } else { 0.12 },
                gross: 0.,
                opaque: 0.,
                openings: vec![],
                azimuth: None,
            })
            .collect()
    }
    #[test]
    fn asymmetric_axes_and_reverse_winding() {
        let mut p = ring();
        let walls = walls(&p);
        for _ in 0..2 {
            let q = inset(&p, &walls.iter().collect::<Vec<_>>()).unwrap();
            assert!(close(area(&q), 16.1336));
            assert!(q.iter().any(|a| a.v().distance(DVec2::splat(0.18)) < 1e-8));
            p.reverse();
        }
    }
    #[test]
    fn recess_external_to_internal_on_one_room_edge() {
        let mut p = ring();
        p[1].x = 2.4;
        p[2].x = 2.4;
        let mut w = walls(&p);
        w[3].thickness = 0.12;
        w.push(w[1].clone());
        w[1].thickness = 0.36;
        w[1].b.y = 2.;
        w[4].a.y = 2.;
        for _ in 0..2 {
            let q = inset(&p, &w.iter().collect::<Vec<_>>()).unwrap();
            assert!(close(area(&q), 6.6444));
            assert_eq!(q.len(), 6);
            for x in [2.22, 2.34] {
                assert!(q.iter().any(|a| a.v().distance(DVec2::new(x, 2.)) < 1e-8));
            }
            p.reverse();
        }
        w[4].a.y = 1.99;
        assert!(inset(&p, &w.iter().collect::<Vec<_>>()).is_none());
        w[4].a.y = 2.01;
        assert!(inset(&p, &w.iter().collect::<Vec<_>>()).is_none());
    }
    #[test]
    fn gaps_contradictions_and_collapse_have_no_interior() {
        let p = ring();
        let mut w = walls(&p);
        let check = |walls: &[Face]| inset(&p, &walls.iter().collect::<Vec<_>>()).is_none();
        assert!(check(&w[..3]));
        w.push(w[1].clone());
        w[4].thickness += 0.1;
        assert!(check(&w));
        w.pop();
        w[2].b.x += 0.015;
        assert!(check(&w));
        let mut w = walls(&p);
        w[0].thickness = 7.;
        assert!(check(&w));
    }
}
