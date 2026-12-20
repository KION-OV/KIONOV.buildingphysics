//! Read-only areas and reductions for a single storey.
use super::*;
use kh::takeoff::Floor;

pub(super) fn volume(ui: &mut Ui, l: Lang, s: &kh::takeoff::volume::Sheet) {
    heading(ui, l.t("Geschossvolumen", "Volume del piano"));
    let value = |q: Option<f64>, u: &str| q.map_or_else(|| "–".into(), |x| n(l, x, 3, u));
    pair(
        ui,
        l.t("Projektion", "Proiezione"),
        value(s.projection_m2, "m²"),
    );
    pair(
        ui,
        if s.exterior {
            l.t("Bruttovolumen", "Volume lordo")
        } else {
            l.t("Modellkontur", "Contorno")
        },
        value(s.calculated_m3, "m³"),
    );
    pair(
        ui,
        l.t("Im Modell", "Nel modello"),
        n(l, s.model_m3, 3, "m³"),
    );
    pair(
        ui,
        l.t("Luftvolumen", "Volume d’aria"),
        n(l, s.net_m3, 3, "m³"),
    );
    pair(
        ui,
        l.t("Decken und Dach", "Solai e tetto"),
        value(s.horizontal_m2, "m²"),
    );
    note(ui, s.status(l), !s.equal || !s.confirmed || s.stepped);
    if s.parts.is_empty() {
        return;
    }
    if !s.per_room {
        text(
            ui,
            l.t(
                "Oben das Höhenprofil, unten die Projektion im selben Maßstab.",
                "In alto il profilo, sotto la proiezione nella stessa scala.",
            ),
        );
    }
    heading(ui, l.t("Teilkörper", "Volumi parziali"));
    for p in &s.parts {
        let id = p
            .room
            .map_or_else(|| p.id.clone(), |i| format!("{} · R{i}", p.id));
        pair(ui, &id, n(l, p.volume_m3, 3, "m³"));
        let dim = |a: f64, b: f64| {
            if (a - b).abs() < 0.0001 {
                n(l, a, 3, "m")
            } else {
                format!("{} / {}", l.num(a, 3), n(l, b, 3, "m"))
            }
        };
        text(
            ui,
            &format!(
                "{} {}   ·   {} {}",
                l.t("Breite", "Base"),
                n(l, p.strip.width(), 3, "m"),
                l.t("Tiefe", "Profondità"),
                dim(p.strip.height(0), p.strip.height(1))
            ),
        );
        text(
            ui,
            &format!(
                "{} {}",
                l.t("Höhe", "Altezza"),
                dim(p.height_m[0], p.height_m[1])
            ),
        );
    }
    if !s.decks.is_empty() {
        heading(ui, l.t("Projektion und Neigung", "Proiezione e pendenza"));
        for d in &s.decks {
            let tag = d
                .room
                .map_or_else(|| d.id.clone(), |i| format!("{} · R{i}", d.id));
            pair(ui, &tag, value(d.calculated_m2, "m²"));
            text(
                ui,
                &format!(
                    "{}  /  cos ({}°)",
                    value(d.projection_m2, "m²"),
                    l.num(d.slope_deg, 2)
                ),
            );
            if !d.equal {
                note(
                    ui,
                    &format!(
                        "{} {}",
                        l.t("Im Modell", "Nel modello"),
                        n(l, d.model_m2, 3, "m²")
                    ),
                    true,
                );
            }
        }
    }
    if !s.rooms.is_empty() {
        heading(ui, l.t("Luftvolumen nach Raum", "Volume d’aria per locale"));
        for r in &s.rooms {
            let name = if r.enclosed {
                format!("R{} · {}", r.room, l.t("ausgenommen", "escluso"))
            } else {
                format!("R{}", r.room)
            };
            pair(ui, &name, n(l, r.volume_m3, 3, "m³"));
        }
        for g in &s.gaps {
            pair(ui, &g.id, format!("+{}", n(l, g.addition_m3, 3, "m³")));
        }
    }
}

pub(super) fn walls(
    ui: &mut Ui,
    l: Lang,
    page: &kh::takeoff::envelope::Page,
    summary: &kh::takeoff::envelope::Summary,
) {
    heading(ui, l.t("Geschossbilanz", "Bilancio del piano"));
    pair(
        ui,
        l.t("Wände brutto", "Pareti lorde"),
        n(l, summary.wall_m2, 3, "m²"),
    );
    pair(
        ui,
        l.t("Öffnungen", "Aperture"),
        n(l, summary.openings_m2, 3, "m²"),
    );
    pair(
        ui,
        l.t("Wände opak", "Pareti opache"),
        n(l, summary.opaque_m2, 3, "m²"),
    );
    pair(
        ui,
        l.t("Decken und Dach", "Solai e tetto"),
        n(l, summary.horizontal_m2, 3, "m²"),
    );
    pair(
        ui,
        l.t("Hüllfläche", "Involucro"),
        n(l, summary.envelope_m2, 3, "m²"),
    );
    if !summary.equal || !summary.projections_equal {
        note(
            ui,
            l.t(
                "Flächen und Projektionen prüfen.",
                "Verificare superfici e proiezioni.",
            ),
            true,
        );
    }
    text(
        ui,
        l.t(
            "Fenster und Türen sind in der Bruttofläche enthalten.",
            "Finestre e porte sono comprese nella superficie lorda.",
        ),
    );
    heading(ui, l.t("Wände auf diesem Blatt", "Pareti in tavola"));
    for w in &page.items {
        let label = if w.key == w.id {
            w.id.clone()
        } else {
            format!("{} · {}", w.id, w.key)
        };
        pair(ui, &label, n(l, w.gross_m2, 3, "m²"));
        text(
            ui,
            &format!(
                "{} {}   ·   {} {}",
                l.t("Öffnungen", "Aperture"),
                n(l, w.openings_m2, 3, "m²"),
                l.t("Opak", "Opaca"),
                n(l, w.opaque_m2, 3, "m²")
            ),
        );
        if !w.openings.is_empty() {
            text(ui, &w.openings.join(" · "));
        }
        if !w.checked {
            note(ui, l.t("Umriss prüfen", "Verificare il contorno"), true);
        }
        ui.add_space(6.);
    }
}

pub(super) fn panel(ui: &mut Ui, l: Lang, s: &Floor) {
    heading(ui, l.t("Flächenansatz", "Calcolo superfici"));
    text(ui, s.source(l));
    pair(
        ui,
        if s.exterior {
            l.t("Brutto", "Lorda")
        } else {
            l.t("Kontur", "Contorno")
        },
        n(l, s.model_m2, 3, "m²"),
    );
    pair(ui, l.t("Netto", "Netta"), n(l, s.net_m2, 3, "m²"));
    pair(
        ui,
        if s.exterior {
            l.t("Bruttovolumen", "Volume lordo")
        } else {
            l.t("Konturvolumen", "Volume del contorno")
        },
        n(l, s.model_m3, 3, "m³"),
    );
    pair(
        ui,
        l.t("Nettovolumen", "Volume netto"),
        n(l, s.net_m3, 3, "m³"),
    );
    ui.add_space(6.);
    heading(ui, l.t("Teilflächen", "Aree parziali"));
    for p in &s.pieces {
        let t = p.strip;
        let h = if (t.height(0) - t.height(1)).abs() < 1e-6 {
            l.num(t.height(0), 3)
        } else {
            format!(
                "({} + {}) / 2",
                l.num(t.height(0), 3),
                l.num(t.height(1), 3)
            )
        };
        pair(ui, &p.id, n(l, p.m2, 3, "m²"));
        text(ui, &format!("{} × {} m²", l.num(t.width(), 3), h));
    }
    if !s.deductions.is_empty() {
        if let Some(q) = s.projection_m2 {
            pair(ui, l.t("Vor Abzügen", "Prima dei tagli"), n(l, q, 3, "m²"));
        }
        for r in &s.deductions {
            pair(
                ui,
                &format!("{} · {}", r.id, r.reason.label(l)),
                n(l, -r.m2, 3, "m²"),
            );
        }
    }
    if let Some(t) = s.calculated_m2 {
        pair(ui, l.t("Rechensumme", "Somma calcolata"), n(l, t, 3, "m²"));
        pair(
            ui,
            l.t("Differenz", "Differenza"),
            n(
                l,
                if (t - s.model_m2).abs() < 0.0005 {
                    0.
                } else {
                    t - s.model_m2
                },
                3,
                "m²",
            ),
        );
    }
    text(ui, s.status(l));
}
