//! Additional Nature plans use the same metre coordinates and quantities
//! as DXF, the in-app view and the editable working drawings.
use super::*;
use crate::klimahaus::nature::{Sheet, Subject};
use crate::model::Pt;

fn draw(b: &mut Book, s: &Sheet, l: Lang) {
    b.page(&format!("{}   {}", s.code, s.title));
    b.mark_drawing(&s.code);
    let (lo, hi) = s.shapes.iter().flat_map(|x| &x.points).fold(
        (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
        |(lo, hi), p| (lo.min(p.v()), hi.max(p.v())),
    );
    let need = (((hi.x - lo.x) / 468.).max((hi.y - lo.y) / 277.)) * 72000. / 25.4;
    let scale = [25., 50., 75., 100., 125., 150., 200., 250., 500., 1000.]
        .into_iter()
        .find(|f| *f >= need)
        .unwrap_or_else(|| need.ceil());
    b.para(
        &format!(
            "{}   /   1 : {scale:.0}   ·   A4   /   {}",
            match s.subject {
                Subject::Pressure => "BDT",
                Subject::Sun => "A.12",
                Subject::Openings => "A.10",
                Subject::Voids => "A.2 · A.3",
                Subject::Adjacent => "A.6 · A.7 · A.8",
                Subject::Shaft => "A.5",
                Subject::Dormer => "A.9",
                Subject::Collectors => "PV · ST",
                Subject::Parcel => "Nature 2026 · § 3.2",
                Subject::Slab => "A.4 · A.11",
                Subject::Phases | Subject::Facade => "§ 2.1",
                _ => "Nature",
            },
            l.t("Zuordnung aus der Variante", "Associazione dalla variante")
        ),
        PET,
    );
    let k = 72000. / 25.4 / scale;
    let xy = |p: Pt| {
        let v = (p.v() - (lo + hi) * 0.5) * k;
        (W * 0.5 + v.x as f32, 318. - v.y as f32)
    };
    for shape in s.shapes.iter().filter(|sh| {
        matches!(
            sh.layer,
            "KH-VEGETATION"
                | "KH-IRRIGATION"
                | "KH-RAINROOF"
                | "KH-ROOFGREEN"
                | "KH-PAVING"
                | "KH-EXCLUDED"
                | "KH-PV"
                | "KH-ST"
                | "KH-DORMER"
                | "KH-TR"
                | "KH-ADJ"
                | "KH-INCL"
                | "KH-AIR"
                | "KH-DAY"
                | "KH-SOIL"
                | "KH-SOUND"
                | "KH-BDT"
        ) || sh.closed && matches!(sh.layer, "KH-DEMO" | "KH-NEW") && sh.key.contains("/W-")
    }) {
        let color = if shape.layer == "KH-VEGETATION" {
            "0.911 0.957 0.887"
        } else if matches!(shape.layer, "KH-ROOFGREEN" | "KH-IRRIGATION") {
            "0.748 0.892 0.793"
        } else if shape.layer == "KH-RAINROOF" {
            "0.788 0.919 0.942"
        } else if shape.layer == "KH-PAVING" {
            "0.992 0.897 0.758"
        } else if shape.layer == "KH-EXCLUDED" {
            "0.918 0.918 0.918"
        } else if shape.layer == "KH-DEMO" {
            "1 0.878 0.10"
        } else if shape.layer == "KH-NEW" {
            "1 0.760 0.742"
        } else if matches!(shape.layer, "KH-SOIL" | "KH-ADJ" | "KH-ST") {
            "1 0.946 0.873"
        } else {
            PALE
        };
        writeln!(b.content, "q {color} rg").unwrap();
        for (i, p) in shape.points.iter().enumerate() {
            let (x, y) = xy(*p);
            writeln!(
                b.content,
                "{x:.3} {:.3} {}",
                H - y,
                if i == 0 { "m" } else { "l" }
            )
            .unwrap();
        }
        b.content.push_str("h f Q\n");
    }
    let mut shapes = s.shapes.iter().collect::<Vec<_>>();
    shapes.sort_by_key(|v| match v.layer {
        "KH-WALL" | "KH-OUTER" | "KH-PARCEL" => 1,
        "KH-NORTH" | "KH-BURIED" | "KH-WINDOW" | "KH-DOOR" => 2,
        _ => 0,
    });
    for sh in &shapes {
        let (w, col) = match sh.layer {
            "KH-SOIL" | "KH-ADJ" => (0.95, AMBER),
            "KH-INCL" => (0.95, PET),
            "KH-DORMER" | "KH-TR" => (1.95, PET),
            "KH-RAINROOF" | "KH-ROOFGREEN" => (1.45, PET),
            "KH-PAVING" => (0.85, AMBER),
            "KH-PARCEL" => (1.4, DARK),
            "KH-RAINHOLE" => continue,
            "KH-PV" => (0.65, PET),
            "KH-ST" => (1.05, AMBER),
            "KH-RIDGE" => (1.25, AMBER),
            "KH-FLIGHT" => (1.25, AMBER),
            "KH-STCUT" => (1.2, DARK),
            "KH-VOID" => (1.45, AMBER),
            "KH-ABOVE" => (1.25, PET),
            "KH-BURIED" => (3.1, AMBER),
            "KH-AIR" | "KH-DAY" | "KH-SOUND" | "KH-BDT" => (0.95, PET),
            "KH-WINDOW"
                if matches!(s.subject, Subject::Light | Subject::Sun | Subject::Openings) =>
            {
                (3.1, PET)
            }
            "KH-DOOR" if matches!(s.subject, Subject::Openings | Subject::Shaft) => (3.1, AMBER),
            "KH-PERIM" => (2.1, PET),
            "KH-KEEP" => (if sh.closed { 0.72 } else { 1.75 }, "0.08 0.08 0.08"),
            "KH-DEMO" => (if sh.closed { 1.5 } else { 2.25 }, "0.945 0.716 0.00"),
            "KH-NEW" => (if sh.closed { 0.95 } else { 1.7 }, "0.84 0.055 0.06"),
            "KH-BDT-IN" => (1.75, AMBER),
            "KH-SUN" | "KH-FIN" => (1.45, AMBER),
            "KH-WALL" | "KH-NORTH" => (1.25, DARK),
            "KH-STEP" | "KH-STAIR" => (0.35, SLATE),
            _ => (0.65, SLATE),
        };
        for (p, q) in sh
            .points
            .iter()
            .zip(sh.points.iter().cycle().skip(1))
            .take(sh.points.len() - usize::from(!sh.closed))
        {
            if matches!(sh.layer, "KH-ABOVE" | "KH-STCUT" | "KH-RIDGE") {
                b.content.push_str("q [5 3] 0 d\n");
            }
            line(b, xy(*p), xy(*q), w, col);
            if matches!(sh.layer, "KH-ABOVE" | "KH-STCUT" | "KH-RIDGE") {
                b.content.push_str("Q\n");
            }
        }
    }
    let mut boxes = Vec::<(f32, f32, f32)>::new();
    let mut missed = 0;
    for sh in shapes.iter().filter(|v| !v.label.is_empty()) {
        let (x, y) = xy(sh.anchor);
        let width = b.fonts[1].measure(&sh.label, 8.) + 6.;
        let mut placed = false;
        let vertical = !sh.closed
            && (sh.points[0].x - sh.points[1].x).abs() < (sh.points[0].y - sh.points[1].y).abs();
        let base = if (sh.closed && !matches!(sh.layer, "KH-DEMO" | "KH-NEW" | "KH-KEEP"))
            || sh.layer == "KH-NORTH"
        {
            (0., 0.)
        } else if vertical {
            (-width * 0.5 - 6., 0.)
        } else {
            (0., -11.)
        };
        for (dx, dy) in [
            base,
            (-base.0, -base.1),
            (0., -20.),
            (0., 20.),
            (-width, 10.),
            (width, -10.),
        ] {
            let (u, v) = (x + dx - width * 0.5, y + dy);
            if u < X
                || u + width > R
                || v < 156.
                || v > 480.
                || boxes
                    .iter()
                    .any(|&(a, h, w)| (v - h).abs() < 12. && u < a + w + 1. && a < u + width + 1.)
            {
                continue;
            }
            if dx.abs() > width * 0.6 + 6. || dy.abs() > 15. {
                line(b, (x, y), (x + dx, y + dy), 0.45, SLATE);
            }
            b.rect(u, v - 5.5, width, 11., "1 1 1");
            b.text(
                u + 3.,
                v + 2.8,
                &sh.label,
                8.,
                1,
                if sh.layer == "KH-WINDOW" { PET } else { DARK },
                width,
            );
            boxes.push((u, v, width));
            placed = true;
            break;
        }
        if !placed {
            missed += 1;
        }
    }
    b.y = 487.;
    b.para(&s.legend, SLATE);
    if missed > 0 {
        b.para(
            &format!(
                "{} · {missed}",
                l.t(
                    "Beschriftungen im DXF prüfen",
                    "Verificare annotazioni nel DXF"
                )
            ),
            AMBER,
        );
    }
    for line in &s.info {
        b.para(line, DARK);
    }
    if !s.rows.is_empty() {
        let cols = match s.subject {
            Subject::Light => [76., 82., 136., 106., 117.],
            Subject::Openings => [66., 109., 122., 132., 88.],
            Subject::Voids => [64., 138., 96., 102., 117.],
            Subject::Adjacent => [48., 214., 60., 84., 111.],
            Subject::Shaft => [69., 117., 111., 110., 110.],
            Subject::Collectors => [67., 104., 123., 148., 75.],
            Subject::Parcel => [59., 197., 136., 46., 79.],
            Subject::Dormer => [67., 129., 81., 120., 120.],
            Subject::Air => [73., 169., 86., 88., 101.],
            Subject::Ground => [50., 190., 85., 117., 75.],
            Subject::Pressure => [46., 150., 139., 104., 78.],
            Subject::Phases | Subject::Facade => [76., 88., 150., 100., 103.],
            Subject::Slab => [54., 145., 116., 96., 106.],
            Subject::Sun => [55., 73., 175., 148., 66.],
            Subject::Sound => [61., 45., 175., 142., 94.],
        };
        let head = s.header.each_ref().map(String::as_str);
        b.space(54.);
        b.row(&head, &cols, true);
        for row in &s.rows {
            b.wrapped_row(&head, &cols, &row.each_ref().map(String::as_str), 0.);
        }
    }
}
pub(super) fn append(b: &mut Book, sheets: &[Sheet], l: Lang) {
    for s in sheets {
        draw(b, s, l);
    }
}
