//! Annual energy at both calculation stations. Keep the 1.3.7 indicators,
//! the disaggregated model and the national check on distinct bases.
use super::*;
mod allocation;
pub mod electricity;
pub use allocation::{Allocation, Auxiliary};
mod export;
mod ledger;
mod rules;
#[cfg(test)]
mod tests;
pub use export::write;
pub use ledger::{Carrier, Flow, Recovery, Station};
pub(super) use rules::national;
pub use rules::{Basis, Quota, Requirement};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    Heating,
    Cooling,
    Water,
    Lighting,
    Auxiliary,
}
pub const THERMAL: [Service; 3] = [Service::Heating, Service::Cooling, Service::Water];
pub const ALL: [Service; 5] = [
    Service::Heating,
    Service::Cooling,
    Service::Water,
    Service::Lighting,
    Service::Auxiliary,
];
impl Service {
    pub fn code(self) -> &'static str {
        match self {
            Self::Heating => "H",
            Self::Cooling => "C",
            Self::Water => "W",
            Self::Lighting => "L",
            Self::Auxiliary => "A",
        }
    }
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Heating => l.t("Heizung", "Riscaldamento"),
            Self::Cooling => l.t("Kühlung", "Raffrescamento"),
            Self::Water => l.t("Warmwasser", "ACS"),
            Self::Lighting => l.t("Beleuchtung", "Illuminazione"),
            Self::Auxiliary => l.t("Hilfsenergie", "Ausiliari"),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Energy {
    pub nonrenewable: f64,
    pub renewable: f64,
}
impl Energy {
    pub fn total(self) -> f64 {
        self.nonrenewable + self.renewable
    }
    pub fn percent(self) -> Option<f64> {
        percent(self.renewable, self.total())
    }
    fn plus(self, b: Self) -> Self {
        Self {
            nonrenewable: self.nonrenewable + b.nonrenewable,
            renewable: self.renewable + b.renewable,
        }
    }
    fn scale(self, f: f64) -> Self {
        Self {
            nonrenewable: self.nonrenewable * f,
            renewable: self.renewable * f,
        }
    }
    fn valid(self) -> bool {
        [self.nonrenewable, self.renewable]
            .into_iter()
            .all(|v| (0.0..=1e15).contains(&v))
    }
}
fn percent(part: f64, total: f64) -> Option<f64> {
    (total > 0. && part >= 0. && part <= total && total.is_finite()).then(|| 100. * part / total)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    Preview,
    Model,
    Report,
}
impl Method {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Preview => l.t("Direktwerte", "Valori diretti"),
            Self::Model => l.t("Modell mit Hilfsenergie", "Modello con ausiliari"),
            Self::Report => l.t("Fachbericht", "Relazione tecnica"),
        }
    }
}
/// Manual energy inputs are primary energy in kWh/a. Auxiliary shares
/// are percentages of the common auxiliary balance, never of final heat.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub method: Method,
    pub auxiliary: BTreeMap<Service, f64>,
    pub allocation: Option<Allocation>,
    pub declared: BTreeMap<Service, Energy>,
    pub exclude: BTreeMap<Service, f64>,
    pub grid: Option<bool>,
    pub passive: Option<bool>,
    pub joule: Option<bool>,
    pub class_b: Option<bool>,
    pub confirmed: bool,
    pub reference: String,
    pub full_heat: Option<bool>,
    pub full_cooling: Option<bool>,
    pub cooling_reference: String,
    pub renovation: Renovation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub electrical: Option<electricity::Inputs>,
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Renovation {
    pub envelope_m2: Option<f64>,
    pub treated_m2: Option<f64>,
    pub generation: Option<bool>,
    pub distribution: Option<bool>,
    pub emission: Option<bool>,
    pub separate: Option<bool>,
    pub whole: Option<bool>,
}
impl Renovation {
    pub fn ratio(&self) -> Option<f64> {
        percent(self.treated_m2?, self.envelope_m2?)
    }
    pub fn plant(&self) -> Option<bool> {
        let yes = Some(true);
        let no = Some(false);
        match (
            self.separate,
            self.generation,
            self.distribution,
            self.emission,
        ) {
            (Some(true), ..) => yes,
            (_, Some(true), Some(true), _) | (_, Some(true), _, Some(true)) => yes,
            (Some(false), Some(false), _, _) | (Some(false), _, Some(false), Some(false)) => no,
            _ => None,
        }
    }
    pub fn proposed(&self) -> Option<Intervention> {
        let e = self.ratio()?;
        if e > 50. && self.whole != Some(false) && self.plant() != Some(false) {
            self.whole?;
            self.plant()?;
            Some(Intervention::First)
        } else if e > 25. {
            Some(Intervention::Second)
        } else if self.plant()? {
            Some(Intervention::Plant)
        } else {
            Some(Intervention::Other)
        }
    }
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        if let Some(q) = &self.electrical {
            q.validate()?;
        }
        for note in [&self.reference, &self.cooling_reference] {
            ensure!(
                note.chars().count() <= 500 && !note.chars().any(char::is_control),
                "FER · Quellenangabe / Riferimento"
            )
        }
        for &s in self
            .auxiliary
            .keys()
            .chain(self.declared.keys())
            .chain(self.exclude.keys())
        {
            ensure!(THERMAL.contains(&s), "FER · H/C/W")
        }
        if let Some(allocation) = &self.allocation {
            ensure!(
                self.method == Method::Model && self.auxiliary.is_empty(),
                "FER · Hilfsenergie nur einmal zuteilen / Assegnare una volta gli ausiliari"
            );
            allocation.validate()?;
        }
        let p = &self.renovation;
        ensure!(
            p.envelope_m2.is_none_or(|x| x > 0. && x <= 1e10)
                && p.treated_m2.is_none_or(|x| (0.0..=1e10).contains(&x))
                && p.envelope_m2.zip(p.treated_m2).is_none_or(|(t, q)| q <= t),
            "FER · Hüllfläche / Superficie disperdente"
        );
        ensure!(
            self.auxiliary.values().all(|x| (0.0..=100.).contains(x))
                && self.auxiliary.values().sum::<f64>() <= 100. + 1e-10,
            "FER · Hilfsenergie / Ausiliari · 0–100 %"
        );
        ensure!(
            self.declared.values().all(|e| e.valid())
                && self.exclude.values().all(|x| (0.0..=1e15).contains(x)),
            "FER · Primärenergie / Energia primaria"
        );
        ensure!(
            self.method == Method::Model
                || self.auxiliary.is_empty() && self.grid.is_none() && self.passive.is_none(),
            "FER · Modell / Modello"
        );
        ensure!(
            self.method == Method::Report || self.declared.is_empty(),
            "FER · Bericht / Relazione"
        );
        ensure!(
            self.method != Method::Preview || self.exclude.is_empty() && !self.confirmed,
            "FER · Vorschau / Anteprima"
        );
        ensure!(
            self.declared
                .iter()
                .all(|(s, v)| self.exclude.get(s).is_none_or(|&x| x <= v.renewable)),
            "FER · Anrechenbare Energie / Energia ammissibile"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summary {
    pub site: Option<Station>,
    pub comparison: Option<Station>,
    pub values: BTreeMap<String, Input>,
    pub missing: Vec<String>,
    pub water: Option<Energy>,
    pub quotas: Vec<Quota>,
    pub program_plant: Option<bool>,
    pub public: bool,
    pub tyrol: bool,
    pub intervention: Intervention,
    pub suggestion: Option<Intervention>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub electrical: Option<electricity::Electrical>,
    pub issues: Vec<String>,
}
impl Summary {
    pub fn value(&self, addr: &str) -> Option<f64> {
        self.values.get(&format!("CO2!{addr}"))?.number()
    }
    pub fn program(&self, addr: &str) -> String {
        self.values
            .get(&format!("CO2!{addr}"))
            .map(Input::display)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "–".into())
    }
    pub fn consistent(&self) -> bool {
        self.missing.is_empty()
            && self.site.as_ref().is_some_and(|p| p.verified)
            && self.comparison.as_ref().is_some_and(|p| p.verified)
            && self.water.is_some()
    }
}
pub(super) fn audit(
    a: &mut Assess<'_>,
    t: &Template,
    calc: &mut Calculation<'_>,
    plant: Option<f64>,
    public: bool,
    tyrol: bool,
) {
    let plant = if matches!(a.report.intervention_kind, Some(1 | 6)) {
        None
    } else {
        plant
    };
    let mut report = ledger::read(t, calc, a.cfg, plant, public, tyrol);
    rules::evaluate(&mut report, a.cfg, a.report.intervention_kind);
    if !report.consistent() {
        let prev = a.ref_id;
        a.ref_id = "281025";
        a.test(
            "energy-balance",
            "1.1",
            "Energieträger, Dienste und Summen prüfen",
            "Verificare vettori, servizi e totali",
            report
                .missing
                .iter()
                .take(6)
                .cloned()
                .collect::<Vec<_>>()
                .join(" · "),
            Outcome::Review,
        );
        a.ref_id = prev;
    }
    a.report.renewables = Some(report);
}
