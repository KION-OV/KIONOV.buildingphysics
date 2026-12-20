//! Physical cut through each floor. In an elevation the two states are
//! separated by a one-metre gutter so even coincident replacements are
//! individually visible and editable.
use super::*;
use compare::Piece;
use nature::{Sheet, Subject};

fn identifier(pos: &Position, l: Lang) -> String {
    format!("{}{}", pos.stage.prefix(l), pos.part.replace('-', ""))
}
fn tag(p: &Position, points: Vec<DVec2>, closed: bool) -> Shape {
    let anchor = points.iter().copied().sum::<DVec2>() / (points.len() as f64);
    Shape {
        floor: p.floor,
        layer: p.stage.layer(),
        points: points.into_iter().map(Into::into).collect(),
        closed,
        anchor: anchor.into(),
        label: String::new(),
        key: format!("{}/{}", p.stage.layer(), p.part),
    }
}
fn row(v: &Position, l: Lang) -> [String; 5] {
    [
        identifier(v, l),
        v.part.clone(),
        v.stage.name(l).into(),
        l.num(v.area_m2, 4),
        if v.opening {
            "–".into()
        } else {
            l.num(v.volume_m3, 4)
        },
    ]
}
fn label_longest(shapes: &mut [Shape], v: &Position, l: Lang) {
    let length = |p: &Shape| p.points[0].v().distance(p.points[1].v());
    if let Some(item) = shapes
        .iter_mut()
        .max_by(|a, b| length(a).total_cmp(&length(b)))
    {
        item.label = identifier(v, l);
    }
}
fn plane(s: &mut Sheet, v: &Position, l: Lang, changed: bool) {
    let start = s.shapes.len();
    let mut previous: Option<Piece> = None;
    let mut pieces: Vec<Piece> = Vec::new();
    for cut in &v.pieces {
        if !v.opening && !(cut.sill <= 1. && cut.head > 1.) {
            continue;
        }
        if let Some(last) = &mut previous {
            if last.end.v().distance(cut.start.v()) < EPS
                && (last.half_width - cut.half_width).abs() < EPS
                && (last.half_core - cut.half_core).abs() < EPS
            {
                last.end = cut.end;
                continue;
            }
        }
        if let Some(old) = previous.replace(cut.clone()) {
            pieces.push(old)
        }
    }
    if let Some(q) = previous {
        pieces.push(q)
    }
    for cut in pieces {
        let (a, b) = (cut.start.v(), cut.end.v());
        let mut d = (b - a).normalize();
        if d.x < -EPS || d.x.abs() <= EPS && d.y < 0. {
            d = -d
        }
        let n = d.perp();
        let k = cut.half_width;
        if v.opening {
            // The symbol moves across the wall, never along the axis.
            let lane = match v.stage {
                Stage::Keep => 0.,
                Stage::Remove => -0.58,
                Stage::Build => 0.58,
            };
            s.shapes
                .push(tag(v, vec![a + n * lane * k, b + n * lane * k], false));
        } else {
            let mut bands = vec![(-k, k)];
            if cut.half_core > EPS {
                bands = vec![(-k, -cut.half_core), (cut.half_core, k)]
            }
            for (lo, hi) in bands {
                s.shapes.push(tag(
                    v,
                    vec![a + n * lo, b + n * lo, b + n * hi, a + n * hi],
                    true,
                ));
            }
        }
    }
    if v.opening || changed {
        label_longest(&mut s.shapes[start..], v, l);
    }
}
/// Dissolve boundaries between pieces of the same retained wall. Cuts
/// for the opening deltas are not physical joints in the masonry.
fn outline(p: &Position, boxes: &[[f64; 4]], shapes: &mut Vec<Shape>) {
    let fixed = |x: f64| (x * 1e6).round() as i64;
    let mut scans = BTreeMap::<(bool, i64), BTreeSet<i64>>::new();
    for &[a, b, c, d] in boxes {
        for (vertical, at, u, v) in [
            (true, a, c, d),
            (true, b, c, d),
            (false, c, a, b),
            (false, d, a, b),
        ] {
            let line = scans.entry((vertical, fixed(at))).or_default();
            for point in [fixed(u), fixed(v)] {
                if !line.insert(point) {
                    line.remove(&point);
                }
            }
        }
    }
    for ((vertical, k), values) in scans {
        let mut start = None;
        for v in values {
            let a = if vertical {
                DVec2::new(k as f64, v as f64)
            } else {
                DVec2::new(v as f64, k as f64)
            } * 1e-6;
            if let Some(from) = start.take() {
                shapes.push(tag(p, vec![from, a], false))
            } else {
                start = Some(a);
            }
        }
    }
}
fn before_after(s: &mut Sheet, list: &[&Position], l: Lang) {
    let high = list
        .iter()
        .flat_map(|p| &p.pieces)
        .map(|p| p.head)
        .fold(0., f64::max);
    let mut changes = vec![];
    for &p in list {
        let start = s.shapes.len();
        let mut axis = (p.end.v() - p.start.v()).normalize();
        let mut origin = p.start.v();
        if axis.x < -EPS || axis.x.abs() <= EPS && axis.y < 0. {
            axis = -axis;
            origin = p.end.v();
        }
        let mut frames = vec![];
        for offset in [high + 1.25, 0.] {
            if offset != 0. && p.stage == Stage::Build || offset == 0. && p.stage == Stage::Remove {
                continue;
            }
            for piece in &p.pieces {
                let x = (piece.start.v() - origin).dot(axis);
                let y = (piece.end.v() - origin).dot(axis);
                let (lo, hi) = (piece.sill + offset, piece.head + offset);
                if !p.opening && p.stage == Stage::Keep {
                    frames.push([x, y, lo, hi]);
                } else {
                    let rect = vec![
                        DVec2::new(x, lo),
                        DVec2::new(y, lo),
                        DVec2::new(y, hi),
                        DVec2::new(x, hi),
                    ];
                    s.shapes.push(tag(p, rect, true));
                }
            }
        }
        if p.opening && p.stage != Stage::Keep {
            let op = &p.pieces[0];
            changes.push(format!(
                "{}   {} × {} m   {} {} m",
                identifier(p, l),
                l.num(op.start.v().distance(op.end.v()), 3),
                l.num(op.head - op.sill, 3),
                l.t("UK", "Quota"),
                l.num(op.sill, 3)
            ));
        }
        if p.opening || p.stage != Stage::Keep {
            label_longest(&mut s.shapes[start..], p, l);
        }
        outline(p, &frames, &mut s.shapes);
        s.rows.push(row(p, l));
    }
    if !changes.is_empty() {
        s.info.push(changes.join("   /   "));
    }
}
fn legend(s: &mut Sheet, r: &Report, list: &[&Position], l: Lang) {
    s.info.push(format!(
        "{} → {} {} · {} {}",
        r.source.title(l),
        l.t("Variante", "Variante"),
        r.target,
        l.t("Stand", "Rif."),
        &r.source.sha256[..12]
    ));
    let unresolved = list
        .iter()
        .filter(|v| r.review.contains(&v.part))
        .map(|v| v.part.clone())
        .collect::<BTreeSet<_>>();
    if !unresolved.is_empty() {
        s.info.push(format!(
            "{} · {}",
            l.t(
                "Aufbau geändert, Ersatz prüfen",
                "Stratigrafia modificata, verificare sostituzione"
            ),
            unresolved.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    s.shapes.sort_by_key(|v| match v.layer {
        "KH-KEEP" => 1,
        "KH-DEMO" => 2,
        "KH-NEW" => 3,
        "KH-NORTH" => 4,
        _ => 0,
    });
}
pub(super) fn make(r: &Report, inv: &Inventory, l: Lang) -> Vec<Sheet> {
    let mut result = Vec::new();
    let floors = r.positions.iter().map(|p| p.floor).collect::<BTreeSet<_>>();
    for floor in floors {
        let list = r
            .positions
            .iter()
            .filter(|v| v.floor == floor)
            .collect::<Vec<_>>();
        let mut s = Sheet::new(Subject::Phases, l, floor, inv);
        s.shapes.retain(|v| v.layer == "KH-NORTH");
        let mut affected = BTreeSet::new();
        for &v in &list {
            let changed = v.stage != Stage::Keep || r.review.contains(&v.part);
            plane(&mut s, v, l, changed);
            if changed {
                affected.insert(v.wall.clone());
            }
            if v.opening || changed {
                s.rows.push(row(v, l));
            }
        }
        if s.shapes.iter().any(|q| q.layer != "KH-NORTH") {
            s.info.push(
                l.t(
                    "Schnitt 1,00 m. Öffnungen in Projektion, versetzt in der Wanddicke.",
                    "Taglio a 1,00 m. Fori in proiezione, sfalsati nello spessore.",
                )
                .into(),
            );
            legend(&mut s, r, &list, l);
            result.push(s);
        }
        for id in affected {
            let mut s = Sheet::new(Subject::Facade, l, floor, inv);
            s.shapes.clear();
            s.code = format!("{}-{}", s.code, id.trim_start_matches("W-"));
            s.title = format!("{} · {id}", s.title);
            s.info.push(l.t("Oben vorher, unten nachher. Wandflächen in Projektion auf die jeweilige Achse.","In alto prima, in basso dopo. Superfici proiettate sull’asse della parete.").into());
            let items = list
                .iter()
                .copied()
                .filter(|v| v.wall == id)
                .collect::<Vec<_>>();
            before_after(&mut s, &items, l);
            legend(&mut s, r, &items, l);
            result.push(s);
        }
    }
    result
}
