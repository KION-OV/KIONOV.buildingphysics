//! Same wall portions and real openings as in DXF and KIONOV.plan.
use super::*;
use crate::{
    klimahaus::{
        Shape,
        takeoff::envelope::{Page, Schedule},
    },
    model::Pt,
};

#[derive(Clone, Copy)]
struct Box2 {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}
impl Box2 {
    fn label(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            left: x - w * 0.5 - 1.6,
            top: y - h * 0.5 - 1.,
            right: x + w * 0.5 + 1.6,
            bottom: y + h * 0.5 + 1.,
        }
    }
    fn touches(self, other: Self) -> bool {
        self.left < other.right + 1.
            && self.right + 1. > other.left
            && self.top < other.bottom + 1.
            && self.bottom + 1. > other.top
    }
    fn contains(self, x: f32, y: f32) -> bool {
        (self.left..=self.right).contains(&x) && (self.top..=self.bottom).contains(&y)
    }
}

/// A small light or narrow door still needs a visible ID. Prefer a short
/// leader in the free wall area. Reserve dimensions and all other openings.
fn leader(
    b: &mut Book,
    label: &str,
    opening: Box2,
    occupied: &mut Vec<Box2>,
    top: f32,
    bottom: f32,
) -> bool {
    let w = b.fonts[1].measure(label, 7.);
    let (cx, cy) = (
        (opening.left + opening.right) * 0.5,
        (opening.top + opening.bottom) * 0.5,
    );
    for gap in [7.0_f32, 12., 19., 26., 34., 44.] {
        let left = opening.left - gap - w * 0.5;
        let right = opening.right + gap + w * 0.5;
        let above = opening.top - gap;
        let below = opening.bottom + gap;
        for (x, y) in [
            (cx, above),
            (right, cy),
            (left, cy),
            (cx, below),
            (right, above),
            (left, above),
            (right, below),
            (left, below),
        ] {
            let rect = Box2::label(x, y, w, 8.);
            if rect.left < X
                || rect.right > R
                || rect.top < top
                || rect.bottom > bottom
                || occupied.iter().any(|q| q.touches(rect))
            {
                continue;
            }
            // Reject a route through another window or a reserved caption.
            let (dx, dy) = (x - cx, y - cy);
            if occupied.iter().any(|q| {
                !q.contains(cx, cy)
                    && (1..18).any(|i| {
                        let t = i as f32 / 18.;
                        q.contains(cx + dx * t, cy + dy * t)
                    })
            }) {
                continue;
            }
            line(b, (cx, cy), (x, y), 0.56, PET);
            b.rect(cx - 0.8, cy - 0.8, 1.6, 1.6, PET);
            b.rect(
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                "1 1 1",
            );
            b.text(x - 0.5 * w, y + 2.25, label, 7., 1, PET, w + 2.);
            occupied.push(rect);
            return true;
        }
    }
    false
}

fn vertical(b: &mut Book, page: &Page, l: Lang) {
    b.page(&format!("{}   {}", page.code, page.title(l)));
    b.mark_drawing(&page.code);
    b.para(
        &format!(
            "1 : {:.0}    /    {}    /    {}",
            page.scale,
            l.t("Maße in m", "Quote in m"),
            l.t(
                "Breite und Höhe des Umrisses",
                "Larghezza e altezza d’ingombro"
            )
        ),
        PET,
    );
    let extent = page.shapes.iter().flat_map(|q| &q.points).fold(
        (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
        |(lo, hi), p| (lo.min(p.v()), hi.max(p.v())),
    );
    let k = 1. / page.unit();
    let top = b.y + 21.;
    let map = |p: Pt| {
        let dx = p.x - (extent.0.x + extent.1.x) * 0.5;
        (
            W * 0.5 + (dx * k) as f32,
            top + ((extent.1.y - p.y) * k) as f32,
        )
    };
    let mut bottom = top;
    for layer in ["KH-WALL", "KH-WINDOW", "KH-DOOR"] {
        let (fill, stroke) = match layer {
            "KH-WINDOW" => ("0.817 0.946 0.956", PET),
            "KH-DOOR" => ("1 0.946 0.843", AMBER),
            _ => (PALE, SLATE),
        };
        for s in page.shapes.iter().filter(|s| s.layer == layer) {
            writeln!(b.content, "q {fill} rg {stroke} RG 0.68 w").unwrap();
            for (i, p) in s.points.iter().enumerate() {
                let (x, y) = map(*p);
                writeln!(
                    b.content,
                    "{x:.3} {:.3} {}",
                    H - y,
                    if i == 0 { "m" } else { "l" }
                )
                .unwrap();
                bottom = bottom.max(y);
            }
            b.content.push_str("h B Q\n");
        }
    }
    let mut occupied = vec![];
    let mut leaders = vec![];
    let mut tags = vec![];
    for s in &page.shapes {
        if s.annotation() {
            let (a, z) = (map(s.points[0]), map(s.points[1]));
            line(b, a, z, 0.44, SLATE);
            occupied.push(Box2 {
                left: a.0.min(z.0) - 0.25,
                right: a.0.max(z.0) + 0.25,
                top: a.1.min(z.1) - 0.25,
                bottom: a.1.max(z.1) + 0.25,
            });
            bottom = bottom.max(a.1.max(z.1) + 12.);
            if s.layer == "KH-CHAIN" && !s.label.is_empty() {
                tags.push(s)
            }
        } else if !s.label.is_empty() {
            let (x, y) = map(s.anchor);
            let wall = s.layer == "KH-WALL";
            let (size, weight) = if wall { (8.7, 1) } else { (7., 1) };
            let width = b.fonts[weight].measure(&s.label, size);
            if wall {
                occupied.push(Box2::label(x, y, width, size));
            } else if s.points.len() == 4 {
                let (a, z) = (map(s.points[0]), map(s.points[2]));
                let window = Box2 {
                    left: a.0.min(z.0),
                    right: a.0.max(z.0),
                    top: a.1.min(z.1),
                    bottom: a.1.max(z.1),
                };
                occupied.push(window);
                if !fits(s, width, k) {
                    leaders.push((s, window));
                    continue;
                }
            }
            b.text(
                x - width * 0.5,
                y + size * 0.32,
                &s.label,
                size,
                weight,
                if wall { DARK } else { PET },
                width + 2.,
            );
        }
    }
    for s in tags {
        let (x, y, w) = dimensions::label(b, l, s, map(s.anchor));
        occupied.push(Box2::label(x + 0.5 * w, y, w, 8.));
    }
    let mut short = vec![];
    for (q, frame) in leaders {
        if !leader(b, &q.label, frame, &mut occupied, top - 16., bottom + 4.) {
            short.push(q.label.as_str());
        }
    }
    b.y = bottom + 8.;
    if !short.is_empty() {
        b.para(
            &format!(
                "{} · {}",
                l.t(
                    "Enge Öffnungen anhand der Tabelle im Fassadenplan prüfen",
                    "Verificare le aperture strette in facciata con la tabella"
                ),
                short.join(" · ")
            ),
            AMBER,
        );
    }
    let head = [
        l.t("Wand", "Parete"),
        l.t("Azimut", "Azimut"),
        l.t("Brutto m²", "Lorda m²"),
        l.t("Öffnungen m²", "Aperture m²"),
        l.t("Opak m²", "Opaca m²"),
        l.t("Fenster und Türen", "Finestre e porte"),
    ];
    let widths = [64., 53., 67., 83., 69., 181.];
    b.row(&head, &widths, true);
    for w in &page.items {
        let az = w
            .azimuth
            .map(|v| format!("{}°", l.num(v, 1)))
            .unwrap_or_else(|| "–".into());
        let keys = if w.openings.is_empty() {
            "–".into()
        } else {
            w.openings.join(" · ")
        };
        let id = if w.id == w.key {
            w.id.clone()
        } else {
            format!("{} / {}", w.id, w.key)
        };
        b.wrapped_row(
            &head,
            &widths,
            &[
                &id,
                &az,
                &l.num(w.gross_m2, 3),
                &l.num(w.openings_m2, 3),
                &l.num(w.opaque_m2, 3),
                &keys,
            ],
            0.,
        );
    }
    if page.items.iter().any(|w| !w.checked) {
        b.para(
            l.t(
                "Abweichende Wand- oder Öffnungsfläche im Aufmaß prüfen.",
                "Controllare le differenze di area delle pareti o delle aperture nel rilievo.",
            ),
            AMBER,
        )
    }
}
fn fits(s: &Shape, w: f32, k: f64) -> bool {
    s.points.len() == 4
        && (s.points[1].x - s.points[0].x).abs() * k > w as f64 + 2.
        && (s.points[2].y - s.points[1].y).abs() * k > 9.
}

pub(super) fn floor(
    b: &mut Book,
    schedule: &Schedule,
    pages: &[Page],
    floor: usize,
    l: Lang,
) -> Result<()> {
    let q = schedule
        .floors
        .iter()
        .find(|q| q.floor == floor)
        .context("Hülle / Involucro")?;
    for p in pages.iter().filter(|p| p.floor == floor) {
        vertical(b, p, l);
    }
    b.page(&format!(
        "KH-06   {} {floor}",
        l.t("Flächenbilanz · Geschoss", "Bilancio superfici · piano")
    ));
    b.para(l.t("Die Bruttofläche der Wände enthält Fenster und Türen. Für die Hüllfläche zählt jede Öffnung einmal. Die geneigten Dachflächen werden entlang der Dachhaut gemessen.","La superficie lorda delle pareti comprende finestre e porte. Ogni apertura è conteggiata una volta. Le falde sono misurate lungo la superficie inclinata."),SLATE);
    let header = [
        l.t("Wände brutto", "Pareti lorde"),
        l.t("Öffnungen", "Aperture"),
        l.t("Wände opak", "Pareti opache"),
        l.t("Decken und Dach", "Solai e tetto"),
        l.t("Hüllfläche", "Involucro"),
    ];
    let cols = [102., 94., 99., 115., 107.];
    b.row(&header, &cols, true);
    let nums = [
        q.wall_m2,
        q.openings_m2,
        q.opaque_m2,
        q.horizontal_m2,
        q.envelope_m2,
    ]
    .map(|x| format!("{} m²", l.num(x, 3)));
    b.row(&nums.each_ref().map(String::as_str), &cols, false);
    if !q.equal || !q.projections_equal {
        b.para(
            l.t(
                "Flächensummen und Projektionen prüfen.",
                "Verificare le somme e le proiezioni.",
            ),
            AMBER,
        );
    }
    let missing = schedule
        .rows
        .iter()
        .filter(|r| r.floor == floor && r.vertical() && r.drawn_m2.is_none())
        .map(|r| r.id.as_str())
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        b.para(
            &format!(
                "{} · {}",
                l.t("Ohne Projektion", "Senza proiezione"),
                missing.join(" · ")
            ),
            AMBER,
        );
    }
    Ok(())
}
