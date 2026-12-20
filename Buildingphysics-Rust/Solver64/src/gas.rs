//! Enthalpy model for a stagnant gas control volume. Solid and air share
//! the same zero at 0 °C, condensed water and the same transport enthalpies.
use super::{CV, CW, LATENT, MEGA};
use crate::material::vapor_capacity;

#[inline]
pub(super) fn energy(capacity: f64, w: f64, t: f64) -> f64 {
    let v = w.min(vapor_capacity(t));
    ((capacity + CW * w) * t + v * (LATENT + (CV - CW) * t)) / MEGA
}

pub(super) fn temperature(capacity: f64, w: f64, enthalpy: f64) -> f64 {
    let h = MEGA * enthalpy;
    let all_vapor = (h - LATENT * w) / (capacity + CV * w);
    if w <= 0. || w <= vapor_capacity(all_vapor) {
        return all_vapor;
    }
    // Total water holds both phases. In this branch the enthalpy reference
    // stays identical on both sides of the dew point. Use a bracket for
    // robustness at the kink, even for trial iterates far from the solution.
    let mut lo = all_vapor.max(-90.);
    let mut hi = (h / (capacity + CW * w)).min(120.);
    if !(lo < hi && energy(capacity, w, lo) <= enthalpy && energy(capacity, w, hi) >= enthalpy) {
        return f64::NAN;
    }
    for _ in 0..55 {
        let t = 0.5 * (lo + hi);
        if energy(capacity, w, t) < enthalpy {
            lo = t;
        } else {
            hi = t;
        }
    }
    0.5 * (lo + hi)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        material::Material,
        project::{Boundary, Kind, Project},
        solver::{Balance, Domain},
    };
    use anyhow::Result;

    fn column(n: usize) -> Result<Project> {
        let mut p = Project::demo()?;
        p.is_3d = false;
        p.gravity = false;
        p.layers.clear();
        p.contacts.clear();
        p.materials = vec![Material::still_air(0, 12.5)];
        p.cells = vec![Some(0); n];
        p.axes = [
            crate::project::uniform(0.0125, n),
            vec![0., 1.],
            vec![0., 1.],
        ];
        p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
        Ok(p)
    }

    #[test]
    fn energy_inversion_across_dew_point() -> Result<()> {
        let d = Domain::new(&column(1)?, false)?;
        let mut s = d.initial(20., 50.);
        assert!((s[0] - 0.00864).abs() < 2e-5);
        let vapor = s[0];
        let h = s[1];
        for t in [-24., -5., 0., 5., 12.5, 20., 50., 80.] {
            for w in [
                0.,
                1e-8,
                0.008,
                0.03,
                0.2,
                1.3,
                25.,
                vapor_capacity(t),
                vapor_capacity(t) * 1.00001,
            ] {
                s[0] = w;
                s[1] = d.state_energy(0, t, w);
                let f = d.fields(&s)[0].1;
                assert!((f.t - t).abs() < 1e-9, "{t} {w} {f:?}");
                assert!((f.rh - 100. * (w / vapor_capacity(t)).min(1.)).abs() < 1e-8);
            }
        }
        let cold = d.state_energy(0, 0., vapor);
        let sensible = (1.204 * 1006. + vapor * CV) * 20.;
        assert!(
            ((h - cold) * MEGA - sensible - (vapor - vapor_capacity(0.)) * LATENT).abs() < 1e-6
        );
        Ok(())
    }

    #[test]
    fn sealed_air_cools_and_keeps_condensate_without_mass_loss() -> Result<()> {
        let mut p = column(4)?;
        p.boundaries[0] = Boundary::new(Kind::Indoor);
        p.boundaries[0].beta = 0.;
        p.boundaries[0].h = 10.;
        p.boundaries[0].t = 2.;
        let d = Domain::new(&p, false)?;
        let mut s = d.initial(20., 70.);
        let start = d.totals(&s);
        let mut b = Balance::default();
        for _ in 0..25 {
            d.advance(&mut s, &d.loads(None, 0., 0.), 60., &mut b)?;
        }
        let end = d.totals(&s);
        assert!(
            d.fields(&s)
                .iter()
                .all(|(_, f)| (f.t - 2.).abs() < 1e-4 && f.rh > 99.99)
        );
        assert!(s.chunks_exact(2).any(|s| s[0] > vapor_capacity(2.) + 0.001));
        assert!(b.mass.abs() < 1e-15 && (end[0] - start[0]).abs() < 1e-9);
        assert!(((end[1] - start[1] - b.heat_mj) * MEGA).abs() < 1e-3);
        Ok(())
    }
}
