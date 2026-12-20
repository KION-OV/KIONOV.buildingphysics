//! The user edits a separate projected opening. The CAD model and
//! previously measured stair voids remain untouched.
use super::*;
use crate::{
    klimahaus::{
        self, Quantities,
        geometry::atria::{self, Cut, Schedule},
    },
    model::{Model, Pt},
    study::Study,
};
use egui::{Sense, vec2};
use std::collections::BTreeMap;
pub(super) mod canvas;

#[derive(Default)]
pub(super) struct Editor {
    variants: BTreeMap<(String, usize, String), Draft>,
}
#[derive(Default)]
struct Draft {
    base: Vec<Cut>,
    cuts: Vec<Cut>,
    selected: usize,
    pair: usize,
    point: usize,
    drag: Option<usize>,
    source: String,
    preview: Option<Result<(Schedule, Quantities), String>>,
    stairs: Schedule,
    cached: Vec<Cut>,
    removed: Option<(usize, Cut)>,
}
impl Draft {
    fn sync_pair(&mut self, model: &Model, pairs: &[(usize, usize)]) {
        self.selected = self.selected.min(self.cuts.len().saturating_sub(1));
        self.pair = self.pair.min(pairs.len().saturating_sub(1));
        if let Some(q) = self.cuts.get(self.selected)
            && let Some(n) = pairs
                .iter()
                .position(|&(a, b)| model.zones[a].id == q.lower && model.zones[b].id == q.upper)
        {
            self.pair = n;
        }
        self.point = 0;
    }
    fn settings(&self, cfg: &Settings) -> Settings {
        let mut next = cfg.clone();
        next.voids = self.cuts.clone();
        if !self.cuts.is_empty() && cfg.exterior().is_none() && !cfg.envelope_manual {
            next.gauge = Some(Default::default());
        }
        if self.cuts != cfg.voids {
            next.surfaces_confirmed = false;
        }
        next
    }
    fn preview(&mut self, s: &Study, cfg: &Settings) {
        if self.preview.is_some() && self.cached == self.cuts {
            return;
        }
        self.cached = self.cuts.clone();
        let next = self.settings(cfg);
        let source = klimahaus::derive_with(&s.project, s.case(), &next);
        self.preview = Some(
            source
                .map(|inv| (inv.openings, inv.totals))
                .map_err(|e| format!("{e:#}")),
        );
    }
    fn choose(&mut self, ui: &mut Ui, l: Lang, m: &Model, pairs: &[(usize, usize)], enabled: bool) {
        let number = |id: &str| {
            m.zones
                .iter()
                .position(|z| z.id == id)
                .map_or_else(|| "?".to_string(), |i| (i + 1).to_string())
        };
        let title = |n: usize, d: &Cut| {
            format!(
                "LU-{:02}   ·   R{} → R{}",
                n + 1,
                number(&d.lower),
                number(&d.upper)
            )
        };
        if let Some(current) = self.cuts.get(self.selected) {
            let mut selected = self.selected;
            ComboBox::from_id_salt("kh-void-selected")
                .width(ui.available_width())
                .selected_text(title(selected, current))
                .truncate()
                .show_ui(ui, |ui| {
                    for (i, d) in self.cuts.iter().enumerate() {
                        ui.selectable_value(&mut selected, i, title(i, d));
                    }
                });
            if selected != self.selected {
                self.selected = selected;
                self.sync_pair(m, pairs);
            }
            ui.add_space(6.);
        }
        if let Some(&(a, b)) = pairs.get(self.pair) {
            let short = |i: usize| {
                m.zones[i]
                    .name
                    .split_once(" · ")
                    .filter(|(prefix, _)| prefix.chars().all(|c| c.is_ascii_digit() || c == '.'))
                    .map_or(m.zones[i].name.as_str(), |v| v.1)
            };
            let label =
                |i: usize, j: usize| format!("R{} {} → R{} {}", i + 1, short(i), j + 1, short(j));
            text(
                ui,
                l.t("Raum unten → Raum oben", "Locale sotto → locale sopra"),
            );
            let missing = self
                .cuts
                .get(self.selected)
                .is_some_and(|c| c.lower != m.zones[a].id || c.upper != m.zones[b].id);
            let name = if missing {
                l.t("Bitte neu zuordnen", "Riassegnare locali").to_owned()
            } else {
                label(a, b)
            };
            ComboBox::from_id_salt("kh-void-pair")
                .width(ui.available_width())
                .selected_text(name)
                .truncate()
                .show_ui(ui, |ui| {
                    for (n, &(i, j)) in pairs.iter().enumerate() {
                        if ui
                            .selectable_label(!missing && n == self.pair, label(i, j))
                            .clicked()
                        {
                            self.pair = n;
                            if let Some(c) = self.cuts.get_mut(self.selected) {
                                c.lower = m.zones[i].id.clone();
                                c.upper = m.zones[j].id.clone();
                            }
                        }
                    }
                });
            ui.add_space(6.);
        } else {
            note(
                ui,
                l.t(
                    "Es fehlen zwei beheizte Räume mit gemeinsamer Zwischendecke.",
                    "Mancano due locali riscaldati con solaio in comune.",
                ),
                true,
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    enabled && !pairs.is_empty() && self.cuts.len() < 128,
                    egui::Button::new(l.t("Hinzufügen", "Aggiungi")),
                )
                .clicked()
            {
                let (a, b) = pairs[self.pair];
                let cut =
                    atria::rectangle(m, a, b, &self.stairs, &self.cuts).unwrap_or_else(|| Cut {
                        lower: m.zones[a].id.clone(),
                        upper: m.zones[b].id.clone(),
                        ..Default::default()
                    });
                self.selected = self.cuts.len();
                self.cuts.push(cut);
                self.point = 0;
                self.removed = None;
            }
            if !self.cuts.is_empty() && ui.button(l.t("Entfernen", "Rimuovi")).clicked() {
                self.removed = Some((self.selected, self.cuts.remove(self.selected)));
                self.sync_pair(m, pairs);
            }
            if self.removed.is_some()
                && ui.button(l.t("Zurückholen", "Ripristina")).clicked()
                && let Some((i, d)) = self.removed.take()
            {
                self.cuts.insert(i, d);
                self.selected = i;
                self.sync_pair(m, pairs);
            }
        });
    }
}
impl Editor {
    pub(super) fn pending(&self, s: &Study) -> super::pending::Owners {
        super::pending::Owners::from_drafts(s, &self.variants, |d, c| {
            d.base != d.cuts
                && d.cuts != Settings::for_case(&s.project, c).voids
        })
    }

    pub(super) fn page(&mut self, ui: &mut Ui, r: Rect, l: Lang, s: &Study) -> Option<Settings> {
        let c = s.case();
        let cfg = Settings::for_case(&s.project, c);
        let occupied = kh::adjacent::occupied(c, &cfg);
        let measured = klimahaus::geometry::measured_model(&occupied)
            .ok()
            .flatten();
        let m = measured.as_ref().unwrap_or(&occupied.model);
        let pairs = atria::pairs(m);
        let id = (s.project.uid.clone(), s.selected, c.name.clone());
        let draft = self.variants.entry(id).or_default();
        let key = kh::stamp(&s.project, c, &cfg);
        if draft.source != key {
            if draft.base == draft.cuts || draft.cuts == cfg.voids {
                draft.cuts = cfg.voids.clone();
                draft.base = cfg.voids.clone();
                draft.removed = None;
            }
            draft.sync_pair(m, &pairs);
            draft.source = key;
            draft.preview = None;
            let mut original = cfg.clone();
            original.voids.clear();
            draft.stairs = klimahaus::derive_with(&s.project, c, &original)
                .map(|v| v.openings)
                .unwrap_or_default();
        }
        let conflict = draft.base != cfg.voids;
        let dirty = draft.cuts != cfg.voids;
        let mut result = None;
        let mut body = r;
        body.min.y += 46.;
        let header = boxat(r.left(), r.top(), r.width(), 38.);
        let w = if header.width() < 515. { 102. } else { 146. };
        let accept = boxat(header.right() - w, header.top(), w, 34.);
        let reset = accept.translate(vec2(-w - 6., 0.));
        let ok = dirty
            && !conflict
            && draft.cached == draft.cuts
            && (draft.cuts.is_empty() || matches!(draft.preview, Some(Ok(_))));
        if dirty || conflict {
            if btn(
                ui,
                reset,
                "void-reset",
                l.t("Verwerfen", "Annulla"),
                "History",
                false,
            ) {
                draft.base = cfg.voids.clone();
                draft.cuts = draft.base.clone();
                draft.sync_pair(m, &pairs);
                draft.removed = None;
            }
            if ok {
                if btn(
                    ui,
                    accept,
                    "void-accept",
                    l.t("Übernehmen", "Applica"),
                    "Check",
                    true,
                ) {
                    result = Some(draft.settings(&cfg));
                }
            } else {
                middle(
                    ui.painter(),
                    accept.center(),
                    l.t("Prüfen", "Verificare"),
                    font(13.),
                    WARN,
                );
            }
        }
        let mut intro = header;
        if dirty || conflict {
            intro.max.x = reset.left() - 6.;
        }
        let status = if conflict {
            l.t("Variante geändert", "Variante cambiata")
        } else if dirty {
            l.t("Entwurf", "Bozza")
        } else {
            l.t("Lufträume und Treppen", "Doppie altezze e scale")
        };
        if intro.width() > 398.
            && let Some(Ok((record, _))) = &draft.preview
            && let Some(q) = record.rows.iter().filter(|o| !o.stair).nth(draft.selected)
        {
            right(
                ui.painter(),
                intro.right(),
                intro.center().y,
                format!(
                    "−{} m²   ·   +{} m³",
                    l.num(q.gross_deduction_m2, 3),
                    l.num(q.air_added_m3, 3)
                ),
                bold(12.5),
                PET,
            );
            intro.max.x -= 171.;
        }
        fit(
            ui.painter(),
            intro,
            &format!("A.3   ·   {status}   ·   {}", c.name),
            bold(15.),
            if dirty { WARN } else { INK },
        );
        let mut u = sub(ui, body, "kh-void-page");
        ScrollArea::vertical().id_salt(("void-scroll",s.selected)).auto_shrink([false,false]).show(&mut u,|ui|{
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().interact_size.y=30.;
            let wide=ui.available_width()>=645.;
            let w=ui.available_width();
            let controls=if wide{(w*0.39).clamp(280.,365.)}else{w};
            let h=if wide{(body.height()-15.).clamp(400.,670.)}else{219.};
            if conflict{
                note(ui,l.t("Die gespeicherten Öffnungen haben sich geändert. Entwurf vor einer neuen Zuordnung verwerfen.","I fori salvati sono cambiati. Annullare la bozza prima di riassegnare i locali."),true);
            }
            if cfg.envelope_manual{
                note(ui,l.t("In den Modellhinweisen die Hülle aus dem Gebäudemodell wählen.","Negli avvisi scegliere l’involucro del modello."),true);
            }
            let start=ui.next_widget_position();
            let pane=boxat(start.x,start.y,controls,h);
            let mut form=sub(ui,pane,"kh-void-form");
            form.spacing_mut().interact_size.y=30.;
            draft.choose(&mut form,l,m,&pairs,!cfg.envelope_manual);
            let before=form.min_rect().height();
            let plot=if wide{boxat(pane.right()+14.,pane.top(),w-controls-14.,(h-209.).max(232.))}
            else{boxat(pane.left(),pane.top()+before+10.,w,h)};
            let (a,b)=pairs.get(draft.pair).copied().unwrap_or_default();
            if !pairs.is_empty(){
                canvas::draw(ui,plot,l,m,a,b,draft);
            }else if draft.cuts.is_empty(){
                return;
            }
            let details_y=if wide{start.y+before+8.}else{plot.bottom()+9.};
            let mut details=sub(ui,boxat(pane.left(),details_y,controls,700.),"kh-void-coordinates");
            details.spacing_mut().interact_size.y=30.;
            if let Some(cut)=draft.cuts.get_mut(draft.selected){
                canvas::coordinates(&mut details,l,cut,&mut draft.point);
            }else{
                text(&mut details,l.t("Neue Öffnung hinzufügen oder den Raumbezug wechseln. Die bestehende Treppe stammt aus KIONOV.plan.","Aggiungere un foro o scegliere altri locali. La scala esistente proviene da KIONOV.plan."));
            }
            draft.preview(s,&cfg);
            let right=if wide{boxat(plot.left(),plot.bottom()+8.,plot.width(),900.)}else{boxat(start.x,details.min_rect().bottom()+9.,w,900.)};
            let mut out=sub(ui,right,"kh-void-result");
            feedback(&mut out,l,draft,&cfg);
            let end=details.min_rect().bottom().max(out.min_rect().bottom()).max(plot.bottom());
            ui.allocate_space(vec2(w,(end-start.y).max(0.)+12.));
        });
        result
    }
}
fn feedback(ui: &mut Ui, l: Lang, d: &Draft, cfg: &Settings) {
    let Some(Ok((record, q))) = &d.preview else {
        if let Some(Err(message)) = &d.preview {
            note(ui, message, true);
        }
        return;
    };
    if let Some(row) = record.rows.iter().filter(|o| !o.stair).nth(d.selected) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.;
            tag(ui, &row.id);
            ui.label(
                egui::RichText::new(format!(
                    "−{} m² {}   ·   +{} m³ {}",
                    l.num(row.gross_deduction_m2, 3),
                    l.t("brutto", "lordi"),
                    l.num(row.air_added_m3, 3),
                    l.t("netto", "netti")
                ))
                .color(INK)
                .font(bold(13.)),
            );
        });
        text(
            ui,
            &format!(
                "{} {} m²  ·  {} {} m",
                l.t("Fläche", "Area"),
                l.num(row.projection_m2, 3),
                l.t("Zwischenhöhe", "Spessore"),
                l.num(row.gap_m, 3)
            ),
        );
    }
    if record.active() {
        pair(
            ui,
            l.t("Bruttogeschossfläche", "Superficie lorda"),
            n(l, q.contour_m2, 3, "m²"),
        );
        pair(
            ui,
            l.t("Fläche netto", "Superficie netta"),
            n(l, q.net_m2, 3, "m²"),
        );
        pair(
            ui,
            l.t("Luftvolumen", "Volume d’aria"),
            n(l, q.net_m3, 3, "m³"),
        );
        if cfg.exterior().is_none() {
            note(ui,l.t("Der Luftraum aktiviert das Außenmaß. Fundament und Höhenbezug anschließend prüfen.","La doppia altezza attiva le misure esterne. Verificare fondazione e quote."),true);
        }
        if !cfg.surfaces_confirmed || cfg.voids != d.cuts {
            text(
                ui,
                l.t(
                    "Anschließend unter „Modell und Hinweise“ die Maße prüfen und bestätigen.",
                    "Poi controllare e confermare le misure in «Modello e avvisi».",
                ),
            );
        }
    }
    for q in record.rows.iter().filter(|e| e.stair) {
        text(
            ui,
            &format!(
                "{} · {} · {} m² · {}",
                q.id,
                q.rooms(),
                l.num(q.projection_m2, 3),
                l.t("Treppe ohne Bruttoabzug", "Scala senza riduzione lorda")
            ),
        );
    }
}
