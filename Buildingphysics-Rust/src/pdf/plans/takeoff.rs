//! Same outlines, strips and coordinates as the editable area sheet.
use super::*;
use crate::{klimahaus::takeoff::Floor, model::Pt};

pub(super) fn diagram<'a>(
    b: &mut Book,
    shapes: &[crate::klimahaus::Shape],
    scale: f64,
    values: impl Iterator<Item = (&'a str, crate::klimahaus::takeoff::Strip, String)>,
    l: Lang,
) {
    if !shapes.iter().any(|q| !q.annotation() && q.closed) {
        return;
    }
    let (a, z) = shapes
        .iter()
        .filter(|v| !v.annotation())
        .flat_map(|v| &v.points)
        .fold(
            (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p.v()), hi.max(p.v())),
        );
    let k = 72000. / 25.4 / scale;
    let cy = 197. + ((z.y - a.y) * k * 0.5).clamp(72., 171.) as f32;
    let map = |pt: Pt| -> (f32, f32) {
        let xy = (pt.v() - (a + z) * 0.5) * k;
        (W * 0.5 + xy.x as f32, cy - xy.y as f32)
    };
    let mut bottom = b.y;
    let mut blocks = vec![];
    for (i, q) in shapes.iter().filter(|q| q.closed).enumerate() {
        let skip = q.layer == "KH-OUTER";
        let cut = matches!(q.layer, "KH-VOID" | "KH-ADJ");
        let colour = if cut {
            AMBER
        } else if skip {
            PET
        } else {
            SLATE
        };
        let fill = if q.layer == "KH-WALL" {
            "0.918 0.936 0.953"
        } else if cut {
            "1 0.953 0.875"
        } else if i % 2 == 0 {
            PALE
        } else {
            "0.855 0.936 0.942"
        };
        let weight = if skip { 1.25 } else { 0.65 };
        writeln!(b.content, "q {fill} rg {colour} RG {weight} w").unwrap();
        let mut lo = (f32::INFINITY, f32::INFINITY);
        let mut hi = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        for (index, &point) in q.points.iter().enumerate() {
            let (x, y) = map(point);
            lo = (lo.0.min(x), lo.1.min(y));
            hi = (hi.0.max(x), hi.1.max(y));
            bottom = bottom.max(y + 40.);
            writeln!(
                b.content,
                "{x:.3} {:.3} {}",
                H - y,
                if index == 0 { "m" } else { "l" }
            )
            .unwrap();
        }
        b.content.push_str(if skip { "h S Q\n" } else { "h B Q\n" });
        if cut {
            blocks.push((lo, hi));
            let (x, y) = map(q.anchor);
            let tw = b.fonts[1].measure(&q.label, 8.);
            if tw < hi.0 - lo.0 - 3. && hi.1 - lo.1 > 10. {
                b.text(x - tw * 0.5, y + 2.5, &q.label, 8., 1, AMBER, tw + 2.);
            }
        }
    }
    for (id, seg, area) in values {
        let width = (seg.width() * k) as f32;
        let aw = b.fonts[0].measure(&area, 8.);
        let tw = b.fonts[1].measure(id, 9.);
        'fit: for full in [true, false] {
            let w = if full { tw.max(aw) } else { tw };
            let h = if full { 24. } else { 12. };
            if width < w + 5. {
                continue;
            }
            for t in [0.5, 0.25, 0.75] {
                let x = seg.x0 + seg.width() * t;
                let edge = (w as f64 + 4.) * 0.5 / k / seg.width();
                if t - edge < 0. || t + edge > 1. {
                    continue;
                }
                let at = |row: [f64; 2], f: f64| row[0] + (row[1] - row[0]) * f;
                let hi = at(seg.top, t - edge).min(at(seg.top, t + edge));
                let lo = at(seg.bottom, t - edge).max(at(seg.bottom, t + edge));
                if (hi - lo) * k < h as f64 + 2. {
                    continue;
                }
                for r in [0.5, 0.25, 0.75] {
                    let (x, y) = map(Pt {
                        x,
                        y: lo + (hi - lo) * r,
                    });
                    if y - h * 0.5 < map(Pt { x: 0., y: hi }).1
                        || y + h * 0.5 > map(Pt { x: 0., y: lo }).1
                    {
                        continue;
                    }
                    if blocks.iter().any(|&(aa, bb)| {
                        x + w * 0.5 > aa.0 - 2.
                            && x - w * 0.5 < bb.0 + 2.
                            && y + h * 0.5 > aa.1 - 2.
                            && y - h * 0.5 < bb.1 + 2.
                    }) {
                        continue;
                    }
                    b.text(
                        x - tw * 0.5,
                        if full { y - 3. } else { y + 3. },
                        id,
                        9.,
                        1,
                        DARK,
                        tw + 2.,
                    );
                    if full {
                        b.text(x - aw * 0.5, y + 9., &area, 8., 0, SLATE, aw + 2.);
                    }
                    break 'fit;
                }
            }
        }
    }
    let mut notes = vec![];
    for q in shapes.iter().filter(|q| q.annotation()) {
        let width = if q.layer == "KH-MARK" { 0.4 } else { 0.55 };
        line(b, map(q.points[0]), map(q.points[1]), width, SLATE);
        if matches!(q.layer, "KH-CHAIN" | "KH-SIZE") {
            notes.push(q);
        }
    }
    for &q in notes.iter().filter(|q| !q.label.is_empty()) {
        dimensions::label(b, l, q, map(q.anchor));
    }
    b.y = bottom + 10.;
}

pub(super) fn page(b: &mut Book, s: &Floor, l: Lang) {
    b.page(&format!("{}   {}", s.code, s.title(l)));
    b.mark_drawing(&s.code);
    b.para(
        &format!(
            "1 : {:.0}    /    {}    /    {}",
            s.scale,
            s.source(l),
            l.t("Maße in m", "Quote in m")
        ),
        PET,
    );
    diagram(
        b,
        &s.shapes,
        s.scale,
        s.pieces
            .iter()
            .map(|p| (p.id.as_str(), p.strip, format!("{} m²", l.num(p.m2, 2)))),
        l,
    );
    b.para(
        &format!(
            "{}  {} m² • {} m³     /     {}  {} m² • {} m³",
            if s.exterior {
                l.t("Brutto", "Lorda")
            } else {
                l.t("Kontur", "Contorno")
            },
            l.num(s.model_m2, 3),
            l.num(s.model_m3, 3),
            l.t("Netto", "Netta"),
            l.num(s.net_m2, 3),
            l.num(s.net_m3, 3)
        ),
        DARK,
    );
    b.para(
        s.status(l),
        if s.equal && s.grid_complete {
            PET
        } else {
            AMBER
        },
    );
    if s.projection_m2.is_none() {
        return;
    }
    let labels = [
        l.t("Teil", "Parte"),
        l.t("Breite m", "Base m"),
        l.t("Links m", "Sinistra m"),
        l.t("Rechts m", "Destra m"),
        l.t("Mittel m", "Media m"),
        l.t("Fläche m²", "Area m²"),
    ];
    let col = [74., 90., 87., 87., 86., 93.];
    b.space(42.);
    b.row(&labels, &col, true);
    for p in &s.pieces {
        let t = p.strip;
        b.wrapped_row(
            &labels,
            &col,
            &[
                &p.id,
                &l.num(t.width(), 3),
                &l.num(t.height(0), 3),
                &l.num(t.height(1), 3),
                &l.num((t.height(0) + t.height(1)) * 0.5, 3),
                &l.num(p.m2, 3),
            ],
            0.,
        );
    }
    if let Some(raw) = s.projection_m2 {
        b.para(
            &format!(
                "{}    {} m²",
                l.t("Summe vor Abzügen", "Somma prima delle detrazioni"),
                l.num(raw, 3)
            ),
            DARK,
        );
    }
    for v in &s.deductions {
        b.para(
            &format!(
                "{} · {}     −{} m²",
                v.id,
                v.reason.label(l),
                l.num(v.m2, 3)
            ),
            AMBER,
        );
    }
    if let Some(value) = s.calculated_m2 {
        b.para(
            &format!(
                "{}    {} m²     /     {}    {} m²",
                l.t("Rechensumme", "Somma calcolata"),
                l.num(value, 3),
                l.t("Differenz zum Modell", "Differenza dal modello"),
                l.num(value - s.model_m2, 3)
            ),
            DARK,
        );
    }
    let notes: Vec<_> = s.shapes.iter().filter(|q| q.layer == "KH-CHAIN").collect();
    if notes.iter().any(|q| q.label.is_empty()) {
        dimensions::notes(b, l, &notes);
    }
    b.para(l.t("Teilfläche = Breite × mittlere Höhe in der Grundrissebene. Die Tabelle verwendet gerundete Maße. Die Höhen und das Volumen stehen im Blatt zum Geschossvolumen.","Area parziale = base × altezza media in pianta. Le quote in tabella sono arrotondate. Per altezze e volumi vedere la tavola dei volumi del piano."),SLATE);
}
