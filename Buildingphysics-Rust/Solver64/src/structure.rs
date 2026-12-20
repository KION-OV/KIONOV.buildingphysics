//! Prescribed chamber hypotheses. Only validation::wall_grid activates these.
//! All areas are normal to the 1-D flux. Never assign a material property
//! measured in a cup to a layer contact, a foil or a net air leak.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Variant {
    #[default]
    Base,
    SurfaceLow,
    SurfaceHigh,
    ContactLow,
    ContactHigh,
    AirLow,
    AirHigh,
}
impl Variant {
    pub(super) fn split(self, name: &str, f: Local) -> f64 {
        let scale = match self {
            Self::SurfaceLow => 0.15,
            Self::SurfaceHigh => 0.45,
            _ => return 0.,
        };
        if matches!(name, "CS" | "WF") {
            scale * rh(f).powi(2)
        } else {
            0.
        }
    }
    // Per half-contact [m of air, m of the adjacent material].
    pub(super) fn contact(self, a: Local, b: Local) -> [f64; 2] {
        let sd = match self {
            Self::ContactLow => 0.002,
            Self::ContactHigh => 0.010,
            _ => return [0.; 2],
        };
        let half = 0.5 * sd * (1. - 0.9 * (0.5 * (rh(a) + rh(b))).powi(2));
        [half, 0.1 * half]
    }
    // Exchange of equal amounts of dry air both ways in MW, kg/(m s).
    pub(super) fn mixing(self, name: &str) -> f64 {
        match self {
            Self::AirLow if name == "MW" => 1.2e-6,
            Self::AirHigh if name == "MW" => 6.0e-6,
            _ => 0.,
        }
    }
}
fn rh(f: Local) -> f64 {
    (f.pressure / saturation(f.t)).clamp(0., 1.)
}

// Added liquid-equivalent mass, vapour mass, derivative of total correction
// wrt face suction, and sensible heat beyond that carried by net vapour.
// g [kg/(s Pa)], k [kg dry air/s]. For an arm, all rates are per m².
pub(super) fn correction(
    a: Local,
    t: f64,
    pv: f64,
    kelvin: f64,
    g: f64,
    split: f64,
    k: f64,
) -> [f64; 4] {
    if split > 0. {
        let phi = pv / saturation(t);
        let pm = saturation(0.5 * (a.t + t));
        return [
            split * g * pm * (rh(a) - phi),
            -split * g * (a.pressure - pv),
            split * g * (pm * phi - pv) / kelvin,
            0.,
        ];
    }
    if k > 0. {
        const P: f64 = 101325.;
        let w = |v: f64| 0.622 * v / (P - v);
        let wa = w(a.pressure);
        let wb = w(pv);
        return [
            0.,
            k * (wa - wb),
            k * 0.622 * P / (P - pv).powi(2) * pv / kelvin,
            k * (1005. + CV * wa.min(wb)) * (a.t - t),
        ];
    }
    [0.; 4]
}
impl Domain {
    pub(super) fn modified_bulk(
        &self,
        e: &Link,
        name: &str,
        a: Local,
        b: Local,
        g: f64,
        liquid: f64,
        conduction: f64,
    ) -> [f64; 2] {
        let split = 0.5 * (self.variant.split(name, a) + self.variant.split(name, b));
        let k = self.variant.mixing(name) * e.area / (e.da + e.db);
        let [film, dv, _, sensible] = correction(a, b.t, b.pressure, self.kelvin(b.t), g, split, k);
        let gas = g * (a.pressure - b.pressure) + dv;
        let heat = conduction
            + liquid * CW * upwind(liquid, a.t, b.t)
            + film * CW * upwind(film, a.t, b.t)
            + gas * (LATENT + CV * upwind(gas, a.t, b.t))
            + sensible;
        [liquid + film + gas, heat / MEGA]
    }
}

#[cfg(test)]
#[path = "../dev/struktur-tests.rs"]
mod tests;
