//! A.5 controls under the adjacent-room page, with the same polygon
//! gestures as the double-height room editor.
use super::*;
use super::{atria::canvas, review::tri};
use crate::{
    klimahaus as climate,
    model::{Case, Pt},
    study::Study,
};
use egui::vec2;
use kh::shaft::{self, Candidate, Entry, Method, Projection};
use std::collections::BTreeMap;
#[derive(Default)]
pub(super) struct Editor {
    variants: BTreeMap<(String, usize, String), Draft>,
}
#[derive(Default)]
struct Draft {
    base: Option<Vec<Entry>>,
    items: Vec<Entry>,
    selected: usize,
    pair: usize,
    stage: usize,
    view: canvas::Plane,
    source: String,
    preview: Option<Result<Vec<Projection>, String>>,
    compared: Vec<Entry>,
    holes: Vec<climate::geometry::atria::Opening>,
    flight: Vec<Pt>,
    removed: Option<(usize, Entry)>,
    message: String,
}
impl Draft {
    fn cfg(&self, cfg: &Settings) -> Settings {
        let mut next = cfg.clone();
        next.shafts = self.items.clone();
        if self.items != cfg.shafts {
            next.surfaces_confirmed = false;
        }
        next
    }
    fn preview(&mut self, s: &Study, cfg: &Settings) {
        if self.preview.is_some() && self.compared == self.items {
            return;
        }
        self.compared = self.items.clone();
        self.preview = Some(
            climate::derive_with(&s.project, s.case(), &self.cfg(cfg))
                .map(|inv| inv.shafts)
                .map_err(|e| format!("{e:#}")),
        );
    }
    fn bind(&mut self, c: &Case, pairs: &[Candidate]) {
        self.view = Default::default();
        self.message.clear();
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        self.pair = self.pair.min(pairs.len().saturating_sub(1));
        if let Some(q) = self.items.get(self.selected) {
            if let Some(i) = pairs.iter().position(|v| is_pair(c, q, v)) {
                self.pair = i;
            }
        } else if let Some(i) = pairs.iter().position(|v| {
            self.holes
                .iter()
                .any(|o| o.stair && o.lower == Some(v.lower + 1) && o.upper == Some(v.upper + 1))
        }) {
            self.pair = i;
        }
    }
    fn sync(&mut self, s: &Study, cfg: &Settings, pairs: &[Candidate]) {
        let c = s.case();
        let key = kh::stamp(&s.project, c, cfg);
        if key == self.source {
            return;
        }
        if self.base.is_none()
            || self.base.as_ref() == Some(&self.items)
            || self.items == cfg.shafts
        {
            self.items = cfg.shafts.clone();
            self.base = Some(cfg.shafts.clone());
            self.removed = None;
        }
        let mut clean = cfg.clone();
        clean.shafts.clear();
        self.holes = climate::derive_with(&s.project, c, &clean)
            .map(|inv| inv.openings.rows)
            .unwrap_or_default();
        self.source = key;
        self.preview = None;
        self.bind(c, pairs);
    }
    fn add(&mut self, s: &Study, cfg: &Settings, pair: &Candidate, replace: bool) {
        match shaft::propose(&s.project, s.case(), cfg, pair) {
            Ok(entry) => {
                self.message.clear();
                self.flight = entry.points.clone();
                if replace && self.selected < self.items.len() {
                    let old = &mut self.items[self.selected];
                    old.lower = entry.lower;
                    old.upper = entry.upper;
                    old.stair = entry.stair;
                    old.points = entry.points;
                    old.whole = entry.whole;
                    old.confirmed = false;
                } else {
                    self.selected = self.items.len();
                    self.items.push(entry);
                    self.removed = None;
                }
                self.view = Default::default();
                self.stage = 0;
            }
            Err(e) => self.message = format!("{e:#}"),
        }
    }
    fn controls(&mut self, ui: &mut Ui, l: Lang, s: &Study, cfg: &Settings, pairs: &[Candidate]) {
        let c = s.case();
        let label = |n: usize, q: &Entry| format!("TR-{:02}   ·   {}", n + 1, q.method.title(l));
        if let Some(q) = self.items.get(self.selected) {
            let mut selected = self.selected;
            ComboBox::from_id_salt("shaft-item")
                .width(ui.available_width())
                .selected_text(label(selected, q))
                .truncate()
                .show_ui(ui, |ui| {
                    for (n, a) in self.items.iter().enumerate() {
                        ui.selectable_value(&mut selected, n, label(n, a));
                    }
                });
            if selected != self.selected {
                self.selected = selected;
                self.bind(c, pairs);
                self.flight.clear();
            }
            ui.add_space(5.);
        }
        let title = |v: &Candidate| format!("{}  ·  R{} → R{}", v.deck, v.lower + 1, v.upper + 1);
        if let Some(current) = pairs.get(self.pair) {
            let mut pair = self.pair;
            text(
                ui,
                l.t(
                    "Unbeheizt unten → beheizt oben",
                    "Non riscaldato sotto → riscaldato sopra",
                ),
            );
            ComboBox::from_id_salt("shaft-room")
                .width(ui.available_width())
                .selected_text(title(current))
                .truncate()
                .show_ui(ui, |ui| {
                    for (i, v) in pairs.iter().enumerate() {
                        let a = &c.model.zones[v.lower];
                        let b = &c.model.zones[v.upper];
                        ui.selectable_value(
                            &mut pair,
                            i,
                            format!("{}   ·   {} / {}", title(v), a.name, b.name),
                        );
                    }
                });
            if pair != self.pair {
                self.pair = pair;
            }
        } else {
            note(ui,l.t("Für A.5 muss ein beheizter Raum über einem unbeheizten liegen. Die Zuordnung unter „Raumzuordnung“ prüfen.","Per A.5 serve un locale riscaldato sopra uno non riscaldato. Verificare le assegnazioni nella scheda «Locali»."),true);
        }
        ui.add_space(5.);
        ui.horizontal_wrapped(|ui| {
            if let Some(pair) = pairs.get(self.pair) {
                if ui
                    .add_enabled(
                        self.items.len() < 31,
                        egui::Button::new(l.t("Hinzufügen", "Aggiungi")),
                    )
                    .clicked()
                {
                    self.add(s, cfg, pair, false);
                }
                if let Some(current) = self.items.get(self.selected) {
                    let what = if is_pair(c, current, pair) {
                        l.t("Modellkontur", "Contorno modello")
                    } else {
                        l.t("Neu zuordnen", "Riassegna")
                    };
                    if ui.button(what).clicked() {
                        self.add(s, cfg, pair, true);
                    }
                }
            }
            if self.selected < self.items.len() && ui.button(l.t("Entfernen", "Rimuovi")).clicked()
            {
                self.removed = Some((self.selected, self.items.remove(self.selected)));
                self.flight.clear();
                self.bind(c, pairs);
            }
            if self.removed.is_some()
                && ui.button(l.t("Zurückholen", "Ripristina")).clicked()
                && let Some((i, q)) = self.removed.take()
            {
                self.selected = i.min(self.items.len());
                self.items.insert(self.selected, q);
                self.flight.clear();
                self.bind(c, pairs);
            }
        });
        if !self.message.is_empty() {
            note(ui, &self.message, true);
        }
    }
}
fn is_pair(c: &Case, q: &Entry, v: &Candidate) -> bool {
    let m = &c.model;
    m.zones[v.lower].id == q.lower && m.zones[v.upper].id == q.upper
}

fn checks(ui: &mut Ui, l: Lang, q: &mut Entry, run: Option<&Run>, cfg: &Settings) {
    let object = |addr: &str| {
        run.and_then(|r| r.plan.fields.get(&format!("{OBJECT}!{addr}")))
            .and_then(Input::number)
            .unwrap_or_default() as usize
    };
    let kind = object("J8");
    let usage = object("I6");
    let count = cfg.audit.value("apartments");
    let old = q.method;
    ComboBox::from_id_salt("shaft-method")
        .width(ui.available_width())
        .selected_text(old.title(l))
        .truncate()
        .show_ui(ui, |ui| {
            for method in [Method::Lower, Method::Upper, Method::Open] {
                ui.selectable_value(&mut q.method, method, method.title(l));
            }
        });
    if q.method != old {
        q.separates = None;
        q.open_lower = None;
        q.open_upper = None;
        q.perimeter_seal = None;
        q.wall_u = None;
        q.unit_doors = None;
        q.multiple = None;
        q.confirmed = false;
    }
    ui.add_space(5.);
    if q.method != Method::Lower && matches!(kind, 2 | 7) {
        ui.checkbox(
            &mut q.renovation,
            l.t("Sanierung mit Erweiterung", "Risanamento con ampliamento"),
        );
    }
    if q.method == Method::Upper && matches!(kind, 0 | 1 | 6) {
        ui.checkbox(&mut q.row_house, l.t("Reihenhaus", "Casa a schiera"));
    }
    if q.applicability(kind, usage, count) != Some(true) {
        let s = if q.method == Method::Open {
            l.t(
                "Typ 3 ist nur bei einer Sanierung möglich.",
                "Il tipo 3 vale solo per un risanamento.",
            )
        } else {
            l.t(
                "Typ 2 gilt für Sanierungen und für neue Einfamilien- oder Reihenhäuser.",
                "Il tipo 2 vale per risanamenti e per nuove case unifamiliari o a schiera.",
            )
        };
        note(ui, s, true);
    }
    if q.method == Method::Open {
        tri(
            ui,
            l,
            l.t("Unten ohne Trenntür", "Nessuna porta in basso"),
            &mut q.open_lower,
        );
        tri(
            ui,
            l,
            l.t("Oben ohne Trenntür", "Nessuna porta in alto"),
            &mut q.open_upper,
        );
        text(ui,l.t("Eigene Position in T-diff mit U = 2,0 W/(m²K) und fi = 1. Diese Fläche wird von der Decke abgezogen.","Riga separata in T-diff con U = 2,0 W/(m²K) e fi = 1. La superficie viene sottratta dal solaio."));
    } else {
        let title = if q.method == Method::Lower {
            l.t(
                "Türen trennen alle unbeheizten Untergeschosse",
                "Porte in tutti i piani non riscaldati sottostanti",
            )
        } else {
            l.t(
                "Trenntür im untersten beheizten Geschoss",
                "Porta al piano riscaldato più basso",
            )
        };
        tri(ui, l, title, &mut q.separates);
        tri(
            ui,
            l,
            l.t(
                "Dichtung an allen vier Seiten",
                "Guarnizione lungo tutto il perimetro",
            ),
            &mut q.perimeter_seal,
        );
        if q.method == Method::Lower {
            let mut have = q.wall_u.is_some();
            if ui
                .checkbox(
                    &mut have,
                    l.t(
                        "Höchster U-Wert der Wände bekannt",
                        "Trasmittanza massima delle pareti nota",
                    ),
                )
                .changed()
            {
                q.wall_u = have.then_some(0.);
            }
            if let Some(v) = q.wall_u.as_mut() {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::DragValue::new(v)
                            .speed(0.001)
                            .min_decimals(3)
                            .max_decimals(6)
                            .suffix(" W/(m²K)"),
                    );
                    ui.colored_label(if *v > 0. && *v <= 0.8 { PET } else { RED }, "U ≤ 0,8");
                });
            }
            if matches!(usage, 0 | 4) {
                tri(
                    ui,
                    l,
                    l.t("Mehrfamilienhaus", "Edificio plurifamiliare"),
                    &mut q.multiple,
                );
            }
            if q.multiple(usage, count) != Some(false) {
                tri(
                    ui,
                    l,
                    l.t(
                        "Wohnungstüren luftdicht",
                        "Porte degli alloggi a tenuta all’aria",
                    ),
                    &mut q.unit_doors,
                );
            }
        }
        text(
            ui,
            l.t(
                "Die Teilfläche ist bereits in der Decke gegen den unbeheizten Bereich enthalten.",
                "La superficie è già inclusa nel solaio verso il vano non riscaldato.",
            ),
        );
    }
    ui.add_space(7.);
    text(
        ui,
        l.t(
            "Planbezug, Türen und Nachweise",
            "Tavola, porte e documenti",
        ),
    );
    ui.add(
        egui::TextEdit::singleline(&mut q.reference)
            .char_limit(240)
            .desired_width(ui.available_width()),
    );
}
fn overview(ui: &mut Ui, l: Lang, q: &Projection, applied: Option<&shaft::ResultRow>) {
    let show = |ui: &mut Ui, name: &str, v: f64| pair(ui, name, n(l, v, 4, "m²"));
    if let Some(cut) = q.cut {
        show(ui, l.t("Öffnung", "Foro"), cut);
    }
    if !q.flight.is_empty() {
        show(
            ui,
            l.t("Lauf mit Rand", "Rampa con margine"),
            climate::area(&q.flight),
        );
    }
    show(ui, l.t("Treppenraum", "Vano scala"), q.area);
    show(
        ui,
        l.t("Decke vor Abzug", "Solaio prima della detrazione"),
        q.available,
    );
    if q.open() {
        pair(
            ui,
            l.t("Fiktives Bauteil", "Elemento fittizio"),
            n(l, 2. * q.area, 4, "W/K"),
        );
    }
    if let Some(row) = applied {
        if let Some(i) = row.row {
            let v = |a: Option<f64>| a.map(|x| l.num(x, 5)).unwrap_or_else(|| "–".into());
            ui.label(
                egui::RichText::new(format!(
                    "T-diff · O{i}     U {}     fi {}     {} W/K",
                    v(row.u),
                    v(row.factor),
                    v(row.watts)
                ))
                .color(if row.eligible() { PET } else { WARN })
                .font(bold(13.)),
            );
        }
        if row.replaced > 0. {
            show(
                ui,
                l.t("Restfläche der Decke", "Superficie residua"),
                (q.available - row.replaced).max(0.),
            );
        }
        if !row.eligible() {
            note(
                ui,
                l.t(
                    "Die Voraussetzungen unter A.5 prüfen.",
                    "Verificare i requisiti A.5.",
                ),
                true,
            );
        }
    }
}
impl Editor {
    pub(super) fn pending(&self, s: &Study) -> super::pending::Owners {
        super::pending::Owners::from_drafts(s, &self.variants, |d, c| {
            d.base.as_ref().is_some_and(|base| base != &d.items)
                && d.items != Settings::for_case(&s.project, c).shafts
        })
    }

    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        l: Lang,
        s: &Study,
        run: Option<&Run>,
        cfg: &Settings,
    ) -> Option<Settings> {
        let c = s.case();
        let d = self
            .variants
            .entry((s.project.uid.clone(), s.selected, c.name.clone()))
            .or_default();
        let pairs = shaft::candidates(c, cfg);
        d.sync(s, cfg, &pairs);
        let conflict = d.base.as_ref() != Some(&cfg.shafts);
        let dirty = d.items != cfg.shafts;
        let mut next = None;
        let header = boxat(r.left(), r.top(), r.width(), 34.);
        let w = (header.width() * 0.32).min(146.);
        let save = boxat(header.right() - w, header.top(), w, 34.);
        let reset = save.translate(vec2(-w - 6., 0.));
        let mut name = header;
        if dirty || conflict {
            name.max.x = reset.left() - 8.;
            if btn(
                ui,
                reset,
                "shaft-reset",
                l.t("Verwerfen", "Annulla"),
                "History",
                false,
            ) {
                d.items = cfg.shafts.clone();
                d.base = Some(d.items.clone());
                d.removed = None;
                d.bind(c, &pairs);
                d.flight.clear();
            }
            if !conflict
                && d.items == d.compared
                && matches!(d.preview, Some(Ok(_)))
                && btn(
                    ui,
                    save,
                    "shaft-use",
                    l.t("Übernehmen", "Applica"),
                    "Check",
                    true,
                )
            {
                next = Some(d.cfg(cfg));
            }
        }
        fit(
            ui.painter(),
            name,
            if dirty {
                l.t("A.5   ·   Entwurf", "A.5   ·   Bozza")
            } else {
                l.t(
                    "A.5   ·   Treppenraum und Schacht",
                    "A.5   ·   Vano scala e ascensore",
                )
            },
            bold(14.),
            if dirty { WARN } else { INK },
        );
        let mut body = r;
        body.min.y += 43.;
        let mut frame = sub(ui, body, "kh-shaft");
        ScrollArea::vertical().id_salt(("shaft-scroll",s.selected))
            .auto_shrink([false,false]).show(&mut frame,|ui|{
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().interact_size.y=30.;
            if conflict{note(ui,l.t("Die Zuordnung hat sich geändert. Den Entwurf vor der weiteren Bearbeitung verwerfen.","L’assegnazione è cambiata. Annullare la bozza prima di proseguire."),true);}
            let w=ui.available_width();
            let wide=w>=682.;
            let left=if wide{(w*0.42).clamp(314.,388.)}else{w};
            let at=ui.next_widget_position();
            let mut ctl=sub(ui,boxat(at.x,at.y,left,1500.),"shaft-props");
            ctl.spacing_mut().interact_size.y=30.;
            d.controls(&mut ctl,l,s,cfg,&pairs);
            ctl.add_space(5.);
            let mut plot=None;
            let mut pos=d.selected;
            if let Some(q)=d.items.get_mut(d.selected){
                let current=pairs.iter().find(|pair|is_pair(c,q,pair));
                let prior=q.clone();
                ctl.horizontal_wrapped(|ui|{
                    ui.selectable_value(&mut d.stage,0,l.t("Fläche","Superficie"));
                    ui.selectable_value(&mut d.stage,1,l.t("Voraussetzungen","Condizioni"));
                });
                ctl.add_space(5.);
                if let Some(v)=current{
                    text(&mut ctl,&format!("{} · R{} → R{}   /   {}",v.deck,v.lower+1,v.upper+1,if q.stair.is_empty(){"–"}else{&q.stair}));
                }else{note(&mut ctl,l.t("Beide Räume neu zuordnen oder die Position entfernen.","Riassegnare entrambi i locali o eliminare la posizione."),true);}
                if d.stage==0{
                    if ctl.checkbox(&mut q.whole,l.t("Gesamte gemeinsame Decke","Intero solaio comune")).changed(){
                        q.points=if q.whole{vec![]}else{
                            current.and_then(|candidate|shaft::propose(&s.project,c,cfg,candidate).ok())
                                .map(|r|r.points).filter(|r|!r.is_empty()).unwrap_or_else(||current.map(|pair|c.model.zones[pair.upper].outline().to_vec()).unwrap_or_default())
                        };
                        d.view=Default::default();
                    }
                    if !q.whole{canvas::values(&mut ctl,l,&mut q.points,&mut d.view.point);}
                }else{checks(&mut ctl,l,q,run,cfg);}
                if let Some(v)=current{
                    let height=if wide{(body.height()-237.).clamp(226.,382.)}else{225.};
                    let rect=if wide{boxat(at.x+left+14.,at.y,w-left-14.,height)}
                    else{boxat(at.x,ctl.min_rect().bottom()+8.,w,height)};
                    plot=Some(rect);
                    let mut lines=d.holes.iter().filter(|o|o.floor==c.model.zones[v.upper].floor).map(|v|v.points.clone()).collect::<Vec<_>>();
                    if let Some(Ok(list))=&d.preview{
                        for(i,item)in list.iter().enumerate(){
                            if item.floor!=c.model.zones[v.upper].floor{continue}
                            if i==d.selected{
                                if !item.flight.is_empty()&&item.entry.stair==q.stair{d.flight=item.flight.clone();}
                            }else{lines.push(item.points.clone());}
                        }
                    }
                    if !d.flight.is_empty(){lines.push(d.flight.clone());}
                    let (fixed,edit):(&[Pt],Option<&mut Vec<Pt>>)=if q.whole{(c.model.zones[v.upper].outline(),None)}else if d.stage==1{(&q.points[..],None)}else{(&[],Some(&mut q.points))};
                    d.view.draw(ui,rect,l,&c.model,v.lower,v.upper,d.selected,l.t("Kontur","Contorno"),&lines,fixed,edit);
                }
                if q.points!=prior.points||q.whole!=prior.whole{q.confirmed=false;}
            }else{
                text(&mut ctl,l.t("Nur für eine vereinfachte Bilanz über einem unbeheizten Geschoss. Zuerst die passende Decke auswählen.","Solo per il calcolo semplificato sopra un piano non riscaldato. Scegliere prima il solaio corretto."));
            }
            d.preview(s,cfg);
            pos=pos.min(d.items.len().saturating_sub(1));
            let start=plot.map_or(ctl.min_rect().bottom()+6.,|r|r.bottom()+8.);
            let col=if wide&&plot.is_some(){at.x+left+14.}else{at.x};
            let mut summary=sub(ui,boxat(col,start,w+at.x-col,880.),"shaft-checked");
            summary.spacing_mut().interact_size.y=29.;
            if let Some(Err(message))=&d.preview{note(&mut summary,message,true);}
            if let Some(Ok(data))=&d.preview&&let Some(item)=data.get(pos){
                let applied=run.filter(|_|d.items==cfg.shafts).and_then(|v|v.result.review.shafts.get(pos));
                overview(&mut summary,l,item,applied);
            }
            if let Some(q)=d.items.get_mut(pos){
                summary.checkbox(&mut q.confirmed,l.t("Kontur einschließlich Podesten und Schacht geprüft","Contorno verificato con pianerottoli e vano ascensore"));
                if !q.confirmed{
                    text(&mut summary,l.t("Der Vorschlag zeigt den Lauf mit Rand. Die Grenzen des Treppenraumes und den Schacht anhand der Pläne prüfen.","La proposta mostra la rampa con margine. Verificare sulle tavole i limiti del vano scala e il vano ascensore."));
                }
                if d.stage==0&&wide{
                    ctl.add_space(6.);
                    text(&mut ctl,l.t("Beim Treppenlauf sind überdeckte Stufen berücksichtigt. Podeste und Türen im Plan kontrollieren.","La rampa comprende i gradini coperti. Controllare sulle tavole pianerottoli e porte."));
                }
            }
            if d.compared!=d.items{summary.ctx().request_repaint();}
            let bottom=summary.min_rect().bottom().max(ctl.min_rect().bottom());
            ui.allocate_space(vec2(w,(bottom-at.y).max(0.)+14.));
        });
        next
    }
}
