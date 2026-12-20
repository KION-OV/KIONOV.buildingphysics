//! All coordinates in model metres. The hole must stay in the clear
//! footprint of both rooms and cannot overlap another opening.
use super::*;
const TOL: f64 = 1e-7;
fn edges(p: &[Pt]) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
    p.iter()
        .zip(p.iter().cycle().skip(1))
        .map(|(a, b)| (a.v(), b.v()))
}
fn dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    if d.length_squared() < TOL * TOL {
        return p.distance(a);
    }
    let t = ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
    p.distance(a + d * t)
}
fn intersects(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let lr = |x: DVec2, y: DVec2, z: DVec2| (y - x).perp_dot(z - x);
    if lr(a, b, c) * lr(a, b, d) < 0. && lr(c, d, a) * lr(c, d, b) < 0. {
        return true;
    }
    dist(a, c, d)
        .min(dist(b, c, d))
        .min(dist(c, a, b))
        .min(dist(d, a, b))
        <= TOL
}
pub(super) fn inside_or_on(p: DVec2, ring: &[Pt]) -> bool {
    let mut inside = false;
    for (a, b) in edges(ring) {
        if dist(p, a, b) <= TOL {
            return true;
        }
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) {
            inside = !inside;
        }
    }
    inside
}
pub(in crate::klimahaus) fn overlap(a: &[Pt], b: &[Pt]) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    inside_or_on(a[0].v(), b)
        || inside_or_on(b[0].v(), a)
        || edges(a).any(|(x, y)| edges(b).any(|(u, v)| intersects(x, y, u, v)))
}
pub(in crate::klimahaus) fn simple(points: &[Pt]) -> bool {
    if !(3..=128).contains(&points.len())
        || !points
            .iter()
            .all(|p| p.v().is_finite() && p.v().abs().max_element() <= 1e7)
    {
        return false;
    }
    for (i, (a, b)) in edges(points).enumerate() {
        if a.distance(b) < 0.001 {
            return false;
        }
        let c = points[(i + 2) % points.len()].v();
        if dist(a, b, c) < TOL || dist(c, a, b) < TOL {
            return false;
        }
        for (j, (x, y)) in edges(points).enumerate().skip(i + 2) {
            if !(i == 0 && j == points.len() - 1) && intersects(a, b, x, y) {
                return false;
            }
        }
    }
    area(points) >= 0.0001
}
// Include boundary contact but reject passages through re-entrant corners.
// Partition each segment at every contour crossing and test its open pieces.
pub(in crate::klimahaus) fn contained(p: &[Pt], contour: &[Pt]) -> bool {
    p.iter().all(|a| inside_or_on(a.v(), contour))
        && edges(p).all(|(a, b)| {
            let d = b - a;
            let mut cuts = vec![0., 1.];
            for (u, v) in edges(contour) {
                let e = v - u;
                let den = d.perp_dot(e);
                if den.abs() <= 1e-12 {
                    for x in [u, v] {
                        if dist(x, a, b) <= TOL {
                            cuts.push(((x - a).dot(d) / d.length_squared()).clamp(0., 1.));
                        }
                    }
                } else {
                    let t = (u - a).perp_dot(e) / den;
                    let f = (u - a).perp_dot(d) / den;
                    if t > 0. && t < 1. && f >= -TOL && f <= 1. + TOL {
                        cuts.push(t);
                    }
                }
            }
            cuts.sort_by(f64::total_cmp);
            cuts.windows(2)
                .all(|w| inside_or_on(a + d * ((w[0] + w[1]) * 0.5), contour))
        })
}
pub(super) fn clear(m: &Model, i: usize, p: &[Pt]) -> bool {
    let zone = &m.zones[i];
    if !contained(p, &zone.contour) {
        return false;
    }
    if m.free_depth {
        return true;
    }
    // Plan exports the wall centreline for each face. Some earlier files
    // repeat it as the contour despite already reporting a net room area.
    // Test the half-thickness independently even when axes are present.
    m.faces
        .iter()
        .filter(|f| f.from == i || f.to == Some(i))
        .all(|face| {
            let a = face.a.v();
            let b = face.b.v();
            edges(p).all(|(u, v)| {
                !intersects(u, v, a, b)
                    && dist(u, a, b)
                        .min(dist(v, a, b))
                        .min(dist(a, u, v))
                        .min(dist(b, u, v))
                        + TOL
                        >= face.thickness * 0.5
            })
        })
}
pub(in crate::klimahaus) fn point(points: &[Pt]) -> Pt {
    let center = points.iter().map(|p| p.v()).sum::<DVec2>() / points.len().max(1) as f64;
    // Keep a short horizontal identifier clear of all edges, even when
    // the average of the vertices lies exactly on a re-entrant edge.
    let scale = DVec2::new(1., 3.);
    let clearance = |p: DVec2| {
        edges(points)
            .map(|(a, b)| dist(p * scale, a * scale, b * scale))
            .fold(f64::INFINITY, f64::min)
    };
    let mut ys = points.iter().map(|p| p.y).collect::<Vec<_>>();
    ys.sort_by(f64::total_cmp);
    let mut best = (
        if inside_or_on(center, points) {
            clearance(center)
        } else {
            0.
        },
        center,
    );
    for h in ys.windows(2) {
        let y = (h[0] + h[1]) * 0.5;
        let mut xs = edges(points)
            .filter(|(a, b)| (a.y > y) != (b.y > y))
            .map(|(a, b)| a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y))
            .collect::<Vec<_>>();
        xs.sort_by(f64::total_cmp);
        for w in xs.chunks_exact(2) {
            let candidate = DVec2::new((w[0] + w[1]) * 0.5, y);
            let score = clearance(candidate);
            if score > best.0 {
                best = (score, candidate);
            }
        }
    }
    best.1.into()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ring(p: &[(i32, i32)]) -> Vec<Pt> {
        p.iter()
            .map(|&(x, y)| Pt {
                x: x as f64,
                y: y as f64,
            })
            .collect()
    }
    #[test]
    fn label_inside_both_arms() {
        let l = ring(&[(1, 0), (1, 2), (2, 2), (2, 1), (4, 1), (4, 0)]);
        let p = point(&l).v();
        assert_eq!(p, DVec2::new(2.5, 0.5));
        assert!(edges(&l).all(|(a, b)| dist(p, a, b) >= 0.5));
    }
    #[test]
    fn reentrant_edges_and_adjacent_holes() {
        let u = ring(&[
            (0, 0),
            (6, 0),
            (6, 5),
            (4, 5),
            (4, 2),
            (2, 2),
            (2, 5),
            (0, 5),
        ]);
        let west = ring(&[(0, 1), (1, 1), (1, 4), (0, 4)]);
        let bridge = ring(&[(1, 1), (5, 1), (5, 4), (1, 4)]);
        assert!(simple(&u) && simple(&west) && simple(&bridge));
        assert!(contained(&west, &u) && !contained(&bridge, &u));
        assert!(inside_or_on(point(&u).v(), &u));
        assert!(overlap(&u, &bridge) && overlap(&u, &west));
        assert!(overlap(&west, &bridge));
        assert!(!overlap(&west, &ring(&[(5, 1), (6, 1), (6, 2), (5, 2)])));
        assert!(!simple(&ring(&[(0, 1), (6, 3), (1, 4), (5, 1)])));
        assert!(!simple(&ring(&[(1, 1), (1, 4), (1, 3), (3, 2)])));
    }
}
