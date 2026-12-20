use super::*;
use Outcome::{Exception, Failed, Met, Missing, Review as Pending};

pub(super) fn requirements(zone: &str, cold: bool) -> (Option<f64>, bool) {
    if cold {
        return (None, false);
    }
    match zone {
        "A" | "B" | "C" | "D" => (Some(12.), true),
        "E" | "F" => (Some(9.), false),
        _ => (None, false),
    }
}
pub(super) fn performance(
    s: &Summary,
    assembly: Option<&Assembly>,
    reasons: &mut Vec<String>,
) -> Outcome {
    if s.cold {
        return Exception;
    }
    let Some(min) = s.min_shift else {
        reasons.push("zone".into());
        return Missing;
    };
    let Some(v) = assembly else {
        reasons.push("assembly".into());
        return Missing;
    };
    let (mut failed, mut missing, mut review) = (false, false, false);
    let mut verify = |why: &str, ok: Option<bool>| {
        if ok != Some(true) {
            reasons.push(why.into());
            failed |= ok == Some(false);
            missing |= ok.is_none();
        }
    };
    verify("shift", v.shift.map(|v| v + 1e-10 >= min));
    if s.detailed {
        verify(
            "decrement",
            v.decrement.map(|f| f >= 0. && f <= 0.3 + 1e-10),
        );
        match v.y11 {
            None => verify("admittance", None),
            Some(y) if y < 2. - 1e-10 => {
                let full = match (s.cooling, s.coverage_pct) {
                    (Some(false), _) => Some(false),
                    (_, Some(q)) if q < 100. => Some(false),
                    (Some(true), Some(100.)) => Some(true),
                    _ => None,
                };
                verify("cooling", full);
                review = full == Some(true);
                reasons.push("admittance".into());
            }
            _ => (),
        }
    }
    if failed {
        Failed
    } else if missing {
        Missing
    } else if review {
        Pending
    } else {
        Met
    }
}
pub(super) fn apply(
    q: &Surface,
    active: bool,
    repair: bool,
    cold: bool,
    perf: Outcome,
    notes: &mut Vec<String>,
) -> (Outcome, Outcome) {
    if !active {
        return (Pending, Pending);
    }
    if cold || q.exposed == Some(false) || repair && q.renovated == Some(false) {
        return (Exception, Exception);
    }
    if q.exposed.is_none() {
        notes.push("exposure".into());
    }
    if repair && q.renovated.is_none() {
        notes.push("work".into());
    }
    if q.exposed.is_none() || repair && q.renovated.is_none() {
        // A passing assembly also passes if every surface is exposed. A
        // shortfall only becomes a failed requirement once exposure is known.
        return (Missing, if perf == Met { Met } else { Pending });
    }
    (Met, perf)
}
fn read_assemblies(t: &Template, plan: &Plan, calc: &mut Calculation<'_>) -> Vec<Assembly> {
    let mut list = Vec::new();
    for sheet in 1..=30 {
        let Some(Input::Text(name)) = plan.fields.get(&format!("{sheet}!B6")) else {
            continue;
        };
        if name.trim().is_empty() {
            continue;
        }
        let key = sheet.to_string();
        let mut read = |addr: &str| {
            t.book
                .key(&key, addr)
                .ok()
                .and_then(|k| calc.value(k).number())
                .filter(|v| v.is_finite())
        };
        list.push(Assembly {
            sheet,
            name: name.clone(),
            code: read("AG6").unwrap_or_default() as u8,
            u: read("Z19"),
            ki: read("Z20"),
            ke: read("Z21"),
            y12: read("Z22"),
            shift: read("Z23"),
            y11: read("Z24"),
            decrement: read("Z25"),
        });
    }
    list
}
pub(in crate::klimahaus::static137::review) fn audit(
    a: &mut Assess<'_>,
    t: &Template,
    plan: &Plan,
    calc: &mut Calculation<'_>,
    new: bool,
    repair: bool,
) {
    let Some(sun) = &a.report.sun else {
        return;
    };
    let zone = sun.zone.clone();
    let cold = sun.cold;
    let (min_shift, detailed) = requirements(&zone, cold);
    let section = if repair {
        "5.4.1, Tab. 6"
    } else {
        "4.5.2, Tab. 6"
    };
    let cfg = &a.cfg.opaque;
    let cooling = t
        .book
        .key(COOL, "L7")
        .ok()
        .and_then(|k| calc.value(k).number())
        .and_then(|q| match q as u8 {
            1..=5 => Some(true),
            6 => Some(false),
            _ => None,
        });
    let mut summary = Summary {
        zone,
        cooling,
        coverage_pct: cfg.coverage_pct,
        checks_active: new || repair,
        min_shift,
        detailed,
        cold,
        assemblies: read_assemblies(t, plan, calc),
        rows: vec![],
    };
    let mut totals = [0_usize; 4];
    let mut need_cooling = false;
    for link in &plan.opaque {
        let row = link.row;
        let number = |col: &str| {
            plan.fields
                .get(&format!("{OUTSIDE}!{col}{row}"))
                .and_then(Input::number)
        };
        let text = |col: &str| {
            plan.fields
                .get(&format!("{OUTSIDE}!{col}{row}"))
                .map(Input::display)
                .unwrap_or_default()
        };
        let label = text("C");
        let name = text("D");
        let mut matches = summary.assemblies.iter().filter(|v| v.name == name);
        let assembly = matches.next().filter(|_| matches.next().is_none());
        let data = cfg.surfaces.get(&link.key).cloned().unwrap_or_default();
        let mut reasons = Vec::new();
        let result = performance(&summary, assembly, &mut reasons);
        let (exposure, requirement) = apply(
            &data,
            summary.checks_active,
            repair,
            cold,
            result,
            &mut reasons,
        );
        if requirement != Exception && reasons.iter().any(|q| q == "admittance") {
            need_cooling = true;
        }
        let pos = match requirement {
            Met => 0,
            Failed => 1,
            Exception => 2,
            _ => 3,
        };
        totals[pos] += 1;
        if summary.checks_active && (!cfg.empty() || requirement == Failed) {
            let mut proof = format!(
                "{} · {} h",
                summary.zone,
                val(assembly.and_then(|m| m.shift))
            );
            if detailed {
                proof.push_str(&format!(
                    " · f {} · Y11 {} W/(m²K)",
                    val(assembly.and_then(|m| m.decrement)),
                    val(assembly.and_then(|m| m.y11))
                ));
            }
            a.test(
                &format!("opaque-{row}"),
                section,
                &format!("{label} · Sommer"),
                &format!("{label} · Estate"),
                proof,
                requirement,
            );
        }
        summary.rows.push(ResultRow {
            key: link.key.clone(),
            source: link.source.clone(),
            row,
            label,
            sheet: assembly.map(|m| m.sheet),
            area: number("E"),
            direction: link.direction,
            inclination: number("G"),
            parameters: ["H", "I", "J", "K", "L"].map(number),
            exposure,
            requirement,
            performance: result,
            reasons,
        });
    }
    summary.rows.sort_by_key(|r| r.row);
    if summary.checks_active {
        let n = summary.rows.len();
        let status = if n == 0 {
            Missing
        } else if totals[1] > 0 {
            Failed
        } else if totals[3] > 0 {
            Pending
        } else if totals[2] == n {
            Exception
        } else {
            Met
        };
        a.test(
            "opaque-summer",
            section,
            "Wände und Dach im Sommer",
            "Pareti e coperture in estate",
            format!(
                "{} · {} / {} · Δt ≥ {} h",
                summary.zone,
                totals[0],
                n,
                val(summary.min_shift)
            ),
            status,
        );
        if need_cooling {
            a.test(
                "opaque-cooling",
                section,
                "Kühlung bei Y11 unter 2 W/(m²K)",
                "Raffrescamento con Y11 sotto 2 W/(m²K)",
                format!("{} / 100 %", val(cfg.coverage_pct)),
                if cooling == Some(false) || cfg.coverage_pct.is_some_and(|p| p < 100.) {
                    Failed
                } else if cooling == Some(true) && cfg.coverage_pct == Some(100.) {
                    Pending
                } else {
                    Missing
                },
            );
            a.doc(
                "opaque-plant",
                section,
                "Nachweis voller Kühldeckung",
                "Prova della copertura frigorifera integrale",
            );
        }
        if !cold && summary.rows.iter().any(|r| r.exposure == Exception) {
            a.doc(
                "opaque-scope",
                section,
                "Besonnung und Umfang des Eingriffs",
                "Esposizione e ambito dell’intervento",
            );
        }
    }
    a.report.opaque = Some(summary);
}
