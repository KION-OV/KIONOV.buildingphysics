use super::*;

pub(super) fn plan(inv: &Inventory, floor: usize, l: Lang) -> Sketch {
    let mut draw = Sketch::default();
    let shapes = || inv.shapes.iter().filter(|s| s.floor == floor);
    for sh in shapes() {
        match sh.layer {
            "KH-ZONE" | "KH-COLD" => {
                let fill = (sh.layer == "KH-COLD").then_some(Ink::Cold);
                draw.shape(sh, Ink::Secondary, fill, 0.22);
            }
            "KH-OUTER" => draw.shape(sh, Ink::Accent, None, 0.28),
            "KH-WALL" => draw.shape(sh, Ink::Main, None, 0.48),
            "KH-STEP" | "KH-STAIR" | "KH-FLIGHT" => draw.shape(sh, Ink::Secondary, None, 0.12),
            "KH-VOID" | "KH-CLEAR" | "KH-DORMER" => draw.shape(sh, Ink::Clay, None, 0.25),
            "KH-EXTEND" | "KH-CHAIN" | "KH-MARK" | "KH-SIZE" => {
                draw.shape(sh, Ink::Secondary, None, 0.10)
            }
            "KH-NORTH" => draw.shape(sh, Ink::Main, None, 0.23),
            "KH-CUT" => draw.shape(sh, Ink::Sky, None, 0.14),
            _ => (),
        }
    }
    // Place opening labels first, so that a room number cannot obscure one.
    for sh in shapes().filter(|s| matches!(s.layer, "KH-WINDOW" | "KH-DOOR")) {
        let colour = if sh.layer == "KH-WINDOW" {
            Ink::Sky
        } else {
            Ink::Clay
        };
        draw.shape(sh, colour, None, 0.95);
        let mut p = sh.anchor.v();
        if let [a, b] = sh.points.as_slice() {
            let d = b.v() - a.v();
            let delta = if d.x.abs() >= d.y.abs() {
                DVec2::Y
            } else {
                DVec2::X
            };
            p += delta * 0.57;
        }
        draw.tag(&sh.key, p.into(), &sh.label, colour);
    }
    for sh in shapes() {
        match sh.layer {
            "KH-ZONE" | "KH-COLD" => draw.tag(
                &sh.key,
                sh.anchor,
                sh.label.split_whitespace().next().unwrap_or(""),
                Ink::Main,
            ),
            "KH-SIZE" => {
                if let [a, b] = sh.points.as_slice() {
                    draw.tag(
                        &sh.key,
                        sh.anchor,
                        &l.num(a.v().distance(b.v()), 2),
                        Ink::Secondary,
                    );
                }
            }
            "KH-NORTH" | "KH-CUT" => draw.tag(&sh.key, sh.anchor, &sh.label, Ink::Main),
            _ => (),
        }
    }
    draw
}

pub(super) fn gross(inv: &Inventory, f: &Floor) -> Sketch {
    let mut draw = Sketch::default();
    for (i, p) in f.pieces.iter().enumerate() {
        let key = format!("area/{}/{}", f.floor, p.id);
        draw.path(
            &key,
            "KH-AREA",
            p.strip.outline(),
            true,
            Ink::Accent,
            Some(if i % 2 == 0 { Ink::Sea } else { Ink::Light }),
            0.22,
        );
        draw.tag(&key, p.strip.centre(), &p.id, Ink::Accent);
    }
    for s in &f.shapes {
        match s.layer {
            "KH-OUTER" => draw.shape(s, Ink::Main, None, 0.32),
            "KH-ADJ" | "KH-VOID" => {
                draw.shape(s, Ink::Clay, Some(Ink::Cold), 0.28);
                draw.tag(&s.key, s.anchor, &s.label, Ink::Clay);
            }
            _ => (),
        }
    }
    for s in inv
        .shapes
        .iter()
        .filter(|s| s.layer == "KH-CLEAR" && s.floor == f.floor)
    {
        draw.shape(s, Ink::Clay, None, 0.35);
    }
    draw
}

/// Constant axis lengths, 120° between the three axes. Coordinates are
/// reconstructed in the original plan frame before the parallel projection.
pub(super) fn isometric(v: &volume::Sheet) -> Sketch {
    const C: f64 = 0.8660254037844386;
    let iso = |xy: DVec2, z: f64| Pt {
        x: C * (xy.x - xy.y),
        y: 0.5 * (xy.x + xy.y) + z,
    };
    let mut faces = vec![];
    for (i, p) in v.parts.iter().enumerate() {
        let n = DVec2::from_array(p.profile.normal);
        let base = p.profile.base_m;
        let corners = p
            .strip
            .outline()
            .into_iter()
            .map(|q| {
                let h = if (q.x - p.strip.x0).abs() < 1e-8 {
                    p.height_m[0]
                } else {
                    p.height_m[1]
                };
                let xy = n * q.x + n.perp() * q.y;
                (xy, base + h)
            })
            .collect::<Vec<_>>();
        let key = format!("volume/{}/{}", v.floor, p.id);
        for (&(a, za), &(b, zb)) in corners
            .iter()
            .zip(corners.iter().cycle().skip(1))
            .take(corners.len())
        {
            let d = b - a;
            if d.x - d.y < 1e-9 {
                continue;
            }
            let fill = if d.x.abs() > d.y.abs() {
                Ink::Light
            } else {
                Ink::Face
            };
            let points = vec![iso(a, base), iso(b, base), iso(b, zb), iso(a, za)];
            let depth = (za + zb) * 0.25 + base * 0.5 - (a.x + a.y + b.x + b.y) * 0.5;
            faces.push((depth, key.clone(), points, fill));
        }
        let top = corners.iter().map(|&(a, z)| iso(a, z)).collect::<Vec<_>>();
        let depth = corners.iter().map(|&(a, z)| z - a.x - a.y).sum::<f64>() / corners.len() as f64;
        let fill = if p.profile.pitch_deg.abs() > 1e-8 {
            if p.strip.centre().x < p.profile.ridge_m {
                Ink::Sea
            } else {
                Ink::Roof
            }
        } else if i % 2 == 0 {
            Ink::Sea
        } else {
            Ink::Green
        };
        faces.push((depth, key, top, fill));
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut draw = Sketch::default();
    for (_, key, points, fill) in faces {
        draw.path(&key, "KH-AREA", points, true, Ink::Blue, Some(fill), 0.25);
    }
    draw
}

pub(super) fn decks(
    inv: &Inventory,
    v: &volume::Sheet,
    rows: &[envelope::Row],
) -> (Sketch, Vec<Deck>) {
    let mapped = volume::projections(inv, v);
    let mut sections = [Sketch::default(), Sketch::default()];
    let mut records = vec![];
    for (i, p) in v.decks.iter().enumerate() {
        let key = format!("deck/{}/{}", v.floor, p.id);
        let mut record = Deck {
            floor: v.floor,
            id: p.id.clone(),
            key: key.clone(),
            source: p.source.clone(),
            basis: Basis::Unlocated,
            share: p.share,
            projection_m2: p.projection_m2,
            slope_deg: p.slope_deg,
            model_m2: p.model_m2,
        };
        let Some(row) = rows
            .iter()
            .find(|r| r.source == p.source && r.id == p.id && r.floor == v.floor)
        else {
            records.push(record);
            continue;
        };
        let draw = &mut sections[usize::from(row.tilt_deg > 90.)];
        let Some(poly) = mapped.get(&p.id) else {
            // The input can contain an area without a matching outline.
            // Retain a location symbol only, never infer a fictitious boundary.
            if p.share.is_some_and(|x| (x - 1.).abs() > 1e-8) {
                record.basis = Basis::Partial;
            }
            records.push(record);
            if let Some(room) = inv
                .shapes
                .iter()
                .find(|s| s.key == row.zone && matches!(s.layer, "KH-ZONE" | "KH-COLD"))
            {
                draw.shape(room, Ink::Secondary, None, 0.22);
                draw.tag(&key, room.anchor, &p.id, Ink::Clay);
            }
            continue;
        };
        record.basis = if poly.interior {
            Basis::Interior
        } else if inv.exterior.is_some() {
            Basis::Exterior
        } else {
            Basis::Axis
        };
        records.push(record);
        let fill = Ink::family(i);
        for part in &poly.parts {
            draw.path(
                &key,
                "KH-AREA",
                part.clone(),
                true,
                Ink::Secondary,
                Some(fill),
                0.15,
            );
        }
        for hole in &poly.holes {
            draw.path(
                &key,
                "KH-VOID",
                hole.clone(),
                true,
                Ink::Clay,
                Some(Ink::Paper),
                0.22,
            );
        }
        if let Some(biggest) = poly.parts.iter().max_by(|a, b| area(a).total_cmp(&area(b))) {
            let centre = crate::klimahaus::geometry::atria::polygon::point(biggest);
            draw.tag(&key, centre, &p.id, Ink::Main);
        }
    }
    let [mut top, mut bottom] = sections;
    if let (Some(a), Some(b)) = (top.bounds(), bottom.bounds()) {
        let d = DVec2::new(0., a.y - b.y - b.h - 1.6);
        for path in &mut bottom.paths {
            for p in &mut path.points {
                *p = (p.v() + d).into();
            }
        }
        for (_, at, _, _) in &mut bottom.tags {
            *at += d;
        }
    }
    top.paths.extend(bottom.paths);
    top.tags.extend(bottom.tags);
    (top, records)
}

pub(super) fn view(v: &views::View) -> Sketch {
    let mut draw = Sketch::default();
    for s in &v.shapes {
        match s.layer {
            "KH-WALL" | "KH-ZONE" => draw.shape(s, Ink::Secondary, Some(Ink::Soft), 0.22),
            "KH-COLD" => draw.shape(s, Ink::Clay, Some(Ink::Cold), 0.22),
            "KH-OUTER" => draw.shape(s, Ink::Accent, None, 0.45),
            "KH-CLEAR" => draw.shape(s, Ink::Clay, None, 0.16),
            "KH-SLAB" | "KH-ROOF" | "KH-RIDGE" => draw.shape(s, Ink::Main, None, 0.35),
            _ => (),
        }
    }
    for s in &v.shapes {
        match s.layer {
            "KH-WINDOW" => draw.shape(s, Ink::Sky, Some(Ink::Glass), 0.23),
            "KH-DOOR" => draw.shape(s, Ink::Clay, Some(Ink::Cold), 0.23),
            _ => (),
        }
    }
    draw
}
