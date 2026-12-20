use super::*;
use egui::{Color32, CursorIcon, Pos2, Sense, Stroke, vec2};
use glam::DVec2;

type Hover = Option<(String, Option<String>)>;
fn distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let v = b - a;
    (a + v * ((p - a).dot(v) / v.length_sq().max(0.001)).clamp(0., 1.)).distance(p)
}
/// Keep a readable distance to the dimension strokes when the preview
/// is smaller than the printable sheet. Hit testing uses the same anchor.
fn dimension_anchor(mut at: Pos2, a: Pos2, b: Pos2) -> Pos2 {
    if (b.y - a.y).abs() < (b.x - a.x).abs() {
        let d = at.y - a.y;
        at.y = a.y + if d > 0. { d.max(13.) } else { d.min(-13.) };
    } else {
        let d = at.x - a.x;
        at.x = a.x + if d > 0. { d.max(19.) } else { d.min(-19.) };
    }
    at
}

fn contains(points: &[Pos2], p: Pos2) -> bool {
    let mut inside = false;
    for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

// Keep each room stamp in the visible part of its polygon. Where a single
// line would cover a stair or cross a wall, try two lines and then just the
// identifier. Hover still shows the room name and its complete floor area.
fn intersects_area(r: Rect, a: Pos2, b: Pos2) -> bool {
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for (x, dx, start, end) in [
        (a.x, b.x - a.x, r.left(), r.right()),
        (a.y, b.y - a.y, r.top(), r.bottom()),
    ] {
        if dx.abs() < 1e-5 {
            if x < start || x > end {
                return false;
            }
        } else {
            let u = (start - x) / dx;
            let v = (end - x) / dx;
            lo = lo.max(u.min(v));
            hi = hi.min(u.max(v));
            if hi < lo {
                return false;
            }
        }
    }
    true
}
fn stamp_position(
    pts: &[Pos2],
    anchor: Pos2,
    sheet: Rect,
    size: Vec2,
    avoid: &[Rect],
) -> Option<Pos2> {
    let visible = Rect::from_points(pts).intersect(sheet);
    if size.x > visible.width() || size.y > visible.height() {
        return None;
    }
    let fits = |p: Pos2| {
        let r = Rect::from_center_size(p, size);
        visible.contains_rect(r)
            && !avoid.iter().any(|q| q.intersects(r))
            && contains(pts, p)
            && !pts
                .iter()
                .zip(pts.iter().cycle().skip(1))
                .any(|(&a, &b)| intersects_area(r, a, b))
    };
    if fits(anchor) {
        return Some(anchor);
    }
    let steps = if pts.len() > 100 { 5 } else { 12 };
    let mut best = None;
    for j in 1..steps {
        for i in 1..steps {
            let p = visible.min
                + visible.size() * vec2(i as f32 / steps as f32, j as f32 / steps as f32);
            let d = anchor.distance_sq(p);
            if best.is_none_or(|(q, _)| d < q) && fits(p) {
                best = Some((d, p));
            }
        }
    }
    best.map(|q| q.1)
}

fn ink(layer: &str, detail: bool) -> (Stroke, Option<Color32>) {
    let (w, c, fill): (f32, Color32, Option<Color32>) = match layer {
        "KH-CLADDING" => (1., DIM, Some(rgb(225, 239, 252))),
        "KH-THERMAL" | "KH-RETURN" => (2.6, rgb(184, 33, 51), None),
        "KH-CORE" => (1., DIM, Some(PALE)),
        "KH-INSULATION" => (1., PET, Some(MINT)),
        "KH-LIGHT" => (0.9, WARM, Some(rgb(255, 244, 227))),
        "KH-BDT-IN" => (2.4, WARM, None),
        "KH-SUN" | "KH-FIN" => (2.1, WARM, None),
        "KH-FRAME" => (1.4, INK, Some(LINE)),
        "KH-JOINT" => (1., WARM, Some(WARM)),
        "KH-PERIM" => (3.0, PET, None),
        "KH-KEEP" => (1.45, rgb(26, 26, 26), None),
        "KH-DEMO" => (2.95, rgb(231, 171, 0), Some(rgb(255, 221, 68))),
        "KH-NEW" => (1.95, rgb(209, 24, 30), Some(rgb(255, 191, 185))),
        "KH-AREA" => (1.25, PET, Some(MINT)),
        "KH-OUTER" => (1.8, PET, None),
        "KH-CUT" => (1., PET, None),
        "KH-STAIR" => (1.4, PET, None),
        "KH-STCUT" => (1.4, INK, None),
        "KH-VOID" | "KH-CHECK" => (1.95, WARM, None),
        "KH-ADJ" => (1.85, WARM, Some(rgb(255, 241, 222))),
        "KH-INCL" => (1.85, PET, Some(MINT)),
        "KH-DORMER" | "KH-TR" => (2.25, PET, Some(MINT)),
        "KH-PARCEL" => (2., INK, None),
        "KH-RAINROOF" => (1.8, PET, Some(rgb(201, 235, 240))),
        "KH-ROOFGREEN" | "KH-IRRIGATION" => (1.3, GREEN, Some(rgb(191, 227, 202))),
        "KH-VEGETATION" => (1., GREEN, Some(rgb(232, 244, 226))),
        "KH-PAVING" => (1., WARM, Some(rgb(253, 228, 193))),
        "KH-EXCLUDED" => (1., DIM, Some(PALE)),
        "KH-PV" => (1.25, PET, Some(MINT)),
        "KH-ST" => (1.65, WARM, Some(rgb(255, 241, 222))),
        "KH-RIDGE" => (1.55, WARM, None),
        "KH-FLIGHT" => (1.55, WARM, None),
        "KH-ABOVE" => (1.55, PET, None),
        "KH-STEP" => (0.85, DIM, None),
        "KH-HEAD" => (1.3, WARM, None),
        "KH-WALL" => (2.2, INK, None),
        "KH-DOOR" => (3.7, WARM, None),
        "KH-WINDOW" => (if detail { 2.6 } else { 4.2 }, PET, None),
        "KH-NORTH" => (1.5, INK, None),
        "KH-LEADER" => (1., PET, None),
        "KH-POINT" | "KH-EDGE" => (2.6, WARM, None),
        "KH-TAG" => (1., PET, Some(MINT)),
        "KH-ZONE" => (1.15, DIM, None),
        "KH-DAY" | "KH-AIR" | "KH-SOUND" | "KH-BDT" => (1.85, PET, None),
        "KH-SOIL" => (1.85, WARM, None),
        "KH-BURIED" => (4., WARM, None),
        "KH-COLD" => (1., LINE, None),
        _ => (0.85, DIM, None),
    };
    (Stroke::new(w, c), fill)
}

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    l: Lang,
    s: &Study,
    sheet: &Sheet,
    openings: &kh::geometry::atria::Schedule,
    overview: Option<&kh::submission::Page>,
    volume: Option<&kh::takeoff::volume::Sheet>,
    section: Option<&details::Section>,
    pan: &mut Vec2,
    zoom: &mut f32,
    measures: &mut measurements::Inspection,
) -> Hover {
    if r.width() < 30. || r.height() < 30. {
        return None;
    }
    // Keep the two elevations and the reference visible together at any zoom.
    // The sheet geometry gets its own viewport above these fixed lines.
    let mut r = r;
    if section.is_some_and(|d| d.span.is_some()) && r.height() >= 95. {
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        for sh in sheet.shapes.iter().rev().filter(|s| s.layer == "KH-SPAN") {
            let row = boxat(r.left() + 6., r.bottom() - 21., r.width() - 12., 21.);
            let width = p.layout_no_wrap(sh.label.clone(), bold(12.), PET).size().x;
            if width <= row.width() {
                middle(&p, row.center(), &sh.label, bold(12.), PET);
            } else {
                fit(&p, row, &sh.label, bold(11.), PET);
            }
            r.max.y = row.top();
        }
    }
    let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let response = ui.interact(
        r,
        ui.id().with(("kh-canvas", &sheet.code)),
        Sense::click_and_drag(),
    );
    let hover = response.hover_pos();
    if response.dragged() {
        *pan += ui.input(|i| i.pointer.delta());
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    }
    if response.double_clicked() {
        *pan = Vec2::ZERO;
        *zoom = 1.;
    }
    if let Some(at) = hover {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0. {
            let old = (*zoom).max(0.5);
            *zoom = (old * (scroll * 0.003).exp()).clamp(0.5, 12.);
            let d = at - r.center();
            *pan = d - (d - *pan) * (*zoom / old);
        }
    }
    if let Some(page) = overview {
        return submission::show(ui, &painter, r, page, pan, zoom, &response, l);
    }
    let mut lo = DVec2::splat(f64::INFINITY);
    let mut hi = DVec2::splat(f64::NEG_INFINITY);
    for sh in sheet.shapes.iter().filter(|s| s.layer != "KH-SPAN") {
        for p in sh.points.iter().chain(std::iter::once(&sh.anchor)) {
            lo = lo.min(p.v());
            hi = hi.max(p.v());
        }
    }
    if !lo.is_finite() || !hi.is_finite() {
        middle(
            &painter,
            r.center(),
            l.t("Geometrie ergänzen", "Integrare la geometria"),
            bold(14.),
            DIM,
        );
        return None;
    }
    let size = (hi - lo).max(DVec2::splat(1e-4));
    let k = (((r.width() - 68.).max(20.) / size.x as f32)
        .min((r.height() - 54.).max(20.) / size.y as f32))
        * (*zoom).max(0.5);
    let centre = (lo + hi) * 0.5;
    let xy = |p: DVec2| {
        let v = p - centre;
        r.center() + *pan + vec2(v.x as f32, -v.y as f32) * k
    };
    let mut result = None;
    let mut selected = measures.selected(sheet);
    let mut hot_measure = None;
    if let Some(mouse) = hover
        && !response.dragged()
    {
        let mut best = 6.;
        for sh in sheet
            .shapes
            .iter()
            .filter(|s| s.layer == "KH-CHAIN" && s.points.len() == 2)
        {
            let (a, b) = (xy(sh.points[0].v()), xy(sh.points[1].v()));
            let mut d = distance(mouse, a, b);
            if !sh.label.is_empty() {
                let at = dimension_anchor(xy(sh.anchor.v()), a, b);
                let footprint = Rect::from_center_size(at, vec2(7. * sh.label.len() as f32, 13.));
                if footprint.contains(mouse) {
                    d = d.min(at.distance(mouse) * 0.20);
                }
            }
            if d < best {
                hot_measure = Some(sh);
                best = d;
            }
        }
        if let Some(sh) = hot_measure {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if response.clicked() && !response.double_clicked() {
                measures.select(sheet, sh);
                selected = Some(sh);
            }
        }
    }
    let highlighted = hot_measure.or(selected);
    let focus_id = highlighted.and_then(measurements::opening);
    let mut labels = Vec::new();
    let mut tags = Vec::new();
    let mut occupied = vec![];
    let mut avoid = sheet
        .shapes
        .iter()
        .filter(|v| {
            matches!(
                v.layer,
                "KH-VOID" | "KH-ABOVE" | "KH-STAIR" | "KH-STEP" | "KH-CUT" | "KH-HEAD"
            )
        })
        .map(|v| {
            Rect::from_points(&v.points.iter().map(|p| xy(p.v())).collect::<Vec<_>>()).expand(2.)
        })
        .filter(|q| q.intersects(r))
        .collect::<Vec<_>>();
    let detail = section.is_some();
    let mut shapes = sheet.shapes.iter().collect::<Vec<_>>();
    shapes.retain(|s| !matches!(s.layer, "KH-RAINHOLE" | "KH-SPAN"));
    shapes.sort_by_key(|s| match s.layer {
        "KH-RAINROOF" | "KH-ROOFGREEN" | "KH-IRRIGATION" | "KH-VEGETATION" | "KH-PAVING"
        | "KH-EXCLUDED" => 0,
        "KH-ADJ" | "KH-INCL" | "KH-ZONE" | "KH-COLD" | "KH-AIR" | "KH-DAY" | "KH-SOIL"
        | "KH-SOUND" | "KH-BDT" | "KH-TR" | "KH-DORMER" | "KH-PV" | "KH-ST" => 0,
        "KH-AREA" => -1,
        "KH-WALL" => 1,
        "KH-DOOR" | "KH-WINDOW" => 3,
        "KH-CHAIN" => 6,
        "KH-LEADER" | "KH-CUT" => 4,
        "KH-TAG" | "KH-THERMAL" | "KH-RETURN" => 5,
        _ => 2,
    });
    for sh in shapes {
        if sh.layer == "KH-AID" {
            labels.push((1, xy(sh.anchor.v()), None, sh.label.clone(), PET, true));
            continue;
        }
        let pts = sh.points.iter().map(|p| xy(p.v())).collect::<Vec<_>>();
        if pts.len() < 2 {
            continue;
        }
        let anchor = xy(sh.anchor.v());
        let rect = Rect::from_points(&pts);
        if !rect.expand(24.).intersects(r) {
            continue;
        }
        let nearby = hover.is_some_and(|p| {
            if !rect.expand(5.).contains(p) {
                return false;
            }
            if sh.closed && contains(&pts, p) {
                return true;
            }
            pts.iter()
                .zip(pts.iter().cycle().skip(1))
                .take(pts.len() - usize::from(!sh.closed))
                .any(|(&a, &b)| distance(p, a, b) < 3.5)
        });
        let (mut stroke, mut fill) = ink(sh.layer, detail);
        if sh.closed && (sheet.code.starts_with("KH-06-") || sheet.code.starts_with(kh::aid::CODE))
        {
            stroke.width = if sh.layer == "KH-WALL" { 1.35 } else { 1.8 };
            fill = Some(match sh.layer {
                "KH-DOOR" => rgb(255, 241, 216),
                "KH-WINDOW" => rgb(202, 239, 243),
                _ => rgb(236, 243, 247),
            });
        }
        if sh.layer == "KH-AREA" && sh.label.ends_with(['0', '2', '4', '6', '8']) {
            fill = Some(rgb(212, 235, 239));
        }
        if nearby && matches!(sh.layer, "KH-THERMAL" | "KH-RETURN") {
            result = Some((
                format!(
                    "{} · {}",
                    l.t("Thermische Grenze", "Limite termico"),
                    sh.key
                ),
                None,
            ));
        }
        if nearby && !sh.label.is_empty() {
            stroke.color = PET;
            stroke.width += 1.;
            let info = section
                .and_then(|sec| sec.layers.iter().find(|q| q.id == sh.label))
                .map(|band| format!("{} · {} mm", band.caption(l), l.num(band.mm, 2)))
                .or_else(|| {
                    s.case()
                        .model
                        .zones
                        .iter()
                        .enumerate()
                        .find(|(_, z)| z.id == sh.key)
                        .map(|(i, z)| {
                            format!(
                                "{} · {} m²",
                                z.name,
                                l.num(openings.room_area(i, z.area), 2)
                            )
                        })
                })
                .unwrap_or_else(|| sh.label.clone());
            result = Some((info, None));
        }
        let selected_line = highlighted.is_some_and(|s| sh.layer == "KH-CHAIN" && sh.key == s.key);
        let selected_opening =
            matches!(sh.layer, "KH-WINDOW" | "KH-DOOR") && focus_id == Some(sh.label.as_str());
        if selected_line || selected_opening {
            stroke.color = PET;
            stroke.width = if selected_line {
                3.
            } else {
                stroke.width.max(3.) + 1.5
            };
        }
        if selected_line {
            for &p in &pts {
                painter.circle_filled(p, 4.4, WHITE);
                painter.circle_stroke(p, 3.8, Stroke::new(1.8_f32, PET));
            }
        }
        if sh.layer == "KH-TAG" {
            if let Some((id, part)) = sh.label.split_once(" / ") {
                tags.push((anchor, rect, id, part));
            }
            continue;
        }
        if let Some(fill) = fill.filter(|_| {
            sh.closed
                && !(matches!(sh.layer, "KH-DEMO" | "KH-NEW")
                    && (sh.key.contains("/F-") || sh.key.contains("/T-")))
        }) {
            crate::ui::building::outline(
                &painter,
                &pts,
                if selected_opening || nearby {
                    rgb(201, 238, 241)
                } else {
                    fill
                },
            );
        }
        let edges = pts
            .iter()
            .zip(pts.iter().cycle().skip(1))
            .take(pts.len() - usize::from(!sh.closed));
        for (&a, &b) in edges {
            if selected_opening && !sh.closed {
                painter.line_segment([a, b], Stroke::new(stroke.width + 7., rgb(181, 229, 234)));
            }
            if matches!(sh.layer, "KH-ABOVE" | "KH-STCUT" | "KH-RIDGE")
                || matches!(sh.layer, "KH-CUT" | "KH-STAIR" | "KH-HEAD") && a.distance(b) > 25.
            {
                let n = ((a.distance(b) / 10.).ceil() as usize).min(1000);
                for i in 0..n {
                    let p = a + (b - a) * ((i as f32) / n as f32);
                    let q = a + (b - a) * ((i as f32 + 0.65) / n as f32);
                    painter.line_segment([p, q], stroke);
                }
            } else {
                painter.line_segment([a, b], stroke);
            }
        }
        if let Some(("level", "1", _)) = kh::annotations::chain::identity(sh) {
            labels.push((
                1,
                pts[0] - vec2(28., 0.),
                None,
                format!("{} {}", l.t("G", "P"), sh.floor),
                PET,
                true,
            ));
        }
        if (sh.label.is_empty() && !selected_line) || sh.layer == "KH-OUTER" {
            continue;
        }
        if sheet.code.starts_with(kh::aid::CODE) && sh.layer == "KH-WALL" {
            continue;
        }
        let mut at = anchor;
        let mut strong = false;
        let mut caption = sh.label.replace("m2", "m²");
        if sh.layer == "KH-CHAIN" {
            at = dimension_anchor(at, pts[0], pts[1]);
        }
        if sh.layer == "KH-CHAIN" && sh.label.is_empty() {
            let len = sh.points[0].v().distance(sh.points[1].v());
            caption = l.num(len, kh::annotations::chain::decimals(len));
        }
        let mut priority = 3;
        let mut colour = stroke.color;
        match sh.layer {
            "KH-AREA" | "KH-ADJ" | "KH-INCL" | "KH-ZONE" | "KH-COLD" | "KH-AIR" | "KH-DAY"
            | "KH-SOIL" | "KH-SOUND" | "KH-BDT" => {
                priority = 2;
                strong = true;
                colour = match sh.layer {
                    "KH-ZONE" => INK,
                    "KH-COLD" => DIM,
                    "KH-SOIL" | "KH-ADJ" => WARM,
                    _ => PET,
                };
                if sh.layer == "KH-AREA" {
                    if let Some(v) = volume {
                        if let Some(p) = sh
                            .label
                            .strip_prefix('V')
                            .and_then(|id| id.parse::<usize>().ok())
                            .and_then(|idx| idx.checked_sub(1))
                            .and_then(|i| v.parts.get(i))
                            .filter(|p| p.id == sh.label)
                        {
                            caption = format!("{caption}  {} m³", l.num(p.volume_m3, 3));
                        }
                    } else {
                        caption = format!("{caption}  {} m²", l.num(kh::area(&sh.points), 3));
                    }
                }
                let number = caption.split_whitespace().next().unwrap_or("").to_string();
                let area = caption
                    .strip_prefix(&number)
                    .unwrap_or("")
                    .trim()
                    .replace('.', ",");
                let lines = if area.is_empty() {
                    vec![number]
                } else {
                    vec![
                        format!("{number}  {area}"),
                        format!("{number}\n{area}"),
                        number,
                    ]
                };
                let Some((point, name, size)) = lines.into_iter().find_map(|line| {
                    let compact = volume.is_some() && sh.layer == "KH-AREA" && line == sh.label;
                    let size = painter
                        .layout_no_wrap(line.clone(), bold(if compact { 10. } else { 12. }), colour)
                        .size()
                        + if compact { vec2(4., 4.) } else { vec2(8., 6.) };
                    stamp_position(&pts, anchor, r, size, &avoid).map(|p| (p, line, size))
                }) else {
                    continue;
                };
                at = point;
                caption = name;
                avoid.push(Rect::from_center_size(at, size));
            }
            "KH-DIM" | "KH-SIZE" | "KH-CHAIN" => {
                if sh.layer != "KH-DIM" {
                    caption = caption.replace('.', ",");
                }
                priority = 1;
                strong = true;
                colour = INK;
            }
            "KH-CUT" | "KH-NORTH" => {
                priority = 0;
                strong = true;
                colour = PET;
            }
            "KH-WALL" | "KH-WINDOW" | "KH-DOOR"
                if sh.closed
                    && (sheet.code.starts_with("KH-06-")
                        || sheet.code.starts_with(kh::aid::CODE)) =>
            {
                strong = true;
                priority = if sh.layer == "KH-WALL" { 1 } else { 2 };
            }
            "KH-WINDOW" | "KH-DOOR" | "KH-WALL" | "KH-BURIED" | "KH-PERIM" if !sh.closed => {
                let sign = if sh.layer == "KH-WALL" { 1. } else { -1. };
                at += if rect.height() > rect.width() {
                    vec2(-24. * sign, 0.)
                } else {
                    vec2(0., 13. * sign)
                };
                priority = if sh.layer == "KH-WALL" { 5 } else { 4 };
            }
            "KH-KEEP" | "KH-DEMO" | "KH-NEW" => {
                let delta = if sh.layer == "KH-DEMO" { 1. } else { -1. };
                at += if rect.height() > rect.width() {
                    vec2(23. * delta, 0.)
                } else {
                    vec2(0., 15. * delta)
                };
                strong = true;
                priority = if sh.layer == "KH-KEEP" { 4 } else { 1 };
                colour = if sh.layer == "KH-NEW" {
                    rgb(165, 15, 21)
                } else if sh.layer == "KH-DEMO" {
                    rgb(126, 84, 0)
                } else {
                    INK
                };
            }
            "KH-RAINROOF" | "KH-ROOFGREEN" | "KH-IRRIGATION" | "KH-VEGETATION" | "KH-PAVING"
            | "KH-EXCLUDED" => {
                colour = INK;
                priority = 3;
                strong = true;
            }
            "KH-PV" | "KH-ST" | "KH-DORMER" | "KH-TR" | "KH-VOID" | "KH-CHECK" | "KH-ABOVE"
            | "KH-STAIR" | "KH-STEP" => {
                colour = PET;
                priority = 3;
            }
            _ if detail => {
                if rect.width() < 16. || rect.height() < 13. {
                    continue;
                }
                strong = true;
                priority = 2;
            }
            _ if sh.closed => {
                caption = caption.split_whitespace().next().unwrap_or("").into();
            }
            _ => {}
        }
        if selected_line || selected_opening {
            priority = 0;
            strong = true;
            colour = PET;
        }
        // A room label or a neighbouring opening may already occupy the
        // first side. Keep the same centre line across the wall.
        let opposite = (!sh.closed
            && matches!(
                sh.layer,
                "KH-WINDOW" | "KH-DOOR" | "KH-WALL" | "KH-KEEP" | "KH-NEW" | "KH-DEMO"
            ))
        .then_some(anchor - (at - anchor));
        labels.push((priority, at, opposite, caption, colour, strong));
    }
    for (at, bounds, id, part) in tags {
        let full = bounds.width() >= 55. && bounds.height() >= 22.;
        let text = if full {
            format!("{id}\n{part}")
        } else {
            id.to_string()
        };
        let size = if full { 10.5 } else { 10. };
        let rect = Rect::from_center_size(
            at,
            vec2(
                bounds.width().max(if full { 65. } else { 45. }),
                bounds.height().max(if full { 27. } else { 17. }),
            ),
        );
        let selected = hover.is_some_and(|p| rect.contains(p));
        painter.rect_filled(rect, 4, if selected { PET } else { MINT });
        edge(&painter, rect, 4, PET);
        middle(
            &painter,
            at,
            &text,
            bold(size),
            if selected { WHITE } else { PET },
        );
        occupied.push(rect);
        if selected {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            result = Some((
                format!("{id} · {part}"),
                response.clicked().then(|| part.to_string()),
            ));
        }
    }
    labels.sort_by_key(|q| q.0);
    for (priority, at, opposite, label, color, strong) in labels {
        if !r.contains(at) && opposite.is_none_or(|v| !r.contains(v)) {
            continue;
        }
        let compact = volume.is_some()
            && label
                .strip_prefix('V')
                .is_some_and(|id| id.parse::<usize>().is_ok());
        let size = if compact {
            10.
        } else if priority <= 2 {
            12.
        } else {
            10.5
        };
        let ft = if strong { bold(size) } else { font(size) };
        let galley = painter.layout_no_wrap(label, ft, color);
        let Some(bounds) = std::iter::once(at)
            .chain(opposite)
            .map(|p| Rect::from_center_size(p, galley.size() + vec2(6., 3.)))
            .find(|b| r.contains_rect(*b) && occupied.iter().all(|q| !b.intersects(*q)))
        else {
            continue;
        };
        if priority > 0 || (highlighted.is_some() && strong && color == PET) {
            painter.rect_filled(bounds, 3, Color32::from_white_alpha(232));
        }
        painter.galley(bounds.center() - galley.size() * 0.5, galley, color);
        occupied.push(bounds);
        if occupied.len() >= 750 {
            break;
        }
    }
    if let Some(sh) = hot_measure {
        result = Some((measurements::info(sh, l), None));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;
    #[test]
    fn room_stamp_avoids_stair_openings_and_wall_lines() {
        let poly = [
            pos2(0., 0.),
            pos2(250., 0.),
            pos2(250., 100.),
            pos2(100., 100.),
            pos2(100., 60.),
            pos2(0., 60.),
        ];
        let sheet = Rect::from_points(&poly);
        let stair = Rect::from_min_max(pos2(190., 20.), pos2(235., 90.));
        let size = vec2(83., 20.);
        let at = stamp_position(&poly, pos2(170., 49.), sheet, size, &[stair]).unwrap();
        assert!(!Rect::from_center_size(at, size).intersects(stair));
        assert!(contains(&poly, at));
        assert!(stamp_position(&poly, at, sheet, vec2(40., 123.), &[]).is_none());
    }
}
