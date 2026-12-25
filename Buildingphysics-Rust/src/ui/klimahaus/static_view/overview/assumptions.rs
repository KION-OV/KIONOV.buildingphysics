//! Daily schedules are separate from the normative building profile.
use super::*;
use methods::assumptions::{self, Assumptions, Line};

pub(super) fn differences(ui: &mut Ui, l: Lang, s: &Study, r: &kh::ResultSet) {
    let a = Assumptions::read(s.case(), r);
    if let Some(msg) = a.bridge_note(l) {
        note(ui, &msg, false);
    }
    if a.people_differ() || a.has_extra() || !a.paused.is_empty() {
        let people = Line::number(l, a.people);
        let peak = Line::number(l, a.peak());
        let advice = if a.people_differ() {
            match l {
                Lang::De => format!(
                    "Die Statik setzt {people} Personen an. Im Stundenprofil sind es gleichzeitig bis zu {peak}."
                ),
                Lang::It => format!(
                    "Il calcolo statico indica {people} persone. Nel profilo orario sono presenti fino a {peak} persone contemporaneamente."
                ),
            }
        } else {
            l.t(
                "Die Nutzungsprofile unterscheiden sich.",
                "I profili d’uso differiscono.",
            )
            .to_owned()
        };
        note(
            ui,
            &format!(
                "{} {}",
                advice,
                l.t(
                    "Unter „Ansätze“ die Nutzung und Lüftung vergleichen.",
                    "Confrontare uso e ventilazione in «Ipotesi»."
                )
            ),
            false,
        );
    }
}
pub(super) fn info(ui: &mut Ui, l: Lang) {
    text(ui, assumptions::explanation(l));
    text(ui, assumptions::ventilation_note(l));
    text(
        ui,
        l.t(
            "Im Ordner der Berechnung stehen die Werte je Raum in Methodenzonen.csv.",
            "La cartella del calcolo contiene i valori di ogni zona in Methodenzonen.csv.",
        ),
    );
}

pub(super) fn render(ui: &mut Ui, mut r: Rect, s: &Study, l: Lang, data: &CaseResult) {
    let Some(result) = data.result.as_ref() else {
        empty(
            ui,
            r,
            "CircleAlert",
            l.t("Statik prüfen", "Verificare il calcolo statico"),
            l.t("Die Eingaben fehlen.", "Dati mancanti."),
        );
        return;
    };
    let a = Assumptions::read(s.case(), result);
    let year = methods::hourly(s, s.selected).is_some();
    let name = assumptions::use_name(a.use_code, l);
    let compact = r.width() < 605.;
    // The outer work area on a short screen can be taller than its visible
    // window. Leave room for the first figures above the fold.
    let short = ui.clip_rect().height() < 395.;
    let run = if year {
        l.t("Jahreslauf", "Anno intero")
    } else {
        l.t("Eingaben", "Dati iniziali")
    };
    if short {
        let detail = format!(
            "{} · {}/{} {} · {name}",
            run,
            a.zones,
            a.total,
            l.t("geregelte Zonen", "zone regolate"),
        );
        let rect = boxat(r.left() + 6., r.top(), r.width() - 12., 25.);
        let hint = ui.allocate_rect(rect, egui::Sense::hover());
        fit(ui.painter(), rect, &detail, bold(13.), INK);
        hint.on_hover_text(detail);
        r.min.y += 29.;
    } else {
        summary(
            ui,
            &mut r,
            &[
                (l.t("Nutzung Statik", "Uso statico"), name.to_owned()),
                (
                    l.t("Geregelte Zonen", "Zone regolate"),
                    format!("{} / {}", a.zones, a.total),
                ),
                (l.t("Stundenrechnung", "Calcolo orario"), run.to_owned()),
            ],
        );
    }
    let warn = a.people_differ() || a.peak().is_none() || !a.paused.is_empty();
    let status = if a.peak().is_none() {
        l.t(
            "Keine gültigen Profile geregelter Zonen.",
            "Nessun profilo valido per le zone regolate.",
        )
        .to_string()
    } else if let Some(msg) = a.pause_note(l) {
        msg
    } else if a.people_differ() {
        l.t(
            "F13 und die größte gleichzeitige Belegung weichen ab.",
            "F13 e il massimo di presenze simultanee differiscono.",
        )
        .to_owned()
    } else {
        l.t(
            "Die Stundenwerte zeigen den wiederkehrenden Tagesablauf.",
            "Il profilo orario corrisponde alla giornata tipo.",
        )
        .to_owned()
    };
    if warn || !short {
        let rect = boxat(r.left() + 6., r.top(), r.width() - 12., 31.);
        let hint = ui.allocate_rect(rect, egui::Sense::hover());
        fit(
            ui.painter(),
            rect,
            &status,
            bold(13.),
            if warn { WARN } else { DIM },
        );
        hint.on_hover_text(status);
        r.min.y += 38.;
    }
    if let Some(note) = a.season_note(l) {
        let rect = boxat(r.left() + 6., r.top(), r.width() - 12., 27.);
        let hint = ui.allocate_rect(rect, egui::Sense::hover());
        fit(ui.painter(), rect, &note, bold(13.), PET);
        hint.on_hover_text(note);
        r.min.y += 31.;
    }
    let rows = a.lines(l).map(|row| {
        let mut v = vec![row.label.to_owned(), row.unit.to_owned()];
        if !compact {
            v.push(row.source.to_owned());
        }
        v.extend([Line::number(l, row.value), Line::number(l, row.hourly)]);
        v
    });
    let mut cols = vec![
        (l.t("Größe", "Grandezza"), if compact { 0.42 } else { 0.32 }),
        (l.t("Einheit", "Unità"), 0.14),
    ];
    if !compact {
        cols.push((l.t("Quelle", "Fonte"), 0.16));
    }
    let frac = if compact { 0.22 } else { 0.19 };
    cols.extend([
        (l.t("Statik", "Statico"), frac),
        (l.t("Stundenmodell", "Modello orario"), frac),
    ]);
    let periods = a.periods();
    if r.height() >= 534. && !periods.is_empty() {
        let top = boxat(r.left(), r.top(), r.width(), 396.);
        let _ = table(ui, top, "kh-method-assumptions", &cols, &rows, None);
        r.min.y += 410.;
        let times = periods
            .iter()
            .map(|p| {
                vec![
                    p.clock(),
                    l.num(p.people, 2),
                    l.num(p.gains, 2),
                    l.num(p.upper, 2),
                ]
            })
            .collect::<Vec<_>>();
        let names = [
            (l.t("Uhrzeit", "Orario"), 0.19),
            (l.t("Personen", "Persone"), 0.19),
            (l.t("Interne Gewinne W", "Apporti interni W"), 0.31),
            (l.t("Lüftung max. W/K", "Ventilazione max. W/K"), 0.31),
        ];
        let _ = table(ui, r, "kh-method-hours", &names, &times, None);
    } else {
        let _ = table(ui, r, "kh-method-assumptions", &cols, &rows, None);
    }
}
