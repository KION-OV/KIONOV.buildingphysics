use super::generator::form::opt;
use super::sun::tri;
use super::*;

#[derive(Default)]
pub(super) struct Editor {
    pub(super) page: usize,
    filter: usize,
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
        let Some(s) = run.result.review.automation.as_ref() else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for (i, key) in [
                l.t("Prüfung", "Verifica"),
                l.t("Geltung", "Ambito"),
                l.t("Regelung", "Regolazione"),
                l.t("Nichtwohnbau", "Non residenziale"),
                l.t("Beleg", "Documento"),
            ]
            .into_iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.page, i, key);
            }
        });
        if a.automation != settings.audit.automation
            || a.legal != settings.audit.legal
            || a.supply != settings.audit.supply
            || a.measures != settings.audit.measures
        {
            text(
                ui,
                l.t(
                    "Prüfung mit dem zuletzt übernommenen Stand.",
                    "Verifica riferita agli ultimi dati applicati.",
                ),
            );
        }
        let q = &mut a.automation;
        if !s.legal {
            text(ui,l.t("Die folgenden Fristen gelten für Südtirol. Diese Berechnung enthält nur die BACS-Klassen.","Le scadenze si riferiscono all’Alto Adige. Questo calcolo comprende solo le classi BACS."));
        }
        match self.page {
            0 => {
                if s.legal {
                    pair(
                        ui,
                        if s.explicit_date {
                            l.t("Prüftag", "Data di verifica")
                        } else {
                            l.t("Planstand laut Antrag", "Data domanda")
                        },
                        if s.as_of.is_empty() { "–" } else { &s.as_of },
                    );
                    if let Some(d) = &s.deadline {
                        pair(
                            ui,
                            l.t(
                                "Ausstattung nach Art. 4.9 c bis",
                                "Dotazione art. 4.9 c entro",
                            ),
                            d,
                        );
                    }
                }
                text(ui,l.t("Die Klasse wird im Bereich Gebäudeautomation berechnet. Für die rechtliche Prüfung zählen die einzelnen Funktionen und ihre Nachweise.","Classe calcolata in Automazione edificio. Per la verifica normativa contano le singole funzioni e i documenti."));
                ui.horizontal_wrapped(|ui| {
                    for (i, active, _) in s.classes() {
                        let (de, it) = services::automation::GROUPS[i];
                        tag(ui, &format!("{}  {active}  ", l.t(de, it)));
                    }
                });
                if s.legal {
                    generator::findings(ui, l, &s.checks, &mut self.filter);
                }
            }
            1 => {
                heading(ui, l.t("Anwendbarkeit", "Applicabilità"));
                field(
                    ui,
                    l.t(
                        "Prüftag · JJJJ-MM-TT, sonst Antragsdatum",
                        "Data verifica · AAAA-MM-GG, altrimenti data domanda",
                    ),
                    &mut q.as_of,
                );
                if !q.as_of.is_empty() && q.date().is_none() {
                    text(ui, l.t("Datum prüfen", "Verificare data"));
                }
                if !s.new {
                    opt(
                        ui,
                        l,
                        l.t(
                            "Wesentlich erneuerte Hülle",
                            "Involucro rinnovato sostanzialmente",
                        ),
                        &mut q.envelope_percent,
                        "%",
                        0.,
                        100.,
                    );
                    opt(
                        ui,
                        l,
                        l.t("Erweiterung der Nutzfläche", "Ampliamento superficie utile"),
                        &mut q.extension_percent,
                        "%",
                        0.,
                        100000.,
                    );
                    tri(
                        ui,
                        l,
                        l.t(
                            "Wärmeerzeuger ausgetauscht",
                            "Generatore di calore sostituito",
                        ),
                        &mut a.supply.replacement,
                    );
                    tri(
                        ui,
                        l,
                        l.t(
                            "Kälteerzeuger ausgetauscht",
                            "Generatore di freddo sostituito",
                        ),
                        &mut q.cooler_replaced,
                    );
                }
                if matches!(s.usage, 0 | 4) {
                    tri(
                        ui,
                        l,
                        l.t("Überwiegend Wohnnutzung", "Uso prevalente residenziale"),
                        &mut q.residential,
                    );
                    tri(
                        ui,
                        l,
                        l.t("Mehrfamiliengebäude", "Edificio plurifamiliare"),
                        &mut q.multiple,
                    );
                }
                if s.new && s.residence != Some(true) {
                    tri(
                        ui,
                        l,
                        l.t(
                            "Zweckbestimmung Art. 23 Abs. 1 f oder g",
                            "Destinazione art. 23 comma 1 f o g",
                        ),
                        &mut q.special_use,
                    );
                    tri(
                        ui,
                        l,
                        l.t(
                            "Als Nullemissionsgebäude geplant",
                            "Progettato a emissioni zero",
                        ),
                        &mut q.zero_emission,
                    );
                }
                if s.residence != Some(true) {
                    let mut kw = a.measures.get("hvac_kw").copied();
                    opt(
                        ui,
                        l,
                        l.t(
                            "Maßgebende Nennleistung nach Art. 4.9 c",
                            "Potenza nominale pertinente art. 4.9 c",
                        ),
                        &mut kw,
                        "kW",
                        0.,
                        1e8,
                    );
                    if let Some(n) = kw {
                        a.measures.insert("hvac_kw".into(), n);
                    } else {
                        a.measures.remove("hvac_kw");
                    }
                    text(ui,l.t("Heizung, Klimatisierung und mit Lüftung kombinierte Systeme einbeziehen. Maßgebende Leistung fachlich bestimmen.","Considerare riscaldamento, climatizzazione e sistemi combinati con ventilazione. Determinare la potenza pertinente."));
                }
            }
            2 => {
                heading(
                    ui,
                    l.t("Raumtemperatur und Wohnen", "Ambienti e abitazioni"),
                );
                tri(
                    ui,
                    l,
                    l.t(
                        "Temperatur je Raum oder Bereich selbsttätig geregelt",
                        "Temperatura autoregolata per ambiente o zona",
                    ),
                    &mut q.room_control,
                );
                text(ui,l.t("Mehrfamiliengebäude · ab 29.05.2026 bei Neubau oder größerer Renovierung","Edifici plurifamiliari · dal 29.05.2026 in caso di nuova costruzione o ristrutturazione importante"));
                tri(ui,l,l.t("Wärmeverbrauch laufend erfasst, Meldung bei Änderung und Wartungsbedarf","Misura continua dei consumi termici e avvisi per variazioni e manutenzione"),&mut q.monitoring);
                tri(
                    ui,
                    l,
                    l.t(
                        "Erzeugung, Verteilung, Speicherung und Nutzung wirksam gesteuert",
                        "Controllo efficace di generazione, distribuzione, accumulo e uso",
                    ),
                    &mut q.optimization,
                );
                tri(
                    ui,
                    l,
                    l.t(
                        "Energieverbrauch auf externe Signale anpassbar",
                        "Consumi adattabili a segnali esterni",
                    ),
                    &mut q.demand_response,
                );
            }
            3 => {
                heading(
                    ui,
                    l.t(
                        "Nichtwohngebäude · Art. 4.9 c–e",
                        "Non residenziale · art. 4.9 c–e",
                    ),
                );
                for (value, de, it) in [
                    (
                        &mut q.bacs,
                        "Gebäudeautomation installiert",
                        "Automazione installata",
                    ),
                    (
                        &mut q.lighting,
                        "Automatische Beleuchtungssteuerung",
                        "Controllo automatico dell’illuminazione",
                    ),
                    (
                        &mut q.accounting,
                        "Verbrauch überwachen, aufzeichnen, analysieren und anpassen",
                        "Monitorare, registrare, analizzare e adeguare i consumi",
                    ),
                    (
                        &mut q.benchmark,
                        "Kennwerte und Verlustanalyse mit Hinweisen für Betreiber",
                        "Confronti di efficienza, perdite e proposte al gestore",
                    ),
                    (
                        &mut q.interoperability,
                        "Systeme herstellerübergreifend vernetzt",
                        "Interoperabilità tra sistemi di produttori diversi",
                    ),
                    (
                        &mut q.climate,
                        "Raumklima überwacht",
                        "Monitoraggio del clima interno",
                    ),
                    (
                        &mut q.air_quality,
                        "Raumluftqualität gemessen und geregelt",
                        "Misura e controllo della qualità dell’aria interna",
                    ),
                ] {
                    tri(ui, l, l.t(de, it), value);
                }
            }
            _ => {
                heading(ui, l.t("Belege und Ausnahmen", "Documenti e deroghe"));
                field(
                    ui,
                    l.t("Plan oder Prüfbericht", "Elaborato o relazione"),
                    &mut q.reference,
                );
                ui.checkbox(
                    &mut q.negative_report,
                    l.t(
                        "Technisch-wirtschaftlicher Bericht mit negativer Kosten-Nutzen-Analyse",
                        "Relazione tecnico-economica con analisi costi-benefici negativa",
                    ),
                );
                text(ui,l.t("Den Beleg unter Anforderungen bei der passenden Prüfung zuordnen. Eine Ausnahme nach Art. 4.10 bleibt fachlich zu klären.","Associare il documento alla verifica in Requisiti. L’eventuale deroga ai sensi dell’art. 4.10 resta da verificare."));
            }
        }
    }
}
