use super::*;
use Outcome::{Exception, Failed, Met, Missing, Review as Pending};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnitResult {
    pub id: u32,
    pub unit: String,
    pub zones: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<plan::Drawing>,
    pub calculated: Option<f64>,
    pub n50: Option<f64>,
    pub limit: Option<f64>,
    pub procedure: Outcome,
    pub value: Outcome,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summary {
    pub measurements: Vec<UnitResult>,
    pub count: usize,
    pub minimum: Option<usize>,
    pub limit: Option<f64>,
    pub mean: Option<f64>,
    pub entered: Option<f64>,
    pub effective: Option<f64>,
    pub whole: bool,
    pub applied: bool,
}
fn threshold(value: Option<f64>, limit: f64, tolerance: bool) -> Outcome {
    let Some(x) = value else { return Missing };
    if !x.is_finite() || x <= 0. {
        Failed
    } else if x <= limit + 1e-10 {
        Met
    } else if tolerance && x <= limit + 0.1 + 1e-10 {
        Exception
    } else {
        Failed
    }
}
fn procedure(m: &Measurement, lim: f64) -> Outcome {
    if m.method == Method::Special || !m.consistent() {
        Failed
    } else if !m.evaluable() {
        Missing
    } else if m.method == Method::Envelope
        && m.reason.trim().is_empty()
        && m.first.is_some_and(|x| x <= lim)
    {
        Pending
    } else {
        Met
    }
}
fn same(a: Option<f64>, b: Option<f64>) -> Outcome {
    observed(a.zip(b).map(|(x, y)| (x - y).abs() < 0.0001))
}
fn assess(
    a: &mut Assess<'_>,
    c: &Case,
    m: &Measurement,
    limit: f64,
    repair: bool,
    single: bool,
) -> UnitResult {
    let code = format!("bdt-u{}", m.id);
    let name = m.unit.trim();
    let status = |de: &str, it: &str| (format!("{name} · {de}"), format!("{name} · {it}"));
    let lim = if repair && m.added { 1.5 } else { limit };
    let checked = procedure(m, lim);
    let n50 = m.n50();
    let specific = single || repair && m.added;
    // The limit applies to the mean of a multifamily building. The new
    // unit inside a renovation also has a specific 1.5/h cap.
    let mut value = if !m.evaluable() {
        Missing
    } else if specific {
        threshold(n50, lim, !repair)
    } else {
        Pending
    };
    if specific
        && m.from_flow()
            .zip(n50)
            .is_some_and(|(x, y)| (x > lim) != (y > lim))
    {
        value = Pending;
    }
    let zones = c
        .model
        .zones
        .iter()
        .enumerate()
        .filter(|(i, z)| daylight::heated(c, *i) && m.zones.contains(&z.id))
        .map(|(i, _)| i + 1)
        .collect::<Vec<_>>();
    a.ref_id = "1045";
    let (de, it) = status("Unterdruck und Verfahren", "Depressione e metodo");
    a.test(
        &format!("{code}-procedure"),
        "2",
        &de,
        &it,
        format!(
            "{} · {} m³",
            match m.method {
                Method::Unknown => "–",
                Method::Occupied => "1",
                Method::Envelope => "2",
                Method::Special => "3",
            },
            val(m.internal_m3)
        ),
        checked,
    );
    if m.flow_m3h.is_some() {
        let (de, it) = status(
            "Leckagestrom und Prüfvolumen",
            "Portata e volume della prova",
        );
        a.test(
            &format!("{code}-flow"),
            "2.1",
            &de,
            &it,
            format!(
                "{} m³/h / {} m³ = {} 1/h",
                val(m.flow_m3h),
                val(m.internal_m3),
                val(m.from_flow())
            ),
            if m.from_flow().is_none() {
                Missing
            } else {
                observed(Some(m.consistent()))
            },
        );
    }
    if m.method == Method::Envelope {
        let (de, it) = status(
            "Verfahren 1 überschritten oder technische Begründung",
            "Superamento nel metodo 1 o giustificazione tecnica",
        );
        a.test(
            &format!("{code}-repeat"),
            "2.2",
            &de,
            &it,
            format!("{} 1/h · {}", val(m.first), m.reason),
            if !m.reason.trim().is_empty() || m.first.is_some_and(|v| v > lim) {
                Pending
            } else {
                Missing
            },
        );
    }
    let documents = usize::from(m.signed && !m.reference.trim().is_empty())
        + usize::from(m.exterior_photo)
        + usize::from(m.fan_photo)
        + usize::from(m.annex)
        + usize::from(m.leakage);
    let (de, it) = status("Bericht und Dokumentation", "Relazione e documentazione");
    a.test(
        &format!("{code}-files"),
        "4",
        &de,
        &it,
        format!("{documents} / 5 · {}", m.reference),
        if documents == 5 { Pending } else { Missing },
    );
    if zones.len() != m.zones.len() {
        let (de, it) = status("Raumzuordnung prüfen", "Verificare i locali");
        a.test(
            &format!("{code}-rooms"),
            "4",
            &de,
            &it,
            format!("{} / {}", zones.len(), m.zones.len()),
            Missing,
        );
    }
    a.ref_id = "1327";
    let (de, it) = status(
        if m.added && repair {
            "Neue Wohneinheit"
        } else {
            "Messung n50"
        },
        if m.added && repair {
            "Nuova abitazione"
        } else {
            "Misura n50"
        },
    );
    let unit_limit = specific.then_some(lim);
    let text = if specific {
        format!("{} ≤ {} 1/h", val(n50), num(lim))
    } else {
        format!("{} 1/h", val(n50))
    };
    a.test(
        &code,
        if repair { "5.7.1" } else { "4.6.3" },
        &de,
        &it,
        text,
        value,
    );
    UnitResult {
        id: m.id,
        unit: m.unit.clone(),
        zones,
        plan: plan::derive(c, m).ok(),
        calculated: m.from_flow(),
        n50,
        limit: unit_limit,
        procedure: checked,
        value,
    }
}
pub(in crate::klimahaus::static137::review) fn audit(
    a: &mut Assess<'_>,
    c: &Case,
    context: Parameters,
) {
    let Parameters {
        usage,
        new,
        repair,
        units,
        entered,
        effective,
        gold,
    } = context;
    let m = a.cfg;
    let survey = &m.pressure;
    let residential = matches!(usage, 2 | 3);
    let required = repair || new && residential;
    let detailed = !survey.empty();
    if !required {
        a.test(
            "bdt-scope",
            if new { "4.6" } else { "5.7" },
            "Anwendbarkeit der BDT-Pflicht",
            "Obbligo della prova di tenuta",
            format!("I6 · {usage}"),
            if matches!(usage, 0 | 4) {
                Pending
            } else {
                Exception
            },
        );
        if !detailed {
            return;
        }
    }
    let limit = if repair {
        3.
    } else if gold {
        0.6
    } else {
        1.5
    };
    let section = if repair || !new { "5.7" } else { "4.6.3" };
    let has_new = m.has("new_unit") || survey.tests.iter().any(|t| t.added);
    let minimum = units
        .filter(|_| residential && required)
        .map(|n| survey.required(n as usize, repair, has_new));
    let mut count = 0;
    let mut rows = Vec::new();
    if detailed {
        for test in &survey.tests {
            let item = assess(
                a,
                c,
                test,
                limit,
                repair,
                required && (units == Some(1.) || survey.whole),
            );
            count += usize::from(item.procedure == Met);
            rows.push(item);
        }
        if required && residential && units.is_none() {
            a.test(
                "bdt-units",
                "4.6.2",
                "Anzahl Wohneinheiten",
                "Numero di abitazioni",
                "–".into(),
                Missing,
            );
        }
        if required && units.is_some_and(|n| survey.tests.len() as f64 > n) {
            a.test(
                "bdt-excess",
                "4.6.2",
                "Mehr Messungen als Wohneinheiten",
                "Più prove che abitazioni",
                format!("{} / {}", survey.tests.len(), val(units)),
                Failed,
            );
        }
        if survey.whole && required {
            a.test(
                "bdt-building",
                "4.6.1",
                "Gesamtgebäude bei Leckagen zwischen Wohnungen",
                "Intero edificio per perdite tra unità",
                "BDT".into(),
                if survey.interunit && survey.approval {
                    Exception
                } else {
                    Missing
                },
            );
            a.doc(
                "bdt-approval",
                "4.6.1",
                "Vorherige Zustimmung der Agentur",
                "Assenso preventivo dell’Agenzia",
            );
        } else if required && residential {
            let attic = survey
                .tests
                .iter()
                .zip(&rows)
                .filter(|(t, q)| t.attic && q.procedure == Met)
                .count();
            let state = match survey.attic {
                None => Missing,
                Some(true) => observed(Some(attic > 0)),
                Some(false) if survey.tests.iter().any(|t| t.attic) => Failed,
                Some(false) => Pending,
            };
            a.test(
                "bdt-attic",
                "4.6.1",
                "Wohnung im Dachgeschoss geprüft",
                "Abitazione nel sottotetto verificata",
                attic.to_string(),
                state,
            );
        }
        if repair && has_new {
            let new = survey
                .tests
                .iter()
                .zip(&rows)
                .filter(|(t, _)| t.added)
                .map(|(_, q)| q)
                .collect::<Vec<_>>();
            let outcome = if new.is_empty() {
                Missing
            } else if new.iter().any(|q| q.value == Failed) {
                Failed
            } else if new.iter().any(|q| q.procedure != Met || q.value != Met) {
                Missing
            } else {
                Met
            };
            a.test(
                "r-new-unit",
                "5.7.1",
                "Neue Wohneinheiten einzeln",
                "Nuove unità singole",
                format!("{} × · ≤ 1,5 1/h", new.len()),
                outcome,
            );
        }
        a.ref_id = "1045";
        a.test(
            "bdt-course",
            "5",
            "Schulung der messenden Fachkraft",
            "Formazione del tecnico",
            match survey.course {
                Course::Unknown => "–",
                Course::Agency => "KlimaHaus",
                Course::Supplier => "OEM",
            }
            .into(),
            if survey.course == Course::Unknown {
                Missing
            } else {
                Pending
            },
        );
        a.test(
            "bdt-calibrated",
            "4, B",
            "Kalibriererklärung und Gerätegenauigkeit",
            "Dichiarazione taratura e precisione",
            "0–100 Pa · ±1 Pa".into(),
            if survey.calibrated { Pending } else { Missing },
        );
        a.doc(
            "bdt-appendix",
            "4, A–B",
            "Checkliste und Kalibriererklärung",
            "Checklist e dichiarazione di taratura",
        );
        a.ref_id = "1327";
    }
    if let Some(minimum) = minimum {
        if !survey.whole {
            let qty = if detailed {
                Some(count as f64)
            } else {
                m.value("bdt_count")
            };
            a.limit(
                "bdt-count",
                if repair { "5.7.1" } else { "4.6.2" },
                "Mindestanzahl Messungen",
                "Numero minimo di misure",
                qty,
                "≥",
                minimum as f64,
                "",
            );
        }
    }
    let mean = if detailed {
        survey.mean()
    } else {
        m.value("n50")
    };

    let mut state = threshold(mean, limit, !repair);
    let calculated = mean.map(|_| {
        rows.iter()
            .filter_map(|q| q.calculated.or(q.n50))
            .sum::<f64>()
            / rows.len().max(1) as f64
    });
    if detailed
        && mean.is_some()
        && (!required
            || state == Met
                && (survey.whole || !residential || rows.iter().any(|q| q.procedure != Met))
            || threshold(calculated, limit, !repair) != state)
    {
        state = Pending;
    }
    a.test(
        "n50",
        section,
        "Luftdichtheit n50",
        "Tenuta all’aria n50",
        if required {
            format!("{} ≤ {} 1/h", val(mean), num(limit))
        } else {
            format!("{} 1/h", val(mean))
        },
        state,
    );
    if mean.is_some() {
        a.test(
            "n50-data",
            section,
            "Messwert im Eingabefeld F28",
            "Misura in F28",
            val(entered),
            same(mean, entered),
        );
        a.test(
            "n50-effective",
            section,
            "Wirksamer Luftwechsel I28",
            "Ricambio effettivo I28",
            val(effective),
            same(mean, effective),
        );
    }
    if detailed {
        if m.value("n50").is_some() {
            a.test(
                "bdt-legacy",
                section,
                "Manueller Vergleichswert",
                "Valore manuale",
                val(m.value("n50")),
                same(mean, m.value("n50")),
            );
        }
        a.report.pressure = Some(Summary {
            measurements: rows,
            count,
            minimum,
            limit: required.then_some(limit),
            mean,
            entered,
            effective,
            whole: survey.whole,
            applied: survey.apply && same(mean, entered) == Met,
        });
    }
    if !required {
        return;
    }
    a.ref_id = "1045";
    a.doc(
        "blower",
        "BDT",
        "Messbericht Luftdichtheit",
        "Rapporto di tenuta all’aria",
    );
    a.ref_id = "1327";
}
