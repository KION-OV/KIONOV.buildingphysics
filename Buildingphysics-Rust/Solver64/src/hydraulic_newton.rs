//! Additional (opt-in) line-search path for steep moisture fronts.
//!
//! Retain w and H as conserved states. If a Newton proposal is poor,
//! follow the tangent in the monotone coordinate
//!     z(w) = w - a * integral_0^s(w) K(u) du.
//! Here a is the local diffusive stiffness scale (s/m²), not a new
//! material coefficient. The unit derivative in w regularizes dry tails.
//! This is an application of the parametrization idea of Brenner & Cancès
//! (doi:10.1137/16M1083414), not their convergence result for our coupled
//! system. Every candidate must improve the original residual. This map
//! never edits a committed state, adds water, or loosens any tolerance.
use super::*;

struct Coordinate<'a> {
    m: &'a Properties,
    scale: f64,
    w: f64,
    suction: f64,
    primitive: f64,
    derivative: f64,
}
impl<'a> Coordinate<'a> {
    fn new(m: &'a Properties, w: f64, scale: f64, positive: bool) -> Self {
        let at = if positive { w.next_up() } else { w.next_down() };
        let ds = m.pore_suction(at - m.dry, 0.).1;
        let suction = m.suction(w);
        Self {
            m,
            scale,
            w,
            suction,
            primitive: m.potential(suction),
            derivative: 1. - scale * m.liquid(w) * ds,
        }
    }
    fn delta(&self, w: f64) -> (f64, f64) {
        let (s, ds) = self.m.pore_suction(w - self.m.dry, 0.);
        let (p, k) = self.m.potential_derivative(s);
        let delta = self.m.potential_jump(self.suction, s, self.primitive, p);
        (w - self.w - self.scale * delta, 1. - self.scale * k * ds)
    }
    fn inverse(&self, step: f64) -> f64 {
        if step == 0. {
            return self.w;
        }
        let target = step * self.derivative;
        let (mut lo, mut hi) = if step > 0. {
            (self.w, self.m.wet)
        } else {
            (self.m.dry, self.w)
        };
        let mut y = (self.w + step).clamp(lo, hi);
        let mut best = (f64::INFINITY, self.w);
        for _ in 0..42 {
            let (z, slope) = self.delta(y);
            let f = z - target;
            if f.abs() < best.0 {
                best = (f.abs(), y);
            }
            if f.abs() <= 1e-10 * target.abs() + 1e-13
                && (f / slope).abs() <= 2e-12 * y.abs().max(1.)
            {
                return y;
            }
            if f < 0. {
                lo = y;
            } else {
                hi = y;
            }
            if lo >= hi {
                break;
            }
            let n = y - f / slope;
            if n == y {
                break;
            }
            y = if lo < n && n < hi { n } else { (lo + hi) * 0.5 };
        }
        best.1
    }
}
impl Domain {
    pub(super) fn curved_proposal(
        &self,
        guess: &[f64],
        linear: &[f64],
        dt: f64,
    ) -> Option<Vec<f64>> {
        if self.exact_diffusion.is_some() || self.freezing || !self.physics.faces {
            return None;
        }
        let mut next = None;
        for (i, c) in self.cells.iter().enumerate() {
            let j = 2 * i;
            let w = guess[j];
            let dw = linear[j] - w;
            let m = &self.materials[c.material];
            if dw.abs() <= 1e-9 * w.abs().max(1.)
                || !dw.is_finite()
                || !m.exact_primitive()
                || w < m.dry
                || w > m.wet
            {
                continue;
            }
            let t = self.temperature(i, &guess[j..]);
            let factor = self.transport(t).1;
            let scale = dt * factor * self.hydraulic_scale[i];
            let map = Coordinate::new(m, w, scale, dw > 0.);
            let alt = map.inverse(dw);
            if (linear[j] - alt).abs() <= 1e-13 * w.abs().max(1.) || !alt.is_finite() {
                continue;
            }
            let out = next.get_or_insert_with(|| linear.to_vec());
            // Transform the water increment in the conserved sensible
            // enthalpy at the current temperature. Keep the thermal
            // correction, not the spurious heat of the discarded water.
            out[j] = alt;
            out[j + 1] = linear[j + 1] + (alt - linear[j]) * CW * t / MEGA;
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table() -> Result<Properties> {
        let mut m = Project::demo()?.materials.remove(0);
        m.retention = vec![[0., 384.], [1., 379.], [4., 200.], [7.2, 32.], [10., 2.]];
        m.liquid = vec![
            [0., -37.],
            [23., -28.],
            [200., -17.],
            [300., -12.],
            [384., -7.],
        ];
        Properties::new(m, false)
    }
    #[test]
    fn invert_across_tabulation_knots_and_endpoint_clipping() -> Result<()> {
        let m = table()?;
        for a in [0., 1e4, 1e9, 1e12] {
            for w in [2., 4., 18., 32., 62., 200., 252.3, 380., 383.8, 384.] {
                let c = Coordinate::new(&m, w, a, true);
                let mut last = f64::NEG_INFINITY;
                for u in [2., 6., 27., 32., 175., 200., 300., 360., 380., 384.] {
                    let (z, d) = c.delta(u);
                    assert!(d >= 1. && z > last);
                    last = z;
                    let back = c.inverse(z / c.derivative);
                    assert!((back - u).abs() < 2e-6, "a={a} w={w} u={u} y={back} z={z}");
                }
                assert_eq!(c.inverse(1e30), m.wet);
                assert_eq!(c.inverse(-1e30), m.dry);
            }
        }
        Ok(())
    }
    #[test]
    fn water_path_transports_no_unintended_sensible_heat() -> Result<()> {
        let mut p = Project::demo()?;
        p.hydraulic_newton = true;
        p.materials[0] = table()?.spec;
        p.layers.clear();
        p.cells = vec![Some(0)];
        p.overrides.clear();
        p.contacts.clear();
        p.zones.clear();
        p.axes = [vec![0., 0.001], vec![0., 1.], vec![0., 1.]];
        let d = Domain::new(&p, false)?;
        let t = 26.;
        let old = [40., d.state_energy(0, t, 40.)];
        let linear = [500., d.state_energy(0, t, 500.)];
        let next = d.curved_proposal(&old, &linear, 3600.).unwrap();
        assert!(next[0] > 40. && next[0] <= 384.);
        assert!((d.temperature(0, &next) - t).abs() < 1e-10);
        Ok(())
    }
}
