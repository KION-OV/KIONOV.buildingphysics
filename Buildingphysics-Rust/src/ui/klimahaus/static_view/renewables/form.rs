use super::*;
fn share(
    ui: &mut Ui,
    l: Lang,
    k: Service,
    items: &mut BTreeMap<Service, f64>,
    label: &str,
    percent: bool,
) {
    let mut x = items.get(&k).copied();
    fer_optional(
        ui,
        l,
        label,
        &mut x,
        if percent { "%" } else { "kWh/a" },
        0.,
        if percent { 100. } else { 1e15 },
    );
    if let Some(v) = x {
        items.insert(k, v);
    } else {
        items.remove(&k);
    }
}
fn split(ui: &mut Ui, l: Lang, label: &str, v: f64, map: &mut BTreeMap<Service, f64>) {
    if v == 0. && map.is_empty() {
        return;
    }
    ui.push_id(label, |ui| {
        heading(ui, &format!("{}   ·   {}", label, energy(l, v)));
        for k in THERMAL {
            share(ui, l, k, map, k.label(l), true);
        }
        let sum = map.values().sum::<f64>();
        if sum > 100. + 1e-10 {
            note(
                ui,
                l.t("Summe über 100 %", "Totale superiore al 100 %"),
                true,
            )
        } else if map.len() == 3 {
            pair(
                ui,
                l.t("Separater Anteil", "Quota separata"),
                energy(l, v * (1. - sum / 100.).max(0.)),
            );
        }
    });
}
fn model(ui: &mut Ui, l: Lang, q: &mut Survey, site: Option<&Station>) {
    let mut auto = q.allocation.is_some();
    let previous = auto;
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut auto, true, l.t("Nach Verbraucher", "Per utenza"));
        ui.selectable_value(&mut auto, false, l.t("Eigene Anteile", "Quote manuali"));
    });
    if auto != previous {
        if auto {
            q.auxiliary.clear();
            q.allocation = Some(fer::Allocation::default())
        } else {
            q.allocation = None
        }
    }
    if let Some(q) = &mut q.allocation {
        if let Some(aux) = site
            .and_then(|s| s.auxiliary.as_ref())
            .filter(|a| a.verified)
        {
            for k in THERMAL {
                if let Some(v) = aux.source(k) {
                    pair(ui, k.label(l), energy(l, v));
                }
            }
            text(ui,l.t("Verbleibenden Hilfsstrom zuordnen. 0 % ist eine Eingabe. Ein Rest bleibt separat.","Ripartire gli ausiliari rimanenti. Lo 0 % va indicato. L’eventuale residuo rimane separato."));
            split(
                ui,
                l,
                l.t("Lüftung", "Ventilazione"),
                aux.ventilation,
                &mut q.ventilation,
            );
            split(ui, l, l.t("Solar", "Solare"), aux.solar, &mut q.solar);
        } else {
            note(
                ui,
                l.t(
                    "Einzelwerte der Hilfsenergie prüfen.",
                    "Verificare i consumi degli ausiliari.",
                ),
                true,
            );
        }
    } else {
        for k in THERMAL {
            share(ui, l, k, &mut q.auxiliary, k.label(l), true);
        }
    }
    text(ui,l.t("Der jährliche Primärenergiemix der Hilfsgeräte wird im Verhältnis zum Strombedarf aufgeteilt. Die Zuordnung ist eine Projektannahme.","Il mix annuo di energia primaria degli ausiliari è ripartito in proporzione all’elettricità. La ripartizione è un’ipotesi di progetto."));
    ui.add_space(8.);
    heading(ui, l.t("Anrechenbare Beiträge", "Contributi ammissibili"));
    tri(
        ui,
        l,
        l.t(
            "Erneuerbaren Netzanteil anrechnen",
            "Includere la quota rinnovabile di rete",
        ),
        &mut q.grid,
    );
    tri(
        ui,
        l,
        l.t(
            "Passive Rückgewinnung anrechnen",
            "Includere il recupero passivo",
        ),
        &mut q.passive,
    );
    text(ui,l.t("Ausgeschlossene Beiträge werden nur vom Zähler abgezogen. Der gesamte Primärenergiebedarf bleibt unverändert.","I contributi esclusi vengono sottratti solo dal numeratore. Il fabbisogno totale di energia primaria resta invariato."));
}
impl Draft {
    pub(super) fn method(&mut self, ui: &mut Ui, l: Lang, cfg: &Settings, r: Option<&Summary>) {
        let site = r.and_then(|v| v.site.as_ref());
        let q = &mut self.data.survey;
        heading(ui, l.t("Berechnungsgrundlage", "Base di calcolo"));
        let method = q.method;
        ComboBox::from_id_salt("fer-method")
            .selected_text(q.method.label(l))
            .width(ui.available_width() - 12.)
            .show_ui(ui, |ui| {
                for k in [Method::Preview, Method::Model, Method::Report] {
                    ui.selectable_value(&mut q.method, k, k.label(l));
                }
            });
        if q.method != method {
            q.confirmed = false;
            self.clear = false;
        }
        match q.method{
 Method::Preview=>{
 text(ui,l.t("Die Direktwerte zeigen den Modellstand vor der Zuordnung der Hilfsenergie. Eingetragene Prozentwerte aus den Anforderungen bleiben separat erhalten.","I valori diretti precedono l’attribuzione degli ausiliari. Le percentuali indicate nei requisiti restano separate."));
 for (id,key) in [("fer_dhw","W"),("fer_total","H+C+W"),("fer_hc","H+C")]{
 if let Some(x)=cfg.audit.value(id){pair(ui,key,pct(l,Some(x)));}
 }
 }
 Method::Model=>model(ui,l,q,site),
 Method::Report=>text(ui,l.t("Primärenergie laut Fachbericht eintragen, einschließlich der zugeordneten Hilfsenergie. Nicht vorhandene Dienste ausdrücklich mit null erfassen.","Inserire le energie primarie della relazione, inclusi gli ausiliari attribuiti. Specificare zero per i servizi assenti."))
 }
        if q.method != Method::Preview {
            ui.add_space(8.);
            let labels = THERMAL.map(|s| s.label(l));
            chip(ui, &labels, &mut self.assign, "fer-service-tabs");
            let s = THERMAL[self.assign];
            ui.push_id(s.code(), |ui| {
                if q.method == Method::Report {
                    let mut entered = q.declared.contains_key(&s);
                    if ui
                        .checkbox(
                            &mut entered,
                            l.t("Berichtswerte erfasst", "Valori da relazione"),
                        )
                        .changed()
                    {
                        if entered {
                            q.declared.insert(s, Energy::default());
                        } else {
                            q.declared.remove(&s);
                            q.exclude.remove(&s);
                        }
                    }
                    if let Some(v) = q.declared.get_mut(&s) {
                        val(
                            ui,
                            l.t("Nicht erneuerbar", "Non rinnovabile"),
                            &mut v.nonrenewable,
                            0.,
                            1e15,
                            0.01,
                            "kWh/a",
                        );
                        val(
                            ui,
                            l.t("Erneuerbar", "Rinnovabile"),
                            &mut v.renewable,
                            0.,
                            1e15,
                            0.01,
                            "kWh/a",
                        );
                    }
                }
                if q.method == Method::Model || q.declared.contains_key(&s) {
                    share(
                        ui,
                        l,
                        s,
                        &mut q.exclude,
                        l.t("Weitere Abzüge", "Altre esclusioni"),
                        false,
                    );
                }
                if let Some((e, eligible)) = q.service(site, s) {
                    pair(ui, l.t("Angerechnet", "Ammesso"), energy(l, eligible));
                    pair(
                        ui,
                        l.t("Gesamtbedarf", "Fabbisogno totale"),
                        energy(l, e.total()),
                    );
                } else {
                    text(
                        ui,
                        l.t(
                            "Anteile, Abzüge und Vollständigkeit prüfen.",
                            "Verificare quote, esclusioni e completezza.",
                        ),
                    );
                }
            });
        }
        if self.stale(cfg) {
            ui.add_space(6.);
            note(ui,l.t("Der Methodenwechsel entfernt die Angaben der bisherigen Methode und gegebenenfalls manuell gesetzte Prozentsätze beim Übernehmen.","Applicando il cambio di metodo vengono rimossi i dati del metodo precedente e le eventuali percentuali manuali."),true);
            ui.checkbox(
                &mut self.clear,
                l.t(
                    "Entfallende Werte beim Übernehmen entfernen",
                    "Rimuovere i dati non più utilizzati quando si applica",
                ),
            );
        }
    }
    pub(super) fn scope(&mut self, ui: &mut Ui, l: Lang, r: Option<&Summary>) {
        let v = &mut self.data;
        heading(
            ui,
            l.t("Antrag und Einstufung", "Domanda e classificazione"),
        );
        let dates = l.t("Antragsdatum", "Data della domanda");
        ui.horizontal_wrapped(|ui| {
            text(ui, dates);
            ui.add(
                TextEdit::singleline(&mut v.date)
                    .desired_width(140.)
                    .hint_text(l.t("JJJJ-MM-TT", "AAAA-MM-GG"))
                    .char_limit(10),
            );
        });
        ui.checkbox(
            &mut v.current,
            l.t(
                "Fassung 2026 für den Antrag geprüft",
                "Applicabilità del testo 2026 verificata",
            ),
        );
        ComboBox::from_id_salt("fer-classification")
            .width(ui.available_width() - 12.)
            .selected_text(v.intervention.label(l))
            .show_ui(ui, |ui| {
                for x in [
                    Intervention::Unspecified,
                    Intervention::New,
                    Intervention::First,
                    Intervention::Second,
                    Intervention::Plant,
                    Intervention::Other,
                ] {
                    ui.selectable_value(&mut v.intervention, x, x.label(l));
                }
            });
        if let Some(s) = r {
            pair(
                ui,
                l.t("Gebäude laut Vorlage", "Edificio nel modello"),
                if s.public {
                    l.t("Öffentlich", "Pubblico")
                } else {
                    l.t("Privat", "Privato")
                },
            );
        }
        text(ui,l.t("Die Angaben J6, J8 und I8 in „Klimastandort und Nutzung“ bleiben getrennt. Bei Erweiterungen Alt- und Neubau abgrenzen.","I dati J6, J8 e I8 in «Località climatica e uso» restano separati. Negli ampliamenti distinguere parte esistente e nuova."));
        if v.intervention != Intervention::New {
            heading(
                ui,
                l.t(
                    "Bestandsgebäude · gesamte Hülle",
                    "Edificio esistente · intero involucro",
                ),
            );
            let x = &mut v.survey.renovation;
            fer_optional(
                ui,
                l,
                l.t(
                    "Wärmeübertragende Bruttofläche",
                    "Superficie disperdente lorda",
                ),
                &mut x.envelope_m2,
                "m²",
                0.00001,
                1e10,
            );
            fer_optional(
                ui,
                l,
                l.t("Davon betroffen", "Superficie interessata"),
                &mut x.treated_m2,
                "m²",
                0.,
                1e10,
            );
            pair(ui, l.t("Eingriffsanteil", "Incidenza"), pct(l, x.ratio()));
            text(
                ui,
                l.t(
                    "Opake und transparente Flächen des gesamten Gebäudes berücksichtigen.",
                    "Includere superfici opache e trasparenti dell’intero edificio.",
                ),
            );
            heading(
                ui,
                l.t("Heizung oder Kühlung", "Riscaldamento o raffrescamento"),
            );
            tri(
                ui,
                l,
                l.t(
                    "Art der Erzeugung geändert",
                    "Tipologia di generazione cambiata",
                ),
                &mut x.generation,
            );
            tri(
                ui,
                l,
                l.t("Verteilung erneuert", "Distribuzione sostituita"),
                &mut x.distribution,
            );
            tri(
                ui,
                l,
                l.t("Wärmeabgabe erneuert", "Emissione sostituita"),
                &mut x.emission,
            );
            tri(
                ui,
                l,
                l.t(
                    "Umstellung auf Einzelanlagen oder Abtrennung mit Umbau",
                    "Passaggio a impianti individuali o distacco con riassetto",
                ),
                &mut x.separate,
            );
            tri(
                ui,
                l,
                l.t(
                    "Anlage versorgt das ganze Gebäude",
                    "Impianto al servizio dell’intero edificio",
                ),
                &mut x.whole,
            );
            if let Some(p) = x.proposed() {
                text(
                    ui,
                    &format!("{}   ·   {}", l.t("Vorschlag", "Proposta"), p.label(l)),
                );
                if p != v.intervention
                    && row(
                        ui,
                        "fer-pick",
                        "ClipboardList",
                        l.t("Vorschlag wählen", "Seleziona proposta"),
                    )
                {
                    v.intervention = p
                }
            } else {
                text(
                    ui,
                    l.t(
                        "Weitere Angaben für die Einstufung nötig.",
                        "Servono altri dati per la classificazione.",
                    ),
                );
            }
        }
        for (id, key) in [
            ("281025", "D.M. 28.10.2025 · 1.4.1"),
            ("fer", "D.Lgs. 199/2021 · III A–E"),
            (
                "province",
                l.t("Agentur für Energie Südtirol", "Agenzia CasaClima"),
            ),
        ] {
            if let Some(url) = kh::review::source_url(id) {
                ui.hyperlink_to(key, url);
            }
        }
    }
    pub(super) fn proof(&mut self, ui: &mut Ui, l: Lang, run: Option<&Run>) {
        let v = &mut self.data;
        let q = &mut v.survey;
        heading(
            ui,
            l.t(
                "Anrechenbarkeit dokumentieren",
                "Documentare l’ammissibilità",
            ),
        );
        tri(
            ui,
            l,
            l.t(
                "Erneuerbarer Strom für direkte Widerstandswärme angesetzt",
                "Elettricità rinnovabile conteggiata per effetto Joule",
            ),
            &mut q.joule,
        );
        if q.joule == Some(true) {
            tri(
                ui,
                l,
                l.t(
                    "Betroffene Einheiten mindestens Klasse B",
                    "Unità interessate almeno in classe B",
                ),
                &mut q.class_b,
            );
            text(
                ui,
                l.t(
                    "Die Energieklasse der Einheit mit eigenem Beleg nachweisen.",
                    "Documentare la classe dell’unità con una prova specifica.",
                ),
            );
        }
        text(
            ui,
            l.t("Quelle, Methode und Ausnahmen", "Fonte, metodo e deroghe"),
        );
        ui.add(
            TextEdit::singleline(&mut q.reference)
                .desired_width(ui.available_width() - 14.)
                .char_limit(500),
        );
        if q.method != Method::Preview {
            ui.checkbox(
                &mut q.confirmed,
                l.t(
                    "Anteile, Hilfsenergie und Abzüge geprüft",
                    "Quote, ausiliari ed esclusioni verificati",
                ),
            );
        }
        ui.add_space(8.);
        heading(ui, l.t("Effizientes Netz · B.4", "Rete efficiente · B.4"));
        ui.checkbox(
            &mut v.network,
            l.t(
                "Netzausnahme beantragen",
                "Richiedere la deroga per rete efficiente",
            ),
        );
        if v.network {
            tri(
                ui,
                l,
                l.t(
                    "Heizbedarf vollständig aus effizienter Fernwärme",
                    "Fabbisogno invernale interamente da rete efficiente",
                ),
                &mut q.full_heat,
            );
            tri(
                ui,
                l,
                l.t(
                    "Kühlbedarf vollständig aus effizienter Fernkälte",
                    "Fabbisogno estivo interamente da rete efficiente",
                ),
                &mut q.full_cooling,
            );
            if q.full_cooling == Some(true) {
                text(
                    ui,
                    l.t(
                        "Nachweis des Kälteversorgers",
                        "Attestazione del fornitore di freddo",
                    ),
                );
                ui.add(
                    TextEdit::singleline(&mut q.cooling_reference)
                        .desired_width(ui.available_width() - 14.)
                        .char_limit(500),
                );
            }
            text(ui,l.t("Fernwärmenetz mit der Agenturliste abgleichen. Eine Fernkälteerklärung erfordert eine separate Prüfung.","Verificare il teleriscaldamento con l’elenco dell’Agenzia. Il teleraffrescamento richiede una verifica separata."));
        }
        if let Some(r) = run {
            heading(
                ui,
                l.t(
                    "Belege im berechneten Stand",
                    "Documenti nello stato calcolato",
                ),
            );
            for i in r.result.review.checks.iter().filter(|i| {
                i.id.starts_with("national-")
                    && matches!(
                        i.outcome,
                        Outcome::Review | Outcome::Document | Outcome::Exception
                    )
            }) {
                pair(ui, i.label(l), i.outcome.label(l));
            }
        }
        text(ui,l.t("Die Unterlagen unter „Anforderungen“ dem berechneten Stand zuordnen. Eine Erklärung ersetzt keinen Beleg.","Associare i documenti allo stato calcolato in «Requisiti». Una dichiarazione richiede riscontri."));
    }
}
