use super::generator::form::{choice, opt};
use super::sun::tri;
use super::supply::count;
use super::*;
use review::mobility::{Access, Location, Summary};

#[derive(Default)]
pub(super) struct Editor {
    pub(super) page: usize,
    filter: usize,
}
fn quantity(
    ui: &mut Ui,
    l: Lang,
    cfg: &mut BTreeMap<String, f64>,
    id: &str,
    name: &str,
    min: usize,
    max: usize,
) {
    let mut x = cfg.get(id).copied().map(|n| n as usize);
    count(ui, l, name, &mut x, min, max);
    if let Some(n) = x {
        cfg.insert(id.to_owned(), n as f64);
    } else {
        cfg.remove(id);
    }
}
fn base(ui: &mut Ui, l: Lang, s: &Summary) {
    let date = if s.as_of.is_empty() { "–" } else { &s.as_of };
    pair(ui, l.t("Prüftag", "Data di verifica"), date);
    pair(ui, l.t("Klimazone", "Zona climatica"), &s.zone);
    let n = |v: Option<usize>| v.map(|n| n.to_string()).unwrap_or("–".into());
    pair(ui, l.t("Autostellplätze", "Posti auto"), n(s.parking));
    if s.min_chargers.is_some() {
        pair(
            ui,
            l.t("Ladepunkte · Vorhaben", "Punti ricarica · intervento"),
            n(s.min_chargers),
        );
    }
    if s.min_wired.is_some() {
        pair(
            ui,
            l.t("Vorverkabelung · Mindestzahl", "Precablaggio · minimo"),
            n(s.min_wired),
        );
    }
    if s.min_conduit.is_some() {
        pair(
            ui,
            l.t(
                "Übrige Plätze mit Schutzrohren",
                "Posti rimanenti con canalizzazioni",
            ),
            n(s.min_conduit),
        );
    }
    if s.min_bikes.is_some() {
        pair(
            ui,
            l.t("Fahrradstellplätze · Mindestzahl", "Posti bici · minimo"),
            n(s.min_bikes),
        );
    }
    if let Some(chargers) = s.alternative_chargers {
        text(
            ui,
            &format!(
                "{} 2027-01-01   /   {} {} {} {} {}",
                l.t("Ab", "Dal"),
                chargers,
                l.t("Ladepunkte", "punti di ricarica"),
                l.t("oder", "oppure"),
                n(s.alternative_conduit),
                l.t("Plätze mit Schutzrohren", "posti con canalizzazioni")
            ),
        );
    }
    if let Some(ratio) = s.cost_percent {
        pair(
            ui,
            l.t("Kostenanteil", "Quota costi"),
            format!("{} %", l.num(ratio, 2)),
        );
    }
}
impl Editor {
    pub(super) fn header(&mut self, ui: &mut Ui, l: Lang) {
        chip(
            ui,
            &[
                l.t("Prüfung", "Verifica"),
                l.t("Gebäude", "Edificio"),
                l.t("Stellplätze", "Parcheggio"),
                l.t("Fahrräder", "Bici"),
                l.t("Ausnahmen", "Deroghe"),
            ],
            &mut self.page,
            "kh-mobility-menu",
        );
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        a: &mut review::Audit,
        run: &Run,
        settings: &Settings,
    ) {
        let Some(s) = run.result.review.mobility.as_ref() else {
            return;
        };
        if !s.legal {
            text(ui,l.t("Die Anforderungen nach Art. 5 gelten für Südtirol. Standortzuordnung prüfen.","I requisiti dell’art. 5 sono riferiti all’Alto Adige. Verificare l’ubicazione."));
        }
        if *a != settings.audit {
            text(
                ui,
                l.t(
                    "Die Prüfung zeigt den zuletzt übernommenen Stand.",
                    "La verifica riporta gli ultimi dati applicati.",
                ),
            );
        }
        let q = &mut a.mobility;
        match self.page {
            0 => {
                base(ui, l, s);
                ui.add_space(8.);
                generator::findings(ui, l, &s.checks, &mut self.filter);
            }
            1 => {
                heading(ui, l.t("Geltung der Anforderungen", "Ambito dei requisiti"));
                field(
                    ui,
                    l.t(
                        "Prüftag · JJJJ-MM-TT, sonst Antragsdatum",
                        "Data verifica · AAAA-MM-GG, altrimenti data domanda",
                    ),
                    &mut a.automation.as_of,
                );
                text(ui,l.t("Der Prüftag gilt auch für die Gebäudeautomation. Das Antragsdatum wird unter Anforderungen eingetragen.","La data vale anche per l’automazione. Inserire la data della domanda in Requisiti."));
                if s.residence.is_none() || a.automation.residential.is_some() {
                    tri(
                        ui,
                        l,
                        l.t("Überwiegend Wohnnutzung", "Uso prevalente residenziale"),
                        &mut a.automation.residential,
                    );
                }
                if s.office.is_none() || q.office.is_some() {
                    tri(
                        ui,
                        l,
                        l.t("Bürogebäude", "Edificio per uffici"),
                        &mut q.office,
                    );
                }
                if s.residence != Some(false) {
                    quantity(
                        ui,
                        l,
                        &mut a.measures,
                        "apartments",
                        l.t("Wohneinheiten", "Unità abitative"),
                        1,
                        100000,
                    );
                }
                tri(
                    ui,
                    l,
                    l.t(
                        "Eigentum oder Nutzung durch öffentliche Körperschaft",
                        "Proprietà o uso da parte di un ente pubblico",
                    ),
                    &mut q.public_body,
                );
                if !s.new {
                    opt(
                        ui,
                        l,
                        l.t(
                            "Wesentlich erneuerte Hülle",
                            "Involucro rinnovato sostanzialmente",
                        ),
                        &mut a.automation.envelope_percent,
                        "%",
                        0.,
                        100.,
                    );
                    opt(
                        ui,
                        l,
                        l.t("Zuwachs der Nutzfläche", "Ampliamento superficie utile"),
                        &mut a.automation.extension_percent,
                        "%",
                        0.,
                        100000.,
                    );
                }
            }
            2 => {
                heading(
                    ui,
                    l.t("Parkplatz und Ladeinfrastruktur", "Parcheggio e ricarica"),
                );
                quantity(
                    ui,
                    l,
                    &mut a.measures,
                    "parking",
                    l.t("Autostellplätze · C5", "Posti auto · C5"),
                    0,
                    1000000,
                );
                choice(
                    ui,
                    l,
                    "mob-location",
                    &mut q.location,
                    &[
                        Location::Unknown,
                        Location::Inside,
                        Location::Adjacent,
                        Location::Separate,
                    ],
                    Location::label,
                );
                if !s.new {
                    tri(
                        ui,
                        l,
                        l.t("Parkplatz wird erneuert", "Lavori sul parcheggio"),
                        &mut q.parking_work,
                    );
                    match q.location {
                        Location::Inside => tri(
                            ui,
                            l,
                            l.t(
                                "Eingriff in die Elektroanlage des Gebäudes",
                                "Intervento elettrico nell’edificio",
                            ),
                            &mut q.building_electrics,
                        ),
                        Location::Adjacent => tri(
                            ui,
                            l,
                            l.t(
                                "Eingriff in die Elektroanlage des Parkplatzes",
                                "Intervento elettrico del parcheggio",
                            ),
                            &mut q.parking_electrics,
                        ),
                        _ => {}
                    }
                }
                quantity(
                    ui,
                    l,
                    &mut a.measures,
                    "chargers",
                    l.t("Ladepunkte", "Punti di ricarica"),
                    0,
                    1000000,
                );
                count(
                    ui,
                    l,
                    l.t("Vorverkabelte Plätze", "Posti precablati"),
                    &mut q.wired,
                    0,
                    1000000,
                );
                if s.residence != Some(true) {
                    count(
                        ui,
                        l,
                        l.t("Davon mit Schutzrohren", "Di cui con canalizzazioni"),
                        &mut q.wired_conduits,
                        0,
                        1000000,
                    );
                }
                count(
                    ui,
                    l,
                    l.t(
                        "Weitere Plätze nur mit Schutzrohren",
                        "Altri posti con soli condotti",
                    ),
                    &mut q.conduit,
                    0,
                    1000000,
                );
                text(ui,l.t("Die Zahl der Stellplätze wird einmalig in das Feld C5 der Berechnung übernommen. Für die Zählung jeden Platz nur einer Gruppe zuordnen.","Il numero di posti viene riportato in C5 del calcolo. Contare ogni posto in una sola categoria."));
            }
            3 => {
                heading(ui, l.t("Fahrradstellplätze", "Posti bici"));
                count(
                    ui,
                    l,
                    l.t("Geplante Stellplätze für Fahrräder", "Posti bici previsti"),
                    &mut q.bicycle,
                    0,
                    1000000,
                );
                if s.residence != Some(true) {
                    choice(
                        ui,
                        l,
                        "mob-bike",
                        &mut q.access,
                        &[
                            Access::Unknown,
                            Access::Regular,
                            Access::Uncommon,
                            Access::Impossible,
                        ],
                        Access::label,
                    );
                    opt(
                        ui,
                        l,
                        l.t("Durchschnittliche Belegung", "Utenza media"),
                        &mut q.average,
                        "",
                        0.01,
                        1e6,
                    );
                    count(
                        ui,
                        l,
                        l.t("Gesamte Nutzerkapazität", "Capacità complessiva"),
                        &mut q.capacity,
                        1,
                        1000000,
                    );
                    text(ui,l.t("Für die beiden Berechnungswege getrennte Nutzerzahlen erfassen. Unüblicher Zugang und fehlende Erreichbarkeit brauchen eine Begründung.","Indicare le due utenze separatamente. Motivare un accesso non abituale o impossibile."));
                } else {
                    text(
                        ui,
                        l.t(
                            "Maßgeblich sind die Klimazone und die Zahl der Wohnungen.",
                            "Contano la zona climatica e il numero di abitazioni.",
                        ),
                    );
                }
            }
            _ => {
                heading(ui, l.t("Ausnahmen nach Art. 5.8", "Deroghe art. 5.8"));
                field(
                    ui,
                    l.t("Beleg oder Begründung", "Prova o motivazione"),
                    &mut q.reference,
                );
                ui.checkbox(
                    &mut q.cost_claim,
                    l.t(
                        "Kosten der Installation prüfen",
                        "Valutare costi di installazione",
                    ),
                );
                if q.cost_claim {
                    opt(
                        ui,
                        l,
                        l.t("Gesamtkosten", "Costo complessivo"),
                        &mut q.cost_total,
                        "€",
                        1.,
                        1e13,
                    );
                    opt(
                        ui,
                        l,
                        l.t(
                            "Lade- und Leitungsinstallation",
                            "Ricarica e canalizzazioni",
                        ),
                        &mut q.cost_installation,
                        "€",
                        0.,
                        1e13,
                    );
                    text(ui,l.t("Art. 5.8 a nennt 10 %. Die Sprachfassungen unterscheiden sich bei der Kostenbasis. Anwendbarkeit fachlich klären.","L’art. 5.8 a indica il 10 %. Le due versioni linguistiche differiscono sulla base dei costi. Verificare l’applicabilità."));
                }
                ui.checkbox(
                    &mut q.grid_claim,
                    l.t(
                        "Isoliertes Kleinstnetz prüfen",
                        "Verificare microrete isolata",
                    ),
                );
                if q.grid_claim {
                    tri(
                        ui,
                        l,
                        l.t(
                            "Abhängigkeit vom Inselnetz",
                            "Dipendenza dalla microrete isolata",
                        ),
                        &mut q.isolated,
                    );
                    tri(
                        ui,
                        l,
                        l.t(
                            "Erhebliche Betriebsprobleme",
                            "Problemi sostanziali di esercizio",
                        ),
                        &mut q.operation,
                    );
                    tri(
                        ui,
                        l,
                        l.t(
                            "Netzstabilität gefährdet",
                            "Stabilità della rete compromessa",
                        ),
                        &mut q.stability,
                    );
                }
                text(ui,l.t("Den technischen und wirtschaftlichen Bericht unter Anforderungen zuordnen. Eine Ausnahme muss separat geklärt werden.","Associare la relazione tecnico-economica in Requisiti. L’eventuale deroga richiede una verifica separata."));
            }
        }
    }
}
