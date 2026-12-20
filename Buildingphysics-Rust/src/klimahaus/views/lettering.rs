//! KIONOV.plan 0.9 accepts editable lines and dimensions but has no text
//! item in the 2D JSON schema. Render short model identifiers with simple
//! single strokes. Each stroke has the same source link as the shape.
//! Only the independent DXF retains native text entities.
use super::*;
use native::{Drawing, point};
use serde_json::json;

// Row major 3 × 5 grid. Spaces separate strokes.
fn glyph(c: char) -> Option<&'static str> {
    Some(match c {
        '0' => "02EC0",
        '1' => "31D CE",
        '2' => "0286CE",
        '3' => "02EC 68",
        '4' => "068 2E",
        '5' => "2068EC",
        '6' => "20CE86",
        '7' => "02C",
        '8' => "02EC0 68",
        '9' => "8602EC",
        'A' => "C02E 68",
        'B' => "C01576 7BDC",
        'C' => "20CE",
        'D' => "C015BDC",
        'E' => "20CE 67",
        'F' => "C02 67",
        'G' => "20CE87",
        'H' => "0C 68 2E",
        'I' => "02 1D CE",
        'J' => "02ED9",
        'K' => "0C 26E",
        'L' => "0CE",
        'M' => "C042E",
        'm' => "C68E 7D",
        'N' => "C0E2",
        'O' => "02EC0",
        'P' => "C0286",
        'Q' => "02EC0 7E",
        'R' => "C0286 6E",
        'S' => "2068EC",
        'T' => "02 1D",
        'U' => "0CE2",
        'V' => "0D2",
        'W' => "0C7E2",
        'X' => "0E 2C",
        'Y' => "07 27 7D",
        'Z' => "02CE",
        ' ' => "",
        ',' => "AC",
        ':' => "45 AB",
        '/' => "C2",
        '(' => "1369D",
        ')' => "158BD",
        '+' => "68 4A",
        '=' => "35 9B",
        '-' => "68",
        '.' => "DE",
        _ => return None,
    })
}

pub(in crate::klimahaus) fn strokes(
    doc: &mut Drawing,
    s: &Shape,
    id: &str,
    centre: DVec2,
    h: f64,
    axis: DVec2,
) {
    if !id.chars().all(|c| glyph(c).is_some()) || h < 0.0041 || id.is_empty() {
        return;
    }
    let mut segments = Vec::new();
    let step = h / 4.;
    let start = centre - axis * (id.len() as f64 * 1.65 - 0.65) * step;
    for (i, c) in id.chars().enumerate() {
        let origin = start + axis * (i as f64 * 3.3) * step;
        let xy = |a: char| {
            let k = a.to_digit(16).unwrap();
            let p = origin + (axis * (k % 3) as f64 + axis.perp() * (2. - (k / 3) as f64)) * step;
            point(p.into())
        };
        for part in glyph(c).unwrap().split_whitespace() {
            let p = part.chars().map(xy).collect::<Vec<_>>();
            segments
                .extend(p.windows(2).filter_map(|q| {
                    (q[0].v().distance(q[1].v()) >= 0.001).then_some((q[0], q[1]))
                }));
        }
    }
    // Never let optional lettering prevent a large floor from opening.
    if doc.items.len() + segments.len() > 20000 {
        return;
    }
    for (a, b) in segments {
        let n = doc.items.len() + 1;
        doc.items.push(json!({"id":n,"kind":"line","a":a,"b":b}));
        doc.links.push(json!({"item":n,"source":s.key,"label":s.label,"layer":"KH-ID","text":id,"role":s.layer}));
    }
}

/// The native storey has its own area (with its structural stair). A line
/// overlay does not physically cut that slab. Put the additional KlimaHaus
/// net area at the opening and keep both exact values on the line links.
pub(in crate::klimahaus) fn floor_areas(
    doc: &mut Drawing,
    inv: &Inventory,
    m: &Model,
    floor: usize,
) {
    for row in inv
        .openings
        .rows
        .iter()
        .filter(|o| !o.stair && o.floor == floor)
    {
        let Some(i) = row.upper.and_then(|n| n.checked_sub(1)) else {
            continue;
        };
        let Some(sh) = inv
            .shapes
            .iter()
            .find(|s| s.layer == "KH-VOID" && s.label == row.id)
        else {
            continue;
        };
        let base = m.zones[i].area;
        let net = inv.openings.room_area(i, base);
        let id = format!("R{}-KH{net:.2}", i + 1);
        let centre = sh.anchor.v();
        let available = |y| {
            spans(&sh.points, y)
                .into_iter()
                .filter(|(l, r)| *l < centre.x && centre.x < *r)
                .map(|(l, r)| (centre.x - l).min(r - centre.x))
                .fold(0., f64::max)
        };
        let old = (1.65 * available(centre.y) / (0.825 * sh.label.len().max(1) as f64)).min(0.19);
        let pos = centre - DVec2::Y * (0.66 * old);
        let mut h = (0.79 * old).min(0.15);
        while h > 0.02 {
            let min = available(pos.y - h * 1.25)
                .min(available(pos.y - h * 0.68))
                .min(available(pos.y));
            if min > 0.45 * id.len() as f64 * h {
                break;
            }
            h *= 0.75;
        }
        if h > 0.02 {
            strokes(doc, sh, &id, pos - DVec2::Y * h * 0.68, h, DVec2::X);
        }
        for link in &mut doc.links {
            if link["layer"] == "KH-VOID" && link["source"] == sh.key {
                link["room"] = json!(format!("R{}", i + 1));
                link["plan_net_m2"] = json!(base);
                link["kh_net_m2"] = json!(net);
                link["cut_m2"] = json!(row.net_deduction_m2);
            }
        }
    }
}
pub(in crate::klimahaus) fn add(doc: &mut Drawing, shapes: &[&Shape], sheet: &str) {
    let detail = shapes.iter().any(|q| q.layer == "KH-DIM");
    // Daylight sheets show all windows even on floors without a selected room.
    let labelled_openings = sheet.starts_with("KH-15-")
        || sheet.starts_with("KH-17-")
        || sheet.starts_with("KH-20-")
        || sheet.starts_with("KH-21-")
        || sheet.starts_with("KH-24-")
        || sheet.starts_with("KH-27-")
        || sheet.starts_with("KH-28-");
    for &s in shapes
        .iter()
        .filter(|s| !s.label.is_empty() && s.points.len() >= 2)
    {
        let centre = s.anchor.v();
        match s.layer {
            "KH-SPAN" => strokes(doc, s, &s.label, centre, details::HEIGHT_TEXT_M, DVec2::X),
            "KH-WALL" | "KH-WINDOW" | "KH-DOOR" if sheet.starts_with("KH-06-") && s.closed => {
                let w = (s.points[1].x - s.points[0].x).abs();
                let h = if s.layer == "KH-WALL" {
                    0.24
                } else {
                    (w * 0.84 / (0.825 * s.label.len().max(1) as f64)).min(0.19)
                };
                strokes(doc, s, &s.label, centre, h, DVec2::X);
            }
            "KH-TAG" => {
                let Some((id, part)) = s.label.split_once(" / ") else {
                    continue;
                };
                let u = s.points[0].v().distance(s.points[1].v()) / 50.;
                for (offset, code) in [(4.8, id), (-4.8, part)] {
                    strokes(
                        doc,
                        s,
                        code,
                        centre + DVec2::Y * offset * u,
                        6.1 * u,
                        DVec2::X,
                    );
                }
            }
            "KH-KEEP" | "KH-DEMO" | "KH-NEW" => {
                let v = s.points[1].v() - s.points[0].v();
                let mut axis = v.normalize_or_zero();
                if axis.x < -1e-6 || axis.x.abs() < 1e-6 && axis.y < 0. {
                    axis = -axis;
                }
                let shift = if s.layer == "KH-DEMO" { -0.31 } else { 0.31 };
                strokes(doc, s, &s.label, centre + shift * axis.perp(), 0.15, axis);
            }
            "KH-NORTH" | "KH-CUT" => {
                let len = s.points[0].v().distance(s.points[1].v());
                strokes(
                    doc,
                    s,
                    &s.label,
                    centre,
                    len * if s.layer == "KH-NORTH" { 0.34 } else { 0.72 },
                    DVec2::X,
                );
            }
            "KH-AREA" | "KH-VEGETATION" | "KH-IRRIGATION" | "KH-RAINROOF" | "KH-ROOFGREEN"
            | "KH-PAVING" | "KH-EXCLUDED" | "KH-PV" | "KH-ST" | "KH-DORMER" | "KH-TR"
            | "KH-ADJ" | "KH-INCL" | "KH-VOID" | "KH-ABOVE" | "KH-STAIR" | "KH-AIR" | "KH-DAY"
            | "KH-SOIL" | "KH-SOUND" | "KH-BDT" => {
                let free = spans(&s.points, centre.y)
                    .into_iter()
                    .filter(|(a, b)| *a < centre.x && centre.x < *b)
                    .map(|(a, b)| (centre.x - a).min(b - centre.x))
                    .fold(0., f64::max);
                let h = (1.65 * free / (0.825 * s.label.len().max(1) as f64)).min(0.19);
                strokes(doc, s, &s.label, centre, h, DVec2::X);
            }
            "KH-WINDOW" | "KH-DOOR" | "KH-BURIED" | "KH-PERIM"
                if !s.closed && doc.rooms.is_empty() && !detail && labelled_openings =>
            {
                let direction = (s.points[1].v() - s.points[0].v()).normalize_or_zero();
                let axis = if direction.x < 0. || (direction.x.abs() < 1e-6 && direction.y < 0.) {
                    -direction
                } else {
                    direction
                };
                if axis.length_squared() > 0.9 {
                    strokes(doc, s, &s.label, centre + axis.perp() * 0.22, 0.15, axis);
                }
            }
            "KH-ZONE" | "KH-COLD"
                if doc.rooms.is_empty() && !doc.items.iter().any(|item| item["kind"] == "wall") =>
            {
                if let Some(id) = s.label.split_whitespace().next() {
                    // A concave zone may have its centroid outside the room.
                    if spans(&s.points, centre.y)
                        .iter()
                        .any(|&(a, b)| a + 0.33 < centre.x && centre.x < b - 0.33)
                    {
                        strokes(doc, s, id, centre, 0.19, DVec2::X);
                    }
                }
            }
            "KH-CLADDING" | "KH-CORE" | "KH-INSULATION" | "KH-FRAME" | "KH-JOINT" | "KH-LIGHT"
                if detail && s.closed && s.points.len() == 4 =>
            {
                let a = s.points[1].v() - s.points[0].v();
                let b = s.points[3].v() - s.points[0].v();
                let (t, w) = if a.length() > b.length() {
                    (a, b)
                } else {
                    (b, a)
                };
                let Some(mut axis) = t.try_normalize() else {
                    continue;
                };
                if axis.x < -1e-6 || (axis.x.abs() <= 1e-6 && axis.y < 0.) {
                    axis = -axis;
                }
                let h = 0.036f64
                    .min(t.length() * 0.72 / (0.825 * s.label.len() as f64))
                    .min(axis.perp_dot(w).abs() * 0.68);
                strokes(doc, s, &s.label, centre, h, axis);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_codes_fit_plan() {
        let s = Shape {
            floor: 0,
            layer: "KH-TAG",
            points: vec![Pt { x: 0., y: 0. }, Pt { x: 0.5, y: 0. }],
            closed: true,
            anchor: Pt { x: 0.25, y: 0. },
            label: "J-0021 / KH-12-045".to_string(),
            key: "J-0021".into(),
        };
        let mut d = Drawing::default();
        add(&mut d, &[&s], "KH-12-045");
        assert!(d.items.len() > 28 && d.items.len() == d.links.len());
        assert!(d.links.iter().any(|v| v["text"] == "KH-12-045"));
        for item in &d.items {
            for p in ["a", "b"] {
                let x = item[p]["x"].as_f64().unwrap();
                let y = item[p]["y"].as_f64().unwrap();
                assert!((0.01..0.49).contains(&x) && y.abs() < 0.11);
            }
        }
    }
}
