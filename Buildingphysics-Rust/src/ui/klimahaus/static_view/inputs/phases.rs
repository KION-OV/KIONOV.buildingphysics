//! Explicit comparison selection. The frozen digest and the result are
//! bound to the same draft as the other envelope input controls.
use super::*;
use crate::klimahaus::phase::{self, Choice, Selection};
#[derive(Default)]
pub(super) struct Panel {
    all: bool,
    rows: Option<(String, Vec<Choice>)>,
    error: String,
}
impl Panel {
    pub fn draw(&mut self, ui: &mut Ui, l: Lang, s: &Study, cfg: &mut Settings) {
        let p = &s.project;
        let c = s.case();
        let other = p
            .cases
            .iter()
            .filter(|v| v.name != c.name)
            .collect::<Vec<_>>();
        let has_plan = phase::available(p, c, cfg);
        heading(ui, l.t("Rot-Gelb-Plan", "Tavola comparativa"));
        if other.is_empty() && !has_plan && cfg.phase.is_none() {
            text(
                ui,
                l.t(
                    "Eine zweite Variante oder den gesicherten Bestand aus KIONOV.plan hinzufügen.",
                    "Aggiungere un’altra variante o lo stato di fatto salvato in KIONOV.plan.",
                ),
            );
            return;
        }
        let title = cfg
            .phase
            .as_ref()
            .map(|q| q.title(l))
            .unwrap_or_else(|| l.t("Kein Bauphasenvergleich", "Nessun confronto").into());
        let current = cfg.phase.as_ref().map(|q| q.variant.clone());
        let mut selected = current.clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(l.t("Bestand", "Stato di fatto"));
            ComboBox::from_id_salt("kh-phase-origin")
                .selected_text(title)
                .width(ui.available_width().min(330.).max(156.))
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut selected,
                        None,
                        l.t("Kein Bauphasenvergleich", "Nessun confronto"),
                    );
                    if has_plan {
                        ui.selectable_value(
                            &mut selected,
                            Some(None),
                            l.t("Bestand aus KIONOV.plan", "Stato di fatto da KIONOV.plan"),
                        );
                    }
                    for v in other {
                        ui.selectable_value(
                            &mut selected,
                            Some(Some(v.name.clone())),
                            format!("Variante {}", v.name),
                        );
                    }
                });
        });
        if current != selected {
            cfg.phase = selected.map(|variant| Selection {
                variant,
                ..Default::default()
            });
            self.rows = None;
            self.error.clear();
        }
        let Some(mut selection) = cfg.phase.take() else {
            return;
        };
        if selection.sha256.is_empty() {
            match selection.bind(p, c, cfg) {
                Ok(()) => self.error.clear(),
                Err(e) => self.error = e.to_string(),
            }
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        if !selection.valid(p, c, cfg) {
            note(ui,l.t("Der gespeicherte Bestand fehlt oder wurde geändert. Beim erneuten Einlesen werden bisherige Zuordnungen zurückgesetzt.","Stato di fatto assente o modificato. La rilettura azzera le associazioni esistenti."),true);
            if row(
                ui,
                "kh-phase-update",
                "RotateCcw",
                l.t("Bestand neu einlesen", "Rileggi lo stato di fatto"),
            ) {
                self.rows = None;
                self.error.clear();
                selection = Selection {
                    variant: selection.variant,
                    ..Default::default()
                };
            }
        } else {
            text(
                ui,
                &format!(
                    "{} → {} {} · {}",
                    selection.title(l),
                    l.t("Entwurf", "Progetto"),
                    c.name,
                    &selection.sha256[..12]
                ),
            );
            text(ui,l.t("Bestand in Schwarz, Abbruch in Gelb und Neubau in Rot. Bei geändertem Aufbau klären, was tatsächlich ersetzt wird.","Esistente in nero, demolizione in giallo, nuovo in rosso. Se cambia la stratigrafia precisare cosa sostituire."));
            if !self.rows.as_ref().is_some_and(|r| r.0 == selection.sha256) {
                match selection.selections(p, c, cfg) {
                    Ok(list) => {
                        self.rows = Some((selection.sha256.clone(), list));
                        self.error.clear();
                    }
                    Err(e) => {
                        self.rows = None;
                        self.error = e.to_string();
                    }
                }
            }
            if let Some((_, rows)) = &self.rows {
                let visible = |v: &Choice| {
                    v.changed
                        || selection.retain.contains(&v.key)
                        || selection.replace.contains(&v.key)
                };
                let mut ordered = rows
                    .iter()
                    .filter(|q| self.all || visible(q))
                    .collect::<Vec<_>>();
                ordered.sort_by_key(|v| (!v.changed, v.floor, &v.key));
                ui.checkbox(
                    &mut self.all,
                    l.t(
                        "Auch unveränderte Bauteile anzeigen",
                        "Mostra anche gli elementi invariati",
                    ),
                );
                for v in ordered {
                    ui.push_id(("kh-phase", v.floor, &v.key), |ui| {
                        let mut rule = if selection.replace.contains(&v.key) {
                            2
                        } else if selection.retain.contains(&v.key) {
                            1
                        } else {
                            0
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(&v.key);
                            if v.changed {
                                ui.label(format!("{} → {}", v.old, v.new));
                            }
                            ui.selectable_value(&mut rule, 0, l.t("Geometrie", "Geometria"));
                            ui.selectable_value(&mut rule, 1, l.t("Erhalt", "Conserva"));
                            ui.selectable_value(&mut rule, 2, l.t("Ersatz", "Sostituisci"));
                        });
                        selection.retain.remove(&v.key);
                        selection.replace.remove(&v.key);
                        if rule == 1 {
                            selection.retain.insert(v.key.clone());
                        }
                        if rule == 2 {
                            selection.replace.insert(v.key.clone());
                        }
                    });
                }
            }
            text(ui,l.t("Nach dem Übernehmen unter Pläne die Bauphasen und geänderten Wandansichten öffnen.","Dopo aver applicato i dati aprire le fasi e gli sviluppi delle pareti in Tavole."));
        }
        cfg.phase = Some(selection);
    }
}
