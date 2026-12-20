//! Anlage 8 · C. Variant-local material assignments with a reversible preview.
use super::*;
use crate::{
    library::components::{Bindings, Kind, Spec},
    model::Case,
    study::Study,
};
use egui::vec2;
use kh::{
    review::Outcome,
    stock::{self, Entry, Record},
};
use std::collections::{BTreeMap, BTreeSet};
mod form;
mod summary;

#[derive(Default)]
pub(super) struct Editor {
    variants: BTreeMap<(String, usize, String), Draft>,
}
#[derive(Default)]
struct Draft {
    source: String,
    base: Vec<Entry>,
    items: Vec<Entry>,
    snapshot: Option<Bindings>,
    locations: crate::library::components::Inventory,
    selected: usize,
    product: String,
    stage: usize,
    removed: Option<(usize, Entry)>,
    error: String,
    conflict: bool,
    filter: String,
}
impl Draft {
    fn reset(&mut self, c: &Case, cfg: &Settings) {
        self.locations = c.model.inventory();
        self.base = cfg.stock.items.clone();
        self.items = self.base.clone();
        self.conflict = false;
        self.error.clear();
        self.removed = None;
        self.filter.clear();
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        match stock::base(c) {
            Ok(available) => self.snapshot = Some(available),
            Err(e) => {
                self.snapshot = None;
                self.error = format!("{e:#}");
            }
        }
        self.pick();
    }
    fn sync(&mut self, s: &Study, cfg: &Settings) {
        let key = kh::stamp(&s.project, s.case(), cfg);
        if key == self.source {
            return;
        }
        if self.items == self.base || self.items == cfg.stock.items {
            self.reset(s.case(), cfg);
        } else if self.base != cfg.stock.items
            || self.snapshot.as_ref() != stock::base(s.case()).ok().as_ref()
        {
            self.conflict = true;
        }
        self.source = key;
    }
    fn used(&self, except: Option<usize>) -> BTreeSet<String> {
        self.items
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != except)
            .flat_map(|(_, q)| q.targets.iter().cloned())
            .collect()
    }
    fn available(&self) -> BTreeMap<String, usize> {
        let used = self.used(None);
        let mut map = BTreeMap::new();
        if let Some(b) = &self.snapshot {
            for (key, id) in &b.assignments {
                if !used.contains(key) {
                    *map.entry(id.clone()).or_default() += 1;
                }
            }
        }
        map
    }
    fn pick(&mut self) {
        let list = self.available();
        if !list.contains_key(&self.product) {
            self.product = list.keys().next().cloned().unwrap_or_default();
        }
    }
    fn add(&mut self) {
        if let Some(b) = &self.snapshot {
            let used = self.used(None);
            let targets = b
                .assignments
                .iter()
                .filter(|(key, id)| *id == &self.product && !used.contains(*key))
                .map(|(key, _)| key.clone())
                .collect::<BTreeSet<_>>();
            if targets.is_empty() {
                return;
            }
            self.items.push(Entry {
                product: self.product.clone(),
                targets,
                ..Default::default()
            });
            self.selected = self.items.len() - 1;
            self.stage = 0;
            self.filter.clear();
            self.error.clear();
            self.pick();
        }
    }
    fn controls(&mut self, ui: &mut Ui, l: Lang, editable: bool) {
        if !self.items.is_empty() {
            let old = self.selected;
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("kh-stock-list")
                    .selected_text(item_label(self.selected, &self.items[self.selected]))
                    .width((ui.available_width() - 126.).clamp(128., 335.))
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (i, q) in self.items.iter().enumerate() {
                            ui.selectable_value(&mut self.selected, i, item_label(i, q));
                        }
                    });
                if editable && ui.button(l.t("Entfernen", "Rimuovi")).clicked() {
                    self.removed = Some((self.selected, self.items.remove(self.selected)));
                    self.selected = self.selected.min(self.items.len().saturating_sub(1));
                    self.error.clear();
                    self.pick();
                }
            });
            if old != self.selected {
                self.filter.clear();
            }
        }
        if editable {
            if let Some((_, q)) = &self.removed {
                let msg = format!("{} · {}", q.product, l.t("Zurückholen", "Ripristina"));
                if ui.button(msg).clicked()
                    && let Some((i, q)) = self.removed.take()
                {
                    self.selected = i.min(self.items.len());
                    self.items.insert(self.selected, q);
                    self.pick();
                    self.error.clear();
                }
            }
            if self.items.is_empty() {
                self.chooser(ui, l);
            } else {
                ui.collapsing(l.t("Weitere Zuordnung", "Altra assegnazione"), |ui| {
                    self.chooser(ui, l)
                });
            }
        }
    }
    fn chooser(&mut self, ui: &mut Ui, l: Lang) {
        self.pick();
        let Some(b) = &self.snapshot else { return };
        let list = self.available();
        if list.is_empty() {
            text(
                ui,
                l.t(
                    "Alle Positionen sind zugeordnet.",
                    "Tutte le posizioni sono assegnate.",
                ),
            );
            return;
        }
        let name = |id: &str| {
            b.products
                .get(id)
                .map(|p| p.part.title(l == Lang::It))
                .unwrap_or_default()
        };
        tag(ui, l.t("Bauteil im Projekt", "Elemento del progetto"));
        let add = ui
            .horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("kh-stock-product")
                    .selected_text(name(&self.product))
                    .truncate()
                    .width((ui.available_width() - 150.).clamp(210., 410.))
                    .show_ui(ui, |ui| {
                        for (id, n) in list {
                            let label = format!("{}   ·   {n} ×", name(&id));
                            ui.selectable_value(&mut self.product, id, label);
                        }
                    });
                ui.button(l.t("Hinzufügen", "Aggiungi")).clicked()
            })
            .inner;
        if add {
            self.add();
        }
    }
}
fn item_label(i: usize, q: &Entry) -> String {
    format!(
        "C-{:02}   ·   {}   ·   {} ×",
        i + 1,
        q.product,
        q.targets.len()
    )
}
fn targets(
    ui: &mut Ui,
    l: Lang,
    b: &Bindings,
    q: &mut Entry,
    used: &BTreeSet<String>,
    filter: &mut String,
    locations: &crate::library::components::Inventory,
) {
    let slots = b
        .assignments
        .iter()
        .filter(|(key, id)| *id == &q.product && !used.contains(*key))
        .map(|(k, _)| k.clone())
        .collect::<BTreeSet<_>>();
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{} / {}", q.targets.len(), slots.len()));
        if ui.button(l.t("Alle", "Tutti")).clicked() {
            q.targets = slots.clone();
        }
        if ui.button(l.t("Keine", "Nessuno")).clicked() {
            q.targets.clear();
        }
    });
    text(
        ui,
        l.t(
            "Nur markierte Positionen erhalten die neuen Werte.",
            "I nuovi valori si applicano solo alle posizioni selezionate.",
        ),
    );
    if slots.len() > 8 {
        ui.add(
            egui::TextEdit::singleline(filter)
                .hint_text(l.t("Kennung oder Raum", "Codice o locale")),
        );
    } else {
        filter.clear();
    }
    let test = filter.trim().to_lowercase();
    let mut list = slots.iter().collect::<Vec<_>>();
    list.sort_by_key(|k| {
        (
            locations.0.get(*k).map(|p| p.floor),
            k.split_once('-').and_then(|(_, n)| n.parse::<u32>().ok()),
        )
    });
    for key in list {
        let slot = locations.0.get(key);
        if !key.to_lowercase().contains(&test)
            && !slot.is_some_and(|p| p.label.to_lowercase().contains(&test))
        {
            continue;
        }
        let mut active = q.targets.contains(key);
        let short = if key.chars().count() > 23 {
            key.split_once(':')
                .map(|s| s.0)
                .unwrap_or_else(|| key.split('/').next().unwrap())
        } else {
            key.as_str()
        };
        let changed = ui
            .horizontal_wrapped(|ui| {
                let changed = ui.checkbox(&mut active, short).on_hover_text(key).changed();
                if let Some(p) = slot {
                    let area = if let Some((w, h)) = p.size {
                        format!("{} × {} m", l.num(w, 2), l.num(h, 2))
                    } else {
                        format!("{} m²", l.num(p.area, 2))
                    };
                    ui.label(
                        egui::RichText::new(format!(
                            "{} {}   ·   {}   ·   {area}",
                            l.t("Geschoss", "Piano"),
                            p.floor,
                            p.label
                        ))
                        .font(font(12.))
                        .color(DIM),
                    );
                }
                changed
            })
            .inner;
        if changed {
            if active {
                q.targets.insert(key.clone());
            } else {
                q.targets.remove(key);
            }
        }
    }
}
impl Editor {
    pub(super) fn pending(&self, s: &Study) -> super::pending::Owners {
        super::pending::Owners::from_drafts(s, &self.variants, |d, c| {
            d.base != d.items
                && d.items != Settings::for_case(&s.project, c).stock.items
        })
    }

    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        l: Lang,
        s: &Study,
        run: Option<&Run>,
    ) -> Option<Case> {
        let c = s.case();
        let cfg = Settings::for_case(&s.project, c);
        let d = self
            .variants
            .entry((s.project.uid.clone(), s.selected, c.name.clone()))
            .or_default();
        d.sync(s, &cfg);
        let editable = s.selected > 0 && !d.conflict;
        let dirty = d.base != d.items;
        let mut title = boxat(r.left(), r.top(), r.width(), 34.);
        if dirty || d.conflict {
            let width = (r.width() * 0.32).min(146.);
            let save = boxat(r.right() - width, r.top(), width, 34.);
            let reset = save.translate(vec2(-width - 6., 0.));
            title.max.x = reset.left() - 6.;
            if btn(
                ui,
                reset,
                "stock-reset",
                l.t("Verwerfen", "Annulla"),
                "History",
                false,
            ) {
                d.reset(c, &cfg);
                ui.ctx().request_repaint();
                return None;
            }
            if editable
                && btn(
                    ui,
                    save,
                    "stock-apply",
                    l.t("Übernehmen", "Applica"),
                    "Check",
                    true,
                )
            {
                let mut next = cfg.clone();
                next.stock.items = d.items.clone();
                match stock::prepare(c, &mut next) {
                    Ok(case) => {
                        d.error.clear();
                        return Some(case);
                    }
                    Err(e) => d.error = format!("{e:#}"),
                }
            }
        }
        fit(
            ui.painter(),
            title,
            if dirty {
                l.t("Anhang C   ·   Entwurf", "Allegato C   ·   Bozza")
            } else {
                l.t(
                    "Anhang C   ·   Bauteilkennwerte",
                    "Allegato C   ·   Valori termici",
                )
            },
            bold(14.),
            if dirty { WARN } else { INK },
        );
        let mut body = r;
        body.min.y += 42.;
        let mut root = sub(ui, body, "kh-stock-editor");
        root.spacing_mut().interact_size.y = 30.;
        if d.conflict {
            note(&mut root,l.t("Die Zuordnung hat sich geändert. Den Entwurf prüfen und vor dem Weiterarbeiten verwerfen.","L’assegnazione è cambiata. Verificare e annullare la bozza prima di proseguire."),true);
        }
        if !d.error.is_empty() {
            note(&mut root, &d.error, true);
        }
        ScrollArea::vertical().id_salt(("stock-scroll",s.selected,d.stage,d.selected)).auto_shrink([false,false]).show(&mut root,|ui|{
            if s.selected==0{note(ui,l.t("A ist die Referenz. Für neue Kennwerte zur bearbeitbaren Variante wechseln.","A è il riferimento. Per modificare i valori passare alla variante modificabile."),false);}
            d.controls(ui,l,editable);
            let Some(b)=&d.snapshot else{return};
            let index=d.selected;
            let used=d.used(Some(index));
            let Some(q)=d.items.get_mut(index)else{
                ui.add_space(12.);
                text(ui,l.t("Für ein Bauteil im Projekt einzelne Positionen auswählen. Eine eigene Version gilt für die Statik und die Stundenrechnung. Die Bibliothek bleibt unverändert.","Selezionare le posizioni di un elemento del progetto. La nuova versione vale per il calcolo statico e quello orario. La biblioteca rimane invariata."));
                if !cfg.stock.empty(){note(ui,l.t("Übernehmen stellt die vorherigen Bauteile wieder her.","Applica ripristina gli elementi precedenti."),true);}
                return;
            };
            let Some(spec)=b.products.get(&q.product)else{return};
            let saved=run.and_then(|r|r.result.review.stock.get(index)).filter(|r|&r.input==q);
            let before=q.clone();
            ui.add_space(4.);
            ui.horizontal_wrapped(|ui|{
                for (i,key) in [l.t("Positionen","Posizioni"),l.t("Kennwerte","Valori"),l.t("Nachweis","Prova")].into_iter().enumerate(){
                    ui.selectable_value(&mut d.stage,i,key);
                }
            });
            ui.separator();
            let at=ui.next_widget_position();
            let w=ui.available_width();
            let wide=w>=682.;
            let left=if wide{(w*0.52).clamp(332.,480.)}else{w};
            let mut ctl=sub(ui,boxat(at.x,at.y,left,6400.),("stock-edit",s.selected,index,d.stage));
            ctl.spacing_mut().interact_size.y=29.;
            ctl.label(egui::RichText::new(spec.part.title(l==Lang::It)).font(bold(14.)).color(INK));
            ctl.add_space(4.);
            ctl.add_enabled_ui(editable,|ui|{
                match d.stage{
                    0=>targets(ui,l,b,q,&used,&mut d.filter,&d.locations),
                    1=>form::edit(ui,l,spec,q),
                    _=>{
                        form::line(ui,l,l.t("Aufnahme und Quelle","Rilievo e fonte"),&mut q.reference);
                        ui.checkbox(&mut q.confirmed,l.t("Positionen und Angaben geprüft","Posizioni e dati verificati"));
                        text(ui,l.t("Belege unter Anforderungen zuordnen. In der Variante bleiben alle Abmessungen sowie unbehandelte Kennwerte erhalten.","Associare i documenti nei requisiti. Nella variante restano invariati le dimensioni e i valori non selezionati."));
                    }
                }
            });
            if *q!=before{
                d.error.clear();
                if d.stage!=2||q.reference!=before.reference{q.confirmed=false;}
            }
            if d.stage<2&&ctl.button(l.t("Weiter","Avanti")).clicked(){d.stage+=1;ui.ctx().request_repaint();}
            let x=if wide{at.x+left+18.}else{at.x};
            let y=if wide{at.y}else{ctl.min_rect().bottom()+12.};
            let mut side=sub(ui,boxat(x,y,w+at.x-x,6200.),("stock-values",index));
            if let Some(record)=saved.filter(|_|*q==before){
                summary::show(&mut side,l,record,true);
            }else{
                match stock::create(spec,q){
                    Ok((_,record))=>summary::show(&mut side,l,&record,false),
                    Err(e)=>{
                        tag(&mut side,l.t("Nächster Schritt","Prossimo passo"));
                        if q.targets.is_empty(){text(&mut side,l.t("Mindestens eine Position markieren.","Selezionare almeno una posizione."));}
                        else if q.glass.is_none()&&q.frame.is_none()&&q.door.is_none()&&q.materials.is_empty(){
                            text(&mut side,l.t("Unter „Kennwerte“ die passende Quelle oder Bauart auswählen.","In «Valori» scegliere la fonte o il tipo costruttivo."));
                        }else{note(&mut side,&format!("{e:#}"),true);}
                    }
                }
            }
            let end=ctl.min_rect().bottom().max(side.min_rect().bottom());
            ui.allocate_space(vec2(w,(end-at.y).max(0.)+18.));
        });
        None
    }
}
