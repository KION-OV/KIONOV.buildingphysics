use super::*;
use Outcome::{Failed, Met, Missing, Review as Pending};
fn get(s: &Summary, code: &str) -> Option<Outcome> {
    s.checks
        .iter()
        .find(|f| f.id == format!("services-{code}"))
        .and_then(|f| f.outcome)
}
#[test]
fn new_and_replaced_storage() {
    for (new, stage, site, mm, solar, expected, location) in [
        (
            true,
            Stage::Installed,
            Site::Heated,
            40.,
            false,
            Some(Met),
            Some(Met),
        ),
        (
            true,
            Stage::Installed,
            Site::Unheated,
            79.,
            false,
            Some(Failed),
            Some(Met),
        ),
        (
            true,
            Stage::Installed,
            Site::Outside,
            80.,
            true,
            Some(Met),
            Some(Failed),
        ),
        (
            false,
            Stage::Installed,
            Site::Outside,
            80.,
            true,
            Some(Met),
            Some(Met),
        ),
        (
            false,
            Stage::Installed,
            Site::Outside,
            80.,
            false,
            Some(Met),
            Some(Failed),
        ),
        (false, Stage::Retained, Site::Heated, 0., false, None, None),
        (
            false,
            Stage::Retained,
            Site::Unheated,
            40.,
            false,
            Some(Met),
            None,
        ),
    ] {
        let mut s = Summary {
            new,
            repair: !new,
            ..Default::default()
        };
        s.sites.insert(Use::Heat, site);
        let mut q = Survey::default();
        q.tanks.insert(
            Use::Heat,
            Tank {
                stage,
                mm: Some(mm),
                lambda: Some(0.05),
                solar: Some(solar),
                ..Default::default()
            },
        );
        rules::tanks(&mut s, &q);
        assert_eq!(get(&s, "tank-H"), expected);
        assert_eq!(get(&s, "tank-H-site"), location);
    }
}
#[test]
fn tank_contradictory_evidence() {
    let mut s = Summary {
        new: true,
        ..Default::default()
    };
    s.sites.insert(Use::Water, Site::Unheated);
    let mut q = Survey::default();
    q.tanks.insert(
        Use::Water,
        Tank {
            mm: Some(80.),
            lambda: Some(0.05),
            resistance: Some(0.6),
            ..Default::default()
        },
    );
    rules::tanks(&mut s, &q);
    assert_eq!(get(&s, "tank-W"), Some(Pending));
    q.tanks.get_mut(&Use::Water).unwrap().resistance = None;
    s.checks.clear();
    s.thickness.insert(Use::Water, 81.);
    rules::tanks(&mut s, &q);
    assert_eq!(get(&s, "tank-W"), Some(Pending));
    s.checks.clear();
    q.tanks.get_mut(&Use::Water).unwrap().mm = None;
    rules::tanks(&mut s, &q);
    assert_eq!(get(&s, "tank-W"), Some(Met));
}
#[test]
fn scheduling_switches_for_central_retrofit() {
    let mut q = Survey {
        scope: Scope::Building,
        central: Some(true),
        meter_count: Some(3),
        allocators: Some(false),
        direct: Some(true),
        local: Some(true),
        sensor_north: Some(true),
        ..Default::default()
    };
    let mut s = Summary {
        residence: true,
        units: Some(4),
        repair: true,
        replaced: Some(true),
        ..Default::default()
    };
    rules::controls(&mut s, &q);
    assert_eq!(get(&s, "meter"), Some(Failed));
    assert_eq!(get(&s, "outside"), Some(Met));
    assert_eq!(get(&s, "daily"), None);
    assert_eq!(get(&s, "risers"), Some(Outcome::Exception));
    assert_eq!(get(&s, "zones"), Some(Met));
    s.checks.clear();
    q.scope = Scope::CentralUnit;
    q.direct = Some(false);
    rules::controls(&mut s, &q);
    assert_eq!(get(&s, "outside"), None);
    assert_eq!(get(&s, "meter"), None);
    assert_eq!(get(&s, "daily"), Some(Missing));
}
#[test]
fn strict_eei_and_class_a_alternative() {
    let q = Survey {
        machines: BTreeMap::from([(
            18,
            Label {
                class_a: Some(true),
                eei: Some(0.23),
                stage: Stage::Installed,
                ..Default::default()
            },
        )]),
        ..Default::default()
    };
    for new in [true, false] {
        let mut s = Summary {
            new,
            repair: !new,
            ..Default::default()
        };
        devices::read(&mut s, &q, &|_, _| None);
        assert_eq!(get(&s, "E18-eei"), Some(if new { Failed } else { Met }));
    }
}
#[test]
fn existing_risers_only_in_larger_buildings() {
    for (fl, num, needs) in [(2, 4, false), (3, 4, true), (2, 5, true)] {
        let q = Survey {
            central: Some(true),
            floors: Some(fl),
            machines: BTreeMap::from([(
                59,
                Label {
                    riser: Some(true),
                    stage: Stage::Retained,
                    ..Default::default()
                },
            )]),
            ..Default::default()
        };
        let mut s = Summary {
            repair: true,
            units: Some(num),
            ..Default::default()
        };
        devices::read(&mut s, &q, &|_, _| None);
        assert_eq!(get(&s, "E59-eei"), needs.then_some(Missing));
    }
}
#[test]
fn auxiliary_device_slots_and_dhw_schedule() {
    assert_eq!((0..200).filter(|n| Machine::role(*n).is_some()).count(), 57);
    for (h, state) in [(24., Failed), (12., Met)] {
        let mut s = Summary {
            detailed: true,
            circulation: true,
            repair: true,
            ..Default::default()
        };
        let q = Survey {
            machines: BTreeMap::from([(
                91,
                Label {
                    timer: Some(true),
                    stage: Stage::Installed,
                    ..Default::default()
                },
            )]),
            ..Default::default()
        };
        devices::read(&mut s, &q, &|_, c| match c {
            "J91" => Some(h),
            "E91" => Some(50.),
            _ => None,
        });
        assert_eq!(get(&s, "E91-timer"), Some(state));
    }
}
