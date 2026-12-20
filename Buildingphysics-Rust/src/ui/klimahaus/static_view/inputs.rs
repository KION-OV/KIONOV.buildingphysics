use super::*;
mod balcony;
mod drafts;
mod elevation;
mod finder;
mod measurements;
mod phases;
mod usage;
use crate::study::Study;
use kionov_rechenblatt::{Control, Key, Value};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Editor {
    sheet: String,
    balcony: bool,
    search: String,
    filled: bool,
    keys: Vec<Key>,
    selected: Option<Key>,
    text: String,
    text_type: bool,
    value: Option<Input>,
    query: String,
    choices: Option<Job<Vec<(Input, String)>>>,
    options: Option<Vec<(Input, String)>>,
    message: String,
    site: Option<Job<(Locations, Option<f64>)>>,
    weather: Option<Job<(String, kh::climate::Source)>>,
    places: Option<(Locations, Option<f64>)>,
    location_query: String,
    finder: finder::Finder,
    drafts: drafts::Drafts,
    phase: phases::Panel,
    error: String,
}
type Locations = BTreeMap<&'static str, Vec<(usize, String)>>;
fn localized<'a>(l: Lang, addr: &str, i: usize, base: &'a str) -> &'a str {
    if l == Lang::It || i == 0 {
        return base;
    }
    let labels: &[&str] = match addr {
        "I15" => &[
            "Italien nach Provinz",
            "Südtirol",
            "Friaul-Julisch Venetien",
            "Eigene Klimadaten",
        ],
        "I6" if i <= 16 => return kh::methods::assumptions::use_name(Some(i), l),
        "I7" => &[
            "Leichtbau",
            "Mittelschwerer Holzbau",
            "Mittelschwere Bauweise",
            "Schwerbau",
        ],
        "I8" => &["Anlagen erneuert", "Keine Erneuerung der Anlagen"],
        "J8" => &[
            "Neubau",
            "Erweiterung",
            "Größere Renovierung über 25 %",
            "Renovierung bis 25 % ohne Fenster",
            "Bestand",
            "Neubau Nature",
            "Erweiterung mit Energiebonus",
            "Größere Renovierung über 50 %",
        ],
        _ => return base,
    };
    labels.get(i - 1).copied().unwrap_or(base)
}
fn object(addr: &str) -> String {
    format!("{OBJECT}!{addr}")
}
pub(super) fn choices(
    e: &mut kionov_rechenblatt::Calculation<'_>,
    k: Key,
    control: Control,
) -> anyhow::Result<Vec<(Input, String)>> {
    let mut list = Vec::new();
    for (i, opt) in e.options(k)?.into_iter().enumerate() {
        if matches!(opt, Value::Empty | Value::Error(_)) || opt.to_string().trim().is_empty() {
            continue;
        }
        let label = opt.to_string();
        let v = if control == Control::Dropdown {
            Input::from(i + 1)
        } else {
            Input::from_value(opt)?
        };
        list.push((v, label));
    }
    Ok(list)
}
pub(super) fn projected(k: Key, t: &Template, from: Option<&Run>, settings: &Settings) -> Input {
    let key = t.book.label(k);
    if let Some(v) = settings.fields.get(&key)
        && !matches!(origin(&key, from), "district" | "solar")
    {
        return v.clone();
    }
    let mut v = from.and_then(|r| r.plan.fields.get(&key)).cloned();
    // In a demonstration the original COP/GUE may come from the example.
    // Show it before the explicitly selected reduction, just like a user entry.
    if origin(&key, from) == "generator" {
        if let Some(Input::Number(x)) = &mut v {
            *x /= 0.70;
        }
    }
    v.unwrap_or_else(|| Input::from_value(t.book.stored(k)).unwrap_or(Input::Blank))
}
pub(super) fn origin<'a>(name: &str, from: Option<&'a Run>) -> &'a str {
    from.and_then(|r| r.plan.origins.get(name))
        .map_or("", String::as_str)
}
pub(super) fn origin_name(l: Lang, tag: &str) -> &'static str {
    match tag {
        "user" => l.t("Eingabe", "Input"),
        "generator" => l.t(
            "Hersteller vor 30 % Abzug",
            "Produttore, prima del taglio del 30 %",
        ),
        "mobility" => l.t("Mobilität", "Mobilità"),
        "solar" => l.t("Dachbelegung", "Disposizione sul tetto"),
        "district" => l.t("Fernwärmenetz", "Rete di teleriscaldamento"),
        "mechanical" => l.t("Lüftungsprüfung", "Verifica VMC"),
        "pressure" => l.t("Luftdichtheitsmessung", "Misura di tenuta"),
        "sun" => l.t("Sonnenschutz", "Schermature"),
        "soil" => l.t("Erdreich", "Terreno"),
        "a11" => l.t("Wärmebrücken · A.11", "Ponti termici · A.11"),
        "opaque" => l.t("Wände und Dach", "Pareti e coperture"),
        "example" => l.t("Beispiel", "Esempio"),
        "model" => l.t("Modell", "Modello"),
        "model-amount" => l.t("Modellmenge", "Quantità di progetto"),
        "type" => l.t("Bauteiltyp", "Tipo"),
        "project" => l.t("Projekt", "Progetto"),
        "material" => l.t("Aufbau", "Stratigrafia"),
        "environment" => l.t("Umweltdaten", "Dati ambientali"),
        "contour" => l.t("Kontur", "Contorno"),
        _ => l.t("Vorlage", "Modello base"),
    }
}
fn caption(k: Key, t: &Template, l: Lang) -> String {
    let sheet = t.book.sheets()[k.sheet as usize].as_str();
    if sheet == kh::balcony::SHEET {
        return balcony::caption(k, l);
    }
    let label = match (sheet, k.address().as_str()) {
        (OBJECT, "I6") => l.t("Nutzung", "Destinazione d’uso"),
        (OBJECT, "I7") => l.t("Bauweise", "Tipo di costruzione"),
        (OBJECT, "I8") => l.t("Anlagenerneuerung", "Rinnovamento degli impianti"),
        (OBJECT, "J8") => l.t("Eingriffsart", "Tipo di intervento"),
        (OBJECT, "J6") => l.t("Öffentliches Gebäude", "Edificio pubblico"),
        (OBJECT, "F9") => l.t("Bruttogeschossfläche in m²", "Superficie lorda in m²"),
        (OBJECT, "F10") => l.t("Nettogeschossfläche in m²", "Superficie netta in m²"),
        (OBJECT, "F11") => l.t("Bruttovolumen in m³", "Volume lordo in m³"),
        (OBJECT, "F12") => l.t("Nettovolumen in m³", "Volume netto in m³"),
        (OBJECT, "F13") => l.t("Personen", "Persone"),
        (OBJECT, "I15") => l.t("Gebiet", "Zona"),
        (OBJECT, "I16") => l.t("Provinz", "Provincia"),
        (OBJECT, "I17") => l.t("Gemeinde", "Comune"),
        (OBJECT, "G18") => l.t(
            "Höhendifferenz zum Gemeindeamt in m",
            "Differenza di quota rispetto al municipio in m",
        ),
        (kh::SOLAR, "L35") => l.t("Photovoltaik aktiv", "Fotovoltaico attivo"),
        (kh::SOLAR, "G40") => l.t("Modulfläche in m²", "Superficie dei moduli in m²"),
        (kh::SOLAR, "G41") => l.t("Modulwirkungsgrad in %", "Efficienza moduli in %"),
        (kh::SOLAR, "G42") => l.t("Spitzenleistung in kWp", "Potenza di picco in kWp"),
        (kh::SOLAR, "G43") => l.t("Ausrichtung in °", "Orientamento in °"),
        (kh::SOLAR, "G44") => l.t("Neigung in °", "Inclinazione in °"),
        (kh::HEAT, "L114") => l.t("Wärmepumpe aktiv", "Pompa di calore attiva"),
        (kh::HEAT, "J118") => l.t("Deckungsanteil Heizung", "Quota riscaldamento"),
        (kh::HEAT, "J119") => l.t("Deckungsanteil Warmwasser", "Quota acqua calda"),
        (kh::AIR, "G13") => l.t("Luftvolumenstrom in m³/h", "Portata d’aria in m³/h"),
        (kh::AIR, "G14") => l.t("Wärmerückgewinnung in %", "Recupero di calore in %"),
        (kh::AIR, "G19") => l.t("Betriebsstunden pro Tag", "Ore di esercizio al giorno"),
        _ => "",
    };
    if !label.is_empty() {
        return label.into();
    }
    // Use only visible constant labels in the local document, never a cached formula result.
    let mut candidates = Vec::new();
    for col in 1..k.col.min(12) {
        candidates.push(Key { col, ..k });
    }
    for row in (k.row.saturating_sub(12).max(1)..k.row).rev() {
        candidates.push(Key { row, ..k });
    }
    for key in candidates {
        if !t.book.is_formula(key) && !t.book.editable(key) {
            if let Value::Text(s) = t.book.stored(key) {
                let item = s.trim().trim_end_matches(':');
                if item.chars().count() > 2 && item.len() < 150 {
                    return item.replace('\n', " ");
                }
            }
        }
    }
    l.t("Eingabe", "Input").into()
}
fn assembly_type(
    ui: &mut Ui,
    draft: &mut Settings,
    id: String,
    boundary: kh::boundary::Boundary,
    l: Lang,
) {
    let k = boundary.key(&id);
    let selected = draft.types.get(&k).copied();
    let name = selected
        .map(|v| kh::boundary::title(v, l))
        .unwrap_or_else(|| l.t("Typ bestätigen", "Confermare il tipo"));
    let caption = format!("{} · {id}", boundary.title(l));
    let width = ui.available_width();
    let stack = width < 410.;
    let (r, _) = ui.allocate_exact_size(
        egui::vec2(width, if stack { 56. } else { 31. }),
        egui::Sense::hover(),
    );
    let label_width = if stack {
        width
    } else {
        (width * 0.43).min(277.)
    };
    let label = boxat(
        r.left(),
        r.top(),
        label_width,
        if stack { 22. } else { 30. },
    );
    fit(ui.painter(), label, &caption, font(14.), INK);
    ui.interact(
        label,
        ui.id().with(("kh-wall-id", &k)),
        egui::Sense::hover(),
    )
    .on_hover_text(&caption);
    let x = if stack { r.left() } else { label.right() + 10. };
    let mut slot = sub(
        ui,
        boxat(x, r.bottom() - 31., (r.right() - x).max(28.), 31.),
        ("kh-assignment", &k),
    );
    ComboBox::from_id_salt(("kh-types", &k))
        .width((slot.available_width() - 2.).max(26.))
        .truncate()
        .selected_text(name)
        .show_ui(&mut slot, |ui| {
            let locked = draft.cladding.get(&k).is_some_and(|x| !x.empty());
            for &code in boundary.choices() {
                ui.add_enabled_ui(!locked || kh::cladding::ventilated(code), |ui| {
                    if ui
                        .selectable_label(selected == Some(code), kh::boundary::title(code, l))
                        .clicked()
                    {
                        draft.types.insert(k.clone(), code);
                    }
                });
            }
        })
        .response
        .on_hover_text(name);
}
impl Editor {
    pub(super) fn pending(&self, study: &Study) -> (String, Option<usize>) {
        self.drafts.pending(study)
    }

    pub(super) fn close_finder(&mut self) -> bool {
        self.finder.close()
    }

    pub(super) fn invalidate(&mut self) {
        self.finder.close();
        self.location_query.clear();
        self.selected = None;
        self.keys.clear();
        self.phase = Default::default();
        self.choices = None;
        self.options = None;
        self.site = None;
        self.weather = None;
        self.places = None;
        self.error.clear();
        self.message.clear();
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        l: Lang,
        t: Arc<Template>,
        from: Option<&Run>,
        settings: Settings,
        page: usize,
        study: &Study,
    ) -> Option<Settings> {
        let mut next = None;
        panel(ui.painter(), r);
        let mut ui = sub(ui, r.shrink2(egui::vec2(16., 10.)), ("kh-137-editor", page));
        let base = from.map(|r| &r.plan.fields).unwrap_or(&settings.fields);
        if page == 6 {
            return self.fields(&mut ui, l, t, from, settings);
        }
        let form = self.drafts.get(study, &settings, page);
        if form.base != settings {
            note(&mut ui,l.t("Die gespeicherten Angaben haben sich geändert. Dieser Entwurf beruht auf dem früheren Stand.","I dati salvati sono cambiati. La bozza si basa sulla versione precedente."),true);
            if row(
                &mut ui,
                "kh-measures-conflict",
                "History",
                l.t(
                    "Entwurf verwerfen und aktuellen Stand laden",
                    "Annulla bozza e carica dati attuali",
                ),
            ) {
                form.reset(&settings);
                self.places = None;
            }
            return None;
        }
        let clean = !form.changed();
        let draft = &mut form.data;
        let mut apply = false;
        if page == 7 {
            form.dimensions.nav(&mut ui, l);
        }
        let kind = kh::usage::Kind::from_code(usage::code(&draft.fields, base));
        if page == 5
            && let Some(k) = kind
        {
            if form.usage.open {
                ui.horizontal(|ui| {
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(106., 31.), egui::Sense::hover());
                    if btn(
                        ui,
                        r,
                        "kh-usage-back",
                        l.t("Zurück", "Indietro"),
                        "back",
                        false,
                    ) {
                        form.usage.open = false;
                    }
                    heading(ui, l.t("Nutzung und Warmwasser", "Utilizzo e acqua calda"));
                });
                ui.add_space(4.);
            } else {
                let title = l.t("Monatsnutzung und Warmwasser", "Uso mensile e acqua calda");
                if row(
                    &mut ui,
                    "kh-usage-months",
                    "Calendar",
                    &format!("{title} · {}", k.first(l)),
                ) {
                    form.usage.open = true;
                }
            }
        }
        let monthly = page == 5 && form.usage.open && kind.is_some();
        let measures = page == 7 && form.dimensions.tab == 1;
        let scroll_h = if page == 5 && !clean {
            (ui.available_height() - 49.).max(60.)
        } else {
            ui.available_height()
        };
        ScrollArea::vertical().max_height(scroll_h).id_salt(("kh-137-form",page,measures,monthly,study.selected)).auto_shrink([false,false]).show(&mut ui,|ui|{
            if monthly&&let Some(k)=kind{
                let saved=if clean{from}else{None};
                form.usage.draw(ui,l,k,draft,saved);
            }else if measures {
                form.dimensions.draw(ui,l,study,draft);
            } else if page==5{
                heading(ui,l.t("Projekt in ProCasaClima","Progetto in ProCasaClima"));
                let id=format!("{}!E13",kh::GENERAL);
                let mut title=draft.fields.get(&id).or_else(||base.get(&id)).map(Input::display).unwrap_or_default();
                text(ui,l.t("Name dieser Variante im Launcher · E13","Nome della variante nel launcher · E13"));
                if ui.add(egui::TextEdit::singleline(&mut title).desired_width(f32::INFINITY).char_limit(180)).changed(){
                    draft.fields.insert(id.clone(), Input::Text(title.clone()));
                }
                if !kh::launch_name(&title) {
                    note(ui,l.t("Eindeutigen Dateinamen ohne Sonderzeichen wählen.","Scegliere un nome di file univoco senza caratteri speciali."),true);
                }
                if draft.fields.contains_key(&id)&&row(ui,"kh-137-title-reset","Undo",l.t("Projektnamen ableiten","Ricava nome dal progetto")){
                    draft.fields.remove(&id);
                }
                if let Some(selected)=self.finder.show(ui,l,&t) {
                    let current=|cell:&str|draft.fields.get(&object(cell)).or_else(||base.get(&object(cell))).and_then(Input::number);
                    let same=current("I15")==Some(f64::from(selected.group))
                        && current("I17")==Some(f64::from(selected.town_index))
                        && selected.province_index.is_none_or(|i|current("I16")==Some(i.into()));
                    if !same {
                        if let Err(e)=selected.select(draft){
                            self.error=e.to_string();
                        }else{
                            self.places=None;
                            self.site=None;
                            self.location_query.clear();
                            ui.ctx().request_repaint();
                        }
                    }
                }
                if let Some(res)=poll(ui,&mut self.site){
                    match res{
                        Ok(v)=>self.places=Some(v),
                        Err(e)=>{self.places=Some((BTreeMap::new(),None));self.error=e}
                    }
                }
                if self.places.is_none()&&self.site.is_none(){
                    let mut fields=base.clone();
                    fields.extend(draft.fields.clone());
                    let book=t.clone();
                    match work(move||{
                        let mut e=book.evaluate(&fields)?;
                        let mut map=Locations::new();
                        for addr in ["I15","I16","I17","I6","I7","J8","I8"]{
                            let opts=e.options(book.book.key(OBJECT,addr)?)?;
                            let data=opts.into_iter().enumerate().filter_map(|(i,v)|match v{
                                Value::Text(t) if !t.trim().is_empty()=>Some((i+1,t.to_string())),
                                Value::Number(n) if n!=0.=>Some((i+1,n.to_string())),
                                _=>None,
                            }).collect();
                            map.insert(addr,data);
                        }
                        let h=e.value(book.book.key(OBJECT,"F18")?).number();
                        let _=book.directory();
                        Ok((map,h))
                    }){
                        Ok(job)=>{self.site=Some(job);ui.ctx().request_repaint();}
                        Err(e)=>self.error=e
                    }
                }
                let mut refresh=false;
                if let Some((locations,height))=&self.places{
                    for addr in ["I15","I16","I17","G18","I6","I7","J8","I8","J6","F13"]{
                        let get=|addr:&str|match draft.fields.get(&object(addr)).or_else(||base.get(&object(addr))){
                            Some(v)=>v.number(),
                            None=>t.book.key(OBJECT,addr).ok().and_then(|k|t.book.stored(k).number())
                        };
                        if addr=="I16"&&get("I15")!=Some(1.){continue}
                        if addr=="I8"&&!matches!(get("J8"),Some(2.|3.|4.|5.|7.|8.)){continue}
                        let Ok(k)=t.book.key(OBJECT,addr)else{continue};
                        if addr=="I6"{heading(ui,l.t("Gebäudenutzung","Uso dell’edificio"));}
                        let label=caption(k,&t,l);
                        let last=get(addr);
                        if addr=="J6"{
                            let mut active=matches!(projected(k,&t,from,draft),Input::Flag(true));
                            if ui.checkbox(&mut active,label).changed(){draft.fields.insert(object(addr),active.into());}
                            continue
                        }
                        if addr=="G18"{
                            if get("I17").is_none(){
                                text(ui,l.t("Zuerst die Gemeinde auswählen.","Selezionare prima il comune."));
                                continue;
                            }
                            let offset=draft.fields.get(&object(addr)).or_else(||base.get(&object(addr))).and_then(Input::number);
                            if let Some(value)=elevation::edit(ui,l,*height,offset){
                                draft.fields.insert(object(addr),value);
                            }
                            text(ui,l.t("Die App zieht die Bezugshöhe des Ortes von der Seehöhe am Gebäude ab. Nach einem Ortswechsel die Höhe erneut angeben.","L’app trasferisce la quota dell’edificio meno la quota del comune. Dopo un cambio di località indicare di nuovo la quota."));
                            heading(ui,l.t("Stundenwerte für die Jahresbilanz","Dati orari per il bilancio annuale"));
                            if let Some(result)=poll(ui,&mut self.weather){
                                match result{
                                    Ok((id,source)) if id==store::fingerprint(&draft)=>{
                                        draft.weather=Some(source);
                                        self.error.clear();
                                        ui.ctx().request_repaint();
                                    }
                                    Ok(_)=>self.error=l.t("Standort erneut prüfen.","Verificare di nuovo la località.").into(),
                                    Err(e)=>self.error=e,
                                }
                            }
                            if let Some(source)=&draft.weather {
                                pair(ui,l.t("Wetterstation","Stazione meteo"),&source.station);
                                text(ui,&format!("clima_{}.csv   ·   SHA-256 {}…",source.station,source.sha256.chars().take(12).collect::<String>()));
                                if let Some(w)=from.filter(|_|clean).and_then(|r|r.result.weather.as_ref()){
                                    text(ui,&w.summary(l));
                                }
                            }else {
                                note(ui,l.t("Die Stundenwerte stammen aus der Vorlage. Für den Vergleich mit dem Launcher die Klimadatei der Station laden.","I dati orari provengono dal modello. Per il confronto con il programma ufficiale caricare il file della stazione."),true);
                            }
                            if self.weather.is_some() {
                                text(ui,l.t("Klimadatei wird geprüft …","Verifica del file climatico …"));
                            }else if row(ui,"kh-137-weather","Folder",if draft.weather.is_some(){
                                l.t("Station und Datei erneut prüfen","Verifica di nuovo stazione e file")
                            }else{
                                l.t("Klimadatei der Station laden","Carica il file della stazione")
                            }){
                                let book=t.clone();
                                let p=study.project.clone();
                                let i=study.selected;
                                let cfg=draft.clone();
                                self.error.clear();
                                match work(move||{
                                    let inputs=kh::plan(&book,&p,&p.cases[i],&cfg)?;
                                    let profile=kh::climate::Profile::installed(&book,&inputs.fields)?;
                                    Ok((store::fingerprint(&cfg),profile.source))
                                }){
                                    Ok(job)=>{self.weather=Some(job);ui.ctx().request_repaint();}
                                    Err(e)=>self.error=e
                                }
                            }
                            if draft.weather.is_some() && self.weather.is_none() &&
                                row(ui,"kh-137-weather-template","Undo",l.t("Vorlagenwerte für Kontrollrechnung","Dati del modello per il calcolo di controllo")){
                                draft.weather=None;
                                self.error.clear();
                            }
                            continue;
                        }
                        if addr=="F13"{
                            let mut v=last.unwrap_or(0.);
                            if val(ui,&label,&mut v,0.,100000.,1.,""){
                                draft.fields.insert(object(addr),Input::Number(v));
                            }
                            continue;
                        }
                        let Some(choices)=locations.get(addr)else{continue};
                        let mut current=last.map(|x|x as usize).unwrap_or(0);
                        text(ui,&label);
                        let current_label=choices.iter().find(|c|c.0==current).map_or_else(||l.t("Bitte auswählen","Selezionare").to_owned(),|v|localized(l,addr,v.0,&v.1).to_owned());
                        ComboBox::from_id_salt(("kh-place",addr)).width((ui.available_width()-12.).max(60.)).selected_text(current_label).height(280.).show_ui(ui,|ui|{
                            if addr=="I17"{ui.add(egui::TextEdit::singleline(&mut self.location_query).hint_text(l.t("Ort suchen","Cerca comune")));}
                            let q=if addr=="I17"{self.location_query.trim().to_lowercase()}else{String::new()};
                            for (i,s) in choices{
                                if q.is_empty()||s.to_lowercase().contains(&q){
                                    if addr=="I16" && let Some(group)=t.regional_directory(*i){
                                        let suffix=if group==2 {l.t("Südtirol","Alto Adige")}else{l.t("Friaul-Julisch Venetien","Friuli Venezia Giulia")};
                                        ui.selectable_value(&mut current,*i,format!("{s}  ·  {suffix}"));
                                    }else{
                                        ui.selectable_value(&mut current,*i,localized(l,addr,*i,s));
                                    }
                                }
                            }
                        });
                        if current>0&&Some(current as f64)!=last{
                            if addr=="I6"{form.usage.switch(&mut draft.fields,last.unwrap_or_default() as usize,current);}
                            draft.fields.insert(object(addr),current.into());
                            if matches!(addr,"I15"|"I16"|"I17"){
                                draft.fields.insert(object("G18"),Input::Blank);
                            }
                            if addr=="J8"{
                                if matches!(current,1|6){draft.fields.remove(&object("I8"));}
                                refresh=true;break
                            }
                            if addr=="I17"{
                                if draft.fields.get(&object("I15")).or_else(||base.get(&object("I15"))).and_then(Input::number)==Some(4.){
                                    draft.fields.insert(object("I16"),current.into());
                                }
                                refresh=true;self.location_query.clear();break
                            }
                            if matches!(addr,"I15"|"I16"){
                                if addr=="I15"{
                                    draft.fields.insert(object("I16"),if matches!(current,1|4){1usize.into()}else{Input::Blank});
                                }else if let Some(group)=t.regional_directory(current){
                                    draft.fields.insert(object("I15"),group.into());
                                    draft.fields.insert(object("I16"),Input::Blank);
                                }
                                draft.fields.insert(object("I17"),if addr=="I15"&&current==4{1usize.into()}else{Input::Blank});
                                refresh=true;self.location_query.clear();break
                            }
                        }
                    }
                }else{text(ui,l.t("Standorte werden geladen …","Caricamento località …"));}
                if refresh{self.places=None;ui.ctx().request_repaint();}
            }else{
                ui.checkbox(&mut draft.north_confirmed,l.t("Ausrichtung geprüft","Orientamento verificato"));
                ui.checkbox(&mut draft.surfaces_confirmed,l.t("Bruttofläche und Volumen geprüft","Superficie e volume lordi verificati"));
                let has_layers=!draft.cladding.is_empty();
                ui.add_enabled_ui(!has_layers||draft.envelope_manual, |ui| { ui.checkbox(&mut draft.envelope_manual,l.t("Hülle vollständig manuell eingeben","Inserire l’intero involucro manualmente")); });
                if has_layers {
                    note(ui,l.t("Die Schichtgrenzen sind mit dem Modell verknüpft. Unter Hinterlüftung zuerst die Ergänzungen und die Zuordnung der Außenschichten entfernen, um die Hülle manuell zu erfassen.","I limiti degli strati sono collegati al modello. Per inserire l'involucro manualmente, rimuovere prima le integrazioni e le associazioni esterne in Strati ventilati."),false);
                }
                if draft.envelope_manual{note(ui,l.t("Automatische Hüllflächen, Aufbauten und Anschlüsse werden ausgesetzt. Alle Werte selbst eingeben.","Inserire tutte le superfici, stratigrafie e nodi. La compilazione automatica è sospesa."),true);}
                if study.project.sample{
                    ui.checkbox(&mut draft.example,l.t("Beispielannahmen verwenden","Usa ipotesi di esempio"));
                }
                self.phase.draw(ui,l,study,draft);
                if !draft.envelope_manual{
                    use crate::klimahaus::geometry::{Gauge,Foundation};
                    let mut automatic=draft.exterior().is_some();
                    if draft.example {
                        if ui.checkbox(&mut automatic,l.t("Außenmaße aus Wandachsen ableiten","Calcola le dimensioni esterne dagli assi")).changed(){
                            draft.gauge=automatic.then(Gauge::default);
                            draft.surfaces_confirmed=false;
                        }
                    }
                    if automatic{
                        let mut gauge=draft.exterior().unwrap_or_default();
                        let original=gauge;
                        heading(ui,l.t("Höhenbezug nach Anhang A","Riferimento quote secondo appendice A"));
                        ComboBox::from_id_salt("kh-foundation").width(ui.available_width()-12.).selected_text(gauge.foundation.label(l)).show_ui(ui,|ui|{
                            for v in [Foundation::Unspecified,Foundation::Strip,Foundation::Raft,Foundation::Ventilated,Foundation::Insulated,Foundation::FoamGlass]{
                                if ui.selectable_value(&mut gauge.foundation,v,v.label(l)).changed(){draft.surfaces_confirmed=false;}
                            }
                        });
                        for (id,label,depth) in [
                            ("floor",l.t("Abstand ab Fertigfußboden zur Bezugsebene F","Distanza dal pavimento finito al riferimento F"),&mut gauge.floor_depth_mm),
                            ("roof",l.t("Dachstärke senkrecht zur Dachfläche","Spessore perpendicolare alla falda"),&mut gauge.roof_depth_mm)
                        ]{
                            ui.push_id(id,|ui|ui.horizontal_wrapped(|ui|{
                                let mut manual=depth.is_some();
                                if ui.checkbox(&mut manual,label).changed(){*depth=manual.then_some(1.);draft.surfaces_confirmed=false;}
                                if let Some(mm)=depth{
                                    if ui.add(egui::DragValue::new(mm).range(0.1..=10000.).speed(0.5).suffix(" mm")).changed(){draft.surfaces_confirmed=false;}
                                }
                            }));
                        }
                        if original!=gauge{draft.gauge=Some(gauge);}
                        text(ui,l.t("Ohne Maßangabe gilt die Dicke des zugeordneten Aufbaus. Den Höhenbezug am Fundament nach Tabelle A4 prüfen.","Se la quota non è specificata si usa lo spessore assegnato. Controllare il riferimento in fondazione con la tabella A4."));
                    }else{
                        note(ui,l.t("Achsen und lichte Höhen dienen dem Abgleich mit den ursprünglichen Beispielmappen.","Assi e altezze nette per il confronto con i file di esempio iniziali."),true);
                    }
                    ui.checkbox(&mut draft.internal_mass,l.t("Innere Bauteile für getrennte GWP-Auswertung","Elementi interni per verifica GWP separata"));
                    heading(ui,l.t("Bauteiltypen","Tipi di elemento"));
                    for (id,boundary) in kh::boundary::uses(study.case(),draft){
                        assembly_type(ui,draft,id,boundary,l);
                    }
                }
                text(ui,l.t("Annahmen und Datenquellen","Ipotesi e fonti"));
                ui.add(egui::TextEdit::multiline(&mut draft.notes).desired_rows(2).desired_width(f32::INFINITY).char_limit(4096));
            }
            if !self.error.is_empty(){note(ui,&self.error,true);}
            ui.add_space(8.);
            if *draft!=settings||!form.usage.valid(){
                if form.usage.changed_kind(){
                    note(ui,l.t("Beim Übernehmen werden die Monatsangaben zur bisherigen Nutzung ersetzt. Zurückwechseln stellt sie im Entwurf wieder her.","Con Applica si sostituiscono i dati mensili dell’uso precedente. Tornando a quell’uso si ripristinano nella bozza."),true);
                }
                if !form.usage.valid()&&!monthly{
                    note(ui,l.t("Unter Klimastandort und Nutzung die Monatsangaben korrigieren.","Correggere i dati mensili in Località climatica e uso."),true);
                }
                if page!=5&&form.usage.valid()&&action(ui,"kh-137-save",l.t("Übernehmen und berechnen","Applica e calcola"),"Check",true){apply=true;}
                if page!=5&&row(ui,"kh-137-cancel","X",l.t("Änderungen verwerfen","Annulla modifiche")){*draft=settings.clone();form.usage=Default::default();self.places=None;}
            }
            if page==7 && !measures{
                if let Some(r)=from{
                    heading(ui,l.t("Offene Punkte","Punti aperti"));
                    for msg in &r.result.issues{text(ui,&issue(l,msg));}
                    for m in kh::metrics(){
                        if let Some(e)=r.result.errors.get(m.id){pair(ui,m.label(l),format!("{} · {e}",m.cell));}
                    }
                    pair(ui,l.t("Eingaben","Input"),r.result.fields.to_string());
                    text(ui,&format!("ProCasaClima {} · SHA256 {}",kh::VERSION,t.sha256));
                }
            }
        });
        if page == 5 && !clean {
            ui.add_space(5.);
            let (r, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.), egui::Sense::hover());
            let half = ((r.width() - 8.) * 0.5).min(248.);
            let right = boxat(r.right() - half, r.top(), half, r.height());
            let left = right.translate(egui::vec2(-half - 8., 0.));
            if btn(
                &ui,
                left,
                "kh-137-cancel",
                l.t("Änderungen verwerfen", "Annulla modifiche"),
                "X",
                false,
            ) {
                *draft = settings.clone();
                form.usage = Default::default();
                self.places = None;
                self.site = None;
                self.weather = None;
                self.location_query.clear();
                self.finder.close();
            } else if form.usage.valid() {
                if btn(
                    &ui,
                    right,
                    "kh-137-save",
                    l.t("Übernehmen und berechnen", "Applica e calcola"),
                    "Check",
                    true,
                ) {
                    apply = true;
                }
            } else {
                fit(
                    ui.painter(),
                    right,
                    l.t("Monatsangaben prüfen", "Verificare i dati mensili"),
                    font(13.),
                    WARN,
                );
            }
        }
        if apply {
            next = Some(draft.clone());
            form.base = draft.clone();
            let open = form.usage.open;
            form.usage = Default::default();
            form.usage.open = open;
        } else if clean && form.changed() {
            form.page = page;
        }
        next
    }
    fn fields(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        t: Arc<Template>,
        from: Option<&Run>,
        mut settings: Settings,
    ) -> Option<Settings> {
        if self.sheet.is_empty() {
            self.sheet = OBJECT.into();
        }
        let first = self.sheet.clone();
        let sheets: Vec<_> = t
            .book
            .sheets()
            .iter()
            .filter(|s| kh::is_input_sheet(s))
            .collect();
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("kh-input-sheet")
                .width((ui.available_width() - 12.).clamp(125., 280.))
                .selected_text(&self.sheet)
                .height(340.)
                .show_ui(ui, |ui| {
                    for sheet in sheets {
                        ui.selectable_value(&mut self.sheet, sheet.clone(), sheet);
                    }
                });
            if self.sheet != first {
                self.balcony = false;
            }
            if self.selected.is_none() && !self.balcony {
                ui.checkbox(
                    &mut self.filled,
                    l.t("Nur belegte Felder", "Solo compilati"),
                );
                if ui.selectable_label(false, l.t("Balkonhilfe", "Calcolo balconi")).clicked() {
                    self.sheet = kh::balcony::SHEET.into();
                    self.balcony = true;
                }
            }
        });
        if self.keys.is_empty() || first != self.sheet {
            self.keys = t.inputs(&self.sheet).unwrap_or_default();
            if first != self.sheet {
                self.selected = None;
                self.search.clear();
                self.message.clear();
            }
        }
        if self.balcony && self.selected.is_none() {
            self.balconies(ui, l, t, from, &settings);
            return None;
        }
        let mut next = None;
        if let Some(k) = self.selected {
            let key = t.book.label(k);
            let name = caption(k, &t, l);
            let tag = origin(&key, from);
            if row(
                ui,
                "kh-137-back",
                "back",
                if self.balcony {
                    l.t("Balkonhilfe", "Calcolo balconi")
                } else {
                    l.t("Alle Felder", "Tutti i campi")
                },
            ) {
                self.selected = None;
                return None;
            }
            ScrollArea::vertical().id_salt(("kh-137-property",k)).auto_shrink([false,false]).show(ui,|ui|{
                heading(ui,&format!("{} · {name}",k.address()));
                let old=projected(k,&t,from,&settings);
                text(ui,&format!("{} · {}",origin_name(l,tag),old.display()));
                let locked=matches!(tag,"model"|"model-amount"|"material"|"type"|"cladding"|"environment"|"pressure"|"mechanical"|"district"|"solar"|"mobility"|"sun"|"opaque"|"a11"|"soil");
                if locked{
                    note(ui,l.t("Wert aus der Geometrie, dem Projekt oder der Bauteilbibliothek. Dort bearbeiten.","Modificare il valore nella geometria, nel progetto o nella libreria elementi."),false);
                    return;
                }
                if let Some(res)=poll(ui,&mut self.choices){
                    match res{
                        Ok(list)=>self.options=Some(list),
                        Err(e)=>self.message=e
                    }
                }
                let mut selected=None;
                if self.choices.is_some(){text(ui,l.t("Auswahl wird berechnet …","Calcolo delle opzioni …"));}
                else if let Some(choices)=self.options.as_ref().filter(|x|!x.is_empty()){
                    if choices.len()>9{
                        ui.add(egui::TextEdit::singleline(&mut self.query).hint_text(l.t("Liste durchsuchen","Cerca elenco")).desired_width(f32::INFINITY));
                    }
                    let q=self.query.to_lowercase();
                    ScrollArea::vertical().id_salt(("kh-137-list",k)).max_height(240.).show(ui,|ui|{
                        for (v,s) in choices{
                            if !q.is_empty()&&!s.to_lowercase().contains(&q){continue}
                            if ui.selectable_label(self.value.as_ref()==Some(v),s).clicked(){self.value=Some(v.clone());}
                        }
                    });
                    if self.value.is_some()&&self.value.as_ref()!=Some(&old)&&action(ui,"kh-choice-apply",l.t("Auswahl übernehmen","Applica selezione"),"Check",true){
                        selected=self.value.clone();
                    }
                }else if matches!(old,Input::Flag(_))||t.book.control(k)==Some(Control::Checkbox){
                    let mut b=matches!(old,Input::Flag(true));
                    if ui.checkbox(&mut b,l.t("Aktiv","Attivo")).changed(){selected=Some(Input::Flag(b));}
                }else{
                    ui.horizontal_wrapped(|ui|{
                        ui.selectable_value(&mut self.text_type,false,l.t("Zahl","Numero"));
                        ui.selectable_value(&mut self.text_type,true,l.t("Text","Testo"));
                    });
                    let edit=ui.add(egui::TextEdit::singleline(&mut self.text).char_limit(2048).desired_width(f32::INFINITY));
                    if action(ui,"kh-value-apply",l.t("Wert übernehmen","Applica valore"),"Check",true)||
                        edit.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)){
                        if self.text.is_empty(){selected=Some(Input::Blank)}
                        else if self.text_type{selected=Some(self.text.clone().into());}
                        else if let Ok(v)=self.text.trim().replace(',',".").parse::<f64>(){
                            selected=Some(v.into())
                        }else{self.message=l.t("Zahl prüfen.","Controllare il numero.").into();}
                    }
                }
                if !self.message.is_empty(){note(ui,&self.message,true);}
                if row(ui,"kh-137-clear","minus",l.t("Feld leeren","Svuota campo")){selected=Some(Input::Blank);}
                if settings.fields.contains_key(&key)&&row(ui,"kh-137-revert","History",l.t("Vorgabe wiederherstellen","Ripristina predefinito")){
                    settings.fields.remove(&key);next=Some(settings.clone());
                }
                if let Some(v)=selected{
                    let check=if self.sheet==kh::balcony::SHEET {kh::balcony::check(k,&v)}else{v.check()};
                    if let Err(e)=check{self.message=e.to_string();return}
                    settings.fields.insert(key.clone(),v);next=Some(settings.clone());
                }
            });
        } else {
            ui.add_space(6.);
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text(l.t(
                        "Feld, Bezeichnung oder Wert suchen",
                        "Cerca campo, nome o valore",
                    ))
                    .desired_width(f32::INFINITY),
            );
            let q = self.search.trim().to_lowercase();
            let mut list = Vec::new();
            let mut keys = Vec::new();
            for &k in &self.keys {
                let key = t.book.label(k);
                let v = projected(k, &t, from, &settings);
                if self.filled && matches!(v, Input::Blank) {
                    continue;
                }
                let mut value = v.display();
                if let Input::Number(x) = v {
                    if x.fract() != 0. {
                        value = l
                            .num(x, 5)
                            .trim_end_matches('0')
                            .trim_end_matches([',', '.'])
                            .to_owned();
                    }
                }
                let c = caption(k, &t, l);
                let address = k.address();
                if !q.is_empty()
                    && ![&c, &value, &address]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&q))
                {
                    continue;
                }
                let tag = origin(&key, from);
                list.push(vec![address, c, value, origin_name(l, tag).to_owned()]);
                keys.push(k);
            }
            ui.add_space(8.);
            let area = ui.available_rect_before_wrap();
            if let Some(i) = table(
                ui,
                area,
                &format!("kh-inputs-{}-{q}", self.sheet),
                &[
                    (l.t("Feld", "Campo"), 0.14),
                    (l.t("Bezeichnung", "Nome"), 0.43),
                    (l.t("Wert", "Valore"), 0.22),
                    (l.t("Quelle", "Origine"), 0.21),
                ],
                &list,
                Some(usize::MAX),
            ) {
                self.open_field(keys[i], l, t, from, &settings);
            }
        }
        next
    }
}
