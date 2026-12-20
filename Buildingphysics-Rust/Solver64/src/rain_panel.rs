//! Experimental rain interception on a finite vertical panel in open terrain.
//! Gauge location and height are physical, measured in metres. This is a reduced
//! momentum model, not a CFD solution for the wind field of a building group.
//! See Balkenkopf/Schlagregenmodell.md for derivation, sources and limitations.
use crate::project::{Boundary, Kind};
use crate::tree::Leaf;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Panel {
    pub width_m: f64,
    pub height_m: f64,
    /// As viewed by a person standing outside. Positive towards their right.
    pub from_left_m: f64,
    pub above_ground_m: f64,
    pub anemometer_m: f64,
    /// Zero selects a uniform, prescribed wind.
    pub roughness_m: f64,
    #[serde(default)]
    pub per_face: bool,
    #[serde(default)]
    pub reverse_horizontal: bool,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            width_m: 10.,
            height_m: 6.,
            from_left_m: 5.,
            above_ground_m: 3.,
            anemometer_m: 10.,
            roughness_m: 0.1,
            per_face: false,
            reverse_horizontal: false,
        }
    }
}
impl Panel {
    pub fn validate(self) -> Result<()> {
        ensure!(
            (0.05..=1000.).contains(&self.width_m)
                && (0.05..=1000.).contains(&self.height_m)
                && (0.05..=500.).contains(&self.anemometer_m)
                && (self.roughness_m == 0. || (1e-6..=5.).contains(&self.roughness_m))
                && (0.0..=self.width_m).contains(&self.from_left_m)
                && (0.0..=self.height_m).contains(&self.above_ground_m),
            "Ungültige Fassadenmaße, Messhöhe oder Lage im Schlagregenmodell."
        );
        Ok(())
    }

    /// The anchor point of a local detail is its geometric centre (bounding box).
    /// The unit width of a 2D section is artificial, hence no lateral offset.
    pub fn at_face(
        mut self,
        axes: &[Vec<f64>; 3],
        leaf: Leaf,
        axis: usize,
        spatial: bool,
    ) -> Result<Self> {
        ensure!(
            axis == 0 || axis == 2,
            "Das räumliche Regenmodell setzt eine senkrechte Fassade mit Y als Höhenachse voraus."
        );
        let centre = |k: usize| (axes[k][0] + axes[k].last().unwrap()) * 0.5;
        let delta = |k: usize| (leaf.lo[k] + leaf.hi[k]) * 0.5 - centre(k);
        self.above_ground_m += delta(1);
        let side = 2 - axis;
        let half = if spatial {
            self.from_left_m += delta(side) * if self.reverse_horizontal { -1. } else { 1. };
            leaf.width(side) * 0.5
        } else {
            0.
        };
        let tol = 1e-9;
        let v = leaf.width(1) * 0.5;
        ensure!(
            self.above_ground_m >= v - tol
                && self.above_ground_m <= self.height_m - v + tol
                && self.from_left_m >= half - tol
                && self.from_left_m <= self.width_m - half + tol,
            "Das lokale Detail reicht über die Fassade hinaus. Bezugspunkt und Abmessungen prüfen."
        );
        self.per_face = false;
        self.validate()?;
        Ok(self)
    }
}

/// Solid angle in steradians of the facade and its mirror at the ground.
/// The normal velocity deficit is the field of a uniformly loaded source panel.
/// The normalization gives a vanishing normal air velocity on its interior.
fn deficit(p: Panel, x: f64, lateral: f64, z: f64) -> f64 {
    let a = -lateral;
    let b = p.width_m - lateral;
    let c = -z - p.height_m;
    let d = p.height_m - z;
    let phi = |u: f64, v: f64| (u * v / (x * (x * x + u * u + v * v).sqrt())).atan();
    ((phi(b, d) - phi(a, d) - phi(b, c) + phi(a, c)) / TAU).clamp(0., 1.)
}

// Symmetric order-8 Gauss-Legendre on [a,b], coefficients for [−1,1].
fn gauss(a: f64, b: f64, f: impl Fn(f64) -> f64) -> f64 {
    let m = (a + b) * 0.5;
    let h = (b - a) * 0.5;
    let mut total = 0.;
    for (x, w) in [
        (0.1834346424956498, 0.362683783378362),
        (0.525532409916329, 0.3137066458778873),
        (0.7966664774136267, 0.2223810344533745),
        (0.9602898564975363, 0.1012285362903763),
    ] {
        total += w * (f(m - x * h) + f(m + x * h));
    }
    h * total
}
fn composite<const N: usize>(cuts: [f64; N], n: usize, f: impl Fn(f64) -> f64) -> f64 {
    cuts.windows(2)
        .map(|p| {
            let step = (p[1] - p[0]) / n as f64;
            (0..n)
                .map(|i| gauss(p[0] + step * i as f64, p[0] + step * (i + 1) as f64, &f))
                .sum::<f64>()
        })
        .sum()
}

struct Approach {
    p: Panel,
    speed: f64,
    cn: f64,
    cs: f64,
    slope: f64,
}
impl Approach {
    fn new(p: Panel, speed: f64, angle: f64) -> Self {
        let (cs, cn) = angle.to_radians().sin_cos();
        let slope = if p.roughness_m == 0. {
            0.
        } else {
            speed / (p.anemometer_m / p.roughness_m).ln_1p()
        };
        Self {
            p,
            speed,
            cn,
            cs,
            slope,
        }
    }
    /// Integrate the incoming (undisturbed) log wind along the backwards path
    /// and return [speed at upstream altitude, trajectory mean speed].
    fn wind(&self, dz: f64) -> (f64, f64) {
        let z0 = self.p.roughness_m;
        if z0 == 0. {
            return (self.speed, self.speed);
        }
        let z = self.p.above_ground_m;
        let log = (z / z0).ln_1p();
        let v = dz / (z + z0);
        let mean = if v < 1e-4 {
            v * (0.5 + v * (-1. / 6. + v / 12.))
        } else {
            (1. + v) * (v.ln_1p() / v) - 1.
        };
        (self.slope * (log + v.ln_1p()), self.slope * (log + mean))
    }
    /// Horizontal perturbation relaxation time from terminal quadratic drag.
    /// The path uses undisturbed log wind and a constant fall speed. Only the
    /// normal component is attenuated. The source plate is not a wake model.
    fn normal(&self, vt: f64, n: usize) -> f64 {
        let tau = vt / 9.80665;
        let p = self.p;
        let f = |root: f64| {
            let s = root * root;
            let dz = vt * tau * s;
            let (air, along) = self.wind(dz);
            let back = tau * s * along;
            let a = deficit(
                p,
                back * self.cn,
                p.from_left_m - back * self.cs,
                p.above_ground_m + dz,
            );
            2. * root * (-s).exp() * air * self.cn * (1. - a)
        };
        // t/tau = root² resolves the sudden transition close to a roof edge.
        // The small remainder beyond exp(-25) is ignored.
        composite([0., 0.125, 0.25, 0.5, 1., 2., 3., 5.], n, f)
    }
}

/// Best's distribution is *liquid volume in air*, not volume passing a horizontal
/// gauge. Thus the denominator contains terminal speed and the numerator does
/// not. The integration range is 0.3 to 6 mm, as in the Zurich reference study.
fn ratio(p: Panel, speed: f64, angle: f64, intensity: f64, n: usize) -> f64 {
    let a = Approach::new(p, speed, angle);
    if speed <= 0. || intensity <= 0. || a.cn <= 1e-12 {
        return 0.;
    }
    let b = 1.30 * intensity.powf(0.232);
    let l = (0.3 / b).powf(2.25);
    let r = (6. / b).powf(2.25);
    // u=(D/b)^2.25-l, so f(D) dD is proportional to exp(-u) du.
    // The change u=x^2 improves resolution for small drops and heavy rain.
    let upper = (r - l).min(36.).sqrt();
    let integral = |g: &dyn Fn(f64) -> f64| {
        composite(
            [0., (0.35 * upper).min(0.5), (0.7 * upper).min(1.7), upper],
            n,
            |x| {
                let u = x * x;
                let d = b * (u + l).powf(1. / 2.25);
                let vt = 9.65 - 10.3 * (-0.6 * d).exp();
                2. * x * (-u).exp() * g(vt)
            },
        )
    };
    integral(&|v| a.normal(v, n)) / integral(&|v| v)
}
pub(super) fn amount(p: Panel, b: &Boundary, wind: f64, from: f64, rain: f64, seconds: f64) -> f64 {
    rain * b.deposition
        * ratio(
            p,
            wind * b.exposure,
            from - b.azimuth,
            rain * 3600. / seconds,
            1,
        )
}

/// The validation CSV contains the panel position explicitly, no project
/// offset. Increasing 'subdivisions' refines both independent integrals.
pub fn check(input: &std::path::Path, path: &std::path::Path) -> Result<()> {
    #[derive(Deserialize)]
    struct Interval {
        wind_ms: f64,
        wind_from_deg: f64,
        rain_mm: f64,
        azimuth: f64,
        exposure: f64,
        deposition: f64,
        seconds: f64,
        width_m: f64,
        height_m: f64,
        from_left_m: f64,
        above_ground_m: f64,
        anemometer_m: f64,
        roughness_m: f64,
        subdivisions: usize,
    }
    let mut result = Vec::new();
    for row in csv::Reader::from_path(input)?.deserialize::<Interval>() {
        let r = row?;
        ensure!(
            (0. ..=170.).contains(&r.wind_ms)
                && (0. ..=360.).contains(&r.wind_from_deg)
                && (0. ..=1000.).contains(&r.rain_mm)
                && (0. ..=360.).contains(&r.azimuth)
                && (0. ..=10.).contains(&r.exposure)
                && (0. ..=10.).contains(&r.deposition)
                && (0.1..=86400.).contains(&r.seconds)
                && (1..=16).contains(&r.subdivisions),
            "Ungültige Wetterdaten oder Unterteilungen in Zeile {}",
            result.len() + 2
        );
        let p = Panel {
            width_m: r.width_m,
            height_m: r.height_m,
            from_left_m: r.from_left_m,
            above_ground_m: r.above_ground_m,
            anemometer_m: r.anemometer_m,
            roughness_m: r.roughness_m,
            ..Panel::default()
        };
        p.validate()?;
        let amount = if r.subdivisions == 1 {
            let mut b = Boundary::new(Kind::Outdoor);
            b.rain_panel = Some(p);
            b.deposition = r.deposition;
            b.exposure = r.exposure;
            b.azimuth = r.azimuth;
            super::facade_rain(&b, r.wind_ms, r.wind_from_deg, r.rain_mm, r.seconds)
        } else {
            r.rain_mm
                * r.deposition
                * ratio(
                    p,
                    r.wind_ms * r.exposure,
                    r.wind_from_deg - r.azimuth,
                    r.rain_mm * 3600. / r.seconds,
                    r.subdivisions,
                )
        };
        ensure!(amount.is_finite() && amount >= 0., "Ungültiges Ergebnis");
        result.push(amount);
    }
    ensure!(!result.is_empty(), "Regenreihe ist leer");
    let mut out = csv::Writer::from_path(path)?;
    out.write_record(["wdr_mm"])?;
    for v in result {
        out.serialize([v])?;
    }
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flux_symmetry_and_limits() {
        let mut p = Panel {
            roughness_m: 0.,
            width_m: 2.,
            height_m: 2.17,
            above_ground_m: 1.,
            from_left_m: 1.,
            ..Panel::default()
        };
        assert!((deficit(p, 1e-10, 1., 1.) - 1.).abs() < 1e-9);
        assert!(deficit(p, 1e-10, 1., 2.25) < 1e-8);
        let square = Panel { height_m: 1., ..p };
        assert!((deficit(square, 1., 1., 0.) - 1. / 3.).abs() < 1e-14);
        assert_eq!(ratio(p, 2., 90., 10., 1), 0.);
        assert_eq!(ratio(p, 3., 0., 0., 1), 0.);
        assert_eq!(ratio(p, 0., 0., 10., 1), 0.);
        p.from_left_m = 0.15;
        let a = ratio(p, 3., 40., 1., 1);
        let b = ratio(
            Panel {
                from_left_m: 1.85,
                ..p
            },
            3.,
            -40.,
            1.,
            1,
        );
        let c = ratio(p, 3., -40., 1., 1);
        assert!(a > c && c > 0. && (a - b).abs() < 2.0e-15);
        let mut bc = Boundary::new(Kind::Outdoor);
        bc.rain_panel = Some(p);
        bc.azimuth = 270.;
        let f = |dt: f64| super::super::facade_rain(&bc, 3., 310., dt / 3600., dt);
        assert!((f(3600.) - 0.5 * a).abs() < 1e-12 && (f(3600.) - f(600.) * 6.).abs() < 1e-12);
    }
    #[test]
    fn check_quadrature() {
        for (u, r, phi, h, x) in [
            (0.8, 1., 35., 1.95, 0.2),
            (3., 10., -35., 0.6, 1.),
            (5., 40., 0., 2.014, 1.),
            (9., 72.6, 40., 1.5, 1.7),
        ] {
            let p = Panel {
                width_m: 2.,
                height_m: 2.17,
                above_ground_m: h,
                from_left_m: x,
                anemometer_m: 2.4,
                roughness_m: 0.49,
                ..Panel::default()
            };
            let a = ratio(p, u, phi, r, 1);
            let b = ratio(p, u, phi, r, 4);
            assert!((a - b).abs() < b * 0.0005, "{a} {b}");
        }
    }
    #[test]
    fn log_profile_mean_matches_trajectory() {
        let a = Approach::new(Panel::default(), 5., 0.);
        for dz in [1.0e-10, 0.01, 2., 50.] {
            let (q, v) = a.wind(dz);
            let m = composite([0., 1.], 16, |u| a.wind(dz * u).0);
            assert!(q >= v && (v - m).abs() < 5e-12);
        }
    }
}
