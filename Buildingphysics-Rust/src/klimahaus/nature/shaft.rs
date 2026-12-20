//! A.5 overlay at both sides of the separating horizontal element.
use super::*;
use static137::shaft::Projection;
fn outline(s: &mut Sheet, q: &Projection, points: &[Pt], layer: &'static str, label: &str) {
    if points.len() < 3 {
        return;
    }
    s.shapes.push(Shape {
        floor: s.floor,
        layer,
        points: points.to_vec(),
        closed: true,
        anchor: geometry::atria::polygon::point(points),
        label: label.into(),
        key: format!("{}/{layer}/{}", q.id, q.key),
    });
}
pub(super) fn draw(c: &Case, inv: &Inventory, l: Lang, s: &mut Sheet) {
    s.shapes
        .retain(|v| !matches!(v.layer, "KH-STEP" | "KH-DOOR" | "KH-STAIR"));
    let mut rooms = BTreeSet::new();
    for q in &inv.shafts {
        let upper = q.floor == s.floor;
        if !upper && s.floor + 1 != q.floor {
            continue;
        }
        rooms.insert(if upper { q.upper - 1 } else { q.lower - 1 });
        outline(s, q, &q.points, "KH-TR", &q.id);
        outline(s, q, &q.flight, "KH-FLIGHT", "");
        if !q.entry.stair.is_empty()
            && let Some(o) = inv
                .openings
                .rows
                .iter()
                .find(|e| e.stair && e.id == q.entry.stair && e.floor == q.floor)
        {
            outline(s, q, &o.points, "KH-STCUT", "");
        }
        let v = |x: f64| l.num(x, 4);
        s.rows.push([
            q.id.clone(),
            q.rooms(),
            format!("{} · {}", q.deck, q.entry.method.number()),
            q.cut.map(v).unwrap_or_else(|| "–".into()),
            v(q.area),
        ]);
        if q.open() {
            s.info.push(format!(
                "{}   /   {}   /   U 2,0 W/(m²K)   ·   fi 1,0   ·   {} W/K",
                q.id,
                l.t("Fiktives Bauteil", "Elemento fittizio"),
                v(2. * q.area)
            ));
        } else {
            s.info.push(format!(
                "{}   /   {}   ·   {}",
                q.id,
                q.entry.method.title(l),
                l.t(
                    "Fläche bereits in der Decke enthalten",
                    "Superficie già compresa nel solaio"
                )
            ));
        }
    }
    if rooms.is_empty() {
        return;
    }
    let mut doors = BTreeSet::new();
    for f in &c.model.faces {
        if !rooms.contains(&f.from) && !f.to.is_some_and(|i| rooms.contains(&i)) {
            continue;
        }
        for o in &f.openings {
            if o.window() || !doors.insert(o.id) {
                continue;
            }
            s.shapes.push(Shape {
                floor: s.floor,
                layer: "KH-DOOR",
                points: vec![o.a, o.b],
                closed: false,
                anchor: ((o.a.v() + o.b.v()) * 0.5).into(),
                label: format!("T-{}", o.id),
                key: o.token.clone(),
            });
        }
    }
}
