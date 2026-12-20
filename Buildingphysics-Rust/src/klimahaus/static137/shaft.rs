//! Anlage 8 A.5. The staircase projection only replaces a portion of the
//! separating slab. Stair openings by themselves never define its area.
use super::*;
use crate::{
    klimahaus::{Inventory as Envelope, Surface, area, cad, geometry::atria::polygon},
    model::{Model, Pt},
};
mod check;
mod export;
mod input;
mod shape;
#[cfg(test)]
mod tests;
pub(super) use check::read;
pub use export::write;
pub(super) use input::insert;
pub(in crate::klimahaus) use shape::apply;
pub use shape::{candidates, propose};

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    Lower,
    Upper,
    Open,
}
impl Method {
    pub fn number(self) -> usize {
        match self {
            Self::Lower => 1,
            Self::Upper => 2,
            Self::Open => 3,
        }
    }
    pub fn title(self, l: Lang) -> &'static str {
        match self {
            Self::Lower => l.t(
                "1 · Türen im unbeheizten Geschoss",
                "1 · Porte al piano non riscaldato",
            ),
            Self::Upper => l.t(
                "2 · Tür im beheizten Geschoss",
                "2 · Porta al piano riscaldato",
            ),
            Self::Open => l.t("3 · Ohne Trenntüren", "3 · Senza porte di separazione"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Entry {
    pub lower: String,
    pub upper: String,
    pub stair: String,
    pub method: Method,
    pub points: Vec<Pt>,
    pub whole: bool,
    pub confirmed: bool,
    pub renovation: bool,
    pub row_house: bool,
    pub separates: Option<bool>,
    pub perimeter_seal: Option<bool>,
    pub unit_doors: Option<bool>,
    pub multiple: Option<bool>,
    pub wall_u: Option<f64>,
    pub open_lower: Option<bool>,
    pub open_upper: Option<bool>,
    pub reference: String,
}
impl Entry {
    pub fn check(&self) -> Result<()> {
        ensure!(
            !self.lower.is_empty()
                && !self.upper.is_empty()
                && self.lower != self.upper
                && [&self.lower, &self.upper, &self.stair, &self.reference]
                    .into_iter()
                    .all(|v| v.len() <= 1024 && !v.chars().any(|c| c.is_control())),
            "A.5 · Zuordnung prüfen / Verificare assegnazione"
        );
        ensure!(
            if self.whole {
                self.points.is_empty()
            } else {
                polygon::simple(&self.points)
            },
            "A.5 · Kontur prüfen / Verificare perimetro"
        );
        ensure!(
            self.wall_u.is_none_or(|v| v.is_finite() && v > 0.),
            "A.5 · Wand / Parete · U > 0"
        );
        Ok(())
    }
}
/// Room indices in the model are zero-based. Printed numbers in a
/// Projection always match the floor plan and are one-based.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub lower: usize,
    pub upper: usize,
    pub key: String,
    pub deck: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Projection {
    pub id: String,
    pub lower: usize,
    pub upper: usize,
    pub floor: usize,
    pub key: String,
    pub deck: String,
    pub available: f64,
    pub points: Vec<Pt>,
    pub footprint: f64,
    pub area: f64,
    pub cut: Option<f64>,
    pub flight: Vec<Pt>,
    pub entry: Entry,
}
impl Projection {
    pub fn open(&self) -> bool {
        self.entry.method == Method::Open
    }
    pub fn rooms(&self) -> String {
        format!("R{} / R{}", self.lower, self.upper)
    }
    pub fn label(&self) -> String {
        if self.entry.stair.is_empty() {
            self.id.clone()
        } else {
            format!("{} · {}", self.id, self.entry.stair)
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultRow {
    pub position: Projection,
    pub row: Option<usize>,
    pub assembly: Option<String>,
    pub u: Option<f64>,
    pub factor: Option<f64>,
    pub watts: Option<f64>,
    pub replaced: f64,
    pub surface_ok: bool,
    pub transfer_ok: bool,
    pub scope: Option<bool>,
    pub proof: Option<bool>,
    pub multiple: Option<bool>,
}
impl ResultRow {
    pub fn eligible(&self) -> bool {
        self.surface_ok
            && self.transfer_ok
            && self.scope == Some(true)
            && self.proof == Some(true)
            && self.position.entry.confirmed
    }
}
