use super::*;
fn assess(m: &Audit, usage: usize, kind: usize, public: bool) -> Summary {
    let mut a = Assess {
        cfg: m,
        report: Review::default(),
        ref_id: "62025",
    };
    let mut s = Summary::default();
    rules::assess(&mut a, &mut s, usage, kind, public, m.supply.replacement);
    s
}
fn status(s: &Summary, code: &str) -> Option<Outcome> {
    s.checks
        .iter()
        .find(|f| f.id == format!("automation-{code}"))
        .and_then(|f| f.outcome)
}
#[test]
fn deadlines_are_inclusive_but_power_thresholds_are_strict() {
    let mut m = Audit::default();
    m.legal.application = "2026-03-29".into();
    m.automation.bacs = Some(true);
    m.automation.lighting = Some(false);
    m.automation.climate = Some(true);
    for (kw, d, due, required) in [
        (290.001, "2027-12-30", Some("2027-12-31"), false),
        (290.001, "2027-12-31", Some("2027-12-31"), true),
        (290.0, "2027-12-31", Some("2029-12-31"), false),
        (70.001, "2029-12-30", Some("2029-12-31"), false),
        (70.001, "2029-12-31", Some("2029-12-31"), true),
        (70.0, "2030-01-01", None, false),
    ] {
        m.measures.insert("hvac_kw".into(), kw);
        m.automation.as_of = d.into();
        let s = assess(&m, 1, 1, false);
        assert_eq!(s.deadline.as_deref(), due);
        assert_eq!(status(&s, "system"), required.then_some(Outcome::Met));
        assert_eq!(status(&s, "lighting"), required.then_some(Outcome::Failed));
        assert_eq!(status(&s, "climate"), due.map(|_| Outcome::Met));
    }
}
#[test]
fn on_and_after_may_29_are_different() {
    let mut m = Audit::default();
    m.automation.monitoring = Some(true);
    for (date, b, e) in [
        ("2026-05-28", false, false),
        ("2026-05-29", true, false),
        ("2026-05-30", true, true),
    ] {
        m.legal.application = date.into();
        for kind in [3, 8] {
            let s = assess(&m, 3, kind, false);
            assert_eq!(status(&s, "thermal"), b.then_some(Outcome::Met));
            assert_eq!(status(&s, "response"), b.then_some(Outcome::Missing));
            assert_eq!(
                status(&assess(&m, 1, kind, false), "quality"),
                e.then_some(Outcome::Missing)
            );
        }
    }
    m.automation.extension_percent = Some(25.);
    assert_eq!(assess(&m, 3, 2, false).major, Some(false));
    m.automation.extension_percent = Some(25.0001);
    assert_eq!(
        status(&assess(&m, 3, 2, false), "thermal"),
        Some(Outcome::Met)
    );
    assert_eq!(
        status(&assess(&m, 4, 2, false), "usage"),
        Some(Outcome::Missing)
    );
}
#[test]
fn replacement_and_exception_are_not_implied_by_classes() {
    let mut m = Audit::default();
    m.legal.application = "2028-01-01".into();
    m.supply.replacement = Some(false);
    m.automation.cooler_replaced = Some(true);
    m.automation.room_control = Some(false);
    m.automation.negative_report = true;
    let s = assess(&m, 2, 5, false);
    assert_eq!(status(&s, "room"), Some(Outcome::Failed));
    assert_eq!(status(&s, "exception"), Some(Outcome::Exception));
    assert_eq!(
        status(&assess(&m, 1, 1, true), "quality"),
        Some(Outcome::Missing)
    );
    assert_eq!(status(&assess(&m, 1, 1, false), "quality"), None);
    m.legal.application = "2030-01-01".into();
    assert_eq!(
        status(&assess(&m, 1, 1, false), "quality"),
        Some(Outcome::Missing)
    );
    m.automation.special_use = Some(true);
    assert_eq!(status(&assess(&m, 15, 1, false), "quality"), None);
    m.automation.as_of = "2029-02-29".into();
    assert!(m.validate().is_err());
}
#[test]
fn new_fields_leave_old_study_stamps_stable() {
    assert!(
        serde_json::to_value(Audit::default())
            .unwrap()
            .get("automation")
            .is_none()
    );
}
