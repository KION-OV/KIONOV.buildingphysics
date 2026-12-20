use super::*;
use crate::study::Study;
use kh::review::{self, Outcome, Record, Target};
use std::collections::BTreeMap;
mod air;
mod automation;
mod details;
mod drafts;
pub(super) use drafts::Drafts;
mod generator;
mod links;
mod mechanical;
mod mobility;
mod moisture;
mod nature;
mod pressure;
mod sound;
mod status;
mod sun;
mod timber;
mod wood;
pub(super) use generator::form::opt as fer_optional;
pub(super) use sun::tri;
mod supply;

#[derive(Default)]
pub(super) struct ReviewEditor {
    rooms: rooms::LightRooms,
    air: air::Editor,
    details: details::Editor,
    generator: generator::Editor,
    supply: supply::Editor,
    mechanical: mechanical::Editor,
    automation: automation::Editor,
    mobility: mobility::Editor,
    moisture: moisture::Editor,
    sound: sound::Editor,
    pressure: pressure::Editor,
    sun: sun::Editor,
    tab: usize,
    list: status::List,
    focus: Option<String>,
    return_from: Option<usize>,
    draft: Option<review::Audit>,
    edited: Option<drafts::Place>,
    base: String,
    group: usize,
    focus_timber: bool,
    wood: wood::Editor,
    error: String,
    inputs: BTreeMap<String, String>,
    file: Attachment,
}
#[derive(Default)]
pub(crate) struct Attachment {
    #[cfg(not(windows))]
    path: String,
    info: String,
    key: String,
    warning: bool,
}
impl Attachment {
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        key: &str,
        scope: &str,
        cfg: &mut Settings,
    ) -> bool {
        if self.key != key {
            *self = Self {
                key: key.to_owned(),
                ..Default::default()
            };
        }
        let mut changed = false;
        if let Some(list) = cfg.audit.evidence.get_mut(key) {
            let mut remove = None;
            for (i, d) in list.iter().enumerate() {
                text(ui, &d.name);
                if d.scope != scope {
                    note(
                        ui,
                        l.t(
                            "Anderer Projektstand. Datei erneut zuordnen.",
                            "Revisione diversa. Associare di nuovo il documento.",
                        ),
                        true,
                    );
                }
                if row(
                    ui,
                    &format!("kh-proof-{i}"),
                    "Check",
                    l.t("Prüfsumme vergleichen", "Verifica impronta"),
                ) {
                    match d.file() {
                        Ok(_) => {
                            self.info = format!("SHA256 · {}", d.sha256);
                            self.warning = false;
                        }
                        Err(e) => {
                            self.info = e.to_string();
                            self.warning = true;
                        }
                    }
                }
                if row(
                    ui,
                    &format!("kh-detach-{i}"),
                    "minus",
                    l.t("Zuordnung lösen", "Scollega documento"),
                ) {
                    remove = Some(i);
                }
            }
            if let Some(i) = remove {
                list.remove(i);
                changed = true;
            }
            if list.is_empty() {
                cfg.audit.evidence.remove(key);
            }
        }
        #[cfg(not(windows))]
        field(
            ui,
            l.t("Dokumentpfad", "Percorso documento"),
            &mut self.path,
        );
        if row(
            ui,
            "kh-attach",
            "Plus",
            l.t("Beleg zuordnen", "Associa documento"),
        ) {
            #[cfg(windows)]
            let file = rfd::FileDialog::new()
                .add_filter(
                    l.t("Nachweise", "Documenti"),
                    &[
                        "pdf", "dwg", "dxf", "xlsx", "p7m", "docx", "doc", "odt", "png", "jpeg",
                        "jpg", "tiff", "tif", "csv",
                    ],
                )
                .pick_file();
            #[cfg(not(windows))]
            let file = Some(self.path.trim().trim_matches('"'))
                .filter(|s| !s.is_empty() && !s.starts_with("//") && !s.contains("://"))
                .map(PathBuf::from);
            if let Some(file) = file {
                if !kh::application::valid_type(key, file.to_string_lossy().as_ref()) {
                    self.info = l
                        .t(
                            "Dateityp für diesen Nachweis prüfen.",
                            "Verificare il tipo di file per questo allegato.",
                        )
                        .to_owned();
                    self.warning = true;
                    return false;
                }
                match Record::import(&file, scope) {
                    Ok(record) => {
                        let records = cfg.audit.evidence.entry(key.to_string()).or_default();
                        records.retain(|d| d.sha256 != record.sha256);
                        records.push(record);
                        changed = true;
                        self.info.clear();
                    }
                    Err(e) => {
                        self.info = e.to_string();
                        self.warning = true;
                    }
                }
            }
        }
        if !self.info.is_empty() {
            note(ui, &self.info, self.warning);
        }
        text(
            ui,
            l.t(
                "Eine Kopie bleibt lokal. Die Zuordnung bestätigt nur Datei und Projektstand.",
                "Una copia resta in locale. Il collegamento conferma solo file e revisione.",
            ),
        );
        changed
    }
}
impl ReviewEditor {
    pub(super) fn invalidate(&mut self) {
        self.rooms.invalidate();
        self.wood = Default::default();
        self.air = Default::default();
        self.details = Default::default();
        self.generator = Default::default();
        self.supply = Default::default();
        self.mechanical.clear();
        self.automation = Default::default();
        self.mobility = Default::default();
        self.moisture = Default::default();
        self.sound = Default::default();
        self.pressure = Default::default();
        self.sun = Default::default();
        self.draft = None;
        self.edited = None;
        self.inputs.clear();
        self.error.clear();
        self.focus = None;
        self.list = Default::default();
        self.return_from = None;
    }
    fn content(
        &mut self,
        ui: &mut Ui,
        mut r: Rect,
        l: Lang,
        s: &Study,
        run: &Run,
        destination: &mut usize,
        mut cfg: Settings,
    ) -> Option<Settings> {
        let page = *destination;
        let technical = page == 19;
        let traffic = page == 22;
        let occupied = kh::adjacent::occupied(s.case(), &cfg);
        let measured = run.plan.voids.adjust(&occupied);
        let report = &run.result.review;
        let mut next = None;
        let header = boxat(r.left(), r.top(), r.width(), 37.);
        let mut toolbar = sub(ui, header, "kh-rules-header");
        let compact = header.width() < 765.;
        if traffic {
            self.mobility.header(&mut toolbar, l);
        } else if technical {
            self.generator.header(&mut toolbar, l);
        } else if chip(
            &mut toolbar,
            &[
                if compact {
                    l.t("Prüfung", "Verifiche")
                } else {
                    l.t("Prüfergebnis", "Verifiche")
                },
                if compact {
                    l.t("Ansatz", "Ipotesi")
                } else {
                    l.t("Annahmen", "Ipotesi")
                },
                if compact {
                    l.t("Werte", "Misure")
                } else {
                    l.t("Messwerte", "Misure")
                },
                if compact {
                    l.t("Licht", "Luce")
                } else {
                    l.t("Tageslicht", "Luce naturale")
                },
                if compact {
                    l.t("Raumluft", "Aria")
                } else {
                    l.t("Raumluft", "Aria interna")
                },
                l.t("Schall", "Acustica"),
                "BDT",
                if compact {
                    l.t("Sonne", "Sole")
                } else {
                    l.t("Sonnenschutz", "Schermature")
                },
                l.t("Details", "Nodi"),
                l.t("Feuchte", "Umidità"),
            ],
            &mut self.tab,
            "kh-rules-choice",
        ) {
            self.focus = None;
        }
        r.min.y += 46.;
        if self.focus.is_none() || self.return_from.is_some_and(|p| p!=page) {
            self.return_from=None;
        }
        if self.return_from == Some(page) {
            let mut back = sub(ui, boxat(r.left(),r.top(),r.width(),34.), "kh-rule-back");
            if row(&mut back, "kh-rule-source", "back", l.t("Zurück zum Prüfpunkt", "Torna alla verifica")) {
                self.return_from=None;
                self.tab=0;
                *destination=10;
                ui.ctx().request_repaint();
                return None;
            }
            r.min.y+=39.;
        }
        if !traffic && !technical && self.tab == 3 {
            let draft = self.draft.get_or_insert_with(|| cfg.audit.clone());
            let apply = self.rooms.page(ui, r, l, &measured, run, &cfg, draft);
            if self.rooms.reset {
                self.invalidate();
                return None;
            }
            if apply {
                if !self.sun.ready() {
                    self.tab = 7;
                    return None;
                }
                if !self.pressure.ready() {
                    self.tab = 6;
                    return None;
                }
                if !self.sound.ready() {
                    self.tab = 5;
                    return None;
                }
                if !self.air.ready() {
                    self.tab = 4;
                    return None;
                }
                if !self.error.is_empty() || draft.validate().is_err() {
                    self.tab = 2;
                    return None;
                }
                cfg.audit = draft.clone();
                return Some(cfg);
            }
            return None;
        }
        if !traffic && !technical && self.tab == 0 {
            if let Some(item) = report
                .checks
                .iter()
                .find(|q| Some(&q.id) == self.focus.as_ref())
            {
                panel(ui.painter(), r);
                let mut form = sub(ui, r.shrink(16.), "kh-rule-detail");
                ScrollArea::vertical()
                    .id_salt("verify-137")
                    .show(&mut form, |ui| {
                        if row(
                            ui,
                            "kh-rules-all",
                            "back",
                            l.t("Zurück zur Liste", "Torna all’elenco"),
                        ) {
                            self.focus = None;
                        }
                        heading(ui, item.label(l));
                        pair(ui, l.t("Prüfstatus", "Stato della verifica"), item.outcome.label(l));
                        if let Some(q) = run.result.cooling_check().filter(|q| q.item.id == item.id) {
                            text(ui, &q.summary(l));
                            note(ui, q.explanation(l), q.needs_review());
                        } else if !item.value.trim().is_empty() && item.value != "–" {
                            text(ui, &item.value);
                        }
                        let source = match item.source.as_str() {
                            "1367" => "KlimaHaus Nature 2026",
                            "1265" | "62025" => "DLH 6/2025",
                            "province" => l.t("Rechtslage Südtirol", "Normativa Alto Adige"),
                            "fer" => "D.Lgs. 199/2021 · III",
                            "32026" | "320261" => "DLH 32/2026",
                            "1327" => l.t("Anlage 8", "Allegato 8"),
                            "1045" => l.t("Richtlinie Luftdichtheit", "Direttiva tenuta all’aria"),
                            _ => "KlimaHaus",
                        };
                        pair(ui, source, &item.section);
                        if row(
                            ui,
                            "kh-copy-rule",
                            "FileText",
                            l.t("Quellenlink kopieren", "Copia link alla fonte"),
                        ) {
                            if let Some(url) = review::source_url(&item.source) {
                                ui.ctx().copy_text(url.into());
                            }
                        }
                        if let Some(link) = links::Destination::find(&item.id, report)
                            && row(ui, "kh-rule-input", "Pencil", link.label(l))
                            && let Some(target) = self.follow(link, s, &cfg)
                        {
                            *destination=target;
                            ui.ctx().request_repaint();
                            return;
                        }
                        heading(ui, l.t("Belege", "Documenti"));
                        if self.edited.is_some() {
                            note(ui, l.t(
                                "Anforderungen vor der Belegzuordnung übernehmen oder verwerfen.",
                                "Prima di associare un documento applicare o annullare le modifiche ai requisiti.",
                            ), true);
                        } else if self.file.show(ui, l, &item.id, &report.scope, &mut cfg) {
                            next = Some(cfg.clone());
                        }
                    });
            } else {
                let target = match cfg.audit.target {
                    Target::Renovation => "KlimaHaus R",
                    Target::Nature => "Nature 2026",
                    Target::Automatic => l.t("Laut Projekt", "Da progetto"),
                };
                let totals = report.status();
                summary(
                    ui,
                    &mut r,
                    &[
                        (l.t("Prüfumfang", "Ambito"), target.into()),
                        (l.t("Verfehlt", "Non conformi"), totals.failed.to_string()),
                        (l.t("Offen", "Aperte"), totals.open().to_string()),
                    ],
                );
                if let Some(id) = self.list.show(ui, r, l, report, totals) {
                    self.focus = Some(id);
                }
            }
        } else {
            panel(ui.painter(), r);
            let mut form = sub(ui, r.shrink(14.), "kh-137-criteria");
            let draft = self.draft.get_or_insert_with(|| cfg.audit.clone());
            let mut dirty = draft != &cfg.audit;
            let mut scroll = ScrollArea::vertical()
                .id_salt(("kh-137-rules-edit",page,self.tab,self.generator.page,self.details.page,self.details.overview_key()))
                .auto_shrink([false,false]);
            if self.tab==1 && self.group==4 && std::mem::take(&mut self.wood.scroll) {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            if self.tab == 8 && std::mem::take(&mut self.details.start_at_top) {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            scroll.show(&mut form,|ui|{
                let before=draft.measures.clone();
                if traffic{self.mobility.show(ui,l,draft,run,&cfg);}else if technical&&self.generator.page==6{self.automation.show(ui,l,draft,run,&cfg);}else if technical&&self.generator.page==5 {self.mechanical.show(ui,l,&measured,draft,run,&cfg);}else if technical&&self.generator.page==4 {self.supply.show(ui,l,draft,run,&cfg);}else if technical{ self.generator.show(ui,l,draft,run,&cfg); }else if self.tab==9 {self.moisture.show(ui,l,draft,run,&cfg);}else if self.tab==8 {self.details.show(ui,l,&kh::adjacent::thermal(s.case(),&cfg),&cfg,draft,run);}else if self.tab==7 {self.sun.show(ui,l,draft,s,run,&cfg);}else if self.tab==6 {self.pressure.show(ui,l,draft,&measured,run);}else if self.tab==5 {self.sound.show(ui,l,draft,&measured,run);}else if self.tab==4 { self.air.show(ui,l,draft,&measured,run); }else if self.tab==1 && self.group==4 && self.wood.active {
                    self.wood.show(ui,l,s,draft,run,&cfg);
                }else{
                heading(ui,l.t("Prüfumfang","Ambito di verifica"));
                ui.horizontal_wrapped(|ui|{
                    for (target,name) in [(Target::Automatic,l.t("Laut Projekt","Da progetto")),(Target::Renovation,"KlimaHaus R"),(Target::Nature,"Nature 2026")]{
                        if ui.selectable_value(&mut draft.target,target,name).changed(){self.group=target as usize;}
                    }
                });
                text(ui,l.t("Die Auswahl prüft die bestehende Berechnung. Die Eingriffsart im Projekt wird separat festgelegt.","La scelta verifica il calcolo esistente. Il tipo di intervento si imposta nel progetto."));
                ui.add_space(8.);
                chip(ui,&[l.t("Südtirol","Alto Adige"),"KlimaHaus R","Nature",l.t("Staat","Stato"),"Bonus"],&mut self.group,"kh-137-groups");
                ui.add_space(8.);
                if self.tab==1{
                    use review::{Intervention,Bonus,Existing};
                    if matches!(self.group,0|3|4){
                        ui.horizontal_wrapped(|ui|{
                            text(ui,l.t("Antragsdatum","Data della domanda"));
                            ui.add(egui::TextEdit::singleline(&mut draft.legal.application).hint_text(l.t("JJJJ-MM-TT","AAAA-MM-GG")).char_limit(10).desired_width(140.));
                        });
                    }
                    if self.group==3{
                        heading(ui,l.t("Staatliche Einstufung","Classificazione nazionale"));
                        egui::ComboBox::from_id_salt("kh-fer").width(ui.available_width()-12.).selected_text(draft.legal.intervention.label(l)).show_ui(ui,|ui|{
                            for v in [Intervention::Unspecified,Intervention::New,Intervention::First,Intervention::Second,Intervention::Plant,Intervention::Other]{
                                ui.selectable_value(&mut draft.legal.intervention,v,v.label(l));
                            }
                        });
                        text(ui,l.t("Maßgeblich ist die Deckung je Energiedienst. Anteile unter Messwerte eintragen.","Inserire le quote per servizio energetico nella scheda Misure."));
                    }
                    if self.group==4{
                        heading(ui,l.t("Energiebonus","Bonus energia"));
                        ui.horizontal_wrapped(|ui|{
                            egui::ComboBox::from_id_salt("kh-bonus").width(208.).selected_text(draft.legal.bonus.label(l)).show_ui(ui,|ui|{
                                for v in [Bonus::None,Bonus::Nature,Bonus::Timber,Bonus::Existing]{
                                    ui.selectable_value(&mut draft.legal.bonus,v,v.label(l));
                                }
                            });
                            if draft.legal.bonus==Bonus::Existing{
                                egui::ComboBox::from_id_salt("kh-existing").width(190.).selected_text(draft.legal.existing.label(l)).show_ui(ui,|ui|{
                                    for v in [Existing::Unspecified,Existing::Before2005,Existing::C,Existing::B,Existing::A]{
                                        ui.selectable_value(&mut draft.legal.existing,v,v.label(l));
                                    }
                                });
                            }
                        });
                        if draft.legal.bonus==Bonus::Timber || cfg.application.code==Some(kh::application::Code::N3H) {
                            if std::mem::take(&mut self.focus_timber) {
                                ui.scroll_to_cursor(Some(egui::Align::Min));
                            }
                            if row(ui,"kh-wood","Pencil",l.t("Holzmengen prüfen","Verifica quantità di legno")) {
                                self.wood.start();
                            }
                            timber::draw(ui, l, draft, run, cfg.surfaces_confirmed);
                        }
                    }
                    if self.group==2{
                        nature::radon(ui,l,s,&mut draft.radon);
                        heading(ui,l.t("Raumluft und Tageslicht","Aria interna e luce naturale"));
                    }
                    for f in review::facts().iter().filter(|x|x.group==self.group){
                        let mut v=draft.has(f.id);
                        if ui.checkbox(&mut v,l.t(f.de,f.it)).changed(){
                            if v{draft.facts.insert(f.id.into());}else{draft.facts.remove(f.id);}
                        }
                    }
                }else{
                    for f in review::measures().iter().filter(|x|x.group==self.group){
                        if f.id=="wood_area" && std::mem::take(&mut self.focus_timber) {
                            ui.scroll_to_cursor(Some(egui::Align::Min));
                        }
                        let air=matches!(f.id,"vent_ref"|"vent_max");
                        let units=if air{review::ventilation::UNITS}else{1};
                        for i in 0..units {
                        let id=review::ventilation::name(f.id,i);
                        if i>0&&!review::ventilation::active(&run.plan,i)&&draft.value(&id).is_none(){continue}
                        let buf=self.inputs.entry(id.clone()).or_insert_with(||draft.value(&id).map(|v|v.to_string().replace('.',",")).unwrap_or_default());
                        let label=if air{format!("{} {} · {}",l.t("Gerät","Unità"),i+1,f.label(l))}else{f.label(l).to_string()};
                        ui.push_id(id,|ui|ui.horizontal(|ui|{
                            let w=(ui.available_width()-182.).max(60.);
                            ui.add_sized([w,30.],egui::Label::new(egui::RichText::new(&label).font(font(13.)).color(DIM)).truncate()).on_hover_text(&label);
                            if ui.add(egui::TextEdit::singleline(buf).char_limit(20).desired_width(86.).hint_text("–")).changed(){
                                dirty=true;
                            }
                            text(ui,if f.unit=="n"{""}else{f.unit});
                        }));
                        }
                    }
                }
                }
                self.inputs.retain(|id,_|draft.measures.get(id)==before.get(id));
                dirty|=draft!=&cfg.audit;
                let mut invalid=None;
                for (id,buf) in &self.inputs{
                    let n=buf.trim().replace(',',".");
                    if n.is_empty(){draft.measures.remove(id);}
                    else if let Ok(n)=n.parse::<f64>(){draft.measures.insert(id.clone(),n);}
                    else{invalid=Some(id.clone());}
                }
                if let Some(id)=invalid{self.error=format!("{} · {id}",l.t("Wert prüfen","Verificare il valore"));}
                else if !self.sun.ready(){self.error=l.t("Sonnenschutz prüfen","Verificare le schermature").into();}
                else if !self.pressure.ready(){self.error=l.t("Drucktest prüfen","Verificare la prova di tenuta").into();}
                else if !self.sound.ready(){self.error=l.t("Schallmesswerte prüfen","Verificare le misure acustiche").into();}
                else if !self.rooms.ready(){self.error=l.t("Tageslichtwerte prüfen","Verificare i valori di luce naturale").into();}
                else if !self.air.ready(){self.error=l.t("Raumluftwerte prüfen","Controllare le misure dell’aria").into();}
                else{self.error=draft.validate().err().map(|e|e.to_string()).unwrap_or_default();}
                if !self.error.is_empty(){note(ui,&self.error,true);}
                if dirty||*draft!=cfg.audit||!self.error.is_empty(){
                    ui.add_space(7.);
                    if self.error.is_empty()&&action(ui,"kh-rules-apply",l.t("Übernehmen und prüfen","Applica e verifica"),"Check",true){
                        cfg.audit=draft.clone();next=Some(cfg.clone());self.tab=0;
                    }
                    if row(ui,"kh-rules-reset","History",l.t("Änderungen verwerfen","Annulla modifiche")){*draft=cfg.audit.clone();self.inputs.clear();self.error.clear();self.air=Default::default();self.sound=Default::default();self.pressure=Default::default();self.sun=Default::default();self.details=Default::default();self.generator=Default::default();self.supply=Default::default();self.mechanical.clear();self.automation=Default::default();self.mobility=Default::default();self.moisture=Default::default();self.rooms.invalidate();self.wood=Default::default();}
                }
            });
        }
        next
    }
}
