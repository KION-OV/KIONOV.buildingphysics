//! Blower-door tests for the KlimaHaus energy audit. The test volume is
//! supplied independently by the technician. It must not be inferred from
//! the heated volume or the ventilation study.
use super::*;
#[derive(Clone, Copy, Default)]
pub(super) struct Parameters {
    pub usage: usize,
    pub new: bool,
    pub repair: bool,
    pub units: Option<f64>,
    pub entered: Option<f64>,
    pub effective: Option<f64>,
    pub gold: bool,
}
mod assessment;
mod export;
pub mod plan;
pub(super) use assessment::audit;
pub use assessment::{Summary, UnitResult};
pub(super) use export::write;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    Unknown,
    Occupied,
    Envelope,
    Special,
}
impl Method {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t("Verfahren wählen", "Scegli il metodo"),
            Self::Occupied => l.t("1 · Nutzungszustand", "1 · Edificio in uso"),
            Self::Envelope => l.t("2 · Gebäudehülle", "2 · Involucro"),
            Self::Special => l.t("3 · Besonderer Zweck", "3 · Scopo specifico"),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Course {
    #[default]
    Unknown,
    Agency,
    Supplier,
}
impl Course {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t("Kurs offen", "Corso da indicare"),
            Self::Agency => l.t("KlimaHaus-Kurs", "Corso CasaClima"),
            Self::Supplier => l.t("Kurs beim Gerätelieferanten", "Corso presso il fornitore"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Measurement {
    pub id: u32,
    pub unit: String,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub zones: BTreeSet<String>,
    pub attic: bool,
    pub added: bool,
    pub method: Method,
    pub internal_m3: Option<f64>,
    pub flow_m3h: Option<f64>,
    pub under: Option<f64>,
    pub over: Option<f64>,
    pub first: Option<f64>,
    pub reason: String,
    pub annex: bool,
    pub exterior_photo: bool,
    pub fan_photo: bool,
    pub leakage: bool,
    pub reference: String,
    pub signed: bool,
}
impl Measurement {
    pub fn n50(&self) -> Option<f64> {
        self.under.or_else(|| self.from_flow())
    }
    pub fn from_flow(&self) -> Option<f64> {
        self.flow_m3h
            .zip(self.internal_m3)
            .filter(|(_, v)| *v > 0.)
            .map(|(q, v)| q / v)
            .filter(|v| v.is_finite() && *v > 0.)
    }
    pub fn consistent(&self) -> bool {
        // Compare a reported two-decimal n50 with q50/V to half its last
        // displayed digit. Never round the result used for a threshold.
        self.under
            .zip(self.from_flow())
            .is_none_or(|(a, b)| (a - b).abs() <= 0.005 + 1e-10)
    }
    pub fn evaluable(&self) -> bool {
        !self.unit.trim().is_empty()
            && self.internal_m3.is_some()
            && self
                .n50()
                .is_some_and(|n| n.is_finite() && n > 0. && n <= 200.)
            && self.consistent()
            && match self.method {
                Method::Occupied => true,
                Method::Envelope => self.first.is_some() || !self.reason.trim().is_empty(),
                _ => false,
            }
    }
    fn validate(&self) -> Result<()> {
        let text =
            |s: &str, max: usize| s.chars().count() <= max && !s.chars().any(char::is_control);
        ensure!(
            self.id > 0
                && text(&self.unit, 96)
                && text(&self.reference, 120)
                && text(&self.reason, 280)
                && self.zones.len() <= 5000
                && self
                    .zones
                    .iter()
                    .all(|k| !k.trim().is_empty() && text(k, 4096)),
            "BDT · Einheit / Unità · {}",
            self.id
        );
        for (n, max) in [
            (self.internal_m3, 1e9),
            (self.flow_m3h, 1e11),
            (self.under, 200.),
            (self.over, 200.),
            (self.first, 200.),
        ] {
            ensure!(
                n.is_none_or(|v| v > 0. && v.is_finite() && v <= max),
                "BDT · Messwert / Misura · {}",
                self.id
            );
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub apply: bool,
    pub attic: Option<bool>,
    pub whole: bool,
    pub interunit: bool,
    pub approval: bool,
    pub course: Course,
    pub calibrated: bool,
    pub tests: Vec<Measurement>,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.tests.len() <= 1000 && (!self.whole || self.tests.len() <= 1),
            "BDT · Umfang / Ambito"
        );
        let mut ids = BTreeSet::new();
        let mut names = BTreeSet::new();
        let mut zones = BTreeSet::new();
        for m in &self.tests {
            m.validate()?;
            ensure!(
                ids.insert(m.id)
                    && (m.unit.trim().is_empty() || names.insert(m.unit.trim().to_lowercase()))
                    && m.zones.iter().all(|z| zones.insert(z.as_str())),
                "BDT · Einheit oder Raum doppelt / Unità o locale duplicato · {}",
                m.id
            );
        }
        if self.apply {
            ensure!(
                self.mean().is_some(),
                "BDT · Messreihe für n50 vervollständigen / Completare le prove per n50"
            );
        }
        Ok(())
    }
    pub fn mean(&self) -> Option<f64> {
        if self.tests.is_empty()
            || self.tests.iter().any(|q| !q.evaluable())
            || self.whole && (self.tests.len() != 1 || !self.approval || !self.interunit)
        {
            return None;
        }
        Some(self.tests.iter().filter_map(Measurement::n50).sum::<f64>() / self.tests.len() as f64)
    }
    pub fn required(&self, apartments: usize, repair: bool, added: bool) -> usize {
        if repair && apartments == 2 && (added || self.tests.iter().any(|q| q.added)) {
            2
        } else {
            n50_sampling(apartments)
        }
    }
}
// Only an explicit selection makes the series an input. An existing manual
// F28 remains independent, and cannot be silently replaced by the audit.
pub(in crate::klimahaus::static137) fn feed(plan: &mut Plan, s: &Settings) -> Result<()> {
    let survey = &s.audit.pressure;
    if survey.apply {
        let v = survey.mean().context("BDT · n50")?;
        let key = format!("{OBJECT}!F28");
        if s.fields.contains_key(&key) {
            if s.fields
                .get(&key)
                .and_then(Input::number)
                .is_none_or(|n| (n - v).abs() > 1e-8)
            {
                plan.issue("bdt-conflict");
            }
        } else {
            plan.add(OBJECT, "F28", v, "pressure");
        }
    }
    Ok(())
}
