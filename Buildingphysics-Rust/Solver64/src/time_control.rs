//! Control a first-order implicit integrator by step doubling. Each trial
//! sees its own midpoint climate. Only the two half steps can be committed.
//! Along a time-varying forcing, a large error in the middle can disappear
//! by the end. Also bound the midpoint departure from the straight chord.
//! None of these local tests is a bound on global error.
use super::*;
use crate::project::TimeControl;
use std::borrow::Cow;

pub(super) struct Window<'a> {
    pub duration: f64,
    pub maximum: f64,
    pub next: &'a mut f64,
    /// None selects the original tolerances for kinetic scanning models.
    pub limits: Option<TimeControl>,
}
// Use integer ticks so the last fraction of a weather hour does not become
// the arbitrary base of a new step hierarchy. Even the shortest prescribed
// interval has more than enough precision for the abrupt rain front.
const TICKS: u64 = 1 << 30;
fn proposed_ticks(hint: f64, maximum: f64, remaining: u64) -> u64 {
    let target = ((hint / maximum) * TICKS as f64)
        .round()
        .clamp(1., TICKS as f64) as u64;
    1u64 << target.min(remaining).ilog2()
}

#[derive(Default, Serialize, Deserialize, Clone, Copy, Debug)]
#[serde(default)]
pub struct Statistics {
    pub accepted_pairs: u64,
    pub rejected_accuracy: u64,
    pub rejected_only_by_midpoint: u64,
    pub rejected_nonlinear: u64,
    pub min_accepted_dt_s: f64,
    pub max_accepted_dt_s: f64,
    pub max_accepted_fraction: f64,
    pub max_midpoint_fraction: f64,
    pub max_curve_overshoot_kg_m3: f64,
    pub peak_temperature_k: f64,
    pub peak_humidity_pp: f64,
    pub peak_water_kg_m3: f64,
    pub peak_film_kg_m2: f64,
}
#[derive(Default)]
struct Error {
    ratio: f64,
    midpoint: f64,
    t: f64,
    rh: f64,
    water: f64,
    film: f64,
}
impl Error {
    fn chord(&mut self, start: f64, mid: f64, end: f64, limit: f64) {
        let value = (mid - 0.5 * (start + end)).abs() / limit;
        self.midpoint = if value.is_finite() {
            self.midpoint.max(value)
        } else {
            f64::INFINITY
        };
    }
    fn include(&mut self, delta: f64, limit: f64) {
        let v = delta.abs() / limit;
        self.ratio = if v.is_finite() {
            self.ratio.max(v)
        } else {
            f64::INFINITY
        };
    }
}
impl Statistics {
    fn accepted(&mut self, e: &Error, h: f64, overshoot: f64) {
        if self.accepted_pairs == 0 {
            self.min_accepted_dt_s = h;
        }
        self.min_accepted_dt_s = self.min_accepted_dt_s.min(h);
        self.max_accepted_dt_s = self.max_accepted_dt_s.max(h);
        self.accepted_pairs += 1;
        self.max_accepted_fraction = self.max_accepted_fraction.max(e.ratio).max(e.midpoint);
        self.max_midpoint_fraction = self.max_midpoint_fraction.max(e.midpoint);
        self.peak_temperature_k = self.peak_temperature_k.max(e.t);
        self.peak_humidity_pp = self.peak_humidity_pp.max(e.rh);
        self.peak_water_kg_m3 = self.peak_water_kg_m3.max(e.water);
        self.peak_film_kg_m2 = self.peak_film_kg_m2.max(e.film);
        self.max_curve_overshoot_kg_m3 = self.max_curve_overshoot_kg_m3.max(overshoot);
    }
}
impl Domain {
    // Evaluate the step-end pressure on the same branch and with the same
    // old internal variables used for the corresponding implicit solve.
    fn trial_humidity_and_ice(&self, y: &[f64], dt: f64) -> Vec<[f64; 2]> {
        let old = self.trial_dt.replace(dt);
        let values = y
            .chunks_exact(2)
            .enumerate()
            .map(|(i, a)| {
                let m = &self.materials[self.cells[i].material];
                let t = self.temperature(i, a);
                let u = self.partition(i, a[0], dt).0.clamp(m.dry, m.wet);
                let l = if self.freezing {
                    self.unfrozen(i, t, u)
                } else {
                    u
                };
                let rh = 100. * (-self.physical_suction(i, t, l) / self.kelvin(t)).exp();
                [rh, u - l]
            })
            .collect();
        self.trial_dt.set(old);
        values
    }

    pub(super) fn pairs<'a>(
        &self,
        state: &mut Vec<f64>,
        budget: &mut Balance,
        window: Window<'_>,
        at: impl Fn(f64) -> Cow<'a, [Load]>,
    ) -> Result<usize> {
        ensure!(
            !self.metered,
            "Separate Laborkammerbilanz benötigt explizit festgelegte Schritte"
        );
        let Window {
            duration,
            maximum,
            next: hint,
            limits,
        } = window;
        ensure!(
            maximum > 0.
                && duration > 0.
                && maximum.is_finite()
                && duration.is_finite()
                && *hint > 0.
                && hint.is_finite(),
            "Ungültiges Zeitfenster"
        );
        let periods = (duration / maximum).round();
        ensure!(
            periods >= 1. && periods <= 1_000_000. && (duration - periods * maximum).abs() < 1e-8,
            "Zeitfenster nicht durch die Anzahl der Intervalle teilbar"
        );
        let total = periods as u64 * TICKS;
        let mut remaining = total;
        let mut rest = duration;
        let mut count = 0;
        // The kinetic-only mode previously used 0.002 + 0.001 |w|, 0.01 K
        // and 0.00001 + 0.001 |film|, without an additional RH constraint.
        let q = limits.unwrap_or(TimeControl {
            water_kg_m3: 0.002,
            film_kg_m2: 0.00001,
            ..Default::default()
        });
        let water_limit = |w: f64| q.water_kg_m3 + q.water_relative * w.abs();
        while if limits.is_some() {
            remaining > 0
        } else {
            rest > 1e-7
        } {
            let ticks = proposed_ticks(*hint, maximum, remaining);
            let (dt, start) = if limits.is_some() {
                let quantum = maximum / TICKS as f64;
                (ticks as f64 * quantum, (total - remaining) as f64 * quantum)
            } else {
                (hint.min(maximum).min(rest), duration - rest)
            };
            let h = dt * 0.5;
            let whole = at(start + h);
            let first_loads = at(start + 0.5 * h);
            let last_loads = at(start + 1.5 * h);
            // set_source also writes to kinetics, even on a failed first step.
            let old = (
                self.history.clone(),
                self.delayed.clone(),
                self.kinetics.clone(),
                self.rpm.clone(),
                self.films.clone(),
            );
            let mut err = Error::default();
            let pair = (|| {
                let (full, _) = self.step(state, &whole, dt)?;
                let full_film = self.film_trial(&full, &whole, dt);
                let full_bound = self.trial_bound(&full, dt);
                let full_rh = limits.map(|_| self.trial_humidity_and_ice(&full, dt));
                let (mid, mut first) = self.step(state, &first_loads, h)?;
                let shape = limits.map(|_| {
                    (
                        self.trial_humidity_and_ice(state, 0.),
                        self.trial_humidity_and_ice(&mid, h),
                    )
                });
                // Both monitors use a scratch slot. Sample::Second is the
                // only operation here that adds either value to an integral.
                self.monitor_step(&mid, &first_loads, h, Sample::First);
                self.accept_film(&self.film_trial(&mid, &first_loads, h), h, &mut first);
                self.commit_history(&mid, h);
                let mut excess = self.bounds(&mid);
                let (end, mut second) = self.step(&mid, &last_loads, h)?;
                let end_film = self.film_trial(&end, &last_loads, h);
                for (i, (a, b)) in full_film.iter().zip(&end_film).enumerate() {
                    let diff = (a.mass - b.mass).abs();
                    err.film = err.film.max(diff);
                    let tol = q.film_kg_m2 + q.water_relative * b.mass.abs();
                    err.include(diff, tol);
                    if limits.is_some() {
                        err.chord(old.4[i].get().mass, self.films[i].get().mass, b.mass, tol);
                    }
                }
                if let (Some(full_rh), Some((start_rh, mid_rh))) = (full_rh, shape) {
                    for (i, (a, b)) in full_rh
                        .iter()
                        .zip(self.trial_humidity_and_ice(&end, h))
                        .enumerate()
                    {
                        let diff = (a[0] - b[0]).abs();
                        err.rh = err.rh.max(diff);
                        err.include(diff, q.humidity_pp);
                        err.chord(start_rh[i][0], mid_rh[i][0], b[0], q.humidity_pp);
                        if self.freezing {
                            err.include(a[1] - b[1], water_limit(b[1]));
                            err.chord(start_rh[i][1], mid_rh[i][1], b[1], water_limit(b[1]));
                        }
                    }
                }
                for (i, (a, b)) in full.chunks_exact(2).zip(end.chunks_exact(2)).enumerate() {
                    if let Some(bound) = full_bound.get(i)
                        && (limits.is_some()
                            || self.materials[self.cells[i].material].spec.has_pools())
                    {
                        let amount = self.partition(i, b[0], h).1;
                        err.include(bound - amount, water_limit(amount));
                        if limits.is_some() {
                            err.chord(
                                old.1[i].get(),
                                self.delayed[i].get(),
                                amount,
                                water_limit(amount),
                            );
                        }
                    }
                    if limits.is_some() {
                        err.chord(
                            self.temperature(i, &state[2 * i..]),
                            self.temperature(i, &mid[2 * i..]),
                            self.temperature(i, b),
                            q.temperature_k,
                        );
                        let bw=self.water(i,b[0]);
                        err.chord(self.water(i,state[2*i]), self.water(i,mid[2*i]), bw, water_limit(bw));
                    }
                    let td = (self.temperature(i, a) - self.temperature(i, b)).abs();
                    let wd = (self.water(i,a[0])-self.water(i,b[0])).abs();
                    err.t = err.t.max(td);
                    err.water = err.water.max(wd);
                    err.include(td, q.temperature_k);
                    err.include(wd, water_limit(self.water(i,b[0])));
                }
                if err.ratio.max(err.midpoint) > 1. {
                    return None;
                }
                self.monitor_step(&end, &last_loads, h, Sample::Second);
                self.accept_film(&end_film, h, &mut second);
                self.commit_history(&end, h);
                excess = excess.max(self.bounds(&end));
                *state = end;
                budget.accumulate(first, h);
                budget.accumulate(second, h);
                Some(excess)
            })();
            let mut stats = self.iterations.get();
            let control = stats.controller.get_or_insert_default();
            if let Some(excess) = pair {
                self.logged_step(convergence::Method::Halves,h,2);
                control.accepted(&err, h, excess);
                rest -= dt;
                if limits.is_some() {
                    remaining -= ticks;
                }
                count += 2;
                // Keep a dyadic clock at each hour boundary. Never extend a
                // step into the next rain or solar radiation interval.
                *hint = if err.ratio.max(err.midpoint) < 0.20 {
                    (2. * dt).min(maximum)
                } else {
                    dt
                };
            } else {
                for (dst, src) in self.films.iter().zip(old.4) {
                    dst.set(src.get());
                }
                for (dst, src) in self.rpm.iter().zip(old.3) {
                    dst.set(src.get());
                }
                for (dst, src) in self.history.iter().zip(old.0) {
                    dst.set(src.get());
                }
                for (dst, src) in self.delayed.iter().zip(old.1) {
                    dst.set(src.get());
                }
                for (dst, src) in self.kinetics.iter().zip(old.2) {
                    dst.set(src.get());
                }
                if let Some(cache) = &self.previous_tangent {
                    cache.take();
                }
                if err.ratio.max(err.midpoint) > 1. {
                    if err.ratio <= 1. {
                        control.rejected_only_by_midpoint += 1;
                    }
                    control.rejected_accuracy += 1;
                } else {
                    control.rejected_nonlinear += 1;
                }
                *hint = h;
            }
            self.iterations.set(stats);
            let insufficient = err.ratio.max(err.midpoint) > 1.;
            // A converged but inaccurate front may need a fraction of a
            // millisecond. Lowering a failed Newton step indefinitely does
            // not solve a bad Jacobian. Preserve the legacy minimum there.
            if pair.is_none()
                && (ticks == 1 || (*hint < 0.002 && (!insufficient || limits.is_none())))
            {
                let why = if insufficient {
                    "Zeitfehler"
                } else {
                    "Nichtlineare Iteration"
                };
                bail!(
                    "{why} bei {:.9} s. Rest {rest:.6} s, Endwert {:.3e} und Intervallmitte {:.3e} der Toleranz. T {:.3e} K, rF {:.3e} Prozentpunkte, w {:.3e} kg/m³, Film {:.3e} kg/m², Newton-Fehler {}.",
                    dt,
                    err.ratio,
                    err.midpoint,
                    err.t,
                    err.rh,
                    err.water,
                    err.film,
                    stats.nonlinear_failures
                );
            }
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arbitrary_subdivision_covers_the_exact_weather_interval() {
        for n in [1u64, 3, 7, 23, 240] {
            let maximum = 3600. / n as f64;
            let mut left = n * TICKS;
            let mut hint = maximum * 0.0000005;
            let mut sum = 0.;
            let mut count = 0;
            while left > 0 {
                let ticks = proposed_ticks(hint, maximum, left);
                assert!(ticks.is_power_of_two() && ticks <= TICKS && ticks <= left);
                let dt = maximum * ticks as f64 / TICKS as f64;
                assert!(dt > 0. && dt <= maximum);
                left -= ticks;
                sum += dt;
                count += 1;
                hint = if count % 7 == 0 { dt * 0.5 } else { dt * 2. };
                assert!(count < 1000);
            }
            assert!((sum - 3600.).abs() < 1e-8);
        }
    }

    fn specimen() -> Result<Project> {
        let mut p = Project::demo()?;
        p.layers.clear();
        p.materials.truncate(1);
        p.is_3d = false;
        p.axes = [vec![0., 0.015], vec![0., 1.], vec![0., 1.]];
        p.cells = vec![Some(0)];
        p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
        p.flux_probes = vec![crate::project::FluxProbe {
            name: "Kontrollfläche".into(),
            under_coating:false,
            axis: 0,
            lo: [0.; 3],
            hi: [0., 1., 1.],
        }];
        Ok(p)
    }

    #[test]
    fn analytic_heat_ramp_for_moist_body() -> Result<()> {
        // Closed water inventory. C = (rho c + cw*w)*L. The boundary
        // resistance includes half a cell in addition to the air film.
        let mut p = specimen()?;
        let m = &mut p.materials[0];
        m.thermal_table = None;
        m.lambda_rh.clear();
        m.lambda_dry = 0.4;
        m.lambda_temperature_slope = 0.;
        m.lambda_slope = 0.;
        let dry = m.density * m.heat_capacity;
        let b = &mut p.boundaries[0];
        *b = Boundary::new(Kind::Indoor);
        b.h = 20.;
        b.beta = 0.;
        b.emissivity = 0.;
        let duration = 3600.;
        let ramp = 12. / duration;
        let calculate = |tol: f64| -> Result<(usize, f64)> {
            let d = Domain::new(&p, false)?;
            let mut y = d.initial(20., 75.);
            let w = y[0];
            let cap = (dry + 4180. * w) * 0.015;
            let tau = cap * (1. / 20. + 0.0075 / 0.4);
            let exact = 5. + ramp * (duration - tau) + (15. + ramp * tau) * (-duration / tau).exp();
            let mut b = Balance::default();
            let mut next = duration;
            let count = d.pairs(
                &mut y,
                &mut b,
                Window {
                    maximum: duration,
                    duration,
                    next: &mut next,
                    limits: Some(TimeControl {
                        temperature_k: tol,
                        humidity_pp: 1.,
                        ..Default::default()
                    }),
                },
                |t| {
                    assert!(t > 0. && t < duration);
                    let mut l = d.loads(None, 0., 0.);
                    l[0].t = 5. + ramp * t;
                    Cow::Owned(l)
                },
            )?;
            let t = d.temperature(0, &y);
            let r = d.iterations.get().controller.unwrap();
            eprintln!("tol={tol} w={w} tau={tau} count={count} t={t} exact={exact} {r:?}");
            assert!(r.rejected_accuracy > 0 && r.accepted_pairs * 2 == count as u64);
            // At 3600 s both endpoint estimates agree to within 0.017 K
            // while the actual error is 0.124 K. The chord test must notice.
            if tol == 0.05 {
                assert!(r.rejected_only_by_midpoint > 0);
            }
            assert!(r.max_accepted_fraction <= 1. && r.peak_temperature_k <= tol);
            assert!((y[0] - w).abs() < 1e-12 && b.mass.abs() < 1e-12);
            assert!((d.flux_values()[0][1] - b.heat_mj * MEGA).abs() < 1e-7);
            assert!((cap * (t - 20.) - b.heat_mj * MEGA).abs() < 0.1);
            Ok((count, (t - exact).abs()))
        };
        let coarse = calculate(0.05)?;
        let fine = calculate(0.0002)?;
        assert!(
            fine.0 > coarse.0 && fine.1 < coarse.1 * 0.3 && fine.1 < 0.03,
            "{coarse:?} {fine:?}"
        );
        Ok(())
    }

    #[test]
    fn rejection_restores_film_and_integrates_only_accepted_fluxes() -> Result<()> {
        let mut p = specimen()?;
        p.boundaries[0] = Boundary::new(Kind::Outdoor);
        p.boundaries[0].film_capacity = 0.1;
        let m = &mut p.materials[0];
        m.liquid = vec![[0., -50.], [1000., -50.]];
        m.vapor = Some(vec![[0., -50.], [1000., -50.]]);
        m.adsorption.clear();
        let d = Domain::new(&p, false)?;
        let mut y = d.initial(12., 50.);
        let start = d.totals(&y);
        let mut b = Balance::default();
        let mut loads = d.loads(None, 0., 0.);
        loads[0].t = 25.;
        loads[0].rh = 0.45;
        loads[0].incident = 0.0004;
        loads[0].available = 0.0003;
        let mut next = 600.;
        d.pairs(
            &mut y,
            &mut b,
            Window {
                duration: 600.,
                maximum: 600.,
                next: &mut next,
                limits: Some(TimeControl::default()),
            },
            |_| Cow::Borrowed(&loads),
        )?;
        let c = d.iterations.get().controller.unwrap();
        let [j, q] = d.flux_values()[0];
        assert!(c.rejected_accuracy > 0 && c.accepted_pairs > 1);
        assert!((d.film_stock(0) - 0.1).abs() < 1e-10);
        assert!((b.rain_incident - 0.24).abs() < 1e-12);
        let end = d.totals(&y);
        assert!((end[0] - start[0] - j).abs() < 1e-8);
        assert!(((end[1] - start[1]) * MEGA - q).abs() < 0.05);
        assert!(
            (j + b.film_change + b.runoff - b.rain_incident - b.vapor_in + b.vapor_out).abs()
                < 1e-9
        );
        assert!((b.heat_mj * MEGA - q).abs() < 1e-7);
        Ok(())
    }

    #[test]
    fn invalid_error_limits_are_rejected() -> Result<()> {
        let mut p = specimen()?;
        p.time_control = Some(TimeControl {
            humidity_pp: 0.,
            ..Default::default()
        });
        assert!(Domain::new(&p, false).is_err());
        p.time_control = Some(TimeControl::default());
        let b = serde_json::to_string(&p)?;
        let a: Project = serde_json::from_str(&b)?;
        assert_eq!(a.time_control.unwrap().humidity_pp, 0.05);
        Ok(())
    }
}
