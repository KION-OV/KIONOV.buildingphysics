//! Small, closed, initially stagnant pockets with opposing surfaces.
//! Each control volume stores total water, including condensate, and total
//! enthalpy. No fictitious sorption capacity and no liquid conduction in air.
//! Diffusion and a local radiative approximation only. No ventilation,
//! convection loop, drainage, view factors, frost or surface-film location.
use super::{Material, saturation};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct AirGap {
    pub normal: usize,
    pub thickness_mm: f64,
    pub emissivities: [f64; 2],
}

impl AirGap {
    fn check(&self) -> Result<()> {
        ensure!(
            self.normal < 3
                && (0.01..=300.).contains(&self.thickness_mm)
                && self.emissivities.iter().all(|e| (0. ..=1.).contains(e)),
            "Luftspalt benötigt eine gültige Normale, 0,01 bis 300 mm lichte Weite und zwei Emissionsgrade zwischen 0 und 1."
        );
        Ok(())
    }

    /// The gap length is geometric, *never* the width of the current cell.
    /// Plane parallel grey surfaces, unit view factor, first-order radiation
    /// coefficient. Applying this only along the gap avoids heat spreading
    /// tangentially by an inflated isotropic air conductivity.
    fn radiation(self, t: f64, axis: usize) -> f64 {
        let [a, b] = self.emissivities;
        if axis != self.normal || a * b == 0. {
            return 0.;
        }
        0.001 * self.thickness_mm * 4. * 5.670374419e-8 * (273.15 + t).max(0.).powi(3)
            / (1. / a + 1. / b - 1.)
    }
}

pub fn vapor_capacity(t: f64) -> f64 {
    saturation(t) / (461.5 * (273.15 + t).max(100.))
}

impl Material {
    pub fn still_air(normal: usize, thickness_mm: f64) -> Self {
        Self {
            name:"Ruhende Luft · geschlossener Spalt".into(),
            source:"Modellannahme für trockene Luft bei 20 °C und rund 1013 hPa, parallele graue Flächen".into(),
            import_notes:vec![],lambda_curves:Default::default(),
            air_gap:Some(AirGap{normal,thickness_mm,emissivities:[0.9,0.9]}),
            density:1.204,heat_capacity:1006.,lambda_dry:0.0257,
            lambda_temperature_slope:0.000075,lambda_slope:0.,mu:1.,
            retention:vec![],liquid:vec![],vapor:None,adsorption:vec![],
            redistribution:vec![],drying:vec![],adsorption_tau:vec![],dynamic_tau:None,
            scan_span:0.,rpm:None,pore_lock:None,dual:None,lambda_by_rh:false,
            thermal_table:None,lambda_rh:vec![],slow_fraction:0.,relaxation_h:0.,
            liquid_axes:[1.;3],thermal_axes:[1.;3],vapor_axes:[1.;3],
        }
    }

    pub(super) fn check_gap(&self, gap: AirGap) -> Result<()> {
        gap.check()?;
        ensure!(
            self.retention.is_empty()
                && self.liquid.is_empty()
                && self.vapor.is_none()
                && self.adsorption.is_empty()
                && self.redistribution.is_empty()
                && self.drying.is_empty()
                && self.adsorption_tau.is_empty()
                && self.dynamic_tau.is_none()
                && self.scan_span == 0.
                && self.rpm.is_none()
                && !self.has_pools()
                && !self.lambda_by_rh
                && self.thermal_table.is_none()
                && self.lambda_rh.is_empty()
                && self.slow_fraction == 0.
                && self.relaxation_h == 0.
                && self.lambda_slope == 0.
                && self.mu == 1.
                && self.liquid_axes == [1.; 3]
                && self.thermal_axes == [1.; 3]
                && self.vapor_axes == [1.; 3],
            "Für den geschlossenen Luftspalt sind Sorption, kapillare Leitfähigkeit und manuelle Achsfaktoren ausgeschlossen."
        );
        Ok(())
    }

    #[inline]
    pub fn normal_lambda(&self, t: f64, lambda: f64, axis: usize) -> f64 {
        if let Some(gap) = self.air_gap {
            lambda + gap.radiation(t, axis)
        } else {
            lambda * self.thermal_axes[axis]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gap_radiation_matches_parallel_plates_in_small_temperature_limit() -> Result<()> {
        let mut m = Material::still_air(2, 12.5);
        m.validate()?;
        let t = 12.;
        let d: f64 = 0.1;
        let a: f64 = t + 273.15;
        let direct =
            5.670374419e-8 * ((a + d).powi(4) - (a - d).powi(4)) / (2. * d) / (2. / 0.9 - 1.);
        let calc = (m.normal_lambda(t, m.lambda_dry, 2) - m.lambda_dry) / 0.0125;
        assert!((calc - direct).abs() < 1e-6);
        assert_eq!(m.normal_lambda(t, m.lambda_dry, 0), m.lambda_dry);
        m.air_gap.as_mut().unwrap().emissivities[0] = 0.;
        assert_eq!(m.normal_lambda(t, m.lambda_dry, 2), m.lambda_dry);
        m.liquid.push([1., -9.]);
        assert!(m.validate().is_err());
        Ok(())
    }
}
