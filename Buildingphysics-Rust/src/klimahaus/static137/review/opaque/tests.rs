use super::*;
use Outcome::{Exception, Failed, Met, Missing, Review as Pending};
fn performance(zone: &str, m: &Assembly, coverage: Option<f64>, cool: Option<bool>) -> Outcome {
    let (min_shift, detailed) = assessment::requirements(zone, false);
    let s = Summary {
        zone: zone.to_owned(),
        cooling: cool,
        coverage_pct: coverage,
        checks_active: true,
        min_shift,
        detailed,
        cold: false,
        assemblies: vec![],
        rows: vec![],
    };
    assessment::performance(&s, Some(m), &mut Vec::new())
}
#[test]
fn table_6_and_cooling_cover_only_admittance() {
    let mut m = Assembly {
        y11: Some(2.),
        shift: Some(12.),
        decrement: Some(0.3),
        ..Default::default()
    };
    for zone in ["A", "B", "C", "D", "E", "F"] {
        assert_eq!(performance(zone, &m, None, None), Met);
    }
    assert_eq!(performance("", &m, None, None), Missing);
    m.y11 = Some(1.999);
    assert_eq!(performance("A", &m, None, None), Missing);
    assert_eq!(performance("C", &m, Some(100.), Some(false)), Failed);
    assert_eq!(performance("D", &m, Some(99.9), Some(true)), Failed);
    assert_eq!(performance("D", &m, Some(100.), Some(true)), Pending);
    m.decrement = Some(0.301);
    assert_eq!(performance("D", &m, Some(100.), Some(true)), Failed);
    m.shift = Some(9.);
    assert_eq!(performance("E", &m, None, None), Met);
    assert_eq!(performance("F", &m, None, None), Met);
    m.shift = Some(8.9999);
    assert_eq!(performance("F", &m, None, None), Failed);
    assert_eq!(assessment::requirements("F", true), (None, false));
}
#[test]
fn exposure_and_renovation_are_separate() {
    let mut q = Surface::default();
    let apply =
        |s: &Surface, repair| assessment::apply(s, true, repair, false, Failed, &mut vec![]);
    assert_eq!(apply(&q, false), (Missing, Pending));
    q.exposed = Some(false);
    assert_eq!(apply(&q, false), (Exception, Exception));
    q.exposed = Some(true);
    assert_eq!(apply(&q, false), (Met, Failed));
    assert_eq!(apply(&q, true), (Missing, Pending));
    q.renovated = Some(false);
    assert_eq!(apply(&q, true), (Exception, Exception));
    assert_eq!(apply(&q, false), (Met, Failed));
    q.absorption = Some(1.001);
    assert!(q.validate("W-3").is_err());
}
