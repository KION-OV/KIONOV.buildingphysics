use super::*;
fn value(t: &Template, p: &Plan, sheet: &str, cell: &str) -> Value {
    p.fields
        .get(&format!("{sheet}!{cell}"))
        .map(Input::value)
        .or_else(|| {
            t.book
                .key(sheet, cell)
                .ok()
                .filter(|k| !t.book.is_formula(*k))
                .map(|k| t.book.stored(k))
        })
        .unwrap_or_default()
}
fn flag(v: Value) -> Option<bool> {
    match v {
        Value::Bool(v) => Some(v),
        Value::Number(1.) => Some(true),
        Value::Number(0.) => Some(false),
        Value::Text(v) => match v.trim().to_ascii_lowercase().as_str() {
            "si" | "sì" | "ja" => Some(true),
            "no" | "nein" => Some(false),
            _ => None,
        },
        _ => None,
    }
}
fn enabled(t: &Template, p: &Plan, sheet: &str, base: u32) -> bool {
    (sheet != DHW || value(t, p, DHW, "L24").number() == Some(2.))
        && flag(value(t, p, sheet, &format!("L{base}"))) == Some(true)
}
pub(super) fn factor(source: Source) -> f64 {
    if source == Source::Raw { 0.70 } else { 1. }
}
// Run after the project fields have been overlaid. The calculation plan
// is rebuilt from the raw settings on every edit and is never the input
// for a second deduction.
pub(in super::super::super) fn feed(t: &Template, out: &mut Plan, s: &Settings) -> Result<()> {
    for (id, sheet, base, start) in [(MAIN, HEAT, 114, 121), (WATER, DHW, 37, 43)] {
        let Some(q) = s.audit.generators.units.get(id) else {
            continue;
        };
        if q.source != Source::Raw || !enabled(t, out, sheet, base) {
            continue;
        }
        for n in start..start + 4 {
            let cell = format!("J{n}");
            if let Some(point) = value(t, out, sheet, &cell).number() {
                ensure!(point > 0., "{id} · {cell} · COP/GUE > 0");
                out.add(sheet, &cell, point * factor(q.source), "generator");
            }
        }
    }
    Ok(())
}
pub(super) fn entries(t: &Template, p: &Plan, s: &Settings, new: bool) -> Vec<Reading> {
    let survey = &s.audit.generators;
    let mut list = Vec::new();
    for (id, sheet, r) in SLOTS {
        if !enabled(t, p, sheet, r) {
            continue;
        }
        let q = survey.units.get(id).cloned().unwrap_or_default();
        let data = |col: char, i: u32| value(t, p, sheet, &format!("{col}{}", r + i));
        let n = |col: char, i: u32| data(col, i).number();
        let j = |i: u32| n('J', i);
        let option = |i: u32| n('L', i).unwrap_or_default() as usize;
        let mut d = Reading {
            id: id.to_owned(),
            slot: format!("{sheet}!L{r}"),
            stage: if new { Stage::Installed } else { q.stage },
            ..Default::default()
        };
        match id {
            MAIN | WATER => {
                let dedicated = id == WATER;
                d.kind = match option(1) {
                    1 => Kind::Electric,
                    2 => Kind::Absorption,
                    _ => Kind::Unknown,
                };
                d.medium = match option(2) {
                    1 => Medium::Air,
                    2 => Medium::Brine,
                    3 => Medium::Water,
                    _ => Medium::Unknown,
                };
                d.sink = if dedicated { Sink::Water } else { q.sink };
                d.dhw = if dedicated {
                    Some(true)
                } else {
                    j(5).map(|h| h > 0.).or(q.use_water)
                };
                d.rated = q.rated;
                d.supply = if dedicated { j(11) } else { j(12) };
                let first = if dedicated { 6 } else { 7 };
                for k in 0..4 {
                    let addr = format!("{sheet}!J{}", r + first + k);
                    let effective = j(first + k);
                    let input = if q.source == Source::Raw {
                        s.fields
                            .get(&addr)
                            .and_then(Input::number)
                            .or_else(|| effective.map(|v| v / factor(q.source)))
                    } else {
                        effective
                    };
                    d.points.push(Point {
                        address: addr,
                        source: n('H', first + 2 * (k / 2)),
                        delivery: n('I', first + k % 2),
                        input,
                        effective,
                    });
                }
            }
            "K1" | "K2" | "K-W" => {
                let water = sheet == DHW;
                d.kind = match option(1) {
                    4 if matches!(option(2), 3 | 5) => Kind::GasCondensing,
                    4 => Kind::Condensing,
                    5..=7 => Kind::Biomass,
                    1..=3 if q.low_temp == Some(true) => Kind::Low,
                    1..=3 => Kind::Standard,
                    _ => Kind::Unknown,
                };
                d.rated = j(if water { 4 } else { 5 });
                d.supply = j(if water { 7 } else { 9 });
                d.back = j(if water { 8 } else { 10 });
                d.dhw = if water {
                    Some(true)
                } else {
                    j(4).map(|v| v > 0.).or(q.use_water)
                };
                d.mono = flag(data('J', if water { 9 } else { 13 }));
                d.shutter = flag(data('J', if water { 10 } else { 14 }));
            }
            "FW" => {
                d.kind = Kind::District;
                d.rated = j(2);
            }
            "EL" => {
                d.kind = Kind::Resistance;
                d.rated = j(1);
            }
            "EL-W" => {
                d.kind = Kind::WaterHeater;
                d.rated = j(2);
            }
            _ => unreachable!(),
        }
        list.push(d);
    }
    for (id, q) in &survey.units {
        if extra(id) {
            list.push(Reading {
                id: id.clone(),
                kind: q.kind,
                stage: if new { Stage::Installed } else { q.stage },
                rated: q.rated,
                medium: q.medium,
                sink: q.sink,
                dhw: q.use_water,
                shutter: q.shutter,
                ..Default::default()
            });
        }
    }
    let count = list
        .iter()
        .filter(|v| !matches!(v.id.as_str(), WATER | "K-W" | "EL-W") && v.kind != Kind::WaterHeater)
        .count();
    for v in &mut list {
        if v.kind == Kind::Resistance {
            v.only = Some(count == 1);
        }
    }
    list
}
