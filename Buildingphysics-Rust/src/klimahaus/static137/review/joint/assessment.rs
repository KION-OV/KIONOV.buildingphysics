use super::*;
use Outcome::{Document, Exception, Failed, Met, Missing, Review as Pending};

pub fn reason(id: &str, l: Lang) -> &'static str {
    let (a, b) = match id {
        "work" => ("Sanierungsumfang fehlt", "Intervento non indicato"),
        "existing" => (
            "Unverändert, Wärmeverlust bleibt zu berücksichtigen",
            "Invariato, includere la dispersione",
        ),
        "gold" => (
            "Gold erfordert 17 °C mit Nachweis",
            "Gold richiede 17 °C con verifica",
        ),
        "vent" => (
            "Kontrollierte Lüftung mit n ≥ 0,4/h",
            "Ventilazione controllata con n ≥ 0,4/h",
        ),
        "sill" => (
            "Unterer Anschluss einer besonderen Tür",
            "Nodo inferiore di una porta speciale",
        ),
        "seal" => (
            "Gütesiegel und Geltung prüfen",
            "Verificare il sigillo e la validità",
        ),
        "zone-f" => (
            "Zone F, technische Gründe und Ausführung prüfen",
            "Zona F, verificare impedimenti e buona tecnica",
        ),
        "outlet" => (
            "Bestand mit Luftöffnung, 20 °C und 45 % r. F.",
            "Esistente con bocchetta, 20 °C e 45 % UR",
        ),
        "no-proof" => ("Nachweismethode fehlt", "Metodo mancante"),
        "source" => ("Fundstelle fehlt", "Riferimento mancante"),
        "catalogue" => (
            "Katalogdetail und Vergleichbarkeit prüfen",
            "Verificare scheda e comparabilità",
        ),
        "fem" => (
            "Validiertes zweidimensionales FEM-Modell belegen",
            "Documentare il modello FEM bidimensionale validato",
        ),
        "boundaries" => (
            "Randbedingungen fehlen oder weichen ab",
            "Condizioni al contorno mancanti o diverse",
        ),
        "correction" => (
            "Temperaturkorrektur für Erdreich oder Pufferraum prüfen",
            "Verificare la correzione per terreno o locale non riscaldato",
        ),
        "temperature" => (
            "Minimale Oberflächentemperatur fehlt",
            "Temperatura superficiale minima mancante",
        ),
        "active" => (
            "Aktiven Schutz nachweisen",
            "Documentare la protezione attiva",
        ),
        "sensor" => (
            "Oberflächenfühler für Ein- und Ausschalten erforderlich",
            "Serve il sensore superficiale di comando",
        ),
        "power" => (
            "Nennleistung über 0 bis 15 W/m",
            "Potenza nominale oltre 0 fino a 15 W/m",
        ),
        "method" => ("Methode hier nicht vorgesehen", "Metodo non applicabile"),
        "scope" => (
            "Keine Prüfung für diese Einstufung",
            "Verifica non applicata",
        ),
        "fallback" => (
            "A.11 mit ψ = 1 W/(mK) angesetzt",
            "Valore A.11 con ψ = 1 W/(mK)",
        ),
        "ground" => (
            "Zuordnung im Erdreichblatt fehlt",
            "Assegnazione nel foglio terreno mancante",
        ),
        "psi" => (
            "Herkunft des ψ-Werts belegen",
            "Documentare la provenienza di ψ",
        ),
        "demo" => ("Beispielwert", "Valore di esempio"),
        "limit" => (
            "Temperatur unter dem Grenzwert",
            "Temperatura sotto il limite",
        ),
        _ => ("Prüfen", "Verificare"),
    };
    l.t(a, b)
}
fn threshold(
    zone: &str,
    gold: bool,
    repair: bool,
    ventilation: bool,
    bottom: bool,
) -> (f64, Option<&'static str>) {
    if gold {
        return (17., Some("gold"));
    }
    if bottom && (matches!(zone, "D" | "E") || zone == "F" && !repair) {
        return (12.6, Some("sill"));
    }
    if ventilation {
        return (12.6, Some("vent"));
    }
    (17., None)
}
fn approx(n: Option<f64>, target: f64, tol: f64) -> bool {
    n.is_some_and(|x| (x - target).abs() <= tol)
}
pub(super) fn thermal(
    s: &Summary,
    link: &Link,
    proof: &Proof,
    opening: Option<&seals::Opening>,
    terminal: bool,
    notes: &mut Vec<String>,
) -> (Outcome, Option<f64>) {
    let bottom = matches!(link.kind, Kind::Sill | Kind::Threshold)
        && opening.is_some_and(|o| o.special_sill);
    let (required, why) = threshold(&s.zone, s.gold, s.repair, s.ventilation, bottom);
    let limit = Some(required);
    if !s.checks_active {
        notes.push("scope".into());
        return (Pending, None);
    }
    if s.repair && proof.work == Work::Unknown {
        notes.push("work".into());
        return (Missing, None);
    }
    if s.repair && proof.work == Work::Existing {
        notes.push("existing".into());
        return (Pending, None);
    }
    if let Some(why) = why {
        notes.push(why.into())
    }
    if !s.gold && link.opening().is_some() {
        if !s.repair && opening.is_some_and(|o| o.certified) {
            notes.push("seal".into());
            return (
                if opening.is_some_and(|o| !o.reference.trim().is_empty()) {
                    Exception
                } else {
                    Document
                },
                None,
            );
        }
        if s.zone == "F"
            && matches!(link.kind, Kind::Head | Kind::Jamb | Kind::Sill)
            && proof.impossible
            && proof.best_practice
        {
            notes.push("zone-f".into());
            return (
                if proof.reference.trim().is_empty() {
                    Document
                } else {
                    Exception
                },
                None,
            );
        }
    }
    let source = !proof.reference.trim().is_empty();
    if !source {
        notes.push("source".into())
    }
    match proof.method {
        Method::Unknown => {
            notes.push("no-proof".into());
            return (Missing, limit);
        }
        Method::Electric | Method::Water => {
            if !s.repair || s.gold {
                notes.push("method".into());
                return (Pending, limit);
            }
            notes.push("active".into());
            if proof.method == Method::Electric {
                let power = proof.watts_per_m.map(|n| n > 0. && n <= 15.);
                if proof.sensor != Some(true) {
                    notes.push("sensor".into())
                }
                if power != Some(true) {
                    notes.push("power".into())
                }
                if power == Some(false) || proof.sensor == Some(false) {
                    return (Failed, limit);
                }
                if power.is_none() || proof.sensor.is_none() {
                    return (Missing, limit);
                }
            }
            return (if source { Exception } else { Document }, limit);
        }
        Method::ExistingFem if !s.repair || proof.work != Work::Renovated => {
            notes.push("method".into());
            return (Pending, limit);
        }
        _ => {}
    }
    if proof.method != Method::Fem {
        notes.push("catalogue".into());
        if !proof.comparable {
            return (Pending, limit);
        }
        if proof.surface.is_none() && !s.gold {
            return (if source { Pending } else { Document }, limit);
        }
    } else {
        if !proof.validated {
            notes.push("fem".into())
        }
        let proper = approx(proof.interior, 20., 0.001)
            && s.coldest.is_some_and(|t| approx(proof.exterior, t, 0.051))
            && approx(proof.rsi, proof.face.rsi(), 1e-5)
            && approx(proof.rse, 0.04, 1e-5)
            && (link.opening().is_some() || matches!(proof.face, Face::Opaque | Face::Wardrobe));
        if !proper {
            notes.push("boundaries".into())
        }
        if (link.ground || link.unheated) && !proof.corrected {
            notes.push("correction".into())
        }
    }
    let Some(t) = proof.surface else {
        notes.push("temperature".into());
        return (Missing, limit);
    };
    if notes
        .iter()
        .any(|q| matches!(q.as_str(), "boundaries" | "correction" | "fem"))
    {
        return (Pending, limit);
    }
    if t < required {
        if !s.gold
            && s.repair
            && proof.work == Work::Renovated
            && terminal
            && t >= 9.5
            && approx(proof.interior, 20., 0.001)
            && approx(proof.relative_humidity, 45., 0.001)
        {
            notes.push("outlet".into());
            return (if source { Exception } else { Document }, Some(9.5));
        }
        notes.push("limit".into());
        return (Failed, limit);
    }
    (
        if !source {
            Document
        } else if proof.method == Method::Fem {
            Met
        } else {
            Pending
        },
        limit,
    )
}
fn ventilation(
    c: &Case,
    a: &Audit,
    get: &impl Fn(&str, &str) -> Option<f64>,
) -> (bool, Option<f64>, Option<f64>) {
    let mut total = 0.;
    let mut supplied = 0.;
    let mut incomplete = false;
    let heated = c
        .model
        .zones
        .iter()
        .enumerate()
        .filter(|(i, _)| daylight::heated(c, *i))
        .map(|(_, z)| z.volume)
        .sum::<f64>();
    for (i, &row) in services::VENT_ROWS.iter().enumerate() {
        let n = get(AIR, &format!("D{row}")).unwrap_or_default();
        let vol = get(
            AIR,
            &format!("G{}", row + if services::thermo(i) { 11 } else { 6 }),
        )
        .unwrap_or_default();
        let flow = get(AIR, &format!("G{}", row + 1)).unwrap_or_default();
        if n <= 0. && flow <= 0. && vol <= 0. {
            continue;
        }
        let Some(max) = a.capacity(i, true) else {
            incomplete = true;
            continue;
        };
        let factor = if a.alternating(i) { 0.5 } else { 1. };
        let current = n * max * factor;
        if n <= 0.
            || n.fract() != 0.
            || vol <= 0.
            || flow <= 0.
            || flow > current + 1e-7
            || current + 1e-7 < 0.4 * vol
        {
            incomplete = true
        }
        supplied += vol;
        total += current;
    }
    let covered = !incomplete
        && heated > 0.
        && (heated - supplied).abs() <= 0.01_f64.max(heated * 0.0001)
        && total + 1e-7 >= 0.4 * heated;
    (
        covered && a.has("vent_04"),
        (!incomplete && total > 0.).then_some(total),
        (heated > 0.).then_some(heated),
    )
}

pub(in crate::klimahaus::static137::review) fn audit(
    a: &mut Assess<'_>,
    c: &Case,
    t: &Template,
    plan: &Plan,
    calc: &mut Calculation<'_>,
    get: &impl Fn(&str, &str) -> Option<f64>,
    new: bool,
    repair: bool,
    gold: bool,
) {
    let m = a.cfg;
    let zone = a
        .report
        .sun
        .as_ref()
        .map(|q| q.zone.clone())
        .unwrap_or_default();
    let monthly = (39..=50)
        .map(|row| {
            t.book
                .key(OBJECT, &format!("C{row}"))
                .ok()
                .and_then(|k| calc.value(k).number())
        })
        .collect::<Option<Vec<_>>>();
    let soil = monthly
        .as_deref()
        .filter(|_| !m.joints.rafts.is_empty())
        .and_then(plinth::Month::coldest);
    let coldest = monthly.and_then(|months| months.into_iter().reduce(f64::min));
    let (ventilation, ventilation_capacity, heated_volume) = ventilation(c, m, get);
    let mut s = Summary {
        checks_active: new || repair,
        repair,
        gold,
        zone,
        coldest,
        soil,
        ventilation,
        ventilation_capacity,
        heated_volume,
        balance: None,
        rows: Vec::new(),
    };
    let survey = &m.joints;
    let mut missing = Vec::new();
    let mut failed = Vec::new();
    let mut open = 0;
    let mut unlinked = 0;
    let mut fallback = 0;
    let mut manual = 0;
    for link in &plan.joints {
        let d = survey.proof(link);
        let mut notes = Vec::new();
        let opening = link.opening().and_then(|k| m.openings.get(k));
        let rooms = link
            .zones
            .iter()
            .map(|n| n - 1)
            .filter(|i| daylight::heated(c, *i))
            .collect::<Vec<_>>();
        let outlet = !rooms.is_empty()
            && rooms
                .iter()
                .all(|i| survey.terminals.contains(&c.model.zones[*i].id));
        let (outcome, minimum) = thermal(&s, link, &d, opening, outlet, &mut notes);
        let f_rsi = d
            .surface
            .zip(d.interior.zip(d.exterior))
            .filter(|(_, (ti, te))| ti > te)
            .map(|(x, (ti, te))| (x - te) / (ti - te));
        match outcome {
            Failed => failed.push(link.id.clone()),
            Missing | Document => missing.push(link.id.clone()),
            Met => {}
            _ => open += 1,
        }
        if link.ground
            && link.row.is_none()
            && !matches!(link.origin, Origin::None | Origin::Resolved)
        {
            notes.push("ground".into());
            unlinked += 1
        }
        match link.origin {
            Origin::Fallback => {
                fallback += 1;
                notes.push("fallback".into())
            }
            Origin::Model if !d.psi_report || d.reference.trim().is_empty() => {
                manual += 1;
                notes.push("psi".into())
            }
            Origin::Demo | Origin::None => notes.push("demo".into()),
            _ => {}
        }
        s.rows.push(Row {
            link: link.clone(),
            work: if repair { d.work } else { Work::New },
            method: d.method,
            minimum,
            surface: d.surface,
            f_rsi,
            required_rsi: d.face.rsi(),
            outcome,
            reasons: notes,
        });
    }
    let used_types = plan
        .joints
        .iter()
        .map(|q| &q.token)
        .collect::<BTreeSet<_>>();
    let used_places = plan
        .joints
        .iter()
        .map(|q| &q.place)
        .collect::<BTreeSet<_>>();
    let stale = survey
        .types
        .keys()
        .filter(|k| !used_types.contains(*k))
        .count()
        + survey
            .places
            .keys()
            .filter(|k| !used_places.contains(*k))
            .count()
        + survey
            .terminals
            .iter()
            .filter(|id| {
                !c.model
                    .zones
                    .iter()
                    .enumerate()
                    .any(|(i, z)| daylight::heated(c, i) && &z.id == *id)
            })
            .count();
    if stale > 0 {
        a.test(
            "joint-stale",
            "4.1, 5.6",
            "Nicht mehr zugeordnete Anschlussdaten",
            "Dati dei nodi non più associati",
            stale.to_string(),
            Pending,
        );
    }
    if s.checks_active {
        let section = if repair { "5.6" } else { "4.1–4.2" };
        if m.has("vent_04") {
            a.test(
                "joint-vent",
                section,
                "Lüftung für Temperaturgrenze",
                "Ventilazione per il limite di temperatura",
                format!(
                    "{} / ≥ {} m³/h",
                    val(ventilation_capacity),
                    val(heated_volume.map(|x| 0.4 * x))
                ),
                if ventilation { Met } else { Pending },
            );
        }
        let count = s.rows.len();
        let passed = count - failed.len() - missing.len() - open;
        let result = if !failed.is_empty() {
            Failed
        } else if count == 0 || !missing.is_empty() {
            Missing
        } else if open > 0 {
            Pending
        } else {
            Met
        };
        a.test(
            "joint-temperature",
            section,
            "Oberflächentemperaturen je Position",
            "Temperature superficiali per posizione",
            format!("{passed} / {count} · Te {} °C", val(coldest)),
            result,
        );
        if !failed.is_empty() {
            a.test(
                "joint-failed",
                section,
                "Kritische Anschlüsse",
                "Nodi critici",
                failed
                    .iter()
                    .take(6)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", "),
                Failed,
            );
        }
        if unlinked + fallback + manual > 0 || plan.manual {
            a.test(
                "joint-heat",
                "A.11",
                "Ersatzwerte, Zuordnung offen, ψ prüfen",
                "Valori convenzionali, non associati, ψ da verificare",
                format!("{fallback} / {unlinked} / {manual}"),
                if unlinked > 0 { Missing } else { Pending },
            );
        }
    }
    s.balance = Balance::read(&s.rows, &plan.fields);
    if let Some(b) = &s.balance && (b.mismatches() > 0 || !b.unrelated.is_empty()) {
        a.test(
            "joint-balance",
            "A.11",
            "Abweichende und zusätzliche Wärmebrückenzeilen",
            "Righe dei ponti termici discordanti e aggiuntive",
            format!("{} / {}", b.mismatches(), b.unrelated.len()),
            Pending,
        );
    }
    resolve::checks(a, &s);
    a.report.joints = Some(s);
}
