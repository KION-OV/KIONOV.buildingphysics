//! Anlage 8 A.9. Only explicitly selected dormers on a real model slope
//! may use the continuous opaque roof calculation. Their projected areas
//! identify parts of the existing roof and never create extra surfaces.
use super::*;
use crate::{
    klimahaus::{Inventory as Envelope, area, geometry::atria::polygon},
    model::{Model, Pt},
};
use glam::DVec2;
use review::{Outcome, opaque, sun};
mod assess;
mod export;
mod shape;
#[cfg(test)]
mod tests;
pub use assess::read;
pub(super) use export::write;
pub(in crate::klimahaus) use shape::apply;
pub use shape::{candidates, proposal};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub total: Option<usize>,
    pub all_confirmed: bool,
    pub items: Vec<Entry>,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self.total.is_none() && !self.all_confirmed && self.items.is_empty()
    }
    pub fn check(&self) -> Result<()> {
        if self.empty() {
            return Ok(());
        }
        ensure!(
            self.total.is_none_or(|n| n > 0 && n <= 10000)
                && !self.items.is_empty()
                && self.items.len() <= 128,
            "A.9 · Anzahl der Gauben prüfen / Verificare il numero di abbaini"
        );
        ensure!(
            self.items.iter().map(|x| x.points.len()).sum::<usize>() <= 4096,
            "A.9 · Max. 4096 Punkte / punti"
        );
        for (i, q) in self.items.iter().enumerate() {
            q.check().with_context(|| format!("DG-{:02}", i + 1))?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Entry {
    pub room: String,
    pub points: Vec<Pt>,
    /// One value is the explicitly declared common U for all cheeks.
    /// Additional values can be entered for different constructions.
    pub sides: Vec<Option<f64>>,
    pub junction: Option<bool>,
    pub unglazed: bool,
    pub windows: Vec<Glazing>,
    pub confirmed: bool,
    pub reference: String,
}
impl Entry {
    pub fn check(&self) -> Result<()> {
        ensure!(
            !self.room.is_empty()
                && [&self.room, &self.reference]
                    .into_iter()
                    .all(|s| s.len() <= 1024 && !s.chars().any(|c| c.is_control())),
            "A.9 · Raum und Bezug prüfen / Verificare locale e riferimento"
        );
        ensure!(
            polygon::simple(&self.points),
            "A.9 · Kontur prüfen / Verificare perimetro"
        );
        ensure!(
            self.sides.len() <= 24
                && self
                    .sides
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && *v > 0.),
            "A.9 · U-Werte der Gaubenseiten / Trasmittanze delle pareti"
        );
        ensure!(
            self.windows.len() <= 64 && (!self.unglazed || self.windows.is_empty()),
            "A.9 · Verglasung prüfen / Verificare vetrate"
        );
        for g in &self.windows {
            g.check()?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Glazing {
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// Bearing in model coordinates, clockwise from +Y. None follows
    /// the downslope direction of this roof plane.
    pub plan_deg: Option<f64>,
    pub protected: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declaration: Option<review::daylight::Declaration>,
}
impl Glazing {
    pub fn check(&self) -> Result<()> {
        ensure!(
            [self.width, self.height]
                .into_iter()
                .flatten()
                .all(|n| n > 0. && n.is_finite() && n <= 100.)
                && self
                    .plan_deg
                    .is_none_or(|d| d.is_finite() && (0.0..360.).contains(&d)),
            "A.9 · Fenstermaße und Richtung / Misure e orientamento finestre"
        );
        if let Some(q) = &self.declaration {
            q.validate()?;
            if let Some(glass) = q.glass_m2 {
                ensure!(
                    self.width
                        .zip(self.height)
                        .is_some_and(|(w, h)| glass <= w * h + 1e-8),
                    "A.9 · Glasfläche und Fenstermaße prüfen / Verificare superficie vetrata e dimensioni"
                );
            }
        }
        Ok(())
    }
}
#[derive(Debug, Clone)]
pub struct Candidate {
    pub zone: usize,
    pub floor: usize,
    pub key: String,
    pub source: String,
    pub normal: DVec2,
    pub ridge: f64,
    pub sign: f64,
    pub plan_deg: f64,
    pub pitch: f64,
    pub roof_m2: f64,
}
impl Candidate {
    pub fn contains(&self, m: &Model, p: &[Pt]) -> bool {
        p.iter()
            .all(|q| self.sign * (self.normal.dot(q.v()) - self.ridge) >= -1e-8)
            && polygon::contained(p, m.zones[self.zone].outline())
    }
    pub fn section_m2(&self, p: &[Pt]) -> f64 {
        area(p) / self.pitch.to_radians().cos()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Projection {
    pub id: String,
    pub room: usize,
    pub floor: usize,
    pub key: String,
    pub source: String,
    pub pitch: f64,
    pub plan_deg: f64,
    pub north: Option<f64>,
    pub projected_m2: f64,
    pub patch_m2: f64,
    pub roof_m2: f64,
    pub entry: Entry,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Window {
    pub id: String,
    pub input: Glazing,
    pub azimuth: Option<f64>,
    pub direction: Option<usize>,
    pub area: Option<f64>,
    pub exception: Option<String>,
    pub shade: Outcome,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub position: Projection,
    pub row: Option<usize>,
    pub sheet: Option<usize>,
    pub roof_u: Option<f64>,
    pub area_ok: bool,
    pub match_u: Outcome,
    pub shelter: Outcome,
    pub windows: Vec<Window>,
    pub outcome: Outcome,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summary {
    pub total: Option<usize>,
    pub all_confirmed: bool,
    pub zone: String,
    pub climate: Outcome,
    pub count: Outcome,
    pub outcome: Outcome,
    pub rows: Vec<Row>,
}
impl Summary {
    pub fn eligible(&self) -> bool {
        self.outcome == Outcome::Met
    }
}
