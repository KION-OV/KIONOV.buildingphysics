use super::review::{fer_optional, tri};
use super::*;
use crate::study::Study;
use egui::{TextEdit, vec2};
use kh::review::{
    Intervention, Outcome,
    renewables::{self as fer, Energy, Method, Service, Station, Summary, Survey, THERMAL},
};
use std::collections::BTreeMap;
mod electricity;
mod form;
mod results;
#[derive(Clone, Default, PartialEq)]
struct Fields {
    survey: Survey,
    intervention: Intervention,
    date: String,
    current: bool,
    network: bool,
}
impl Fields {
    fn load(cfg: &Settings) -> Self {
        let a = &cfg.audit;
        Self {
            survey: a.renewables.clone(),
            intervention: a.legal.intervention,
            date: a.legal.application.clone(),
            current: a.has("fer_current"),
            network: a.has("fer_network"),
        }
    }
}
#[derive(Default)]
pub(super) struct Editor {
    drafts: BTreeMap<(String, usize, String), Draft>,
}
#[derive(Default)]
struct Draft {
    base: Option<Fields>,
    data: Fields,
    tab: usize,
    comparison: bool,
    service: usize,
    assign: usize,
    clear: bool,
    error: String,
}
impl Draft {
    fn reset(&mut self, fields: Fields) {
        self.data = fields.clone();
        self.base = Some(fields);
        self.clear = false;
        self.error.clear();
    }
    fn dirty(&self) -> bool {
        self.base.as_ref().is_some_and(|s| s != &self.data) || self.clear
    }
    fn selected(&self) -> Survey {
        let mut s = self.data.survey.clone();
        if s.method != Method::Model {
            s.grid = None;
            s.passive = None;
            s.auxiliary.clear();
            s.allocation = None
        }
        if s.method != Method::Report {
            s.declared.clear();
        }
        if s.method == Method::Preview {
            s.exclude.clear();
            s.confirmed = false;
        }
        s
    }
    fn stale(&self, cfg: &Settings) -> bool {
        let q = &self.data.survey;
        self.selected() != *q
            || q.method != Method::Preview
                && ["fer_total", "fer_dhw", "fer_hc"]
                    .iter()
                    .any(|id| cfg.audit.value(id).is_some())
    }
    fn accept(&mut self, mut cfg: Settings, l: Lang) -> anyhow::Result<Settings> {
        let stale = self.stale(&cfg);
        anyhow::ensure!(
            !stale || self.clear,
            "{}",
            l.t(
                "Entfallende Werte auf der Seite Ansatz prüfen.",
                "Verificare i valori da rimuovere in Metodo."
            )
        );
        let a = &mut cfg.audit;
        a.renewables = self.selected();
        if stale && self.clear && a.renewables.method != Method::Preview {
            for id in ["fer_dhw", "fer_total", "fer_hc"] {
                a.measures.remove(id);
            }
        }
        a.legal.intervention = self.data.intervention;
        a.legal.application = self.data.date.trim().to_owned();
        for (key, on) in [
            ("fer_current", self.data.current),
            ("fer_network", self.data.network),
        ] {
            if on {
                a.facts.insert(key.into());
            } else {
                a.facts.remove(key);
            }
        }
        a.validate()?;
        self.reset(Fields::load(&cfg));
        Ok(cfg)
    }
}
impl Editor {
    pub(super) fn pending(&self, s: &Study) -> super::pending::Owners {
        super::pending::Owners::from_drafts(s, &self.drafts, |d, _| d.dirty())
    }
    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        l: Lang,
        s: &Study,
        run: Option<&Run>,
    ) -> Option<Settings> {
        let cfg = Settings::for_case(&s.project, s.case());
        let fields = Fields::load(&cfg);
        let d = self
            .drafts
            .entry((s.project.uid.clone(), s.selected, s.case().name.clone()))
            .or_default();
        if d.base.is_none() || !d.dirty() && d.base.as_ref() != Some(&fields) {
            d.reset(fields.clone());
        }
        let conflict = d.base.as_ref() != Some(&fields);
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
                "fer-reset",
                l.t("Verwerfen", "Annulla"),
                "History",
                false,
            ) {
                d.reset(fields);
                ui.ctx().request_repaint();
                return None;
            }
            if !conflict
                && btn(
                    ui,
                    save,
                    "fer-apply",
                    l.t("Übernehmen", "Applica"),
                    "Check",
                    true,
                )
            {
                match d.accept(cfg.clone(), l) {
                    Ok(next) => return Some(next),
                    Err(e) => {
                        d.error = e.to_string();
                        if d.stale(&cfg) {
                            d.tab = 2;
                        }
                    }
                }
            }
        }
        let label = if dirty {
            l.t("Entwurf", "Bozza")
        } else {
            l.t("Erneuerbare Energien", "Fonti rinnovabili")
        };
        fit(
            ui.painter(),
            title,
            &format!("{label}   ·   {}", s.case().name),
            bold(15.),
            if dirty { WARN } else { INK },
        );
        let mut body = r;
        body.min.y += 40.;
        let mut u = sub(ui, body, "fer-page");
        u.spacing_mut().interact_size.y = 30.;
        let tabs = [
            l.t("Quoten", "Quote"),
            l.t("Energieflüsse", "Flussi"),
            l.t("Ansatz", "Metodo"),
            l.t("Eingriff", "Intervento"),
            l.t("Beleg", "Prova"),
            l.t("Strom", "Elettricità"),
            l.t("Referenz", "Riferimento"),
        ];
        if r.width() < 637. {
            ComboBox::from_id_salt("fer-tabs-menu")
                .width(r.width() - 12.)
                .selected_text(tabs[d.tab])
                .show_ui(&mut u, |ui| {
                    for (i, k) in tabs.iter().enumerate() {
                        ui.selectable_value(&mut d.tab, i, *k);
                    }
                });
        } else {
            chip(&mut u, &tabs, &mut d.tab, "fer-tabs");
        }
        if conflict {
            note(
                &mut u,
                l.t(
                    "Eingaben der Variante geändert. Entwurf prüfen und verwerfen.",
                    "Dati della variante cambiati. Verificare e annullare la bozza.",
                ),
                true,
            );
        }
        if !d.error.is_empty() {
            note(&mut u, &d.error, true);
        }
        u.add_space(6.);
        let mut previous = d.data.clone();
        let summary = run.and_then(|a| a.result.review.renewables.as_ref());
        ScrollArea::vertical()
            .id_salt(("fer-scroll", s.selected, d.tab))
            .auto_shrink([false, false])
            .show(&mut u, |ui| {
                ui.set_min_width(ui.available_width());
                match d.tab {
                    0 if dirty => note(
                        ui,
                        l.t(
                            "Eingaben übernehmen, um die Quoten neu zu berechnen.",
                            "Applicare le modifiche per ricalcolare le quote.",
                        ),
                        false,
                    ),
                    0 => {
                        if let Some(v) = summary {
                            results::quotas(ui, l, v, &cfg.audit.renewables)
                        } else {
                            loading(ui, l)
                        }
                    }
                    1 => {
                        if let Some(v) = summary {
                            d.flows(ui, l, v)
                        } else {
                            loading(ui, l)
                        }
                    }
                    2 => d.method(ui, l, &cfg, summary),
                    3 => d.scope(ui, l, summary),
                    4 => d.proof(ui, l, run),
                    5 => d.power(ui, l, summary),
                    _ => d.comparison(ui, l, summary),
                }
            });
        if d.data != previous {
            d.error.clear();
            previous.survey.electrical = d.data.survey.electrical.clone();
            if previous != d.data && d.data.survey.confirmed && previous.survey.confirmed {
                d.data.survey.confirmed = false;
            }
            ui.ctx().request_repaint();
        }
        None
    }
}
fn loading(ui: &mut Ui, l: Lang) {
    text(
        ui,
        l.t(
            "Energiebilanz wird berechnet …",
            "Calcolo del bilancio energetico …",
        ),
    );
}
fn pct(l: Lang, x: Option<f64>) -> String {
    x.map(|v| format!("{} %", l.num(v, 4)))
        .unwrap_or_else(|| "–".into())
}
fn energy(l: Lang, x: f64) -> String {
    format!("{} kWh/a", l.num(x, 2))
}
