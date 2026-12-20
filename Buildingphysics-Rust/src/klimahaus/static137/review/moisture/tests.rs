use super::*;
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} != {b}")
}
fn layer(mm: f64, lambda: f64, mu: f64) -> Layer {
    Layer {
        mm,
        lambda,
        mu,
        name: "test".into(),
        material: "1".into(),
    }
}
fn fixture() -> Section {
    Section::new(
        1.,
        0.13,
        0.04,
        vec![layer(20., 0.2, 200.), layer(40., 0.2, 50.)],
    )
    .unwrap()
}
const DRY: Climate = Climate {
    te: 20.,
    ti: 20.,
    rh_e: 50.,
    rh_i: 50.,
};
const WET: Climate = Climate {
    te: -5.,
    ti: 20.,
    rh_e: 80.,
    rh_i: 60.,
};
#[test]
fn no_condensation_at_uniform_pressure() {
    let y = Year::run(fixture(), &[DRY; 12]);
    assert!(y.dry() && y.within(0.01));
    assert_eq!(y.months[0].month, 1);
    near(y.peak, 0.);
    for m in &y.months {
        near(m.pressure[1], saturation(20.) / 2.);
        near(m.temperature[1], 20.);
    }
}
#[test]
fn winter_carries_across_year_and_drains_only_available_water() {
    let mut c = [DRY; 12];
    c[11] = WET;
    c[0] = WET;
    let y = Year::run(fixture(), &c);
    assert_eq!(y.months[0].month, 12);
    assert_eq!(y.peak_month, 1);
    let at = -5. + 25. * 0.14 / 0.47;
    let inside = 0.6 * saturation(20.);
    let outside = 0.8 * saturation(-5.);
    let pc = saturation(at);
    let mass = 2e-10 * 31. * 86400. * 1e3 * ((inside - pc) / 2. - (pc - outside) / 4.);
    near(y.months[0].temperature[1], at);
    near(y.months[0].pressure[1], pc);
    near(y.months[0].condensed, mass);
    near(y.peak, 2. * mass);
    near(y.months[2].evaporated, y.peak);
    near(y.months[2].total, 0.);
    assert!(y.within(500.) && !y.within(y.peak));
    near(
        y.months.iter().map(|m| m.condensed - m.evaporated).sum(),
        0.,
    );
}
#[test]
fn permanent_condensation_and_partial_drying_do_not_pass() {
    let y = Year::run(fixture(), &[WET; 12]);
    assert!(y.continuous && !y.dry() && !y.within(1e9));
    let mut c = [WET; 12];
    c[7] = DRY;
    let y = Year::run(fixture(), &c);
    assert!(!y.continuous && !y.dry() && !y.within(1e9));
    near(
        y.months.iter().map(|m| m.condensed - m.evaporated).sum(),
        y.remaining,
    );
}
#[test]
fn contact_planes_respect_saturation_and_mass_balance() {
    let s = Section::new(
        1.,
        0.13,
        0.04,
        vec![
            layer(10., 0.25, 200.),
            layer(200., 0.04, 10.),
            layer(5., 0.2, 4.),
        ],
    )
    .unwrap();
    assert_eq!(s.nodes.len(), 23);
    let mut c = [DRY; 12];
    c[0] = Climate { rh_i: 95., ..WET };
    c[1] = WET;
    let y = Year::run(s, &c);
    assert!(y.peak > 0.);
    for m in &y.months {
        near(m.stores.iter().sum(), m.total);
        for i in 1..m.stores.len() - 1 {
            let ps = saturation(m.temperature[i]);
            assert!(m.pressure[i] <= ps + 1e-7);
            if m.stores[i] > 1e-8 {
                near(m.pressure[i], ps)
            }
        }
        assert!(m.stores.iter().all(|v| *v >= 0.));
    }
}
#[test]
fn reverse_vapour_drive_and_extreme_grid() {
    let s = Section::new(
        1.,
        0.04,
        0.13,
        vec![layer(40., 0.2, 50.), layer(20., 0.2, 200.)],
    )
    .unwrap();
    let climate = Climate {
        te: 20.,
        ti: -5.,
        rh_e: 60.,
        rh_i: 80.,
    };
    let y = Year::run(s, &[climate; 12]);
    near(y.peak, Year::run(fixture(), &[WET; 12]).peak);
    assert!(Section::new(1., 0.13, 0.04, vec![layer(2500., 0.001, 10.)]).is_none());
}
#[test]
fn indoor_profile_limits_and_relevance() {
    assert_eq!(Interior::Normal.values(-18.), Some([20., 35.]));
    assert_eq!(Interior::High.values(25.), Some([25., 70.]));
    assert_eq!(Interior::Normal.values(15.), Some([22.5, 60.]));
    assert_eq!(System::Interior.required(false, None), None);
    assert_eq!(System::Interior.required(false, Some(true)), Some(true));
    assert_eq!(System::Interior.required(true, None), Some(false));
    assert_eq!(System::TimberRoof.required(true, None), Some(true));
    assert_eq!(System::Core.required(false, Some(false)), Some(false));
    assert!(
        !Choice {
            limit: Some(501.),
            ..Default::default()
        }
        .checked()
    );
    let c = Survey {
        interior: Interior::Normal,
        ..Default::default()
    };
    let m = c
        .climate(&[[-10., 78.]; 12], Some(&[[8., 65.]; 12]))
        .unwrap();
    assert_eq!(
        m[5],
        Climate {
            te: 8.,
            rh_e: 65.,
            ti: 20.,
            rh_i: 35.
        }
    );
}
