use super::*;
use fer::electricity::{Comparison, Electrical, Inputs, Location, Reason, Reference};

impl Draft {
    pub(super) fn power(&mut self, ui: &mut Ui, l: Lang, v: Option<&Summary>) {
        heading(
            ui,
            l.t(
                "Strom aus erneuerbaren Quellen",
                "Elettricità da fonti rinnovabili",
            ),
        );
        text(ui,l.t("Zusatzprüfung nach Anhang III B.3, B.5 und C des G.v.D. 199/2021. Anwendbarkeit getrennt von den Vorgaben des Landes klären. Die Eingriffsart und die Fassung stehen unter Eingriff.","Verifica integrativa dell’Allegato III B.3, B.5 e C del D.Lgs. 199/2021. Verificare l’applicabilità separatamente dalle disposizioni provinciali. Impostare versione e categoria in Intervento."));
        let Some(q) = self.data.survey.electrical.as_mut() else {
            if row(
                ui,
                "national-electric-add",
                "Plus",
                l.t("Zusatzprüfung anlegen", "Aggiungi verifica"),
            ) {
                self.data.survey.electrical = Some(Inputs::default());
            }
            return;
        };
        heading(
            ui,
            l.t(
                "PV-Anlage aus der Jahresbilanz",
                "Impianto FV del bilancio annuo",
            ),
        );
        ComboBox::from_id_salt("fer-position")
            .width(ui.available_width() - 12.)
            .selected_text(q.location.label(l))
            .show_ui(ui, |ui| {
                for k in [
                    Location::Unknown,
                    Location::Building,
                    Location::Appurtenance,
                    Location::Ground,
                ] {
                    ui.selectable_value(&mut q.location, k, k.label(l));
                }
            });
        if q.location == Location::Appurtenance {
            tri(
                ui,
                l,
                l.t("Fläche direkt angrenzend", "Area confinante"),
                &mut q.adjacent,
            );
            fer_optional(
                ui,
                l,
                l.t(
                    "Angrenzende Fläche ohne Gebäude",
                    "Area confinante esclusa impronta",
                ),
                &mut q.adjoining_area,
                "m²",
                0.0001,
                1e10,
            );
        } else if q.adjacent.is_some() || q.adjoining_area.is_some() {
            note(
                ui,
                l.t(
                    "Angaben zur Zubehörfläche sind noch vorhanden.",
                    "Sono presenti dati della pertinenza.",
                ),
                true,
            );
            if ui
                .button(l.t(
                    "Angaben zur Zubehörfläche entfernen",
                    "Rimuovi dati pertinenza",
                ))
                .clicked()
            {
                q.adjacent = None;
                q.adjoining_area = None;
            }
        }
        text(ui,l.t("Freiflächen-PV wird hier mit 0 kW angesetzt. Die Erzeugung in der Jahresbilanz bleibt erhalten.","Per il fotovoltaico a terra si considerano 0 kW in questa verifica. La produzione resta nel bilancio annuo."));
        fer_optional(
            ui,
            l,
            l.t(
                "Weitere erneuerbare Stromerzeuger am Gebäude, ohne PV",
                "Altri generatori elettrici rinnovabili sull’edificio, escluso FV",
            ),
            &mut q.other_kw,
            "kW",
            0.,
            1e9,
        );
        tri(
            ui,
            l,
            l.t(
                "Technische Anforderungen nach C.1 belegt",
                "Specifiche tecniche C.1 documentate",
            ),
            &mut q.standards,
        );
        tri(
            ui,
            l,
            l.t(
                "Dachmontage C.3 zusätzlich belegt",
                "Montaggio C.3 documentato separatamente",
            ),
            &mut q.mounting,
        );
        text(
            ui,
            l.t(
                "Ein Widerspruch zur Dachbelegung bleibt sichtbar.",
                "Un conflitto con la disposizione sul tetto resta visibile.",
            ),
        );
        text(
            ui,
            l.t(
                "Quelle zu Standort, Leistung und Montage",
                "Fonte per posizione, potenza e montaggio",
            ),
        );
        ui.add(
            TextEdit::singleline(&mut q.source)
                .desired_width(f32::INFINITY)
                .char_limit(500),
        );
        tri(
            ui,
            l,
            l.t(
                "Technischer Bericht nach Art. 8 erforderlich",
                "Relazione tecnica art. 8 dovuta",
            ),
            &mut q.report_required,
        );
        if self.dirty() {
            text(
                ui,
                l.t(
                    "Übernehmen, um die Prüfung zu aktualisieren.",
                    "Applicare per aggiornare la verifica.",
                ),
            );
        } else if let Some(r) = v.and_then(|s| s.electrical.as_ref()) {
            show(ui, l, r);
        }
        if ui
            .button(l.t(
                "Strom- und Referenzprüfung entfernen",
                "Rimuovi verifiche elettrica e di riferimento",
            ))
            .clicked()
        {
            self.data.survey.electrical = None;
        }
    }
    pub(super) fn comparison(&mut self, ui: &mut Ui, l: Lang, v: Option<&Summary>) {
        heading(
            ui,
            l.t(
                "Technische oder wirtschaftliche Ausnahme",
                "Deroga tecnica o economica",
            ),
        );
        let Some(q) = self.data.survey.electrical.as_mut() else {
            text(
                ui,
                l.t(
                    "Zuerst unter Strom die Zusatzprüfung anlegen.",
                    "Attivare prima la verifica in Elettricità.",
                ),
            );
            return;
        };
        ComboBox::from_id_salt("fer-exception")
            .width(ui.available_width() - 12.)
            .selected_text(q.reason.label(l))
            .show_ui(ui, |ui| {
                for k in [Reason::Regular, Reason::Technical, Reason::Economic] {
                    ui.selectable_value(&mut q.reason, k, k.label(l));
                }
            });
        text(ui,l.t("D.1 verlangt die Begründung zu allen verfügbaren Technologien. D.2 und D.3 betreffen Neubauten und größere Renovierungen erster Stufe. Die regulären Ergebnisse bleiben im Bericht.","D.1 richiede di motivare tutte le opzioni tecnologiche. D.2 e D.3 riguardano nuove costruzioni e ristrutturazioni importanti di primo livello. Il rapporto conserva i risultati ordinari."));
        if q.reason == Reason::Regular {
            return;
        }
        tri(
            ui,
            l,
            l.t(
                "Alle Technologien beurteilt",
                "Tutte le tecnologie esaminate",
            ),
            &mut q.options,
        );
        if !matches!(
            self.data.intervention,
            Intervention::New | Intervention::First
        ) {
            return;
        }
        text(ui,l.t("Vom Erzeuger jährlich abzugebende Wärme oder Kälte des staatlichen Referenzgebäudes eingeben. Die saisonalen Wirkungsgrade enthalten den Primärenergiefaktor. Die Hilfsenergie getrennt als nicht erneuerbare Primärenergie eintragen.","Inserire il calore o il freddo annuo che il generatore deve fornire nell’edificio di riferimento nazionale. I rendimenti stagionali includono il fattore di energia primaria. Indicare a parte gli ausiliari in energia primaria non rinnovabile."));
        for service in THERMAL {
            ui.push_id(service.code(), |ui| {
                let mut r = q.reference.get(&service).cloned().unwrap_or_default();
                let eta = if service == Service::Heating {
                    1.54
                } else {
                    1.28
                };
                tri(
                    ui,
                    l,
                    &format!("{}   ·   η {}", service.label(l), l.num(eta, 2)),
                    &mut r.present,
                );
                if r.present == Some(true) {
                    fer_optional(
                        ui,
                        l,
                        l.t(
                            "Vom Erzeuger abzugeben",
                            "Fabbisogno da fornire dal generatore",
                        ),
                        &mut r.generator_output,
                        "kWh/a",
                        0.,
                        1e15,
                    );
                    fer_optional(
                        ui,
                        l,
                        l.t(
                            "Hilfsenergie, nicht erneuerbar",
                            "Ausiliari non rinnovabili",
                        ),
                        &mut r.aux_nren,
                        "kWh/a",
                        0.,
                        1e15,
                    );
                } else if r.generator_output.is_some() || r.aux_nren.is_some() {
                    if ui
                        .button(l.t("Energiewerte entfernen", "Rimuovi valori energetici"))
                        .clicked()
                    {
                        r.generator_output = None;
                        r.aux_nren = None;
                    }
                }
                if r == Reference::default() {
                    q.reference.remove(&service);
                } else {
                    q.reference.insert(service, r);
                }
            });
        }
        text(
            ui,
            l.t(
                "Quelle des Referenzgebäudes",
                "Fonte dell’edificio di riferimento",
            ),
        );
        ui.add(
            TextEdit::singleline(&mut q.reference_source)
                .desired_width(f32::INFINITY)
                .char_limit(500),
        );
        if self.dirty() {
            text(
                ui,
                l.t(
                    "Übernehmen, um die Prüfung zu aktualisieren.",
                    "Applicare per aggiornare la verifica.",
                ),
            );
        } else if let Some(c) = v.and_then(|s| s.electrical.as_ref()?.comparison.as_ref()) {
            compare(ui, l, c);
        }
    }
}

fn show(ui: &mut Ui, l: Lang, r: &Electrical) {
    heading(ui, l.t("Vergleich der Leistung", "Confronto della potenza"));
    if !r.current {
        note(
            ui,
            l.t(
                "Datum, Eingriff und räumliche Geltung prüfen.",
                "Verificare data, intervento e ambito territoriale.",
            ),
            true,
        );
    }
    for (k, u, v) in r.rows(l) {
        pair(ui, k, format!("{} {u}", val(l, v)));
    }
    for (k, status) in r.checks(l) {
        pair(ui, k, status.label(l));
    }
}
fn val(l: Lang, q: Option<f64>) -> String {
    q.map(|v| l.num(v, 6)).unwrap_or_else(|| "–".into())
}
fn compare(ui: &mut Ui, l: Lang, c: &Comparison) {
    heading(ui, "EP H+C+W,nren   /   D.3");
    note(ui, c.outcome.label(l), c.outcome != Outcome::Met);
    for s in &c.services {
        pair(
            ui,
            s.service.label(l),
            format!("{} / {} kWh", val(l, s.project), val(l, s.reference)),
        );
        if s.conflict {
            note(
                ui,
                l.t(
                    "Als abwesend angegeben, aber mit Energie belegt.",
                    "Dichiarato assente ma con energia attribuita.",
                ),
                true,
            );
        }
    }
    pair(
        ui,
        l.t("Projekt", "Progetto"),
        format!("{} kWh/m²a", val(l, c.project_index)),
    );
    pair(
        ui,
        l.t("Referenz", "Riferimento"),
        format!("{} kWh/m²a", val(l, c.reference_index)),
    );
    pair(
        ui,
        l.t("Referenz abzüglich Projekt", "Riferimento meno progetto"),
        format!("{} kWh/a", val(l, c.difference)),
    );
    text(ui,l.t("Der Projektwert muss unter dem Referenzwert liegen. Die Projektdaten kommen aus dem bestätigten Ansatz der Energiedienste.","Il valore di progetto deve essere inferiore al riferimento. I dati del progetto derivano dal metodo confermato per i servizi energetici."));
}
