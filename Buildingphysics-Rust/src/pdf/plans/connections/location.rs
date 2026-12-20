//! The key plan uses the same geometry and position numbers as the KH-08
//! drawing. Keep the two projections separate for overlapping connections.
use super::*;
use crate::klimahaus::details::{Locator, Occurrence};

fn index_mark(b: &mut Book, x: f32, y: f32, n: usize) {
    let name = n.to_string();
    let w = b.fonts[1].measure(&name, 7.6);
    let half = (w * 0.5 + 2.).max(5.2);
    b.rect(x - half, y - 5.2, half * 2., 10.4, PET);
    b.text(x - w / 2., y + 2.7, &name, 7.6, 1, "1 1 1", w + 0.3);
}

fn map(
    b: &mut Book,
    page: &Locator,
    ids: &[&Occurrence],
    x: f32,
    width: f32,
    y: f32,
    height: f32,
    l: Lang,
) {
    let highlighted = |key: &str| ids.iter().position(|v| v.id == key);
    let chosen = |layer: &str, key: &str| match layer {
        "KH-EDGE" | "KH-POINT" | "KH-LEADER" | "KH-TAG" => highlighted(key).is_some(),
        _ => true,
    };
    let elements: Vec<_> = page
        .shapes
        .iter()
        .filter(|q| chosen(q.layer, &q.key))
        .collect();
    let (a, z) = elements.iter().flat_map(|q| &q.points).fold(
        (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
        |(lo, hi), p| (lo.min(p.v()), hi.max(p.v())),
    );
    let size = z - a;
    if !size.is_finite() || size.min_element() <= 0. {
        return;
    }
    let k = (((width - 23.) as f64) / size.x).min(((height - 47.) as f64) / size.y);
    let origin = (a + z) * 0.5;
    let pt = |p: Pt| {
        let v = (p.v() - origin) * k;
        (
            x + width * 0.5 + v.x as f32,
            y + height * 0.5 + 9. - v.y as f32,
        )
    };
    b.rect(x, y, width, height, "0.981 0.985 0.991");
    b.text(
        x + 7.,
        y + 14.,
        &format!(
            "{} {}   ·   {}",
            l.t("Ebene", "Piano"),
            page.floor,
            page.code
        ),
        8.6,
        1,
        PET,
        width - 12.,
    );
    let mut tags = vec![];
    for e in elements {
        if e.layer == "KH-TAG" {
            if let Some(i) = highlighted(&e.key) {
                tags.push((pt(e.anchor), i + 1));
            }
            continue;
        }
        let (sw, color) = match e.layer {
            "KH-OUTER" => (1.05, DARK),
            "KH-EDGE" => (3., AMBER),
            "KH-POINT" => (1.45, AMBER),
            "KH-LEADER" => (0.62, PET),
            "KH-WINDOW" | "KH-DOOR" => (1.25, SLATE),
            "KH-WALL" => (0.6, SLATE),
            _ => (0.48, GREY),
        };
        for (p, q) in e
            .points
            .iter()
            .zip(e.points.iter().cycle().skip(1))
            .take(e.points.len().saturating_sub(usize::from(!e.closed)))
        {
            line(b, pt(*p), pt(*q), sw, color);
        }
    }
    let mut used = Vec::<(f32, f32)>::new();
    for ((cx, cy), number) in tags {
        let mut place = (cx, cy);
        'search: for step in 0..=14 {
            for (dx, dy) in [
                (0., 1.),
                (0., -1.),
                (1., 0.),
                (-1., 0.),
                (1., 1.),
                (-1., -1.),
                (1., -1.),
                (-1., 1.),
            ] {
                let xx = cx + dx * 4. * step as f32;
                let yy = cy + dy * 4. * step as f32;
                if xx < x + 9. || xx > x + width - 9. || yy < y + 24. || yy > y + height - 7. {
                    continue;
                }
                if used
                    .iter()
                    .all(|(a, b)| (a - xx).abs() > 16. || (b - yy).abs() > 12.)
                {
                    place = (xx, yy);
                    break 'search;
                }
            }
        }
        if place != (cx, cy) {
            line(b, (cx, cy), place, 0.6, PET);
        }
        index_mark(b, place.0, place.1, number);
        used.push(place);
    }
}

pub(super) fn detail(b: &mut Book, schedule: &Schedule, sec: &Section, l: Lang) {
    let items: Vec<_> = schedule
        .lines
        .iter()
        .filter(|e| e.detail == sec.code)
        .collect();
    if items.is_empty() {
        return;
    }
    let plans: Vec<_> = schedule
        .positions
        .iter()
        .filter(|p| items.iter().any(|e| p.ids.contains(&e.id)))
        .collect();
    let title = l.t("Lage im Grundriss", "Posizione in pianta");
    // All positions stay accessible in KH-13 even in very large models.
    // Avoid squeezing an arbitrary number of storeys into an unreadable inset.
    if plans.is_empty() || plans.len() > 2 || items.len() > 12 {
        let names = plans
            .iter()
            .map(|q| q.code.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        b.para(&format!("{title}   /   KH-13    {names}"), PET);
        return;
    }
    let needed = (58. + items.len() as f32 * 16.).max(172.);
    let continuation = b.y + needed > 764.;
    if continuation {
        b.page(&format!("{title}    /    {}", sec.code));
    }
    let h = (760. - b.y).clamp(needed - 5., 246.);
    let y = if continuation { b.y + 10. } else { 766. - h };
    let span = if plans.len() == 1 { 216. } else { 294. };
    let width = (span - 4.) / plans.len() as f32;
    let col = X + span + 8.;
    line(b, (X, y), (R, y), 0.7, GREY);
    b.text(X, y + 16., title, 10., 1, DARK, 218.);
    b.right(
        R,
        y + 16.,
        l.t(
            "Übersicht ohne Maßstab   /   KH-13",
            "Schema fuori scala   /   KH-13",
        ),
        8.5,
        0,
        SLATE,
        266.,
    );
    for (i, p) in plans.iter().enumerate() {
        map(
            b,
            p,
            &items,
            X + i as f32 * width,
            width - 3.,
            y + 25.,
            h - 25.,
            l,
        );
    }
    b.text(
        col,
        y + 39.,
        l.t("Position", "Posizione"),
        8.5,
        1,
        SLATE,
        65.,
    );
    b.text(
        col + 68.,
        y + 39.,
        l.t("Bauteile", "Elementi"),
        8.5,
        1,
        SLATE,
        R - col - 116.,
    );
    b.right(R, y + 39., "m", 8.5, 1, SLATE, 42.);
    for (i, item) in items.iter().enumerate() {
        let row = y + 55. + 16. * i as f32;
        index_mark(b, col + 6., row - 2.7, i + 1);
        b.text(col + 17., row, &item.id, 8.5, 1, PET, 49.);
        b.text(
            col + 68.,
            row,
            &item.line.label(),
            8.4,
            0,
            DARK,
            R - col - 116.,
        );
        b.right(R, row, &l.num(item.line.metres, 3), 8.5, 1, DARK, 45.);
    }
    b.y = 766.;
}
