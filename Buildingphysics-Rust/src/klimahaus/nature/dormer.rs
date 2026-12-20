//! Roof plan of the horizontal projections retained in the A.9 check.
use super::*;
use glam::DVec2;
/// Half-open edge intersections keep a vertex on the ridge from counting
/// twice and split the ridge where a concave roof leaves a gap.
pub(super) fn ridge(body: &crate::library::joints::Body, s: &mut Sheet) {
    let n = DVec2::from_array(body.normal);
    let tangent = n.perp();
    let mut at = vec![];
    for (a, b) in body.ring.iter().zip(body.ring.iter().cycle().skip(1)) {
        let (p, q) = (DVec2::from_array(*a), DVec2::from_array(*b));
        let (x, y) = (p.dot(n) - body.ridge, q.dot(n) - body.ridge);
        if (x < 0.) != (y < 0.) {
            at.push(p.lerp(q, x / (x - y)));
        }
    }
    at.sort_by(|p, q| p.dot(tangent).total_cmp(&q.dot(tangent)));
    for (i, pair) in at.chunks_exact(2).enumerate() {
        if pair[0].distance(pair[1]) < 1e-7 {
            continue;
        }
        s.shapes.push(Shape {
            floor: s.floor,
            layer: "KH-RIDGE",
            points: vec![pair[0].into(), pair[1].into()],
            closed: false,
            anchor: ((pair[0] + pair[1]) * 0.5).into(),
            label: String::new(),
            key: format!("ridge/{}/{i}", body.id),
        });
    }
}
pub(super) fn draw(c: &Case, inv: &Inventory, l: Lang, s: &mut Sheet, total: Option<usize>) {
    s.shapes.retain(|v| {
        !matches!(
            v.layer,
            "KH-STEP" | "KH-DOOR" | "KH-STAIR" | "KH-WINDOW" | "KH-VOID" | "KH-ABOVE"
        )
    });
    if let Some(b) = c.model.shell.roof(s.floor) {
        ridge(b, s)
    }
    let floor = s.floor;
    for q in inv.dormers.iter().filter(|v| v.floor == floor) {
        projection(q, s);
        let dir = q
            .north
            .map(|n| static137::review::sun::direction(q.plan_deg - n));
        let ori = static137::review::sun::compass(dir, l);
        s.rows.push([
            q.id.clone(),
            format!("R{} · {ori} · {}°", q.room, l.num(q.pitch, 1)),
            q.entry.windows.len().to_string(),
            l.num(q.projected_m2, 4),
            l.num(q.patch_m2, 4),
        ]);
    }
    anchors(c, s);
    let count = inv.dormers.len();
    s.info.push(format!(
        "{} {}   /   {} {}",
        l.t("Im Gebäude erfasst", "Rilevati nell’edificio"),
        count,
        l.t("laut Angabe", "dichiarati"),
        total.map(|v| v.to_string()).unwrap_or_else(|| "–".into())
    ));
}

pub(super) fn projection(q: &static137::dormer::Projection, s: &mut Sheet) {
    let ring = &q.entry.points;
    s.shapes.push(Shape {
        floor: s.floor,
        layer: "KH-DORMER",
        points: ring.clone(),
        closed: true,
        anchor: geometry::atria::polygon::point(ring),
        label: q.id.clone(),
        key: format!("{}/{}", q.id, q.key),
    });
}

/// Show only the dormers that contribute to the selected daylight rooms.
pub(super) fn light(c: &Case, inv: &Inventory, s: &mut Sheet) {
    let mut any = false;
    for q in &inv.dormers {
        if q.floor == s.floor
            && !q.entry.windows.is_empty()
            && s.shapes
                .iter()
                .any(|sh| sh.layer == "KH-DAY" && sh.key == q.entry.room)
        {
            projection(q, s);
            any = true;
        }
    }
    if any {
        anchors(c, s);
    }
}
fn anchors(c: &Case, s: &mut Sheet) {
    // Use the same free-space search as the floor drawings. A room
    // number must not land on the edge of a dormer or the roof break.
    let boxes = s
        .shapes
        .iter()
        .filter(|v| {
            matches!(
                v.layer,
                "KH-DORMER" | "KH-RIDGE" | "KH-STAIR" | "KH-STEP" | "KH-VOID" | "KH-ABOVE"
            )
        })
        .flat_map(|v| {
            let rect = |points: &[Pt]| {
                points.iter().fold(
                    (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
                    |(lo, hi), p| (lo.min(p.v()), hi.max(p.v())),
                )
            };
            if v.layer == "KH-RIDGE" {
                let (a, b) = (v.points[0].v(), v.points[1].v());
                (0..16)
                    .map(|k| {
                        rect(&[
                            a.lerp(b, k as f64 / 16.).into(),
                            a.lerp(b, (k + 1) as f64 / 16.).into(),
                        ])
                    })
                    .collect::<Vec<_>>()
            } else {
                vec![rect(&v.points)]
            }
        })
        .collect::<Vec<_>>();
    for v in s
        .shapes
        .iter_mut()
        .filter(|s| matches!(s.layer, "KH-ZONE" | "KH-COLD" | "KH-DAY"))
    {
        if let Some(q) = v
            .label
            .strip_prefix('R')
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| c.model.zones.get(i))
        {
            v.anchor = annotations::room_anchor(q, &boxes).into();
        }
    }
}
