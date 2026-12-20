use super::*;
fn get(t: &Template, p: &Plan, sheet: &str, addr: &str) -> Option<f64> {
    if let Some(v) = p.fields.get(&format!("{sheet}!{addr}")) {
        return v.number();
    }
    t.book
        .key(sheet, addr)
        .ok()
        .filter(|k| !t.book.is_formula(*k))
        .and_then(|k| t.book.stored(k).number())
}
fn put(t: &Template, p: &mut Plan, cell: String, v: impl Into<Input>) -> Result<()> {
    let id = format!("{AIR}!{cell}");
    let v = v.into();
    t.input(&id)?;
    v.check()?;
    p.add(AIR, &cell, v, "mechanical");
    Ok(())
}
pub(in super::super::super) fn apply(
    t: &Template,
    out: &mut Plan,
    s: &Settings,
    c: &Case,
) -> Result<()> {
    s.audit.mechanical.validate()?;
    let usage = get(t, out, OBJECT, "I6").unwrap_or_default() as usize;
    for (&id, q) in &s.audit.mechanical.devices {
        let i = id as usize - 1;
        let base = services::VENT_ROWS[i];
        let hp = services::thermo(i);
        let g = |n: u32| format!("G{}", base + n);
        let e = |n: u32| format!("E{}", base + n);
        let kind = q.kind();
        if let Some(total) = q.gross_flow.filter(|_| kind != Kind::Unknown) {
            put(t, out, g(1), total * kind.factor())?;
        }
        if let Some(volume) = q.volume(c) {
            put(t, out, g(if hp { 11 } else { 6 }), volume)?;
        }
        if q.hours != Hours::Manual && (q.hours != Hours::Sensors || q.sensors == Some(true)) {
            if let Some(v) = q.expected(usage) {
                put(t, out, g(if hp { 12 } else { 7 }), v)?;
            }
        }
        if let Some(pt) = q.selected() {
            put(t, out, format!("E{}", base - 1), pt.title.clone())?;
            if let Some(v) = pt.recovery {
                put(t, out, g(if hp { 4 } else { 2 }), v)?;
                if q.summer {
                    put(t, out, g(if hp { 5 } else { 3 }), v)?;
                }
            } else if hp {
                // No sensible HR entry in the public table. A previous 70 %
                // example value cannot stand in for the missing measurement.
                put(t, out, g(4), Input::Blank)?;
                if q.summer {
                    put(t, out, g(5), Input::Blank)?;
                }
            }
            put(t, out, g(if hp { 10 } else { 5 }), pt.specific)?;
            if hp {
                if let Some(n) = pt.recirculation {
                    put(t, out, g(3), n)?;
                }
                if let Some(values) = pt.heat {
                    for (n, [out_kw, in_kw]) in values.into_iter().enumerate() {
                        put(t, out, e(7 + n as u32), out_kw)?;
                        put(t, out, g(7 + n as u32), in_kw)?;
                    }
                }
            } else {
                let latent = pt
                    .latent
                    .or_else(|| (q.enthalpy == Some(false)).then_some(0.));
                put(t, out, g(4), latent.map_or(Input::Blank, Input::Number))?;
            }
        } else if q.source == Source::DefaultValues {
            if let Some((sensible, latent)) = kind.fallback() {
                if !hp || q.exchanger.is_some() {
                    let ratio = if hp && q.exchanger == Some(false) {
                        0.
                    } else {
                        sensible
                    };
                    put(t, out, g(if hp { 4 } else { 2 }), ratio)?;
                    if q.summer {
                        put(t, out, g(if hp { 5 } else { 3 }), ratio)?;
                    }
                }
                if !hp {
                    if let Some(active) = q.enthalpy {
                        put(t, out, g(4), if active { latent } else { 0. })?;
                    }
                }
                put(t, out, g(if hp { 10 } else { 5 }), 0.40)?;
            }
            // Only raw heat outputs are subject to B.2. Never reduce fan
            // input, compressor input, or a previous calculation result.
            if hp {
                for n in 7..=9 {
                    if let Some(raw) = get(t, out, AIR, &e(n)) {
                        ensure!(raw >= 0., "VMC · {}", e(n));
                        put(t, out, e(n), raw * 0.9)?;
                    }
                }
            }
        }
    }
    for (i, &base) in services::VENT_ROWS.iter().enumerate() {
        let hp = services::thermo(i);
        let check = |col: char, n: u32, limit: f64, count: bool| -> Result<()> {
            let cell = format!("{col}{}", base + n);
            numeric(&out.fields, AIR, &cell)?;
            if let Some(v) = out
                .fields
                .get(&format!("{AIR}!{cell}"))
                .and_then(Input::number)
            {
                ensure!(
                    (0.0..=limit).contains(&v) && (!count || v.fract() == 0.),
                    "{AIR}!{cell}"
                );
            }
            Ok(())
        };
        check('D', 0, 1e6, true)?;
        check('I', 0, if hp { 2. } else { 3. }, true)?;
        if hp {
            check('I', 6, 2., true)?;
            for n in 7..=9 {
                check('E', n, 1e9, false)?;
            }
        }
        for n in 1..=if hp { 12 } else { 7 } {
            if hp && n == 6 {
                continue;
            }
            let limit = match (hp, n) {
                (true, 4 | 5) | (false, 2..=4) => 100.,
                (true, 12) | (false, 7) => 24.,
                _ => 1e9,
            };
            check('G', n, limit, false)?;
        }
    }
    Ok(())
}
