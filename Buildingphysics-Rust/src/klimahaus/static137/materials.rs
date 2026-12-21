//! Independent take-off for the thermal envelope, using the supplied
//! construction data. Workbook results enter only in the reconciliation.
//! Nature 2026 §2 and DLH 6/2025 Annex 3 §5 have different denominators.
use super::*;
use environment::{Part, Slot};
mod contributions;
mod export;
mod takeoff;
#[cfg(test)]
mod tests;
pub use contributions::{Contributions, ICC_OFFSET, ProductImpact};
pub(super) use export::write;
pub const PERIOD: u32 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Impact {
    pub gwp: f64,
    pub process: f64,
    pub ap: f64,
    pub penrt: f64,
}
impl Impact {
    pub fn values(&self) -> [f64; 4] {
        [self.gwp, self.process, self.ap, self.penrt]
    }
    fn scale(self, factor: f64) -> Self {
        Self {
            gwp: self.gwp * factor,
            process: self.process * factor,
            ap: self.ap * factor,
            penrt: self.penrt * factor,
        }
    }
    fn add(self, b: Self) -> Self {
        Self {
            gwp: self.gwp + b.gwp,
            process: self.process + b.process,
            ap: self.ap + b.ap,
            penrt: self.penrt + b.penrt,
        }
    }
    fn total(self, part: Part, replacements: u32) -> Self {
        let mut next = self;
        // A biogenic credit in an opaque layer is accounted for once.
        if part == Part::Layer {
            next.gwp = self.process;
        }
        self.add(next.scale(replacements as f64))
    }
}
/// At exactly year 100 the study period has already ended.
fn replacements(years: f64) -> Option<u32> {
    (0.01..=1000.)
        .contains(&years)
        .then(|| (PERIOD as f64 / years).ceil() as u32 - 1)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Surface {
    pub field: String,
    pub id: String,
    pub assembly: String,
    pub gross: f64,
    pub openings: f64,
    pub net: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub key: String,
    pub name: String,
    pub part: Part,
    pub location: String,
    pub product: String,
    pub source: String,
    pub fields: [String; 5],
    pub unit: String,
    pub quantity: f64,
    pub area: Option<f64>,
    pub thickness_mm: Option<f64>,
    pub density: Option<f64>,
    pub share: Option<f64>,
    #[serde(default)]
    pub parallel: bool,
    pub declared_years: Option<f64>,
    pub applied_years: Option<f64>,
    pub replacements: Option<u32>,
    pub separate_replacements: Option<u32>,
    pub factors: Option<Impact>,
    pub production: Option<Impact>,
    pub lifecycle: Option<Impact>,
    pub separate: Option<Impact>,
}
impl Entry {
    fn new(
        slot: &Slot,
        plan: &Plan,
        s: &Settings,
        location: String,
        quantity: f64,
        glazing: Option<&Slot>,
    ) -> Self {
        let value = |k: &str| plan.fields.get(k).and_then(Input::number);
        let fields = slot.labels();
        let [declared_years, g, p, a, e] = fields.each_ref().map(|k| value(k));
        let applied_years = match glazing {
            Some(glass) => value(&glass.labels()[0]),
            None => declared_years,
        };
        let count = applied_years.and_then(replacements);
        let separate_replacements = declared_years.and_then(replacements);
        let factors = match (g, p, a, e) {
            (Some(gwp), Some(process), Some(ap), Some(penrt)) => Some(Impact {
                gwp,
                process,
                ap,
                penrt,
            }),
            _ => None,
        };
        let production = factors.map(|x| x.scale(quantity));
        let life = |n| production.zip(n).map(|(x, n)| x.total(slot.part, n));
        Self {
            key: slot.key.clone(),
            name: slot.name.clone(),
            part: slot.part,
            product: slot.product.clone(),
            location,
            source: s
                .environment
                .get(&slot.key)
                .map(|d| d.source.clone())
                .unwrap_or_default(),
            fields,
            unit: slot.part.unit().into(),
            quantity,
            area: None,
            thickness_mm: None,
            density: None,
            share: None,
            parallel: false,
            declared_years,
            applied_years,
            replacements: count,
            separate_replacements,
            factors,
            production,
            lifecycle: life(count),
            separate: life(separate_replacements),
        }
    }
    pub fn complete(&self) -> bool {
        self.lifecycle.is_some() && self.separate.is_some()
    }
    pub fn grouped(&self) -> bool {
        self.applied_years
            .zip(self.declared_years)
            .is_some_and(|(a, b)| a != b)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    pub cell: String,
    pub expected: Option<f64>,
    pub actual: Option<f64>,
    pub equal: bool,
}
impl Check {
    pub fn title(&self, l: Lang) -> &'static str {
        match self.cell.as_str() {
            "K7" => l.t("Hüllfläche", "Superficie disperdente"),
            "K15" => l.t("GWP Herstellung", "GWP produzione"),
            "K17" => l.t("GWP Prozesse", "GWP processi"),
            "K19" => l.t("AP Herstellung", "AP produzione"),
            "K13" => l.t("PENRT Herstellung", "PENRT produzione"),
            "L15" => "GWP · 100 a",
            "L17" => l.t("GWP Prozesse · 100 a", "GWP processi · 100 a"),
            "L19" => "AP · 100 a",
            "L13" => "PENRT · 100 a",
            _ => l.t(
                "GWP je m² beheizter Nettogeschossfläche",
                "GWP per m² di superficie netta riscaldata",
            ),
        }
    }
    pub fn unit(&self) -> &'static str {
        match self.cell.as_str() {
            "K7" => "m²",
            "K13" | "L13" => "MJ",
            "K19" | "L19" => "kg SO₂e",
            "B22" => "kg CO₂e/m²",
            _ => "kg CO₂e",
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Balance {
    pub period: u32,
    pub surfaces: Vec<Surface>,
    pub entries: Vec<Entry>,
    pub problems: Vec<String>,
    pub envelope: Option<f64>,
    pub heated: Option<f64>,
    pub opaque: Option<f64>,
    pub openings: Option<f64>,
    pub production: Option<Impact>,
    pub lifecycle: Option<Impact>,
    pub separate: Option<Impact>,
    pub specific: Option<f64>,
    pub separate_specific: Option<f64>,
    pub checks: Vec<Check>,
}
impl Balance {
    pub fn verified(&self) -> bool {
        self.problems.is_empty()
            && self.entries.iter().all(Entry::complete)
            && !self.entries.is_empty()
            && self.checks.len() == 10
            && self.checks.iter().all(|c| c.equal)
    }
    pub fn grouped(&self) -> usize {
        self.entries.iter().filter(|v| v.grouped()).count()
    }
    pub fn missing(&self) -> BTreeSet<&str> {
        self.entries
            .iter()
            .filter(|v| !v.complete())
            .map(|v| v.key.as_str())
            .collect()
    }
    fn summarize(&mut self, mut reference: impl FnMut(&str) -> Option<f64>) {
        if !self.entries.is_empty() && self.problems.is_empty() {
            let sum = |value: fn(&Entry) -> Option<Impact>| {
                self.entries
                    .iter()
                    .try_fold(Impact::default(), |total, e| Some(total.add(value(e)?)))
            };
            self.production = sum(|e| e.production);
            if self.entries.iter().all(Entry::complete) {
                self.lifecycle = sum(|e| e.lifecycle);
                self.separate = sum(|e| e.separate);
            }
            self.specific = self
                .lifecycle
                .zip(self.heated)
                .map(|(total, area)| total.gwp / area);
            self.separate_specific = self
                .separate
                .zip(self.heated)
                .map(|(total, area)| total.gwp / area);
        }
        let mut check = |cell: &str, expected: Option<f64>| {
            let actual = reference(cell);
            let equal = actual
                .zip(expected)
                .is_some_and(|(a, b)| (a - b).abs() <= 1e-6 + 1e-9 * a.abs().max(b.abs()));
            self.checks.push(Check {
                cell: cell.into(),
                expected,
                actual,
                equal,
            });
        };
        check("K7", self.envelope);
        for (prefix, impact) in [('K', self.production), ('L', self.lifecycle)] {
            for (j, row) in [15, 17, 19, 13].into_iter().enumerate() {
                check(&format!("{prefix}{row}"), impact.map(|i| i.values()[j]));
            }
        }
        check("B22", self.specific);
    }
}
pub(super) fn read(
    t: &Template,
    calc: &mut Calculation<'_>,
    plan: &Plan,
    c: &Case,
    s: &Settings,
) -> Balance {
    let mut b = Balance {
        period: PERIOD,
        ..Balance::default()
    };
    if s.envelope_manual {
        b.problems.push("manual-envelope".into());
    } else if let Err(issue) = takeoff::quantities(&mut b, plan, c, s) {
        b.problems.push(issue.to_string());
    }
    b.summarize(|addr| {
        t.book
            .key("Nature", addr)
            .ok()
            .and_then(|k| calc.value(k).number())
            .filter(|n| n.is_finite())
    });
    b
}
