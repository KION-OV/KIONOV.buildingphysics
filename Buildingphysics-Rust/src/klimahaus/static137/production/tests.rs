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
