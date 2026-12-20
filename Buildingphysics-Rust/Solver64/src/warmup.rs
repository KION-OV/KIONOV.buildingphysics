//! Run actual antecedent weather and retain the complete material, liquid film,
//! air, controller, transport-monitor and rain-trigger history at the cut.
//! Start a new ledger, never a new thermodynamic state.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Warmup {
    pub from: DateTime<Utc>,
    pub until: DateTime<Utc>,
    pub hours: usize,
    pub accepted_steps: usize,
    pub iterations: IterationStats,
    pub curve_overshoot_kg_m3: f64,
    pub initial_water_kg: f64,
    pub final_water_kg: f64,
    pub initial_enthalpy_j: f64,
    pub final_enthalpy_j: f64,
    pub final_film_kg: f64,
    pub final_film_j: f64,
    pub mass_error_kg: f64,
    pub film_error_kg: f64,
    pub energy_error_j: f64,
    pub max_24h_mass_error_kg: Option<f64>,
    pub max_24h_energy_error_j: Option<f64>,
    pub balance: Balance,
}
impl Domain {
    /// Inventory (kg and J) rather than the change over the reporting period.
    pub(super) fn film_inventory(&self) -> [f64; 2] {
        let mut a = [0.; 2];
        for (f, s) in self.films.iter().zip(&self.faces) {
            let stock = f.get();
            let m = stock.mass * s.area;
            a[0] += m;
            a[1] += m * CW * stock.t;
        }
        a
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn antecedent(
        &mut self,
        project: &Project,
        profiles: &observations::Profiles,
        weather: &Weather,
        span: &std::ops::Range<usize>,
        rain: &mut rain_clock::RainClock,
        state: &mut Vec<f64>,
        hint: &mut f64,
        progress: &dyn Fn(String, f32) -> Result<()>,
    ) -> Result<Option<Warmup>> {
        let hours = project.climate.window().map_or(0, |s| s.warmup_hours);
        if hours == 0 {
            return Ok(None);
        }
        ensure!(hours <= span.start, "Vorlauf vor Beginn der Wetterdatei");
        let start = span.start - hours;
        let initial = self.totals(state);
        let mut past = Balance::default();
        let mut accepted_steps = 0;
        let mut excess = 0.;
        let mut history = [[0.; 2]; 24];
        let mut daily = [0_f64; 2];
        let mut error = [0.; 3];
        let mut inventory = initial;
        for (index, i) in (start..span.start).enumerate() {
            if index % (hours / 400).max(1) == 0 {
                progress(
                    format!("Vorlauf · Stunde {} / {hours}", index + 1),
                    index as f32 / (hours + span.len()) as f32,
                )?;
            }
            past.interval = Default::default();
            let count = rain.count(self, profiles, weather, i);
            accepted_steps += self
                .integrate_hour(
                    project,
                    profiles,
                    weather,
                    i,
                    count,
                    state,
                    &mut past,
                    hint,
                    &mut excess,
                )
                .map_err(|e| anyhow::anyhow!("Vorlauf bis {}: {e}", weather.hours[i].end))?;
            inventory = self.totals(state);
            let stock = self.film_inventory();
            // The liquid component sent back from the material is subtracted
            // from net capillary uptake and enters the surface water ledger.
            error[0] = inventory[0] - initial[0] - past.mass;
            error[1] =
                stock[0] + past.runoff + past.rain_in - past.condensate_out - past.rain_incident;
            error[2] = (inventory[1] - initial[1] - past.heat_mj) * MEGA + stock[1]
                - past.film_energy_mj * MEGA;
            let now = [error[0] + error[1], error[2]];
            ensure!(
                error.iter().all(|x| x.is_finite()),
                "Vorlaufbilanz ungültig"
            );
            let pos = (index + 1) % 24;
            if index >= 23 {
                for k in 0..2 {
                    daily[k] = daily[k].max((now[k] - history[pos][k]).abs());
                }
            }
            history[pos] = now;
        }
        let stock = self.film_inventory();
        for m in &self.flux_meters {
            m.restart();
        }
        if let Some(q) = &self.energy_ledger {
            q.restart();
        }
        Ok(Some(Warmup {
            from: weather.hours[start].end - Duration::hours(1),
            until: weather.hours[span.start - 1].end,
            hours,
            accepted_steps,
            iterations: self.reset_statistics(),
            curve_overshoot_kg_m3: excess,
            initial_water_kg: initial[0],
            final_water_kg: inventory[0],
            initial_enthalpy_j: initial[1] * MEGA,
            final_enthalpy_j: inventory[1] * MEGA,
            final_film_kg: stock[0],
            final_film_j: stock[1],
            mass_error_kg: error[0],
            film_error_kg: error[1],
            energy_error_j: error[2],
            max_24h_mass_error_kg: (hours >= 24).then_some(daily[0]),
            max_24h_energy_error_j: (hours >= 24).then_some(daily[1]),
            balance: past,
        }))
    }
}
