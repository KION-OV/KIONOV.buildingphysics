//! Rate-independent sorption. Four generalized play elements share measured
//! adsorption/desorption limits. The scalar projection of each element carries
//! the return-point memory. Trial evaluations never change the accepted state.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::f64::consts::LN_10;

/// Additional heat of sorption relative to liquid water, J/kg.
/// Constant below 'full' and linearly reduced to zero by 'end' [kg/m³].
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub extra: f64,
    pub full: f64,
    pub end: f64,
}
impl Binding {
    fn q(self, w: f64) -> f64 {
        self.extra * ((self.end - w) / (self.end - self.full)).clamp(0., 1.)
    }
    pub fn bound_energy(self, w: f64) -> f64 {
        let u = w.clamp(0., self.end);
        self.extra * (u - 0.5 * (u - self.full).max(0.).powi(2) / (self.end - self.full))
    }
    fn shift(self, t: f64, w: f64) -> f64 {
        1000. * self.q(w) * (20. - t) / 293.15
    }
    fn validate(self, s: &Spec) -> Result<()> {
        ensure!(
            self.extra > 0.
                && self.extra <= 1e6
                && self.full > 0.
                && self.end > self.full
                && self.end <= s.knots.last().unwrap()[1]
                && s.knots[0][1] == 0.
                && s.knots.last().unwrap()[0] == 0.
                && s.previous.is_none_or(|[t, _]| t <= 40.),
            "Ungültiger Bereich für Bindungswärme"
        );
        // Every scanning slope dw/dx is bounded by the steeper primary branch.
        // For T <= 20 the added term reinforces monotonicity. Check the
        // adverse case at +40 °C analytically on the taper.
        for pair in s.knots.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a[1] >= self.end || b[2] <= self.full {
                continue;
            }
            let slope = (b[1] - a[1]).max(b[2] - a[2]) / (b[0] - a[0]);
            ensure!(
                1000. * self.extra * (20. / 293.15) * slope / (self.end - self.full)
                    < LN_10 * 10f64.powf(-b[0]),
                "Bindungswärme verletzt die Monotonie der Speicherfunktion"
            );
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    // Dry to wet: -log10(1+suction in Pa), adsorption, desorption [kg/m³].
    pub knots: Vec<[f64; 3]>,
    pub shares: [f64; 4],
    pub seed: f64, // 0 adsorption, 1 desorption at the first state
    #[serde(default)]
    pub previous: Option<[f64; 2]>, // storage T [°C], RH fraction
    #[serde(default)]
    pub freeze: bool,
    // Optional direct delta(total water) instead of delta(reference moisture).
    #[serde(default)]
    pub vapor_by_water: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<Binding>,
}
impl Spec {
    pub fn validate(&self, reference: &[[f64; 2]]) -> Result<()> {
        ensure!(
            self.knots.len() >= 2
                && self.knots.iter().flatten().all(|v| v.is_finite())
                && self
                    .knots
                    .windows(2)
                    .all(|p| (0..3).all(|j| p[0][j] < p[1][j]))
                && self.knots.iter().all(|p| p[1] <= p[2])
                && (0. ..=1.).contains(&self.seed)
                && self.shares.iter().all(|v| (0.01..=1.).contains(v))
                && self
                    .previous
                    .is_none_or(|[t, r]| (-65. ..=85.).contains(&t) && r > 0. && r <= 1.),
            "Ungültige Speicherhülle oder Vorgeschichte"
        );
        if let Some(b) = self.binding {
            b.validate(self)?;
        }
        for (k, v) in [
            (self.knots[0], reference[reference.len() - 1]),
            (*self.knots.last().unwrap(), reference[0]),
        ] {
            ensure!(
                k[0] == -v[0] && k[1] == v[1] && k[2] == v[1],
                "Endpunkte von Hülle und Retention stimmen nicht überein"
            );
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    q: [f64; 4],
    mix: f64,
    pub w: f64,
    x: f64,
    sign: i8,
    pub turns: usize,
    pub last_reversal: Option<[f64; 2]>, // x, w
}

#[derive(Clone)]
pub struct Curve {
    nodes: Vec<[f64; 4]>,
    pub binding: Option<Binding>,
    shares: [f64; 4],
    freeze: bool,
    seed: f64,
    previous: Option<[f64; 2]>,
}
impl Curve {
    pub fn new(s: &Spec) -> Self {
        let mut r = 0.;
        let mut nodes = Vec::<[f64; 4]>::with_capacity(s.knots.len());
        for &[x, a, d] in &s.knots {
            if let Some(p) = nodes.last() {
                r += (a - p[1]).min(d - p[2]);
            }
            nodes.push([x, a, d, r]);
        }
        Self {
            nodes,
            binding: s.binding,
            shares: s.shares,
            freeze: s.freeze,
            seed: s.seed,
            previous: s.previous,
        }
    }
    fn at(&self, x: f64) -> [f64; 4] {
        let hi = self.nodes.partition_point(|p| p[0] < x);
        if hi == 0 {
            return self.nodes[0];
        }
        if hi == self.nodes.len() {
            return self.nodes[hi - 1];
        }
        let (a, b) = (self.nodes[hi - 1], self.nodes[hi]);
        Self::lerp(a, b, (x - a[0]) / (b[0] - a[0]))
    }
    fn lerp(a: [f64; 4], b: [f64; 4], u: f64) -> [f64; 4] {
        std::array::from_fn(|j| a[j] + u * (b[j] - a[j]))
    }
    #[inline]
    fn mass(&self, p: [f64; 4], old: State) -> f64 {
        if self.freeze {
            return p[1] + old.mix * (p[2] - p[1]);
        }
        let mut sum = 0.;
        for j in 0..4 {
            sum += (old.q[j] + self.shares[j] * p[3]).max(p[1]).min(p[2]);
        }
        0.25 * sum
    }
    fn single(&self, p: [f64; 4], f: f64) -> State {
        let w = p[1] + f * (p[2] - p[1]);
        State {
            w,
            x: p[0],
            mix: f,
            q: self.shares.map(|b| w - b * p[3]),
            ..Default::default()
        }
    }
    pub fn heat(&self, w: f64) -> f64 {
        self.binding.map_or(0., |b| b.bound_energy(w))
    }
    pub fn physical(&self, s: f64, t: f64, w: f64) -> f64 {
        s + self.binding.map_or(0., |b| b.shift(t, w))
    }
    // Invert the temperature shift for a given history without advancing it.
    fn reference_x(&self, s: f64, t: f64, mass: impl Fn([f64; 4]) -> f64) -> f64 {
        if self.binding.is_none() || t == 20. {
            return -s.ln_1p() / LN_10;
        }
        let (mut lo, mut hi) = (self.nodes[0][0], 0.);
        for _ in 0..60 {
            let x = (lo + hi) * 0.5;
            if self.physical((-x * LN_10).exp_m1(), t, mass(self.at(x))) > s {
                lo = x
            } else {
                hi = x
            }
        }
        (lo + hi) * 0.5
    }
    pub fn start_at(&self, suction: f64, temp: f64) -> State {
        let primary = |x| self.single(x, self.seed);
        let Some([t, rh]) = self.previous else {
            return primary(self.at(self.reference_x(suction, temp, |p| primary(p).w)));
        };
        let prev =
            self.at(self.reference_x(-461500. * (t + 273.15) * rh.ln(), t, |p| primary(p).w));
        let before = primary(prev);
        let projection = |p: [f64; 4]| -> [f64; 4] {
            std::array::from_fn(|i| (before.q[i] + self.shares[i] * p[3]).max(p[1]).min(p[2]))
        };
        let p =
            self.at(self.reference_x(suction, temp, |p| projection(p).iter().sum::<f64>() * 0.25));
        let q = projection(p);
        let w = q.iter().sum::<f64>() * 0.25;
        let mix = if p[2] - p[1] > 1e-14 {
            ((w - p[1]) / (p[2] - p[1])).clamp(0., 1.)
        } else {
            self.seed
        };
        State {
            q: std::array::from_fn(|j| q[j] - self.shares[j] * p[3]),
            mix,
            w,
            x: p[0],
            sign: if p[0] > prev[0] {
                1
            } else if p[0] < prev[0] {
                -1
            } else {
                0
            },
            ..Default::default()
        }
    }
    // A restart from w alone does not determine the path. Explicitly reset
    // to the chosen constant envelope fraction. Snapshots transfer q instead.
    pub fn reset_mass(&self, w: f64) -> State {
        let old = State {
            mix: self.seed,
            ..Default::default()
        };
        let mut copy = self.clone();
        copy.freeze = true;
        self.single(copy.inverse(w, old), self.seed)
    }
    // Solve the monotone piecewise linear storage map at fixed history.
    // First bracket by tabulated knots. Slopes change only at play contacts.
    fn inverse(&self, w: f64, old: State) -> [f64; 4] {
        let hi = self.nodes.partition_point(|&p| self.mass(p, old) < w);
        if hi == 0 {
            return self.nodes[0];
        }
        if hi == self.nodes.len() {
            return self.nodes[hi - 1];
        }
        let (a, b) = (self.nodes[hi - 1], self.nodes[hi]);
        let (ma, mb) = (self.mass(a, old), self.mass(b, old));
        let mut u = ((w - ma) / (mb - ma)).clamp(0., 1.);
        let (mut lo, mut high) = (0., 1.);
        for _ in 0..48 {
            let p = Self::lerp(a, b, u);
            let e = self.mass(p, old) - w;
            if self.freeze || e.abs() <= 1e-13 * w.abs().max(1.) {
                return p;
            }
            if e > 0. {
                high = u
            } else {
                lo = u
            }
            let mut slope = 0.;
            for j in 0..4 {
                let free = old.q[j] + self.shares[j] * p[3];
                slope += if free < p[1] {
                    b[1] - a[1]
                } else if free > p[2] {
                    b[2] - a[2]
                } else {
                    self.shares[j] * (b[3] - a[3])
                };
            }
            let next = u - 4. * e / slope;
            u = if next > lo && next < high {
                next
            } else {
                (lo + high) * 0.5
            };
        }
        Self::lerp(a, b, u)
    }
    pub fn suction(&self, w: f64, old: State) -> f64 {
        let x = if old.w == w {
            old.x
        } else {
            self.inverse(w, old)[0]
        };
        (-x * LN_10).exp_m1().max(0.)
    }
    pub fn commit(&self, w: f64, mut old: State) -> State {
        if old.w == w {
            return old;
        }
        let p = self.inverse(w, old);
        if !self.freeze {
            for j in 0..4 {
                let r = self.shares[j] * p[3];
                old.q[j] = (old.q[j] + r).max(p[1]).min(p[2]) - r;
            }
        }
        if (w - old.w).abs() > 1e-10 {
            let direction = if w > old.w { 1 } else { -1 };
            if old.sign == -direction {
                old.turns += 1;
                old.last_reversal = Some([old.x, old.w]);
            }
            old.sign = direction;
        }
        old.w = w;
        old.x = p[0];
        old
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathTest {
    spec: Spec,
    exposure: Vec<[f64; 2]>,
}

pub fn experiment(path: &std::path::Path) -> Result<serde_json::Value> {
    let test: PathTest = serde_json::from_slice(&std::fs::read(path)?)?;
    let s = &test.spec;
    ensure!(
        s.knots.len() >= 2 && !test.exposure.is_empty(),
        "Leerer Versuch"
    );
    let endpoints = [*s.knots.last().unwrap(), s.knots[0]].map(|r| [-r[0], r[1]]);
    s.validate(&endpoints)?;
    let c = Curve::new(s);
    let mut mem = State::default();
    let mut rows = Vec::new();
    for (i, &[t, r]) in test.exposure.iter().enumerate() {
        ensure!(
            r > 0. && r <= 1. && (-65. ..=85.).contains(&t),
            "Unzulässige Klimastufe"
        );
        let p = -461500. * (t + 273.15) * r.ln();
        ensure!(
            s.binding.is_none() || t <= 40.,
            "Außerhalb des Temperaturbereichs der Isostere"
        );
        let x = if i == 0 {
            mem = c.start_at(p, t);
            mem.x
        } else {
            c.reference_x(p, t, |pt| c.mass(pt, mem))
        };
        ensure!(
            x >= s.knots[0][0] - 1e-10 && x <= s.knots.last().unwrap()[0] + 1e-10,
            "Messstufe außerhalb der Kennlinie"
        );
        let pt = c.at(x);
        let w = if i == 0 { mem.w } else { c.mass(pt, mem) };
        let check = c.physical(c.suction(w, mem), t, w);
        ensure!(
            (check.ln_1p() - p.ln_1p()).abs() < 1e-7,
            "Inverse Speicherfunktion unstetig"
        );
        mem = c.commit(w, mem);
        rows.push(serde_json::json!({"t":t,"rh":r,"w":w,"a":pt[1],"d":pt[2],"turns":mem.turns}));
    }
    Ok(serde_json::json!({"rows":rows}))
}

pub fn audit() -> Result<serde_json::Value> {
    let spec = Spec {
        knots: vec![
            [-10., 0., 0.],
            [-8., 2., 4.],
            [-7., 6., 8.],
            [-5., 12., 16.],
            [0., 32., 32.],
        ],
        shares: [0.125, 0.375, 0.625, 0.875],
        seed: 0.,
        previous: None,
        freeze: false,
        vapor_by_water: false,
        binding: None,
    };
    spec.validate(&[[0., 32.], [10., 0.]])?;
    let c = Curve::new(&spec);
    let from = |x: f64| (-x * LN_10).exp_m1();
    let mut h = c.start_at(from(-10.), 20.);
    let mut err = 0_f64;
    let mut seq = vec![];
    for x in [
        -8.2, -6., -7.7, -6.5, -7.2, -6.5, -7.7, -6., -4., -2., -7., -9., -10.,
    ] {
        let w = c.mass(c.at(x), h);
        let q = c.suction(w, h);
        err = err.max((x + q.ln_1p() / LN_10).abs());
        h = c.commit(w, h);
        seq.push(h);
    }
    let distance = |x: State, y: State| {
        std::iter::once((x.w - y.w).abs())
            .chain(x.q.iter().zip(y.q).map(|(a, b)| (a - b).abs()))
            .fold(0., f64::max)
    };
    let mut closure = 0_f64;
    for (i, j) in [(1, 7), (2, 6), (3, 5)] {
        closure = closure.max(distance(seq[i], seq[j]));
    }
    let mut jump = seq[4];
    for x in [-6.9, -6.4, -5.7, -4.] {
        jump = c.commit(c.mass(c.at(x), jump), jump);
    }
    let wipe = distance(jump, seq[8]);
    let mut h = c.start_at(from(-10.), 20.);
    let mut limit = 0_f64;
    for dir in [1, -1] {
        for j in 0..=1000 {
            let x = if dir == 1 {
                -10. + j as f64 / 100.
            } else {
                -(j as f64) / 100.
            };
            let p = c.at(x);
            let w = c.mass(p, h);
            limit = limit.max((w - p[if dir == 1 { 1 } else { 2 }]).abs());
            h = c.commit(w, h);
        }
    }
    let mut random = 1234_u64;
    for _ in 0..5000 {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        let x = -10. * (random >> 11) as f64 / ((1_u64 << 53) as f64);
        let w = c.mass(c.at(x), h);
        err = err.max((x + c.suction(w, h).ln_1p() / LN_10).abs());
        h = c.commit(w, h);
    }
    Ok(
        serde_json::json!({"passed":err<1e-8 && closure<1e-9 && wipe<1e-9 && limit<1e-9 && seq[8].turns>=6,
        "max_inverse_log_pressure":err,"nested_closure":closure,"wipe_out":wipe,"primary_limits":limit,"turns":seq[8].turns}),
    )
}
