use super::*;
fn test(id: u32, v: f64, q: f64) -> Measurement {
    Measurement {
        id,
        unit: format!("W{id}"),
        method: Method::Occupied,
        internal_m3: Some(v),
        flow_m3h: Some(q),
        ..Default::default()
    }
}
fn evaluate(
    cfg: &Audit,
    context: Parameters,
) -> Result<(BTreeMap<String, Outcome>, Option<Summary>)> {
    cfg.validate()?;
    let p = Project::new_room("D", 9., 4., 3.)?;
    let mut a = Assess {
        cfg,
        report: Review::default(),
        ref_id: "1327",
    };
    audit(&mut a, &p.cases[0], context);
    let mut states = BTreeMap::new();
    for q in a.report.checks {
        assert!(valid_id(&q.id) && source_url(&q.source).is_some());
        assert!(states.insert(q.id, q.outcome).is_none());
    }
    Ok((states, a.report.pressure))
}
#[test]
fn old_and_new_have_different_thresholds() -> Result<()> {
    use Outcome::*;
    let mut cfg = Audit::default();
    let mut first = test(1, 200., 560.);
    first.over = Some(0.1);
    let mut second = test(2, 100., 160.);
    second.attic = true;
    second.added = true;
    cfg.pressure = Survey {
        tests: vec![first, second],
        attic: Some(true),
        ..Default::default()
    };
    let params = Parameters {
        usage: 3,
        repair: true,
        units: Some(2.),
        entered: Some(2.2),
        effective: Some(2.2),
        ..Default::default()
    };
    let (state, s) = evaluate(&cfg, params)?;
    assert!((s.unwrap().mean.unwrap() - 2.2).abs() < 1e-8);
    assert_eq!(state["n50"], Met);
    assert_eq!(state["r-new-unit"], Failed);
    assert_eq!(state["bdt-u2"], Failed);
    for id in ["bdt-count", "bdt-attic", "n50-data", "n50-effective"] {
        assert_eq!(state[id], Met);
    }
    cfg.pressure.tests.remove(0);
    assert_eq!(evaluate(&cfg, params)?.0["bdt-count"], Failed);
    cfg.pressure.tests[0].method = Method::Special;
    let (state, s) = evaluate(&cfg, params)?;
    assert_eq!(state["bdt-u2-procedure"], Failed);
    assert_eq!(state["bdt-attic"], Failed);
    assert!(s.unwrap().mean.is_none());
    Ok(())
}
#[test]
fn no_positive_pressure_or_model_volume_substitution() -> Result<()> {
    use Outcome::*;
    let mut m = test(1, 100., 60.);
    m.flow_m3h = None;
    m.over = Some(0.5);
    assert_eq!(m.n50(), None);
    m.internal_m3 = None;
    m.under = Some(0.6);
    assert!(!m.evaluable());
    m.internal_m3 = Some(100.);
    let mut a = Audit::default();
    a.pressure.tests = vec![m];
    let params = Parameters {
        usage: 2,
        new: true,
        units: Some(1.),
        gold: true,
        ..Default::default()
    };
    assert_eq!(evaluate(&a, params)?.0["n50"], Met);
    a.pressure.tests[0].under = Some(0.7);
    assert_eq!(evaluate(&a, params)?.0["n50"], Exception);
    a.pressure.tests[0].under = Some(0.7001);
    assert_eq!(evaluate(&a, params)?.0["n50"], Failed);
    a.pressure.tests[0].flow_m3h = Some(60.);
    assert_eq!(evaluate(&a, params)?.0["bdt-u1-flow"], Failed);
    a.pressure.apply = true;
    assert!(a.validate().is_err());
    Ok(())
}
#[test]
fn joint_exception_and_duplicate_units() -> Result<()> {
    use Outcome::*;
    let mut a = Audit::default();
    let mut m = test(1, 100., 150.);
    m.method = Method::Envelope;
    assert!(!m.evaluable());
    m.first = Some(2.1);
    a.pressure = Survey {
        tests: vec![m.clone()],
        whole: true,
        ..Default::default()
    };
    let context = Parameters {
        usage: 3,
        new: true,
        units: Some(25.),
        ..Default::default()
    };
    let (r, s) = evaluate(&a, context)?;
    assert_eq!(r["bdt-building"], Missing);
    assert_eq!(s.unwrap().mean, None);
    a.pressure.interunit = true;
    a.pressure.approval = true;
    let (r, s) = evaluate(&a, context)?;
    assert_eq!(r["bdt-building"], Exception);
    assert_eq!(r["bdt-approval"], Document);
    assert_eq!(r["n50"], Review);
    assert_eq!(s.unwrap().mean, Some(1.5));
    a.pressure.whole = false;
    m.id = 2;
    a.pressure.tests.push(m);
    assert!(a.validate().is_err());
    let (r, _) = evaluate(
        &Audit::default(),
        Parameters {
            usage: 6,
            ..Default::default()
        },
    )?;
    assert_eq!(r["bdt-scope"], Exception);
    assert!(!r.contains_key("blower"));
    Ok(())
}
#[test]
fn voluntary_scope_and_rounding_at_boundary() -> Result<()> {
    use Outcome::*;
    let mut a = Audit::default();
    a.pressure.tests = vec![test(1, 100., 280.)];
    for (usage, new) in [(6, true), (2, false)] {
        let params = Parameters {
            usage,
            new,
            units: Some(1.),
            ..Default::default()
        };
        let (r, s) = evaluate(&a, params)?;
        assert_eq!(r["n50"], Review);
        assert_eq!(r["bdt-u1"], Review);
        assert!(!r.contains_key("blower") && !r.contains_key("bdt-count"));
        assert_eq!(s.unwrap().limit, None);
    }
    let mut m = test(1, 100., 150.4);
    m.under = Some(1.5);
    a.pressure.tests = vec![m];
    let (r, _) = evaluate(
        &a,
        Parameters {
            usage: 2,
            new: true,
            units: Some(1.),
            ..Default::default()
        },
    )?;
    assert_eq!(r["bdt-u1"], Review);
    assert_eq!(r["n50"], Review);
    Ok(())
}
