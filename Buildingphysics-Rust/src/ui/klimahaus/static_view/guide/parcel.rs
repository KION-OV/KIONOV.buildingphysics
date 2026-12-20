//! Surface assignments are edited as a single transaction with the water form.
//! Nothing is inferred from a missing survey. The first outline is always drawn
//! by the user or entered as measured coordinates in the model's local frame.
use super::*;
use crate::model::Pt;
use kh::{
    parcel::{Area, Layout, Plot, Spec, linked},
    review::water as wk,
};
mod controls;
mod map;

#[derive(Default)]
pub(super) struct Editor {
    plot: Option<Plot>,
    detached: Option<kh::Fields>,
    dirty: bool,
    replace: bool,
    selected: usize,
    tab: usize,
    deleting: bool,
    map: map::Map,
    rings: Option<Result<Vec<Vec<Pt>>, String>>,
    view: Option<Result<Layout, String>>,
}
impl Editor {
    pub(super) fn changed(&self) -> bool {
        self.dirty || self.detached.is_some()
    }
    pub(super) fn linked(&self, cfg: &Settings) -> bool {
        self.detached.is_none() && (self.plot.is_some() || cfg.parcel.is_some())
    }
    fn normalized(plot: &Plot) -> Plot {
        let mut p = plot.clone();
        let used = p.rows();
        p.types.retain(|n, _| used.contains(n));
        p
    }
    pub(super) fn apply(&self, cfg: &mut Settings, manual: bool) -> anyhow::Result<()> {
        if !self.changed() {
            return Ok(());
        }
        anyhow::ensure!(
            !manual,
            "Wkw · Flächeneingaben zuerst übernehmen / Applicare prima i dati delle superfici"
        );
        anyhow::ensure!(
            self.replace || !cfg.fields.keys().any(|k| linked(k)),
            "Ersetzen der Flächeneingaben bestätigen / Confermare la sostituzione delle superfici"
        );
        if let Some(fields) = &self.detached {
            anyhow::ensure!(
                !fields.is_empty() && fields.keys().all(|k| linked(k)) && cfg.parcel.is_some(),
                "Wkw · Grundstück / Lotto"
            );
            cfg.gauge = cfg.exterior();
            cfg.parcel = None;
            cfg.fields.extend(fields.clone());
        } else {
            let plot = Self::normalized(self.plot.as_ref().ok_or_else(|| anyhow::anyhow!("Wkw"))?);
            plot.validate()?;
            if cfg.exterior().is_none() {
                cfg.surfaces_confirmed = false;
            }
            cfg.fields.retain(|k, _| !linked(k));
            cfg.parcel = Some(plot);
        }
        cfg.reference = None;
        cfg.audit.facts.remove("water_verified");
        Ok(())
    }
    fn seed(b: Option<&wk::Balance>) -> Plot {
        let types = b
            .into_iter()
            .flat_map(|b| b.surfaces.iter())
            .filter(|s| s.row >= 16)
            .map(|s| {
                (
                    s.row,
                    Spec {
                        kind: s.kind,
                        route: s.route,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        let row = types
            .iter()
            .find(|(_, s)| (7..=12).contains(&s.kind))
            .map(|(&n, _)| n)
            .or_else(|| (16..=32).find(|i| !types.contains_key(i)))
            .unwrap_or(16);
        Plot {
            name: String::new(),
            boundary: vec![],
            auto_roof: Some(row),
            remainder: Some(14),
            areas: vec![],
            types,
        }
    }
    fn rings(study: &Study, cfg: &Settings) -> anyhow::Result<Vec<Vec<Pt>>> {
        let mut base = cfg.clone();
        base.parcel = None;
        base.gauge.get_or_insert_with(Default::default);
        let case = study.case();
        let inv = crate::klimahaus::derive_with(&study.project, case, &base)?;
        kh::parcel::contours(&inv, case.model.shell.ground)
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        study: &Study,
        cfg: &Settings,
        from: Option<&Run>,
        manual: bool,
    ) {
        ui.spacing_mut().item_spacing.y = 6.;
        ui.add_space(4.);
        if cfg.envelope_manual {
            note(
                ui,
                l.t(
                    "Der Grundstücksplan benötigt die Hülle aus dem Gebäudemodell.",
                    "La planimetria richiede l’involucro del modello.",
                ),
                true,
            );
            return;
        }
        if manual {
            note(
                ui,
                l.t(
                    "Zuerst die offenen Flächeneingaben übernehmen oder verwerfen.",
                    "Prima applica o annulla le modifiche alle superfici.",
                ),
                true,
            );
            return;
        }
        if self.detached.is_some() {
            note(ui,l.t("Nach dem Übernehmen bleiben die letzten Flächenwerte erhalten. Die Zeichnung wird aus dieser Variante entfernt.","Applicando la modifica, i valori restano come dati manuali. Il disegno viene rimosso dalla variante."),true);
            if action(
                ui,
                "kh-plot-back",
                l.t("Verknüpfung behalten", "Mantieni collegamento"),
                "History",
                false,
            ) {
                self.detached = None;
            }
            return;
        }
        if self.plot.is_none() {
            self.plot = cfg.parcel.clone();
        }
        if self.plot.is_none() {
            heading(
                ui,
                l.t(
                    "Grundstück zum Modell hinzufügen",
                    "Aggiungi il lotto al modello",
                ),
            );
            text(ui,l.t("Die Gebäudeprojektion kommt aus den Außenmaßen. Grundstücksgrenze und Beläge mit dem Lageplan abgleichen. Dachüberstände gesondert erfassen.","La proiezione dell’edificio deriva dalle dimensioni esterne. Verifica confini e pavimentazioni con il rilievo. Disegna separatamente gli sporti."));
            if action(
                ui,
                "kh-plot-new",
                l.t("Grundstück zeichnen", "Disegna lotto"),
                "Pencil",
                true,
            ) {
                self.plot = Some(Self::seed(
                    from.and_then(|r| r.result.review.water.as_ref()),
                ));
                self.dirty = true;
                ui.ctx().request_repaint();
            }
            return;
        }
        if cfg.exterior().is_none() {
            note(ui,l.t("Der Plan aktiviert Außenmaße für die Hülle. Nach dem Übernehmen auch die Bauteilflächen neu prüfen.","La planimetria attiva le misure esterne dell’involucro. Dopo l’applicazione controlla anche le superfici degli elementi."),true);
        }
        let source = self
            .rings
            .get_or_insert_with(|| Self::rings(study, cfg).map_err(|e| format!("{e:#}")));
        let rings = match source {
            Ok(v) => v,
            Err(e) => {
                note(ui, e, true);
                return;
            }
        };
        let floor = study.case().model.shell.ground;
        let plot = self.plot.as_mut().unwrap();
        let current = self.view.get_or_insert_with(|| {
            Self::normalized(plot)
                .layout(floor, rings)
                .map_err(|e| format!("{e:#}"))
        });
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(egui::vec2(w, 36.), egui::Sense::hover());
        if let Some(tab) = tabs(
            ui,
            r,
            "kh-plot-tabs",
            &[
                l.t("Plan", "Pianta"),
                l.t("Punkte", "Vertici"),
                l.t("Beläge", "Finiture"),
                l.t("Bilanz", "Bilancio"),
            ],
            self.tab,
        ) {
            self.tab = tab;
            self.deleting = false;
        }
        let mut changed = false;
        if self.tab < 2 {
            let old = self.selected;
            changed |= controls::choose(ui, l, plot, &mut self.selected, &mut self.deleting);
            if old != self.selected {
                self.map.clear_drag();
            }
        }
        let label = match &*current {
            Ok(p) => format!(
                "{} {} m²    ·    {} {} m²    ·    {} {} m²",
                l.t("Gesamt", "Lotto"),
                l.num(p.area_m2, 2),
                l.t("Dächer", "Tetti"),
                l.num(p.roofs_m2, 2),
                l.t("Versiegelt", "Impermeabile"),
                l.num(p.sealed_m2, 2)
            ),
            Err(e) => e.clone(),
        };
        if current.is_ok() {
            text(ui, &label)
        } else {
            note(ui, &label, true)
        }
        match self.tab {
            0 => {
                changed |= self
                    .map
                    .draw(ui, l, plot, rings, current.as_ref().ok(), self.selected);
                changed |= controls::assign(ui, l, plot, self.selected);
            }
            1 => {
                changed |= controls::assign(ui, l, plot, self.selected);
                changed |= controls::points(ui, l, plot, self.selected);
            }
            2 => changed |= controls::materials(ui, l, plot, current.as_ref().ok()),
            _ => controls::balance(ui, l, current.as_ref().ok()),
        }
        if changed {
            self.dirty = Some(&Self::normalized(plot)) != cfg.parcel.as_ref();
            self.view = None;
            ui.ctx().request_repaint();
        }
        if cfg.parcel.is_none() && cfg.fields.keys().any(|k| linked(k)) {
            let mut rows = cfg
                .fields
                .iter()
                .filter(|(k, _)| linked(k) && k.starts_with("Wkw-idrico!I"))
                .map(|(k, v)| {
                    format!(
                        "{} · {} m²",
                        k.trim_start_matches("Wkw-idrico!I"),
                        v.display()
                    )
                })
                .collect::<Vec<_>>();
            rows.sort();
            note(ui,l.t("Der Plan ersetzt beim Übernehmen alle manuellen Beläge, Abläufe und Flächen der Zeilen 14–32.","La planimetria sostituisce le pavimentazioni, i deflussi e le superfici manuali delle righe 14–32."),true);
            if !rows.is_empty() {
                text(ui, &rows.join("    "));
            }
            ui.checkbox(
                &mut self.replace,
                l.t("Manuelle Flächen ersetzen", "Sostituisci superfici manuali"),
            );
        }
        if self.tab == 3
            && !self.dirty
            && cfg.parcel.is_some()
            && let Some(run) = from.filter(|r| r.plan.parcel.is_some())
        {
            text(ui,l.t("Beim Lösen bleiben die berechneten Flächen als Eingaben erhalten. Die Zeichnung entfällt.","Scollegando la planimetria le superfici calcolate rimangono come dati manuali. Il disegno viene rimosso."));
            if action(
                ui,
                "kh-plot-detach",
                l.t(
                    "Flächen als Eingaben übernehmen",
                    "Usa le superfici come dati manuali",
                ),
                "Pencil",
                false,
            ) {
                self.detached = Some(
                    run.plan
                        .fields
                        .iter()
                        .filter(|(k, _)| linked(k))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect(),
                );
                ui.ctx().request_repaint();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plot() -> Plot {
        let mut p = Editor::seed(None);
        p.boundary = vec![
            Pt { x: 0., y: 0. },
            Pt { x: 10., y: 0. },
            Pt { x: 10., y: 10. },
            Pt { x: 0., y: 10. },
        ];
        p.types.insert(16, Spec { kind: 7, route: 4 });
        p
    }
    #[test]
    fn replace_only_confirmed_rows_and_restore_areas() -> anyhow::Result<()> {
        let mut guide = Guide::default();
        guide.parcel.plot = Some(plot());
        guide.parcel.dirty = true;
        let mut cfg = Settings::default();
        cfg.example = true;
        cfg.surfaces_confirmed = true;
        cfg.fields
            .insert("Wkw-idrico!I16".into(), Input::Number(120.));
        cfg.fields
            .insert("Wkw-idrico!I41".into(), Input::Number(350.));
        cfg.audit.facts.insert("water_verified".into());
        assert!(guide.updated(cfg.clone()).is_err());
        assert_eq!(cfg.fields["Wkw-idrico!I16"], Input::Number(120.));
        guide.parcel.replace = true;
        assert!(guide.parcel.apply(&mut cfg.clone(), true).is_err());
        let next = guide.updated(cfg.clone())?;
        assert_eq!(next.fields.len(), 1);
        assert!(next.exterior().is_some() && !next.surfaces_confirmed);
        assert!(!next.audit.has("water_verified"));
        assert_eq!(next.parcel, Some(plot()));
        guide.invalidate();
        guide.parcel.detached = Some(kh::Fields::from([
            ("Wkw-idrico!I16".into(), Input::Number(16.)),
            ("Wkw-idrico!I14".into(), Input::Number(84.)),
        ]));
        let result = guide.updated(next.clone())?;
        assert!(result.parcel.is_none());
        assert_eq!(result.exterior(), next.exterior());
        assert_eq!(result.fields["Wkw-idrico!I16"], Input::Number(16.));
        assert_eq!(result.fields["Wkw-idrico!I41"], Input::Number(350.));
        guide
            .parcel
            .detached
            .as_mut()
            .unwrap()
            .insert("Wkw-idrico!I41".into(), Input::Number(365.));
        assert!(guide.updated(next).is_err());
        Ok(())
    }
    #[test]
    fn drafts_belong_to_each_variant_and_obsolete_edits_cannot_commit() -> anyhow::Result<()> {
        let mut study = Study::sample();
        assert!(study.project.cases.len() >= 2);
        let mut g = Guide::default();
        study.selected = 0;
        g.bind(&study, "A1");
        g.parcel.plot = Some(plot());
        g.parcel.dirty = true;
        g.parcel.tab = 2;
        g.groups.insert(services::WATER, 4);
        let a = study.case().name.clone();
        let base = Settings::default();
        study.selected = 1;
        g.bind(&study, "B1");
        assert!(!g.changed() && g.owners(&study) == a);
        g.parcel.plot = Some(plot());
        g.parcel.plot.as_mut().unwrap().name = "B".to_owned();
        g.parcel.dirty = true;
        g.parcel.tab = 1;
        study.selected = 0;
        g.bind(&study, "A1");
        assert_eq!(g.updated(base.clone())?.parcel, Some(plot()));
        assert_eq!(g.parcel.tab, 2);
        assert!(g.changed() && !g.stale());
        study.selected = 1;
        g.bind(&study, "B2");
        assert!(g.stale() && g.updated(base.clone()).is_err());
        assert_eq!(g.parcel.tab, 1);
        assert_eq!(g.parcel.plot.as_ref().unwrap().name, "B");
        g.invalidate();
        assert_eq!(g.updated(base.clone())?, base);
        assert_eq!(g.owners(&study), a);
        study.selected = 0;
        g.bind(&study, "A1");
        assert_eq!(g.updated(base)?.parcel, Some(plot()));
        g.invalidate();
        assert!(g.owners(&study).is_empty());
        Ok(())
    }
}
