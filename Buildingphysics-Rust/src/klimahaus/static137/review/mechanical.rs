//! Ventilation data, Annex B and technical checks under §§ 6.6 and 7.7.
//! A product test point is distinct from the chosen ventilation design flow.
use super::*;
use generator::{Finding, Stage};
mod audit;
pub mod catalogue;
mod checks;
mod export;
mod feed;
mod nature;
pub use nature::NatureFlow;
#[cfg(test)]
mod tests;
pub(super) use audit::audit;
pub use catalogue::{Catalogue, Point};
pub(super) use export::write;
pub(in super::super) use feed::apply;

macro_rules! options{
    ($name:ident, $first:ident: $d:literal,$i:literal $(, $variant:ident: $de:literal,$it:literal)* $(,)?)=>{
        #[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq,Default)]
        #[serde(rename_all="snake_case")]
        pub enum $name {#[default] $first, $($variant,)*}
        impl $name{
            pub const ALL:&'static[Self]=&[Self::$first,$(Self::$variant,)*];
            pub fn label(self,l:Lang)->&'static str{
                match self {Self::$first=>l.t($d,$i),$(Self::$variant=>l.t($de,$it),)*}
            }
        }
    };
}

options!(Kind,Unknown:"Geräteart wählen","Indicare il tipo",
    Central:"Zentral mit Kanälen","Centralizzato canalizzato",
    Continuous:"Dezentral A · kontinuierlich","Decentralizzato A · continuo",
    Alternating:"Dezentral B · Umschaltbetrieb","Decentralizzato B · alternato",
    Pump:"Zentral mit Wärmepumpe","Canalizzato con pompa di calore");
impl Kind {
    pub fn central(self) -> bool {
        matches!(self, Self::Central | Self::Pump)
    }
    pub fn factor(self) -> f64 {
        if self == Self::Alternating { 0.5 } else { 1. }
    }
    pub fn fallback(self) -> Option<(f64, f64)> {
        match self {
            Self::Unknown => None,
            Self::Central | Self::Pump => Some((70., 50.)),
            Self::Continuous => Some((50., 30.)),
            Self::Alternating => Some((20., 20.)),
        }
    }
}
options!(Source, Unknown:"Quelle klären","Indicare la fonte",
    Catalogue:"Geräteliste der Agentur","Elenco dell’Agenzia",
    Laboratory:"Akkreditierter Prüfbericht","Prova accreditata",
    DefaultValues:"Ersatzwerte gemäß B.2","Valori convenzionali B.2",
    Special:"Vor-Ort-Messung oder Herstellerberechnung","Misura in sito o calcolo del produttore");
options!(Hours, Manual:"Zeit aus der Anlagentechnik","Orario da impianti tecnici",
    Normal:"Betriebszeit nach Nutzung","Orario per destinazione d’uso",
    Sensors:"Intermittierend mit Sensoren","Intermittente con sensori");
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Unit {
    pub kind: Kind,
    pub source: Source,
    pub point: Option<Point>,
    pub stage: Stage,
    pub name: String,
    pub reference: String,
    pub special: Option<bool>,
    pub exchanger: Option<bool>,
    pub enthalpy: Option<bool>,
    pub summer: bool,
    pub hours: Hours,
    pub occupied: Option<f64>,
    pub sensors: Option<bool>,
    /// Total supply at normal use, before applying the 1/2 factor to type B.
    pub gross_flow: Option<f64>,
    /// Stable model ids belonging to the ventilated volume.
    pub zones: BTreeSet<String>,
    pub bypass: Option<bool>,
    pub levels: Option<usize>,
    pub panel: Option<bool>,
    pub opposed: Option<bool>,
    pub multizone: Option<bool>,
    pub extra_test: Option<bool>,
    pub noise: Option<f64>,
    pub balanced: Option<bool>,
    pub automatic: Option<bool>,
    pub away: Option<f64>,
    pub previous_recovery: Option<bool>,
    pub recovery_checked: Option<bool>,
    pub insulated: Option<bool>,
    pub energy_report: Option<bool>,
    pub counter_cross: Option<bool>,
    pub balanced_point: Option<f64>,
}
impl Unit {
    pub fn selected(&self) -> Option<&Point> {
        self.point
            .as_ref()
            .filter(|_| self.source == Source::Catalogue)
    }
    pub fn kind(&self) -> Kind {
        self.selected().map_or(self.kind, |p| p.kind)
    }
    pub fn title(&self) -> String {
        self.selected()
            .map_or_else(|| self.name.clone(), |p| p.title.clone())
    }
    pub fn expected(&self, usage: usize) -> Option<f64> {
        if self.hours == Hours::Sensors && self.sensors == Some(true) {
            return Some(12.);
        }
        match usage {
            1 => Some(12.),
            2 | 3 => Some(24.),
            15 => Some(8.),
            _ => self.occupied,
        }
    }
    pub fn volume(&self, c: &Case) -> Option<f64> {
        if self.zones.is_empty() {
            return None;
        }
        let mut volume = 0.;
        let mut count = 0;
        for (i, z) in c.model.zones.iter().enumerate() {
            if self.zones.contains(&z.id) && daylight::heated(c, i) && z.volume > 0. {
                volume += z.volume;
                count += 1;
            }
        }
        (count == self.zones.len() && volume.is_finite()).then_some(volume)
    }
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub devices: BTreeMap<u8, Unit>,
    pub equipped: Option<usize>,
    pub all_building: Option<bool>,
}
fn text_ok(v: &str) -> bool {
    v.len() <= 1024 && !v.chars().any(char::is_control)
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.equipped.is_none_or(|v| v <= 100000),
            "Wohneinheiten / Unità immobiliari"
        );
        let mut seen = BTreeSet::new();
        for (&idx, d) in &self.devices {
            ensure!(
                (1..=ventilation::UNITS as u8).contains(&idx),
                "Lüftungsgerät / Unità VMC · {idx}"
            );
            ensure!(
                text_ok(&d.name)
                    && text_ok(&d.reference)
                    && d.zones
                        .iter()
                        .all(|z| text_ok(z) && !z.trim().is_empty() && seen.insert(z)),
                "Zuweisung und Namen der Räume prüfen / Verificare assegnazione e nomi dei locali · {idx}"
            );
            for (v, limit) in [
                (d.occupied, 24.),
                (d.gross_flow, 1e9),
                (d.noise, 250.),
                (d.away, 1e9),
                (d.balanced_point, 100.),
            ] {
                ensure!(
                    v.is_none_or(|v| (0.0..=limit).contains(&v)),
                    "Lüftungsdaten / Valori VMC · {idx}"
                );
            }
            ensure!(d.levels.is_none_or(|n| n < 10000), "Stufen / Velocità");
            if let Some(p) = &d.point {
                p.validate()?;
            }
            ensure!(
                d.kind() == Kind::Unknown
                    || (d.kind() == Kind::Pump) == services::thermo(idx as usize - 1),
                "Gerät passt nicht zur Zeile / Tipo incompatibile con la riga · {idx}"
            );
        }
        Ok(())
    }
}
impl Audit {
    pub fn alternating(&self, index: usize) -> bool {
        let number = (index + 1) as u8;
        match self.mechanical.devices.get(&number).map(Unit::kind) {
            Some(Kind::Alternating) => true,
            Some(Kind::Unknown) | None => self.indoor.alternating.contains(&number),
            _ => false,
        }
    }
    pub fn capacity(&self, index: usize, maximum: bool) -> Option<f64> {
        if let Some(p) = self
            .mechanical
            .devices
            .get(&((index + 1) as u8))
            .and_then(|u| u.selected())
        {
            if !maximum {
                return Some(p.reference);
            }
            if p.maximum.is_some() {
                return p.maximum;
            }
        }
        self.value(&ventilation::name(
            if maximum { "vent_max" } else { "vent_ref" },
            index,
        ))
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Reading {
    pub number: u8,
    pub title: String,
    pub kind: Kind,
    pub stage: Stage,
    pub source: Source,
    pub count: Option<f64>,
    pub flow: Option<f64>,
    pub volume: Option<f64>,
    pub hours: Option<f64>,
    pub expected: Option<f64>,
    pub recovery: Option<f64>,
    pub latent: Option<f64>,
    pub summer: Option<f64>,
    pub bypass: Option<bool>,
    pub specific: Option<f64>,
    pub reference: Option<f64>,
    pub maximum: Option<f64>,
    pub stations: Vec<(String, f64, f64)>,
    pub checks: Vec<Finding>,
    pub indicators: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nature: Option<NatureFlow>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Summary {
    pub new: bool,
    pub dwelling: bool,
    pub usage: usize,
    pub zone: String,
    pub units: Option<usize>,
    pub rows: Vec<Reading>,
    pub checks: Vec<Finding>,
}
