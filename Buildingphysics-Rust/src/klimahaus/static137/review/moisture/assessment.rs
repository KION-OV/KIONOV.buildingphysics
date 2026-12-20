use super::*;
use crate::library::components::wall;
use Outcome::{Document, Failed, Met, Missing, Review as Pending};
fn climate(t: &Template, calc: &mut Calculation<'_>) -> Option<Series> {
    let mut v = [[0.; 2]; 12];
    for (i, pair) in v.iter_mut().enumerate() {
        let mut read = |col: &str| {
            calc.value(t.book.key(MONTHLY, &format!("{col}{}", 158 + i)).ok()?)
                .number()
        };
        *pair = [read("C")?, 100. * read("AH")?];
        if pair[1] <= 0. {
            return None;
        }
    }
    valid_series(Some(&v), false).then_some(v)
}
fn targets(c: &Case) -> BTreeMap<(String, Boundary), BTreeSet<String>> {
    let mut list = BTreeMap::<_, BTreeSet<_>>::new();
    let mut add = |key: String, b: Boundary| {
        if let Some(id) = c.parts.assignments.get(&key) {
            list.entry((id.clone(), b)).or_default().insert(key);
        }
    };
    for f in &c.model.faces {
        if let Some((b, _)) = Boundary::face(c, f, false) {
            add(wall(f.wall, f.outside()), b);
        }
    }
    for d in c.model.deck_rows() {
        if let Some(b) = Boundary::deck(c, d, false) {
            add(c.model.slab_key(d), b)
        }
    }
    list
}
fn affected(q: &Choice, positions: &BTreeSet<String>, s: &Settings) -> Option<bool> {
    let values = positions
        .iter()
        .map(|pos| s.audit.opaque.surfaces.get(pos).and_then(|v| v.renovated))
        .collect::<Vec<_>>();
    if values.contains(&Some(true)) {
        return Some(true);
    }
    q.affected
        .or_else(|| values.iter().all(|v| *v == Some(false)).then_some(false))
}

fn one(
    c: &Case,
    s: &Settings,
    id: &str,
    b: Boundary,
    positions: &BTreeSet<String>,
    summary: &Summary,
) -> Entry {
    let cfg = &s.audit.moisture;
    let key = b.key(id);
    let q = cfg.elements.get(&key).cloned().unwrap_or_default();
    let code = b.code(id, s).unwrap_or_default();
    let outdoor = matches!(
        b,
        Boundary::Wall | Boundary::Overhang | Boundary::Roof | Boundary::Slope
    );
    let touched = affected(&q, positions, s);
    let mut required = if q.required {
        Some(true)
    } else {
        q.system.required(summary.new, touched)
    };
    let mut reasons = Vec::new();
    let invalid = q.system == System::TimberRoof && (b != Boundary::Roof || matches!(code, 4 | 8))
        || q.system == System::Etics && !matches!(b, Boundary::Wall | Boundary::Overhang);
    if invalid {
        reasons.push("system".into());
        required = None;
    }
    if q.affected == Some(false) && touched == Some(true) {
        reasons.push("conflict".into())
    }
    if required.is_none() {
        reasons.push("scope".into())
    }
    let etics = q.system == System::Etics;
    let mut entry = Entry {
        key,
        product: id.into(),
        positions: positions.iter().cloned().collect(),
        code,
        outdoor,
        required,
        affected: touched,
        etics,
        limit: q.allowance(),
        years: vec![],
        reasons,
        outcome: Pending,
    };
    entry.positions.sort_by_key(|v| {
        v.rsplit('-')
            .next()
            .and_then(|n| n.parse::<usize>().ok())
            .unwrap_or_default()
    });
    if q.external {
        entry.reasons.push("external".into());
        if q.reference.trim().is_empty() {
            entry.outcome = Document;
        }
        return entry;
    }
    if !q.calculate && required != Some(true) {
        if required.is_none() {
            entry.outcome = Missing;
        }
        return entry;
    }
    let Some(weather) = cfg.outside.or(summary.weather) else {
        entry.reasons.push("weather".into());
        entry.outcome = Missing;
        return entry;
    };
    if !outdoor && q.boundary.is_none() {
        entry.reasons.push("adjacent".into());
        entry.outcome = Missing;
        return entry;
    }
    let adjacent = if outdoor {
        if q.boundary.is_some() {
            entry.reasons.push("unused".into())
        }
        None
    } else {
        q.boundary.as_ref()
    };
    let Some(climate) = cfg.climate(&weather, adjacent) else {
        entry.reasons.push("inside".into());
        entry.outcome = Missing;
        return entry;
    };
    let Some(paths) = c
        .parts
        .products
        .get(id)
        .and_then(|spec| cladding::effective(spec, s, &entry.key, code).ok())
        .and_then(|spec| sections(&spec))
    else {
        entry.reasons.push("materials".into());
        entry.outcome = Missing;
        return entry;
    };
    if cfg.source.trim().is_empty() {
        entry.reasons.push("source".into())
    }
    if q.applicable != Some(true) {
        entry.reasons.push(
            if q.applicable == Some(false) {
                "effects"
            } else {
                "applicability"
            }
            .into(),
        )
    }
    if !matches!(summary.usage, 1..=4) && cfg.interior != Interior::Monthly {
        entry.reasons.push("usage".into())
    }
    if paths.len() > 1 {
        entry.reasons.push("paths".into())
    }
    if matches!(code, 2 | 4 | 6 | 8 | 13) {
        entry.reasons.push("ventilated".into())
    }
    entry.years = paths.into_iter().map(|p| Year::run(p, &climate)).collect();
    if entry.years.iter().any(|v| v.peak >= entry.limit) {
        entry.reasons.push("limit".into())
    }
    if entry.years.iter().any(|v| !v.dry()) {
        entry.reasons.push("remaining".into())
    }
    if entry.years.iter().any(|v| {
        v.months
            .iter()
            .any(|m| m.inside_surface || m.outside_surface)
    }) {
        entry.reasons.push("surface".into())
    }
    entry.outcome = if entry.years.iter().any(|v| !v.within(entry.limit)) {
        Failed
    } else if !entry.reasons.is_empty() {
        Pending
    } else {
        Met
    };
    entry
}

pub(in super::super) fn audit(
    a: &mut Assess<'_>,
    c: &Case,
    s: &Settings,
    t: &Template,
    calc: &mut Calculation<'_>,
    usage: usize,
    new: bool,
    repair: bool,
    legal: bool,
) {
    let cfg = &s.audit.moisture;
    let mut m = Summary {
        weather: climate(t, calc),
        source: cfg.source.clone(),
        legal,
        new: new && !repair,
        usage,
        ..Default::default()
    };
    if !s.envelope_manual {
        for ((id, b), positions) in targets(c) {
            m.elements.push(one(c, s, &id, b, &positions, &m));
        }
    }
    m.orphan = cfg
        .elements
        .keys()
        .filter(|k| !m.elements.iter().any(|v| &v.key == *k))
        .cloned()
        .collect();
    let ch = if repair { "5.8 · D.2" } else { "4.4 · D.2" };
    if legal {
        let open = m.elements.iter().filter(|v| v.required.is_none()).count();
        let count = m
            .elements
            .iter()
            .filter(|v| v.required == Some(true))
            .count();
        let n = m.elements.len();
        if n == 0 || open > 0 || !m.orphan.is_empty() {
            a.test(
                "moisture-scope",
                ch,
                "Aufbauten mit Nachweispflicht klären",
                "Individuare stratigrafie da verificare",
                if m.orphan.is_empty() {
                    format!("{} / {n}", n - open)
                } else {
                    format!("{} / {n} · ? {}", n - open, m.orphan.len())
                },
                Missing,
            );
        }
        let etics = m.elements.iter().filter(|v| v.etics).collect::<Vec<_>>();
        if !etics.is_empty() {
            let refs = etics
                .iter()
                .filter(|v| !cfg.elements[&v.key].installation.trim().is_empty())
                .count();
            let eta = etics
                .iter()
                .filter(|v| !cfg.elements[&v.key].eta.trim().is_empty())
                .count();
            a.test(
                "etics-install",
                "4.3",
                "WDVS · Verarbeitung und Normbezug prüfen",
                "ETICS · verificare posa e norma",
                format!("{refs} / {} · ETA {eta} / {}", etics.len(), etics.len()),
                if refs == etics.len() {
                    Pending
                } else {
                    Missing
                },
            );
            a.doc(
                "etics",
                "4.3",
                "WDVS · Ausführungsbeleg",
                "ETICS · documento di posa",
            );
        }
        if n == 0 || count > 0 || open > 0 {
            a.doc(
                if repair { "r-moisture" } else { "moisture" },
                ch,
                "Feuchteschutz je betroffenem Aufbau",
                "Condensa interstiziale per stratigrafia",
            );
        }
        for (i, v) in m.elements.iter().enumerate() {
            if v.required == Some(true)
                || !v.years.is_empty()
                || v.reasons.iter().any(|r| r == "system" || r == "conflict")
            {
                let mut value = v.key.clone();
                if let Some(peak) = v.peak() {
                    value.push_str(&format!(" · {} / {} g/m²", num(peak), num(v.limit)));
                }
                a.test(
                    &format!("moisture-case-{}", i + 1),
                    ch,
                    "Tauwasser und Rücktrocknung",
                    "Condensa e rievaporazione",
                    value,
                    v.outcome,
                );
            }
        }
        if m.elements
            .iter()
            .any(|v| v.reasons.iter().any(|r| r == "external" || r == "effects"))
        {
            a.doc(
                "moisture-report",
                "D.3–4",
                "Ergänzende Fachprüfung mit Bericht und Rechendatei",
                "Verifica integrativa con relazione e file di calcolo",
            );
        }
    }
    a.report.moisture = Some(m);
}
