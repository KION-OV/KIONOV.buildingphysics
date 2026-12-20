use super::*;
#[test]
fn classification_includes_the_entire_enclosure_and_subsystems() {
    let mut p = Renovation {
        envelope_m2: Some(400.),
        treated_m2: Some(100.),
        generation: Some(true),
        distribution: Some(false),
        emission: Some(false),
        separate: Some(false),
        whole: Some(true),
    };
    assert_eq!(p.plant(), Some(false));
    assert_eq!(p.proposed(), Some(Intervention::Other));
    p.treated_m2 = Some(100.001);
    assert_eq!(p.proposed(), Some(Intervention::Second));
    p.emission = Some(true);
    p.treated_m2 = Some(200.);
    assert_eq!(p.proposed(), Some(Intervention::Second));
    p.treated_m2 = Some(200.01);
    assert_eq!(p.proposed(), Some(Intervention::First));
    p.whole = Some(false);
    assert_eq!(p.proposed(), Some(Intervention::Second));
    p.whole = None;
    assert_eq!(p.proposed(), None);
    p.treated_m2 = Some(0.);
    p.generation = None;
    p.separate = Some(true);
    assert_eq!(p.proposed(), Some(Intervention::Plant));
    p.separate = None;
    assert_eq!(p.proposed(), None);
}
#[test]
fn no_credit_for_missing_or_duplicate_evidence() {
    let mut q = Survey::default();
    q.confirmed = true;
    assert!(q.validate().is_err());
    q.method = Method::Model;
    q.auxiliary.insert(Service::Water, 45.);
    q.auxiliary.insert(Service::Cooling, 55.);
    assert!(q.validate().is_ok());
    q.auxiliary.insert(Service::Heating, 0.01);
    assert!(q.validate().is_err());
    q.auxiliary.clear();
    q.declared.insert(
        Service::Water,
        Energy {
            nonrenewable: 5.,
            renewable: 1.,
        },
    );
    assert!(q.validate().is_err());
    q.method = Method::Report;
    assert!(q.validate().is_ok());
    q.exclude.insert(Service::Water, 1.1);
    assert!(q.validate().is_err());
    q.exclude.clear();
    q.declared.insert(Service::Lighting, Energy::default());
    assert!(q.validate().is_err());
    assert_eq!(Energy::default().percent(), None);
}
pub(super) fn summary() -> Summary {
    Summary {
        site: None,
        comparison: None,
        values: BTreeMap::new(),
        missing: vec![],
        water: None,
        quotas: vec![],
        program_plant: None,
        public: true,
        tyrol: true,
        intervention: Intervention::New,
        suggestion: None,
        electrical: None,
        issues: Vec::new(),
    }
}
pub(super) fn report() -> Audit {
    let mut a = Audit::default();
    a.legal.intervention = Intervention::New;
    a.legal.application = "2026-12-10".into();
    a.facts.insert("fer_current".into());
    let q = &mut a.renewables;
    q.method = Method::Report;
    q.confirmed = true;
    q.joule = Some(false);
    q.reference = "DEMO".into();
    for (&s, (n, r)) in THERMAL.iter().zip([(300., 700.), (50., 50.), (35., 65.)]) {
        q.declared.insert(
            s,
            Energy {
                nonrenewable: n,
                renewable: r,
            },
        );
    }
    a
}
fn checked(a: &Audit, b: Basis) -> Requirement {
    let mut r = summary();
    rules::evaluate(&mut r, a, Some(1));
    r.quota(b).unwrap().requirement.clone().unwrap()
}
#[test]
fn thresholds_on_unrounded_amounts_and_correct_denominators() {
    let mut a = report();
    let w = checked(&a, Basis::Water);
    assert_eq!(w.value, Some(65.));
    assert_eq!(w.state, Outcome::Met);
    let joint = checked(&a, Basis::Thermal);
    assert_eq!(joint.value, Some(100. * 815. / 1200.));
    assert_eq!(joint.minimum, 65.);
    a.renewables.exclude.insert(Service::Water, 0.00001);
    assert_eq!(checked(&a, Basis::Water).state, Outcome::Failed);
    a.renewables.declared.remove(&Service::Cooling);
    assert_eq!(checked(&a, Basis::Thermal).state, Outcome::Missing);
    a.measures.insert("fer_total".into(), 99.);
    assert_eq!(checked(&a, Basis::Thermal).state, Outcome::Review);
    a.measures.clear();
    a.renewables.joule = Some(true);
    a.renewables.class_b = Some(false);
    assert_eq!(checked(&a, Basis::Water).state, Outcome::Review);
    a.renewables.class_b = Some(true);
    a.legal.application = "2025-12-10".into();
    assert_eq!(checked(&a, Basis::Water).state, Outcome::Review);
}
#[test]
fn unsupported_exemption_keeps_checks() {
    let mut m = report();
    m.facts.insert("fer_network".into());
    let mut s = summary();
    rules::evaluate(&mut s, &m, Some(1));
    let mut a = Assess {
        cfg: &m,
        ref_id: "province",
        report: Review {
            intervention_kind: Some(1),
            renewables: Some(s),
            ..Default::default()
        },
    };
    national(&mut a);
    for id in [
        "national-coverage",
        "national-network",
        "national-all",
        "national-dhw",
        "national-proof",
    ] {
        assert!(
            a.report
                .checks
                .iter()
                .any(|i| i.id == id && i.outcome != Outcome::Exception),
            "{id}"
        );
    }
}
