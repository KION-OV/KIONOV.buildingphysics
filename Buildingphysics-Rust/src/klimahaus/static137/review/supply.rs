//! Technical distribution and auxiliaries, Annex 8 §§ 6.2–6.5 and 7.3–7.6.
//! The installed equipment is independent of the workbook choice between
//! simplified and detailed auxiliary electricity.
use super::*;
use generator::{Finding, Stage};
use services::auxiliary::SHEET;
mod devices;
mod export;
mod rules;
#[cfg(test)]
mod tests;
pub(super) use export::write;
pub(super) use rules::audit;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    Heat,
    Cool,
    Water,
}
impl Use {
    pub const ALL: [Self; 3] = [Self::Heat, Self::Cool, Self::Water];
    pub fn name(self, l: Lang) -> &'static str {
        match self {
            Self::Heat => l.t("Heizung", "Riscaldamento"),
            Self::Cool => l.t("Kühlung", "Raffrescamento"),
            Self::Water => l.t("Warmwasser", "ACS"),
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::Heat => "H",
            Self::Cool => "C",
            Self::Water => "W",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    #[default]
    Unknown,
    Building,
    Unit,
    CentralUnit,
}
impl Scope {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t("Anlagenumfang wählen", "Scegli ambito"),
            Self::Building => l.t("Gesamtes Gebäude", "Intero edificio"),
            Self::Unit => l.t(
                "Wohnung mit eigener Heizung",
                "Unità con riscaldamento autonomo",
            ),
            Self::CentralUnit => l.t(
                "Wohnung mit Zentralheizung",
                "Unità con riscaldamento centralizzato",
            ),
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Site {
    Heated,
    Unheated,
    Outside,
}
impl Site {
    pub fn name(self, l: Lang) -> &'static str {
        match self {
            Self::Heated => l.t("Beheizt", "Riscaldato"),
            Self::Unheated => l.t("Unbeheizt", "Non riscaldato"),
            Self::Outside => l.t("Im Freien", "All’esterno"),
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Network {
    pub stage: Stage,
    pub present: Option<bool>,
    pub all_pipes: Option<bool>,
    pub accessible: Option<bool>,
    pub balanced: Option<bool>,
    pub reference: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Tank {
    pub stage: Stage,
    pub resistance: Option<f64>,
    pub mm: Option<f64>,
    pub lambda: Option<f64>,
    pub solar: Option<bool>,
    pub reference: String,
}
impl Tank {
    pub fn from_layer(&self) -> Option<f64> {
        self.mm
            .zip(self.lambda)
            .filter(|(_, l)| *l > 0.)
            .map(|(mm, l)| mm / (1000. * l))
    }
    pub fn value(&self) -> Option<f64> {
        self.resistance.or_else(|| self.from_layer())
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Label {
    pub stage: Stage,
    pub reference: String,
    pub eei: Option<f64>,
    pub class_a: Option<bool>,
    pub marked: Option<bool>,
    pub riser: Option<bool>,
    pub timer: Option<bool>,
    pub modulated: Option<bool>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub scope: Scope,
    pub central: Option<bool>,
    pub floors: Option<usize>,
    pub replacement: Option<bool>,
    pub meter_count: Option<usize>,
    pub allocators: Option<bool>,
    pub load_control: Option<bool>,
    pub sensor_north: Option<bool>,
    pub schedule: Option<bool>,
    pub weekly: Option<bool>,
    pub local: Option<bool>,
    pub direct: Option<bool>,
    pub inertia_low: Option<bool>,
    pub air: Option<bool>,
    pub humidity: Option<bool>,
    pub humidistat: Option<bool>,
    pub documented_exception: bool,
    pub complete: Option<bool>,
    pub reference: String,
    pub pipes: BTreeMap<Use, Network>,
    pub tanks: BTreeMap<Use, Tank>,
    pub machines: BTreeMap<u32, Label>,
}
fn text_ok(x: &str) -> bool {
    x.len() <= 1024 && !x.chars().any(char::is_control)
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            text_ok(&self.reference)
                && self.floors.is_none_or(|v| v > 0 && v < 10000)
                && self.meter_count.is_none_or(|v| v <= 100000),
            "Anlagen · Geschosse und Zähler / Impianti · piani e contatori"
        );
        for (k, v) in &self.tanks {
            ensure!(
                *k != Use::Cool
                    && text_ok(&v.reference)
                    && v.mm.is_none_or(|n| (0.0..=10000.).contains(&n))
                    && v.lambda.is_none_or(|n| (1e-6..=1000.).contains(&n))
                    && v.resistance.is_none_or(|n| (0.0..=10000.).contains(&n)),
                "Speicher / Accumulo · {}",
                k.code()
            );
        }
        ensure!(
            self.pipes.values().all(|v| text_ok(&v.reference))
                && self
                    .machines
                    .iter()
                    .all(|(&r, v)| Machine::role(r).is_some()
                        && text_ok(&v.reference)
                        && v.eei.is_none_or(|n| n > 0. && n <= 100.)),
            "Leitungen, Pumpen oder Ventilatoren / Tubazioni, pompe o ventilatori"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Machine {
    pub row: u32,
    pub service: Use,
    pub fan: bool,
    pub watts: Option<f64>,
    pub automatic: Option<bool>,
    pub intermittent: Option<bool>,
    pub hours: Option<f64>,
    pub active: bool,
    pub stage: Stage,
}
impl Machine {
    pub fn role(row: u32) -> Option<(Use, bool)> {
        Some(match row {
            18..=29 => (Use::Heat, false),
            30..=41 => (Use::Heat, true),
            59..=70 => (Use::Cool, false),
            71..=82 => (Use::Cool, true),
            91..=99 => (Use::Water, false),
            _ => return None,
        })
    }
    pub fn label(row: u32, l: Lang) -> String {
        let Some((service, fan)) = Self::role(row) else {
            return "–".into();
        };
        let kind = if fan {
            l.t("Ventilator", "Ventilatore")
        } else if matches!(row, 91..=93) {
            l.t("Zirkulation", "Ricircolo")
        } else {
            l.t("Pumpe", "Pompa")
        };
        format!("E{row} · {} · {kind}", service.name(l))
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Summary {
    pub new: bool,
    pub repair: bool,
    pub residence: bool,
    pub units: Option<usize>,
    pub detailed: bool,
    pub replaced: Option<bool>,
    pub regulation: Option<u8>,
    pub emitter: Option<u8>,
    pub air: bool,
    pub humidity: bool,
    pub circulation: bool,
    pub machines: Vec<Machine>,
    pub sites: BTreeMap<Use, Site>,
    pub thickness: BTreeMap<Use, f64>,
    pub indicators: BTreeMap<String, f64>,
    pub checks: Vec<Finding>,
}
impl Summary {
    fn record(
        &mut self,
        code: &str,
        section: &str,
        labels: (&str, &str),
        value: String,
        outcome: Option<Outcome>,
    ) {
        self.checks.push(Finding {
            id: format!("services-{code}"),
            section: section.into(),
            de: labels.0.into(),
            it: labels.1.into(),
            value,
            outcome,
        });
    }
    fn flag(
        &mut self,
        code: &str,
        section: &str,
        labels: (&str, &str),
        state: Option<bool>,
        required: bool,
    ) {
        self.record(
            code,
            section,
            labels,
            match state {
                Some(true) => "✓",
                Some(false) => "×",
                None => "–",
            }
            .into(),
            required.then(|| observed(state)),
        );
    }
}
pub fn indicators() -> impl Iterator<Item = (String, String)> {
    [
        ("heat", 46),
        ("cool", 87),
        ("water", 103),
        ("solar", 108),
        ("ventilation", 125),
    ]
    .into_iter()
    .flat_map(|(id, r)| {
        ["I", "J"]
            .into_iter()
            .map(move |c| (format!("aux-{id}-{c}"), format!("{c}{r}")))
    })
}
