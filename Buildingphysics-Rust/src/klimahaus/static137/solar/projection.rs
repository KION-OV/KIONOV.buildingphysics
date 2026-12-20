//! The footprint is the projection of all above-ground contours. In
//! particular, two offset floors cannot be reduced to the larger floor.
//! Between consecutive vertices and proper intersections, the lengths of
//! the vertical intervals comprising the union vary linearly.
use super::*;

pub(super) fn signed(r: &[Pt]) -> f64 {
    let o = r.first().copied().unwrap_or_default().v();
    r.windows(2)
        .map(|p| (p[0].v() - o).perp_dot(p[1].v() - o))
        .sum::<f64>()
        * 0.5
}

pub(super) fn area<'a>(rings: impl IntoIterator<Item = &'a Vec<Pt>>) -> Option<f64> {
    let mut edges = Vec::new();
    let mut cuts = Vec::new();
    for r in rings {
        if r.len() < 3 || signed(r).abs() < 1e-8 || r.len() + cuts.len() > 4096 {
            return None;
        }
        for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
            let (a, b) = (a.v(), b.v());
            if !a.is_finite() || a.abs().max_element() > 1e7 {
                return None;
            }
            cuts.push(a.x);
            if (a.x - b.x).abs() > 1e-11 {
                edges.push((a, b - a))
            }
        }
    }
    if edges.is_empty() {
        return None;
    }
    for (i, &(p, v)) in edges.iter().enumerate() {
        for &(q, w) in &edges[..i] {
            let det = v.perp_dot(w);
            if det.abs() <= 1e-13 * v.length() * w.length() {
                continue;
            }
            let t = (q - p).perp_dot(w) / det;
            let u = (q - p).perp_dot(v) / det;
            if t > 0. && t < 1. && u > 0. && u < 1. {
                cuts.push(p.x + t * v.x);
                if cuts.len() > 65536 {
                    return None;
                }
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-10);
    if cuts.len() * edges.len() > 16_777_216 {
        return None;
    }
    let mut area = 0.;
    let mut ys: Vec<(f64, i32)> = Vec::new();
    for pair in cuts.windows(2) {
        let width = pair[1] - pair[0];
        let x = pair[0] + width / 2.;
        ys.clear();
        for &(p, d) in &edges {
            let t = (x - p.x) / d.x;
            if t > 0. && t < 1. {
                ys.push((p.y + t * d.y, if d.x > 0. { 1 } else { -1 }))
            }
        }
        ys.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut depth = 0;
        let mut prev = 0.;
        for &(y, inc) in &ys {
            if depth < 0 && y - prev > 1e-8 {
                return None;
            }
            if depth > 0 {
                area += width * (y - prev)
            }
            prev = y;
            depth += inc;
        }
        if depth != 0 {
            return None;
        }
    }
    (area.is_finite() && area > 1e-7).then_some(area)
}
