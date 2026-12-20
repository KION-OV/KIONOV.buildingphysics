//! Solar protection, Annex 8 §§4.5, 5.3–5.5 and A.12. A glazing type, the
//! device in the closed position, and the seasonal window results are distinct.
use super::super::boundary::Boundary;
use super::*;
use crate::model::Opening;
mod assessment;
mod cooling;
mod export;
pub use cooling::Cooling;
mod input;
#[cfg(test)]
mod tests;
pub(super) use assessment::audit;
pub use export::reason;
pub(super) use export::write;
pub(in crate::klimahaus::static137) use input::{feed, finish};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Unknown,
    None,
    Interior,
    Exterior,
    Chamber,
    Sealed,
    Fixed,
    Projection,
}
impl Kind {
    pub const ALL: [Self; 8] = [
        Self::Unknown,
        Self::None,
        Self::Interior,
        Self::Exterior,
        Self::Chamber,
        Self::Sealed,
        Self::Fixed,
        Self::Projection,
    ];
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t("Noch offen", "Da definire"),
            Self::None => l.t("Ohne Sonnenschutz", "Nessuna schermatura"),
            Self::Interior => l.t("Beweglich innen", "Mobile interna"),
            Self::Exterior => l.t("Beweglich außen, zugänglich", "Mobile esterna accessibile"),
            Self::Chamber => l.t(
                "Äußere Glaskammer, zugänglich",
                "Camera esterna accessibile",
            ),
            Self::Sealed => l.t("Im Isolierglas, unzugänglich", "Integrata non accessibile"),
            Self::Fixed => l.t("Fest oder filternd außen", "Fissa o filtrante esterna"),
            Self::Projection => l.t("Auskragung des Gebäudes", "Aggetto dell’edificio"),
        }
    }
    pub fn mobile(self) -> bool {
        matches!(
            self,
            Self::Interior | Self::Exterior | Self::Chamber | Self::Sealed
        )
    }
    pub fn limit(self) -> Option<f64> {
        match self {
            Self::Exterior => Some(0.10),
            Self::Chamber | Self::Sealed => Some(0.20),
            Self::Fixed | Self::Projection => Some(0.22),
            _ => None,
        }
    }
    fn position(self) -> usize {
        match self {
            Self::Exterior => 2,
            Self::Interior => 1,
            Self::Chamber | Self::Sealed => 3,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Coating {
    #[default]
    Unknown,
    ThreeFive,
    TwoFive,
    Other,
}

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sealed {
    pub panes: Option<u8>,
    pub coating: Coating,
    pub outer_g: Option<f64>,
    pub warm_edge: Option<bool>,
    pub reflection: Option<f64>,
    pub lab: Option<bool>,
    pub monitored: Option<bool>,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Projection {
    /// Depth and clear distance from the edge of the opening in metres.
    pub depth: f64,
    pub gap: f64,
}
impl Projection {
    pub fn ratio(self, span: f64) -> f64 {
        if span > 0. {
            self.depth / (self.gap + span / 2.)
        } else {
            0.
        }
    }
    fn valid(self) -> bool {
        (0.0..=10000.).contains(&self.depth)
            && (0.0..=10000.).contains(&self.gap)
            && (self.depth > 0. || self.gap == 0.)
    }
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Device {
    pub kind: Kind,
    /// 1-based position in the installed template's list. Zero is unselected.
    pub product: u8,
    /// Declared g of glazing + movable screen (closed), or glazing + fixed screen.
    pub gtot: Option<f64>,
    pub absorption: Option<f64>,
    pub transmission: Option<f64>,
    pub top: Projection,
    pub left: Projection,
    pub right: Projection,
    /// External object, measured from the window centre (R and S).
    pub obstruction: Projection,
    pub sealed: Sealed,
    pub replaced: Option<bool>,
    pub constrained: bool,
    pub reference: String,
}
impl Device {
    pub fn has_projection(&self) -> bool {
        self.top.depth > 0. || self.left.depth > 0. || self.right.depth > 0.
    }
    pub fn winter(&self, dir: Option<usize>, width: f64, height: f64) -> Option<bool> {
        if self.kind == Kind::Fixed {
            return Some(true);
        }
        let d = dir?;
        Some(
            !matches!(d, 0 | 1 | 7)
                && (self.top.ratio(height) > 2.
                    || self.left.ratio(width) > 2.
                    || self.right.ratio(width) > 2.),
        )
    }
    pub fn fixed_g(&self) -> Option<f64> {
        if self.kind == Kind::Fixed {
            self.gtot
        } else {
            None
        }
    }
    fn validate(&self, id: u32) -> Result<()> {
        let optical = [
            self.gtot,
            self.absorption,
            self.transmission,
            self.sealed.outer_g,
            self.sealed.reflection,
        ];
        ensure!(
            id > 0
                && self.reference.chars().count() <= 160
                && !self.reference.chars().any(char::is_control)
                && optical
                    .into_iter()
                    .flatten()
                    .all(|v| (0.0..=1.0).contains(&v))
                && self
                    .absorption
                    .zip(self.transmission)
                    .is_none_or(|(a, t)| a + t <= 1. + 1e-10)
                && self.sealed.panes.is_none_or(|x| (1..=12).contains(&x))
                && self.top.valid()
                && self.left.valid()
                && self.right.valid()
                && self.obstruction.valid()
                && (self.obstruction.depth == 0. || self.obstruction.gap > 0.)
                && (self.kind.mobile()
                    || (self.product == 0
                        && self.absorption.is_none()
                        && self.transmission.is_none()))
                && (self.kind == Kind::Fixed || self.kind.mobile() || self.gtot.is_none())
                && (self.kind == Kind::Sealed || self.sealed == Sealed::default()),
            "F-{id} · Sonnenschutz und Abstände prüfen / Verificare schermatura e distanze"
        );
        Ok(())
    }
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub detailed: bool,
    pub complete: bool,
    pub windows: BTreeMap<u32, Device>,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.windows.len() <= 151, "Sonnenschutz / Schermature");
        for (id, m) in &self.windows {
            m.validate(*id)?;
        }
        Ok(())
    }
}
pub fn direction(azimuth: f64) -> usize {
    ((azimuth.rem_euclid(360.) + 22.5) / 45.).floor() as usize % 8
}
pub fn compass(dir: Option<usize>, l: Lang) -> &'static str {
    const DE: [&str; 8] = ["N", "NO", "O", "SO", "S", "SW", "W", "NW"];
    const IT: [&str; 8] = ["N", "NE", "E", "SE", "S", "SO", "O", "NO"];
    dir.and_then(|i| if l == Lang::De { DE.get(i) } else { IT.get(i) })
        .copied()
        .unwrap_or("–")
}
pub struct Window<'a> {
    pub opening: &'a Opening,
    pub face: &'a crate::model::Face,
    pub zone: usize,
    pub azimuth: Option<f64>,
    pub direction: Option<usize>,
}
pub fn windows<'a>(c: &'a Case, north: Option<f64>) -> Vec<Window<'a>> {
    let mut list = Vec::new();
    for f in &c.model.faces {
        let Some((Boundary::Wall, zone)) = Boundary::face(c, f, false) else {
            continue;
        };
        let azimuth = north.map(|n| f.bearing(n).rem_euclid(360.));
        for opening in f.openings.iter().filter(|o| o.window()) {
            list.push(Window {
                opening,
                face: f,
                zone,
                azimuth,
                direction: azimuth.map(direction),
            });
        }
    }
    list
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: u32,
    pub zone: usize,
    pub row: Option<usize>,
    pub direction: Option<usize>,
    pub azimuth: Option<f64>,
    pub kind: Kind,
    pub winter_shade: Option<bool>,
    pub g: Option<f64>,
    pub closed: Option<f64>,
    pub winter: Option<f64>,
    pub summer: Option<f64>,
    pub limit: Option<f64>,
    pub outcome: Outcome,
    pub requirement: Outcome,
    pub reasons: Vec<String>,
}
impl Entry {
    pub fn proof(&self) -> Option<f64> {
        match self.kind {
            Kind::Projection => self.summer,
            Kind::Fixed => self.g,
            Kind::Exterior | Kind::Chamber | Kind::Sealed => self.closed,
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summary {
    #[serde(default)]
    pub cold: bool,
    #[serde(skip)]
    pub products: Vec<(u8, String)>,
    pub configured: bool,
    pub site_hdd: Option<f64>,
    pub official_hdd: Option<f64>,
    pub zone: String,
    pub specific: Option<f64>,
    pub limit: Option<f64>,
    pub applicable: usize,
    pub qualified: usize,
    pub entries: Vec<Entry>,
}
