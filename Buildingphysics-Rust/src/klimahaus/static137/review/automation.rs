//! Automatic controls and system monitoring. The workbook classes and
//! the individual duties in DLH 6/2025 art. 4(9) have different meanings.
use super::*;
use chrono::NaiveDate;
use generator::Finding;
use services::automation::{ACTIVE, BANDS, GROUPS, SHEET, caption};
mod rules;
pub(super) use rules::zero_required;
mod export;
pub(super) use export::write;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub as_of: String,
    pub residential: Option<bool>,
    pub multiple: Option<bool>,
    pub extension_percent: Option<f64>,
    pub envelope_percent: Option<f64>,
    pub special_use: Option<bool>,
    pub zero_emission: Option<bool>,
    pub cooler_replaced: Option<bool>,
    pub room_control: Option<bool>,
    pub monitoring: Option<bool>,
    pub optimization: Option<bool>,
    pub demand_response: Option<bool>,
    pub bacs: Option<bool>,
    pub lighting: Option<bool>,
    pub accounting: Option<bool>,
    pub benchmark: Option<bool>,
    pub interoperability: Option<bool>,
    pub climate: Option<bool>,
    pub air_quality: Option<bool>,
    pub negative_report: bool,
    pub reference: String,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn date(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(&self.as_of, "%Y-%m-%d")
            .ok()
            .filter(|d| d.to_string() == self.as_of && (1900..=2199).contains(&d.year()))
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.as_of.is_empty() || self.date().is_some(),
            "BACS · JJJJ-MM-TT / AAAA-MM-GG"
        );
        ensure!(
            self.reference.len() <= 1024 && !self.reference.chars().any(|c| c.is_control()),
            "BACS · Beleg / Documento"
        );
        for (n, max) in [
            (self.extension_percent, 100000.),
            (self.envelope_percent, 100.),
        ] {
            ensure!(
                n.is_none_or(|v| v.is_finite() && (0.0..=max).contains(&v)),
                "BACS · %"
            );
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Summary {
    pub legal: bool,
    pub usage: usize,
    pub as_of: String,
    pub explicit_date: bool,
    pub residence: Option<bool>,
    pub multiple: Option<bool>,
    pub major: Option<bool>,
    pub new: bool,
    pub zero: Option<bool>,
    pub replacement: Option<bool>,
    pub capacity_kw: Option<f64>,
    pub deadline: Option<String>,
    pub detailed: Option<bool>,
    pub values: BTreeMap<String, Input>,
    pub choices: BTreeMap<u8, u8>,
    pub ventilation: Option<bool>,
    pub checks: Vec<Finding>,
}
impl Summary {
    pub fn value(&self, addr: &str) -> String {
        self.values
            .get(addr)
            .map(Input::display)
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "–".into())
    }
    pub fn classes(&self) -> impl Iterator<Item = (usize, String, String)> + '_ {
        ACTIVE
            .iter()
            .enumerate()
            .map(|(i, addr)| (i, self.value(addr), self.value(&format!("AA{}", 21 + i))))
    }
    fn record(
        &mut self,
        code: &str,
        section: &str,
        labels: (&str, &str),
        value: String,
        outcome: Option<Outcome>,
    ) {
        self.checks.push(Finding {
            id: format!("automation-{code}"),
            section: section.to_string(),
            de: labels.0.into(),
            it: labels.1.into(),
            value,
            outcome,
        })
    }
}
fn read(t: &Template, calc: &mut Calculation<'_>) -> Summary {
    let mut s = Summary::default();
    let mut read = |addr: &str| t.book.key(SHEET, addr).ok().map(|k| calc.value(k));
    s.detailed = match read("V8") {
        Some(Value::Number(1.)) => Some(false),
        Some(Value::Number(2.)) => Some(true),
        _ => None,
    };
    s.ventilation = match read("V44") {
        Some(Value::Bool(v)) => Some(v),
        Some(Value::Number(v)) if v == 0. || v == 1. => Some(v == 1.),
        _ => None,
    };
    let mut addresses = vec!["V27".to_owned(), "V34".to_owned()];
    for (i, (a, b)) in BANDS.into_iter().enumerate() {
        addresses.extend([ACTIVE[i].to_owned(), format!("AA{}", 21 + i)]);
        for row in a..=b {
            if let Some(Value::Number(v)) = read(&format!("V{row}"))
                && v.fract() == 0.
                && (1.0..=255.).contains(&v)
            {
                s.choices.insert(row, v as u8);
            }
            addresses.extend([format!("W{row}"), format!("X{row}")]);
        }
    }
    for addr in addresses {
        if let Ok(k) = t.book.key(SHEET, &addr)
            && t.book.is_formula(k)
        {
            let v = Input::from_value(read(&addr).unwrap_or_default()).unwrap_or(Input::Blank);
            s.values.insert(addr, v);
        }
    }
    s
}
pub(super) fn audit(
    a: &mut Assess<'_>,
    t: &Template,
    calc: &mut Calculation<'_>,
    usage: usize,
    kind: usize,
    public: bool,
    legal: bool,
) {
    let mut s = read(t, calc);
    s.legal = legal;
    s.usage = usage;
    if legal {
        let source = a.ref_id;
        a.ref_id = "62025";
        let heating = a
            .report
            .supply
            .as_ref()
            .and_then(|x| x.replaced)
            .or(a.cfg.supply.replacement);
        rules::assess(a, &mut s, usage, kind, public, heating);
        for f in &s.checks {
            if let Some(outcome) = f.outcome {
                a.test(&f.id, &f.section, &f.de, &f.it, f.value.clone(), outcome)
            }
        }
        a.ref_id = source;
    }
    a.report.automation = Some(s);
}
