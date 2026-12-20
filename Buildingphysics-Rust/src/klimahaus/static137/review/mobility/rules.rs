use super::*;
use Outcome::{Exception, Failed, Missing, Review as Pending};
fn at(y: i32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, 1, 1).unwrap()
}
fn location(q: &Survey, new: bool) -> Option<bool> {
    let electrical = match q.location {
        Location::Inside => q.building_electrics,
        Location::Adjacent => q.parking_electrics,
        Location::Separate => return Some(false),
        Location::Unknown => return None,
    };
    match (new, q.parking_work, electrical) {
        (true, _, _) | (_, Some(true), _) | (_, _, Some(true)) => Some(true),
        (false, Some(false), Some(false)) => Some(false),
        _ => None,
    }
}
fn count(n: Option<usize>) -> String {
    n.map(|x| x.to_string()).unwrap_or("–".into())
}
fn min(
    s: &mut Summary,
    id: &str,
    part: &str,
    de: &str,
    it: &str,
    actual: Option<usize>,
    required: usize,
) {
    s.record(
        id,
        part,
        de,
        it,
        format!("{} / ≥ {required}", count(actual)),
        Some(observed(actual.map(|x| x >= required))),
    );
}
pub(super) fn assess(s: &mut Summary, q: &Survey) {
    if q.cost_claim || q.grid_claim {
        exceptions(s, q)
    }
    let Some(p) = s.parking else {
        s.record(
            "parking",
            "1–7",
            "Zahl der Autostellplätze",
            "Numero di posti auto",
            "–".into(),
            Some(Missing),
        );
        return;
    };
    let date = NaiveDate::parse_from_str(&s.as_of, "%Y-%m-%d").ok();
    let cables = q.wired.unwrap_or_default();
    let empty = q.conduit.unwrap_or_default();
    let both = q.wired_conduits.unwrap_or_default();
    let overlap = both > q.wired.unwrap_or(p) || cables.max(both) + empty > p;
    if overlap {
        s.record(
            "overlap",
            "1, 4, 6",
            "Stellplätze mit Kabel und Leerrohr getrennt zählen",
            "Conteggiare i posti con cavi e con soli condotti senza sovrapposizioni",
            format!(
                "{} ({}) + {} / {p}",
                count(q.wired),
                count(q.wired_conduits),
                count(q.conduit)
            ),
            Some(Pending),
        );
    }
    if p == 0 {
        return;
    }
    let project = s.new || s.major == Some(true);
    let precursor = p.div_ceil(2);
    if s.major.is_none() && !s.new && p > 3 {
        s.record(
            "major",
            "1, 6",
            "Größere Renovierung prüfen",
            "Chiarire ristrutturazione importante",
            "Art. 2 k".into(),
            Some(Missing),
        );
    }
    if s.residence.is_none() && p > 3 {
        s.record(
            "use",
            "1, 6",
            "Überwiegende Nutzung festlegen",
            "Indicare destinazione prevalente",
            "Art. 2 g".into(),
            Some(Missing),
        );
    }
    let home = s.residence == Some(true);
    let other = s.residence == Some(false);
    if project && (home && p > 3 || other && p > 5) {
        s.eligible = location(q, s.new);
        if s.eligible.is_none() {
            s.record(
                "location",
                if home { "7" } else { "2" },
                "Lage und Eingriff am Parkplatz oder Stromnetz klären",
                "Indicare ubicazione e lavori sul parcheggio o sull’impianto elettrico",
                "–".into(),
                Some(Missing),
            );
        }
        if s.eligible == Some(true) {
            s.min_wired = Some(precursor);
            min(
                s,
                "wiring",
                if home { "6 a" } else { "1 b" },
                "Vorverkabelte Autostellplätze",
                "Posti auto precablati",
                q.wired,
                precursor,
            );
            if let Some(wired) = q.wired.filter(|n| *n <= p) {
                let rest = p - wired;
                s.min_conduit = Some(rest);
                min(
                    s,
                    "duct",
                    if home { "6 a" } else { "1 b" },
                    "Schutzrohre für die übrigen Plätze",
                    "Canalizzazioni per i posti rimanenti",
                    q.conduit.or_else(|| (rest == 0).then_some(0)),
                    rest,
                );
            } else {
                s.record(
                    "duct",
                    if home { "6 a" } else { "1 b" },
                    "Restplätze nach Vorverkabelung bestimmen",
                    "Determinare i posti rimanenti dopo il precablaggio",
                    "–".into(),
                    Some(Missing),
                )
            }
            if home {
                if s.new {
                    s.min_chargers = Some(1)
                }
                let per = match s.zone.as_str() {
                    "E" => Some(2),
                    "F" => Some(1),
                    _ => None,
                };
                if let Some((n, ratio)) = s.apartments.zip(per) {
                    let required = n * ratio;
                    s.min_bikes = Some(required);
                    min(
                        s,
                        "bikes",
                        "6 c",
                        "Fahrradstellplätze je Wohneinheit",
                        "Posti bici per unità abitativa",
                        q.bicycle,
                        required,
                    );
                } else {
                    s.record(
                        "bikes",
                        "6 c",
                        "Wohneinheiten und Klimazone prüfen",
                        "Verificare unità abitative e zona climatica",
                        format!("{} / {}", count(s.apartments), s.zone),
                        Some(Missing),
                    )
                }
            } else {
                s.min_chargers = Some(p.div_ceil(5));
            }
        }
        // The parking-location condition in paragraph 2 refers to paragraph 1.
        // Paragraph 3 is a separate, stricter requirement for offices.
        if other {
            match s.office {
                Some(true) => s.min_chargers = Some(precursor),
                None => s.record(
                    "office",
                    "3",
                    "Büronutzung prüfen",
                    "Precisare destinazione a uffici",
                    "–".into(),
                    Some(Missing),
                ),
                Some(false) => {}
            }
        }
    }
    if let Some(n) = s.min_chargers {
        min(
            s,
            "charging",
            if home {
                "6 b"
            } else if s.office == Some(true) {
                "3"
            } else {
                "1 a"
            },
            "Ladepunkte",
            "Punti di ricarica",
            s.chargers,
            n,
        );
    }
    let existing = other && p > 20;
    let due = existing && date.is_some_and(|d| d >= at(2027));
    if existing {
        let chargers = p.div_ceil(10);
        s.alternative_chargers = Some(chargers);
        s.alternative_conduit = Some(precursor);
        if due {
            // A pre-wired stall can also have a duct. Count it once for
            // paragraph 4 and never again among the remaining stalls.
            let lower = empty + both;
            let upper = if q.conduit.is_none() {
                p.saturating_sub(cables.saturating_sub(q.wired_conduits.unwrap_or(cables)))
            } else {
                empty + q.wired_conduits.or(q.wired).unwrap_or(p - empty.min(p))
            };
            if !overlap && lower == upper {
                s.total_conduits = Some(lower);
            }
            let ducts = if overlap {
                None
            } else if lower >= precursor {
                Some(true)
            } else if upper < precursor {
                Some(false)
            } else {
                None
            };
            let sufficient = match (s.chargers.map(|n| n >= chargers), ducts) {
                (Some(true), _) | (_, Some(true)) => Some(true),
                (Some(false), Some(false)) => Some(false),
                _ => None,
            };
            let pipes = if overlap {
                "–".to_owned()
            } else if lower == upper {
                lower.to_string()
            } else {
                format!("{lower}–{upper}")
            };
            s.record(
                "alternative",
                "4 a",
                "Ladepunkte oder Stellplätze mit Leitungsinfrastruktur",
                "Punti di ricarica o posti con canalizzazioni",
                format!(
                    "{} / ≥ {chargers}  |  {pipes} / ≥ {precursor}",
                    count(s.chargers)
                ),
                Some(observed(sufficient)),
            );
        } else {
            s.record(
                "date",
                "4",
                "Ausstattungsfrist bei mehr als 20 Autostellplätzen",
                "Scadenza oltre 20 posti auto",
                at(2027).to_string(),
                date.is_none().then_some(Missing),
            )
        }
    }
    if other && (s.eligible == Some(true) || due) {
        bikes(s, q, due);
    }
    if s.public_body != Some(false) {
        if s.public_body.is_none() {
            s.record(
                "public-use",
                "5",
                "Eigentum oder Nutzung durch öffentliche Körperschaft klären",
                "Verificare proprietà o uso di un ente pubblico",
                "–".into(),
                Some(Missing),
            );
        } else if date.is_some_and(|d| d >= at(2033)) {
            s.min_wired = Some(precursor);
            min(
                s,
                "public",
                "5",
                "Vorverkabelung öffentlicher Körperschaften",
                "Precablaggio per enti pubblici",
                q.wired,
                precursor,
            );
        } else {
            s.record(
                "public-date",
                "5",
                "Frist für Vorverkabelung öffentlicher Körperschaften",
                "Scadenza precablaggio per enti pubblici",
                at(2033).to_string(),
                date.is_none().then_some(Missing),
            )
        }
    }
}
fn bikes(s: &mut Summary, q: &Survey, due: bool) {
    let part = if due && s.eligible == Some(true) {
        "1 c, 4 b"
    } else if due {
        "4 b"
    } else {
        "1 c"
    };
    if q.access == Access::Impossible {
        s.record(
            "access",
            part,
            "Fehlende Erreichbarkeit mit Fahrrad belegen",
            "Documentare l’impossibilità di accesso in bici",
            "–".into(),
            Some(Exception),
        );
        return;
    }
    if matches!(q.access, Access::Unknown | Access::Uncommon) {
        s.record(
            "access",
            part,
            "Fahrradzugang und Ansatz prüfen",
            "Verificare accesso in bici e criterio",
            if q.access == Access::Uncommon {
                "50 %"
            } else {
                "100 %"
            }
            .into(),
            Some(Pending),
        );
    }
    let f = if q.access == Access::Uncommon {
        0.5
    } else {
        1.
    };
    let needed = |x: f64| ((x * f - 1e-10).ceil() as usize).max(1);
    s.average_bikes = q.average.map(|n| needed(n * 0.15));
    s.capacity_bikes = q.capacity.map(|n| needed(n as f64 * 0.10));
    s.min_bikes = s.average_bikes.into_iter().chain(s.capacity_bikes).min();
    let verdict = match q.bicycle.zip(s.min_bikes) {
        Some((n, req)) if n >= req => Outcome::Met,
        Some(_)
            if s.capacity_bikes.is_some()
                && s.average_bikes.is_some()
                && q.access != Access::Unknown =>
        {
            Failed
        }
        _ => Missing,
    };
    s.record(
        "bikes",
        part,
        "Fahrradstellplätze nach mittlerer oder gesamter Belegung",
        "Posti bici per utenza media o capacità complessiva",
        format!(
            "{} / ≥ {} | ≥ {}",
            count(q.bicycle),
            count(s.average_bikes),
            count(s.capacity_bikes)
        ),
        Some(verdict),
    );
}
fn exceptions(s: &mut Summary, q: &Survey) {
    if q.cost_claim {
        s.cost_percent = q
            .cost_installation
            .zip(q.cost_total)
            .filter(|(_, t)| *t > 0.)
            .map(|(k, t)| k * 100. / t);
        // The two published language versions differ in the basis for new
        // construction. No automatic exemption is inferred from this ratio.
        s.record(
            "cost",
            "8 a",
            "Kostenanteil von Ladeeinrichtung und Leitungen fachlich klären",
            "Verificare l’incidenza dei costi di ricarica e canalizzazioni",
            format!("{} %", val(s.cost_percent)),
            Some(if s.cost_percent.is_some() {
                Exception
            } else {
                Missing
            }),
        );
    }
    if q.grid_claim {
        let facts = [q.isolated, q.operation, q.stability];
        let state = if facts.contains(&Some(false)) {
            Failed
        } else if facts.contains(&None) {
            Missing
        } else {
            Exception
        };
        s.record(
            "grid",
            "8 b",
            "Inselnetz, Betriebsprobleme und Netzstabilität belegen",
            "Documentare microrete isolata e problemi di funzionamento e stabilità",
            "–".into(),
            Some(state),
        );
    }
}
