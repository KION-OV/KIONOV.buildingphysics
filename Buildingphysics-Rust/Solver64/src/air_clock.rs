//! The time column of a weather file is always the end of the interval.
//! For point data it is also the sample time. For hourly means the
//! original *integral* of each air field must be preserved. Neither
//! interpretation changes the rain input or the irradiance for the hour.
use super::*;
use crate::project::AirTiming;
use anyhow::Context;
use std::path::Path;

fn limited(a: f64, b: f64, c: f64, at: f64) -> f64 {
    let l = b - a;
    let r = c - b;
    // Monotonized central slope on a uniform grid. Set the slope to zero
    // at extrema and at a missing neighbour, including file boundaries.
    let slope = if l * r <= 0. {
        0.
    } else {
        l.signum() * (0.5 * (l + r).abs()).min(2. * l.abs()).min(2. * r.abs())
    };
    (b + slope * (at - 0.5)).clamp(a.min(b).min(c), a.max(b).max(c))
}
pub(super) fn sample(track: &Weather, i: usize, at: f64, timing: AirTiming) -> Hour {
    let b = track.hours[i];
    let a = track.hours[i.saturating_sub(1)];
    match timing {
        AirTiming::End => Hour {
            t: a.t + (b.t - a.t) * at,
            rh: a.rh + (b.rh - a.rh) * at,
            ..b
        },
        AirTiming::Mean => b,
        AirTiming::LimitedMean => {
            let c = track.hours.get(i + 1).copied().unwrap_or(b);
            Hour {
                t: limited(a.t, b.t, c.t, at),
                rh: limited(a.rh, b.rh, c.rh, at),
                ..b
            }
        }
    }
}
pub(crate) fn check(input: &Path, n: usize, output: &Path) -> Result<()> {
    ensure!(
        (1..=120).contains(&n) && input != output,
        "1 bis 120 Ablesungen pro Stunde, getrennte Dateien"
    );
    let weather = Weather::from_csv(input.to_str().context("Pfad der Wetterdatei")?, 0., 0.)?;
    let mut csv = csv::Writer::from_path(output)?;
    csv.write_record([
        "hour_end",
        "fraction",
        "T_end",
        "RH_end",
        "T_mean",
        "RH_mean",
        "T_limited",
        "RH_limited",
        "rain_mm",
        "wdr_mm",
    ])?;
    for (i, hour) in weather.hours.iter().enumerate() {
        let stamp = hour.end.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        for k in 0..n {
            let at = (k as f64 + 0.5) / n as f64;
            let a = sample(&weather, i, at, AirTiming::End);
            let b = sample(&weather, i, at, AirTiming::Mean);
            let c = sample(&weather, i, at, AirTiming::LimitedMean);
            csv.serialize((
                &stamp, at, a.t, a.rh, b.t, b.rh, c.t, c.rh, c.rain_mm, c.wdr_mm,
            ))?;
        }
    }
    csv.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hour(i: i64, t: f64, rh: f64) -> Hour {
        Hour {
            end: "2018-01-01T00:00:00Z".parse::<DateTime<Utc>>().unwrap() + Duration::hours(i),
            t,
            rh,
            rain_mm: i as f64,
            wind_ms: 3.,
            wind_from_deg: 95.,
            ghi_wm2: Some(9.),
            dni_wm2: Some(8.),
            dhi_wm2: Some(7.),
            wdr_mm: Some(3. * i as f64),
            facade_shortwave_wm2: None,
            facade_longwave_loss_wm2: None,
            sky_longwave_wm2: None,
            ground_shortwave_wm2: None,
        }
    }
    fn fixture() -> Weather {
        Weather {
            hours: vec![
                hour(1, 13., 99.),
                hour(2, 17., 90.),
                hour(3, 21., 40.),
                hour(4, 17., 0.),
            ],
            source: "Stündlich".to_owned(),
            lat: 48.,
            lon: 12.,
        }
    }
    #[test]
    fn balances_means_over_arbitrary_subdivisions() {
        let w = fixture();
        for (i, h) in w.hours.iter().enumerate() {
            for mode in [AirTiming::Mean, AirTiming::LimitedMean] {
                let mut t = 0.;
                let mut rh = 0.;
                for edge in [0., 0.013, 0.22, 0.41, 0.61001, 0.99, 1.].windows(2) {
                    let x = sample(&w, i, (edge[0] + edge[1]) * 0.5, mode);
                    t += (edge[1] - edge[0]) * x.t;
                    rh += (edge[1] - edge[0]) * x.rh;
                    assert_eq!(
                        (x.rain_mm, x.wdr_mm, x.ghi_wm2),
                        (h.rain_mm, h.wdr_mm, h.ghi_wm2)
                    );
                    assert!((0. ..=100.).contains(&x.rh));
                }
                assert!((t - h.t).abs() < 2e-13 && (rh - h.rh).abs() < 2e-13)
            }
        }
        assert_eq!(sample(&w, 1, 0., AirTiming::LimitedMean).t, 15.);
        assert_eq!(sample(&w, 1, 1., AirTiming::LimitedMean).t, 19.);
        assert_eq!(sample(&w, 1, 0., AirTiming::LimitedMean).rh, 99.);
        assert_eq!(sample(&w, 2, 0., AirTiming::LimitedMean).t, 21.);
        assert_eq!(sample(&w, 3, 0., AirTiming::LimitedMean).t, 17.);
        assert_eq!(sample(&w, 1, 0.5, AirTiming::End).t, 15.);
        assert_eq!(sample(&w, 1, 0.5, AirTiming::Mean).t, 17.);
    }
    #[test]
    fn monotone_and_no_overshoot() {
        for a in [0., 23., 56., 98., 100.] {
            for b in [0., 5., 50., 99., 100.] {
                for c in [0., 7., 50., 93., 100.] {
                    let left = limited(a, b, c, 0.);
                    let right = limited(a, b, c, 1.);
                    assert!((a.min(b)..=a.max(b)).contains(&left));
                    assert!((c.min(b)..=c.max(b)).contains(&right));
                    assert!((left + right - 2. * b).abs() < 1e-12);
                }
            }
        }
    }
    #[test]
    fn local_profiles_can_have_different_time_semantics() -> Result<()> {
        use crate::solver::observations::Profiles;
        let mut p = Project::demo()?;
        p.climate.air_timing = AirTiming::LimitedMean;
        p.boundaries[0] = Boundary::new(Kind::Outdoor);
        p.boundaries[1] = Boundary::new(Kind::Indoor);
        p.boundaries[1].profile_timing = AirTiming::Mean;
        let w = fixture();
        let path = std::env::temp_dir().join(format!("hygro-la-{}-clock.csv", std::process::id()));
        let mut contents =
            String::from("time_utc,temperature_c,rh_pct,rain_mm,wind_ms,wind_from_deg\n");
        for (i, h) in w.hours.iter().enumerate() {
            contents.push_str(&format!(
                "{},{},50,0,0,0\n",
                h.end.to_rfc3339(),
                30. - i as f64
            ));
        }
        std::fs::write(&path, contents)?;
        p.boundaries[1].profile_csv = path.to_string_lossy().into_owned();
        let d = Domain::new(&p, false)?;
        let profiles = Profiles::open(&d, &w)?;
        std::fs::remove_file(&path)?;
        let v = profiles.at(&d, &w, 1, 0.25);
        assert_eq!(v[0].t, 16.);
        assert_eq!(v[1].t, 29.);
        assert_eq!(v[0].incident, 6. / 3600.);
        assert_eq!(v[1].incident, 0.);
        Ok(())
    }
    #[test]
    fn equivalent_heat_nodes_keep_actual_vapour_and_interval_rain() -> Result<()> {
        use crate::solver::observations::Profiles;
        let mut p = Project::demo()?;
        p.physics.faces = true;
        p.physics.thermal = true;
        let mut b = Boundary::new(Kind::Outdoor);
        b.weather = true;
        b.h = 13.4;
        b.tilt = 0.;
        b.emissivity = 0.25;
        b.absorptivity = 0.24;
        b.equivalent_end = true;
        p.boundaries[0] = b;
        p.validate()?;
        let mut w = fixture();
        w.hours[0].facade_shortwave_wm2 = Some(0.);
        w.hours[1].facade_shortwave_wm2 = Some(800.);
        w.hours[0].sky_longwave_wm2 = Some(300.);
        w.hours[1].sky_longwave_wm2 = Some(350.);
        let d = Domain::new(&p, false)?;
        let profiles = Profiles::open(&d, &w)?;
        let q = |c: f64, lw: f64| 0.25 * (lw - 5.670374419e-8 * (c + 273.15).powi(4));
        for frac in [0., 0.25, 0.5, 1.] {
            let v = profiles.at(&d, &w, 1, frac);
            let l = &v[0];
            assert!(l.measured_lw);
            assert_eq!(l.t, 13. + 4. * frac);
            assert_eq!(l.rh, (99. - 9. * frac) / 100.);
            assert_eq!(l.incident, 6. / 3600.);
            let gain = (1. - frac) * q(13., 300.) + frac * (192. + q(17., 350.));
            assert!((l.radiation - gain).abs() < 1e-10);
            assert!((l.absorbed_solar - 192. * frac).abs() < 1e-10);
            let first = profiles.at(&d, &w, 0, frac);
            assert!((first[0].radiation - q(13., 300.)).abs() < 1e-10);
        }
        p.climate.air_timing = AirTiming::Mean;
        assert!(p.validate().is_err());
        p.climate.air_timing = AirTiming::End;
        p.boundaries[0].wind_h = 1.;
        assert!(p.validate().is_err());
        Ok(())
    }
}
