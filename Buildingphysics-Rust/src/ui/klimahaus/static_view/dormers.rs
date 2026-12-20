//! A.9. Edits are kept per variant and checked against the actual roof.
use super::*;
use super::{atria::canvas, review::tri};
use crate::{
    klimahaus as climate,
    model::{Case, Pt},
    study::Study,
};
use egui::vec2;
use kh::{
    dormer::{self, Candidate, Entry, Glazing, Projection, Survey},
    review::{Outcome, sun},
};
use std::collections::BTreeMap;
mod form;

#[derive(Default)]
pub(super) struct Editor {
    variants: BTreeMap<(String, usize, String), Draft>,
}
#[derive(Default)]
struct Draft {
    source: String,
    base: Option<Survey>,
    data: Survey,
    compared: Survey,
    slots: Vec<Candidate>,
    selected: usize,
    slot: usize,
    stage: usize,
    plane: canvas::Plane,
    removed: Option<(usize, Entry)>,
    message: String,
    preview: Option<Result<Vec<Projection>, String>>,
}
fn fits(c: &Case, q: &Entry, v: &Candidate) -> bool {
    q.room == c.model.zones[v.zone].id && v.contains(&c.model, &q.points)
}
impl Draft {
    fn bind(&mut self, c: &Case) {
        self.plane = Default::default();
        self.message.clear();
        self.selected = self.selected.min(self.data.items.len().saturating_sub(1));
        self.slot = self.slot.min(self.slots.len().saturating_sub(1));
        if let Some(q) = self.data.items.get(self.selected)
            && let Some(i) = self.slots.iter().position(|v| fits(c, q, v))
        {
            self.slot = i;
        }
    }
    fn sync(&mut self, s: &Study, cfg: &Settings) {
        let key = kh::stamp(&s.project, s.case(), cfg);
        if key == self.source {
            return;
        }
        if self.base.is_none() || self.base.as_ref() == Some(&self.data) || self.data == cfg.dormers
        {
            self.data = cfg.dormers.clone();
            self.base = Some(cfg.dormers.clone());
            self.removed = None;
        }
        let slots = dormer::candidates(&s.project, s.case(), cfg);
        match slots {
            Ok(v) => {
                self.slots = v;
                self.bind(s.case());
            }
            Err(e) => {
                self.slots.clear();
                self.message = format!("{e:#}");
            }
        }
        self.preview = None;
        self.source = key;
    }
    fn configuration(&self, cfg: &Settings) -> Settings {
        let mut v = cfg.clone();
        v.dormers = self.data.clone();
        v
    }
    fn preview(&mut self, s: &Study, cfg: &Settings) {
        if self.compared == self.data && self.preview.is_some() {
            return;
        }
        self.compared = self.data.clone();
        self.preview = Some(if self.data.empty() {
            Ok(vec![])
        } else {
            climate::derive_with(&s.project, s.case(), &self.configuration(cfg))
                .map(|inv| inv.dormers)
                .map_err(|e| format!("{e:#}"))
        });
    }
    fn controls(&mut self, ui: &mut Ui, l: Lang, c: &Case, cfg: &Settings, s: &Study) {
        let name = |q: &Entry, i: usize| {
            let room = c
                .model
                .zones
                .iter()
                .position(|z| z.id == q.room)
                .map(|k| format!("R{}", k + 1))
                .unwrap_or_else(|| "–".into());
            format!(
                "DG-{:02}   ·   {room}   ·   {} m²",
                i + 1,
                l.num(climate::area(&q.points), 3)
            )
        };
        let was = self.selected;
        if let Some(q) = self.data.items.get(self.selected) {
            ComboBox::from_id_salt("dg-list")
                .width(ui.available_width())
                .truncate()
                .selected_text(name(q, self.selected))
                .show_ui(ui, |ui| {
                    for (i, p) in self.data.items.iter().enumerate() {
                        ui.selectable_value(&mut self.selected, i, name(p, i));
                    }
                });
            if was != self.selected {
                self.bind(c);
            }
        }
        if self.stage == 0 || self.data.items.is_empty() {
            let north = cfg.north(&s.project, c);
            let host = |v: &Candidate| {
                let d = north.map(|n| sun::direction(v.plan_deg - n));
                format!(
                    "R{} · {} · {}° · {} m²",
                    v.zone + 1,
                    sun::compass(d, l),
                    l.num(v.pitch, 1),
                    l.num(v.roof_m2, 2)
                )
            };
            if let Some(v) = self.slots.get(self.slot) {
                text(ui, l.t("Geneigte Dachfläche", "Falda inclinata"));
                ComboBox::from_id_salt("dg-host")
                    .width(ui.available_width())
                    .truncate()
                    .selected_text(host(v))
                    .show_ui(ui, |ui| {
                        for (i, v) in self.slots.iter().enumerate() {
                            ui.selectable_value(&mut self.slot, i, host(v));
                        }
                    });
            }
            ui.horizontal_wrapped(|ui| {
                if !self.slots.is_empty() {
                    let new = ui
                        .add_enabled(
                            self.data.items.len() < 128,
                            egui::Button::new(l.t("Hinzufügen", "Aggiungi")),
                        )
                        .clicked();
                    let reset = !self.data.items.is_empty()
                        && ui.button(l.t("Neuer Umriss", "Nuovo contorno")).clicked();
                    if new || reset {
                        let mut other = self.data.clone();
                        if reset {
                            other.items.remove(self.selected);
                        }
                        if let Some(q) = dormer::proposal(&c.model, &other, &self.slots[self.slot])
                        {
                            if new {
                                self.selected = self.data.items.len();
                                self.data.items.push(q);
                            } else {
                                let e = &mut self.data.items[self.selected];
                                e.room = q.room;
                                e.points = q.points;
                                e.confirmed = false;
                            }
                            self.data.all_confirmed = false;
                            self.bind(c);
                        } else {
                            self.message = l
                                .t(
                                    "Kein Platz für einen Vorschlag auf dieser Dachfläche.",
                                    "Spazio insufficiente per una proposta su questa falda.",
                                )
                                .into();
                        }
                    }
                }
                if !self.data.items.is_empty() && ui.button(l.t("Entfernen", "Rimuovi")).clicked() {
                    let q = self.data.items.remove(self.selected);
                    self.removed = Some((self.selected, q));
                    self.data.all_confirmed = false;
                    if self.data.items.is_empty() {
                        self.data = Survey::default();
                    }
                    self.bind(c);
                }
                if self.removed.is_some()
                    && self.data.items.len() < 128
                    && ui.button(l.t("Zurückholen", "Ripristina")).clicked()
                {
                    let (i, q) = self.removed.take().unwrap();
                    self.selected = i.min(self.data.items.len());
                    self.data.items.insert(self.selected, q);
                    self.data.all_confirmed = false;
                    self.bind(c);
                }
            });
        }
        if !self.message.is_empty() {
            note(ui, &self.message, true);
        }
    }
}
/// Line through the roof break, clipped to this room's bounding box.
fn ridge(c: &Case, v: &Candidate) -> Vec<Pt> {
    let (a, b) = c.model.zones[v.zone].bounds();
    let axis = [a, glam::DVec2::new(a.x, b.y), b, glam::DVec2::new(b.x, a.y)];
    let mut pts = vec![];
    for (&x, &y) in axis.iter().zip(axis.iter().cycle().skip(1)) {
        let (u, w) = (x.dot(v.normal) - v.ridge, y.dot(v.normal) - v.ridge);
        if (u < 0.) != (w < 0.) {
            pts.push(x.lerp(y, u / (u - w)).into());
        }
    }
    pts
}
impl Editor {
    pub(super) fn pending(&self, s: &Study) -> super::pending::Owners {
        super::pending::Owners::from_drafts(s, &self.variants, |d, c| {
            d.base.as_ref().is_some_and(|base| base != &d.data)
                && d.data != Settings::for_case(&s.project, c).dormers
        })
    }

    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        l: Lang,
        s: &Study,
        run: Option<&Run>,
    ) -> Option<Settings> {
        let c = s.case();
        let cfg = Settings::for_case(&s.project, c);
        let d = self
            .variants
            .entry((s.project.uid.clone(), s.selected, c.name.clone()))
            .or_default();
        d.sync(s, &cfg);
        d.preview(s, &cfg);
        let conflict = d.base.as_ref() != Some(&cfg.dormers);
        let dirty = d.data != cfg.dormers;
        let mut next = None;
        let mut name = boxat(r.left(), r.top(), r.width(), 34.);
        if dirty || conflict {
            let width = (r.width() * 0.32).min(146.);
            let save = boxat(r.right() - width, r.top(), width, 34.);
            let reset = save.translate(vec2(-width - 6., 0.));
            name.max.x = reset.left() - 6.;
            if btn(
                ui,
                reset,
                "dormer-reset",
                l.t("Verwerfen", "Annulla"),
                "History",
                false,
            ) {
                d.data = cfg.dormers.clone();
                d.base = Some(d.data.clone());
                d.removed = None;
                d.bind(c);
                d.preview(s, &cfg);
            }
            if !conflict
                && matches!(d.preview, Some(Ok(_)))
                && btn(
                    ui,
                    save,
                    "dormer-use",
                    l.t("Übernehmen", "Applica"),
                    "Check",
                    true,
                )
            {
                next = Some(d.configuration(&cfg));
            }
        }
        fit(
            ui.painter(),
            name,
            if dirty {
                l.t("A.9   ·   Entwurf", "A.9   ·   Bozza")
            } else {
                l.t("A.9   ·   Dachgauben", "A.9   ·   Abbaini")
            },
            bold(14.),
            if dirty { WARN } else { INK },
        );
        let mut body = r;
        body.min.y += 42.;
        let mut root = sub(ui, body, "kh-dormer");
        root.spacing_mut().interact_size.y = 30.;
        root.horizontal_wrapped(|ui| {
            for (i, key) in [
                l.t("Umriss", "Contorno"),
                l.t("Gaubenseiten", "Pareti"),
                l.t("Verglasung", "Vetrate"),
                l.t("Gesamtprüfung", "Verifica totale"),
            ]
            .into_iter()
            .enumerate()
            {
                ui.selectable_value(&mut d.stage, i, key);
            }
        });
        root.add_space(6.);
        ScrollArea::vertical().id_salt(("dormer-scroll",s.selected,d.stage)).auto_shrink([false,false]).show(&mut root,|ui|{
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().interact_size.y=30.;
            if conflict{note(ui,l.t("Die gespeicherten Angaben haben sich geändert. Den Entwurf vor der weiteren Bearbeitung verwerfen.","I dati salvati sono cambiati. Annullare la bozza prima di proseguire."),true);}
            if d.slots.is_empty(){
                note(ui,l.t("Zuerst im Gebäudemodell ein geneigtes, gedämmtes Dach als thermische Grenze wählen. Bei einer horizontalen Decke greift diese Vereinfachung nicht.","Selezionare prima una falda isolata come limite termico nel modello. Con un solaio orizzontale questa semplificazione non si applica."),true);
                if d.data.empty(){
                    if !d.message.is_empty(){note(ui,&d.message,true);}
                    return
                }
            }
            let at=ui.next_widget_position();
            let w=ui.available_width();let wide=w>=682.;
            let left=if wide{(w*0.44).clamp(314.,388.)}else{w};
            let mut ctl=sub(ui,boxat(at.x,at.y,left,30000.),"dormer-props");
            ctl.spacing_mut().interact_size.y=30.;
            d.controls(&mut ctl,l,c,&cfg,s);
            d.preview(s,&cfg);
            let roof=run.and_then(|v|v.result.review.opaque.as_ref());
            let report=d.preview.as_ref().and_then(|v|v.as_ref().ok())
                .and_then(|v|dormer::read(&d.data,v,roof));
            let row=report.as_ref().and_then(|v|v.rows.get(d.selected));
            let mut plot=None;
            let index=d.selected;
            if d.data.items.is_empty(){
                text(&mut ctl,l.t("Für eine Gaube die passende Dachfläche wählen und den vorgeschlagenen Umriss bearbeiten. Die Vereinfachung setzt Angaben zu allen Gauben des Gebäudes voraus.","Per inserire un abbaino selezionare la falda e modificare il contorno proposto. La semplificazione richiede i dati di tutti gli abbaini dell’edificio."));
            }else{
                let others=d.data.items.iter().enumerate().filter(|(i,e)|*i!=index&&e.room==d.data.items[index].room).map(|(_,e)|e.points.clone()).collect::<Vec<_>>();
                let previous=d.data.items[index].clone();
                let host=d.slots.iter().find(|v|fits(c,&previous,v)).or_else(||d.slots.iter().find(|v|c.model.zones[v.zone].id==previous.room));
                ctl.add_space(7.);
                match d.stage{
                    0=>{
                        let q=&mut d.data.items[index];
                        if let Some(v)=host&&v.key!=d.slots[d.slot].key{
                            note(&mut ctl,l.t("Der neue Umriss übernimmt die gewählte Dachfläche.","Il nuovo contorno usa la falda selezionata."),false);
                        }
                        canvas::values(&mut ctl,l,&mut q.points,&mut d.plane.point);
                        ctl.checkbox(&mut q.confirmed,l.t("Umriss am Dach geprüft","Contorno verificato sul tetto"));
                    }
                    1=>form::sides(&mut ctl,l,&mut d.data.items[index],row),
                    2=>form::windows(&mut ctl,l,&mut d.data.items[index],row),
                    _=>form::all(&mut ctl,l,&mut d.data,report.as_ref()),
                }
                let q=&mut d.data.items[index];
                if let Some(v)=host{
                    let h=if wide{(body.height()-247.).clamp(216.,372.)}else{220.};
                    let rect=if wide{boxat(at.x+left+14.,at.y,w-left-14.,h)}else{boxat(at.x,ctl.min_rect().bottom()+8.,w,h)};
                    plot=Some(rect);
                    let mut lines=others;
                    if d.stage!=0{lines.push(q.points.clone());}
                    let ring=ridge(c,v);
                    d.plane.draw(ui,rect,l,&c.model,v.zone,v.zone,index,l.t("Gaube","Abbaino"),&lines,&ring,if d.stage==0{Some(&mut q.points)}else{None});
                }
                if q.points!=previous.points{q.confirmed=false;}
                if *q!=previous&&previous.confirmed{d.data.all_confirmed=false;}
            }
            let start=plot.map_or(ctl.min_rect().bottom()+6.,|q|q.bottom()+7.);
            let x=if wide&&plot.is_some(){at.x+left+14.}else{at.x};
            let mut side=sub(ui,boxat(x,start,w+at.x-x,4200.),"dormer-results");
            side.spacing_mut().interact_size.y=29.;
            if let Some(Err(e))=&d.preview{note(&mut side,e,true);}
            if let Some(Ok(list))=&d.preview&&let Some(p)=list.get(index){
                form::quantities(&mut side,l,p,row);
                if let Some(a)=&report{
                    if roof.is_none(){text(&mut side,l.t("Die Berechnung liefert Klimazone und U-Wert des Dachs.","Il calcolo fornisce zona climatica e trasmittanza del tetto."));}
                    else if !a.eligible()&&d.stage!=3{note(&mut side,l.t("Unter „Gesamtprüfung“ die Bedingungen für alle Gauben prüfen.","Controllare le condizioni di tutti gli abbaini in «Verifica totale»."),true);}
                }
            }
            if d.compared!=d.data{side.ctx().request_repaint();}
            let bottom=side.min_rect().bottom().max(ctl.min_rect().bottom());
            ui.allocate_space(vec2(w,(bottom-at.y).max(0.)+14.));
        });
        next
    }
}
