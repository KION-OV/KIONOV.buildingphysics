use super::*;
use Outcome::{Exception, Failed, Met, Missing, Review as Pending};

pub(super) fn cooling(cold: bool, below: Option<bool>, substitute: bool) -> Outcome {
    match below {
        _ if cold => Exception,
        Some(true) => Met,
        Some(false) if substitute => Exception,
        Some(false) => Failed,
        None => Missing,
    }
}
fn matches_g(a: Option<f64>, b: Option<f64>) -> Option<bool> {
    a.zip(b).map(|(x, y)| (x - y).abs() <= 1e-8)
}
pub(super) fn qualify(e: &mut Entry, m: &Device, detailed: bool, original: Option<f64>) {
    let proof = e.proof();
    let mut fail = false;
    let mut missing = false;
    let mut test = |code: &str, ok: Option<bool>| {
        if ok != Some(true) {
            fail |= ok == Some(false);
            missing |= ok.is_none();
            e.reasons.push(code.to_string());
        }
    };
    if m.kind == Kind::Unknown {
        e.outcome = Missing;
        e.reasons.push("unknown".into());
        return;
    }
    test("row", e.row.map(|_| true));
    test(
        "season",
        e.winter
            .zip(e.summer)
            .map(|(h, c)| (0.0..=1.0).contains(&h) && (0.0..=1.0).contains(&c)),
    );
    match m.kind {
        Kind::None | Kind::Interior => test("outside", Some(false)),
        Kind::Fixed => {
            test("g", matches_g(e.g, m.gtot));
            test("glass", original.zip(m.gtot).map(|(g, q)| q <= g + 1e-10));
        }
        Kind::Projection => {
            test("projection", m.has_projection().then_some(true));
            test("detailed", detailed.then_some(true));
            // An unrelated obstacle may reduce U, but does not demonstrate
            // the building projection alone meets §4.5.6 or §5.5.3.
            test("obstruction", (m.obstruction.depth == 0.).then_some(true));
        }
        _ => {
            if let Some(gtot) = m.gtot {
                test("closed", matches_g(e.closed, Some(gtot)));
                test("glass", original.map(|g| gtot <= g + 1e-10));
            } else {
                test(
                    "device",
                    (m.product > 0 || m.absorption.zip(m.transmission).is_some()).then_some(true),
                );
            }
            if m.absorption.is_some() != m.transmission.is_some() {
                test("optics", None);
            }
            if m.kind == Kind::Sealed {
                let s = &m.sealed;
                test("panes", s.panes.map(|n| n >= 3));
                test(
                    "coating",
                    match s.coating {
                        Coating::Unknown => None,
                        Coating::Other => Some(false),
                        Coating::ThreeFive => Some(true),
                        Coating::TwoFive => s.outer_g.map(|g| g <= 0.4),
                    },
                );
                test("edge", s.warm_edge);
                test("reflection", s.reflection.map(|r| r >= 0.8));
                test("lab", s.lab);
                test("monitor", s.monitored);
            }
        }
    }
    if let Some(limit) = m.kind.limit() {
        let known = match m.kind {
            Kind::Projection if !detailed || !m.has_projection() || m.obstruction.depth > 0. => {
                None
            }
            Kind::Fixed if m.gtot.is_none() => None,
            _ => proof,
        };
        test("limit", known.map(|v| v >= 0. && v <= limit + 1e-10));
    }
    e.outcome = if fail {
        Failed
    } else if missing {
        Missing
    } else {
        Met
    };
}
pub(super) fn application(
    repair: bool,
    cold: bool,
    below: Option<bool>,
    entry: &Entry,
    m: &Device,
) -> Outcome {
    if entry.direction == Some(0)
        || cold
        || below == Some(true)
        || repair && m.replaced == Some(false)
        || repair && m.constrained
    {
        Exception
    } else if entry.direction.is_none() || below.is_none() || repair && m.replaced.is_none() {
        Missing
    } else {
        entry.outcome
    }
}
fn value(t: &Template, calc: &mut Calculation<'_>, sheet: &str, label: &str) -> Value {
    t.book
        .key(sheet, label)
        .ok()
        .map(|k| calc.value(k))
        .unwrap_or_default()
}
fn hdd(
    t: &Template,
    calc: &mut Calculation<'_>,
    group: usize,
    site: &str,
    zone: &str,
) -> Option<f64> {
    // Read the active station line only, never copy a station list to a study.
    // The main Italian catalogue's CO2-only GG and the example SIAPE data
    // are not evidence of the project's heating degree days.
    let (sheet, cell) = match group {
        2 => ("Klimadaten-dati clima Südtirol", "EQ4"),
        3 => ("Klimadaten-dati clima Friaul", "EH4"),
        _ => return None,
    };
    if site.trim().is_empty()
        || zone.trim().is_empty()
        || !["B4", "C4", "D4"].iter().any(|addr| {
            value(t, calc, sheet, addr)
                .to_string()
                .trim()
                .eq_ignore_ascii_case(site.trim())
        })
    {
        return None;
    }
    value(t, calc, sheet, cell)
        .number()
        .filter(|n| *n > 0. && n.is_finite())
}

#[allow(clippy::too_many_arguments)]
pub(in crate::klimahaus::static137::review) fn audit(
    a: &mut Assess<'_>,
    t: &Template,
    p: &Project,
    c: &Case,
    settings: &Settings,
    plan: &Plan,
    r: &ResultSet,
    calc: &mut Calculation<'_>,
    usage: usize,
    new: bool,
    repair: bool,
) {
    let survey = &a.cfg.sun;
    let configured = !survey.empty();
    let products = t
        .book
        .key(SHADE, "E12")
        .ok()
        .and_then(|k| calc.options(k).ok())
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .filter(|(_, v)| !v.is_empty())
        .map(|(i, v)| ((i + 1) as u8, v.to_string()))
        .collect();
    let zone = match value(t, calc, OBJECT, "F19") {
        Value::Text(v) => v.to_string(),
        _ => String::new(),
    };
    let group = value(t, calc, OBJECT, "I15").number().unwrap_or_default() as usize;
    let official_hdd = hdd(t, calc, group, &r.string("climate"), &zone);
    let specified = a.cfg.value("hdd");
    let conflict = specified
        .zip(official_hdd)
        .is_some_and(|(x, y)| (x - y).abs() > 0.5);
    let site_hdd = official_hdd.or(specified);
    let cold = !conflict && site_hdd.is_some_and(|q| q > 4000.) && zone == "F";
    let limit = match usage {
        2 | 3 | 5 => Some(15.),
        1 | 6..=16 => Some(20.),
        _ => None,
    };
    let specific = r.num("summer_specific").filter(|v| *v >= 0.);
    let below = specific.zip(limit).map(|(x, y)| x <= y + 1e-10);
    let mut report = Summary {
        cold,
        configured,
        products,
        site_hdd,
        official_hdd,
        zone,
        specific,
        limit,
        applicable: 0,
        qualified: 0,
        entries: vec![],
    };
    let mut rows = BTreeMap::new();
    if !settings.envelope_manual {
        for row in 47..=197 {
            if let Some(Input::Text(label)) = plan.fields.get(&format!("{WINDOWS}!B{row}")) {
                rows.insert(label.as_str(), row);
            }
        }
    }
    let mut unlocated = 0usize;
    for w in windows(c, settings.north(p, c)) {
        let id = w.opening.id;
        let key = format!("F-{id}");
        let m = survey.windows.get(&id).cloned().unwrap_or_default();
        let original = c
            .parts
            .assignments
            .get(&key)
            .and_then(|k| c.parts.products.get(k))
            .and_then(|p| p.part.window.as_ref())
            .map(|g| g.g);
        let row = rows.get(key.as_str()).copied();
        let mut read = |sheet: &str, col: &str, offset: usize| {
            row.and_then(|n| value(t, calc, sheet, &format!("{col}{}", n - offset)).number())
        };
        let mut e = Entry {
            id,
            zone: w.zone + 1,
            row,
            direction: w.direction,
            azimuth: w.azimuth,
            kind: m.kind,
            winter_shade: m.winter(w.direction, w.opening.width(), w.opening.height),
            g: read(WINDOWS, "AX", 0),
            closed: read(SHADE, "I", 35),
            winter: read(SHADE, "T", 35),
            summer: read(SHADE, "U", 35),
            limit: m.kind.limit(),
            outcome: Missing,
            requirement: Missing,
            reasons: vec![],
        };
        qualify(&mut e, &m, survey.detailed, original);
        e.requirement = if !new && !repair {
            Pending
        } else {
            application(repair, cold, below, &e, &m)
        };
        if e.direction.is_none() || e.row.is_none() {
            unlocated += 1;
        }
        if e.direction != Some(0) {
            report.applicable += 1;
            report.qualified += usize::from(e.outcome == Met && e.direction.is_some());
        }
        if configured && (new || repair) {
            let code = format!("sun-f{id}");
            let section = if repair { "5.5" } else { "4.5.3–6" };
            a.test(
                &code,
                section,
                &format!("{key} · Sonnenschutz"),
                &format!("{key} · Schermatura"),
                format!(
                    "{} · gtot {} · ≤ {}",
                    e.azimuth
                        .map(|v| format!("{}°", num(v)))
                        .unwrap_or_else(|| "–".into()),
                    val(e.proof()),
                    val(e.limit)
                ),
                e.requirement,
            );
            if repair && m.constrained && m.replaced != Some(false) && e.direction != Some(0) {
                a.doc(
                    &format!("{code}-m2"),
                    "5.2, 5.5",
                    &format!("{key} · Bauauflage"),
                    &format!("{key} · Vincolo"),
                );
            }
            if m.kind == Kind::Sealed {
                a.doc(
                    &format!("{code}-cert"),
                    section,
                    &format!("{key} · Prüfinstitut und Fremdüberwachung"),
                    &format!("{key} · Laboratorio e controllo esterno"),
                );
            }
        }
        report.entries.push(e);
    }
    if new || repair {
        let section = if repair { "5.3" } else { "4.5.1" };
        let label = if repair { "r-cool" } else { "summer-cooling" };
        let full = survey.complete
            && !settings.envelope_manual
            && unlocated == 0
            && !report.entries.is_empty()
            && report.entries.len() == rows.len()
            && survey.windows.len() == rows.len()
            && report
                .entries
                .iter()
                .all(|e| survey.windows.contains_key(&e.id))
            && !plan
                .issues
                .iter()
                .any(|s| s.starts_with("boundary-opening-") || s.starts_with("sun-"));
        if conflict || site_hdd.is_some_and(|v| v > 4000.) || configured {
            a.test(
                "sun-hdd",
                section,
                "Heizgradtage und Klimazone",
                "Gradi giorno e zona climatica",
                format!(
                    "{} · {} Kd · {} Kd",
                    report.zone,
                    val(official_hdd),
                    val(specified)
                ),
                if conflict || site_hdd.is_some_and(|q| q > 4000.) && !cold {
                    Pending
                } else if site_hdd.is_none() {
                    Missing
                } else if cold {
                    Exception
                } else {
                    Met
                },
            );
        }
        let substitute = full && report.qualified == report.applicable;
        let outcome = cooling(cold, below, substitute);
        a.test(
            label,
            section,
            "Sensible Kühlung am Standort",
            "Raffrescamento sensibile locale",
            super::cooling::relation(specific, limit),
            outcome,
        );
        if configured || (!cold && below == Some(false)) || a.cfg.has("shading") {
            a.test(
                "sun-all",
                section,
                "Alle Glasflächen außer Nord",
                "Tutti i vetri escluso nord",
                format!("{} / {}", report.qualified, report.applicable),
                if cold || below == Some(true) {
                    Exception
                } else if !full {
                    Missing
                } else if substitute {
                    Met
                } else if report
                    .entries
                    .iter()
                    .any(|q| q.direction != Some(0) && q.outcome == Failed)
                {
                    Failed
                } else {
                    Missing
                },
            );
            if !cold && below != Some(true) {
                a.doc(
                    if repair { "r-solar" } else { "sun-products" },
                    section,
                    "Sonnenschutz aller betroffenen Glasflächen",
                    "Schermatura di tutte le vetrate interessate",
                );
            }
        }
    }
    a.report.sun = Some(report);
}
