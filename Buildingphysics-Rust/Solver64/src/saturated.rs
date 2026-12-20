//! Incompressible extension of the water/pressure graph at saturation.
//! The Newton coordinate x is w (kg/m³) below saturation. Above the kink
//! x = wsat + p_liq/A, p_liq >= 0. A only conditions the algebraic row,
//! not the storage. The conserved quantities remain w and H everywhere.
//! See Brenner & Cancès, doi:10.1137/16M1083414 for graph parametrization.
//! This is an extension to a coupled nonisothermal problem.
use super::*;

const PA_PER_UNIT: f64 = 16.;
impl Domain {
    // Absolute (not signed) local defects. Bound their volume-weighted
    // mean per second so cutting dt cannot hide an unresolved residual.
    pub(super) fn pressure_budget_ok(&self, r: &[f64], dt: f64) -> bool {
        if !self.mixed_pressure {
            return true;
        }
        let (defect, volume) = r
            .chunks_exact(2)
            .zip(&self.cells)
            .fold((0., 0.), |(d, v), (pair, c)| {
                (d + c.volume * pair[0].abs(), v + c.volume)
            });
        defect <= 1e-10 * dt * volume
    }

    #[inline]
    pub(crate) fn water(&self, i: usize, x: f64) -> f64 {
        // Do not turn a NaN into a finite state with f64::min.
        if self.mixed_pressure {
            let wet = self.materials[self.cells[i].material].wet;
            if x > wet {
                return wet;
            }
        }
        x
    }
    #[inline]
    fn loaded(&self, i: usize, x: f64) -> bool {
        self.mixed_pressure && x > self.materials[self.cells[i].material].wet
    }
    #[inline]
    pub(super) fn signed_suction(&self, i: usize, x: f64, t: f64, w: f64) -> f64 {
        if self.loaded(i, x) {
            return -PA_PER_UNIT * (x - self.materials[self.cells[i].material].wet);
        }
        self.physical_suction(i, t, w)
    }
    pub(super) fn pressure_record(&self, y: &[f64]) -> Option<Pressure> {
        if !self.mixed_pressure {
            return None;
        }
        let mut r = Pressure::default();
        for (i, c) in self.cells.iter().enumerate() {
            let excess = y[2 * i] - self.materials[c.material].wet;
            if excess > 0. {
                r.pressurized_m3 += c.volume;
                r.pressurized_cells += 1;
                let p = PA_PER_UNIT * excess;
                if p > r.max_pa {
                    r.max_pa = p;
                    r.root_cell = Some(c.id);
                    r.leaf = Some(i);
                    r.material = Some(c.material);
                    let v = &self.leaves[i];
                    r.center_m = Some(std::array::from_fn(|axis| 0.5 * (v.lo[axis] + v.hi[axis])));
                }
            }
        }
        Some(r)
    }
    pub(super) fn adjust_storage(
        &self,
        guess: &[f64],
        old: &[f64],
        dx: &[f64],
        r: &mut [f64],
        dt: f64,
    ) {
        // Apply the constitutive law to BOTH end states. At a pressurized cell the
        // equation has zero storage slope and enforces a pure flux balance.
        for i in 0..self.cells.len() {
            let j = 2 * i;
            r[j] = self.water(i, guess[j]) - self.water(i, old[j]) - dt * dx[j];
        }
    }
    #[inline]
    pub(super) fn storage_slope(&self, i: usize, x: f64) -> f64 {
        if self.loaded(i, x) { 0. } else { 1. }
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Pressure {
    pub max_pa: f64,
    pub pressurized_m3: f64,
    pub pressurized_cells: usize,
    /// Indices are zero based. Mappings use the regular parent cell and
    /// adaptive leaf order of this particular mesh.
    pub root_cell: Option<usize>,
    pub leaf: Option<usize>,
    pub material: Option<usize>,
    pub center_m: Option<[f64; 3]>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Interval {
    pub peak: Pressure,
    pub max_volume_m3: f64,
    pub active_s: f64,
    pub volume_time_m3_s: f64,
    pub peak_after_s: Option<f64>,
    pub elapsed_s: f64,
}
impl Interval {
    pub(super) fn include(&mut self, p: Pressure, dt: f64) {
        self.elapsed_s += dt;
        if p.max_pa > self.peak.max_pa {
            self.peak = p;
            self.peak_after_s = Some(self.elapsed_s);
        }
        self.max_volume_m3 = self.max_volume_m3.max(p.pressurized_m3);
        if p.pressurized_cells > 0 {
            self.active_s += dt;
        }
        self.volume_time_m3_s += p.pressurized_m3 * dt;
    }
}
impl Outcome {
    pub fn pressure_csv(&self, path: &std::path::Path) -> Result<()> {
        ensure!(
            self.project.mixed_pressure && !self.readings.is_empty(),
            "Keine Flüssigwasserdruckreihe"
        );
        let mut out = csv::Writer::from_path(path)?;
        out.write_record([
            "utc",
            "end_max_pa",
            "end_volume_m3",
            "end_cells",
            "peak_pa",
            "at_s",
            "at_x_m",
            "at_y_m",
            "at_z_m",
            "material_index",
            "root_index",
            "leaf_index",
            "max_volume_m3",
            "active_s",
            "volume_time_m3_s",
            "elapsed_s",
        ])?;
        for r in &self.readings {
            let p = r
                .liquid_pressure
                .ok_or_else(|| anyhow::anyhow!("Druckwerte fehlen"))?;
            let a = r
                .pressure_interval
                .ok_or_else(|| anyhow::anyhow!("Intervall fehlt"))?;
            let xyz = a.peak.center_m;
            out.serialize((
                r.end.to_rfc3339(),
                p.max_pa,
                p.pressurized_m3,
                p.pressurized_cells,
                a.peak.max_pa,
                a.peak_after_s,
                xyz.map(|v| v[0]),
                xyz.map(|v| v[1]),
                xyz.map(|v| v[2]),
                a.peak.material,
                a.peak.root_cell,
                a.peak.leaf,
                a.max_volume_m3,
                a.active_s,
                a.volume_time_m3_s,
                a.elapsed_s,
            ))?;
        }
        out.flush()?;
        Ok(())
    }
}
impl Pressure {
    fn compatible(&self, p: &Project) -> bool {
        let loaded = self.max_pa > 0.;
        let positions = match (self.root_cell, self.leaf, self.material, self.center_m) {
            (Some(j), Some(_), Some(m), Some(c)) => {
                loaded
                    && m < p.materials.len()
                    && p.cells.get(j) == Some(&Some(m))
                    && c.iter().enumerate().all(|(i, x)| {
                        x.is_finite() && *x >= p.axes[i][0] && *x <= *p.axes[i].last().unwrap()
                    })
            }
            (None, None, None, None) => !loaded,
            _ => false,
        };
        positions
            && self.max_pa.is_finite()
            && self.max_pa >= 0.
            && self.pressurized_m3.is_finite()
            && self.pressurized_m3 >= 0.
            && (self.pressurized_m3 > 0.) == loaded
            && (self.pressurized_cells > 0) == loaded
    }
}
pub(super) fn valid(p: &Project, r: &observations::Reading) -> bool {
    if !p.mixed_pressure {
        return r.pressure_interval.is_none() && r.liquid_pressure.is_none();
    }
    let (Some(a), Some(b)) = (r.pressure_interval, r.liquid_pressure) else {
        return false;
    };
    b.compatible(p)
        && a.peak.compatible(p)
        && a.peak.max_pa >= b.max_pa
        && a.max_volume_m3 >= b.pressurized_m3
        && a.max_volume_m3 >= a.peak.pressurized_m3
        && a.active_s >= 0.
        && a.active_s <= a.elapsed_s + 1e-6
        && (0.0..=3600.000001).contains(&a.elapsed_s)
        && a.volume_time_m3_s >= 0.
        && a.volume_time_m3_s <= a.active_s * a.max_volume_m3 + 1e-9
        && a.peak_after_s.is_some() == (a.peak.max_pa > 0.)
        && a.peak_after_s.is_none_or(|t| {
            (t > 0. && t <= a.elapsed_s)
                || (t == 0.
                    && a.elapsed_s == 0.
                    && p.climate.window().is_some_and(|s| {
                        s.warmup_hours > 0 && s.dates().is_ok_and(|(x, _)| x == r.end)
                    }))
        })
}
