use super::*;
use Outcome::{Missing, Review as Pending};
fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}
fn duty(n: f64) -> Option<NaiveDate> {
    if n > 290. {
        Some(day(2027, 12, 31))
    } else if n > 70. {
        Some(day(2029, 12, 31))
    } else {
        None
    }
}
pub(in super::super) fn zero_required(m: &Audit, public: bool) -> Option<bool> {
    let date = m.legal.date()?;
    if public && date >= day(2028, 1, 1) {
        return Some(true);
    }
    if date < day(2030, 1, 1) {
        return Some(false);
    }
    if m.has("commercial") {
        return Some(false);
    }
    Some(m.automation.special_use != Some(true))
}
fn major(kind: usize, cfg: &Survey) -> Option<bool> {
    if matches!(kind, 1 | 6) {
        return Some(false);
    }
    if matches!(kind, 3 | 8)
        || cfg.envelope_percent.is_some_and(|x| x > 25.)
        || cfg.extension_percent.is_some_and(|x| x > 25.)
    {
        return Some(true);
    }
    if matches!(kind, 2 | 7) && cfg.extension_percent.is_none() {
        return None;
    }
    (kind != 0).then_some(false)
}
fn replaced(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    match (a, b) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}
fn test(
    s: &mut Summary,
    id: &str,
    law: &str,
    labels: (&str, &str),
    value: Option<bool>,
    deadline: Option<NaiveDate>,
) {
    let mut text = match value {
        Some(true) => "✓",
        Some(false) => "×",
        None => "–",
    }
    .to_owned();
    if let Some(date) = deadline {
        text += &format!(" · {date}")
    }
    s.record(id, law, labels, text, Some(observed(value)));
}
fn date_unknown(s: &mut Summary, code: &str, law: &str) {
    s.record(
        code,
        law,
        (
            "Stichtag für die Anwendbarkeit festlegen",
            "Indicare la data per verificare l’applicabilità",
        ),
        "–".into(),
        Some(Missing),
    );
}
pub(super) fn assess(
    a: &mut Assess<'_>,
    s: &mut Summary,
    usage: usize,
    kind: usize,
    public: bool,
    heating: Option<bool>,
) {
    let m = a.cfg;
    let cfg = &m.automation;
    let as_of = cfg.date().or(m.legal.date());
    let boundary = day(2026, 5, 29);
    s.as_of = as_of.map(|d| d.to_string()).unwrap_or_default();
    s.explicit_date = cfg.date().is_some();
    s.new = matches!(kind, 1 | 6);
    s.residence = match usage {
        2 | 3 => Some(true),
        0 | 4 => cfg.residential,
        _ => Some(false),
    };
    s.multiple = match usage {
        2 => Some(false),
        3 => Some(true),
        4 | 0 => cfg.multiple,
        _ => None,
    };
    s.major = major(kind, cfg);
    s.zero = if s.new {
        zero_required(m, public)
    } else {
        Some(false)
    };
    s.replacement = if s.new {
        None
    } else {
        replaced(heating, cfg.cooler_replaced)
    };
    s.capacity_kw = m.value("hvac_kw");
    if s.major.is_none() {
        s.record(
            "size",
            "Art. 2 k",
            (
                "Erweiterung der Nutzfläche über 25 % prüfen",
                "Verificare ampliamento della superficie utile oltre il 25 %",
            ),
            "–".into(),
            Some(Missing),
        );
    }
    if matches!(kind, 3 | 8)
        && cfg.envelope_percent.is_some_and(|p| p <= 25.)
        && cfg.extension_percent.is_some_and(|p| p <= 25.)
        || matches!(kind, 4 | 5) && s.major == Some(true)
    {
        s.record(
            "kind",
            "Art. 2 k",
            (
                "Eingriffsart und erneuerte Anteile abgleichen",
                "Confrontare intervento e percentuali rinnovate",
            ),
            format!("J8 = {kind}"),
            Some(Pending),
        );
    }
    if s.new || s.replacement == Some(true) {
        test(
            s,
            "room",
            "Art. 4.9 a",
            (
                "Temperatur je Raum oder Bereich selbsttätig regeln",
                "Temperatura autoregolata per ambiente o zona",
            ),
            cfg.room_control,
            None,
        );
        if cfg.room_control == Some(true) && m.supply.local == Some(false) {
            s.record(
                "zones",
                "Art. 4.9 a",
                (
                    "Bereichsregelung und lokale Regelung abgleichen",
                    "Verificare regolazione di zona e locale",
                ),
                "–".into(),
                Some(Pending),
            )
        }
        a.doc(
            "emission",
            "Art. 4.9 a",
            "Regelkonzept für Räume oder Bereiche",
            "Schema di regolazione per locali o zone",
        );
    } else if s.replacement.is_none() {
        s.record(
            "replacement",
            "Art. 4.9 a",
            (
                "Austausch von Wärme- und Kälteerzeugern klären",
                "Chiarire sostituzione dei generatori di caldo e freddo",
            ),
            "–".into(),
            Some(Missing),
        );
    }
    match s.residence {
        None => s.record(
            "usage",
            "Art. 2 g",
            (
                "Überwiegende Nutzung des Gebäudes klären",
                "Indicare l’uso prevalente dell’edificio",
            ),
            "–".into(),
            Some(Missing),
        ),
        Some(true) if s.new || s.major == Some(true) => {
            if s.multiple.is_none() {
                s.record(
                    "units",
                    "Art. 4.9 b",
                    (
                        "Mehrfamiliengebäude klären",
                        "Verificare edificio plurifamiliare",
                    ),
                    "–".into(),
                    Some(Missing),
                )
            }
            if s.multiple == Some(true) {
                match as_of {
                    None => date_unknown(s, "date-b", "Art. 4.9 b"),
                    Some(d) if d >= boundary => {
                        for (id, de, it, value) in [
                            (
                                "thermal",
                                "Wärmeverbrauch laufend messen und Änderungen oder Wartungsbedarf melden",
                                "Misura continua dei consumi termici e avvisi per variazioni o manutenzione",
                                cfg.monitoring,
                            ),
                            (
                                "optimization",
                                "Erzeugung, Verteilung, Speicherung und Nutzung wirksam steuern",
                                "Controllo di generazione, distribuzione, accumulo e uso",
                                cfg.optimization,
                            ),
                            (
                                "response",
                                "Verbrauch an externe Signale anpassen",
                                "Adeguare i consumi a segnali esterni",
                                cfg.demand_response,
                            ),
                        ] {
                            test(s, id, "Art. 4.9 b", (de, it), value, Some(boundary));
                        }
                        a.doc(
                            "monitor",
                            "Art. 4.9 b",
                            "Verbrauchsüberwachung und Regelung",
                            "Monitoraggio e regolazione",
                        );
                    }
                    _ => {}
                }
            }
        }
        Some(false) => non_residential(a, s, as_of, boundary),
        _ => {}
    }
    if cfg.negative_report {
        s.record(
            "exception",
            "Art. 4.10",
            (
                "Negative Kosten-Nutzen-Analyse fachlich prüfen",
                "Valutare l’analisi costi-benefici negativa",
            ),
            cfg.reference.clone(),
            Some(Outcome::Exception),
        );
        a.doc(
            "bacs-exception",
            "Art. 4.10",
            "Technisch-wirtschaftlicher Bericht zur Ausnahme",
            "Relazione tecnico-economica per la deroga",
        );
    }
}
fn non_residential(
    a: &mut Assess<'_>,
    s: &mut Summary,
    as_of: Option<NaiveDate>,
    boundary: NaiveDate,
) {
    let cfg = &a.cfg.automation;
    if s.capacity_kw.is_none() {
        s.record(
            "power",
            "Art. 4.9 c",
            (
                "Maßgebende Nennleistung der Anlage",
                "Potenza nominale pertinente dell’impianto",
            ),
            "– kW".into(),
            Some(Missing),
        )
    }
    if let Some(date) = s.capacity_kw.and_then(duty) {
        s.deadline = Some(date.to_string());
        let details = format!("{} kW · {date}", val(s.capacity_kw));
        match as_of {
            None => date_unknown(s, "date-c", "Art. 4.9 c"),
            Some(d) if d >= date => {
                for (id, de, it, status) in [
                    (
                        "system",
                        "Gebäudeautomation installiert",
                        "Automazione installata",
                        cfg.bacs,
                    ),
                    (
                        "lighting",
                        "Automatische Beleuchtungssteuerung",
                        "Controllo automatico dell’illuminazione",
                        cfg.lighting,
                    ),
                    (
                        "energy",
                        "Verbrauch überwachen, aufzeichnen, analysieren und anpassen",
                        "Monitorare, registrare, analizzare e adeguare i consumi",
                        cfg.accounting,
                    ),
                    (
                        "benchmark",
                        "Kennwerte bilden, Verluste erkennen und Verbesserungen melden",
                        "Confronti di efficienza, rilevamento perdite e proposte al gestore",
                        cfg.benchmark,
                    ),
                    (
                        "interoperability",
                        "Verbundene Systeme herstellerübergreifend betreiben",
                        "Interoperabilità dei sistemi collegati anche fra produttori diversi",
                        cfg.interoperability,
                    ),
                ] {
                    let part = if matches!(id, "system" | "lighting") {
                        "Art. 4.9 c"
                    } else {
                        "Art. 4.9 d"
                    };
                    test(s, id, part, (de, it), status, Some(date))
                }
                a.doc(
                    "bacs",
                    "Art. 4.9 c–d",
                    "Automation und Beleuchtungssteuerung",
                    "Automazione e controllo dell’illuminazione",
                );
            }
            _ => s.record(
                "due",
                "Art. 4.9 c",
                (
                    "Frist für Automation und Beleuchtungssteuerung",
                    "Scadenza per automazione e controllo illuminazione",
                ),
                details,
                None,
            ),
        }
        if as_of.is_some_and(|d| d >= boundary) {
            if cfg.bacs == Some(true) || as_of.is_some_and(|d| d >= date) {
                test(
                    s,
                    "climate",
                    "Art. 4.9 d.4",
                    (
                        "Raumklimaqualität überwachen",
                        "Monitorare la qualità del clima interno",
                    ),
                    cfg.climate,
                    Some(boundary),
                );
            } else {
                s.record("climate-timing","Art. 4.9 d.4",("Raumklimaüberwachung vor der Ausstattungsfrist klären","Verificare monitoraggio del clima prima della scadenza per l’installazione"),boundary.to_string(),Some(Pending))
            }
        }
    }
    let active_new = s.new && (s.zero == Some(true) || cfg.zero_emission == Some(true));
    if s.new && s.zero.is_none() && cfg.zero_emission != Some(true) {
        date_unknown(s, "date-zero", "Art. 4.3 c")
    }
    if s.major == Some(true) && as_of.is_none() {
        date_unknown(s, "date-e", "Art. 4.9 e")
    }
    if active_new || s.major == Some(true) && as_of.is_some_and(|d| d > boundary) {
        test(
            s,
            "quality",
            "Art. 4.9 e",
            (
                "Raumluftqualität messen und regeln",
                "Misurare e regolare la qualità dell’aria interna",
            ),
            cfg.air_quality,
            None,
        );
        a.doc(
            "iaq",
            "Art. 4.9 e",
            "Mess- und Regelkonzept zur Raumluftqualität",
            "Misura e controllo della qualità dell’aria",
        );
    }
}
