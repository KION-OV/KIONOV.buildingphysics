use super::review::tri;
use super::*;
use crate::study::Study;
use egui::{TextEdit, vec2};
use kh::application::{
    self as app, Application, Certificate, Code, FORM_VERSION, Fee, Field, Group, Recipient,
    Report, Suap,
};
use kh::review::Outcome;
use std::collections::BTreeMap;
mod edit;
mod extra;
use app::supplement::Kind;
mod original;
mod results;

#[derive(Default)]
pub(super) struct Editor {
    variants: BTreeMap<(String, usize, String), Draft>,
}
#[derive(Default)]
struct Draft {
    base: Option<Application>,
    data: Application,
    tab: usize,
    issue: String,
    focus: String,
    file: Attachment,
    #[cfg(not(windows))]
    path: String,
    available: Option<bool>,
    extra: extra::Extra,
}
fn key(s: &Study) -> (String, usize, String) {
    (s.project.uid.clone(), s.selected, s.case().name.clone())
}
impl Draft {
    fn dirty(&self) -> bool {
        self.base.as_ref().is_some_and(|b| b != &self.data)
    }
    fn reset(&mut self, cfg: &Settings) {
        self.data = cfg.application.clone();
        self.base = Some(self.data.clone());
        self.issue.clear();
        self.available = None;
        self.extra = extra::Extra::default();
        self.file = Attachment::default();
        self.focus.clear();
    }
    fn accept(&mut self, mut cfg: Settings) -> Option<Settings> {
        let mut next = self.data.clone();
        next.normalize();
        if let Err(e) = next.validate() {
            self.issue = e.to_string();
            return None;
        }
        cfg.application = next;
        self.reset(&cfg);
        Some(cfg)
    }
}
impl Editor {
    pub(super) fn concrete(&mut self, s: &Study) {
        let cfg = Settings::for_case(&s.project, s.case());
        let d = self.variants.entry(key(s)).or_default();
        if d.base.as_ref() != Some(&cfg.application) && !d.dirty() {
            d.reset(&cfg);
        }
        d.to_sheet(Kind::Concrete);
    }
    pub(super) fn pending(&self, s: &Study) -> super::pending::Owners {
        super::pending::Owners::from_drafts(s, &self.variants, |d, _| d.dirty())
    }
    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        l: Lang,
        s: &Study,
        run: &Run,
    ) -> Option<Settings> {
        let mut cfg = Settings::for_case(&s.project, s.case());
        let d = self.variants.entry(key(s)).or_default();
        if d.base.as_ref() != Some(&cfg.application) && !d.dirty() {
            d.reset(&cfg);
        }
        let conflict = d.base.as_ref() != Some(&cfg.application);
        let dirty = d.dirty();
        let mut title = boxat(r.left(), r.top(), r.width(), 34.);
        if dirty || conflict {
            let width = (r.width() * 0.32).min(135.);
            let save = boxat(r.right() - width, r.top(), width, 34.);
            let reset = save.translate(vec2(-width - 6., 0.));
            title.max.x = reset.left() - 6.;
            if btn(
                ui,
                reset,
                "kh-application-reset",
                l.t("Verwerfen", "Annulla"),
                "History",
                false,
            ) {
                d.reset(&cfg);
                ui.ctx().request_repaint();
                return None;
            }
            if !conflict
                && btn(
                    ui,
                    save,
                    "kh-application-save",
                    l.t("Übernehmen", "Applica"),
                    "Check",
                    true,
                )
            {
                ui.ctx().request_repaint();
                return d.accept(cfg);
            }
        }
        let code = d
            .data
            .code
            .map(|c| c.id())
            .or_else(|| d.data.sheets.keys().next().map(|k| k.name(l)))
            .unwrap_or("–");
        let label = if dirty {
            l.t("Entwurf", "Bozza")
        } else {
            l.t("Ansuchen", "Domanda")
        };
        fit(
            ui.painter(),
            title,
            &format!("{label}   ·   {}   /   {code}", s.case().name),
            bold(15.),
            if dirty { WARN } else { INK },
        );
        let mut body = r;
        body.min.y += 40.;
        let mut root = sub(ui, body, "kh-application");
        root.spacing_mut().interact_size.y = 30.;
        let short = body.width() < 735.;
        let tabs = if short {
            [
                l.t("Verfahren", "Iter"),
                l.t("Bau", "Edificio"),
                l.t("Personen", "Persone"),
                l.t("Rechnung", "Fattura"),
                "PDF",
                l.t("Belege", "Allegati"),
                l.t("Zusatz", "Moduli"),
            ]
        } else {
            [
                l.t("Verfahren", "Procedura"),
                l.t("Bauvorhaben", "Intervento"),
                l.t("Kontakte", "Contatti"),
                l.t("Rechnung", "Fattura"),
                l.t("Formular", "Modulo"),
                l.t("Unterlagen", "Allegati"),
                l.t("Zusatzblätter", "Altri moduli"),
            ]
        };
        if body.width() < 584. {
            ComboBox::from_id_salt("kh-application-group")
                .selected_text(tabs[d.tab])
                .width(body.width() - 6.)
                .show_ui(&mut root, |ui| {
                    for (i, t) in tabs.iter().enumerate() {
                        ui.selectable_value(&mut d.tab, i, *t);
                    }
                });
        } else {
            chip(&mut root, &tabs, &mut d.tab, "kh-application-tabs");
        }
        if conflict {
            note(
                &mut root,
                l.t(
                    "Der gespeicherte Antrag hat sich geändert. Entwurf prüfen und verwerfen.",
                    "La domanda salvata è cambiata. Verificare e annullare la bozza.",
                ),
                true,
            );
        }
        if d.data.sheets.keys().any(|k| !k.available(&d.data)) {
            note(
                &mut root,
                l.t(
                    "Beim Übernehmen entfallen die Zusatzblätter des vorherigen Verfahrens.",
                    "Applicando la modifica, i moduli della procedura precedente vengono rimossi.",
                ),
                true,
            );
        }
        if !d.issue.is_empty() {
            note(&mut root, &d.issue, true);
        }
        root.add_space(6.);
        let stage = d.tab;
        let mut files_changed = false;
        ScrollArea::vertical()
            .id_salt(("application-scroll", s.selected, stage))
            .auto_shrink([false, false])
            .show(&mut root, |ui| {
                let fields = &run.plan.fields;
                match stage {
                    0 => {
                        if ui.available_width() >= 715. {
                            ui.columns(2, |u| {
                                d.procedure(&mut u[0], l, fields, &cfg);
                                let status = d.report(&cfg, run);
                                results::summary(&mut u[1], l, &status, &d.data);
                            });
                        } else {
                            d.procedure(ui, l, fields, &cfg);
                            ui.add_space(12.);
                            let status = d.report(&cfg, run);
                            results::summary(ui, l, &status, &d.data);
                        }
                    }
                    1 | 2 | 3 => d.inputs(ui, l, stage, fields),
                    4 => d.original(ui, l, &cfg, run),
                    6 => d.supplements(ui, l, run),
                    _ => files_changed = d.documents(ui, l, &mut cfg, run),
                }
            });
        if files_changed {
            return Some(cfg);
        }
        None
    }
}
