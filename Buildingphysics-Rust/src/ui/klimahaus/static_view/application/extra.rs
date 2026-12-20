use super::*;
use app::supplement::{self as sup, Control, Kind, Sheet, Spec};
mod inputs;
mod pdf;
#[derive(Default)]
pub(super) struct Extra {
    active: Option<Kind>,
    group: usize,
    row: usize,
    pub(super) view: usize,
    ready: BTreeMap<Kind, bool>,
    #[cfg(not(windows))]
    paths: BTreeMap<Kind, String>,
}
impl Extra {
    pub(super) fn select(&mut self, active: Option<Kind>) {
        self.active = active;
        self.group = 0;
        self.row = 0;
        self.view = 0;
    }
}
impl Draft {
    pub(super) fn to_sheet(&mut self, k: Kind) {
        self.tab = 6;
        self.extra.select(Some(k));
    }
    pub(super) fn supplements(&mut self, ui: &mut Ui, l: Lang, run: &Run) {
        let a = &mut self.data;
        let list: Vec<_> = Kind::ALL.into_iter().filter(|k| k.available(a)).collect();
        let mut k = self
            .extra
            .active
            .filter(|k| k.available(a))
            .or_else(|| list.iter().copied().find(|k| a.sheets.contains_key(k)))
            .unwrap_or(list[0]);
        ComboBox::from_id_salt("supplement-type")
            .width(ui.available_width() - 2.)
            .truncate()
            .selected_text(k.name(l))
            .show_ui(ui, |ui| {
                for item in list {
                    ui.selectable_value(&mut k, item, item.name(l));
                }
            });
        if self.extra.active != Some(k) {
            self.extra.select(Some(k));
        }
        ui.add_space(4.);
        let tabs = [
            l.t("Angaben", "Dati"),
            l.t("Prüfung", "Verifica"),
            if k.word() {
                l.t("Formular und DOCX", "Modulo e DOCX")
            } else {
                l.t("Formular und PDF", "Modulo e PDF")
            },
        ];
        chip(ui, &tabs, &mut self.extra.view, "supplement-view");
        ui.add_space(5.);
        let fields = &run.plan.fields;
        let mut s = a.sheets.get(&k).cloned().unwrap_or_default();
        let view = self.extra.view;
        ui.push_id((k.key(), view), |ui| match view {
            0 => self.extra.edit_sheet(ui, l, k, &mut s, a, fields),
            1 => checks(ui, l, &sup::assess(k, &s, a, fields)),
            _ => self
                .extra
                .copy(ui, l, k, &mut s, a, fields, &mut self.issue),
        });
        if s.empty() {
            a.sheets.remove(&k);
        } else {
            a.sheets.insert(k, s);
        }
        if k == Kind::B3 && view == 2 {
            ui.add_enabled_ui(a.can_archive(), |ui| {
                ui.checkbox(
                    &mut a.archive,
                    l.t("ZIP-Arbeitskopie bis 10 MB", "Bozza ZIP fino a 10 MB"),
                );
            });
            ui.add_space(8.);
            text(ui, &a.subject(fields, l));
            ui.label(l.t("technik@klimahausagentur.it", "tecnica@agenziacasaclima.it"));
            text(ui, app::instructions_b3(l));
        }
    }
}
fn summary(ui: &mut Ui, l: Lang, v: &sup::Review) {
    if let Some(q) = &v.dates {
        pair(ui, l.t("Frühester Versand", "Primo invio"), &q.earliest);
        pair(
            ui,
            l.t("Ablauf nach zehn Jahren", "Scadenza dopo dieci anni"),
            &q.expiry,
        );
    }
    if let Some(c) = &v.concrete {
        let value = |val: Option<f64>, unit: &str| {
            val.map(|x| format!("{} {unit}", l.num(x, 3)))
                .unwrap_or_else(|| "–".into())
        };
        pair(ui, l.t("Gesamtmasse", "Massa totale"), value(c.mass, "kg"));
        pair(
            ui,
            l.t("Recyclinganteil", "Quota riciclata"),
            value(c.share, "%"),
        );
    }
}
fn checks(ui: &mut Ui, l: Lang, v: &sup::Review) {
    summary(ui, l, v);
    for (status, label) in [
        (
            Outcome::Failed,
            l.t("Widersprüche beheben", "Correggere incongruenze"),
        ),
        (
            Outcome::Missing,
            l.t("Angaben ergänzen", "Integrare i dati"),
        ),
        (
            Outcome::Review,
            l.t("Vor dem Versand prüfen", "Verificare prima dell’invio"),
        ),
        (Outcome::Met, l.t("Geprüfte Angaben", "Dati verificati")),
    ] {
        let mut list = v.checks.iter().filter(|q| q.outcome == status).peekable();
        if list.peek().is_none() {
            continue;
        }
        ui.add_space(8.);
        tag(ui, label);
        for t in list {
            let title = if t.value.is_empty() {
                t.label(l).to_string()
            } else {
                format!("{}   ·   {}", t.label(l), t.value)
            };
            ui.horizontal_top(|ui| {
                let warn = status == Outcome::Failed;
                ui.colored_label(
                    if warn {
                        WARN
                    } else if status == Outcome::Met {
                        PET
                    } else {
                        DIM
                    },
                    if warn {
                        "!"
                    } else if status == Outcome::Met {
                        "✓"
                    } else {
                        "·"
                    },
                );
                ui.add(egui::Label::new(title).wrap());
            });
        }
    }
    if let Some(url) = kh::review::source_url(v.kind.source()) {
        ui.hyperlink_to(l.t("Quelle öffnen", "Apri fonte"), url);
    }
}
