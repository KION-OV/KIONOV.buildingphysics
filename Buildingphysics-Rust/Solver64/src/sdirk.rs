//! L-stable two-stage SDIRK in conservative variables (Alexander, 1977).
//! The two nonlinear solves use h=gamma*dt. The first flux is integrated
//! with weight dt-h, including the boundary film and all observation planes.
//! A trial that would extrapolate a reservoir beyond physical bounds is
//! discarded before any accepted history, meter or budget is touched.
use super::*;
use film::Film;
use std::borrow::Cow;

pub(super) const GAMMA: f64 = 1. - std::f64::consts::FRAC_1_SQRT_2;
#[derive(Debug)]
enum Reject {
    Bounds,
    Film,
    Nonlinear,
}

fn extrapolate_film(a: Film, b: Film, cap: f64, r: f64) -> Option<Film> {
    // Extrapolate the two conserved quantities, not the temperature.
    let m = a.mass + r * (b.mass - a.mass);
    if !(0. ..=cap).contains(&m) {
        return None;
    }
    let e = a.t * a.mass + r * (b.mass * b.t - a.mass * a.t);
    if m == 0. {
        return (e == 0.).then_some(Film { mass: 0., t: b.t });
    }
    let t = e / m;
    (-65. ..=85.).contains(&t).then_some(Film { mass: m, t })
}

impl Domain {
    fn set_film_state(&self, film: &[Film]) {
        debug_assert_eq!(film.len(), self.films.len());
        for (s, f) in self.films.iter().zip(film) {
            s.set(*f);
        }
    }

    fn sdirk_trial<'a>(
        &self,
        state: &mut Vec<f64>,
        dt: f64,
        budget: &mut Balance,
        at: &impl Fn(f64) -> Cow<'a, [Load]>,
    ) -> std::result::Result<(), Reject> {
        let h = GAMMA * dt;
        let weight = dt - h;
        let r = weight / h;
        // A nonzero algebraic pressure is not conserved moisture. Stay
        // with monotone Euler while the complementarity branch is active.
        if self.mixed_pressure
            && self
                .cells
                .iter()
                .enumerate()
                .any(|(i, c)| state[2 * i] > self.materials[c.material].wet)
        {
            return Err(Reject::Bounds);
        }
        let start = at(h);
        let (mid, mut first) = self
            .step_with_accuracy(state, &start, h, true)
            .ok_or(Reject::Nonlinear)?;
        if first.peak_liquid_pressure_pa > 0. {
            return Err(Reject::Bounds);
        }
        let base = state
            .iter()
            .zip(&mid)
            .map(|(&a, &b)| a + r * (b - a))
            .collect::<Vec<_>>();
        let safe = base.chunks_exact(2).enumerate().all(|(i, y)| {
            let m = &self.materials[self.cells[i].material];
            (m.dry..=m.wet).contains(&y[0]) && (-65. ..=85.).contains(&self.temperature(i, y))
        });
        if !safe {
            return Err(Reject::Bounds);
        }
        let film0: Vec<_> = self.films.iter().map(|x| x.get()).collect();
        let film1 = self.film_trial(&mid, &start, h);
        let predicted: Vec<_> = film0
            .iter()
            .zip(&film1)
            .zip(&self.faces)
            .map(|((&a, &b), face)| {
                extrapolate_film(a, b, self.conditions[face.bc].film_capacity, r)
            })
            .collect::<Option<_>>()
            .ok_or(Reject::Film)?;
        let finish = at(dt);
        self.set_film_state(&predicted);
        let result = self.step_with_accuracy(&base, &finish, h, true);
        self.set_film_state(&film0);
        let (end, mut last) = result.ok_or(Reject::Nonlinear)?;
        if last.peak_liquid_pressure_pa > 0. {
            return Err(Reject::Bounds);
        }

        // All acceptance checks are complete. Reconstruct the fluxes with
        // exactly the stock that each nonlinear stage saw, including its
        // own implicit interval h when the wet surface exhausts its supply.
        self.monitor_step(&mid, &start, h, Sample::StageOne(weight));
        self.accept_film(&film1, h, &mut first);
        self.set_film_state(&predicted);
        let film2 = self.film_trial(&end, &finish, h);
        self.monitor_step(&end, &finish, h, Sample::Second);
        self.accept_film(&film2, h, &mut last);
        budget.accumulate(first, weight);
        budget.accumulate(last, h);
        *state = end;
        Ok(())
    }

    pub(super) fn sdirk_at<'a>(
        &self,
        state: &mut Vec<f64>,
        dt: f64,
        budget: &mut Balance,
        at: impl Fn(f64) -> Cow<'a, [Load]>,
    ) -> Result<usize> {
        ensure!(
            !self.metered
                && self.kinetics.is_empty()
                && self.history.is_empty()
                && self.delayed.is_empty()
                && !self.freezing
                && self.cavity.is_none(),
            "Nicht unterstützter Speicher im SDIRK2-Verfahren."
        );
        let result = self.sdirk_trial(state, dt, budget, &at);
        let mut stats = self.iterations.get();
        match result {
            Ok(()) => stats.sdirk_steps += 1,
            Err(Reject::Film) => stats.sdirk_fallback_film += 1,
            Err(Reject::Bounds) => stats.sdirk_fallback_bounds += 1,
            Err(Reject::Nonlinear) => stats.sdirk_fallback_nonlinear += 1,
        }
        self.iterations.set(stats);
        if result.is_ok() {
            self.logged_step(convergence::Method::Sdirk2,dt,1);
            return Ok(1);
        }
        // Never clip the extrapolated solution. Redo the same interval
        // with two positive half-steps, sampling the air again at their
        // midpoints. Nonlinear cuts in advance_at are still allowed.
        if let Some(cache) = &self.previous_tangent {
            cache.take();
        }
        let half = 0.5 * dt;
        let n = self.advance_at(state, half, budget, &at)?;
        Ok(n + self.advance_at(state, half, budget, |s| at(half + s))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn slab() -> Result<Project> {
        let mut p = Project::demo()?;
        p.layers.clear();
        p.materials.truncate(1);
        p.is_3d = false;
        p.gravity = false;
        p.sdirk2 = true;
        p.component_balance = true;
        p.axes = [vec![0., 0.015], vec![0., 1.], vec![0., 1.]];
        p.cells = vec![Some(0)];
        p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
        p.flux_probes = vec![crate::project::FluxProbe {
            name: "x0".into(),
            under_coating: false,
            axis: 0,
            lo: [0.; 3],
            hi: [0., 1., 1.],
        }];
        let m = &mut p.materials[0];
        m.thermal_table = None;
        m.lambda_rh.clear();
        m.lambda_dry = 0.4;
        m.lambda_temperature_slope = 0.;
        m.lambda_slope = 0.;
        m.liquid = vec![[0., -50.], [1000., -50.]];
        m.vapor = Some(vec![[0., -50.], [1000., -50.]]);
        m.adsorption.clear();
        Ok(p)
    }
    #[test]
    fn sdirk_linear_air_ramp_and_wet_capacity() -> Result<()> {
        let mut p = slab()?;
        let m = &p.materials[0];
        let dry = m.density * m.heat_capacity;
        p.boundaries[0] = Boundary {
            h: 20.,
            beta: 0.,
            emissivity: 0.,
            ..Boundary::new(Kind::Indoor)
        };
        let duration = 3600.;
        let ramp = 12. / duration;
        let mut errors = vec![];
        for n in [8, 16, 32, 64] {
            let d = Domain::new(&p, false)?;
            let mut y = d.initial(20., 75.);
            let mut budget = Balance::default();
            let tau = (dry + 4180. * y[0]) * 0.015 * (1. / 20. + 0.0075 / 0.4);
            let exact = 5. + ramp * (duration - tau) + (15. + ramp * tau) * (-duration / tau).exp();
            let dt = duration / n as f64;
            for k in 0..n {
                d.sdirk_at(&mut y, dt, &mut budget, |s| {
                    let mut l = d.loads(None, 0., 0.);
                    l[0].t = 5. + ramp * (dt * k as f64 + s);
                    Cow::Owned(l)
                })?;
            }
            assert_eq!(d.solve_statistics().sdirk_steps, n);
            let err = (d.temperature(0, &y) - exact).abs();
            errors.push(err);
        }
        assert!(errors.windows(2).all(|p| p[0] / p[1] > 3.75), "{errors:?}");
        Ok(())
    }
    fn film_slab() -> Result<Project> {
        let mut p = slab()?;
        p.boundaries[0] = Boundary {
            h: 12.,
            beta: 2e-8,
            t: 20.,
            rh: 100.,
            film_capacity: 0.1,
            emissivity: 0.,
            ..Boundary::new(Kind::Outdoor)
        };
        Ok(p)
    }
    #[test]
    fn sdirk_film_mass_and_energy_extrapolate_together() {
        let a = Film { mass: 0.2, t: 5. };
        let b = Film { mass: 0.3, t: 10. };
        let c = extrapolate_film(a, b, 0.5, 2.).unwrap();
        assert!((c.mass - 0.4).abs() < 1e-14 && (c.t - 12.5).abs() < 1e-14);
        assert!(extrapolate_film(a, b, 0.35, 2.).is_none());
        assert!(extrapolate_film(b, a, 0.5, 4.).is_none());
    }
    #[test]
    fn sdirk_failed_second_solve_leaves_no_film_or_meter_history() -> Result<()> {
        let p = film_slab()?;
        let run = |broken: bool| -> Result<_> {
            let d = Domain::new(&p, false)?;
            let mut y = d.initial(20., 60.);
            let mut q = Balance::default();
            let at = |s: f64| {
                let mut l = d.loads(None, 0., 0.);
                l[0].incident = 0.00005;
                l[0].available = 0.00004;
                if s == 600. {
                    l[0].radiation = f64::NAN;
                }
                Cow::Owned(l)
            };
            if broken {
                assert_eq!(d.sdirk_at(&mut y, 600., &mut q, at)?, 2);
                assert_eq!(d.solve_statistics().sdirk_fallback_nonlinear, 1);
                assert_eq!(d.solve_statistics().attempts, 4);
            } else {
                for _ in 0..2 {
                    d.advance_at(&mut y, 300., &mut q, at)?;
                }
            }
            let h = d.heat_inventory(&y).unwrap();
            assert!((h.stored.film_kg - 0.024).abs() < 1e-8);
            Ok((
                y,
                d.flux_values(),
                serde_json::to_value(q)?,
                serde_json::to_value(h)?,
            ))
        };
        assert_eq!(run(true)?, run(false)?);
        Ok(())
    }
    #[test]
    fn sdirk_extrapolated_film_overflow_repeats_two_halves() -> Result<()> {
        let p = film_slab()?;
        let d = Domain::new(&p, false)?;
        let mut y = d.initial(20., 55.);
        let mut l = d.loads(None, 0., 0.);
        l[0].incident = 0.0004;
        l[0].available = 0.0003;
        let mut q = Balance::default();
        assert_eq!(d.sdirk_at(&mut y, 600., &mut q, |_| Cow::Borrowed(&l))?, 2);
        assert_eq!(d.solve_statistics().sdirk_fallback_film, 1);
        assert!((d.film_stock(0) - 0.1).abs() < 1e-10);
        assert!((q.rain_incident - 0.24).abs() < 1e-10 && (q.runoff - 0.14).abs() < 1e-10);
        let h = d.heat_inventory(&y).unwrap();
        let a = h.cumulative.total();
        assert!((a.drain_kg - 0.08).abs() < 1e-10 && (a.bypass_kg - 0.06).abs() < 1e-10);
        Ok(())
    }
    #[test]
    fn sdirk_single_history_only() -> Result<()> {
        let mut p = slab()?;
        p.time_control = Some(Default::default());
        assert!(Domain::new(&p, false).is_err());
        p.time_control = None;
        p.pore_ice = true;
        assert!(Domain::new(&p, false).is_err());
        Ok(())
    }
}
