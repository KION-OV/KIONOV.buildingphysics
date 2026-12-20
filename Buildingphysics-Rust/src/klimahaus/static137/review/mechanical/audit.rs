use super::*;
pub(in super::super) fn audit(
    a: &mut Assess<'_>,
    t: &Template,
    c: &Case,
    plan: &Plan,
    r: &ResultSet,
    calc: &mut Calculation<'_>,
    get: &impl Fn(&str, &str) -> Option<f64>,
    usage: usize,
    new: bool,
    units: Option<f64>,
    legal: bool,
) {
    let m = a.cfg;
    let mut sources = catalogue::Sources::default();
    let mut group = Summary {
        new,
        dwelling: matches!(usage, 2 | 3),
        usage,
        zone: r.string("zone"),
        units: units
            .filter(|v| *v > 0. && v.fract() == 0.)
            .map(|v| v as usize),
        ..Default::default()
    };
    for (i, &base) in services::VENT_ROWS.iter().enumerate() {
        let id = i as u8 + 1;
        let hp = services::thermo(i);
        let d = m.mechanical.devices.get(&id).cloned().unwrap_or_default();
        let data = |col: char, j: u32| get(AIR, &format!("{col}{}", base + j));
        let g = |n| data('G', n);
        let qty = data('D', 0);
        let flow = g(1);
        let vol = g(if hp { 11 } else { 6 });
        let active = [qty, flow, vol].into_iter().flatten().any(|n| n > 0.);
        if !active && !m.mechanical.devices.contains_key(&id) {
            continue;
        }
        let bypass = if hp {
            data('I', 6).map(|v| v == 1.)
        } else {
            data('I', 0).map(|v| v == 3.)
        };
        let mut v = Reading {
            number: id,
            title: d.title(),
            kind: if hp {
                Kind::Pump
            } else if d.kind() == Kind::Unknown && m.alternating(i) {
                Kind::Alternating
            } else {
                d.kind()
            },
            stage: if new { Stage::Installed } else { d.stage },
            source: d.source,
            count: qty,
            flow,
            volume: vol,
            hours: g(if hp { 12 } else { 7 }),
            expected: d.expected(usage),
            recovery: g(if hp { 4 } else { 2 }),
            latent: if hp { None } else { g(4) },
            summer: g(if hp { 5 } else { 3 }),
            bypass,
            specific: g(if hp { 10 } else { 5 }),
            reference: m.capacity(i, false),
            maximum: m.capacity(i, true),
            ..Default::default()
        };
        if v.title.is_empty() {
            let addr = format!("{AIR}!E{}", base - 1);
            if let Some(Input::Text(name)) = plan.fields.get(&addr) {
                v.title.clone_from(name);
            }
        }
        if hp {
            for n in 7..=9 {
                if let Some((heating, power)) = data('E', n).zip(g(n)) {
                    v.stations.push((format!("E{}", base + n), heating, power));
                }
            }
        }
        if active {
            let offset = if hp { 14 } else { 8 };
            for row in [base + offset, base + offset + 1] {
                let addr = format!("G{row}");
                if let Some(n) = t
                    .book
                    .key(AIR, &addr)
                    .ok()
                    .filter(|k| t.book.is_formula(*k))
                    .and_then(|k| calc.value(k).number())
                {
                    v.indicators.insert(addr, n);
                }
            }
        }
        if legal {
            v.evaluate(&group, &d, c, active, m);
            if let Some(point) = d.selected() {
                v.add(
                    "list",
                    "B.2",
                    (
                        "Messpunkt und Prüfsumme der Agenturliste",
                        "Punto di prova e impronta elenco dell’Agenzia",
                    ),
                    point.location(),
                    Some(sources.check(point)),
                );
            }
            for f in &v.checks {
                if let Some(outcome) = f.outcome {
                    a.test(
                        &f.id,
                        &f.section,
                        &format!("V{id} · {}", f.de),
                        &format!("V{id} · {}", f.it),
                        f.value.clone(),
                        outcome,
                    );
                }
            }
            if matches!(d.source, Source::Laboratory | Source::Special) || d.multizone == Some(true)
            {
                a.doc(
                    &format!("vmc-{id}-test"),
                    "B.2",
                    &format!("V{id} · Leistungsnachweis der Lüftung"),
                    &format!("V{id} · Prova delle prestazioni VMC"),
                );
            }
            if !group.dwelling && v.stage == Stage::Retained {
                a.doc(
                    &format!("vmc-{id}-report"),
                    "7.7.1",
                    &format!("V{id} · Energieeffizienzbericht"),
                    &format!("V{id} · Rapporto di efficienza energetica"),
                );
            }
        }
        group.rows.push(v);
    }
    if legal {
        group.coverage(&m.mechanical);
        for f in &group.checks {
            if let Some(outcome) = f.outcome {
                a.test(&f.id, &f.section, &f.de, &f.it, f.value.clone(), outcome);
            }
        }
    }
    a.report.mechanical = Some(group);
}
