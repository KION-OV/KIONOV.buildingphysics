//! Detached import review. Keep the two recalculations and cache distinct.
use super::*;
use companion::{matching::State, returned::Review};

pub(super) fn summary(ui: &mut Ui, l: Lang, r: &Review) {
    heading(ui, r.status(l));
    text(ui, &r.project);
    note(
        ui,
        &r.summary(l),
        !r.within_tolerance || !r.stored_within_tolerance,
    );
    let warning = r.warnings(l);
    if !warning.is_empty() {
        note(ui, &warning, true)
    }
    text(ui, r.scope(l));
}

#[derive(Default)]
pub(super) struct Detail {
    fields: bool,
    all: bool,
}
impl Detail {
    pub fn reset(&mut self, r: &Review) {
        self.fields =
            r.inputs.different > 0 && r.metrics.different + r.cached_metrics.different == 0;
        self.all = r.inputs.different + r.metrics.different + r.cached_metrics.different == 0;
    }
    pub fn show(&mut self, ui: &mut Ui, l: Lang, r: &Review, sel: &mut Selection) {
        if !r.fields.is_empty()
            && ui
                .checkbox(
                    &mut self.fields,
                    l.t("Eingabeabweichungen anzeigen", "Mostra differenze nei dati"),
                )
                .changed()
        {
            *sel = Selection::default();
        }
        let title = if self.fields {
            l.t(
                "Auch Zahlen innerhalb der Toleranz anzeigen",
                "Mostra anche i numeri entro la tolleranza",
            )
        } else {
            l.t("Alle Kennwerte anzeigen", "Mostra tutti i risultati")
        };
        if ui.checkbox(&mut self.all, title).changed() {
            *sel = Selection::default()
        }
        sel.search_hint(
            ui,
            ui.make_persistent_id("import-search"),
            if self.fields {
                l.t("Quelle oder Zelladresse suchen", "Cerca origine o cella")
            } else {
                l.t(
                    "Kennwert oder Zelladresse suchen",
                    "Cerca risultato o cella",
                )
            },
        );
        let query = sel.filter.trim().to_lowercase();
        let wanted = |s: &str| query.is_empty() || s.to_lowercase().contains(&query);
        if self.fields {
            let list = r
                .priorities()
                .chain(
                    r.fields
                        .iter()
                        .filter(|v| self.all && v.state == State::WithinTolerance),
                )
                .filter(|v| {
                    wanted(&v.xlsm)
                        || v.xlsx.as_deref().is_some_and(wanted)
                        || wanted(v.provider(l))
                })
                .collect::<Vec<_>>();
            if list.is_empty() {
                text(
                    ui,
                    l.t("Keine passenden Eingaben", "Nessun dato corrispondente"),
                );
                return;
            }
            let start = sel.first(ui, l, list.len());
            for v in list.into_iter().skip(start).take(PAGE_SIZE) {
                let [a, b] = v.values(l);
                text(ui, &format!("{}   ·   {}", v.xlsm, v.state.label(l)));
                text(
                    ui,
                    &format!(
                        "{}   {a}    →    {}   {b}",
                        l.t("XLSX ergänzt", "XLSX integrato"),
                        l.t("Import", "Importazione")
                    ),
                );
                let from = v
                    .xlsx
                    .as_deref()
                    .map(|s| format!("   ·   {s}"))
                    .unwrap_or_default();
                text(
                    ui,
                    &format!("{}   ·   {}{from}", l.t("Quelle", "Origine"), v.provider(l)),
                );
                ui.add_space(6.);
            }
            return;
        }
        let mut list = r
            .results
            .iter()
            .filter(|v| {
                (self.all || v.attention())
                    && (wanted(v.reading.label(l)) || wanted(&v.reading.xlsm))
            })
            .collect::<Vec<_>>();
        list.sort_by_key(|v| {
            (
                !v.attention(),
                match v.reading.id.as_str() {
                    "pv_verification" => 0,
                    "global_cost" => 1,
                    "primary" => 2,
                    _ => 3,
                },
            )
        });
        if list.is_empty() {
            text(
                ui,
                l.t(
                    "Keine passenden Kennwerte",
                    "Nessun risultato corrispondente",
                ),
            );
            return;
        }
        let start = sel.first(ui, l, list.len());
        for v in list.into_iter().skip(start).take(PAGE_SIZE) {
            let read = &v.reading;
            let [a, b] = v.values(l);
            text(
                ui,
                &format!(
                    "{}   ·   {}   ·   {}",
                    read.label(l),
                    read.xlsm,
                    v.state.label(l)
                ),
            );
            text(
                ui,
                &format!(
                    "{}   {a}    →    {}   {b}   {}",
                    l.t("XLSX ergänzt", "XLSX integrato"),
                    l.t("Import", "Importazione"),
                    read.unit
                ),
            );
            if v.cache == State::Different {
                let [calc, stored] = v.cache_values(l);
                note(
                    ui,
                    &format!(
                        "{}   {calc}   ·   {}   {stored}",
                        l.t("Neu berechnet", "Ricalcolato"),
                        l.t("Gespeichert", "Salvato")
                    ),
                    true,
                );
            }
            ui.add_space(6.);
        }
    }
}
