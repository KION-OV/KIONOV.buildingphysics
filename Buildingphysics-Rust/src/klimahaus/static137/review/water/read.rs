use super::*;

/// Snapshot only addressable inputs and requested outputs of this sheet.
/// No values from the workbook formula cache are used.
pub(super) fn balance(
    t: &Template,
    calc: &mut Calculation<'_>,
    cfg: &Audit,
    residence: bool,
) -> Balance {
    let survey = &cfg.water;
    let mut b = Balance {
        dwelling: residence,
        confirmed: cfg.has("water_verified"),
        ..Default::default()
    };
    let mut collect = |addr: &str| {
        let Ok(k) = t.book.key(SHEET, addr) else {
            return;
        };
        match Input::from_value(calc.value(k)) {
            Ok(Input::Blank) => {}
            Ok(Input::Text(v)) if v.trim().is_empty() => {}
            Ok(v) => {
                let dst = if t.book.is_formula(k) {
                    &mut b.values
                } else {
                    &mut b.inputs
                };
                dst.insert(addr.to_owned(), v);
            }
            Err(e) => {
                b.errors.insert(addr.to_owned(), e.to_string());
            }
        }
    };
    for addr in ["I6", "I7", "I8", "N38", "G39", "P39", "B83", "G83"] {
        collect(addr);
    }
    for (rows, columns) in [
        (14..=32, "BGHIJ"),
        (39..=48, "I"),
        (42..=47, "PQ"),
        (52..=61, "BCDEFGHIJ"),
        (52..=56, "T"),
        (62..=62, "IJ"),
        (64..=68, "I"),
        (71..=76, "IJ"),
        (79..=80, "IJ"),
    ] {
        for row in rows {
            for col in columns.chars() {
                collect(&format!("{col}{row}"));
            }
        }
    }
    let choice = |calc: &mut Calculation<'_>, b: &Balance, addr: &str| -> u8 {
        let Some(value) = b.value(addr) else { return 0 };
        t.book
            .key(SHEET, addr)
            .ok()
            .and_then(|k| calc.options(k).ok())
            .and_then(|list| {
                list.iter()
                    .position(|v| v.to_string().trim() == value.display().trim())
            })
            .and_then(|i| u8::try_from(i + 1).ok())
            .unwrap_or_default()
    };
    b.use_kind = choice(calc, &b, "G39");
    for row in 14..=32 {
        let (key, drain, size) = (format!("B{row}"), format!("G{row}"), format!("I{row}"));
        let area = b.n(&size);
        if area.unwrap_or(0.) == 0.
            && (row <= 15 || (b.value(&key).is_none() && b.value(&drain).is_none()))
            && !b.value(&size).is_some_and(|v| v.number().is_none())
        {
            continue;
        }
        let kind = match row {
            14 => 14,
            15 => 13,
            _ => choice(calc, &b, &key),
        };
        let route = if row >= 16 {
            choice(calc, &b, &drain)
        } else {
            0
        };
        let depth_cm = survey.vegetation_cm.get(&row).copied();
        let factor = b.n(&format!("H{row}"));
        let sealed = b.n(&format!("J{row}"));
        let mut state = if area.is_none() || kind == 0 || row >= 16 && !(1..=6).contains(&route) {
            Outcome::Missing
        } else if area.is_some_and(|a| a <= 0.) || coefficient(kind).is_none() {
            Outcome::Failed
        } else {
            Outcome::Met
        };
        if let Some(expected) = coefficient(kind) {
            b.check(&format!("H{row}"), expected);
            if let Some(area) = area {
                b.check(&format!("J{row}"), expected * area);
            }
            if !factor.is_some_and(|f| close(f, expected)) {
                state = Outcome::Review;
            }
        }
        if (8..=12).contains(&kind) && state == Outcome::Met {
            state = match depth_cm {
                None => Outcome::Missing,
                Some(cm) => match green_roof(cm) {
                    Some(n) => passed(n == kind),
                    None => Outcome::Review,
                },
            };
        }
        b.surfaces.push(Surface {
            row,
            kind,
            route,
            area,
            factor,
            sealed,
            depth_cm,
            state,
        });
    }
    for row in 52..=61 {
        let (key, n, cls, e, f) = (
            format!("B{row}"),
            format!("C{row}"),
            format!("D{row}"),
            format!("E{row}"),
            format!("F{row}"),
        );
        let count = b.n(&n);
        if b.value(&key).is_none()
            && b.value(&n).is_none()
            && b.value(&e).is_none()
            && b.value(&f).is_none()
        {
            continue;
        }
        let kind = choice(calc, &b, &key);
        let class = choice(calc, &b, &cls);
        let flag = |i| match i {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        };
        let grey = flag(choice(calc, &b, &e));
        let local = flag(choice(calc, &b, &f));
        let rate = b.n(&format!("G{row}"));
        let limit = rates(kind, class).map(|p| p.0);
        let annual = b.n(&format!("I{row}"));
        let standard = b.n(&format!("J{row}"));
        if let Some(v) = limit {
            b.check(&format!("G{row}"), v);
        }
        let state = if count.is_none() || limit.is_none() || grey.is_none() || local.is_none() {
            Outcome::Missing
        } else if count.is_some_and(|q| q <= 0. || q.fract() != 0.) {
            Outcome::Failed
        } else if !rate.zip(limit).is_some_and(|(x, y)| close(x, y))
            || annual.is_none()
            || standard.is_none()
        {
            Outcome::Review
        } else {
            Outcome::Met
        };
        let declaration = survey.fixtures.get(&row).cloned();
        let product = product(kind, limit, declaration.as_ref());
        b.fixtures.push(Fixture {
            row,
            kind,
            class,
            count,
            rate,
            limit,
            grey,
            local,
            annual,
            standard,
            declaration,
            state,
            product,
        });
    }
    b.unused = survey
        .fixtures
        .iter()
        .filter_map(|(&k, d)| {
            (!b.fixtures.iter().any(|q| q.row == k && q.kind == d.kind)).then_some(k)
        })
        .chain(
            survey
                .vegetation_cm
                .keys()
                .filter(|&&k| {
                    !b.surfaces
                        .iter()
                        .any(|q| q.row == k && (8..=12).contains(&q.kind))
                })
                .copied(),
        )
        .collect();
    reconcile(&mut b);
    b
}

fn reconcile(b: &mut Balance) {
    // Compare fresh totals with independently grouped areas, flows and counts.
    let net = |s: &Surface| coefficient(s.kind).zip(s.area).map(|(f, a)| f * a);
    if !b.surfaces.is_empty() {
        let area: Option<f64> = b.surfaces.iter().map(|s| s.area).sum();
        let sealed: Option<f64> = b.surfaces.iter().map(net).sum();
        if let Some((a, s)) = area.zip(sealed) {
            b.check("I6", a);
            b.check("I7", s);
            if a > 0. {
                b.check("I8", s / a);
            }
            for route in 1..=6 {
                let row = 41 + route;
                let subtotal: f64 = b
                    .surfaces
                    .iter()
                    .filter(|q| q.route == route)
                    .filter_map(net)
                    .sum();
                b.check(&format!("P{row}"), subtotal);
                if let Some(mm) = b.n("I45") {
                    b.check(&format!("Q{row}"), subtotal * mm / 1000.);
                }
            }
        }
    }
    if !b.fixtures.is_empty() {
        for kind in 1..=5 {
            let count = b
                .fixtures
                .iter()
                .filter(|q| q.kind == kind)
                .filter_map(|q| q.count)
                .sum();
            b.check(&format!("T{}", 51 + kind), count);
        }
        if let Some(total) = b.fixtures.iter().map(|q| q.annual).sum::<Option<f64>>() {
            b.check("I62", total);
        }
        if let Some(total) = b.fixtures.iter().map(|q| q.standard).sum::<Option<f64>>() {
            b.check("J62", total);
        }
        for col in ['I', 'J'] {
            let sum = (71..=76)
                .map(|r| b.n(&format!("{col}{r}")))
                .sum::<Option<f64>>();
            if let Some(sum) = sum {
                b.check(&format!("{col}79"), sum);
                if let Some(days) = b.n("P39").filter(|d| *d > 0.) {
                    b.check(&format!("{col}80"), sum * 1000. / days);
                }
            }
        }
    }
    b.improvement_pct = b
        .n("I79")
        .zip(b.n("J79"))
        .filter(|(i, j)| *i >= 0. && *j > 0.)
        .map(|(i, j)| 100. * (1. - i / j))
        .filter(|n| n.is_finite());
    b.displayed_pct = b.n("B83").map(|v| 100. * v).filter(|n| n.is_finite());
}
