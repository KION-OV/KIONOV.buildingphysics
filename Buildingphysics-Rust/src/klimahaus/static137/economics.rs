//! Cash flows from the local calculation and an independent item-by-item
//! reconciliation of dated purchases, replacements and straight-line residuals.
//! No implicit price list, grant entitlements or charges.
use super::*;
pub use report::COST;
pub use services::{ECON, INVEST, OPERATE};
mod checks;
mod export;
mod positions;
pub(super) mod quantities;
pub use quantities::{Basis, Quantities, Quantity};
pub use positions::{issue, position};
mod read;
mod schedule;
#[cfg(test)]
mod tests;
pub(super) use export::{compare_variants, write};
pub(super) use read::read;

// The description covers the merged E:F cell. Only E accepts input.
const RECORD_COLS: [char; 7] = ['E', 'G', 'H', 'I', 'J', 'K', 'L'];
pub const PERIODS: [u32; 6] = [5, 10, 15, 20, 25, 30];
/// Calculation period, rates, energy price changes and energy prices.
/// The round-trip audit checks the explicit inputs for these same rows.
pub(super) const BASIS: [u32; 20] = [
    20, 21, 22, 26, 27, 28, 29, 30, 31, 32, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
];
pub const LIVES: [u32; 9] = [10, 15, 20, 25, 30, 40, 50, 75, 100];
pub const OWNER: [u32; 14] = [6, 7, 9, 10, 11, 12, 13, 14, 17, 18, 19, 20, 21, 22];
pub const USER: [u32; 15] = [26, 27, 28, 29, 30, 31, 33, 34, 36, 37, 39, 40, 41, 42, 43];
pub const LABELS: [(u32, &str, &str); 29] = [
    (6, "Dämmung", "Isolamento"),
    (7, "Übrige Gebäudehülle", "Resto dell’involucro"),
    (9, "Heizungsanlage", "Impianto di riscaldamento"),
    (10, "Warmwasseranlage", "Impianto ACS"),
    (11, "Kälteanlage", "Impianto di raffrescamento"),
    (12, "Lüftungsanlage", "Impianto di ventilazione"),
    (13, "Solarthermie", "Solare termico"),
    (14, "Photovoltaik", "Fotovoltaico"),
    (17, "Ersatz im Jahr 10", "Sostituzioni al 10° anno"),
    (18, "Ersatz im Jahr 15", "Sostituzioni al 15° anno"),
    (19, "Ersatz im Jahr 20", "Sostituzioni al 20° anno"),
    (20, "Ersatz im Jahr 25", "Sostituzioni al 25° anno"),
    (21, "Ersatz im Jahr 30", "Sostituzioni al 30° anno"),
    (22, "Restwert", "Valore residuo"),
    (26, "Inspektion", "Ispezione"),
    (27, "Reinigung", "Pulizia"),
    (28, "Reparaturen", "Riparazioni"),
    (29, "Vorsorgliche Wartung", "Manutenzione preventiva"),
    (30, "Verbrauchsmaterial", "Materiali di consumo"),
    (31, "Arbeitskosten", "Manodopera"),
    (33, "Versicherung", "Assicurazioni"),
    (34, "Steuern", "Imposte"),
    (36, "Stromvergütung", "Ricavi dall’elettricità"),
    (37, "Steuerliche Förderung", "Incentivo fiscale"),
    (39, "Heizen", "Riscaldamento"),
    (40, "Kühlen", "Raffrescamento"),
    (41, "Warmwasser", "Acqua calda"),
    (42, "Beleuchtung", "Illuminazione"),
    (43, "Hilfsenergie", "Ausiliari"),
];
pub fn label(row: u32, l: Lang) -> &'static str {
    LABELS
        .iter()
        .find(|r| r.0 == row)
        .map(|&(_, a, b)| l.t(a, b))
        .unwrap_or("–")
}
pub fn group(row: u32) -> u32 {
    match row {
        9 | 18 | 22 | 24 => 6,
        7..=32 => 7,
        40..=60 => 9,
        63..=83 => 10,
        86..=106 => 11,
        109..=125 => 12,
        128..=143 => 13,
        146..=158 => 14,
        _ => 0,
    }
}
/// A price, quantity or rate of zero is an explicit assumption. Missing rates
/// remain optional even when the spreadsheet would price the item at zero.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub row: u32,
    pub name: String,
    pub unit: Option<f64>,
    pub amount: Option<f64>,
    pub years: Option<u32>,
    pub total: Option<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Running {
    pub row: u32,
    pub name: String,
    pub inputs: [Option<f64>; 9],
    pub labour: Option<f64>,
    pub annual: Option<f64>,
}
/// In 1.3.7 these editable rows contribute their labour charge to L166.
/// Their hours and other costs are omitted from the respective subtotals.
pub fn labour_only(row: u32) -> bool {
    matches!(row, 11 | 15 | 20 | 23 | 26)
}
impl Running {
    fn direct(&self) -> impl Iterator<Item = f64> + '_ {
        self.inputs[..5]
            .iter()
            .chain(&self.inputs[7..])
            .flatten()
            .copied()
    }
    pub fn excluded(&self) -> Option<f64> {
        (labour_only(self.row) && self.direct().any(|v| v != 0.)).then(|| self.direct().sum())
    }
    fn contribution(&self, index: usize) -> Option<f64> {
        if index == 6 {
            self.labour
        } else if labour_only(self.row) {
            Some(0.)
        } else {
            Some(self.inputs[index].unwrap_or_default())
        }
    }
    fn annual_cost(&self) -> Option<f64> {
        let billed = if labour_only(self.row) {
            0.
        } else {
            self.direct().sum::<f64>()
        };
        number(self.labour? + billed)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    pub row: u32,
    pub base: Option<f64>,
    pub growth: Option<f64>,
    pub discount: Option<f64>,
    pub factor: Option<f64>,
    pub present: Option<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Year {
    pub year: u32,
    pub positions: Vec<u32>,
    /// Costs at the initial price level
    pub base: f64,
    /// Amount payable in the stated year
    pub purchases: f64,
    /// Signed deduction at the end of the observation period
    pub residual: f64,
    pub discount: f64,
    pub present: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Test {
    pub id: String,
    pub expected: Option<f64>,
    pub actual: Option<f64>,
    pub ok: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Balance {
    pub inputs: BTreeMap<String, Input>,
    pub values: BTreeMap<String, Input>,
    pub errors: BTreeMap<String, String>,
    pub items: Vec<Item>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linked: Vec<Quantity>,
    pub running: Vec<Running>,
    pub lines: Vec<Line>,
    pub years: Option<u32>,
    pub real_rate: Option<f64>,
    pub area: Option<f64>,
    pub initial: Option<f64>,
    pub replacements: Option<f64>,
    pub residual: Option<f64>,
    pub operation: Option<f64>,
    pub energy: Option<f64>,
    pub credits: Option<f64>,
    pub owner: Option<f64>,
    pub user: Option<f64>,
    pub total: Option<f64>,
    pub specific: Option<f64>,
    pub annuity: Option<f64>,
    pub calendar: Vec<Year>,
    pub checks: Vec<Test>,
    pub issues: Vec<String>,
}
impl Balance {
    pub fn value(&self, sh: &str, addr: &str) -> Option<&Input> {
        let id = format!("{sh}!{addr}");
        self.inputs.get(&id).or_else(|| self.values.get(&id))
    }
    pub fn num(&self, sh: &str, addr: &str) -> Option<f64> {
        self.value(sh, addr)?.number()
    }
    pub fn parameter(&self, row: u32) -> Option<f64> {
        let read = |c| self.num(ECON, &format!("{c}{row}"));
        match row {
            3..=12 => read('D').or_else(|| read('E')),
            20..=32 => read('E'),
            _ => read('D'),
        }
    }
    pub fn line(&self, row: u32) -> Option<&Line> {
        self.lines.iter().find(|v| v.row == row)
    }
    pub fn entered(&self) -> bool {
        !self.items.is_empty() || !self.running.is_empty()
    }
    pub fn verified(&self) -> bool {
        self.errors.is_empty() && !self.checks.is_empty() && self.checks.iter().all(|v| v.ok)
    }
    pub fn complete(&self) -> bool {
        self.verified() && self.issues.is_empty() && self.total.is_some() && self.years.is_some()
    }
    pub fn same_basis(&self, other: &Self) -> bool {
        self.years.is_some()
            && BASIS.into_iter()
                .all(|r| {
                    self.parameter(r)
                        .is_some_and(|v| Some(v) == other.parameter(r))
                })
    }
}
fn count(n: Option<f64>) -> Option<u32> {
    n.filter(|v| v.fract() == 0. && (0.0..=100.0).contains(v))
        .map(|v| v as u32)
}
fn number(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}
