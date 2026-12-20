use super::*;
use review::radon::{self as map, Protection, Zone};

fn choice(ui: &mut Ui, l: Lang, key: &str, label: &str, value: &mut Option<bool>) {
    ui.push_id(key, |ui| {
        let answers = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            ui.selectable_value(value, None, l.t("Offen", "Aperto"));
            ui.selectable_value(value, Some(true), l.t("Ja", "Sì"));
            ui.selectable_value(value, Some(false), l.t("Nein", "No"));
        };
        let w = ui.available_width();
        let lab = egui::Label::new(egui::RichText::new(label).font(font(13.)).color(DIM)).wrap();
        if w < 390. {
            ui.add(lab);
            ui.horizontal(answers);
        } else {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(w - 188., 30.),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(w - 188.);
                        ui.add(lab)
                    },
                );
                ui.horizontal(answers);
            });
        }
    });
}

pub(super) fn radon(ui: &mut Ui, l: Lang, s: &Study, r: &mut Protection) {
    heading(ui, l.t("Radonschutz", "Protezione dal radon"));
    let city = &s.project.site.city;
    let site = map::find(city);
    let select = r.municipality.and_then(map::district);
    let suggestion = site
        .map(|q| format!("{} · {}", l.t("Vorschlag", "Proposta"), q.label(l)))
        .unwrap_or_else(|| l.t("Gemeinde wählen", "Seleziona comune").into());
    let display = select
        .map(|q| q.label(l))
        .unwrap_or_else(|| suggestion.clone());
    let mut list = map::TOWNS.to_vec();
    list.sort_by_key(|x| x.label(l));
    ComboBox::from_id_salt("nature-site")
        .width(ui.available_width() - 12.)
        .selected_text(display)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut r.municipality, None, &suggestion);
            for d in list {
                ui.selectable_value(&mut r.municipality, Some(d.0), d.label(l));
            }
        });
    if r.municipality.is_none() {
        if let Some(d) = site {
            if row(
                ui,
                "nature-area-confirm",
                "Check",
                &format!(
                    "{} · {}",
                    l.t("Gemeinde bestätigen", "Conferma comune"),
                    d.label(l)
                ),
            ) {
                r.municipality = Some(d.0);
            }
        }
    } else if select.zip(site).is_some_and(|(x, y)| x.0 != y.0) {
        note(
            ui,
            &format!(
                "{} · {}",
                l.t("Projektort prüfen", "Verificare il comune"),
                city
            ),
            true,
        );
    }
    let area = r.municipality.and_then(map::district).or(site);
    if let Some(d) = area {
        text(ui, &format!("{} · 2026", d.3.label(l)));
        if let Some(q) = d.caution(l) {
            note(
                ui,
                &format!(
                    "{} · 021{:03} · DE {} / IT {} Bq/m³. {q}",
                    l.t("Tabellenwert D4", "Valore in tabella D4"),
                    d.0,
                    d.indicator(Lang::De),
                    d.indicator(Lang::It)
                ),
                true,
            );
        }
        if d.3 == Zone::Research {
            note(
                ui,
                l.t(
                    "Einstufung mit Messungen im Erdgeschoss klären.",
                    "Chiarire la classificazione con misure al piano terra.",
                ),
                true,
            );
        } else if d.3 == Zone::Precaution {
            note(
                ui,
                l.t(
                    "Örtliches Risiko und zusätzliche Vorsorge prüfen.",
                    "Valutare il rischio locale e misure aggiuntive.",
                ),
                true,
            );
        }
    }
    if let Some(link) = review::source_url(if l == Lang::De { "620261" } else { "620262" }) {
        ui.hyperlink_to(
            l.t("Radonkarte der Provinz", "Mappa radon della Provincia"),
            link,
        );
    }
    let inferred = map::at_ground(&s.case().model);
    let yes = if inferred {
        l.t("Ja", "Sì")
    } else {
        l.t("Nein", "No")
    };
    choice(
        ui,
        l,
        "ground",
        &format!(
            "{} · CAD {yes}",
            l.t(
                "Wohn- oder beheizte Räume am Erdreich",
                "Locali abitati o riscaldati a contatto col terreno"
            )
        ),
        &mut r.contact,
    );
    text(ui,l.t("Geplante Maßnahmen nach Tabelle 8. Belege in der Prüfliste zuordnen.","Misure di progetto secondo tabella 8. Collegare i documenti nella lista delle verifiche."));
    choice(
        ui,
        l,
        "base",
        l.t(
            "Basis · Abdichtung und Durchführungen",
            "Base · Tenuta e attraversamenti",
        ),
        &mut r.basic,
    );
    let ground = r.contact.unwrap_or(inferred);
    let risk =
        area.is_none_or(|d| matches!(d.3, Zone::Priority | Zone::Research | Zone::Precaution));
    if risk && !ground || r.basement.is_some() {
        choice(
            ui,
            l,
            "basement",
            l.t(
                "Typ 1 · Kellertrennung und Schächte",
                "Tipo 1 · Cantina e cavedi",
            ),
            &mut r.basement,
        );
    }
    if ground || r.slab.is_some() {
        choice(
            ui,
            l,
            "slab",
            l.t(
                "Typ 2 · Platte und Wände oder Absaugung",
                "Tipo 2 · Platea e pareti o aspirazione",
            ),
            &mut r.slab,
        );
    }
    if risk && ground || r.extraction.is_some() || r.qualified {
        choice(
            ui,
            l,
            "gas",
            l.t(
                "Bedeutende Maßnahmen · Radonableitung",
                "Misure rilevanti · Allontanamento del radon",
            ),
            &mut r.extraction,
        );
        ui.checkbox(
            &mut r.qualified,
            l.t(
                "Standortgutachten einer qualifizierten Fachkraft",
                "Perizia per il sito di tecnico qualificato",
            ),
        );
        if r.qualified {
            text(
                ui,
                l.t(
                    "Den Standortwert unter Messwerte eintragen und das Gutachten beilegen.",
                    "Inserire il valore del sito nella scheda Misure e allegare la perizia.",
                ),
            );
        }
    }
    if let Some(d) = area {
        ui.add_space(8.);
        let title = l.t("Zeichenhilfe 2026 · Radon", "Guida 2026 · Radon");
        egui::CollapsingHeader::new(title).id_salt(("radon-guide",s.selected)).show(ui,|ui|{
            text(ui,&format!("D3 · {} · 021{:03}",d.key(l),d.0));
            pair(ui,l.t("D4 · Tabellenwert","D4 · Valore tabellare"),format!("{} Bq/m³",d.indicator(l)));
            text(ui,l.t("Der Wert stammt aus der Zeichenhilfe. Einen am Gebäude gemessenen Wert unter Messwerte eintragen.","Valore della guida al disegno. Inserire una misura effettuata nell’edificio nella scheda Misure."));
            if d.indicator(l)<300 {
                text(ui,l.t("D6–D9 sind optionale Angaben für die Arbeitskopie. Unbeantwortete Fragen bleiben leer.","Le risposte D6–D9 sono facoltative per la copia di lavoro. I campi senza risposta rimangono vuoti."));
                let v=&mut r.ventilation;
                choice(ui,l,"kit-6",l.t("D6 · Jede Wohnung mit Lüftung nach Abschnitt 4.1","D6 · Ventilazione in ogni alloggio secondo il punto 4.1"),&mut v.all_dwellings);
                choice(ui,l,"kit-7",l.t("D7 · Luftmengen ausgeglichen oder leichter Überdruck","D7 · Portate bilanciate o lieve sovrappressione"),&mut v.balance);
                choice(ui,l,"kit-8",l.t("D8 · Ansaugung mindestens 1,50 m über Gelände","D8 · Presa d’aria ad almeno 1,50 m dal suolo"),&mut v.intake);
                choice(ui,l,"kit-9",l.t("D9 · Ganzjähriger Betrieb","D9 · Funzionamento tutto l’anno"),&mut v.year_round);
            }
            if let Some(a)=map::kit::Sheet::new(city,inferred,r,l){
                if let Some(base)=a.provincial{
                    pair(ui,l.t("Tabelle 8","Tabella 8"),base.label(l));
                }
                if let Some(sheet)=a.worksheet{
                    pair(ui,&format!("{} D{}",l.t("Zeichenhilfe","Guida"),a.official_row),sheet.label(l));
                }
                if let Some(reason)=a.blocked{
                    note(ui,reason,true);
                }else{
                    text(ui,l.t("Nach dem Übernehmen unter Pläne → DXF-Hilfe zusammen mit den Geometrietabellen exportieren.","Dopo aver applicato i dati, esportarli con le tabelle di geometria da Tavole → Guida DXF."));
                }
            }
            if let Some(url)=review::source_url(l.t("1223","1225")){
                ui.hyperlink_to(l.t("Zeichenhilfe der Agentur","Guida dell’Agenzia"),url);
            }
        });
    }
    ui.add_space(12.);
}
