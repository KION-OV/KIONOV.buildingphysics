//! Keep all annual notices and the complete results reachable on short screens.
use super::*;
use crate::study::Study;

pub(super) fn page(
    ui: &mut Ui,
    mut area: Rect,
    s: &mut State,
    study: &Study,
    a: &kh::ResultSet,
    l: Lang,
    rows: usize,
    draw: impl FnOnce(&mut Ui, Rect),
) {
    // At regular height the metrics scroll under a stationary header.
    // Where the notices would crowd out the table, scroll the whole list.
    if area.height() >= 450. {
        if !links(ui, &mut area, s, study, a, l) {
            draw(ui, area);
        }
        return;
    }
    let mut body = sub(ui, area, "kh-137-short-year");
    ScrollArea::vertical()
        .id_salt(("kh-137-year-list", study.selected, &a.model_sha256))
        .auto_shrink([false, false])
        .show(&mut body, |ui| {
            let from = ui.cursor().min;
            let height = 50. + rows as f32 * 39.;
            let mut r = boxat(from.x, from.y, ui.available_width(), height + 420.);
            if !links(ui, &mut r, s, study, a, l) {
                r.max.y = r.min.y + height;
                draw(ui, r);
                ui.set_min_height(r.max.y - from.y);
            }
        });
}

fn links(
    ui: &mut Ui,
    area: &mut Rect,
    s: &mut State,
    study: &Study,
    a: &kh::ResultSet,
    l: Lang,
) -> bool {
    let mut r = *area;
    if r.height() >= 95. {
        let mut site = sub(ui, boxat(r.left(), r.top(), r.width(), 34.), "kh-site-link");
        let title = a.weather.as_ref().map(|w| w.summary(l));
        if row(
            &mut site,
            "kh-137-weather-site",
            "globe",
            title.as_deref().unwrap_or_else(|| {
                l.t(
                    "Klimastation wählen · Vorlagenwerte aktiv",
                    "Scegli stazione · dati del modello attivi",
                )
            }),
        ) {
            s.page = 5;
            ui.ctx().request_repaint();
            return true;
        }
        r.min.y += 39.;
    }
    if s.rules.current(study).annual(ui, &mut r, l, a) {
        s.page = 10;
        ui.ctx().request_repaint();
        return true;
    }
    if let Some(gap) = a.review.production.as_ref().and_then(|b| b.cooling_gap()) {
        let mut u = sub(ui, r, "kh-cooling-alert");
        if row(&mut u, "kh-137-cooling-gap", "CircleAlert", &gap.label(l)) {
            s.production.show_gap(&gap);
            s.page = 31;
            ui.ctx().request_repaint();
            return true;
        }
        r.min.y = u.min_rect().bottom() + 6.;
    }
    if let Some(score) = a.review.icc_summary(l) {
        let mut u = sub(ui, r, "kh-icc-alert");
        if row(&mut u, "kh-137-icc", "Layers", &score) {
            s.claims.show_score(study);
            s.page = 34;
            ui.ctx().request_repaint();
            return true;
        }
        r.min.y = u.min_rect().bottom() + 6.;
    }
    if let Some(notice) = a.review.solar.as_ref().and_then(|b| b.program_note(l)) {
        let mut u = sub(ui, r, "kh-pv-alert");
        note(&mut u, &notice, true);
        if row(
            &mut u,
            "kh-pv-difference",
            "CircleAlert",
            l.t("PV-Leistung prüfen", "Verifica potenza FV"),
        ) {
            s.solar.show_balance(study);
            s.page = 30;
            ui.ctx().request_repaint();
            return true;
        }
        r.min.y = u.min_rect().bottom() + 6.;
    }
    *area = r;
    false
}
