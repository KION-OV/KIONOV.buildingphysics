use super::*;
#[test]
fn profiles_are_distinct_and_never_guessed_for_mixed_use() {
    assert_eq!(suggested(1), Some(4));
    assert_eq!(suggested(6), Some(3));
    assert_eq!(suggested(4), None);
    assert_eq!(suggested(14), None);
    for l in [Lang::De, Lang::It] {
        assert_eq!(options(COOL, "L38", l).unwrap().len(), 5);
        assert_eq!(options(LIGHT, "M11", l).unwrap().len(), 3);
        assert!(options(COOL, "L7", l).is_none());
    }
}
fn sample() -> Balance {
    let mut b = Balance {
        lighting: Lighting {
            usage: 6,
            profile: 3,
            suggested: Some(3),
            control: 1,
            lamps: 2,
            area: Some(100.),
            manual: Some(0.),
            annual: Some(0.),
            carrier: Some(0.),
            leni: Some(48.),
            standard: [Some(4.); 12],
        },
        heating: false,
        cooling: 0,
        inputs: BTreeMap::new(),
        values: BTreeMap::new(),
        limits: BTreeMap::new(),
        missing: vec![],
        checks: vec![],
    };
    b.checks = checks::run(&b);
    b
}
#[test]
fn cooling_gap_uses_the_summer_sum_and_separates_the_two_climates() {
    let mut b = sample();
    b.cooling = 1;
    let at = |r| format!("{MONTHLY}!QH{r}");
    b.values.insert(at(161), Input::Number(125.88));
    b.values.insert(at(170), Input::Number(0.));
    assert!(b.cooling_gap().is_none());
    b.values.insert(at(180), Input::Number(20.));
    b.values.insert(at(188), Input::Number(20.));
    let comparison = b.cooling_gap().unwrap();
    assert!(comparison.comparison && comparison.label(Lang::De).contains("Vergleichsklima"));
    b.values.insert(at(162), Input::Number(42.579080704968476));
    b.values.insert(at(170), Input::Number(42.579080704968476));
    let gap = b.cooling_gap().unwrap();
    assert!(!gap.comparison);
    assert_eq!(gap.first_month, Some(4));
    assert_eq!(
        gap.label(Lang::De),
        "Ungedeckter Kühlbedarf · Mai · 42,58 kWh"
    );
    assert_eq!(
        gap.label(Lang::It),
        "Freddo non coperto · Maggio · 42,58 kWh"
    );
    b.values.insert(at(166), Input::Number(1.));
    b.values.insert(at(170), Input::Number(43.579080704968476));
    assert!(
        b.cooling_gap()
            .unwrap()
            .label(Lang::De)
            .contains("2 Monate")
    );
    b.cooling = 0;
    assert!(!b.unmet());
}

#[test]
fn zero_overrides_standard_raw_annual_value_and_does_not_replace_leni() {
    let mut b = sample();
    assert!(b.verified());
    assert_eq!(b.lighting.expected(), Some(4800.));
    assert_eq!(b.lighting.specific(), Some(0.));
    assert_eq!(b.lighting.delta(), Some(-4800.));
    assert_eq!(b.lighting.monthly(12), None);
    b.lighting.manual = None;
    b.checks = checks::run(&b);
    assert!(!b.verified());
    b.lighting.annual = Some(4800.);
    b.lighting.carrier = b.lighting.annual;
    b.lighting.standard[10] = None;
    b.checks = checks::run(&b);
    assert!(!b.verified());
}
#[test]
fn full_chiller_coverage_allows_an_idle_backup_but_not_an_invalid_generator() {
    let mut b = sample();
    b.cooling = 3;
    for (a, x) in [("J62", 0.32), ("J63", 0.56)] {
        b.inputs.insert(format!("{COOL}!{a}"), Input::Number(x));
    }
    for k in ['I', 'J'] {
        for (r, x) in [
            (69, 0.65),
            (70, 0.),
            (71, 364.),
            (72, 320.),
            (73, 0.),
            (75, 0.),
        ] {
            b.values.insert(format!("{COOL}!{k}{r}"), Input::Number(x));
        }
    }
    b.checks = checks::run(&b);
    assert!(b.verified());
    assert_eq!(b.electricity('I'), Some(320.));
    b.values.insert(format!("{COOL}!J73"), Input::Number(1.));
    b.checks = checks::run(&b);
    assert!(!b.verified());
    b.values.insert(format!("{COOL}!J70"), Input::Number(2.));
    b.values.insert(format!("{COOL}!J75"), Input::Number(0.5));
    b.checks = checks::run(&b);
    assert!(b.verified());
    b.inputs.insert(format!("{COOL}!J62"), Input::Number(32.));
    b.checks = checks::run(&b);
    assert!(!b.verified());
}

fn electric_month(power: f64, need: f64, hours: f64) -> Balance {
    let mut b = sample();
    b.cooling = 1;
    let limit = power * 2.6 * hours;
    let made = limit.min(need);
    for (a, v) in [("J42", power), ("L7", 1.), ("L38", 1.)] {
        b.inputs.insert(format!("{COOL}!{a}"), Input::Number(v));
    }
    for (a, v) in [
        ("OV162", need),
        ("OZ162", made),
        ("QH162", need - made),
        ("PA162", made / 2.6),
    ] {
        b.values.insert(format!("{MONTHLY}!{a}"), Input::Number(v));
    }
    for (a, v) in [("N162", hours), ("OX162", 2.6), ("OY162", limit)] {
        b.limits.insert(a.into(), v);
    }
    b
}

#[test]
fn cooling_limit_uses_the_workbook_hours_and_the_electrical_input() {
    let q = 242.25908070496848;
    for (input, delivered, remaining) in [
        (1.60, 199.68, q - 199.68),
        (1.94, 242.112, q - 242.112),
        (1.95, q, 0.),
    ] {
        let b = electric_month(input, q, 48.);
        let cap = b.capacity(false, 4).unwrap();
        assert_eq!(
            (cap.cell, cap.row, cap.hours, cap.factor),
            ("J42", 162, 48., 2.6)
        );
        assert_eq!(cap.power, input);
        assert!((cap.available - input * 48. * 2.6).abs() < 1e-8);
        assert!((cap.delivered - delivered).abs() < 1e-8);
        assert!((cap.missing - remaining).abs() < 1e-8);
        assert_eq!(cap.trial_kw, (remaining > 0.).then_some(1.95));
        assert!(b.capacity(true, 4).is_none());
        assert!(b.capacity(false, 3).is_none());
        assert!(b.capacity(false, 12).is_none());
        assert!(b.capacity(true, usize::MAX).is_none());
    }
}

#[test]
fn cooling_limit_requires_a_closed_balance_and_never_guesses_hours() {
    let limit = |mut b: Balance, addr: &str, value: f64| {
        b.limits.insert(addr.into(), value);
        b.capacity(false, 4)
    };
    let b = electric_month(1.6, 250., 48.);
    for (addr, value) in [
        ("N162", 47.),
        ("OX162", 2.8),
        ("OY162", 255.),
        ("N162", f64::NAN),
        ("OY162", -1.),
    ] {
        assert!(limit(b.clone(), addr, value).is_none());
    }
    let mut broken = b.clone();
    broken
        .values
        .insert(format!("{MONTHLY}!QH162"), Input::Number(0.));
    assert!(broken.capacity(false, 4).is_none());
    let mut missing = b.clone();
    missing.limits.clear();
    assert!(missing.capacity(false, 4).is_none());
    let legacy = serde_json::to_value(&missing).unwrap();
    assert!(legacy.get("limits").is_none());
    let back: Balance = serde_json::from_value(legacy).unwrap();
    assert!(back.capacity(false, 4).is_none());
    let zero = electric_month(1.60, 210., 0.);
    assert_eq!(zero.capacity(false, 4).unwrap().trial_kw, None);
    let tiny = electric_month(1.6, 199.682, 48.);
    let cap = tiny.capacity(false, 4).unwrap();
    assert_eq!(cap.residual(Lang::De), "< 0,01");
    assert_eq!(
        cap.monthly_totals(Lang::It),
        "Fabbisogno 199,68 kWh · scoperti < 0,01 kWh"
    );
    let exact = electric_month(1.60, 1.90 * 2.6 * 48., 48.);
    assert_eq!(exact.capacity(false, 4).unwrap().trial_kw, Some(1.90));
}

#[test]
fn cooling_limit_keeps_the_two_climates_and_the_main_generators_separate() {
    for (mode, input, factor, bound, made, backup) in [
        (1, "J42", "OX", "OY", "OZ", None),
        (2, "J51", "PB", "PC", "PD", None),
        (3, "J61", "PF", "PG", "PH", Some("PN")),
        (4, "J80", "PQ", "PR", "PW", Some("QA")),
        (5, "J95", "QD", "QE", "QF", None),
    ] {
        let mut b = sample();
        b.cooling = mode;
        b.inputs
            .insert(format!("{COOL}!{input}"), Input::Number(2.));
        for (row, hours) in [(166, 100.), (184, 70.)] {
            let cap = hours * 2. * 0.8;
            let primary = if mode >= 3 { cap * 0.9 } else { cap };
            let rest = if backup.is_some() { 12. } else { 0. };
            for (col, value) in [("N", hours), (factor, 0.8), (bound, cap)] {
                b.limits.insert(format!("{col}{row}"), value);
            }
            for (col, value) in [
                ("OV", 200.),
                (made, primary),
                ("QH", 200. - primary - rest),
                ("PA", primary / 0.8),
                ("PE", primary / 0.8),
            ] {
                b.values
                    .insert(format!("{MONTHLY}!{col}{row}"), Input::Number(value));
            }
            if let Some(col) = backup {
                b.values
                    .insert(format!("{MONTHLY}!{col}{row}"), Input::Number(rest));
            }
        }
        let here = b.capacity(false, 8).unwrap();
        let other = b.capacity(true, 8).unwrap();
        assert_eq!((here.row, here.hours, here.available), (166, 100., 160.));
        assert_eq!((other.row, other.hours, other.available), (184, 70., 112.));
        assert_eq!(here.cell, input);
        assert_eq!(here.factor_column, factor);
        assert_eq!(other.limit_column, bound);
        assert_eq!(here.trial_kw, (mode == 1).then_some(2.5));
        assert_eq!(other.trial_kw, (mode == 1).then_some(3.58));
        assert!(b.capacity(true, 7).is_none());
    }
}
