//! Exact Kirchhoff transform for piecewise log-linear material tables.
//!
//! In one segment the code stores w = a + b log10(1+s), log10 K = c + d w.
//! Hence K = K0 ((1+s)/(1+s0))^m. The power need not be integral. Integrate
//! directly over [sa,sb] if two large prefix integrals nearly cancel. The
//! limiting case m = -1 is logarithmic, including near adjacent pressures.
use super::{Properties, interpolate};
use anyhow::{Result, ensure};
use std::f64::consts::LN_10;
#[path = "darcy.rs"]
pub(crate) mod darcy;

#[derive(Clone, Copy)]
struct Segment {
    s: f64,
    k: f64,
    exp: f64,
    area: f64,
    prefix: f64,
}
impl Segment {
    fn conductivity(&self, s: f64) -> f64 {
        if self.exp == 0. || s == self.s {
            return self.k;
        }
        self.k * (self.exp * ((s - self.s) / (1. + self.s)).ln_1p()).exp()
    }
    fn integral(&self, a: f64, b: f64) -> f64 {
        self.integral_from_k(a, b, self.conductivity(a))
    }
    fn integral_from_k(&self, a: f64, b: f64, ka: f64) -> f64 {
        if a == b {
            return 0.;
        }
        if self.exp == 0. {
            return self.k * (b - a);
        }
        let log_ratio = ((b - a) / (1. + a)).ln_1p();
        let x = (1. + self.exp) * log_ratio;
        // expm1(x)/x is positive, tends to 1 and is well-conditioned near zero.
        let phi = if x == 0. { 1. } else { x.exp_m1() / x };
        ka * ((1. + a) * log_ratio) * phi
    }
    fn evaluate(&self, s: f64) -> (f64, f64) {
        if self.exp == 0. || self.s == s {
            return (self.prefix + self.k * (s - self.s), self.k);
        }
        let u = ((s - self.s) / (1. + self.s)).ln_1p();
        let m = self.exp + 1.;
        let area = self.k * (1. + self.s) * if m == 0. { u } else { (m * u).exp_m1() / m };
        (self.prefix + area, self.k * (self.exp * u).exp())
    }
}
#[derive(Clone)]
pub(super) struct Curve(Vec<Segment>, std::sync::OnceLock<darcy::Table>);
impl Curve {
    pub(super) fn compile(mat: &Properties) -> Result<Self> {
        let mut knots = mat.spec.retention.iter().map(|z| z[0]).collect::<Vec<_>>();
        knots.extend(
            mat.spec
                .liquid
                .iter()
                .map(|k| interpolate(&mat.reverse, k[0])),
        );
        knots.sort_by(f64::total_cmp);
        knots.dedup();
        let mut table = Vec::<Segment>::with_capacity(knots.len());
        let mut sum = 0.;
        let mut lost = 0.;
        for v in knots {
            let s = (LN_10 * v).exp_m1();
            let w = interpolate(&mat.spec.retention, v);
            let k = mat.liquid(w);
            if let Some(last) = table.last_mut() {
                if s == last.s {
                    ensure!(
                        (k / last.k - 1.).abs() < 1e-8,
                        "Nicht auflösbare Knickstelle der Flüssigleitfähigkeit"
                    );
                    continue;
                }
                last.exp = (k / last.k).ln() / ((s - last.s) / (1. + last.s)).ln_1p();
                last.area = last.integral(last.s, s);
                ensure!(
                    last.area.is_finite() && last.area > 0. && last.exp.is_finite(),
                    "Ungültiges Leitfähigkeitsintegral für {}",
                    mat.spec.name
                );
                let add = last.area - lost;
                let next = sum + add;
                lost = (next - sum) - add;
                sum = next;
            }
            // Outside the tabulated range w is held at the endpoint.
            table.push(Segment {
                s,
                k,
                exp: 0.,
                area: 0.,
                prefix: sum,
            });
        }
        ensure!(
            table.len() >= 2 && table[0].s == 0.,
            "Leere Leitfähigkeitskurve"
        );
        Ok(Self(table, std::sync::OnceLock::new()))
    }
    fn index(&self, s: f64) -> usize {
        self.0.partition_point(|r| r.s <= s).saturating_sub(1)
    }
    pub(super) fn evaluate(&self, s: f64) -> (f64, f64) {
        if !s.is_finite() {
            return (f64::NAN, f64::NAN);
        }
        // In the saturated branch s = -p_liquid <= 0. K stays at Ksat.
        if s < 0. {
            let k = self.0[0].k;
            return (s * k, k);
        }
        self.0[self.index(s)].evaluate(s)
    }
    pub(super) fn mean(&self, a: f64, b: f64) -> f64 {
        if !a.is_finite() || !b.is_finite() {
            return f64::NAN;
        }
        let lo = a.min(b);
        let hi = a.max(b);
        if hi <= 0. {
            return self.0[0].k;
        }
        if lo < 0. {
            return (self.evaluate(hi).0 - lo * self.0[0].k) / (hi - lo);
        }
        let i = self.index(lo);
        let first = &self.0[i];
        if hi == lo {
            return first.conductivity(lo);
        }
        if i + 1 == self.0.len() || hi <= self.0[i + 1].s {
            return first.integral(lo, hi) / (hi - lo);
        }
        let j = self.index(hi);
        self.mean_at(lo, hi, i, j, first.conductivity(lo))
    }
    fn mean_at(&self, lo: f64, hi: f64, i: usize, j: usize, k0: f64) -> f64 {
        if i == j {
            return self.0[i].integral_from_k(lo, hi, k0) / (hi - lo);
        }
        let mut area = self.0[i].integral_from_k(lo, self.0[i + 1].s, k0)
            + self.0[j].integral(self.0[j].s, hi);
        if j > i + 1 {
            let diff = self.0[j].prefix - self.0[i + 1].prefix;
            if j - i <= 4 || diff < 1e-5 * self.0[j].prefix {
                area += self.0[i + 1..j].iter().map(|seg| seg.area).sum::<f64>();
            } else {
                area += diff;
            }
        }
        area / (hi - lo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Project;
    #[test]
    fn exact_saturated_endpoint_on_a_flat_aac_retention() -> Result<()> {
        let w = 128.01000000000002;
        let mut m = Project::demo()?.materials[0].clone();
        m.retention = vec![[0., w], [0.6193310480660946, 128.009559312], [10., 0.]];
        m.liquid = vec![[0., -27.], [128.007, -10.9467], [w, -10.9465]];
        let props = Properties::new(m, false)?;
        assert_eq!(props.suction(w), 0.);
        assert_eq!(props.potential(0.), 0.);
        assert_eq!(props.potential_derivative(0.).1, props.liquid(w));
        Ok(())
    }

    #[test]
    fn crosses_both_families_of_break_points() -> Result<()> {
        let mut m = Project::demo()?.materials[0].clone();
        m.retention = vec![
            [0., 160.],
            [2., 150.],
            [3.1, 140.],
            [3.9, 75.],
            [7., 42.],
            [11., 0.],
        ];
        m.liquid = vec![
            [0., -23.],
            [39., -21.],
            [65., -13.],
            [75., -9.],
            [105., -11.],
            [160., -7.],
        ];
        let props = Properties::new(m, false)?;
        let c = Curve::compile(&props)?;
        let mut peak = 0.0_f64;
        for i in 0..=700 {
            let a = 10f64.powf(11.25 * i as f64 / 700.) - 1.;
            let k = props.liquid(props.storage(a));
            let (f, d) = c.evaluate(a);
            peak = peak.max((d / k - 1.).abs());
            for b in [
                a,
                a + f64::EPSILON * a,
                a + 0.001,
                a + 0.01 * a,
                1.3 * a + 1.,
            ] {
                let middle = a + 0.5 * (b - a);
                let flux = c.mean(a, b) * (b - a);
                let sum = c.mean(a, middle) * (middle - a) + c.mean(middle, b) * (b - middle);
                assert!(flux >= 0. && (flux - sum).abs() <= 1e-10 * flux);
                if flux > 1e-6 * f {
                    let reference = c.evaluate(b).0 - f;
                    assert!((flux - reference).abs() < 2e-9 * flux);
                }
            }
        }
        assert!(peak < 1e-10);
        Ok(())
    }
    #[test]
    fn small_intervals_in_tail_remain_conductive() -> Result<()> {
        let mut m = Project::demo()?.materials[0].clone();
        m.retention = vec![[0., 100.], [10., 0.]];
        m.liquid = vec![
            [0., -55.],
            [30., -55.],
            [33., -55.],
            [45., -55.],
            [50., -55.],
            [51., -55.],
            [56., -55.],
            [65., -55.],
            [74., -55.],
            [75., -5.],
            [100., -5.],
        ];
        let c = Curve::compile(&Properties::new(m, false)?)?;
        let (a, b) = (2.0e3, 5.0e8);
        assert_eq!(c.evaluate(b).0 - c.evaluate(a).0, 0.);
        assert!((c.mean(a, b) / 1e-55 - 1.).abs() < 1e-10);
        Ok(())
    }
}
