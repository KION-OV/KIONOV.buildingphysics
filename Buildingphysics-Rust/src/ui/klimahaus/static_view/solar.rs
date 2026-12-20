//! Solar drafts are variant-specific. Edits to geometry invalidate the
//! placement, not the current annual results of the stored project.
use super::review::{fer_optional, tri};
use super::*;
use crate::{klimahaus as climate, model::Pt, study::Study};
use egui::{TextEdit, vec2};
use kh::{
    SOLAR,
    review::Outcome,
    solar::{self as panel, Array, Balance, Kind, Layout, Roof, Survey},
};
use std::collections::BTreeMap;
mod canvas;
mod extension;
mod form;
mod parking;
mod resource;
mod results;
#[derive(Default)]
pub(super) struct Editor {
    drafts: BTreeMap<(String, usize, String), Draft>,
}
#[derive(Default)]
struct Draft {
    base: Option<Survey>,
    offer: extension::Offer,
    #[cfg(not(windows))]
    path: String,
    cached: Option<(String, panel::pvgis::Check)>,
    request: bool,
    requested: bool,
    data: Survey,
    source: String,
    roof: Option<Result<Roof, String>>,
    preview: Option<(Survey, Result<Layout, String>)>,
    tab: usize,
    month: usize,
    index: usize,
    replace: bool,
    error: String,
}
impl Draft {
    fn reset(&mut self, fields: Survey) {
        self.data = fields.clone();
        self.offer = Default::default();
        self.base = Some(fields);
        self.replace = false;
        self.cached = None;
        self.request = self.requested;
        self.error.clear();
        self.preview = None;
        self.index = self.index.min(self.data.arrays.len().saturating_sub(1));
    }
    fn dirty(&self) -> bool {
        self.base.as_ref().is_some_and(|s| s != &self.data)
            || self.replace
            || self.request != self.requested
    }
    fn replaced(&self, cfg: &Settings) -> Vec<&'static str> {
        let footprint = self
            .roof
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .and_then(|q| q.footprint);
        self.data
            .inputs(footprint)
            .unwrap_or_default()
            .into_iter()
            .filter(|(k, v)| {
                cfg.fields
                    .get(&format!("{SOLAR}!{k}"))
                    .is_some_and(|x| !x.value().same(&v.value(), 1e-8, 1e-10))
            })
            .map(|(k, _)| k)
            .collect()
    }
    fn accept(&mut self, mut cfg: Settings, l: Lang) -> anyhow::Result<Settings> {
        let q = &self.data;
        q.validate()?;
        if q.projected || !q.arrays.is_empty() {
            let roof = self
                .roof
                .as_ref()
                .and_then(|v| v.as_ref().ok())
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "{}",
                        l.t("Dachmodell prüfen.", "Verificare il modello del tetto.")
                    )
                })?;
            panel::arrange(roof, q)?;
            let old = self.replaced(&cfg);
            anyhow::ensure!(
                old.is_empty() || self.replace,
                "{}   {}",
                l.t(
                    "Manuelle Eingaben vor dem Ersetzen prüfen.",
                    "Verificare i dati manuali prima di sostituirli."
                ),
                old.join(", ")
            );
            for (id, _) in q.inputs(roof.footprint)? {
                cfg.fields.remove(&format!("{SOLAR}!{id}"));
            }
        }
        cfg.solar = q.clone();
        if self.request {
            cfg.audit.facts.insert("pvgis".into());
        } else {
            cfg.audit.facts.remove("pvgis");
        }
        self.requested = self.request;
        self.reset(cfg.solar.clone());
        Ok(cfg)
    }
    fn update(&mut self) {
        let Some(Ok(roof)) = &self.roof else { return };
        if self.preview.as_ref().is_none_or(|(q, _)| q != &self.data) {
            self.preview = Some((
                self.data.clone(),
                panel::arrange(roof, &self.data).map_err(|e| e.to_string()),
            ));
        }
    }
}
impl Editor {
    pub(super) fn show_balance(&mut self, s: &Study) {
        if let Some(d) =
            self.drafts
                .get_mut(&(s.project.uid.clone(), s.selected, s.case().name.clone()))
        {
            d.tab = 0;
        }
    }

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
        let fields = cfg.solar.clone();
        let d = self
            .drafts
            .entry((s.project.uid.clone(), s.selected, s.case().name.clone()))
            .or_default();
        let source = kh::stamp(&s.project, s.case(), &cfg);
        let conflict = d.dirty() && d.source != source;
        if !conflict && source != d.source {
            d.requested = cfg.audit.has("pvgis");
            d.reset(fields.clone());
            d.source = source;
            let mut probe = cfg.clone();
            probe.solar = Default::default();
            let next = if cfg.envelope_manual || cfg.exterior().is_none() {
                Err(l.t("Zuerst die Modellhülle und die Außenmaße unter Modell und Hinweise einstellen.","Impostare prima involucro e misure esterne in Modello e avvisi.").into())
            } else {
                climate::derive_with(&s.project, s.case(), &probe)
                    .map_err(|e| e.to_string())
                    .and_then(|i| {
                        panel::geometry(&i, s.case().model.shell.ground).ok_or_else(|| {
                            l.t("Dachmodell fehlt.", "Manca il modello del tetto.")
                                .into()
                        })
                    })
            };
            d.roof = Some(next);
        }
        d.poll_extension(ui);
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
                "solar-reset",
                l.t("Verwerfen", "Annulla"),
                "History",
                false,
            ) {
                d.reset(fields);
                d.source.clear();
                ui.ctx().request_repaint();
                return None;
            }
            if !conflict
                && btn(
                    ui,
                    save,
                    "solar-apply",
                    l.t("Übernehmen", "Applica"),
                    "Check",
                    true,
                )
            {
                match d.accept(cfg.clone(), l) {
                    Ok(next) => return Some(next),
                    Err(e) => {
                        d.error = e.to_string();
                        if !d.replaced(&cfg).is_empty() {
                            d.tab = 3;
                        }
                    }
                }
            }
        }
        let label = if dirty {
            l.t("Entwurf", "Bozza")
        } else {
            l.t("Solaranlagen", "Impianti solari")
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
        let mut u = sub(ui, body, "solar-page");
        u.spacing_mut().interact_size.y = 30.;
        let tabs = [
            l.t("Bilanz", "Bilancio"),
            l.t("Monate", "Mesi"),
            l.t("Dachbelegung", "Disposizione"),
            l.t("Grundfläche", "Superficie"),
            "PVGIS",
            l.t("Parkplatz", "Parcheggio"),
        ];
        if r.width() < 624. {
            ComboBox::from_id_salt("solar-tabs-menu")
                .width(r.width() - 12.)
                .selected_text(tabs[d.tab])
                .show_ui(&mut u, |ui| {
                    for (i, k) in tabs.iter().enumerate() {
                        ui.selectable_value(&mut d.tab, i, *k);
                    }
                });
        } else {
            chip(&mut u, &tabs, &mut d.tab, "solar-tabs");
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

        let mut old = d.data.clone();
        let data = run.and_then(|r| r.result.review.solar.as_ref());
        ScrollArea::vertical()
            .id_salt(("solar-scroll", s.selected, d.tab))
            .auto_shrink([false, false])
            .show(&mut u, |ui| {
                ui.set_min_width(ui.available_width());
                if d.tab <= 1 {
                    if dirty {
                        note(
                            ui,
                            l.t(
                                "Entwurf übernehmen, um die Bilanz zu aktualisieren.",
                                "Applicare la bozza per aggiornare il bilancio.",
                            ),
                            false,
                        )
                    } else if let Some(b) = data {
                        if d.tab == 0 {
                            results::summary(ui, l, b, d)
                        } else {
                            results::months(ui, l, b, &mut d.month)
                        }
                    } else {
                        text(ui, l.t("Bilanz wird berechnet …", "Calcolo del bilancio …"))
                    }
                } else {
                    if d.tab == 5 {
                        return d.parking(ui, l, &cfg, data);
                    }
                    if d.tab == 4 {
                        return d.resource(ui, l, &cfg, s, run);
                    }
                    d.update();
                    if d.tab == 2 {
                        d.extension_note(ui, l);
                        d.placement(ui, l)
                    } else {
                        d.details(ui, l, &cfg)
                    }
                }
            });
        if old != d.data {
            d.offer.clear_notice();
            d.error.clear();
            d.replace = false;
            old.pvgis = d.data.pvgis.clone();
            old.parking = d.data.parking.clone();
            if old != d.data && d.data.confirmed && old.confirmed {
                d.data.confirmed = false;
            }
            ui.ctx().request_repaint();
        }
        None
    }
}
fn num(l: Lang, v: Option<f64>, decimal: usize, u: &str) -> String {
    v.map(|x| format!("{} {u}", l.num(x, decimal)))
        .unwrap_or_else(|| "–".into())
}
fn balance(l: Lang, v: Option<f64>) -> String {
    num(l, v, 2, "kWh")
}
