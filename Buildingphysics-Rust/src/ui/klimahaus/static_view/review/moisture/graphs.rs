use super::*;
use data::Year;
use egui::{Sense, pos2, vec2};

#[derive(Default)]
pub(super) struct Selection {
    depth: bool,
    path: Option<usize>,
    month: Option<usize>,
}
impl Selection {
    pub(super) fn show(&mut self, ui: &mut Ui, l: Lang, v: &Entry) {
        let Some((worst, _)) = v.years.iter().enumerate().max_by(|(_, a), (_, b)| {
            a.remaining
                .total_cmp(&b.remaining)
                .then(a.peak.total_cmp(&b.peak))
        }) else {
            text(ui, scope(v, l));
            return;
        };
        let idx = self.path.get_or_insert(worst);
        *idx = (*idx).min(v.years.len() - 1);
        if v.years.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                for (i, p) in v.years.iter().enumerate() {
                    let name = format!(
                        "{} {} · {} %",
                        l.t("Pfad", "Percorso"),
                        i + 1,
                        l.num(100. * p.section.fraction, 1)
                    );
                    if ui.selectable_value(idx, i, name).changed() {
                        self.month = None;
                    }
                }
            });
        }
        let y = &v.years[*idx];
        let name = if y.within(v.limit) {
            l.t("Trocknet aus", "Asciutto a fine ciclo")
        } else if !y.dry() {
            l.t("Rücktrocknung fehlt", "Asciugatura incompleta")
        } else {
            l.t("Menge zu hoch", "Quantità eccessiva")
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(name)
                    .color(if y.within(v.limit) { PET } else { WARN })
                    .font(bold(14.)),
            );
            text(
                ui,
                &format!(
                    "{} {} · {} {} · {} < {} g/m²",
                    l.t("Max.", "Max."),
                    l.num(y.peak, 2),
                    l.t("Rest", "Residuo"),
                    l.num(y.remaining, 2),
                    l.t("Grenze", "Limite"),
                    l.num(v.limit, 2)
                ),
            );
        });
        let index = self.month.get_or_insert_with(|| {
            y.months
                .iter()
                .position(|m| m.month == y.peak_month)
                .unwrap_or_default()
        });
        *index = (*index).min(y.months.len() - 1);
        bars(ui, l, y, *idx, index);
        let m = &y.months[*index];
        let c = &m.boundary;
        ui.horizontal_wrapped(|ui| {
            tag(ui, &format!("{} {:02}", l.t("Monat", "Mese"), m.month));
            text(
                ui,
                &format!(
                    "{} {}   ·   {} {}   ·   {} {} g/m²",
                    l.t("Anfall", "Condensa"),
                    l.num(m.condensed, 2),
                    l.t("Verdunstung", "Evaporazione"),
                    l.num(m.evaporated, 2),
                    l.t("Vorrat", "Accumulo"),
                    l.num(m.total, 2)
                ),
            );
        });

        text(
            ui,
            &format!(
                "{}  {} °C  ·  {} %      {}  {} °C  ·  {} %",
                l.t("Außen", "Esterno"),
                l.num(c.te, 1),
                l.num(c.rh_e, 1),
                l.t("Innen", "Interno"),
                l.num(c.ti, 1),
                l.num(c.rh_i, 1)
            ),
        );
        for (i, &w) in m.stores.iter().enumerate().filter(|(_, w)| **w > 1e-8) {
            let p = &y.section.nodes[i];
            let name = y.section.plane(i, l);
            text(
                ui,
                &format!("{} mm · {} · {} g/m²", l.num(p.mm, 1), name, l.num(w, 2)),
            );
        }
        heading(ui, crate::ui::glaser::label(l));
        crate::ui::glaser::pressure(ui, l, &y.section, m, &mut self.depth);
        egui::CollapsingHeader::new(l.t(
            "Schichten von außen nach innen",
            "Strati dall’esterno all’interno",
        ))
        .show(ui, |ui| {
            for (i, q) in y.section.layers.iter().enumerate() {
                text(
                    ui,
                    &format!(
                        "{} · {} · {} mm · μ {} · λ {} W/(m K)",
                        i + 1,
                        q.name,
                        l.num(q.mm, 1),
                        l.num(q.mu, 1),
                        l.num(q.lambda, 4)
                    ),
                );
            }
        });
    }
}
fn bars(ui: &mut Ui, l: Lang, y: &Year, path: usize, index: &mut usize) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 106.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 7, PAPER);
    let dx = r.width() / 12.;
    let bottom = r.bottom() - 21.;
    for (i, m) in y.months.iter().enumerate() {
        let x = r.left() + dx * i as f32;
        let rec = boxat(x, r.top(), dx, r.height());
        let res = hit(
            ui,
            rec,
            ("moisture-month", path, i),
            &format!(
                "{} {:02} · {} g/m²",
                l.t("Monat", "Mese"),
                m.month,
                l.num(m.total, 3)
            ),
        );
        if res.clicked() {
            *index = i;
        }
        let active = *index == i;
        if active || res.hovered() {
            p.rect_filled(rec.shrink(1.), 6, MINT);
        }
        let h = (59. * m.total / y.peak.max(0.001)) as f32;
        let color = if active {
            PET
        } else if i == 11 && !y.dry() {
            WARM
        } else {
            CYAN
        };
        p.rect_filled(
            boxat(x + dx * 0.2, bottom - h, dx * 0.6, h.max(1.)),
            2,
            color,
        );
        middle(
            p,
            pos2(x + dx / 2., bottom + 10.),
            format!("{:02}", m.month),
            if active { bold(12.) } else { font(12.) },
            DIM,
        );
        if m.total > 1e-8 || active {
            middle(
                p,
                pos2(x + dx / 2., bottom - h - 10.),
                l.num(m.total, if dx > 64. { 2 } else { 1 }),
                bold(11.),
                INK,
            );
        }
    }
}
