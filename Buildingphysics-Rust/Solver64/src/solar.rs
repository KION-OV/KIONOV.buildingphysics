//! Hourly plane-of-array radiation. Azimuth clockwise from true north.
//! The published weather values are means over the *preceding* UTC hour.
//! Preserve the historical projection for previously saved simulations.
//! New modes use the Julian-century solar terms of NOAA / Meeus and
//! integrate the positive direct projection over the sunlit part of the hour.
//! No shading, atmospheric refraction or local horizon is assumed here.
use super::{Hour, timestamp};
use crate::project::{Boundary, Kind, SolarModel};
use anyhow::{Result, ensure};
use chrono::{DateTime, Datelike, Duration, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

/// Position at the centre of one hour. All angles in radians.
#[derive(Clone, Copy, Debug)]
struct Sun {
    hour: f64,
    dec: f64,
    extra: f64,
}
impl Sun {
    fn new(t: DateTime<Utc>, longitude: f64) -> Self {
        let d = t.timestamp() as f64 / 86400. - 10957.5;
        let c = d / 36525.;
        let l = (280.46646 + c * (36000.76983 + c * 0.0003032))
            .rem_euclid(360.)
            .to_radians();
        let m = (357.52911 + c * (35999.05029 - 0.0001537 * c)).to_radians();
        let e = 0.016708634 - c * (0.000042037 + 0.0000001267 * c);
        let centre = ((1.914602 - c * (0.004817 + c * 0.000014)) * m.sin()
            + (0.019993 - 0.000101 * c) * (2. * m).sin()
            + 0.000289 * (3. * m).sin())
        .to_radians();
        let node = (125.04 - 1934.136 * c).to_radians();
        let obliquity = (23.
            + (26. + (21.448 - c * (46.815 + c * (0.00059 - c * 0.001813))) / 60.) / 60.
            + 0.00256 * node.cos())
        .to_radians();
        let apparent = l + centre - (0.00569 + 0.00478 * node.sin()).to_radians();
        let dec = (obliquity.sin() * apparent.sin()).asin();
        let y = (0.5 * obliquity).tan().powi(2);
        let eq = y * (2. * l).sin() - 2. * e * m.sin() + 4. * e * y * m.sin() * (2. * l).cos()
            - 0.5 * y * y * (4. * l).sin()
            - 1.25 * e * e * (2. * m).sin();
        let hour = (t.num_seconds_from_midnight() as f64 / 86400. - 0.5) * TAU
            + longitude.to_radians()
            + eq;
        // Spencer day-angle correction as used in the irradiance audit.
        let a = TAU * t.ordinal0() as f64 / 365.;
        let extra = 1366.1
            * (1.00011
                + 0.034221 * a.cos()
                + 0.00128 * a.sin()
                + 0.000719 * (2. * a).cos()
                + 0.000077 * (2. * a).sin());
        Self { dec, hour, extra }
    }
    fn projection(self, lat: f64, az: f64, tilt: f64) -> Harmonic {
        let (s, c) = lat.sin_cos();
        let (sd, cd) = self.dec.sin_cos();
        let (st, ct) = tilt.sin_cos();
        let (east, north) = (az.sin() * st, az.cos() * st);
        Harmonic(
            sd * (north * c + ct * s),
            cd * (ct * c - north * s),
            -cd * east,
        )
    }
}

/// a + b cos(H) + c sin(H). Intersect with the positive arc, then
/// integrate analytically. An interval crossing solar midnight in the
/// polar summer can have two disjoint sunlit subintervals.
#[derive(Clone, Copy)]
struct Harmonic(f64, f64, f64);
impl Harmonic {
    fn at(self, h: f64) -> f64 {
        self.0 + self.1 * h.cos() + self.2 * h.sin()
    }
    fn positive(self, left: f64, right: f64, mut apply: impl FnMut(f64, f64)) {
        let r = self.1.hypot(self.2);
        if self.0 <= -r {
            return;
        }
        if self.0 >= r {
            apply(left, right);
            return;
        }
        let origin = self.2.atan2(self.1);
        let half = (-self.0 / r).acos();
        let mid = origin + ((left - origin) / TAU).round() * TAU;
        for t in [mid, mid + TAU] {
            let l = left.max(t - half);
            let u = right.min(t + half);
            if u > l {
                apply(l, u)
            }
        }
    }
    fn integral(self, l: f64, u: f64) -> f64 {
        let m = 0.5 * (u + l);
        (self.0 * (u - l) + 2. * (0.5 * (u - l)).sin() * (self.1 * m.cos() + self.2 * m.sin()))
            .max(0.)
    }
}
#[derive(Clone, Copy)]
struct Angles {
    solar: Sun,
    zenith: f64,
    azimuth: f64,
    up: f64,
    facing: f64,
    light: f64,
    mean_up: f64,
    mean_face: f64,
    mean_ha: f64,
}
impl Angles {
    fn new(mid: DateTime<Utc>, lat_deg: f64, lon_deg: f64, az: f64, tilt: f64) -> Self {
        let lat = lat_deg.to_radians();
        let solar = Sun::new(mid, lon_deg);
        let h = solar.hour;
        let horizontal = solar.projection(lat, 0., 0.);
        let surface = solar.projection(lat, az, tilt);
        let up = horizontal.at(h).clamp(-1., 1.);
        let facing = surface.at(h).clamp(0., 1.);
        let east = -solar.dec.cos() * h.sin();
        let north = lat.cos() * solar.dec.sin() - lat.sin() * solar.dec.cos() * h.cos();
        let azimuth = east.atan2(north).rem_euclid(TAU);
        let mut length = 0.;
        let mut x = 0.;
        let mut y = 0.;
        let mut mean = 0.;
        horizontal.positive(h - PI / 24., h + PI / 24., |l, u| {
            length += u - l;
            mean += (u - l) * 0.5 * (l + u);
            x += horizontal.integral(l, u);
            surface.positive(l, u, |a, b| y += surface.integral(a, b));
        });
        if length > 1e-10 {
            x /= length;
            y /= length;
            mean /= length;
        } else {
            x = 0.;
            y = 0.;
            mean = h;
            length = 0.;
        }
        Self {
            solar,
            zenith: up.acos(),
            azimuth,
            up,
            facing,
            light: (length * 12. / PI).clamp(0., 1.),
            mean_up: x.clamp(0., 1.),
            mean_face: y.clamp(0., 1.),
            mean_ha: mean,
        }
    }
}

// Driesse, Jensen & Perez, Solar Energy 267, 112093, Table 2.
// Quadratic open B-spline, 10 control vectors for F11..F23.
// Evaluate with two de Boor recursion levels instead of polynomial fits.
fn spline(z: f64) -> [f64; 6] {
    const K: [f64; 13] = [
        0., 0., 0., 0.061, 0.187, 0.333, 0.487, 0.643, 0.778, 0.839, 1., 1., 1.,
    ];
    const V: [[f64; 6]; 10] = [
        [-0.053, 0.529, -0.028, -0.071, 0.061, -0.019],
        [-0.008, 0.588, -0.062, -0.060, 0.072, -0.022],
        [0.131, 0.770, -0.167, -0.026, 0.106, -0.032],
        [0.328, 0.471, -0.216, 0.069, -0.105, -0.028],
        [0.557, 0.241, -0.300, 0.086, -0.085, -0.012],
        [0.861, -0.323, -0.355, 0.240, -0.467, -0.008],
        [1.212, -1.239, -0.444, 0.305, -0.797, 0.047],
        [1.099, -1.847, -0.365, 0.275, -1.132, 0.124],
        [0.544, 0.157, -0.213, 0.118, -1.455, 0.292],
        [0.544, 0.157, -0.213, 0.118, -1.455, 0.292],
    ];
    let z = z.clamp(0., 1.);
    let i = K.partition_point(|x| *x <= z).min(10) - 1;
    let a = (z - K[i - 1]) / (K[i + 1] - K[i - 1]);
    let b = (z - K[i]) / (K[i + 2] - K[i]);
    let c = (z - K[i]) / (K[i + 1] - K[i]);
    std::array::from_fn(|j| {
        let p = (1. - a) * V[i - 2][j] + a * V[i - 1][j];
        let q = (1. - b) * V[i - 1][j] + b * V[i][j];
        (1. - c) * p + c * q
    })
}
/// Sky diffuse radiation on an unobstructed plane. The isotropic limit
/// applies at night, including small measured twilight values.
fn sky(mode: SolarModel, tilt: f64, up: f64, dot: f64, dni: f64, dhi: f64, extra: f64) -> f64 {
    let f = (1. + tilt.cos()) * 0.5;
    if up <= 0. || dhi <= 0. || tilt == 0. {
        return f * dhi;
    }
    match mode {
        SolarModel::Legacy | SolarModel::Isotropic => dhi * f,
        SolarModel::HayDavies => {
            let ai = (dni / extra).clamp(0., 1.);
            let rb = dot / up.max(0.01745);
            dhi * ((1. - ai) * f + ai * rb)
        }
        SolarModel::PerezDriesse => {
            let z = up.clamp(0., 1.).acos();
            let delta = dhi / extra / (up + 0.50572 * (96.07995 - z.to_degrees()).powf(-1.6364));
            let zeta = dni / (dni + (1. + 1.041 * z.powi(3)) * dhi);
            let [a, b, c, d, e, g] = spline(zeta);
            let f1 = (a + b * delta + c * z).clamp(0., 0.9);
            let f2 = d + e * delta + g * z;
            dhi * ((1. - f1) * f + f1 * dot / up.max(85f64.to_radians().cos()) + f2 * tilt.sin())
                .max(0.)
        }
    }
}

/// Match the numerical order of the pre-audit implementation.
fn classic(b: &Boundary, h: Hour, lat: f64, lon: f64) -> f64 {
    let tilt = b.tilt.to_radians();
    let az = b.azimuth.to_radians();
    let midpoint = h.end - Duration::minutes(30);
    let hour = midpoint.hour() as f64 + midpoint.minute() as f64 / 60.;
    let g = 2. * std::f64::consts::PI / 365. * (midpoint.ordinal0() as f64 + (hour - 12.) / 24.);
    let eq = 229.18
        * (0.000075 + 0.001868 * g.cos()
            - 0.032077 * g.sin()
            - 0.014615 * (2. * g).cos()
            - 0.040849 * (2. * g).sin());
    let dec = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2. * g).cos()
        + 0.000907 * (2. * g).sin()
        - 0.002697 * (3. * g).cos()
        + 0.00148 * (3. * g).sin();
    let ha = ((hour * 60. + eq + 4. * lon) / 4. - 180.).to_radians();
    let lat = lat.to_radians();
    let east = -dec.cos() * ha.sin();
    let north = lat.cos() * dec.sin() - lat.sin() * dec.cos() * ha.cos();
    let up = lat.sin() * dec.sin() + lat.cos() * dec.cos() * ha.cos();
    let facing = east * az.sin() * tilt.sin() + north * az.cos() * tilt.sin() + up * tilt.cos();
    let direct = if up > 0. {
        h.dni_wm2.unwrap_or(0.) * facing.max(0.)
    } else {
        0.
    };
    direct
        + h.dhi_wm2.unwrap_or(0.) * (1. + tilt.cos()) / 2.
        + h.ground_shortwave_wm2
            .unwrap_or(b.albedo * h.ghi_wm2.unwrap_or(0.))
            * (1. - tilt.cos())
            / 2.
}

fn parts(b: &Boundary, h: Hour, lat: f64, p: Angles, mode: SolarModel) -> (f64, f64, f64) {
    let tilt = b.tilt.to_radians();
    let dni = h.dni_wm2.unwrap_or(0.);
    let dhi = h.dhi_wm2.unwrap_or(0.);
    let ground = h
        .ground_shortwave_wm2
        .unwrap_or(b.albedo * h.ghi_wm2.unwrap_or(0.))
        * (1. - tilt.cos())
        * 0.5;
    let centre = if p.light > 0. {
        let latitude = lat.to_radians();
        // Sky correlation at the midpoint of the daylight portion.
        let z = p.solar.projection(latitude, 0., 0.).at(p.mean_ha);
        let x = p
            .solar
            .projection(latitude, b.azimuth.to_radians(), tilt)
            .at(p.mean_ha);
        (z, x.max(0.))
    } else {
        (0., 0.)
    };
    let diffuse = sky(mode, tilt, centre.0, centre.1, dni, dhi, p.solar.extra);
    (dni * p.mean_face, diffuse, ground)
}

pub(super) fn plane(b: &Boundary, h: Hour, lat: f64, lon: f64) -> f64 {
    if let Some(q) = h.facade_shortwave_wm2 {
        return q;
    }
    if b.solar == SolarModel::Legacy {
        return classic(b, h, lat, lon);
    }
    let p = Angles::new(
        h.end - Duration::minutes(30),
        lat,
        lon,
        b.azimuth.to_radians(),
        b.tilt.to_radians(),
    );
    let (d, s, g) = parts(b, h, lat, p, b.solar);
    d + s + g
}

#[derive(Deserialize)]
struct Row {
    #[serde(deserialize_with = "timestamp")]
    time_utc: DateTime<Utc>,
    lat: f64,
    lon: f64,
    tilt: f64,
    azimuth: f64,
    albedo: f64,
    ghi_wm2: f64,
    dni_wm2: f64,
    dhi_wm2: f64,
    ground_shortwave_wm2: Option<f64>,
}
#[derive(Serialize)]
struct Record {
    zenith: f64,
    azimuth: f64,
    extra: f64,
    up: f64,
    dot: f64,
    daylight: f64,
    mean_up: f64,
    mean_face: f64,
    direct: f64,
    ground: f64,
    diffuse_iso: f64,
    diffuse_hay: f64,
    diffuse_perez: f64,
    legacy: f64,
    isotropic: f64,
    hay: f64,
    perez: f64,
}
/// Transparent irradiance audit, before solar absorptivity and thermal fluxes.
pub fn check(input: &std::path::Path, output: &std::path::Path) -> Result<()> {
    ensure!(
        input != output && (!output.exists() || input.canonicalize()? != output.canonicalize()?),
        "Ausgabe überschreibt den Antrieb"
    );
    let mut rd = csv::Reader::from_path(input)?;
    let mut wr = csv::Writer::from_path(output)?;
    let mut n = 0;
    for (i, row) in rd.deserialize::<Row>().enumerate() {
        let r = row?;
        ensure!(
            (-90. ..=90.).contains(&r.lat)
                && (-180. ..=180.).contains(&r.lon)
                && (0. ..=180.).contains(&r.tilt)
                && (0. ..=360.).contains(&r.azimuth)
                && (0. ..=1.).contains(&r.albedo)
                && [
                    r.ghi_wm2,
                    r.dhi_wm2,
                    r.dni_wm2,
                    r.ground_shortwave_wm2.unwrap_or(0.)
                ]
                .into_iter()
                .all(|q| (0. ..=2000.).contains(&q)),
            "Unzulässiger Strahlungseingang in Zeile {}",
            i + 2
        );
        let mut b = Boundary::new(Kind::Outdoor);
        b.tilt = r.tilt;
        b.azimuth = r.azimuth;
        b.albedo = r.albedo;
        let h = Hour {
            end: r.time_utc,
            t: 20.,
            rh: 60.,
            rain_mm: 0.,
            wind_ms: 0.,
            wind_from_deg: 0.,
            ghi_wm2: Some(r.ghi_wm2),
            dni_wm2: Some(r.dni_wm2),
            dhi_wm2: Some(r.dhi_wm2),
            wdr_mm: None,
            facade_shortwave_wm2: None,
            facade_longwave_loss_wm2: None,
            sky_longwave_wm2: None,
            ground_shortwave_wm2: r.ground_shortwave_wm2,
        };
        ensure!(h.verify(), "UTC-Stundenende fehlt in Zeile {}", i + 2);
        let p = Angles::new(
            h.end - Duration::minutes(30),
            r.lat,
            r.lon,
            r.azimuth.to_radians(),
            r.tilt.to_radians(),
        );
        let pieces = |m| parts(&b, h, r.lat, p, m);
        let (direct, diffuse_iso, ground) = pieces(SolarModel::Isotropic);
        let diffuse_hay = pieces(SolarModel::HayDavies).1;
        let diffuse_perez = pieces(SolarModel::PerezDriesse).1;
        wr.serialize(Record {
            zenith: p.zenith.to_degrees(),
            azimuth: p.azimuth.to_degrees(),
            extra: p.solar.extra,
            up: p.up,
            dot: p.facing,
            daylight: p.light,
            mean_up: p.mean_up,
            mean_face: p.mean_face,
            direct,
            ground,
            diffuse_iso,
            diffuse_hay,
            diffuse_perez,
            legacy: plane(&b, h, r.lat, r.lon),
            isotropic: direct + diffuse_iso + ground,
            hay: direct + diffuse_hay + ground,
            perez: direct + diffuse_perez + ground,
        })?;
        n += 1;
    }
    ensure!(n > 0, "Leere Strahlungsreihe");
    wr.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    #[test]
    fn arc_integral_matches_direct_quadrature() {
        for g in [
            Harmonic(0.1, -0.5, 0.2),
            Harmonic(-0.5, -0.1, 0.2),
            Harmonic(0.4, 0., 0.),
            Harmonic(0.999, -1., 0.),
            Harmonic(-0.999, 1., 0.),
        ] {
            for i in -28..=28 {
                let mid = PI * i as f64 / 12.;
                let (l, r) = (mid - PI / 24., mid + PI / 24.);
                let mut exact = 0.;
                g.positive(l, r, |a, b| exact += g.integral(a, b));
                let step = (r - l) / 4096.;
                let quad = (0..4096)
                    .map(|k| g.at(l + step * (k as f64 + 0.5)).max(0.) * step)
                    .sum::<f64>();
                assert!((exact - quad).abs() < 2e-9, "{mid} {exact} {quad}");
            }
        }
    }
    #[test]
    fn orientation_and_clipping() {
        let t = Utc.with_ymd_and_hms(2024, 3, 21, 6, 30, 0).unwrap();
        let pos = |time, lat, lon, az: f64, tilt: f64| {
            Angles::new(time, lat, lon, az.to_radians(), tilt.to_radians())
        };
        let a = pos(t, 0., 0., 90., 90.);
        assert!(a.mean_face > 0.97 && a.light > 0.8 && a.light < 1.);
        assert_eq!(pos(t, 0., 0., 270., 90.).mean_face, 0.);
        let mid = Utc.with_ymd_and_hms(2024, 6, 21, 0, 30, 0).unwrap();
        assert_eq!(pos(mid, -88., 90., 0., 0.).light, 0.);
        assert!((pos(mid, 88., 90., 0., 0.).light - 1.).abs() < 1e-14);
        for latitude in [-90., -65., 0., 23., 66., 90.] {
            for hour in 0..24 {
                let x = mid + Duration::hours(hour);
                let u = pos(x, latitude, 170., 0., 0.);
                assert!((u.mean_face - u.mean_up).abs() < 2e-13);
                assert!(pos(x, latitude, 170., 0., 180.).mean_face < 1e-12);
            }
        }
    }
    #[test]
    fn spline_and_intensity_limits() {
        assert_eq!(spline(0.)[0], -0.053);
        assert_eq!(spline(1.)[0], 0.544);
        for z in [0.061, 0.187, 0.333, 0.487, 0.643, 0.778, 0.839] {
            for (p, q) in spline(z - 1e-10).into_iter().zip(spline(z + 1e-10)) {
                assert!((p - q).abs() < 1e-7);
            }
        }
        for m in [
            SolarModel::Legacy,
            SolarModel::Isotropic,
            SolarModel::PerezDriesse,
            SolarModel::HayDavies,
        ] {
            assert_eq!(sky(m, 0., 0.01, 0.01, 800., 30., 1366.), 30.);
            assert_eq!(sky(m, 1., 1., 0.5, 800., 0., 1366.), 0.);
        }
    }
    #[test]
    fn measured_fluxes_are_not_double_counted() {
        let mut b = Boundary::new(Kind::Outdoor);
        b.solar = SolarModel::PerezDriesse;
        b.tilt = 90.;
        b.absorptivity = 0.5;
        let mut h:Hour=serde_json::from_str(r#"{"time_utc":"2020-02-29T11:00:00Z","temperature_c":12,"rh_pct":50,"rain_mm":0,"wind_ms":1,"wind_from_deg":0,"ghi_wm2":100,"dni_wm2":10,"dhi_wm2":97,"ground_shortwave_wm2":60,"facade_shortwave_wm2":90}"#).unwrap();
        assert_eq!(
            super::super::load(&b, Some(h), 46., 12.).absorbed_solar,
            45.
        );
        h.facade_shortwave_wm2 = None;
        let q = plane(&b, h, 46., 12.);
        h.ground_shortwave_wm2 = None;
        assert!((q - plane(&b, h, 46., 12.) - 20.).abs() < 1e-10);
        let q = serde_json::to_value(&b).unwrap();
        let mut v = q.clone();
        v.as_object_mut().unwrap().remove("solar");
        v.as_object_mut().unwrap().remove("albedo");
        let o: Boundary = serde_json::from_value(v).unwrap();
        assert_eq!(o.solar, SolarModel::Legacy);
        assert_eq!(o.albedo, 0.2);
    }
}
