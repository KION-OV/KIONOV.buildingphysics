//! Anlage 8 §§ 4.1, 4.2, 5.6 and A.11. The heat-loss schedule is
//! kept by default. A documented, explicit exemption needs a second class check.
use super::*;
use crate::{
    klimahaus::details,
    library::joints::{Kind, Line},
};
mod assessment;
mod balance;
pub use balance::{Balance, Posting};
mod export;
pub mod numerical;
pub mod placement;
pub mod plinth;
pub mod resolve;
#[cfg(test)]
mod tests;
mod transfer;
pub(super) use assessment::audit;
pub use assessment::reason;
pub(super) use export::write;
pub(crate) use transfer::conductance;
pub(in crate::klimahaus::static137) use transfer::feed;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Work {
    #[default]
    Unknown,
    New,
    Renovated,
    Existing,
}
impl Work {
    pub const ALL: [Self; 4] = [Self::Unknown, Self::New, Self::Renovated, Self::Existing];
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t("Eingriff offen", "Intervento da indicare"),
            Self::New => l.t("Neuer Anschluss", "Nuovo nodo"),
            Self::Renovated => l.t(
                "Bestand, von Sanierung betroffen",
                "Esistente interessato dall’intervento",
            ),
            Self::Existing => l.t("Bestand, unverändert", "Esistente non interessato"),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    Unknown,
    Catalogue,
    ExistingFem,
    Fem,
    Electric,
    Water,
}
impl Method {
    pub const ALL: [Self; 6] = [
        Self::Unknown,
        Self::Catalogue,
        Self::ExistingFem,
        Self::Fem,
        Self::Electric,
        Self::Water,
    ];
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t("Kein Nachweis ausgewählt", "Nessuna verifica selezionata"),
            Self::Catalogue => l.t("KlimaHaus Anschlusskatalog", "Catalogo nodi CasaClima"),
            Self::ExistingFem => l.t(
                "KlimaHaus FEM für Bestand",
                "Analisi FEM CasaClima per l’esistente",
            ),
            Self::Fem => l.t("FEM nach UNI EN ISO 10211", "FEM secondo UNI EN ISO 10211"),
            Self::Electric => l.t(
                "Aktiver Schutz mit Heizband",
                "Protezione con cavo scaldante",
            ),
            Self::Water => l.t("Aktiver Schutz mit Warmwasser", "Protezione ad acqua calda"),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Face {
    #[default]
    Opaque,
    Wardrobe,
    Up,
    Horizontal,
    Down,
}
impl Face {
    pub const ALL: [Self; 5] = [
        Self::Opaque,
        Self::Wardrobe,
        Self::Up,
        Self::Horizontal,
        Self::Down,
    ];
    pub fn rsi(self) -> f64 {
        match self {
            Self::Opaque => 0.25,
            Self::Wardrobe => 1.,
            Self::Up => 0.1,
            Self::Horizontal => 0.13,
            Self::Down => 0.17,
        }
    }
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Opaque => l.t("Opak oder Ecke", "Opaco o angolo"),
            Self::Wardrobe => l.t("Hinter Schrank", "Dietro un armadio"),
            Self::Up => l.t("Fenster oder Tür · nach oben", "Serramento · verso l’alto"),
            Self::Horizontal => l.t("Fenster oder Tür · horizontal", "Serramento · orizzontale"),
            Self::Down => l.t(
                "Fenster oder Tür · nach unten",
                "Serramento · verso il basso",
            ),
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Proof {
    pub work: Work,
    pub method: Method,
    pub face: Face,
    pub reference: String,
    pub psi_report: bool,
    /// Explicit confirmation, subject to a matching report and the final class.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub omit_resolved: bool,
    pub surface: Option<f64>,
    pub interior: Option<f64>,
    pub exterior: Option<f64>,
    pub rsi: Option<f64>,
    pub rse: Option<f64>,
    /// Confirmation of corrected boundaries against soil or unheated rooms.
    pub corrected: bool,
    pub validated: bool,
    pub comparable: bool,
    pub impossible: bool,
    pub best_practice: bool,
    pub relative_humidity: Option<f64>,
    pub sensor: Option<bool>,
    pub watts_per_m: Option<f64>,
}
impl Proof {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.reference.len() <= 500
                && !self.reference.chars().any(char::is_control)
                && [self.surface, self.interior, self.exterior]
                    .into_iter()
                    .flatten()
                    .all(|n| (-80.0..=100.0).contains(&n))
                && [self.rsi, self.rse]
                    .into_iter()
                    .flatten()
                    .all(|n| (0.0..=10.).contains(&n))
                && self
                    .relative_humidity
                    .is_none_or(|v| (0.0..=100.).contains(&v))
                && self.watts_per_m.is_none_or(|v| (0.0..=10000.).contains(&v)),
            "Anschlussnachweis / Verifica nodo"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    /// Opt in to the statutory fallback in demonstration projects, too.
    pub conservative: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub installation: BTreeMap<String, placement::Profile>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub rafts: BTreeMap<String, plinth::Spec>,
    pub types: BTreeMap<String, Proof>,
    pub places: BTreeMap<String, Proof>,
    /// Zone IDs of rooms with actual supply or exhaust terminals.
    pub terminals: BTreeSet<String>,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.installation.len() <= 10000
                && self.types.len() <= 10000
                && self.places.len() <= 10000
                && self.terminals.len() <= 10000
                && self.terminals.iter().all(|s| !s.trim().is_empty()
                    && s.len() <= 1024
                    && !s.chars().any(char::is_control)),
            "Anschlüsse / Nodi"
        );
        plinth::validate(self)?;
        for (k, v) in &self.installation {
            placement::validate(k, v)?;
        }
        for (k, v) in self.types.iter().chain(&self.places) {
            ensure!(hex(k), "Anschluss / Nodo · {k}");
            v.validate()?;
        }
        Ok(())
    }
    pub fn proof(&self, q: &Link) -> Proof {
        self.places
            .get(&q.place)
            .or_else(|| self.types.get(&q.token))
            .cloned()
            .unwrap_or_default()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Demo,
    Model,
    Fallback,
    Resolved,
    None,
}
impl Origin {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Model => l.t("Modell", "Modello"),
            Self::Demo => l.t("Beispielannahme", "Ipotesi di esempio"),
            Self::Fallback => l.t("Ersatzwert A.11", "Valore convenzionale A.11"),
            Self::Resolved => l.t("Gelöst nach A.11", "Risolto secondo A.11"),
            Self::None => "–",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Link {
    pub id: String,
    pub detail: String,
    /// Derived navigation for a live run. Never trust a saved route to an assembly.
    #[serde(skip)]
    pub(crate) slab_key: Option<String>,
    #[serde(skip)]
    pub(crate) plan_label: String,
    pub token: String,
    pub place: String,
    pub kind: Kind,
    pub zones: Vec<usize>,
    pub parts: Vec<String>,
    pub metres: f64,
    pub ground: bool,
    pub unheated: bool,
    pub psi: Option<f64>,
    pub origin: Origin,
    pub source: String,
    pub row: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<resolve::Decision>,
}
impl Link {
    /// Same component marks as the drawing, with raw identifiers retained for search.
    pub(crate) fn component_marks(&self) -> std::borrow::Cow<'_, str> {
        if self.plan_label.is_empty() {
            self.parts.join(" / ").into()
        } else {
            self.plan_label.as_str().into()
        }
    }
    pub fn opening(&self) -> Option<&str> {
        self.parts
            .iter()
            .find(|k| k.starts_with("F-") || k.starts_with("T-"))
            .map(String::as_str)
    }
    pub fn rooms(&self) -> String {
        self.zones
            .iter()
            .map(|n| format!("R{n}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    #[serde(flatten)]
    pub link: Link,
    pub work: Work,
    pub method: Method,
    pub minimum: Option<f64>,
    pub surface: Option<f64>,
    pub f_rsi: Option<f64>,
    pub required_rsi: f64,
    pub outcome: Outcome,
    pub reasons: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summary {
    pub checks_active: bool,
    pub repair: bool,
    pub gold: bool,
    pub zone: String,
    pub coldest: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soil: Option<plinth::Month>,
    pub ventilation: bool,
    pub ventilation_capacity: Option<f64>,
    pub heated_volume: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance: Option<Balance>,
    pub rows: Vec<Row>,
}
