use super::*;

pub(in crate::klimahaus::static137) fn read(
    t: &Template,
    calc: &mut Calculation<'_>,
    fer: Option<&Summary>,
) -> Balance {
    let mut inputs = BTreeMap::new();
    let mut values = BTreeMap::new();
    let mut missing = Vec::new();
    for (sheet, addrs) in [
        (OBJECT, "I6 F10 F12 F13"),
        (SOLAR, "L6"),
        (LIGHT, "M7 M8 M11 I12"),
        (HEAT, "L86 L87 J88 J89 J90"),
        (
            COOL,
            "L7 L38 L41 J42 L49 L50 J51 J58 L59 L60 J61 J62 J63 L64 L65 L66 J67 H70 J78 L79 J80 L81 L82 L83 J84 J93 L94 J95 J96",
        ),
    ] {
        for addr in addrs.split_whitespace() {
            if let Some(v) = t
                .book
                .key(sheet, addr)
                .ok()
                .and_then(|k| Input::from_value(calc.value(k)).ok())
            {
                inputs.insert(format!("{sheet}!{addr}"), v);
            }
        }
    }
    let field = |sh: &str, addr: &str| inputs.get(&format!("{sh}!{addr}")).and_then(Input::number);
    let index = |sh: &str, addr: &str| {
        field(sh, addr)
            .filter(|x| x.fract() == 0. && (1.0..=255.).contains(x))
            .unwrap_or_default() as u8
    };
    let (usage, profile) = (index(OBJECT, "I6"), index(LIGHT, "M7"));
    let heating = matches!(
        inputs.get(&format!("{HEAT}!L86")),
        Some(Input::Flag(true) | Input::Number(1.))
    );
    let cooling = if index(COOL, "L7") == 6 {
        0
    } else {
        index(COOL, "L38")
    };
    let mut value = |sh: &str, addr: &str| -> Option<f64> {
        let id = format!("{sh}!{addr}");
        let v = t.book.key(sh, addr).ok().and_then(|k| {
            let v = Input::from_value(calc.value(k)).ok()?;
            let n = v.number().filter(|v| v.is_finite());
            if t.book.is_formula(k) {
                values.insert(id.clone(), v);
            }
            n
        });
        if v.is_none() {
            missing.push(id);
        }
        v
    };
    let column = if matches!(profile, 1 | 2) { "AQ" } else { "AG" };
    let lighting = Lighting {
        usage,
        profile,
        suggested: suggested(usage),
        control: index(LIGHT, "M8"),
        lamps: index(LIGHT, "M11"),
        area: field(OBJECT, "F10").filter(|x| *x > 0.),
        manual: field(LIGHT, "I12"),
        annual: value(LIGHT, "J12"),
        leni: value(LIGHT, "N13"),
        standard: std::array::from_fn(|m| value(LIGHT, &format!("{column}{}", m + 3))),
        carrier: fer
            .and_then(|s| s.site.as_ref())
            .and_then(|s| s.flow(Service::Lighting))
            .map(|f| f.electricity),
    };
    value(LIGHT, &format!("{column}15"));
    if lighting.residential() {
        for i in 3..=15 {
            value(LIGHT, &format!("AP{i}"));
        }
    }
    if heating {
        value(HEAT, "J91");
        for i in 93..=97 {
            for c in ['I', 'J'] {
                value(HEAT, &format!("{c}{i}"));
            }
        }
        for a in [
            "C2", "C3", "C4", "C5", "C6", "C7", "C9", "C10", "K9", "K10", "E63", "F63", "J63",
            "M63", "N63", "Q63", "C64", "E64", "K64", "M64",
        ] {
            value(CHP, a);
        }
        for i in CURVE {
            for c in 'C'..='Q' {
                value(CHP, &format!("{c}{i}"));
            }
        }
    }
    let rows = match cooling {
        1 => 44..47,
        2 => 53..56,
        3 => 69..76,
        4 => 86..91,
        5 => 98..100,
        _ => 0..0,
    };
    for i in rows {
        for c in ['I', 'J'] {
            value(COOL, &format!("{c}{i}"));
        }
    }
    let solar = matches!(
        inputs.get(&format!("{SOLAR}!L6")),
        Some(Input::Flag(true) | Input::Number(1.))
    );
    for start in [158, 176] {
        for row in start..=start + 12 {
            value(MONTHLY, &format!("QS{row}"));
            if solar {
                for col in ["CS", "CT", "CU", "CV", "CW"] {
                    value(MONTHLY, &format!("{col}{row}"));
                }
            }
            if cooling != 0 {
                for col in ["OV", "QH"]
                    .into_iter()
                    .chain(months::columns(cooling).iter().map(|(col, _)| *col))
                {
                    value(MONTHLY, &format!("{col}{row}"));
                }
            }
        }
    }
    let mut b = Balance {
        lighting,
        heating,
        cooling,
        inputs,
        values,
        limits: capacity::read(t, calc, cooling),
        missing,
        checks: vec![],
    };
    b.checks = checks::run(&b);
    b
}
