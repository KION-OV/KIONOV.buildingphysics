use super::sun::tri;
use super::*;
use review::moisture::{self as data, Choice, Entry, Interior, Summary, Survey, System};
mod graphs;
mod weather;

#[derive(Default)]
pub(super) struct Editor {
    pub(super) page: usize,
    key: String,
    chart: graphs::Selection,
}
fn scope(v: &Entry, l: Lang) -> &'static str {
    match v.required {
        Some(true) => l.t("Nachweis erforderlich", "Verifica obbligatoria"),
        Some(false) if !v.years.is_empty() => l.t("Zusätzliche Berechnung", "Calcolo aggiuntivo"),
        Some(false) => l.t("Keine Pflicht aus 4.4", "Non richiesto dal punto 4.4"),
        None => l.t("Pflicht klären", "Obbligo da verificare"),
    }
}
fn label(v: &Entry, l: Lang) -> String {
    let extra = if !v.years.is_empty() {
        format!(
            " · {}",
            if v.outcome == Outcome::Met {
                l.t("Rechnerisch erfüllt", "Entro i limiti di calcolo")
            } else {
                v.outcome.label(l)
            }
        )
    } else {
        String::new()
    };
    format!("{} · {}{}", v.key, scope(v, l), extra)
}
impl Editor {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        a: &mut review::Audit,
        run: &Run,
        settings: &Settings,
    ) {
        let Some(m) = run.result.review.moisture.as_ref() else {
            return;
        };
        chip(
            ui,
            &[
                l.t("Aufbauten", "Stratigrafie"),
                l.t("Monatsklima", "Clima mensile"),
                l.t("Monatsbilanz", "Bilancio mensile"),
            ],
            &mut self.page,
            "kh-moisture",
        );
        ui.add_space(6.);
        if *a != settings.audit {
            note(ui,l.t("Die Ergebnisse gelten bis zur Übernahme für den vorigen Stand.","I risultati si riferiscono alla versione precedente fino all’applicazione delle modifiche."),false);
        }
        let cfg = &mut a.moisture;
        if self.page == 1 {
            weather::show(ui, l, cfg, m);
            return;
        }
        if self.page == 0 {
            for id in &m.orphan {
                if cfg.elements.contains_key(id)
                    && row(
                        ui,
                        &format!("kh-stale-{id}"),
                        "History",
                        &format!(
                            "{id} · {}",
                            l.t(
                                "Verwaisten Eintrag entfernen",
                                "Elimina voce senza elemento"
                            )
                        ),
                    )
                {
                    cfg.elements.remove(id);
                }
            }
        }
        let visible =
            |v: &&Entry| self.page == 0 || !v.years.is_empty() || v.required == Some(true);
        let Some(v) = m
            .elements
            .iter()
            .filter(visible)
            .find(|v| v.key == self.key)
            .or_else(|| m.elements.iter().find(visible))
        else {
            note(
                ui,
                if self.page == 0 {
                    l.t(
                        "Aufbauten aus der zugeordneten Gebäudehülle übernehmen.",
                        "Associare le stratigrafie dell’involucro del modello.",
                    )
                } else {
                    l.t("Zuerst Aufbau und Monatsklima festlegen. Bei freiwilliger Prüfung die Monatsrechnung einschalten.","Definire stratigrafia e clima mensile. Per la verifica facoltativa attivare il calcolo mensile.")
                },
                false,
            );
            return;
        };
        let mut selected = v.key.clone();
        ComboBox::from_id_salt("kh-moisture-product")
            .width(ui.available_width() - 9.)
            .selected_text(label(v, l))
            .show_ui(ui, |ui| {
                for e in m.elements.iter().filter(visible) {
                    ui.selectable_value(&mut selected, e.key.clone(), label(e, l));
                }
            });
        if self.key != selected {
            self.key = selected;
            self.chart = Default::default();
        }
        let v = m.elements.iter().find(|e| e.key == self.key).unwrap_or(v);
        ui.push_id(&v.key, |ui| {
            if self.page == 0 {
                let mut q = cfg.elements.get(&v.key).cloned().unwrap_or_default();
                let keep = q.clone();
                system(ui, l, &mut q, v, m);
                if keep != q {
                    if q == Choice::default() {
                        cfg.elements.remove(&v.key);
                    } else {
                        cfg.elements.insert(v.key.clone(), q);
                    }
                }
            } else {
                self.chart.show(ui, l, v);
            }
            for why in &v.reasons {
                note(ui, data::reason(why, l), true);
            }
        });
    }
}
fn system(ui: &mut Ui, l: Lang, q: &mut Choice, v: &Entry, m: &Summary) {
    text(ui, &v.positions.join(" · "));
    ComboBox::from_id_salt("kh-moisture-dam")
        .width(ui.available_width() - 9.)
        .selected_text(q.system.label(l))
        .show_ui(ui, |ui| {
            for k in [
                System::Unknown,
                System::Other,
                System::Etics,
                System::Interior,
                System::Core,
                System::TimberRoof,
            ] {
                ui.selectable_value(&mut q.system, k, k.label(l));
            }
        });
    if !m.new || q.affected.is_some() {
        tri(
            ui,
            l,
            l.t("Von Sanierung betroffen", "Oggetto di risanamento"),
            &mut q.affected,
        );
    }
    ui.checkbox(
        &mut q.required,
        l.t(
            "Agentur fordert einen zusätzlichen Nachweis",
            "Verifica aggiuntiva richiesta dall’Agenzia",
        ),
    );
    if q.system == System::Etics {
        heading(
            ui,
            l.t("4.3 · Verarbeitung des WDVS", "4.3 · Posa del cappotto"),
        );
        field(
            ui,
            l.t("Ausführungsbeleg", "Documento di posa"),
            &mut q.installation,
        );
        field(
            ui,
            l.t("ETA des Systems, empfohlen", "ETA del sistema, consigliata"),
            &mut q.eta,
        );
        text(ui,l.t("Den Normverweis mit der Agentur klären. Die Richtlinie nennt UNI 15715, der Bauteilkatalog UNI/TR 11715.","Chiarire con l’Agenzia il riferimento alla norma. La direttiva cita UNI 15715, il catalogo UNI/TR 11715."));
    }
    heading(
        ui,
        l.t("D.2 · Wasserdampfdiffusion", "D.2 · Diffusione del vapore"),
    );
    ui.checkbox(
        &mut q.external,
        l.t("Externen Nachweis verwenden", "Usa verifica esterna"),
    );
    if q.external {
        note(ui,l.t("D.3 und D.4 bei externer instationärer Rechnung prüfen. Unterlagen im Prüfergebnis zuordnen.","Per il calcolo dinamico esterno verificare D.3 e D.4. Allegare i documenti nelle verifiche."),false);
    } else {
        if v.required != Some(true) || q.calculate {
            ui.checkbox(
                &mut q.calculate,
                l.t(
                    "Auch ohne Pflicht monatlich rechnen",
                    "Calcola anche senza obbligo",
                ),
            );
        }
        if q.calculate
            || v.required == Some(true)
            || q.required
            || matches!(
                q.system,
                System::TimberRoof | System::Core | System::Interior
            )
        {
            text(ui,l.t("Das Monatsverfahren setzt voraus, dass sich Materialkennwerte mit der Feuchte kaum ändern und kapillarer Transport, Luftströmung und hygroskopische Speicherung vernachlässigbar sind.","Il metodo richiede proprietà quasi indipendenti dall’umidità e un contributo trascurabile di capillarità, flussi d’aria e accumulo igroscopico."));
            tri(
                ui,
                l,
                l.t("Voraussetzungen erfüllt", "Ipotesi rispettate"),
                &mut q.applicable,
            );
            let mut limit = q.allowance();
            if val(
                ui,
                l.t(
                    "Aufnehmbare Menge laut nationalem Anhang",
                    "Quantità ammissibile da appendice nazionale",
                ),
                &mut limit,
                0.01,
                500.,
                1.,
                "g/m²",
            ) {
                q.limit = Some(limit);
            }
            if !v.outdoor || q.boundary.is_some() {
                weather::adjacent(ui, l, q, v);
            }
        }
    }
    field(
        ui,
        l.t("Nachweis oder Begründung", "Verifica o motivazione"),
        &mut q.reference,
    );
    text(
        ui,
        l.t(
            "Anlage 8 · 4.4, 5.8 und D.2 bis D.4. Das Ergebnis dient der Vorprüfung.",
            "Allegato 8 · 4.4, 5.8 e da D.2 a D.4. Verifica preliminare.",
        ),
    );
}
