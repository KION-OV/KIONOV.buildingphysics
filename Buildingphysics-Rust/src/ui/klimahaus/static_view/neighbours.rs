//! Assign an adjacent space once and follow all its interfaces.
use super::*;
use crate::{klimahaus as climate, study::Study};
use kh::adjacent::{self, Choice, Choices, Kind};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Editor {
    variants: BTreeMap<(String, usize, String), Draft>,
    shafts: super::shafts::Editor,
}
#[derive(Default)]
struct Draft {
    base: Option<Choices>,
    items: Choices,
    selected: String,
    filter: String,
    assigned: bool,
    table_filter: String,
    view: usize,
    key: String,
    status: Option<Result<(climate::Quantities, Vec<adjacent::Room>), String>>,
}
impl Editor {
    pub(super) fn pending(&self, s: &Study) -> super::pending::Owners {
        super::pending::Owners::from_drafts(s, &self.variants, |d, c| {
            d.base.as_ref().is_some_and(|base| base != &d.items)
                && d.items != Settings::for_case(&s.project, c).adjacent
        })
    }
    pub(super) fn pending_stairs(&self, s: &Study) -> super::pending::Owners {
        self.shafts.pending(s)
    }
    pub(super) fn resume(&mut self, s: &Study) {
        let rooms = self.pending(s).here;
        if let Some(d) = self.variants.get_mut(&(s.project.uid.clone(), s.selected, s.case().name.clone())) {
            d.view = if rooms { 0 } else { 2 };
        }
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
        let id = (s.project.uid.clone(), s.selected, c.name.clone());
        let d = self.variants.entry(id).or_default();
        if d.base.is_none() || d.base.as_ref() == Some(&d.items) || d.items == cfg.adjacent {
            d.base = Some(cfg.adjacent.clone());
            d.items = cfg.adjacent.clone();
        }
        let conflict = d.base.as_ref() != Some(&cfg.adjacent);
        let mut out = None;
        let mut root = sub(ui, r, "kh-neighbours");
        root.spacing_mut().interact_size.y = 31.;
        root.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut d.view, 0, l.t("Raumzuordnung", "Locali"));
            ui.selectable_value(&mut d.view, 1, l.t("Wärmeverlust", "Dispersione"));
            ui.selectable_value(&mut d.view, 2, l.t("Treppenraum", "Vano scala"));
            if d.items != cfg.adjacent {
                ui.colored_label(WARN, l.t("Entwurf", "Bozza"));
            }
        });
        root.add_space(5.);
        if d.view == 2 {
            if d.items != cfg.adjacent || conflict {
                note(
                    &mut root,
                    l.t(
                        "Die Raumzuordnung zuerst übernehmen oder verwerfen.",
                        "Applicare o annullare prima le assegnazioni dei locali.",
                    ),
                    true,
                );
                return None;
            }
            return self
                .shafts
                .page(ui, root.available_rect_before_wrap(), l, s, run, &cfg);
        }
        let name = |i: usize| {
            let z = &c.model.zones[i];
            format!("R{} · {}", i + 1, z.name)
        };
        let buttons = root
            .allocate_space(egui::vec2(root.available_width(), 37.))
            .1;
        root.add_space(5.);
        if conflict {
            note(&mut root,l.t("Die Zuordnung der Variante hat sich geändert. Entwurf vor der weiteren Bearbeitung verwerfen.","L’assegnazione della variante è cambiata. Annullare la bozza prima di proseguire."),true);
        }
        if d.view == 0 {
            let orphan = d
                .items
                .keys()
                .find(|k| !c.model.zones.iter().any(|z| &z.id == *k))
                .cloned();
            if let Some(key) = orphan {
                root.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        WARN,
                        format!("{} · {}", l.t("Raum fehlt", "Locale mancante"), key),
                    );
                    if ui
                        .button(l.t("Zuordnung entfernen", "Elimina assegnazione"))
                        .clicked()
                    {
                        d.items.remove(&key);
                        d.preview(s, &d.updated(&cfg));
                    }
                });
            }
            root.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut d.filter)
                        .desired_width(143.)
                        .hint_text(l.t("Raum suchen", "Cerca locale")),
                );
                ui.selectable_value(&mut d.assigned, false, l.t("Alle", "Tutti"));
                ui.selectable_value(
                    &mut d.assigned,
                    true,
                    format!("{} · {}", l.t("Zugeordnet", "Assegnati"), d.items.len()),
                );
            });
            let needle = d.filter.trim().to_lowercase();
            let list = (0..c.model.zones.len())
                .filter(|&n| {
                    (!d.assigned || d.items.contains_key(&c.model.zones[n].id))
                        && name(n).to_lowercase().contains(&needle)
                })
                .collect::<Vec<_>>();
            if let Some(&first) = list.first() {
                let id = list
                    .iter()
                    .copied()
                    .find(|&n| c.model.zones[n].id == d.selected)
                    .unwrap_or(first);
                d.selected = c.model.zones[id].id.clone();
                let label = |n: usize| {
                    let z = &c.model.zones[n];
                    let desc = d
                        .items
                        .get(&z.id)
                        .map(|q| q.kind.label(l))
                        .unwrap_or_else(|| {
                            if adjacent::heated(&c.model, n) {
                                l.t("Beheizt", "Riscaldato")
                            } else {
                                l.t("Unbeheizt", "Non riscaldato")
                            }
                        });
                    format!("{} · {}", name(n), desc)
                };
                ComboBox::from_id_salt("kh-neighbour-room")
                    .width(root.available_width())
                    .selected_text(label(id))
                    .truncate()
                    .show_ui(&mut root, |ui| {
                        for &n in &list {
                            ui.selectable_value(
                                &mut d.selected,
                                c.model.zones[n].id.clone(),
                                label(n),
                            );
                        }
                    });
            } else {
                text(
                    &mut root,
                    l.t("Kein passender Raum.", "Nessun locale trovato."),
                );
            }
            root.add_space(6.);
            ScrollArea::vertical().id_salt(("adjacent-data",s.selected,&d.selected)).auto_shrink([false,false]).show(&mut root,|ui|{
                ui.set_min_width(ui.available_width());
                let Some(i)=list.into_iter().find(|&i|c.model.zones[i].id==d.selected)else{return};
                let zone=&c.model.zones[i];
                let prior=d.items.get(&zone.id).map(|q|q.kind);
                let mut next=prior;
                let label=|k:Option<Kind>|match k{
                    Some(k)=>format!("{} · {}",k.section(),k.label(l)),
                    None=>l.t("Zuordnung aus dem Modell","Assegnazione dal modello").to_owned(),
                };
                let mut method=|ui:&mut Ui|{
                    ComboBox::from_id_salt("kh-neighbour-assign").width(ui.available_width()).height(434.).selected_text(label(next)).truncate()
                    .show_ui(ui,|ui|{
                        ui.selectable_value(&mut next,None,label(None));
                        for mode in Kind::ALL{ui.selectable_value(&mut next,Some(mode),label(Some(mode)));}
                    });
                    if next!=prior{
                        if let Some(kind)=next{
                            d.items.insert(zone.id.clone(),Choice{kind,..Default::default()});
                        }else{d.items.remove(&zone.id);}
                    }
                    ui.add_space(6.);
                    if let Some(q)=d.items.get_mut(&zone.id){
                        form(ui,l,q,run);
                        ui.add_space(7.);
                        text(ui,l.t("Planbezug oder Quelle","Tavola o fonte"));
                        ui.add(egui::TextEdit::singleline(&mut q.reference).char_limit(240).desired_width(ui.available_width()));
                    }else{
                        text(ui,l.t("Die Grundzuordnung und der Bauteiltyp gelten. Für einen abweichenden Ansatz die Nutzung des angrenzenden Raumes wählen.","Valgono il modello e il tipo di elemento. Scegliere l’uso del locale adiacente per un calcolo diverso."));
                    }
                };
                method(ui);
                if prior.is_some() && ui.button(l.t("Aus Modell übernehmen","Ripristina da modello")).clicked(){
                    d.items.remove(&zone.id);
                }
                ui.add_space(7.);
                text(ui,&format!("{}   ·   {}   ·   {}",
                    if adjacent::heated(&c.model,i){l.t("Modell beheizt","Modello riscaldato")}else{l.t("Modell unbeheizt","Modello non riscaldato")},
                    n(l,zone.area,2,"m²"),n(l,zone.volume,2,"m³")));
                if cfg.envelope_manual {note(ui,l.t("Für Nebenräume unter „Modell und Hinweise“ die Modellhülle wählen.","Per i locali adiacenti scegliere l’involucro del modello in «Modello e avvisi»."),true);}
                let view=d.updated(&cfg);
                d.preview(s,&view);
                if let Some(Ok((b,rooms)))=&d.status{
                    if let Some(room)=rooms.iter().find(|r|r.id==zone.id&&r.choice.kind==Kind::Enclosed){
                        pair(ui,l.t("Im Bruttovolumen enthalten","Incluso nel volume lordo"),n(l,room.gross_m3,3,"m³"));
                        pair(ui,l.t("Abzug von der Bruttogeschossfläche","Riduzione della superficie lorda"),n(l,room.excluded_gross_m2,3,"m²"));
                    }
                    ui.horizontal_wrapped(|ui|{
                        for(title,x)in [(l.t("Gesamtfläche","Superficie totale"),n(l,b.contour_m2,2,"m²")),(l.t("Bruttovolumen","Volume lordo"),n(l,b.contour_m3,2,"m³"))]{
                            ui.label(egui::RichText::new(format!("{title}   {x}")).color(PET).font(bold(13.)));
                        }
                    });
                }
                if let Some(Err(message))=&d.status{note(ui,message,true);}
                if d.items!=cfg.adjacent{
                    text(ui,l.t("Nach dem Übernehmen die Temperaturen, Bauteiltypen und Flächen unter „Modell und Hinweise“ prüfen.","Dopo l’applicazione controllare temperature, tipi e superfici in «Modello e avvisi»."));
                }
            });
        } else if let Some(run) = run {
            if d.items != cfg.adjacent {
                note(
                    &mut root,
                    l.t(
                        "Diese Werte gehören zum letzten übernommenen Stand.",
                        "I risultati si riferiscono agli ultimi dati applicati.",
                    ),
                    true,
                );
            }
            table_view(&mut root, l, run, &mut d.table_filter);
        } else {
            text(
                &mut root,
                l.t(
                    "Die Wärmeverluste erscheinen nach der Berechnung.",
                    "Le dispersioni saranno disponibili dopo il calcolo.",
                ),
            );
        }
        if conflict || d.items != cfg.adjacent {
            let w = (buttons.width() * 0.44).min(149.);
            let accept = boxat(buttons.right() - w, buttons.top(), w, 34.);
            let reset = accept.translate(egui::vec2(-w - 6., 0.));
            if btn(
                ui,
                reset,
                "adj-reset",
                l.t("Verwerfen", "Annulla"),
                "History",
                false,
            ) {
                d.items = cfg.adjacent.clone();
                d.base = Some(cfg.adjacent.clone());
                d.key.clear();
                d.status = None;
            }
            if !conflict
                && matches!(d.status, Some(Ok(_)))
                && d.view == 0
                && btn(
                    ui,
                    accept,
                    "adj-use",
                    l.t("Übernehmen", "Applica"),
                    "Check",
                    true,
                )
            {
                out = Some(d.updated(&cfg));
            }
        }
        let mut title = buttons;
        if conflict || d.items != cfg.adjacent {
            title.max.x -= (buttons.width() * 0.44).min(149.) * 2. + 14.;
        }
        if title.width() > 68. {
            fit(
                ui.painter(),
                title,
                if d.view == 0 {
                    l.t("A.6–A.8   ·   Nebenräume", "A.6–A.8   ·   Locali adiacenti")
                } else {
                    l.t("Wärmeübertragung   ·   T-diff", "Trasmissione   ·   T-diff")
                },
                bold(14.),
                INK,
            );
        }
        out
    }
}
impl Draft {
    fn updated(&self, cfg: &Settings) -> Settings {
        let mut view = cfg.clone();
        view.adjacent = self.items.clone();
        if self.items != cfg.adjacent {
            view.surfaces_confirmed = false;
        }
        view
    }
    fn preview(&mut self, s: &Study, view: &Settings) {
        let key = kh::stamp(&s.project, s.case(), view);
        if self.key == key {
            return;
        }
        self.key = key;
        self.status = Some(
            climate::derive_with(&s.project, s.case(), view)
                .map(|v| (v.totals, v.adjacent))
                .map_err(|e| format!("{e:#}")),
        );
    }
}
fn form(ui: &mut Ui, l: Lang, q: &mut Choice, run: Option<&Run>) {
    if let Ok(Some(value)) = q.factor() {
        pair(
            ui,
            l.t("Temperaturkorrektur", "Coefficiente di temperatura"),
            format!("fi   {}", l.num(value, 5)),
        );
    }
    match q.kind{
        Kind::Individual=>{
            text(ui,"fi = (20 °C − Ti) / (20 °C − Te)");
            for (id,caption,val)in [
                ("ti",l.t("Ti · Nebenraum","Ti · Locale adiacente"),&mut q.temperature),
                ("te",l.t("Te · Außenluft","Te · Aria esterna"),&mut q.outside)]{
              ui.push_id(id,|ui|{
                ui.horizontal_wrapped(|ui|{
                    let mut has=val.is_some();
                    if ui.checkbox(&mut has,caption).changed(){*val=has.then_some(0.);}
                    if let Some(v)=val{ui.add(egui::DragValue::new(v).speed(0.05).min_decimals(1).max_decimals(4).suffix(" °C"));}
                });
              });
            }
            ui.checkbox(&mut q.different_period,l.t("Heizzeit weicht von der Klimazone ab","Periodo di riscaldamento diverso dalla zona climatica"));
        }
        Kind::Occasional=>{
            let kind=run.and_then(|r|r.plan.fields.get(&format!("{OBJECT}!J8"))).and_then(Input::number).unwrap_or_default()as usize;
            if matches!(kind,2|7){
                ui.checkbox(&mut q.renovation,l.t("Sanierung mit Erweiterung","Risanamento con ampliamento"));
            }
            if kind>0&&!q.renovation_allowed(kind){note(ui,l.t("Nur bei Sanierung oder Sanierung mit Erweiterung vorgesehen.","Solo per risanamento, anche con ampliamento."),true);}
            ui.checkbox(&mut q.intermittent,l.t("Keine ständige Belegung und keine Nutzung mit wohnähnlicher Temperatur","Presenza saltuaria e nessun uso a temperatura abitativa"));
            ui.checkbox(&mut q.independent,l.t("Heizkreis unabhängig absperrbar","Circuito di riscaldamento indipendente e intercettabile"));
            text(ui,l.t("Für die Einreichung die Eigentümererklärung per E-Mail und die Fotos von Nutzung und Heizkreis bei den Prüfergebnissen zuordnen.","Allegare alle verifiche l’e-mail del proprietario e le foto dell’uso e del circuito di riscaldamento."));
        }
        Kind::Enclosed=>{
            ui.checkbox(&mut q.eligible,l.t("Weder Garage noch Heizraum. Keine Pflicht zur ständigen natürlichen Lüftung.","Né garage né centrale termica. Nessun obbligo di aerazione naturale permanente."));
            text(ui,l.t("Die Außenflächen und das Bruttovolumen zählen zur Hülle. Die Bruttogeschossfläche entfällt. Beheizte Nettowerte bleiben getrennt.","Si includono le superfici esterne e il volume lordo. Si esclude la superficie lorda. I valori netti riscaldati restano separati."));
        }
        k if k.air()=>note(ui,l.t("Für fi gilt Außenluft. Die Oberflächenwiderstände und den Aufbau in T-diff zusätzlich prüfen.","Per fi valgono le condizioni esterne. Verificare anche le resistenze superficiali e la stratigrafia in T-diff."),true),
        _=>text(ui,l.t("Der Faktor gilt für alle Trennflächen zu diesem Raum einschließlich der zugehörigen Öffnungen.","Il coefficiente vale per tutti gli elementi verso questo locale, incluse le aperture collegate.")),
    }
}
fn table_view(ui: &mut Ui, l: Lang, run: &Run, filter: &mut String) {
    let mut data = run.result.review.partitions.iter().collect::<Vec<_>>();
    data.sort_by_key(|v| (v.link.room.is_none(), v.link.room, v.link.row));
    if data.is_empty() {
        text(
            ui,
            l.t("Keine Bauteile in T-diff.", "Nessun elemento in T-diff."),
        );
        return;
    }
    ui.add(
        egui::TextEdit::singleline(filter)
            .desired_width(229.)
            .hint_text(l.t("Suchen  ·  R1, T-14, F12", "Cerca  ·  R1, T-14, F12")),
    );
    let token = filter.trim().to_lowercase();
    let mut count = 0;
    let mut total = 0.;
    let mut extra = 0.;
    let mut apertures = 0;
    let mut all = true;
    ScrollArea::vertical()
        .id_salt("adjacent-list")
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            for v in data {
                let q = &v.link;
                let name = format!(
                    "{} · {} · F{}",
                    q.room
                        .map(|i| format!("R{i}"))
                        .unwrap_or_else(|| l.t("Modell", "Modello").into()),
                    q.code,
                    q.row
                );
                let doors = run
                    .result
                    .review
                    .transfers
                    .iter()
                    .filter(|o| o.link.buffer && o.link.wall == q.code);
                if !name.to_lowercase().contains(&token)
                    && !doors.clone().any(|o| {
                        format!("{} · I{}", o.link.key, o.link.row)
                            .to_lowercase()
                            .contains(&token)
                    })
                {
                    continue;
                }
                count += 1;
                total += v.watts.unwrap_or_default();
                all &= v.verified;
                let num = |n: Option<f64>, d| n.map(|x| l.num(x, d)).unwrap_or_else(|| "–".into());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(&name)
                            .color(if v.verified { PET } else { RED })
                            .font(bold(13.)),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "{} m² × {} W/(m²K) × {} = {} W/K",
                            num(v.net, 3),
                            num(v.u, 3),
                            num(v.factor, 4),
                            num(v.watts, 4)
                        ))
                        .color(INK),
                    );
                });
                if v.deducted > 0. {
                    text(
                        ui,
                        &format!(
                            "{} {} m² − {} {} m²",
                            l.t("Brutto", "Lorda"),
                            l.num(q.area, 3),
                            l.t("Öffnungen", "Fori"),
                            l.num(v.deducted, 3)
                        ),
                    );
                }
                for o in doors {
                    apertures += 1;
                    extra += o.transmission.unwrap_or_default();
                    all &= o.matched;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(format!("+ {} · I{}", o.link.key, o.link.row))
                                .color(if o.matched { PET } else { RED })
                                .font(bold(13.)),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{} m² × {} W/(m²K) × {} = {} W/K",
                                num(o.area, 3),
                                num(o.u, 3),
                                num(o.factor, 4),
                                num(o.transmission, 4)
                            ))
                            .color(INK),
                        );
                    });
                }
                ui.separator();
            }
            if count == 0 {
                text(
                    ui,
                    l.t("Kein passendes Bauteil.", "Nessun elemento trovato."),
                );
            } else if all {
                pair(
                    ui,
                    l.t("Summe ohne Öffnungen", "Totale al netto delle aperture"),
                    n(l, total, 4, "W/K"),
                );
                if apertures > 0 {
                    pair(ui, l.t("Öffnungen", "Aperture"), n(l, extra, 4, "W/K"));
                    pair(
                        ui,
                        l.t("Einschließlich Öffnungen", "Totale incluse aperture"),
                        n(l, total + extra, 4, "W/K"),
                    );
                }
            }
        });
}
