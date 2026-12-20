//! Dimension closed orthogonal projections of the thermal perimeter.
//! A room split within one uninterrupted facade is not a return.
//! A return is a change in depth, including at a recessed entrance.
//! The projected line is always outside the drawing. Its coordinates
//! carry the true distances, even when a text has to move or disappear.
use super::*;

pub(crate) mod elevation;

const EPS: f64 = 1e-7;
const MIN: f64 = 0.001 - 1e-8; // Minimum editable edge in KIONOV.plan.

#[derive(Debug)]
struct Bay {
    start: f64,
    end: f64,
    depth: f64,
    openings: Vec<Part>,
}
#[derive(Debug)]
struct Part {
    a: f64,
    b: f64,
    id: String,
}
impl Part {
    fn new(a: f64, b: f64, id: &str) -> Self {
        Self {
            a: a.min(b),
            b: a.max(b),
            id: id.into(),
        }
    }
}

/// A folded or disjoint side can have two different answers for a single
/// abscissa. Keep its separate facade views, never guess which edge to hide.
fn parts(mut bays: Vec<Bay>, lo: f64, hi: f64) -> Option<Vec<Part>> {
    bays.sort_by(|a, b| a.start.total_cmp(&b.start));
    if (bays.first()?.start - lo).abs() > EPS || (bays.last()?.end - hi).abs() > EPS {
        return None;
    }
    let mut groups: Vec<Bay> = Vec::new();
    for mut bay in bays {
        if let Some(last) = groups.last_mut() {
            if (last.end - bay.start).abs() > EPS {
                return None;
            }
            bay.start = last.end;
            if (last.depth - bay.depth).abs() < EPS {
                last.end = bay.end;
                last.openings.append(&mut bay.openings);
                continue;
            }
        }
        groups.push(bay);
    }
    let mut result = Vec::new();
    for mut group in groups {
        group.openings.sort_by(|a, b| a.a.total_cmp(&b.a));
        let mut start = group.start;
        for mut op in group.openings {
            if op.a < start - EPS || op.b > group.end + EPS || op.b - op.a < MIN {
                return None;
            }
            if op.a > start + EPS {
                result.push(Part::new(start, op.a, "gap"));
            } else {
                op.a = start;
            }
            start = op.b;
            result.push(op);
        }
        if group.end > start + EPS {
            result.push(Part::new(start, group.end, "gap"));
        }
    }
    if result.iter().any(|v| v.b - v.a < MIN) {
        return None;
    }
    Some(result)
}

pub(crate) fn decimals(len: f64) -> usize {
    if (len * 100. - (len * 100.).round()).abs() < 1e-6 {
        2
    } else {
        3
    }
}

#[derive(Clone, Copy)]
struct Line {
    floor: usize,
    name: &'static str,
    dir: DVec2,
    out: DVec2,
    base: f64,
    u: f64,
}
impl Line {
    /// A dimension is an editable dimension in Plan. The short extension
    /// and slash ticks belong to the PDF and DXF presentation only.
    fn draw(&self, spans: &[Part], offset: f64, result: &mut Vec<Shape>) {
        let Self {
            floor,
            name,
            dir,
            out,
            base,
            u,
        } = *self;
        let origin = out * (base + offset * u);
        let horizontal = dir.x != 0.;
        let mut last = [f64::NEG_INFINITY; 2];
        for (i, p) in spans.iter().enumerate() {
            let a = origin + dir * p.a;
            let b = origin + dir * p.b;
            let center = (a + b) * 0.5;
            let key = format!("plan/{floor}/chain/{name}/{}/{}", i + 1, p.id);
            let len = p.b - p.a;
            let mut label = format!("{len:.d$}", d = decimals(len));
            let x = (p.a + p.b) * 0.5 / u;
            let half = if horizontal {
                label.len() as f64 * 2.6 + 1.
            } else {
                5.7
            };
            let mut anchor = center;
            // Do not overlay two numbers or shift a number to another
            // segment. The full sequence is in the ledger and PDF legend.
            if let Some(track) = last.iter().position(|v| *v <= x - half) {
                last[track] = x + half;
                let shift = if horizontal { 8. } else { 14. };
                anchor += out * u * if track == 0 { shift } else { -shift };
            } else {
                label.clear();
            }
            result.push(Shape {
                floor,
                layer: "KH-CHAIN",
                points: vec![a.into(), b.into()],
                closed: false,
                anchor: anchor.into(),
                label,
                key: key.clone(),
            });
            for (index, end) in [a, b].into_iter().enumerate().skip(usize::from(i > 0)) {
                let separation = if index == 1 {
                    spans.get(i + 1).map(|v| len.min(v.b - v.a)).unwrap_or(len)
                } else {
                    len
                };
                let slash = (DVec2::X + DVec2::Y) * (2.25 * u).min(separation * 0.36);
                for (p, q) in [
                    (end - out * (12. * u), end + out * (4. * u)),
                    (end - slash, end + slash),
                ] {
                    result.push(Shape {
                        floor,
                        layer: "KH-MARK",
                        points: vec![p.into(), q.into()],
                        closed: false,
                        anchor: end.into(),
                        label: String::new(),
                        key: key.clone(),
                    });
                }
            }
        }
    }
}

pub(super) fn floor(
    inv: &Inventory,
    m: &Model,
    floor: usize,
    lo: DVec2,
    hi: DVec2,
    u: f64,
) -> (Vec<Shape>, bool) {
    let mut shapes = Vec::new();
    let mut incomplete = false;
    let x = DVec2::X;
    let y = DVec2::Y;
    let walls = inv
        .shapes
        .iter()
        .filter(|s| s.floor == floor && s.layer == "KH-WALL")
        .map(|s| s.key.as_str())
        .collect::<BTreeSet<_>>();
    for (name, dir, out) in [
        ("bottom", x, -y),
        ("right", y, x),
        ("top", x, y),
        ("left", y, -x),
    ] {
        let mut bays = Vec::new();
        for (idx, f) in m.faces.iter().enumerate() {
            if m.zones[f.from].floor != floor
                || f.to.is_some()
                || !walls.contains(f.token.as_str())
                || f.outward.v().normalize_or_zero().dot(out) < 1. - EPS
            {
                continue;
            }
            let [a, b] = inv
                .exterior
                .as_ref()
                .and_then(|e| e.wall_span[idx])
                .unwrap_or([f.a, f.b]);
            if (a.v() - b.v()).dot(out).abs() > EPS {
                continue;
            }
            let (left, right) = (dir.dot(a.v()), dir.dot(b.v()));
            let openings = f
                .openings
                .iter()
                .map(|o| {
                    let prefix = if o.window() { "F" } else { "T" };
                    Part::new(
                        dir.dot(o.a.v()),
                        dir.dot(o.b.v()),
                        &format!("{prefix}-{}", o.id),
                    )
                })
                .collect();
            bays.push(Bay {
                start: left.min(right),
                end: left.max(right),
                depth: out.dot(a.v()),
                openings,
            });
        }
        match parts(bays, lo.dot(dir), hi.dot(dir)) {
            Some(parts) if parts.len() >= 2 || parts.first().is_some_and(|p| p.id != "gap") => {
                let base = lo.dot(out).max(hi.dot(out));
                Line {
                    floor,
                    name,
                    dir,
                    out,
                    base,
                    u,
                }
                .draw(&parts, if dir.x != 0. { 30. } else { 33. }, &mut shapes);
            }
            Some(_) => {} // The single overall measure is already on the plan.
            None => incomplete = true,
        }
    }
    (shapes, incomplete)
}

/// Coordinate ordinates of the actual subareas, including re-entrant
/// corners. Their distances are projections, not oblique segment lengths.
pub(in crate::klimahaus) fn outline(shapes: &mut Vec<Shape>, floor: usize, scale: f64) -> bool {
    let mut xs = vec![];
    let mut ys = vec![];
    for p in shapes
        .iter()
        .filter(|s| s.layer == "KH-AREA")
        .flat_map(|s| &s.points)
    {
        xs.push(p.x);
        ys.push(p.y);
    }
    for values in [&mut xs, &mut ys] {
        values.sort_by(f64::total_cmp);
        values.dedup_by(|a, b| (*a - *b).abs() < EPS);
        if values.len() < 2 {
            return false;
        }
    }
    let u = scale * 25.4 / 72000.;
    let mut complete = true;
    for (name, whole, axis, normal, values, base, other) in [
        (
            "bottom",
            "width",
            DVec2::X,
            -DVec2::Y,
            &xs,
            -ys[0],
            ys[ys.len() - 1],
        ),
        (
            "left",
            "height",
            DVec2::Y,
            -DVec2::X,
            &ys,
            -xs[0],
            xs[xs.len() - 1],
        ),
    ] {
        let min = values[0];
        let max = values[values.len() - 1];
        let total = Line {
            floor,
            name: whole,
            dir: axis,
            out: -normal,
            base: other,
            u,
        };
        if max - min >= MIN {
            total.draw(&[Part::new(min, max, "total")], 24., shapes);
        } else {
            complete = false;
        }
        if values.len() <= 2 {
            continue;
        }
        if values.windows(2).any(|p| p[1] - p[0] < MIN) {
            complete = false;
            continue;
        }
        let spans = values
            .windows(2)
            .map(|p| Part::new(p[0], p[1], "interval"))
            .collect::<Vec<_>>();
        let row = Line {
            floor,
            name,
            out: normal,
            base,
            ..total
        };
        row.draw(&spans, 24., shapes);
    }
    complete
}

/// Dimensions of one unfolded wall. A separate key keeps the widths and
/// heights of the different wall panels selectable within one drawing.
pub(in crate::klimahaus) fn wall(
    shapes: &mut Vec<Shape>,
    floor: usize,
    base: DVec2,
    top: DVec2,
    u: f64,
    name: &str,
    id: &str,
) {
    let start = shapes.len();
    for (side, dir, out, b, a, z) in [
        ("width", DVec2::X, -DVec2::Y, -base.y, base.x, top.x),
        ("height", DVec2::Y, -DVec2::X, -base.x, base.y, top.y),
    ] {
        if z - a >= MIN {
            Line {
                floor,
                name: side,
                dir,
                out,
                base: b,
                u,
            }
            .draw(&[Part::new(a, z, "total")], 18., shapes);
        }
    }
    for q in &mut shapes[start..] {
        q.key = q
            .key
            .replace("/chain/", &format!("/wall/{name}/chain/"))
            .replace("/total", &format!("/{id}"));
    }
}

/// The source strings are generated here, never taken from CAD text.
pub(crate) fn identity(s: &Shape) -> Option<(&str, &str, &str)> {
    if s.layer != "KH-CHAIN" {
        return None;
    }
    let (_, tail) = s.key.split_once("/chain/")?;
    let (side, tail) = tail.split_once('/')?;
    let (order, role) = tail.split_once('/')?;
    Some((side, order, role))
}

pub(in crate::klimahaus) fn ledger(dir: &Path, inv: &Inventory) -> Result<()> {
    let mut out = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Massketten.csv"))?;
    out.write_record([
        "sheet",
        "floor",
        "side",
        "position",
        "reference",
        "ax_m",
        "ay_m",
        "bx_m",
        "by_m",
        "length_m",
        "printed",
    ])?;
    let mut write = |sheet: &str, s: &Shape| -> Result<()> {
        let Some((side, pos, reference)) = identity(s) else {
            return Ok(());
        };
        let [a, b] = [s.points[0], s.points[1]];
        out.serialize((
            sheet,
            (!matches!(side, "width" | "height" | "heights")).then_some(s.floor),
            side,
            pos,
            reference,
            a.x,
            a.y,
            b.x,
            b.y,
            a.v().distance(b.v()),
            !s.label.is_empty(),
        ))?;
        Ok(())
    };
    for s in &inv.shapes {
        if s.layer == "KH-CHAIN" {
            write(&format!("KH-02-{}", s.floor), s)?;
        }
    }
    for v in &inv.views {
        for s in &v.shapes {
            write(&v.code, s)?;
        }
    }
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bay(start: f64, end: f64, depth: f64, openings: Vec<Part>) -> Bay {
        Bay {
            start,
            end,
            depth,
            openings,
        }
    }
    #[test]
    fn projection_keeps_setbacks_but_not_room_splits() {
        let spans = parts(
            vec![
                bay(8., 12., 2., vec![Part::new(9.75, 8.65, "T-13")]),
                bay(0., 5.6, 0., vec![]),
                bay(5.6, 8., 0., vec![]),
            ],
            0.,
            12.,
        )
        .unwrap();
        assert_eq!(spans.len(), 4);
        for (p, w) in spans.iter().zip([8., 0.65, 1.10, 2.25]) {
            assert!((p.b - p.a - w).abs() < 1e-8);
        }
        assert_eq!(spans[2].id, "T-13");
        let mut result = vec![];
        Line {
            floor: 1,
            name: "bottom",
            dir: DVec2::X,
            out: -DVec2::Y,
            base: 0.,
            u: 0.035,
        }
        .draw(&spans, 30., &mut result);
        let dims = result
            .iter()
            .filter(|s| s.layer == "KH-CHAIN")
            .collect::<Vec<_>>();
        assert_eq!(dims.len(), 4);
        assert!(dims.iter().all(|s| s.annotation() && s.anchor.y < 0.));
        assert_eq!(identity(dims[2]), Some(("bottom", "3", "T-13")));
        assert_eq!(dims[2].label, "1.10");
        assert_eq!(result.len(), 14);
    }
    #[test]
    fn projection_rejects_occlusion_gaps_and_fabricated_lengths() {
        for bays in [
            vec![bay(0., 6., 0., vec![]), bay(4., 8., 1., vec![])],
            vec![bay(0., 4., 0., vec![]), bay(6., 8., 1., vec![])],
            vec![bay(0., 8., 0., vec![Part::new(0.0004, 3., "F-2")])],
            vec![bay(
                0.,
                8.,
                0.,
                vec![Part::new(4., 6., "F-1"), Part::new(5., 7., "F-3")],
            )],
            vec![bay(0., 8., 0., vec![Part::new(4., 8.01, "F-4")])],
        ] {
            assert!(parts(bays, 0., 8.).is_none());
        }
        assert_eq!(decimals(0.745), 3);
        assert_eq!(decimals(3. - 2.2), 2);
    }
    #[test]
    fn dense_chains_retain_every_native_measure_without_overprinting() {
        let spans = (0..60)
            .map(|i| Part::new(i as f64 / 10., (i + 1) as f64 / 10., "gap"))
            .collect::<Vec<_>>();
        let mut shapes = Vec::new();
        Line {
            floor: 2,
            name: "right",
            dir: DVec2::Y,
            out: DVec2::X,
            base: 0.,
            u: 0.04,
        }
        .draw(&spans, 33., &mut shapes);
        let dims = shapes
            .iter()
            .filter(|s| s.layer == "KH-CHAIN")
            .collect::<Vec<_>>();
        assert_eq!(dims.len(), 60);
        assert!(dims.iter().any(|d| d.label.is_empty()));
        for i in 0..dims.len() {
            for j in i + 1..dims.len() {
                let (a, b) = (dims[i], dims[j]);
                if a.label.is_empty() || b.label.is_empty() {
                    continue;
                }
                assert!(
                    (b.anchor.y - a.anchor.y).abs() >= 11. * 0.04
                        || (b.anchor.x - a.anchor.x).abs() >= 26. * 0.04
                );
            }
        }
    }
}
