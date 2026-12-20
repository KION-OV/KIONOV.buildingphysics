//! In an editable detail the plan kernel requires lines at least 1 mm long.
//! A thinner membrane still has two long, distinct faces. Close its ends by
//! extending only a collinear, touching drawing line. Both layer identifiers
//! then refer to that line. Never round a thickness up or bridge an air gap.
use super::*;

pub(super) type Key = ((i64, i64), (i64, i64));

pub(super) fn key(a: Pt, b: Pt) -> Key {
    let xy = |p: Pt| ((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64);
    (xy(a).min(xy(b)), xy(a).max(xy(b)))
}

const EPS: f64 = 1e-9;
pub(super) const MIN: f64 = 0.001 - 1e-8;

fn extend((a, b): (Pt, Pt), (x, y): (Pt, Pt)) -> Option<(Pt, Pt)> {
    let axis = (b.v() - a.v()).try_normalize()?;
    let len = a.v().distance(b.v());
    let offset = |p: Pt| {
        let v = p.v() - a.v();
        (axis.perp_dot(v).abs() <= EPS).then(|| axis.dot(v))
    };
    let (u, v) = (offset(x)?, offset(y)?);
    let ((start, p), (end, q)) = if u <= v {
        ((u, x), (v, y))
    } else {
        ((v, y), (u, x))
    };
    if start > len + EPS || end < -EPS {
        return None;
    }
    Some((
        if start < -EPS { p } else { a },
        if end > len + EPS { q } else { b },
    ))
}

pub(super) fn join(name: &str, shapes: &[&Shape]) -> BTreeMap<Key, (Pt, Pt)> {
    if !matches!(name.split('-').nth(1), Some("09" | "10" | "11" | "12"))
        || !name.starts_with("KH-")
    {
        return BTreeMap::new();
    }
    let edges = shapes.iter().filter(|s| s.closed).flat_map(|s| {
        s.points
            .iter()
            .copied()
            .zip(s.points.iter().copied().cycle().skip(1))
    });
    merge(edges)
}

fn merge(edges: impl Iterator<Item = (Pt, Pt)>) -> BTreeMap<Key, (Pt, Pt)> {
    let mut tiny = BTreeMap::new();
    let mut full = BTreeMap::new();
    for (a, b) in edges {
        let d = a.v().distance(b.v());
        if d < EPS {
            continue;
        }
        let set = if d < MIN { &mut tiny } else { &mut full };
        set.entry(key(a, b)).or_insert((a, b));
    }
    let mut joins = BTreeMap::new();
    loop {
        let count = tiny.len();
        tiny.retain(|id, edge| {
            for (host, span) in &mut full {
                if let Some(new) = extend(*span, *edge) {
                    *span = new;
                    joins.insert(*id, *host);
                    return false;
                }
            }
            true
        });
        if tiny.is_empty() || count == tiny.len() {
            break;
        }
    }
    let mut out = BTreeMap::new();
    for (id, host) in joins {
        let span = full[&host];
        out.insert(id, span);
        out.insert(host, span);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn membrane_caps_keep_both_faces_and_stop_at_gaps() {
        let p = |x: f64| Pt { x, y: 0. };
        let short = (p(0.0004), p(0.0002));
        let tiny = (p(0.), p(0.0002));
        let host = (p(0.08), p(0.0004));
        let gap = (p(-0.00011), p(-0.00001));
        let cross = (p(0.), Pt { x: 0., y: 0.0002 });
        let out = merge([short, tiny, host, gap, cross].into_iter());
        assert_eq!(out.len(), 3);
        for (a, b) in [short, tiny, host] {
            let (x, y) = out[&key(a, b)];
            assert_eq!(key(x, y), key(p(0.), p(0.08)));
        }
        let d = |x: f64| Pt { x, y: -x };
        let out = merge([(d(0.), d(0.0002)), (d(0.0002), d(0.08))].into_iter());
        assert_eq!(out.len(), 2);
        for (a, b) in out.into_values() {
            assert_eq!(key(a, b), key(d(0.), d(0.08)));
        }
    }
}
