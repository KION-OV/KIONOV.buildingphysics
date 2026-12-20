use super::*;
fn base(parking: usize, home: bool, new: bool) -> Summary {
    Summary {
        parking: Some(parking),
        residence: Some(home),
        major: Some(false),
        new,
        as_of: "2026-10-13".into(),
        office: Some(false),
        public_body: Some(false),
        zone: "E".into(),
        apartments: Some(3),
        ..Default::default()
    }
}
fn hit(s: &Summary, id: &str) -> Option<Outcome> {
    s.checks
        .iter()
        .find(|f| f.id == format!("mobility-{id}"))
        .and_then(|v| v.outcome)
}
#[test]
fn residential_limit_zone_and_renovation() {
    let mut q = Survey {
        location: Location::Inside,
        wired: Some(3),
        conduit: Some(2),
        bicycle: Some(5),
        ..Default::default()
    };
    let mut below = base(3, true, true);
    rules::assess(
        &mut below,
        &Survey {
            wired: None,
            conduit: None,
            ..q.clone()
        },
    );
    assert!(below.checks.is_empty());
    let mut new = base(5, true, true);
    new.chargers = Some(1);
    rules::assess(&mut new, &q);
    assert_eq!(
        (
            new.min_chargers,
            new.min_wired,
            new.min_conduit,
            new.min_bikes
        ),
        (Some(1), Some(3), Some(2), Some(6))
    );
    assert_eq!(hit(&new, "bikes"), Some(Outcome::Failed));
    assert_eq!(hit(&new, "charging"), Some(Outcome::Met));
    let mut repair = base(5, true, false);
    repair.zone = "F".into();
    repair.major = Some(true);
    q.parking_work = Some(false);
    q.building_electrics = Some(true);
    q.parking_electrics = Some(false);
    rules::assess(&mut repair, &q);
    assert_eq!(repair.min_chargers, None);
    assert_eq!(repair.min_bikes, Some(3));
    assert_eq!(hit(&repair, "bikes"), Some(Outcome::Met));
    let mut outside = base(5, true, false);
    outside.major = Some(true);
    q.location = Location::Adjacent;
    rules::assess(&mut outside, &q);
    assert_eq!(outside.eligible, Some(false));
    assert!(outside.checks.is_empty());
}
#[test]
fn office_and_bicycle_routes() {
    let mut q = Survey {
        location: Location::Adjacent,
        wired: Some(4),
        conduit: Some(3),
        bicycle: Some(11),
        capacity: Some(105),
        average: Some(90.),
        access: Access::Regular,
        ..Default::default()
    };
    let mut below = base(5, false, true);
    below.office = Some(true);
    rules::assess(
        &mut below,
        &Survey {
            wired: None,
            conduit: None,
            ..q.clone()
        },
    );
    assert!(below.checks.is_empty());
    let mut office = base(7, false, true);
    office.office = Some(true);
    office.chargers = Some(3);
    rules::assess(&mut office, &q);
    assert_eq!(office.min_chargers, Some(4));
    assert_eq!(hit(&office, "charging"), Some(Outcome::Failed));
    assert_eq!(office.average_bikes, Some(14));
    assert_eq!(office.capacity_bikes, Some(11));
    assert_eq!(hit(&office, "bikes"), Some(Outcome::Met));
    let mut other = base(7, false, true);
    q.access = Access::Uncommon;
    rules::assess(&mut other, &q);
    assert_eq!(other.min_chargers, Some(2));
    assert_eq!(other.min_bikes, Some(6));
    let mut remote = base(7, false, true);
    q.access = Access::Impossible;
    rules::assess(&mut remote, &q);
    assert_eq!(remote.min_bikes, None);
    assert_eq!(hit(&remote, "access"), Some(Outcome::Exception));
}
#[test]
fn existing_and_public_dates() {
    let q = Survey {
        conduit: Some(11),
        wired: Some(10),
        average: Some(40.),
        capacity: Some(80),
        access: Access::Regular,
        bicycle: Some(6),
        ..Default::default()
    };
    for (n, d, due, required) in [
        (20, "2027-01-01", false, false),
        (21, "2026-12-31", false, false),
        (21, "2027-01-01", true, false),
        (21, "2033-01-01", true, true),
    ] {
        let mut s = base(n, false, false);
        s.as_of = d.into();
        s.public_body = Some(true);
        s.chargers = Some(1);
        rules::assess(&mut s, &q);
        assert_eq!(hit(&s, "alternative"), due.then_some(Outcome::Met));
        assert_eq!(hit(&s, "public"), required.then_some(Outcome::Failed));
        assert_eq!(hit(&s, "bikes"), due.then_some(Outcome::Met));
    }
}
#[test]
fn no_automatic_waiver_or_double_counting() {
    let mut q = Survey {
        cost_claim: true,
        cost_total: Some(200000.),
        cost_installation: Some(20000.),
        grid_claim: true,
        isolated: Some(true),
        operation: Some(true),
        stability: Some(false),
        location: Location::Inside,
        wired: Some(4),
        conduit: Some(4),
        ..Default::default()
    };
    let mut s = base(6, false, true);
    s.chargers = Some(0);
    rules::assess(&mut s, &q);
    assert_eq!(s.cost_percent, Some(10.));
    assert_eq!(hit(&s, "cost"), Some(Outcome::Exception));
    assert_eq!(hit(&s, "grid"), Some(Outcome::Failed));
    assert_eq!(hit(&s, "charging"), Some(Outcome::Failed));
    assert_eq!(hit(&s, "overlap"), Some(Outcome::Review));
    q.capacity = Some(10);
    q.average = Some(11.);
    assert!(q.validate().is_err());
}

#[test]
fn ducts_on_precabled_places_are_not_counted_twice() {
    for (both, remaining, result) in [
        (None, Some(10), Outcome::Missing),
        (Some(0), Some(10), Outcome::Failed),
        (Some(1), Some(10), Outcome::Met),
        (Some(5), None, Outcome::Missing),
        (Some(11), None, Outcome::Met),
        (Some(12), Some(10), Outcome::Missing),
    ] {
        let q = Survey {
            wired: Some(11),
            conduit: remaining,
            wired_conduits: both,
            ..Default::default()
        };
        let mut s = base(21, false, false);
        s.as_of = "2027-01-01".into();
        s.chargers = Some(0);
        rules::assess(&mut s, &q);
        assert_eq!(hit(&s, "alternative"), Some(result));
    }
}
