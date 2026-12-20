//! Mobile/immobile water. Total water and total sensible energy are the
//! global unknowns. One local implicit pressure-exchange equation is eliminated
//! for each cell. Nothing here mutates the history of the accepted state.
use super::*;
use crate::material::DualPore;
use serde_json::{Value, json};
impl Domain {
    pub(super) fn equilibrium_bound(&self, i: usize, total: f64) -> f64 {
        let c = &self.cells[i];
        let m = &self.materials[c.material];
        if let Some(l) = &m.spec.pore_lock {
            l.filled(total)
        } else if let Some(d) = m.spec.dual {
            d.bound((total - m.dry).max(0.))
        } else {
            m.spec.slow_fraction * total.min(c.hygroscopic_limit)
        }
    }
    pub(super) fn trial_bound(&self, y: &[f64], h: f64) -> Vec<f64> {
        if self.delayed.is_empty() {
            return vec![];
        }
        (0..self.cells.len())
            .map(|i| self.partition(i, y[2 * i], h).1)
            .collect()
    }
    pub(super) fn pore_partition(&self, i: usize, d: DualPore, total: f64, dt: f64) -> (f64, f64) {
        let m = &self.materials[self.cells[i].material];
        let max = m.wet - m.dry;
        let w = (total - m.dry).clamp(0., max);
        let old = self.delayed[i].get();
        let eq = d.bound(w);
        let inv = |b: f64| m.dry + d.mobile_inverse((w - b).max(0.));
        if dt <= 0. || (old - eq).abs() <= 2e-15 {
            return (inv(old), old);
        }
        let hours = if eq > old { d.uptake_h } else { d.release_h };
        let g = dt * m.exchange_capacity / (3600. * hours);
        // Restrict both storage capacities. Beyond them we return an inadmissible
        // mobile coordinate to bounds(), which forces step subdivision.
        // Equilibrium is always feasible. Near saturation the subtraction
        // w - (max - Bmax) can exceed B(w) by a few ulps.
        if !w.is_finite() || !old.is_finite() {
            return (f64::NAN, f64::NAN);
        }
        let lower = (d.bound(max) - (max - w)).max(0.).min(eq);
        let mut lo = old.min(eq).max(lower);
        let mut hi = old.max(eq).min(w);
        let mut b = old.clamp(lo, hi);
        // Shared scanning weight keeps both pressure curves consistent at equilibrium.
        // Fixed-point dependence of the weight is included in residual evaluation.
        for _ in 0..55 {
            let u = inv(b);
            let z = d.bound_inverse(b).clamp(0., max);
            let mix = if m.spec.adsorption.is_empty() {
                0.
            } else {
                m.scan(u, self.history[i].get())[1]
            };
            let (pm, dm) = m.pore_suction(u - m.dry, mix);
            let (pb, db) = m.pore_suction(z, mix);
            let r = b - old - g * (pb - pm);
            if r.abs() < 1e-13 * (1. + w) {
                return (u, b);
            }
            if r > 0. {
                hi = b;
            } else {
                lo = b;
            }
            if hi - lo < 1e-14 * (1. + w) {
                if b == w && r < 0. {
                    return (m.dry - 1., b);
                }
                if b <= lower && r > 0. {
                    return (m.wet + 1., b);
                }
                return (u, b);
            }
            let jac = 1. - g * (db / d.slope(z) + dm / (1. - d.slope(u - m.dry)));
            let next = b - r / jac;
            b = if next > lo && next < hi {
                next
            } else {
                0.5 * (lo + hi)
            };
        }
        (m.wet + 1., b)
    }
}
pub fn dual_audit() -> Result<Value> {
    let mut p = Project::demo()?;
    p.is_3d = false;
    p.layers.clear();
    p.zones.clear();
    p.gravity = false;
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.axes = [vec![0., 0.1], vec![0., 1.], vec![0., 1.]];
    p.cells = vec![Some(0)];
    p.materials = vec![crate::validation::pore_materials()?.remove(0)];
    let cfg = p.materials[0].dual.unwrap();
    let d = Domain::new(&p, false)?;
    let m = &d.materials[0];
    let mut state = d.initial(20., 53.);
    let loads = d.loads(None, 0., 0.);
    let total = state[0];
    let energy = state[1];
    let eq = cfg.bound(total);
    let mut worst = 0_f64;
    let mut error = 0_f64;
    let mut checks = vec![];
    let mut ok = true;
    // A Newton trial may cross saturation or the dry end. It must not panic
    // or mutate a bound storage value before line search accepts the step.
    for total_test in [
        m.dry - 1.,
        m.dry,
        m.wet - f64::EPSILON * m.wet,
        m.wet,
        m.wet * 1.1,
    ] {
        let q = d.delayed[0].get();
        let (u, b) = d.partition(0, total_test, 600.);
        ok &= u.is_finite() && b.is_finite() && d.delayed[0].get() == q;
    }
    for u in [0., 0.04, 1., 3., 5., 20., 100., 860.] {
        let b = cfg.bound(u);
        error = error
            .max((cfg.mobile_inverse(u - b) - u).abs())
            .max((cfg.bound_inverse(b) - u).abs());
    }
    for ratio in [0.55, 1.35] {
        d.reset_history(&state);
        let init = eq * ratio;
        d.delayed[0].set(init);
        let mut budget = Balance::default();
        let _ = d.step(&state, &loads, 1800.);
        ok &= d.delayed[0].get() == init;
        let hours = if ratio < 1. {
            cfg.uptake_h
        } else {
            cfg.release_h
        };
        // Independent bisection on the two inverse storage equations. In this
        // sealed sample the common state is evaluated on the main drying curve.
        let mut test = p.clone();
        test.materials[0].adsorption.clear();
        let t = Domain::new(&test, false)?;
        t.reset_history(&state);
        t.delayed[0].set(init);
        let (mut lo, mut hi) = (0., total);
        let sm = |b: f64| {
            let (mut a, mut c) = (0., m.wet);
            for _ in 0..60 {
                let v = 0.5 * (a + c);
                if v - cfg.bound(v) < total - b {
                    a = v
                } else {
                    c = v
                }
            }
            m.suction(0.5 * (a + c))
        };
        for _ in 0..64 {
            let b = (lo + hi) / 2.;
            let (mut a, mut c) = (0., m.wet);
            for _ in 0..60 {
                let z = 0.5 * (a + c);
                if cfg.bound(z) < b { a = z } else { c = z }
            }
            if b - init - 0.5 * m.exchange_capacity / hours * (m.suction(0.5 * (a + c)) - sm(b))
                > 0.
            {
                hi = b
            } else {
                lo = b
            }
        }
        t.advance(&mut state, &loads, 1800., &mut budget)?;
        let got = t.delayed[0].get();
        worst = worst.max((got - (lo + hi) / 2.).abs());
        ok &= (got - init) * (eq - got) > 0. && state[0] == total && state[1] == energy;
        let f = t.fields(&state)[0].1;
        ok &= f.bound == got && f.water == total && (f.t - 20.).abs() < 1e-10;
        let next = Domain::new(&test, false)?;
        next.transfer_history(&t);
        ok &= next.delayed[0].get() == got;
        checks.push(json!({"before":init,"after":got,"reference":(lo+hi)/2.,"equilibrium":eq,"mass_change":state[0]-total,"energy_change":state[1]-energy}));
    }
    // A fitted RH-law uses the local relative humidity even away from
    // either endpoint. Thermal capacity always includes both water pools.
    let tab = m.spec.thermal_table.as_ref().unwrap();
    let dry = crate::material::interpolate(&tab.dry, 20.);
    let wet = crate::material::interpolate(&tab.wet, 20.);
    let lambda = m.spec.lambda_at(20., total, 0.53);
    ok &= (lambda - (dry + (wet - dry) * 0.53 / 0.97)).abs() < 1e-13;
    ok &= (d.state_capacity(0, total) - (m.spec.density * m.spec.heat_capacity + 4180. * total))
        .abs()
        < 1e-8;
    let mut invalid = m.spec.clone();
    invalid.dynamic_tau = Some([11.6, 0.021]);
    ok &= invalid.validate().is_err();
    ok &= worst < 1e-10 && error < 1e-8;
    Ok(
        json!({"passed":ok,"summary":format!("Zwei Speicher · Austausch in beide Richtungen · Differenz zur Bisektion {worst:.2e} kg/m³"),"lambda_20C_53pct":lambda,"max_inverse_error":error,"cases":checks}),
    )
}
