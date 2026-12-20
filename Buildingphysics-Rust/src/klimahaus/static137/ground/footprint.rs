//! Resolve the two sides of each analytical floor directly from model IDs.
use super::*;
use crate::{library::joints::Line, model::Face};

#[derive(Default)]
pub(super) struct Footprint {
    pub perimeter: Option<f64>,
    pub thickness: Option<f64>,
    pub volume: Option<f64>,
    pub buried: BTreeSet<String>,
    pub rooms: BTreeSet<usize>,
}
/// The exterior of the occupied storey is a valid perimeter proxy for the
/// basement only when the two wall axes AND their thicknesses coincide.
/// Opposite segments can be split differently by internal partitions.
fn covered(wall: &Face, others: &[&Face]) -> bool {
    let a = wall.a.v();
    let delta = wall.b.v() - a;
    let length = delta.length();
    if length <= 1e-6 {
        return false;
    }
    let axis = delta / length;
    let mut ranges = Vec::new();
    for other in others {
        if (wall.thickness - other.thickness).abs() > 1e-5
            || wall.outward.v().dot(other.outward.v()) < 0.99999
        {
            continue;
        }
        let (p, q) = (other.a.v() - a, other.b.v() - a);
        if p.perp_dot(axis).abs() > 1e-5 || q.perp_dot(axis).abs() > 1e-5 {
            continue;
        }
        let (p, q) = (p.dot(axis), q.dot(axis));
        ranges.push((p.min(q), p.max(q)));
    }
    ranges.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut end = 0f64;
    for (lo, hi) in ranges {
        if lo > end + 1e-5 {
            break;
        }
        end = end.max(hi);
    }
    end + 1e-5 >= length
}

pub(super) fn measure(c: &Case, q: &Link, ext: Option<&Exterior>) -> Footprint {
    let m = &c.model;
    let mut result = Footprint::default();
    let mut cellar = BTreeSet::new();
    let heated = |i| review::daylight::heated(c, i);
    let decks = m.deck_rows();
    for &d in &decks {
        if !q.keys.contains(&m.slab_key(d)) {
            continue;
        }
        let (hot, cold) = if heated(d.from) {
            (d.from, d.to)
        } else if let Some(to) = d.to {
            (to, Some(d.from))
        } else {
            continue;
        };
        result.rooms.insert(hot);
        if let Some(i) = cold {
            cellar.insert(i);
        }
    }
    let faces = |rooms: &BTreeSet<usize>| {
        m.faces
            .iter()
            .filter(|f| f.to.is_none() && rooms.contains(&f.from))
            .collect::<Vec<_>>()
    };
    let mut partial =
        ext.is_none_or(|e| !close(result.rooms.iter().map(|&i| e.space_m2[i]).sum(), q.area));
    if q.over_basement {
        // A shared void or a split between two floor constructions needs
        // an explicit volume allocation. Never count the same air twice.
        let whole = !cellar.is_empty()
            && decks.iter().all(|d| {
                let lower = if d.top { Some(d.from) } else { d.to };
                !lower.is_some_and(|i| cellar.contains(&i)) || q.keys.contains(&m.slab_key(d))
            });
        let (upper, lower) = (faces(&result.rooms), faces(&cellar));
        let aligned = whole
            && !upper.is_empty()
            && !lower.is_empty()
            && upper.iter().all(|f| covered(f, &lower))
            && lower.iter().all(|f| covered(f, &upper));
        if aligned {
            result.volume =
                Some(cellar.iter().map(|&i| m.zones[i].volume).sum::<f64>()).filter(|v| *v > 0.);
        } else {
            partial = true;
        }
    }
    let mut length = 0.;
    let mut wall = None;
    let mut mixed = false;
    for (i, f) in m.faces.iter().enumerate() {
        if !result.rooms.contains(&f.from) || f.to.is_some() {
            continue;
        }
        if m.shell.boundary.buried.contains(&f.wall) {
            result.buried.insert(format!("W-{}", f.wall));
        }
        let Some([a, b]) = ext.and_then(|e| e.wall_span.get(i)).copied().flatten() else {
            partial = true;
            continue;
        };
        length += (a.v() - b.v()).length();
        if let Some(v) = wall {
            mixed |= !close(v, f.thickness)
        } else {
            wall = Some(f.thickness)
        }
    }
    result.perimeter = (!partial && length > 0.).then_some(length);
    result.thickness = wall.filter(|_| !mixed && !partial);
    result
}

pub(in crate::klimahaus) fn floor_line(c: &Case, line: &Line, keys: &BTreeSet<String>) -> bool {
    (line.kind == Kind::Ground
        || line.kind == Kind::Slab && line.zones.iter().any(|&i| !review::daylight::heated(c, i)))
        && line.parts.iter().any(|k| keys.contains(k))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Pt;
    fn face(x: f64, end: f64) -> Face {
        Face {
            wall: 1,
            token: String::new(),
            from: 0,
            to: None,
            a: Pt { x, y: 0. },
            b: Pt { x: end, y: 0. },
            outward: Pt { x: 0., y: -1. },
            plan_angle_deg: 180.,
            thickness: 0.36,
            gross: 10.,
            opaque: 10.,
            openings: vec![],
            azimuth: None,
        }
    }
    #[test]
    fn splits_do_not_duplicate_basement_air() {
        let full = face(0., 8.);
        let first = face(0., 4.);
        let other = face(8., 4.);
        assert!(covered(&full, &[&other, &first]));
        assert!(!covered(&full, &[&first, &face(4.01, 8.)]));
        assert!(!covered(&full, &[&first, &first]));
        let mut shifted = other.clone();
        shifted.b.y = 0.1;
        assert!(!covered(&full, &[&first, &shifted]));
        let mut thicker = other;
        thicker.thickness = 0.42;
        assert!(!covered(&full, &[&first, &thicker]));
    }
}
