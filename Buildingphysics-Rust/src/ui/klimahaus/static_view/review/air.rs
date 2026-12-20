//! Nature §4. Keep a single list of products for all units. Identify
//! measurements by unit, room and substance, including reporting limits.
use super::*;
use review::air::{
    Category, Indoor, Product, Reading, Route, Sample, Sampling, Unit, Values, limits,
};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Editor {
    group: usize,
    unit: usize,
    room: usize,
    product: usize,
    fields: BTreeMap<String, String>,
    invalid: BTreeSet<String>,
}
fn named(ui: &mut Ui, caption: &str, buf: &mut String, limit: usize) {
    let hint = if limit == 10 { "YYYY-MM-DD" } else { "–" };
    ui.horizontal(|ui| {
        let width = (ui.available_width() * 0.43).max(64.);
        ui.add_sized(
            [width, 28.],
            egui::Label::new(egui::RichText::new(caption).font(font(13.)).color(DIM))
                .halign(egui::Align::Min)
                .wrap(),
        );
        let space = (ui.available_width() - 4.).max(60.);
        ui.add_sized(
            [space, 28.],
            egui::TextEdit::singleline(buf)
                .char_limit(limit)
                .hint_text(hint)
                .desired_width(space),
        );
    });
}
fn new_id<T>(list: &[T], id: impl Fn(&T) -> u32) -> u32 {
    let used = list.iter().map(id).collect::<BTreeSet<_>>();
    (1..=u32::MAX).find(|n| !used.contains(n)).unwrap_or(1)
}
fn select<T>(
    ui: &mut Ui,
    k: &str,
    list: &[T],
    idx: &mut usize,
    name: impl Fn(&T) -> String,
) -> bool {
    *idx = (*idx).min(list.len().saturating_sub(1));
    let before = *idx;
    if let Some(v) = list.get(before) {
        ComboBox::from_id_salt(k)
            .width(ui.available_width() - 16.)
            .selected_text(name(v))
            .show_ui(ui, |ui| {
                for (i, p) in list.iter().enumerate() {
                    ui.selectable_value(idx, i, name(p));
                }
            });
    }
    before != *idx
}

impl Editor {
    pub(super) fn ready(&self) -> bool {
        self.invalid.is_empty()
    }
    fn clear(&mut self, tag: &str) {
        self.fields.retain(|k, _| !k.starts_with(tag));
        self.invalid.retain(|k| !k.starts_with(tag));
    }
    fn reading(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        tag: &str,
        rule: limits::Limit,
        values: &mut Values,
    ) {
        let key = format!("{tag}{}", rule.code);
        let buf = self.fields.entry(key.clone()).or_insert_with(|| {
            values
                .get(rule.code)
                .copied()
                .map_or_else(String::new, |v| v.display().replace('.', ","))
        });
        ui.push_id(&key, |ui| {
            ui.horizontal_wrapped(|ui| {
                let title = format!("{} · {}", rule.label(l), rule.code);
                ui.add_sized(
                    [(ui.available_width() - 232.).max(100.), 30.],
                    egui::Label::new(egui::RichText::new(&title).font(font(13.)).color(DIM))
                        .truncate(),
                )
                .on_hover_text(&title);
                let field = ui.add(
                    egui::TextEdit::singleline(buf)
                        .char_limit(26)
                        .hint_text("–")
                        .desired_width(77.),
                );
                if field.changed() {
                    self.invalid.remove(&key);
                    match Reading::parse(buf) {
                        Ok(Some(v)) => {
                            values.insert(rule.code.into(), v);
                        }
                        Ok(None) => {
                            values.remove(rule.code);
                        }
                        Err(_) => {
                            self.invalid.insert(key.clone());
                        }
                    }
                }
                let bad = self.invalid.contains(&key);
                let status = rule.evaluate(values.get(rule.code).copied());
                let col = if bad || status == Outcome::Failed {
                    WARM
                } else if status == Outcome::Met {
                    PET
                } else {
                    DIM
                };
                let prefix = match status {
                    _ if bad => "! ",
                    Outcome::Failed => "× ",
                    Outcome::Met => "✓ ",
                    Outcome::Review => "? ",
                    _ => "",
                };
                ui.label(
                    egui::RichText::new(format!("{prefix}{}", rule.criterion().replace('.', ",")))
                        .font(font(12.5))
                        .color(col),
                )
                .on_hover_text(if bad {
                    l.t("Messwert prüfen", "Controllare il valore")
                } else {
                    status.label(l)
                });
            })
        });
    }

    fn products(&mut self, ui: &mut Ui, l: Lang, list: &mut Indoor) {
        heading(
            ui,
            l.t(
                "Produkte innerhalb der luftdichten Ebene",
                "Prodotti all’interno dello strato di tenuta all’aria",
            ),
        );
        text(ui,l.t("Auch Produkte der luftdichten Schicht erfassen. Fensterrahmen sind bei Flüssigprodukten ausgenommen.","Includere anche lo strato di tenuta all’aria. Per i prodotti liquidi sono esclusi i telai delle finestre."));
        named(
            ui,
            l.t("Stichtag der Prüfung", "Data di verifica"),
            &mut list.assessment,
            10,
        );
        named(
            ui,
            l.t("Vorlage der Unterlagen", "Invio della documentazione"),
            &mut list.submitted,
            10,
        );
        named(
            ui,
            l.t("Beginn der Arbeiten", "Inizio dei lavori"),
            &mut list.start,
            10,
        );
        ui.add_space(6.);
        if row(
            ui,
            "kh-air-add-p",
            "Plus",
            l.t("Produkt hinzufügen", "Aggiungi prodotto"),
        ) {
            self.product = list.products.len();
            list.products.push(Product {
                id: new_id(&list.products, |p| p.id),
                ..Default::default()
            });
        }
        select(
            ui,
            "kh-air-products",
            &list.products,
            &mut self.product,
            |p| format!("P{} · {}", p.id, p.name),
        );
        let Some(p) = list.products.get_mut(self.product) else {
            return;
        };
        let prefix = format!("P{}/", p.id);
        let id = p.id;
        ui.push_id(id,|ui|{
            named(ui,l.t("Produkt und Hersteller","Prodotto e produttore"),&mut p.name,96);
            named(ui,l.t("Ausstellung des Zertifikats","Rilascio del certificato"),&mut p.issued,10);
            let locked=!p.values.is_empty()||self.invalid.iter().any(|k|k.starts_with(&prefix));
            ui.add_enabled_ui(!locked&&p.seal.is_empty(),|ui|{
                ComboBox::from_id_salt("category").selected_text(p.category.label(l)).width(ui.available_width()-12.).show_ui(ui,|ui|{
                    for kind in [Category::Wood,Category::Insulation,Category::Liquid]{
                        if ui.selectable_value(&mut p.category,kind,kind.label(l)).changed(){p.method=Default::default();}
                    }
                });
            });
            ComboBox::from_id_salt("seal").selected_text(if p.seal.is_empty(){l.t("Prüfwerte ohne Produktsiegel","Valori di prova senza marchio")}else{&p.seal})
                .width(ui.available_width()-12.).show_ui(ui,|ui|{
                    ui.selectable_value(&mut p.seal,String::new(),l.t("Prüfwerte ohne Produktsiegel","Valori di prova senza marchio"));
                    for &seal in p.category.seals(){ui.selectable_value(&mut p.seal,seal.into(),seal);}
                });
            if !p.seal.is_empty(){
                text(ui,l.t("Die Eignung des Siegels für diese Produktgruppe belegen. Eingetragene Laborwerte werden weiterhin geprüft.","Documentare la validità del marchio per il gruppo di prodotti. Restano attive le verifiche sui valori inseriti."));
            }
            if locked||!p.seal.is_empty(){text(ui,l.t("Für einen Wechsel der Produktgruppe zuerst Messwerte und Siegel entfernen.","Per cambiare categoria cancellare prima valori e marchio."));}
            if p.category!=Category::Liquid{
                ui.add_enabled_ui(!locked,|ui|{
                    ComboBox::from_id_salt("method").selected_text(p.method.label()).width(ui.available_width()-12.).show_ui(ui,|ui|{
                        for &v in p.category.methods(){ui.selectable_value(&mut p.method,v,v.label());}
                    });
                });
                if p.category==Category::Insulation{text(ui,"TVOC · EN ISO 16000-6 / -9 / -11");}
            }else{
                text(ui,l.t("Emissionen nach 28 Tagen · TVOC nach ISO 16000-6","Emissioni a 28 giorni · TVOC secondo ISO 16000-6"));
            }
            if p.seal.is_empty()||locked{
                for rule in limits::product(p.category,p.method){
                    self.reading(ui,l,&prefix,rule,&mut p.values);
                }
            }
        });
        if list.units.iter().any(|u| u.products.contains(&id)) {
            text(
                ui,
                l.t(
                    "Zum Entfernen zuerst die Zuordnung in den Einheiten lösen.",
                    "Per rimuovere il prodotto scollegarlo prima dalle unità.",
                ),
            );
        } else if row(
            ui,
            "kh-air-remove-p",
            "X",
            l.t(
                "Produkt aus Entwurf entfernen",
                "Rimuovi prodotto dalla bozza",
            ),
        ) {
            self.clear(&prefix);
            list.products.remove(self.product);
        }
    }

    fn samples(&mut self, ui: &mut Ui, l: Lang, u: &mut Unit) {
        heading(
            ui,
            l.t(
                "Messung nach Vorgabe der Agentur",
                "Misura secondo le indicazioni dell’Agenzia",
            ),
        );
        text(ui,l.t("Die Agentur gibt den Messumfang vor. Jeden geprüften Raum mit Verfahren und Messwerten erfassen.","L’Agenzia indica le sostanze da analizzare. Registrare metodo e valori in ogni locale esaminato."));
        if row(
            ui,
            "kh-air-add-room",
            "Plus",
            l.t("Messraum hinzufügen", "Aggiungi locale di misura"),
        ) {
            self.room = u.rooms.len();
            u.rooms.push(Sample {
                id: new_id(&u.rooms, |q| q.id),
                ..Default::default()
            });
        }
        select(ui, "kh-air-rooms", &u.rooms, &mut self.room, |q| {
            format!("R{} · {}", q.id, q.name)
        });
        let current = u.rooms.get_mut(self.room);
        let prefix = current.as_ref().map(|q| format!("U{}/R{}/", u.id, q.id));
        if let Some(q) = current {
            ui.push_id(q.id, |ui| {
                named(ui, l.t("Raum", "Locale"), &mut q.name, 96);
                ComboBox::from_id_salt("sampling")
                    .selected_text(q.method.label(l))
                    .width(ui.available_width() - 12.)
                    .show_ui(ui, |ui| {
                        for mode in [Sampling::Open, Sampling::Active, Sampling::Passive] {
                            ui.selectable_value(&mut q.method, mode, mode.label(l));
                        }
                    });
            });
        }
        ui.add_space(6.);
        text(
            ui,
            l.t(
                "Stoffauswahl für alle Messräume dieser Einheit",
                "Sostanze richieste in tutti i locali di questa unità",
            ),
        );
        for &rule in limits::ROOM {
            let mut included = u.requested.contains(rule.code);
            ui.push_id(rule.code, |ui| {
                if ui
                    .checkbox(&mut included, format!("{} · {}", rule.label(l), rule.code))
                    .changed()
                {
                    if included {
                        u.requested.insert(rule.code.into());
                    } else {
                        u.requested.remove(rule.code);
                    }
                }
                if let (Some(q), Some(tag)) = (u.rooms.get_mut(self.room), prefix.as_ref()) {
                    if included
                        || q.values.contains_key(rule.code)
                        || self.invalid.contains(&format!("{tag}{}", rule.code))
                    {
                        self.reading(ui, l, tag, rule, &mut q.values);
                    }
                }
            });
        }
        if let Some(prefix) = prefix {
            if row(
                ui,
                "kh-air-remove-r",
                "X",
                l.t(
                    "Messraum aus Entwurf entfernen",
                    "Rimuovi locale dalla bozza",
                ),
            ) {
                self.clear(&prefix);
                u.rooms.remove(self.room);
            }
        }
    }

    fn zone_list(
        ui: &mut Ui,
        l: Lang,
        c: &crate::model::Case,
        unit: &mut Unit,
        other: &BTreeSet<String>,
    ) {
        let caption = format!(
            "{} · {}",
            l.t("Beheizte Räume zuordnen", "Assegna locali riscaldati"),
            unit.zones.len()
        );
        egui::CollapsingHeader::new(caption)
            .id_salt(("kh-air-zone", unit.id))
            .show(ui, |ui| {
                let mut active = BTreeSet::new();
                for (i, z) in c.model.zones.iter().enumerate() {
                    if !review::daylight::heated(c, i) {
                        continue;
                    }
                    active.insert(z.id.clone());
                    let mut selected = unit.zones.contains(&z.id);
                    let mut label = format!("R{} · {} · {} m³", i + 1, z.name, l.num(z.volume, 2));
                    let free = !other.contains(&z.id);
                    if !free {
                        label.push_str(l.t(" · schon zugeordnet", " · già assegnato"));
                    }
                    if ui
                        .add_enabled(free || selected, egui::Checkbox::new(&mut selected, label))
                        .changed()
                    {
                        if selected {
                            unit.zones.insert(z.id.clone());
                        } else {
                            unit.zones.remove(&z.id);
                        }
                    }
                }
                if row(
                    ui,
                    "kh-air-free",
                    "Check",
                    l.t(
                        "Alle freien Räume übernehmen",
                        "Assegna tutti i locali liberi",
                    ),
                ) {
                    unit.zones.extend(active.difference(other).cloned());
                }
                if !unit.zones.is_subset(&active)
                    && row(
                        ui,
                        "kh-air-unbound",
                        "X",
                        l.t(
                            "Veraltete Raumzuordnungen entfernen",
                            "Rimuovi riferimenti obsoleti",
                        ),
                    )
                {
                    unit.zones.retain(|z| active.contains(z));
                }
            });
    }
    fn supply(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        c: &crate::model::Case,
        run: &Run,
        u: &mut Unit,
        alternating: &mut BTreeSet<u8>,
    ) {
        use review::ventilation;
        heading(
            ui,
            l.t(
                "Auslegungsluftstrom dieser Einheit",
                "Portata di progetto per questa unità",
            ),
        );
        let mut visible = false;
        for i in 0..ventilation::UNITS {
            let n = (i + 1) as u8;
            let active = ventilation::active(&run.plan, i);
            if !active && !u.supply.contains_key(&n) && !alternating.contains(&n) {
                continue;
            }
            visible = true;
            let code = format!("U{}/V{n}", u.id);
            let buf = self.fields.entry(code.clone()).or_insert_with(|| {
                u.supply
                    .get(&n)
                    .map(|v| v.to_string().replace('.', ","))
                    .unwrap_or_default()
            });
            ui.push_id(n,|ui|{
                ui.horizontal_wrapped(|ui|{
                    let caption=format!("{} {n} · m³/h",l.t("Gerätezeile","Riga"));
                    text(ui,&caption);
                    if ui.add(egui::TextEdit::singleline(buf).char_limit(20).desired_width(86.).hint_text("–")).changed(){
                        self.invalid.remove(&code);
                        let val=buf.trim().replace(',',".");
                        if val.is_empty(){u.supply.remove(&n);}
                        else if let Ok(v)=val.parse::<f64>()&&v.is_finite()&&(0.0..=1e9).contains(&v){u.supply.insert(n,v);}
                        else{self.invalid.insert(code.clone());}
                    }
                    let mut alt=alternating.contains(&n);
                    if ui.checkbox(&mut alt,"Push-Pull").on_hover_text(l.t("Gilt für die gesamte Gerätezeile. Die halbe Referenzkapazität zählt.","Vale per l’intera riga. Si considera metà della portata di riferimento.")).changed(){
                        if alt{alternating.insert(n);}else{alternating.remove(&n);}
                    }
                });
                if !active{note(ui,l.t("Gerät unter Anlagen prüfen.","Verificare la macchina in Impianti."),true);}
            });
        }
        if !visible {
            text(
                ui,
                l.t(
                    "Zuerst ein Gerät unter Anlagen eintragen.",
                    "Inserire la macchina in Impianti.",
                ),
            );
        }
        let result = review::flow::unit_flow(c, u);
        if result.valid {
            pair(
                ui,
                l.t("Nettovolumen", "Volume netto"),
                format!("{} m³", l.num(result.volume_m3, 2)),
            );
            pair(
                ui,
                l.t("Erforderlicher Luftstrom", "Portata richiesta"),
                format!("{} m³/h", l.num(result.demand_m3h, 2)),
            );
            if let Some(rate) = result.air_change {
                pair(
                    ui,
                    l.t("Luftwechsel", "Ricambio"),
                    format!("{} 1/h · {}", l.num(rate, 3), result.outcome.label(l)),
                );
            }
        }
        text(ui,l.t("Die gesamte Außenluft der Gerätezeile auf die Einheiten verteilen. Referenz- und Maximalstrom pro Gerät unter Messwerte eintragen.","Distribuire la portata totale della riga tra le unità. Inserire riferimento e massimo per singola macchina in Misure."));
    }

    fn units(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        list: &mut Indoor,
        c: &crate::model::Case,
        run: &Run,
    ) {
        heading(
            ui,
            l.t("Wohnungen und Gästezimmer", "Alloggi e camere per ospiti"),
        );
        if row(
            ui,
            "kh-air-add-u",
            "Plus",
            l.t("Einheit hinzufügen", "Aggiungi unità"),
        ) {
            self.unit = list.units.len();
            self.room = 0;
            list.units.push(Unit {
                id: new_id(&list.units, |v| v.id),
                ..Default::default()
            });
        }
        if select(ui, "kh-air-units", &list.units, &mut self.unit, |u| {
            format!("U{} · {} · {}", u.id, u.name, u.route.label(l))
        }) {
            self.room = 0;
        }
        let other = list
            .units
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.unit)
            .flat_map(|(_, v)| v.zones.iter().cloned())
            .collect::<BTreeSet<_>>();
        let Some(u) = list.units.get_mut(self.unit) else {
            text(ui,l.t("Ohne Lüftungsanlage je Einheit Produktnachweise oder eine Messung erfassen. Nichtwohnnutzungen separat prüfen.","In assenza di ventilazione indicare per ogni unità prodotti o misure. Verificare a parte gli usi non residenziali."));
            return;
        };
        let id = u.id;
        ui.push_id(id, |ui| {
            named(ui, l.t("Bezeichnung", "Nome"), &mut u.name, 96);
            ComboBox::from_id_salt("route")
                .width(ui.available_width() - 12.)
                .selected_text(u.route.label(l))
                .show_ui(ui, |ui| {
                    for mode in [
                        Route::Open,
                        Route::Mechanical,
                        Route::Products,
                        Route::Measurement,
                    ] {
                        ui.selectable_value(&mut u.route, mode, mode.label(l));
                    }
                });
            Self::zone_list(ui, l, c, u, &other);
            match u.route {
                Route::Open => text(
                    ui,
                    l.t("Nachweisweg wählen.", "Selezionare il tipo di verifica."),
                ),
                Route::Mechanical => self.supply(ui, l, c, run, u, &mut list.alternating),
                Route::Products => {
                    heading(ui, l.t("Eingesetzte Produkte", "Prodotti impiegati"));
                    if list.products.is_empty() {
                        text(
                            ui,
                            l.t(
                                "Zuerst unter Produkte anlegen und hier zuordnen.",
                                "Creare prima le voci in Prodotti e associarle qui.",
                            ),
                        );
                    }
                    for v in &list.products {
                        let mut on = u.products.contains(&v.id);
                        if ui
                            .checkbox(&mut on, format!("P{} · {}", v.id, v.name))
                            .changed()
                        {
                            if on {
                                u.products.insert(v.id);
                            } else {
                                u.products.remove(&v.id);
                            }
                            u.complete = false;
                        }
                    }
                    ui.checkbox(
                        &mut u.complete,
                        l.t(
                            "Alle betroffenen Produkte erfasst",
                            "Tutti i prodotti interessati inclusi",
                        ),
                    );
                }
                Route::Measurement => self.samples(ui, l, u),
            }
        });
        if row(
            ui,
            "kh-air-remove-u",
            "X",
            l.t("Einheit aus Entwurf entfernen", "Rimuovi unità dalla bozza"),
        ) {
            self.clear(&format!("U{id}/"));
            list.units.remove(self.unit);
            self.room = 0;
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        report: &mut review::Audit,
        c: &crate::model::Case,
        run: &Run,
    ) {
        let list = &mut report.indoor;
        if report.target != Target::Nature {
            ui.horizontal_wrapped(|ui| {
                if ui.selectable_label(false, "Nature 2026").clicked() {
                    report.target = Target::Nature;
                }
                text(
                    ui,
                    l.t(
                        "Für die Einzelprüfung als Ziel wählen.",
                        "Selezionare per la verifica specifica.",
                    ),
                );
            });
        }
        chip(
            ui,
            &[l.t("Einheiten", "Unità"), l.t("Produkte", "Prodotti")],
            &mut self.group,
            "kh-air-groups",
        );
        text(
            ui,
            l.t(
                "Messwerte unter der Bestimmungsgrenze mit < eintragen, etwa <0,5.",
                "Per i valori sotto il limite di quantificazione usare <, per esempio <0,5.",
            ),
        );
        ui.add_space(6.);
        if self.group == 0 {
            self.units(ui, l, list, c, run);
        } else {
            self.products(ui, l, list);
        }
        ui.add_space(10.);
        if !self.ready() {
            note(
                ui,
                &format!(
                    "{} · {}",
                    l.t("Messwert prüfen", "Controllare il valore"),
                    self.invalid.iter().next().unwrap()
                ),
                true,
            );
        }
        text(
            ui,
            l.t(
                "Nach dem Übernehmen die Unterlagen im jeweiligen Prüfergebnis zuordnen.",
                "Dopo aver applicato i dati, allegare i documenti alla singola verifica.",
            ),
        );
    }
}
