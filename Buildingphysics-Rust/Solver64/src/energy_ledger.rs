//! Independent enthalpy audit of the accepted control volumes.
//! Material, gas and film energy are reconstructed from (T,w), not obtained
//! by summing the numerical energy unknown. Energies have a common reference
//! of dry matrix and liquid water at 0 °C. All exchanges point into the body
//! including the surface film. Dry room/ambient faces can also drip.
use super::*;
use std::cell::Cell as Slot;

#[derive(Default, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct Exchange {
    pub convection_j: f64,
    #[serde(default)]
    pub air_sensible_j: f64,
    #[serde(default)]
    pub air_in_m3: f64,
    #[serde(default)]
    pub air_out_m3: f64,
    /// Included in vapor_kg and its enthalpy, not an additional stream.
    #[serde(default)]
    pub advected_vapor_kg: f64,
    pub absorbed_solar_j: f64,
    pub longwave_j: f64,
    pub vapor_latent_j: f64,
    pub vapor_sensible_j: f64,
    pub rain_j: f64,
    pub bypass_j: f64,
    pub drain_j: f64,
    pub reservoir_j: f64,
    pub incident_kg: f64,
    pub bypass_kg: f64,
    pub drain_kg: f64,
    pub vapor_kg: f64,
    pub reservoir_kg: f64,
    pub into_material_kg: f64,
    pub from_material_kg: f64,
}
impl Exchange {
    fn add(&mut self, a: Self) {
        self.convection_j += a.convection_j;
        self.air_sensible_j += a.air_sensible_j;
        self.air_in_m3 += a.air_in_m3;
        self.air_out_m3 += a.air_out_m3;
        self.advected_vapor_kg += a.advected_vapor_kg;
        self.absorbed_solar_j += a.absorbed_solar_j;
        self.longwave_j += a.longwave_j;
        self.vapor_latent_j += a.vapor_latent_j;
        self.vapor_sensible_j += a.vapor_sensible_j;
        self.rain_j += a.rain_j;
        self.bypass_j += a.bypass_j;
        self.drain_j += a.drain_j;
        self.reservoir_j += a.reservoir_j;
        self.incident_kg += a.incident_kg;
        self.bypass_kg += a.bypass_kg;
        self.drain_kg += a.drain_kg;
        self.vapor_kg += a.vapor_kg;
        self.reservoir_kg += a.reservoir_kg;
        self.into_material_kg += a.into_material_kg;
        self.from_material_kg += a.from_material_kg;
    }
    pub fn energy(self) -> f64 {
        self.convection_j
            + self.air_sensible_j
            + self.absorbed_solar_j
            + self.longwave_j
            + self.vapor_latent_j
            + self.vapor_sensible_j
            + self.rain_j
            + self.bypass_j
            + self.drain_j
            + self.reservoir_j
    }
    pub fn mass(self) -> f64 {
        self.incident_kg - self.bypass_kg - self.drain_kg + self.vapor_kg + self.reservoir_kg
    }
}
#[derive(Default, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct Ports {
    pub outside: Exchange,
    pub inside: Exchange,
    pub fixed: Exchange,
}
impl Ports {
    fn add(&mut self, other: Self) {
        self.outside.add(other.outside);
        self.inside.add(other.inside);
        self.fixed.add(other.fixed);
    }
    pub fn total(self) -> Exchange {
        let mut a = self.outside;
        a.add(self.inside);
        a.add(self.fixed);
        a
    }
}
#[derive(Default, Serialize, Deserialize, Clone, Copy, Debug)]
pub struct Storage {
    pub matrix_j: f64,
    pub dry_air_j: f64,
    pub water_j: f64,
    pub gas_vapor_j: f64,
    pub ice_j: f64,
    pub fusion_j: f64,
    pub binding_j: f64,
    pub film_j: f64,
    pub matrix_capacity_j_k: f64,
    pub sensible_capacity_j_k: f64,
    pub film_kg: f64,
    pub gas_vapor_kg: f64,
    pub gas_condensate_kg: f64,
}
impl Storage {
    pub fn material(self) -> f64 {
        self.matrix_j
            + self.dry_air_j
            + self.water_j
            + self.gas_vapor_j
            + self.ice_j
            + self.fusion_j
            + self.binding_j
    }
}
#[derive(Default, Serialize, Deserialize, Clone, Debug)]
pub struct Snapshot {
    pub cumulative: Ports,
    pub stored: Storage,
}
#[derive(Default)]
pub(super) struct Recorder {
    pending: Slot<Ports>,
    committed: Slot<Ports>,
}
impl Recorder {
    pub(super) fn restart(&self){
        self.committed.take();
        self.pending.take();
    }
}
impl Domain {
    pub(super) fn record_exchange(&self, state: &[f64], loads: &[Load], dt: f64, phase: &Sample) {
        let Some(meter) = self.energy_ledger.as_ref() else {
            return;
        };
        let old_dt = self.trial_dt.replace(dt);
        let weight = phase.weight(dt);
        let field = self.locals(state);
        let mut ports = Ports::default();
        if let Some(cavity) = &self.cavity {
            for a in cavity.air_flows(&field, loads) {
                let port = if self.conditions[a.boundary].kind == Kind::Outdoor {
                    &mut ports.outside
                } else {
                    &mut ports.inside
                };
                port.air_in_m3 += weight * a.inlet_m3_s.max(0.);
                port.air_out_m3 += weight * (-a.inlet_m3_s).max(0.);
                port.air_sensible_j += weight * a.dry_air_heat_w;
                let dm = weight * a.vapor_in_kg_s;
                port.vapor_kg += dm;
                port.advected_vapor_kg += dm;
                port.vapor_latent_j += LATENT * dm;
                port.vapor_sensible_j += CV * a.upstream_t_c * dm;
            }
        }
        for face in &self.faces {
            let b = &self.conditions[face.bc];
            let l = loads[face.bc];
            let node = self.outer(face, field[face.i], l);
            let d = face.area * weight;
            let port = match b.kind {
                Kind::Sealed => continue,
                Kind::Indoor => &mut ports.inside,
                Kind::Outdoor => &mut ports.outside,
                Kind::Fixed => {
                    // Fixed values specify a complete material reservoir.
                    // A convective/solar split would have no physical meaning.
                    ports.fixed.reservoir_kg += node.mass * d;
                    ports.fixed.reservoir_j += node.heat * d;
                    continue;
                }
            };
            let t = node.t;
            port.convection_j += (b.h + b.wind_h * l.wind_ms) * (l.t - t) * d;
            port.absorbed_solar_j += l.absorbed_solar * d;
            // load.radiation includes sky correction OR measured net radiation.
            let mut long = l.radiation - l.absorbed_solar;
            if !l.measured_lw {
                let ambient = l.t + 273.15 + b.radiant_offset;
                long += b.emissivity * 5.670374419e-8 * (ambient.powi(4) - (t + 273.15).powi(4));
            }
            port.longwave_j += long * d;
            // Use the physical surface pressure, independently of the global
            // balance.mass - balance.rain_in bookkeeping.
            let vapor = b.beta * (l.rh * saturation(l.t) - node.rh * saturation(t)) * d;
            port.vapor_kg += vapor;
            port.vapor_latent_j += vapor * LATENT;
            port.vapor_sensible_j += vapor * CV * if vapor >= 0. { l.t } else { t };
            let (bypass, drain) = if b.film_capacity > 0. {
                // Water retained by the facade reaches Ts. Unretained drops
                // leave at rain temperature and never charge the film.
                let free = self.film_stock(face.index) + dt * (l.available - node.rain);
                (
                    (l.incident - l.available) * d,
                    (free - b.film_capacity).max(0.) * face.area * (weight / dt),
                )
            } else {
                // No-film model exchanges only absorbed rain. Condensate
                // leaves at the surface temperature.
                (
                    (l.incident - node.rain.max(0.)) * d,
                    (-node.rain).max(0.) * d,
                )
            };
            port.incident_kg += l.incident * d;
            port.rain_j += CW * l.t * l.incident * d;
            port.bypass_kg += bypass;
            port.bypass_j -= CW * l.t * bypass;
            port.drain_kg += drain;
            port.drain_j -= CW * t * drain;
            port.into_material_kg += node.rain.max(0.) * d;
            port.from_material_kg += (-node.rain).max(0.) * d;
        }
        self.trial_dt.set(old_dt);
        match phase {
            Sample::First | Sample::StageOne(_) => meter.pending.set(ports),
            Sample::Second | Sample::Single => {
                let mut total = meter.committed.get();
                if matches!(phase, Sample::Second) {
                    total.add(meter.pending.take());
                }
                total.add(ports);
                meter.committed.set(total);
            }
        }
    }
    pub(super) fn heat_inventory(&self, state: &[f64]) -> Option<Box<Snapshot>> {
        let meter = self.energy_ledger.as_ref()?;
        let mut stored = Storage::default();
        for (i, (c, y)) in self.cells.iter().zip(state.chunks_exact(2)).enumerate() {
            let t = self.temperature(i, y);
            let w = self.water(i, y[0]);
            let m = &self.materials[c.material];
            let v = c.volume;
            let air = m.spec.air_gap.is_some();
            let vapor = if air {
                w.min(crate::material::vapor_capacity(t))
            } else {
                0.
            };
            if air {
                stored.dry_air_j += c.capacity * t * v;
                stored.gas_vapor_kg += vapor * v;
                stored.gas_condensate_kg += (w - vapor) * v;
                stored.gas_vapor_j += (LATENT + CV * t) * vapor * v;
            } else {
                stored.matrix_j += c.capacity * t * v;
                stored.matrix_capacity_j_k += c.capacity * v;
            }
            let ice = if self.freezing {
                w - self.unfrozen(i, t, w)
            } else {
                0.
            };
            let liquid = w - vapor - ice;
            stored.water_j += CW * t * liquid * v;
            stored.ice_j += 2100. * t * ice * v;
            stored.fusion_j -= 333550. * ice * v;
            stored.binding_j -= self.heat_of_binding(i, w) * v;
            stored.sensible_capacity_j_k +=
                (c.capacity + CW * liquid + CV * vapor + 2100. * ice) * v;
        }
        for (s, f) in self.faces.iter().zip(&self.films) {
            let stock = f.get();
            let kg = stock.mass * s.area;
            stored.film_j += kg * CW * stock.t;
            stored.film_kg += kg;
        }
        Some(Box::new(Snapshot {
            stored,
            cumulative: meter.committed.get(),
        }))
    }
}
impl Outcome {
    pub fn energy_csv(&self, path: &std::path::Path) -> Result<()> {
        ensure!(
            self.project.component_balance
                && self.readings.len() == self.weather_hours + 1
                && self.readings.iter().all(|r| r.components.is_some()),
            "Stündliche Komponentenbilanz fehlt. Projekt mit detaillierter Bilanz neu rechnen."
        );
        let mut writer = csv::Writer::from_path(path)?;
        writer.write_record([
            "end_utc",
            "region",
            "convection_J",
            "absorbed_solar_J",
            "longwave_J",
            "vapor_latent_J",
            "vapor_sensible_J",
            "rain_J",
            "bypass_J",
            "drain_J",
            "reservoir_J",
            "sum_J",
            "incident_kg",
            "bypass_kg",
            "drain_kg",
            "vapor_kg",
            "reservoir_kg",
            "liquid_to_solid_kg",
            "liquid_from_solid_kg",
            "sum_kg",
            "delta_matrix_J",
            "delta_dry_air_J",
            "delta_water_J",
            "delta_gas_vapor_J",
            "delta_ice_J",
            "delta_fusion_J",
            "delta_binding_J",
            "delta_film_J",
            "error_J",
            "error_kg",
            "end_sensible_capacity_J_K",
            "end_dry_matrix_capacity_J_K",
            "air_in_m3",
            "air_out_m3",
            "dry_air_advection_J",
            "advected_vapor_included_kg",
        ])?;
        for p in self.readings.windows(2) {
            let t = p[1].end.to_rfc3339();
            let u = p[0].components.as_ref().unwrap();
            let v = p[1].components.as_ref().unwrap();
            let l = u.cumulative;
            let r = v.cumulative;
            let s = u.stored;
            let e = v.stored;
            for (name, a, b) in [
                ("outside", l.outside, r.outside),
                ("inside", l.inside, r.inside),
                ("fixed", l.fixed, r.fixed),
                ("all", l.total(), r.total()),
            ] {
                let mut row = vec![t.clone(), name.into()];
                row.extend(
                    [
                        b.convection_j - a.convection_j,
                        b.absorbed_solar_j - a.absorbed_solar_j,
                        b.longwave_j - a.longwave_j,
                        b.vapor_latent_j - a.vapor_latent_j,
                        b.vapor_sensible_j - a.vapor_sensible_j,
                        b.rain_j - a.rain_j,
                        b.bypass_j - a.bypass_j,
                        b.drain_j - a.drain_j,
                        b.reservoir_j - a.reservoir_j,
                        b.energy() - a.energy(),
                        b.incident_kg - a.incident_kg,
                        b.bypass_kg - a.bypass_kg,
                        b.drain_kg - a.drain_kg,
                        b.vapor_kg - a.vapor_kg,
                        b.reservoir_kg - a.reservoir_kg,
                        b.into_material_kg - a.into_material_kg,
                        b.from_material_kg - a.from_material_kg,
                        b.mass() - a.mass(),
                    ]
                    .map(|x| x.to_string()),
                );
                if name == "all" {
                    let error = e.material() - s.material() + e.film_j
                        - s.film_j
                        - (b.energy() - a.energy());
                    let mass = p[1].water_kg - p[0].water_kg + e.film_kg
                        - s.film_kg
                        - (b.mass() - a.mass());
                    row.extend(
                        [
                            e.matrix_j - s.matrix_j,
                            e.dry_air_j - s.dry_air_j,
                            e.water_j - s.water_j,
                            e.gas_vapor_j - s.gas_vapor_j,
                            e.ice_j - s.ice_j,
                            e.fusion_j - s.fusion_j,
                            e.binding_j - s.binding_j,
                            e.film_j - s.film_j,
                            error,
                            mass,
                            e.sensible_capacity_j_k,
                            e.matrix_capacity_j_k,
                        ]
                        .map(|x| x.to_string()),
                    );
                } else {
                    row.resize(32, String::new());
                }
                row.extend(
                    [
                        b.air_in_m3 - a.air_in_m3,
                        b.air_out_m3 - a.air_out_m3,
                        b.air_sensible_j - a.air_sensible_j,
                        b.advected_vapor_kg - a.advected_vapor_kg,
                    ]
                    .map(|x| x.to_string()),
                );
                writer.write_record(row)?;
            }
        }
        writer.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> Result<(Project, Weather)> {
        let mut p = Project::demo()?;
        p.layers.clear();
        p.is_3d = false;
        p.materials.truncate(1);
        p.axes = [vec![0., 0.015, 0.04], vec![0., 1.], vec![0., 1.]];
        p.cells = vec![Some(0); 2];
        p.component_balance = true;
        p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
        p.boundaries[0] = Boundary::new(Kind::Outdoor);
        p.boundaries[0].emissivity = 0.9;
        p.boundaries[0].wind_h = 3.;
        p.boundaries[1] = Boundary::new(Kind::Indoor);
        p.climate.mode = crate::project::WeatherMode::Constant;
        p.climate.hours = 3;
        let w = Weather::load(&p.climate, &|_, _| Ok(()))?;
        Ok((p, w))
    }

    fn check(o: &Outcome) -> Result<()> {
        let initial = &o.readings[0];
        let a = initial.components.as_ref().unwrap();
        for r in &o.readings {
            let b = r.components.as_ref().unwrap();
            let e = b.stored;
            let p = b.cumulative.total();
            assert!((e.material() - r.enthalpy_j).abs() < 2e-6);
            assert!((e.film_kg - r.film_kg).abs() < 1e-10);
            assert!((e.film_j - r.film_energy_j).abs() < 1e-6);
            assert!((r.incident_kg - p.incident_kg).abs() < 1e-10);
            assert!((r.runoff_kg - p.bypass_kg - p.drain_kg).abs() < 1e-10);
            assert!((r.vapor_net_kg - p.vapor_kg).abs() < 1e-10);
            assert!((r.water_kg - initial.water_kg + e.film_kg - p.mass()).abs() < 2e-7);
            assert!((e.material() - a.stored.material() + e.film_j - p.energy()).abs() < 1.);
        }
        Ok(())
    }
    #[test]
    fn indoor_coating_retains_no_unaccounted_condensate() -> Result<()> {
        let (mut p, w) = setup()?;
        p.boundaries[0].kind = Kind::Sealed;
        let inside = &mut p.boundaries[1];
        inside.t = 26.;
        inside.rh = 95.;
        inside.beta = 3e-8;
        inside.coating_sd_m = 0.028;
        p.initial_t = 5.;
        p.initial_rh = 45.;
        p.step_minutes = 3.;
        let o = run(p, w, &|_, _| Ok(()))?;
        check(&o)?;
        assert!(o.boundary_totals.condensate_out > 1e-5);
        assert!(o.boundary_totals.vapor_in > o.boundary_totals.condensate_out);
        Ok(())
    }
    #[test]
    fn rain_heat_and_drip_with_and_without_film() -> Result<()> {
        let (mut p, mut w) = setup()?;
        let mat = &mut p.materials[0];
        mat.liquid = vec![[0., -50.], [1000., -50.]];
        mat.vapor = Some(vec![[0., -50.], [1000., -50.]]);
        mat.adsorption.clear();
        p.time_control = Some(Default::default());
        p.boundaries[0].absorptivity = 0.65;
        for (i, h) in w.hours.iter_mut().enumerate() {
            h.t = if i == 0 { 11. } else { 18. };
            h.rh = 60.;
            h.wdr_mm = Some(if i == 0 { 0.6 } else { 0. });
            h.wind_ms = 3.;
            h.facade_shortwave_wm2 = Some(100.);
            h.facade_longwave_loss_wm2 = Some(18.);
        }
        for capacity in [0., 0.1] {
            p.boundaries[0].film_capacity = capacity;
            let o = run(p.clone(), w.clone(), &|_, _| Ok(()))?;
            assert!(o.iterations.controller.unwrap().rejected_accuracy > 0);
            check(&o)?;
            let r = o.readings[1].components.as_ref().unwrap();
            let b = r.cumulative.outside;
            assert!((b.rain_j - 0.6 * 4180. * 11.).abs() < 1e-7);
            assert!((b.absorbed_solar_j - 65. * 3600.).abs() < 1e-7);
            assert!((b.longwave_j + 18. * 3600.).abs() < 1e-7);
            assert!((r.stored.film_kg - capacity).abs() < 1e-10);
            if capacity > 0. {
                assert!((b.bypass_kg - 0.18).abs() < 1e-10 && b.drain_kg > 0.);
            }
        }
        Ok(())
    }
    #[test]
    fn sdirk_stage_weights_with_variable_rain_and_radiation() -> Result<()> {
        let (mut p, mut w) = setup()?;
        p.sdirk2 = true;
        p.step_minutes = 10.;
        p.materials[0].adsorption.clear();
        p.materials[0].liquid = vec![[0., -50.], [1000., -50.]];
        p.materials[0].vapor = Some(vec![[0., -50.], [1000., -50.]]);
        p.boundaries[0].absorptivity = 0.65;
        for (i, h) in w.hours.iter_mut().enumerate() {
            h.t = [11., 18., 22.][i];
            h.rh = 60.;
            h.wdr_mm = Some([0.6, 0.2, 0.][i]);
            h.wind_ms = 3.;
            h.facade_shortwave_wm2 = Some(100.);
            h.facade_longwave_loss_wm2 = Some(18.);
        }
        for capacity in [0., 0.1] {
            p.boundaries[0].film_capacity = capacity;
            let o = run(p.clone(), w.clone(), &|_, _| Ok(()))?;
            check(&o)?;
            assert!(o.iterations.sdirk_steps >= 12, "{:?}", o.iterations);
            let final_hour = o.readings.last().unwrap().components.as_ref().unwrap();
            let b = final_hour.cumulative.outside;
            assert!((b.incident_kg - 0.8).abs() < 1e-10);
            assert!((b.absorbed_solar_j - 65. * 10800.).abs() < 1e-6);
            assert!((b.longwave_j + 18. * 10800.).abs() < 1e-6);
            if capacity > 0. {
                assert!((b.bypass_kg - 0.24).abs() < 1e-9 && b.drain_kg > 0.);
            }
        }
        Ok(())
    }
    #[test]
    fn stationary_air_and_ice_recover_total_enthalpy() -> Result<()> {
        let (mut p, w) = setup()?;
        for air in [false, true] {
            p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
            if air {
                p.materials[0] = crate::material::Material::still_air(0, 12.5);
            }
            p.pore_ice = !air;
            p.initial_t = if air { 22. } else { -12. };
            p.initial_rh = 99.99;
            let o = run(p.clone(), w.clone(), &|_, _| Ok(()))?;
            check(&o)?;
            let r = o.readings[0].components.as_ref().unwrap();
            if air {
                assert!(r.stored.gas_vapor_j > 0. && r.stored.dry_air_j > 0.);
            } else {
                assert!(r.stored.fusion_j < 0. && r.stored.ice_j < 0.);
            }
        }
        Ok(())
    }
    #[test]
    fn prescribed_reservoir_has_no_fictitious_radiation() -> Result<()> {
        let (mut p, w) = setup()?;
        p.boundaries[0] = Boundary::new(Kind::Fixed);
        let o = run(p.clone(), w, &|_, _| Ok(()))?;
        check(&o)?;
        let c = o.readings[3].components.as_ref().unwrap().cumulative;
        assert!(
            c.fixed.reservoir_j.abs() > 1.
                && c.fixed.convection_j == 0.
                && c.outside.energy() == 0.
        );
        p.physics.faces = false;
        assert!(Domain::new(&p, false).is_err());
        Ok(())
    }
}
