//! Liquid-only, steady half-cell transfer including gravity.
//!
//! Coordinate u is distance divided by length, positive from A to B.
//! At fixed temperature: F = j L = K(s) (ds/du - H), H = rho g dz.
//! For increasing suction s, 1 = integral K/(F+HK) ds. If endpoints
//! coincide we take the constant state. Reverse both orientation and H
//! for decreasing s. This is the Darcian mean, not the horizontal
//! Kirchhoff mean multiplied by a hydraulic head difference.
//!
//! The derivative at the right boundary follows by implicit differentiation,
//! dF/ds_b = (K_b/(F+HK_b)) / integral K/(F+HK)^2 ds. In particular it
//! is non-negative even above a very steep retention front. Only the local
//! isothermal liquid subproblem is stationary. The cell water and enthalpy
//! budgets, temperature and vapour transfer remain fully transient.
use super::{Curve, Segment};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::path::Path;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{material::Properties, project::Project};

    // K(s) = k0/(1+s) => 1+s_b = (1+s_a) exp(r) + H exprel(r),
    // r = jL/k0. This analytic pressure profile is independent of the
    // quadrature, the shifted root and the interpolation implementation.
    fn example() -> Result<Properties> {
        let mut m = Project::demo()?.materials[0].clone();
        m.retention = vec![[0., 160.], [3., 120.], [12., 0.]];
        m.liquid = vec![[0., -20.], [120., -11.], [160., -8.]];
        Properties::new(m, false)
    }
    #[test]
    fn exact_power_profile_both_directions() -> Result<()> {
        let m = example()?;
        let c = m.primitive.as_ref().unwrap();
        for a in [0_f64, 17., 200., 20000., 2e7] {
            for h in [-981., -50., 2., 49.05, 1400.] {
                for r in [-8_f64, -1.3, -0.01, -1e-5, 1e-5, 0.011, 0.23, 2., 5.] {
                    let b = a + (1. + a) * r.exp_m1() + h * (r.exp_m1() / r);
                    if b < 0. {
                        continue;
                    }
                    let (q, slope) = c.darcy(a, b, h);
                    let (rev, ds) = c.darcy(b, a, -h);
                    let exact = r * 1e-8;
                    assert!(
                        (q - exact).abs() <= 5e-8 * exact.abs() + 2e-21,
                        "a={a} b={b} h={h} r={r} F={q}"
                    );
                    assert_eq!(rev, -q);
                    assert!(slope >= 0. && ds >= 0.);
                    if r.abs() >= 0.01 {
                        let grad = (1. + a) * r.exp() + h * (r * r.exp() - r.exp_m1()) / (r * r);
                        assert!(
                            (slope * grad / 1e-8 - 1.).abs() < 1e-5,
                            "slope={slope}, expected {} h={h} a={a} b={b}",
                            1e-8 / grad
                        );
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn hydrostatic_null_uniform_state_and_reciprocity() -> Result<()> {
        let m = example()?;
        for s in [0., 1., 100., 1e8] {
            for h in [1., 50., 500.] {
                let (q, g) = m.vertical_transfer(s, s + h, h);
                assert_eq!(q, 0.);
                assert!(g > 0.);
                let (j, deriv) = m.vertical_transfer(s, s, h);
                let ka = 1e-8 / (1. + s);
                assert!((j / (-ka * h) - 1.).abs() < 1e-12);
                let x = -h / (1. + s);
                assert!((deriv / (ka * x / x.exp_m1()) - 1.).abs() < 1e-12);
            }
        }
        Ok(())
    }

    #[test]
    fn nonmonotone_table_stays_in_physical_interval() -> Result<()> {
        let mut m = Project::demo()?.materials[0].clone();
        m.retention = vec![[0., 160.], [9., 0.]];
        m.liquid = vec![[0., -22.], [66., -9.], [120., -16.], [160., -12.]];
        let props = Properties::new(m, false)?;
        for h in [-981., -35., 3., 100., 800.] {
            let mut last = f64::NEG_INFINITY;
            for i in 0..=120 {
                let b = 10_f64.powf(i as f64 / 20.) - 1.;
                let (q, g) = props.vertical_transfer(18., b, h);
                assert!(g >= 0. && g.is_finite() && q.is_finite());
                assert!(q >= last - 1e-17, "h={h} b={b} q={q} previous={last}");
                last = q;
                assert!(q * (b - 18. - h) >= 0.);
                assert!(q.abs() <= 1.00001e-9 * (b - 18. - h).abs());
            }
        }
        Ok(())
    }
    #[test]
    fn decimal_inputs_survive_serde_roundtrip() {
        let s = [
            0.00012345678901234567,
            10.000001000000001,
            128.01000000000002,
            981.0000981000001,
            1e10 + 0.000001,
        ];
        assert_eq!(
            s,
            serde_json::from_slice::<[f64; 5]>(&serde_json::to_vec(&s).unwrap()).unwrap()
        );
    }
}

// Six-point Gauss-Legendre on [0,1] in log(1+s). Split wherever either
// log coordinate spans more than one, and refine near a pole at run time.
const GAUSS: [(f64, f64); 6] = [
    (0.033765242898423975, 0.08566224618958517),
    (0.16939530676686774, 0.1803807865240693),
    (0.38069040695840155, 0.23395696728634552),
    (0.6193095930415985, 0.23395696728634552),
    (0.8306046932331322, 0.1803807865240693),
    (0.966234757101576, 0.08566224618958517),
];

#[derive(Clone, Copy)]
struct Point {
    k: f64,
    weight: f64,
}
#[derive(Clone, Copy)]
struct Piece {
    a: f64,
    b: f64,
    ka: f64,
    kb: f64,
    m: f64,
    nodes: [Point; 6],
}
#[derive(Clone)]
pub(super) struct Table {
    parts: Vec<Piece>,
    index: Vec<usize>,
    square: Vec<f64>,
}
impl Segment {
    fn integral_k2(&self, a: f64, b: f64, k: f64) -> f64 {
        let squared = Self {
            k: self.k * self.k,
            exp: 2. * self.exp,
            ..*self
        };
        squared.integral_from_k(a, b, k * k)
    }
}
impl Table {
    pub(super) fn new(c: &Curve) -> Self {
        let mut parts = Vec::new();
        let mut index = Vec::with_capacity(c.0.len());
        for v in c.0.windows(2) {
            index.push(parts.len());
            Piece::append(&mut parts, &v[0], v[0].s, v[1].s, v[0].k, v[1].k);
        }
        index.push(parts.len());
        let square =
            c.0.windows(2)
                .map(|p| p[0].integral_k2(p[0].s, p[1].s, p[0].k))
                .collect();
        Self {
            parts,
            index,
            square,
        }
    }
}
#[derive(Clone, Copy)]
struct Trial {
    h: f64,
    extreme: f64,
    r: f64,
}
impl Trial {
    #[inline]
    fn denom(&self, k: f64) -> f64 {
        // Shift unknown by the limiting flux. This remains positive for
        // rising and falling profiles, including in the interior at extrema.
        self.r + (self.h * (k - self.extreme)).max(0.)
    }
}
#[derive(Default)]
struct Moments {
    length: f64,     // integral K/Y
    slope: f64,      // integral K/Y^2
    reciprocal: f64, // integral 1/Y
}
impl Piece {
    fn new(a: f64, b: f64, ka: f64, kb: f64, m: f64) -> Self {
        let u = ((b - a) / (1. + a)).ln_1p();
        let nodes = GAUSS.map(|(x, w)| Point {
            k: ka * (m * (u * x)).exp(),
            weight: w * ((1. + a) * u) * (u * x).exp(),
        });
        Self {
            a,
            b,
            ka,
            kb,
            m,
            nodes,
        }
    }
    fn append(dst: &mut Vec<Self>, seg: &Segment, a: f64, b: f64, ka: f64, kb: f64) {
        if b <= a {
            return;
        }
        let u = ((b - a) / (1. + a)).ln_1p();
        let count = (seg.exp.abs().max(1.) * u).ceil().max(1.) as usize;
        let (mut prev, mut k) = (a, ka);
        for i in 1..count {
            let x = (i as f64 / count as f64) * u;
            let s = (a + (1. + a) * x.exp_m1()).min(b);
            let next = ka * (seg.exp * x).exp();
            if s > prev && s < b {
                dst.push(Self::new(prev, s, k, next, seg.exp));
                prev = s;
                k = next;
            }
        }
        dst.push(Self::new(prev, b, k, kb, seg.exp));
    }
    #[inline]
    fn add(&self, trial: Trial, z: &mut Moments) {
        let y = trial.denom(self.ka);
        let v = trial.denom(self.kb);
        if y.max(v) > 2.0 * y.min(v) {
            self.refine(trial, z, y, v);
            return;
        }
        if self.ka == self.kb {
            let w = (self.b - self.a) / y;
            z.length += self.ka * w;
            z.slope += self.ka * w / y;
            z.reciprocal += w;
            return;
        }
        let mut l = 0.;
        let mut d = 0.;
        let mut j = 0.;
        for p in &self.nodes {
            let inv = 1. / trial.denom(p.k);
            let w = inv * p.weight;
            l += w * p.k;
            d += w * p.k * inv;
            j += w;
        }
        z.length += l;
        z.slope += d;
        z.reciprocal += j;
    }
    fn refine(&self, trial: Trial, z: &mut Moments, y: f64, v: f64) {
        let span = self.b - self.a;
        let mid = self.a + 0.5 * span;
        if mid == self.a
            || mid == self.b
            || (span <= 1e-8 * (1. + self.a) && (self.ka - self.kb).abs() <= 1e-8 * self.ka)
        {
            // Endpoint singularity. Integrate the linear denominator
            // analytically on the last interval, never sample its pole.
            let k = 0.5 * (self.ka + self.kb);
            let j = span * (v / y).ln() / (v - y);
            z.length += j * k;
            z.reciprocal += j;
            z.slope += k * span / (v * y);
            return;
        }
        let km = (self.ka * (self.m * ((mid - self.a) / (1. + self.a)).ln_1p()).exp())
            .clamp(self.ka.min(self.kb), self.ka.max(self.kb));
        Self::new(self.a, mid, self.ka, km, self.m).add(trial, z);
        Self::new(mid, self.b, km, self.kb, self.m).add(trial, z);
    }
}
fn bernoulli(x: f64) -> f64 {
    if x == 0. {
        1.
    } else if x > 700. {
        0.
    } else {
        x / x.exp_m1()
    }
}
impl Curve {
    pub(crate) fn darcy(&self, a: f64, b: f64, head: f64) -> (f64, f64) {
        if !a.is_finite() || !b.is_finite() || !head.is_finite() {
            return (f64::NAN, f64::NAN);
        }
        let (lo, hi, h, orient) = if b >= a {
            (a, b, head, 1.)
        } else {
            (b, a, -head, -1.)
        };
        // Liquid pressure is positive on s < 0. The integral on that
        // part of the interval is analytic and uses constant Ksat. Never
        // take a logarithm of the signed pressure.
        if hi <= 0. && (hi < 0. || lo < 0.) {
            let k = self.0[0].k;
            return (k * (b - a - head), k);
        }
        let d = hi - lo;
        let dry_start = lo.max(0.);
        let flooded = dry_start - lo;
        let i = self.index(dry_start);
        let first = &self.0[i];
        let k0 = first.conductivity(dry_start);
        if d == 0. {
            // Linearised Gardner law at a uniform state.
            let slope = k0 * bernoulli(head * first.exp / (1. + a));
            return (-head * k0, slope);
        }
        let j = self.index(hi);
        let last = &self.0[j];
        let k1 = last.conductivity(hi);
        let kb = if orient > 0. { k1 } else { k0 };
        let mean = if flooded > 0. {
            (self.mean_at(dry_start, hi, i, j, k0) * (hi - dry_start) + flooded * k0) / d
        } else {
            self.mean_at(lo, hi, i, j, k0)
        };
        if !mean.is_finite() || mean <= 0. {
            return (f64::NAN, f64::NAN);
        }
        if h == 0. {
            return ((b - a) * mean, kb);
        }
        let mut low = k0.min(k1);
        let mut high = k0.max(k1);
        for k in &self.0[i + 1..j + 1] {
            low = low.min(k.k);
            high = high.max(k.k);
        }
        if low == high {
            return (low * (b - a - head), low);
        }
        // Rigorous small-variation shortcut. At the root, Y = F+hK lies
        // between I +/- |h| range(K), I = integral K ds, since
        // F = I - h integral_0^1 K(s(u)) du. The effective permeability
        // differs from its Kirchhoff mean by at most
        // |h| range(K)^2/(I-|h| range(K)) (covariance identity).
        let range = high - low;
        let total = mean * d;
        let pole = h.abs() * range;
        if pole < total && pole * range <= 2e-9 * mean * (total - pole) {
            let deriv = kb - head / (b - a) * (kb - mean);
            if deriv >= 0. {
                return ((b - a - head) * mean, deriv);
            }
        }
        // First correction in gravity. Exactly, mean-Keff =
        // h * average[(K-mean)(K-Keff)/Y]. Replacing Y by total
        // gives h*var(K)/total. The remainder is bounded by the
        // preceding bound times pole/total. Integrate K² analytically.
        if pole < total * 0.002 && pole * range * (pole / total) <= 2e-9 * mean * (total - pole) {
            let second = if i == j {
                first.integral_k2(dry_start, hi, k0)
            } else {
                let tab = self.1.get_or_init(|| Table::new(self));
                first.integral_k2(dry_start, self.0[i + 1].s, k0)
                    + last.integral_k2(last.s, hi, last.k)
                    + tab.square[i + 1..j].iter().sum::<f64>()
            };
            let variance = ((second + flooded * k0 * k0) / d - mean * mean).max(0.);
            let k = mean - h * variance / total;
            let diff = kb - mean;
            let derivative =
                k + (1. - h / d) * (diff - h / total * (diff * diff - variance * (1. + kb / mean)));
            if derivative >= 0. && k >= low && k <= high {
                return (k * (b - a - head), derivative);
            }
        }
        let mut ends = Vec::with_capacity(2);
        let inner = if i == j {
            Piece::append(&mut ends, first, dry_start, hi, k0, k1);
            &[][..]
        } else {
            let tab = self.1.get_or_init(|| Table::new(self));
            let right = self.0[i + 1];
            Piece::append(&mut ends, first, dry_start, right.s, k0, right.k);
            Piece::append(&mut ends, last, last.s, hi, last.k, k1);
            &tab.parts[tab.index[i + 1]..tab.index[j]]
        };
        let extreme = if h > 0. { low } else { high };
        let limit = h * extreme;
        let residual = |r| {
            let mut z = Moments::default();
            let trial = Trial { h, extreme, r };
            if flooded > 0. {
                let v = flooded / trial.denom(k0);
                z.length = k0 * v;
                z.slope = z.length / trial.denom(k0);
                z.reciprocal = v;
            }
            for p in &ends {
                p.add(trial, &mut z);
            }
            for p in inner {
                p.add(trial, &mut z);
            }
            z
        };
        let solution = |r: f64, z: Moments| {
            // Y = r + h*(K-K_ext). Near hydrostatic equilibrium use
            // the ratio of the two moments to avoid subtracting two
            // nearly identical fluxes. The null then holds exactly.
            let q = if (d - h).abs() < 0.05 * d {
                (d - h) * (z.length / z.reciprocal)
            } else {
                r - limit
            };
            let db = r + (h * (kb - extreme)).max(0.);
            let slope = (kb / db) / z.slope;
            (orient * q, slope)
        };
        // Relative tolerance applies only at the asymptote, where we
        // already know the flux to within this tolerance. Avoid a true
        // zero denominator if the distance to the pole underflows.
        let min = 2e-11 * limit.abs();
        let limiting = || {
            let seg = if orient > 0. { last } else { first };
            let derivative = if kb == extreme && b >= 0. {
                (-head * kb * seg.exp / (1. + b)).max(0.)
            } else {
                0.
            };
            (-orient * limit, derivative)
        };
        let mut upper = total;
        if upper <= min {
            return limiting();
        }
        let mut lower = (total - pole).max(min);
        if d > h && h > 0. {
            lower = lower.max(limit);
        }
        if h > d {
            upper = upper.min(d * extreme);
        }
        if lower >= upper {
            return solution(upper, residual(upper));
        }
        // Newton on the reciprocal of the integral (concave), with
        // a bracket throughout. Use a constant-K estimate first.
        let mut r = ((d - h) * mean + limit).clamp(lower, upper);
        for _ in 0..80 {
            let z = residual(r);
            let f = z.length - 1.;
            if f.abs() <= 5e-12 {
                return solution(r, z);
            }
            if f > 0. {
                lower = r;
            } else {
                if r <= min {
                    return limiting();
                }
                upper = r;
            }
            if upper - lower <= 2e-12 * r.max(limit.abs()) {
                return solution(r, z);
            }
            let next = r + (f * z.length) / z.slope;
            if next == r {
                return solution(r, z);
            }
            r = if next > lower && next < upper {
                next
            } else if f < 0. && next <= lower {
                lower
            } else {
                lower + 0.5 * (upper - lower)
            };
        }
        (f64::NAN, f64::NAN)
    }
}
pub(crate) fn audit(proj: &Path, pairs: &Path) -> Result<Value> {
    let p = crate::project::Project::read(proj)?;
    let rows: Vec<[f64; 3]> = serde_json::from_slice(&std::fs::read(pairs)?)?;
    ensure!(
        !rows.is_empty()
            && rows.len() <= 1_000_000
            && rows.iter().all(|[a, b, h]| (-1e7..=1e12).contains(a)
                && (-1e7..=1e12).contains(b)
                && h.abs() <= 1e7),
        "Ungültige Drücke in der Darcy-Prüfung"
    );
    let mut reports = Vec::new();
    for spec in p.materials {
        let m = crate::material::Properties::new(spec, false)?;
        if let Some(curve) = m.primitive.as_ref() {
            let mut result = Vec::new();
            for &[a, b, h] in &rows {
                let (q, db) = curve.darcy(a, b, h);
                ensure!(
                    q.is_finite() && db.is_finite() && db >= 0.,
                    "Ungültiger Flüssigstrom für {} bei {a}, {b}, {h}",
                    m.spec.name
                );
                result.push([
                    q,
                    db,
                    curve.mean(a, b) * (b - a - h),
                    curve.evaluate(a).1 * (b - a - h),
                ]);
            }
            reports.push(json!({"material":m.spec.name,"values":result}));
        } else {
            reports.push(Value::Null)
        }
    }
    Ok(
        json!({"pairs":rows,"columns":["jL","d_jL_d_s1","kirchhoff","left_cell"],"materials":reports}),
    )
}
