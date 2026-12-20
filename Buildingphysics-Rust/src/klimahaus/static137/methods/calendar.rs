//! Only complete UTC years from the recorded energy calculation are comparable.
//! Weather stamps mark the end of an hour, exactly as in engine::energy.
use super::*;
use crate::{engine::energy::Energy, weather::Hour};
use chrono::{Datelike, Duration, TimeZone, Utc};

pub(super) struct Calendar<'a> {
    pub energy: &'a Energy,
    pub temperature: [f64; 12],
}
pub(super) fn year(s: &Study, i: usize) -> Option<Calendar<'_>> {
    let Output::Energy(e) = &s.active(Method::Energy, i, s.zone)?.result else {
        return None;
    };
    s.project.check_weather().ok()?;
    checked(e, &s.project.weather.hours)
}

fn checked<'a>(e: &'a Energy, weather: &[Hour]) -> Option<Calendar<'a>> {
    if !matches!(e.hours, 8760 | 8784) || weather.len() != e.hours || e.monthly.len() != 12 {
        return None;
    }
    let year = e.start.year();
    let mut time = Utc.with_ymd_and_hms(year, 1, 1, 0, 0, 0).single()?;
    if e.start != time.checked_add_signed(Duration::hours(1))? {
        return None;
    }
    let mut offset = 0;
    let mut temperature = [0.; 12];
    let (mut heat, mut cool) = (0., 0.);
    for (i, m) in e.monthly.iter().enumerate() {
        let until = time.checked_add_months(chrono::Months::new(1))?;
        let n = (until - time).num_hours() as usize;
        if m.year != year
            || m.month != i as u32 + 1
            || m.hours as usize != n
            || ![m.heat, m.cool].iter().all(|v| v.is_finite() && *v >= 0.)
        {
            return None;
        }
        heat += m.heat;
        cool += m.cool;
        let mut sum = 0.;
        for h in weather.get(offset..offset + n)? {
            time += Duration::hours(1);
            if h.time != time || !h.t.is_finite() {
                return None;
            }
            sum += h.t;
        }
        if !sum.is_finite() {
            return None;
        }
        temperature[i] = sum / n as f64;
        offset += n;
    }
    let matches = |x: f64, y: f64| {
        x.is_finite() && y.is_finite() && y >= 0. && (x - y).abs() <= 1e-6 + 1e-10 * y.abs()
    };
    (offset == e.hours && matches(heat, e.heat) && matches(cool, e.cool)).then_some(Calendar {
        energy: e,
        temperature,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::energy::Monthly;
    fn sample(year: i32) -> (Energy, Vec<Hour>) {
        let t = Utc.with_ymd_and_hms(year, 1, 1, 0, 0, 0).unwrap();
        let start = t + Duration::hours(1);
        let mut weather = vec![];
        let mut monthly = vec![];
        for i in 0..12 {
            let from = t.checked_add_months(chrono::Months::new(i)).unwrap();
            let to = t.checked_add_months(chrono::Months::new(i + 1)).unwrap();
            let hours = (to - from).num_hours() as u32;
            for k in 1..=hours {
                weather.push(Hour {
                    time: from + Duration::hours(k as i64),
                    t: f64::from(i),
                    rh: 50.,
                    rain: 0.,
                    wind: 0.,
                    direction: 0.,
                    ghi: None,
                    dni: None,
                    dhi: None,
                    wdr_mm: None,
                    facade_shortwave_wm2: None,
                    facade_longwave_loss_wm2: None,
                });
            }
            monthly.push(Monthly {
                year,
                month: i + 1,
                heat: 2.,
                cool: 1.,
                hours,
                ..Default::default()
            });
        }
        let e = Energy {
            start,
            hours: weather.len(),
            monthly,
            zones: vec![],
            heat: 24.,
            cool: 12.,
            peak_heat: 0.,
            peak_cool: 0.,
            imbalance_wh: 0.,
            free_zone_hours: 0,
            summer_hours: 0,
            solar_available: false,
            heating_area: 1.,
        };
        (e, weather)
    }
    #[test]
    fn end_stamps_and_leap_day_belong_to_the_correct_month() {
        for (year, feb) in [(2022, 672), (2024, 696)] {
            let (mut e, mut w) = sample(year);
            let c = checked(&e, &w).unwrap();
            assert_eq!(c.temperature, std::array::from_fn(|i| i as f64));
            assert_eq!(c.energy.monthly[1].hours, feb);
            w.swap(100, 101);
            assert!(checked(&e, &w).is_none());
            w.swap(100, 101);
            e.monthly[1].hours += 1;
            assert!(checked(&e, &w).is_none());
            e.monthly[1].hours -= 1;
            e.monthly[0].year += 1;
            assert!(checked(&e, &w).is_none());
            e.monthly[0].year -= 1;
            e.monthly[0].month = 2;
            assert!(checked(&e, &w).is_none());
            e.monthly[0].month = 1;
            e.heat += 0.1;
            assert!(checked(&e, &w).is_none());
            e.heat = 24.;
            e.monthly[3].cool = f64::NAN;
            assert!(checked(&e, &w).is_none());
        }
    }
    #[test]
    fn no_shifted_incomplete_or_invalid_period() {
        let (mut e, mut w) = sample(2022);
        assert!(checked(&e, &w[..8759]).is_none());
        e.start -= Duration::hours(1);
        assert!(checked(&e, &w).is_none());
        e.start += Duration::hours(1);
        w[743].t = f64::NAN;
        assert!(checked(&e, &w).is_none());
    }
}
