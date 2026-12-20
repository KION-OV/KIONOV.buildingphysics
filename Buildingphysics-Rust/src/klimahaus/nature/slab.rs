//! Detailed ground plan. The drawings can be prepared before the
//! spreadsheet has been loaded. Use the same model lengths and area keys.
use super::*;
use static137::ground::floor_line;
use static137::{Settings, boundary::Boundary};

pub(super) fn draw(c: &Case, q: &Settings, inv: &Inventory, l: Lang, s: &mut Sheet) {
    use std::collections::{BTreeMap, BTreeSet};
    let ext = inv.exterior.as_ref();
    let mut parts = BTreeMap::<String, Vec<(String, usize, f64)>>::new();
    let mut rooms = BTreeSet::new();
    let mut keys = BTreeSet::new();
    for d in c.model.deck_rows() {
        let Some(kind) = Boundary::deck(c, d, q.internal_mass) else {
            continue;
        };
        if !matches!(kind, Boundary::Below | Boundary::Soil) {
            continue;
        }
        let key = c.model.slab_key(d);
        let Some(id) = c.parts.assignments.get(&key) else {
            continue;
        };
        if kind.code(id, q).ok() != Some(11) {
            continue;
        }
        let i = if daylight::heated(c, d.from) {
            d.from
        } else if let Some(i) = d.to {
            i
        } else {
            continue;
        };
        let z = &c.model.zones[i];
        if z.floor != s.floor {
            continue;
        }
        let area = ext
            .and_then(|e| e.deck_m2.get(&key))
            .copied()
            .unwrap_or(d.area);
        let name = c
            .model
            .deck_labels()
            .get(&key)
            .cloned()
            .unwrap_or_else(|| key.clone());
        rooms.insert(i);
        keys.insert(key.clone());
        parts.entry(id.clone()).or_default().push((name, i, area));
        s.identify(&z.id, "KH-SOIL", &format!("R{}", i + 1));
    }
    if rooms.is_empty() {
        return;
    }
    let mut limits = Vec::new();
    for (i, f) in c.model.faces.iter().enumerate() {
        if !rooms.contains(&f.from) || f.to.is_some() {
            continue;
        }
        if let Some([a, b]) = ext.and_then(|e| e.wall_span.get(i)).copied().flatten() {
            let length = (a.v() - b.v()).length();
            limits.push((f.from, length));
            s.shapes.push(Shape {
                floor: s.floor,
                layer: "KH-PERIM",
                key: format!("W-{}-R{}", f.wall, f.from + 1),
                anchor: ((a.v() + b.v()) / 2.).into(),
                label: format!("P{}", limits.len()),
                closed: false,
                points: vec![a, b],
            });
        }
    }
    let perimeter = limits.iter().map(|q| q.1).sum::<f64>();
    let joints = c.junctions();
    let length = joints
        .graph
        .lines
        .iter()
        .filter(|v| floor_line(c, v, &keys))
        .map(|v| v.metres)
        .sum::<f64>();
    let mut gross = 0.;
    let mut listed = BTreeSet::new();
    for (id, rows) in parts {
        for (deck, room, area) in rows {
            let border = if listed.insert(room) {
                let p = limits
                    .iter()
                    .filter(|q| q.0 == room)
                    .map(|q| q.1)
                    .sum::<f64>();
                if ext.is_some() {
                    l.num(p, 4)
                } else {
                    "–".into()
                }
            } else {
                "–".into()
            };
            gross += area;
            let labels = limits
                .iter()
                .enumerate()
                .filter(|(_, q)| q.0 == room)
                .map(|(i, _)| format!("P{}", i + 1))
                .collect::<Vec<_>>()
                .join(", ");
            s.rows.push([
                format!("R{}", room + 1),
                if labels.is_empty() {
                    deck
                } else {
                    format!("{deck} · {labels}")
                },
                id.clone(),
                l.num(area, 4),
                border,
            ]);
        }
    }
    let p = if ext.is_some() {
        l.num(perimeter, 4)
    } else {
        "–".into()
    };
    s.rows.push([
        l.t("Summe", "Totale").into(),
        String::new(),
        String::new(),
        l.num(gross, 4),
        p,
    ]);
    s.info.push(format!(
        "{} · {} m · {}",
        l.t("Sockellänge im Modell", "Lunghezza dei nodi nel modello"),
        l.num(length, 4),
        ext.map(|e| e.gauge.foundation.label(l))
            .unwrap_or_else(|| l.t("Außenmaße fehlen", "Misure esterne mancanti"))
    ));
}
