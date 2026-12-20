//! Gross-volume strips and the horizontal envelope use the same floor datum.
use super::*;
use crate::klimahaus::takeoff::volume::Sheet;

pub(super) fn page(b: &mut Book, s: &Sheet, l: Lang) {
    b.page(&format!("{}   {}", s.code, s.title(l)));
    b.mark_drawing(&s.code);
    let name = if s.per_room {
        l.t("Höhen je Raum", "Altezze per locale")
    } else {
        l.t("Höhenprofil und Projektion", "Profilo e proiezione")
    };
    b.para(
        &format!(
            "1 : {:.0}    /    {}    /    {}",
            s.scale,
            name,
            l.t("Maße in m", "Quote in m")
        ),
        PET,
    );
    takeoff::diagram(
        b,
        &s.shapes,
        s.scale,
        s.parts.iter().map(|p| {
            (
                p.id.as_str(),
                p.strip,
                format!("{} m³", l.num(p.volume_m3, 2)),
            )
        }),
        l,
    );
    let num = |n: Option<f64>| n.map(|x| l.num(x, 3)).unwrap_or_else(|| "–".into());
    b.para(
        &format!(
            "{}    {} m³     /     {}    {} m³     /     {}    {} m³",
            if s.exterior {
                l.t("Brutto", "Lordo")
            } else {
                l.t("Kontur", "Contorno")
            },
            num(s.calculated_m3),
            l.t("Modell", "Modello"),
            l.num(s.model_m3, 3),
            l.t("Netto", "Netto"),
            l.num(s.net_m3, 3)
        ),
        DARK,
    );
    b.para(
        s.status(l),
        if s.equal && s.confirmed && !s.stepped {
            PET
        } else {
            AMBER
        },
    );
    if !s.parts.is_empty() {
        let labels = [
            l.t("Teil", "Parte"),
            l.t("Breite", "Base"),
            l.t("Tiefe 1", "Prof. 1"),
            l.t("Tiefe 2", "Prof. 2"),
            l.t("Höhe 1", "Alt. 1"),
            l.t("Höhe 2", "Alt. 2"),
            "m²",
            "m³",
        ];
        let col = [76., 60., 63., 63., 61., 61., 62., 71.];
        b.space(60.);
        b.row(&labels, &col, true);
        for p in &s.parts {
            let id = p
                .room
                .map_or_else(|| p.id.clone(), |i| format!("{} · R{i}", p.id));
            b.wrapped_row(
                &labels,
                &col,
                &[
                    &id,
                    &l.num(p.strip.width(), 3),
                    &l.num(p.strip.height(0), 3),
                    &l.num(p.strip.height(1), 3),
                    &l.num(p.height_m[0], 3),
                    &l.num(p.height_m[1], 3),
                    &l.num(p.projection_m2, 3),
                    &l.num(p.volume_m3, 3),
                ],
                0.,
            );
        }
        b.para(l.t("V = Breite × (A1 + 4 × Am + A2) / 6. Querschnitt A = Tiefe × Höhe, in der Mitte aus beiden Mittelmaßen.",
            "V = base × (A1 + 4 × Am + A2) / 6. Sezione A = profondità × altezza, al centro con le due misure medie."),SLATE);
    }
    for g in &s.gaps {
        b.para(
            &format!(
                "{}    {}    {} m² × {} m = +{} m³",
                l.t("Luftraum im Netto", "Vuoto nel netto"),
                g.id,
                l.num(g.projection_m2, 3),
                l.num(g.gap_m, 3),
                l.num(g.addition_m3, 3)
            ),
            DARK,
        );
    }
    for r in s.rooms.iter().filter(|r| r.enclosed) {
        b.para(
            &format!(
                "R{}    {} m³    {}",
                r.room,
                l.num(r.volume_m3, 3),
                l.t(
                    "Im Bruttovolumen enthalten, vom Luftvolumen ausgenommen.",
                    "Incluso nel volume lordo, escluso dal volume d’aria."
                )
            ),
            SLATE,
        );
    }

    let notes: Vec<_> = s.shapes.iter().filter(|q| q.layer == "KH-CHAIN").collect();
    if notes.iter().any(|q| q.label.is_empty()) {
        dimensions::notes(b, l, &notes);
    }
    if s.decks.is_empty() {
        return;
    }
    let labels = [
        l.t("Bauteil", "Elemento"),
        l.t("Raum", "Locale"),
        l.t("Projektion m²", "Proiezione m²"),
        l.t("Neigung", "Pendenza"),
        l.t("Fläche m²", "Area m²"),
        l.t("Modell m²", "Modello m²"),
    ];
    let col = [92., 60., 105., 75., 92., 93.];
    b.space(84.);
    b.para(
        &format!(
            "{}   {}    /    {} m²",
            s.code,
            l.t("Decken und Dach", "Solai e tetto"),
            num(s.horizontal_m2)
        ),
        if s.decks_equal { PET } else { AMBER },
    );
    b.para(l.t("Fläche = Projektion / cos (Neigung). Die Dachfläche enthält auch Abschnitte mit geringer Raumhöhe.",
    "Area = proiezione / cos (pendenza). Il tetto comprende anche le zone con altezza utile ridotta."),SLATE);
    b.row(&labels, &col, true);
    for d in &s.decks {
        let room = d.room.map_or_else(|| "–".into(), |r| format!("R{r}"));
        let id = if d.equal {
            d.id.clone()
        } else {
            format!("! {}", d.id)
        };
        b.wrapped_row(
            &labels,
            &col,
            &[
                &id,
                &room,
                &num(d.projection_m2),
                &format!("{}°", l.num(d.slope_deg, 2)),
                &num(d.calculated_m2),
                &l.num(d.model_m2, 3),
            ],
            0.,
        );
    }
}
