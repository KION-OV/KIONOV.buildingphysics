//! Additional **maximum** time step during impinging rain and a
//! configurable redistribution period. No change to the intensity,
//! hourly exposure, convergence tests or film boundary condition.
use super::*;

pub(super) struct RainClock {
    positions: Vec<usize>,
    through: usize, // first unaffected hour
    base: usize,
    wet: usize,
    policy: Option<crate::project::RainTime>,
}
impl RainClock {
    pub(super) fn new(p: &Project, d: &Domain) -> Self {
        let mut positions = vec![];
        if p.rain_time.is_some() {
            positions = d
                .faces
                .iter()
                .filter_map(|s| (d.conditions[s.bc].kind == Kind::Outdoor).then_some(s.bc))
                .collect();
            positions.sort_unstable();
            positions.dedup();
        }
        let base = (60. / p.step_minutes).ceil() as usize;
        let wet = p
            .rain_time
            .map_or(base, |q| base.max((60. / q.minutes).ceil() as usize));
        Self {
            positions,
            through: 0,
            base,
            wet,
            policy: p.rain_time,
        }
    }
    pub(super) fn count(
        &mut self,
        domain: &Domain,
        profiles: &observations::Profiles,
        weather: &Weather,
        i: usize,
    ) -> usize {
        let Some(q) = self.policy else {
            return self.base;
        };
        if self.positions.is_empty() {
            return self.base;
        }
        // Rain is constant over the weather interval. Count only faces
        // actually present in this mesh, never unused fallback boundaries.
        let loads = profiles.at(domain, weather, i, 0.5);
        let hit = self.positions.iter().any(|&bc| {
            let v = loads[bc].incident;
            v > 0. && v >= q.threshold_mm / 3600.
        });
        if hit {
            self.through = i + q.after_hours + 1;
        }
        if i < self.through {
            let mut s = domain.iterations.get();
            if hit {
                s.rain_triggered_hours += 1;
            }
            if self.wet > self.base {
                s.rain_limited_hours += 1;
            }
            domain.iterations.set(s);
            self.wet
        } else {
            self.base
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::project::RainTime;
    use chrono::TimeZone;
    pub(in crate::solver) fn specimen() -> Result<(Project, Weather)> {
        let mut p = Project::demo()?;
        p.layers.clear();
        p.materials.truncate(1);
        p.is_3d = false;
        p.axes = [vec![0., 0.015], vec![0., 1.], vec![0., 1.]];
        p.cells = vec![Some(0)];
        p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
        p.boundaries[0] = Boundary::new(Kind::Outdoor);
        p.boundaries[0].retained = 0.;
        p.rain_time = Some(RainTime {
            minutes: 7.,
            threshold_mm: 0.1,
            after_hours: 2,
        });
        p.step_minutes = 30.;
        let first = Utc.with_ymd_and_hms(2018, 1, 1, 1, 0, 0).unwrap();
        let hours = [0.01, 0.1, 0., 0.2, 0., 0., 0.]
            .into_iter()
            .enumerate()
            .map(|(i, w)| Hour {
                end: first + Duration::hours(i as i64),
                t: 20.,
                rh: 50.,
                rain_mm: 2.,
                wind_ms: 7.,
                wind_from_deg: 270.,
                ghi_wm2: None,
                dni_wm2: None,
                dhi_wm2: None,
                wdr_mm: Some(w),
                facade_shortwave_wm2: None,
                facade_longwave_loss_wm2: None,
                sky_longwave_wm2: None,
                ground_shortwave_wm2: None,
            })
            .collect();
        Ok((
            p,
            Weather {
                hours,
                source: "Test".into(),
                lat: 47.,
                lon: 11.,
            },
        ))
    }
    #[test]
    fn panel_uses_absolute_coordinates_integrates_and_respects_measurements() -> Result<()> {
        use crate::weather::panel::Panel;
        let (mut p, mut w) = specimen()?;
        p.is_3d = true;
        p.axes = [vec![0., 0.015], vec![-1., 0., 1.], vec![8., 9., 10.]];
        p.cells = vec![Some(0); 4];
        p.boundaries[0].rain_panel = Some(Panel {
            width_m: 2.,
            height_m: 2.,
            from_left_m: 1.,
            above_ground_m: 1.,
            per_face: true,
            ..Panel::default()
        });
        p.boundaries[0].retained = 0.8;
        p.boundaries[0].film_capacity = 0.01;
        w.hours.truncate(2);
        w.hours[0].wdr_mm = None;
        w.hours[0].wind_ms = 1.2;
        w.hours[0].wind_from_deg = p.boundaries[0].azimuth + 35.;
        w.hours[0].rain_mm = 0.2;
        let d = Domain::new(&p, false)?;
        let x = observations::Profiles::open(&d, &w)?;
        let l = x.at(&d, &w, 0, 0.2);
        let mut rain = vec![];
        for s in &d.faces {
            let q = d.conditions[s.bc].rain_panel.unwrap();
            assert!(s.bc >= 6 && !q.per_face);
            assert_eq!(q.above_ground_m, 0.5 + (s.i % 2) as f64);
            assert_eq!(q.from_left_m, 0.5 + (s.i / 2) as f64);
            rain.push(l[s.bc].incident * 3600.);
        }
        assert!(rain[0] > rain[2] && rain[1] > rain[0] && rain[3] > rain[2]);
        assert_eq!(x.at(&d, &w, 0, 1.)[6].incident, l[6].incident);
        let out = run(p.clone(), w.clone(), &|_, _| Ok(()))?;
        let expected = rain.iter().sum::<f64>() + 4. * 0.1;
        assert!((out.boundary_totals.rain_incident - expected).abs() < 2e-13);
        assert!(out.water_balance_kg.abs() < 1e-8);
        p.boundaries[0]
            .rain_panel
            .as_mut()
            .unwrap()
            .reverse_horizontal = true;
        let rev = Domain::new(&p, false)?;
        let rl = rev.loads(Some(w.hours[0]), 0., 0.);
        assert_eq!(rl[6].incident, l[8].incident);
        p.boundaries[0].rain_panel.as_mut().unwrap().height_m = 1.8;
        assert!(Domain::new(&p, false).is_err());
        Ok(())
    }
    #[test]
    fn threshold_renewal_tail_and_exact_integral() -> Result<()> {
        let (p, w) = specimen()?;
        let d = Domain::new(&p, false)?;
        let mut c = RainClock::new(&p, &d);
        let x = observations::Profiles::open(&d, &w)?;
        assert_eq!(
            (0..7).map(|i| c.count(&d, &x, &w, i)).collect::<Vec<_>>(),
            [2, 9, 9, 9, 9, 9, 2]
        );
        let result = run(p, w, &|_, _| Ok(()))?;
        assert_eq!(result.iterations.rain_triggered_hours, 2);
        assert_eq!(result.iterations.rain_limited_hours, 5);
        assert!((result.boundary_totals.rain_incident - 0.31).abs() < 2e-13);
        assert!(result.water_balance_kg.abs() < 1e-8);
        Ok(())
    }
    #[test]
    fn ignore_unused_boundary_and_respect_tighter_base_limit() -> Result<()> {
        let (mut p, w) = specimen()?;
        p.boundaries[4] = p.boundaries[0].clone();
        p.boundaries[0].kind = Kind::Sealed;
        let d = Domain::new(&p, false)?;
        let mut c = RainClock::new(&p, &d);
        let x = observations::Profiles::open(&d, &w)?;
        assert_eq!(c.count(&d, &x, &w, 1), 2);
        p.boundaries[0].kind = Kind::Outdoor;
        p.step_minutes = 1.;
        let d = Domain::new(&p, false)?;
        let mut c = RainClock::new(&p, &d);
        let x = observations::Profiles::open(&d, &w)?;
        assert_eq!(c.count(&d, &x, &w, 1), 60);
        assert_eq!(d.iterations.get().rain_limited_hours, 0);
        p.rain_time.as_mut().unwrap().minutes = 0.;
        assert!(p.validate().is_err());
        Ok(())
    }
}
