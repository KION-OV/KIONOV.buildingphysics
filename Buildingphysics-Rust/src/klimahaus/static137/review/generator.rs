//! Anlage 8 §§ 6.1 and 7.1. The energy model and product evidence
//! have separate roles. Only a deliberate selection of untested raw
//! performance data changes the COP/GUE points used for the calculation.
use super::*;
mod assessment;
mod combustion;
mod export;
mod pump;
mod read;
#[cfg(test)]
mod tests;
pub(super) use assessment::audit;
pub(super) use export::write;
pub(in super::super) use read::feed;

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
options!(Stage,Unknown:"Einbau klären","Indicare intervento",Retained:"Bestehendes Gerät","Generatore esistente",Installed:"Neues Gerät oder Austausch","Nuovo o sostituito");
options!(Source,
    Unknown:"Quelle wählen","Indicare la fonte",
    Catalogue:"KlimaHaus-Datenbank","Banca dati CasaClima",
    Laboratory:"Akkreditierter Prüfbericht","Prova accreditata",
    Raw:"Herstellerangaben ohne Prüfung, 30 % abziehen","Dichiarazione senza prova, riduci del 30 %",
    Adjusted:"Herstellerwerte bereits um 30 % reduziert","Dati del produttore già ridotti del 30 %");
options!(Medium,Unknown:"Quelle angeben","Indicare la sorgente",Air:"Luft","Aria",Brine:"Sole","Salamoia",Water:"Grundwasser","Acqua di falda");
options!(Sink,Unknown:"Abgabe angeben","Indicare l’utenza",Air:"Luft","Aria",Water:"Wasser","Acqua");
options!(Kind,Unknown:"Geräteart wählen","Indicare il tipo",
    Electric:"Elektrische Wärmepumpe","Pompa di calore elettrica",
    Absorption:"Absorptionswärmepumpe","Pompa di calore ad assorbimento",
    Engine:"Gasmotor-Wärmepumpe","Pompa di calore a motore endotermico",
    Standard:"Standardkessel","Caldaia standard",
    Low:"Niedertemperaturkessel","Caldaia a bassa temperatura",
    Condensing:"Brennwertkessel","Caldaia a condensazione",
    GasCondensing:"Gasbrennwertkessel","Caldaia a condensazione a gas",
    AirHeater:"Luftheizer","Generatore d’aria calda",
    Biomass:"Biomassekessel","Caldaia a biomassa",
    Stove:"Holz- oder Pelletofen","Stufa a legna o pellet",
    Resistance:"Elektroheizung","Riscaldamento elettrico",
    WaterHeater:"Elektrischer Warmwasserbereiter","Scaldacqua elettrico",
    District:"Fernwärme","Teleriscaldamento");
impl Kind {
    pub fn pump(self) -> bool {
        matches!(self, Self::Electric | Self::Absorption | Self::Engine)
    }
    pub fn boiler(self) -> bool {
        matches!(
            self,
            Self::Standard
                | Self::Low
                | Self::Condensing
                | Self::GasCondensing
                | Self::AirHeater
                | Self::Biomass
        )
    }
}
pub const MAIN: &str = "WP-H";
pub const WATER: &str = "WP-W";
const SLOTS: [(&str, &str, u32); 8] = [
    (MAIN, HEAT, 114),
    ("K1", HEAT, 136),
    ("K2", HEAT, 161),
    ("FW", HEAT, 186),
    ("EL", HEAT, 197),
    (WATER, DHW, 37),
    ("K-W", DHW, 54),
    ("EL-W", DHW, 30),
];
pub fn extra(key: &str) -> bool {
    key.strip_prefix("X-")
        .and_then(|s| s.parse::<u16>().ok())
        .is_some_and(|n| n > 0 && key == format!("X-{n}"))
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Choice {
    pub stage: Stage,
    pub kind: Kind,
    pub title: String,
    pub reference: String,
    pub rated: Option<f64>,
    pub source: Source,
    pub medium: Medium,
    pub sink: Sink,
    pub fan: Option<bool>,
    pub variable_compressor: Option<bool>,
    pub hot_proof: Option<bool>,
    pub tested: Option<bool>,
    pub cools: Option<bool>,
    pub cooling: Option<f64>,
    pub warm: Option<f64>,
    pub cold: Option<f64>,
    pub use_water: Option<bool>,
    pub high: Option<bool>,
    pub installed: String,
    pub low_temp: Option<bool>,
    pub full: Option<f64>,
    pub part: Option<f64>,
    pub combustion: Option<f64>,
    pub modulating: Option<bool>,
    pub shutter: Option<bool>,
    pub class_five: Option<bool>,
    pub fuel: Option<bool>,
    pub bunker: Option<f64>,
    pub vent: Option<bool>,
    pub automatic: Option<bool>,
    pub buffer: Option<f64>,
    pub priority: Option<bool>,
    pub only: Option<bool>,
    pub outdoors: Option<bool>,
    pub heated: Option<bool>,
    pub insulation: Option<f64>,
    pub water_cop: Option<f64>,
    pub treatment: Option<bool>,
    pub hardness: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub firing: Option<f64>,
    pub softened: Option<bool>,
}
fn text_ok(v: &str) -> bool {
    v.len() <= 1024 && !v.chars().any(char::is_control)
}
impl Choice {
    fn valid(&self) -> bool {
        text_ok(&self.title)
            && text_ok(&self.reference)
            && (self.installed.is_empty() || self.date().is_some())
            && [
                self.rated,
                self.warm,
                self.cold,
                self.water_cop,
                self.cooling,
            ]
            .into_iter()
            .flatten()
            .all(|n| n > 0. && n <= 1e7)
            && [self.full, self.part, self.combustion]
                .into_iter()
                .flatten()
                .all(|n| (0.0..=150.).contains(&n))
            && [
                self.bunker,
                self.buffer,
                self.hardness,
                self.insulation,
                self.firing,
            ]
            .into_iter()
            .flatten()
            .all(|n| (0.0..=1e8).contains(&n))
    }
    fn date(&self) -> Option<chrono::NaiveDate> {
        let day = chrono::NaiveDate::parse_from_str(&self.installed, "%Y-%m-%d").ok()?;
        (self.installed.len() == 10 && day.format("%Y-%m-%d").to_string() == self.installed)
            .then_some(day)
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub units: BTreeMap<String, Choice>,
    pub single_central: bool,
    pub central_change: bool,
    pub disconnected: Option<bool>,
    pub reference: String,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            text_ok(&self.reference)
                && self.units.len() <= 128
                && self.units.iter().all(|(k, q)| {
                    (extra(k) || SLOTS.iter().any(|(id, _, _)| *id == k)) && q.valid()
                }),
            "Wärmeerzeuger · Geräte, Einbaudatum oder Werte / Generatori · apparecchi, data o valori"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Point {
    pub address: String,
    pub source: Option<f64>,
    pub delivery: Option<f64>,
    pub input: Option<f64>,
    pub effective: Option<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub section: String,
    pub de: String,
    pub it: String,
    pub value: String,
    // None marks advice. Such a line is excluded from mandatory checks.
    pub outcome: Option<Outcome>,
}
impl Finding {
    pub fn label(&self, l: Lang) -> &str {
        l.t(&self.de, &self.it)
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Reading {
    pub id: String,
    pub slot: String,
    pub kind: Kind,
    pub stage: Stage,
    pub rated: Option<f64>,
    pub medium: Medium,
    pub sink: Sink,
    pub dhw: Option<bool>,
    pub supply: Option<f64>,
    pub back: Option<f64>,
    pub mono: Option<bool>,
    pub shutter: Option<bool>,
    pub only: Option<bool>,
    pub points: Vec<Point>,
    pub checks: Vec<Finding>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Summary {
    pub new: bool,
    pub repair: bool,
    pub zone: String,
    pub heating_load: Option<f64>,
    pub units: Vec<Reading>,
    pub orphan: Vec<String>,
}
