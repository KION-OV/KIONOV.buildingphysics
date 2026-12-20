//! Monthly subsystems in the static calculation. OV includes the plant load.
//! Keep residual cooling visible even when the annual electrical balance closes.
use super::*;
pub const MONTHLY: &str = "monatliche Berechnung";
pub fn columns(mode: u8) -> &'static [(&'static str, usize)] {
    match mode {
        1 => &[("OZ", 45), ("PA", 46)],
        2 => &[("PD", 54), ("PE", 55)],
        3 => &[
            ("PH", 71),
            ("PI", 0),
            ("PJ", 72),
            ("PK", 74),
            ("PL", 0),
            ("PN", 73),
            ("PP", 75),
        ],
        4 => &[
            ("PT", 0),
            ("PV", 0),
            ("PW", 88),
            ("PY", 0),
            ("QA", 89),
            ("QC", 90),
        ],
        5 => &[("QF", 98), ("QG", 99)],
        _ => &[],
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct CoolingMonth {
    pub demand: Option<f64>,
    pub produced: Option<f64>,
    pub backup: Option<f64>,
    pub unmet: Option<f64>,
    pub electricity: Option<f64>,
    pub supply: Option<f64>,
    pub backup_energy: Option<f64>,
    pub thermal: Option<f64>,
}
impl CoolingMonth {
    pub fn values(&self) -> [Option<f64>; 8] {
        [
            self.demand,
            self.produced,
            self.backup,
            self.unmet,
            self.electricity,
            self.supply,
            self.backup_energy,
            self.thermal,
        ]
    }
    pub fn closed(&self) -> bool {
        let Some((q, v)) = self.demand.zip(self.produced) else {
            return false;
        };
        let Some(u) = self.unmet else { return false };
        let z = self.backup.unwrap_or(0.);
        [q, v, z, u].iter().all(|n| *n >= -1e-7) && (q - v - z - u).abs() <= 1e-7 + q.abs() * 1e-9
    }
}
/// Summary for the annual report. Project and comparison weather can have
/// different shortfalls. Never add them together.
#[derive(Clone, Debug)]
pub struct CoolingGap {
    pub comparison: bool,
    pub first_month: Option<usize>,
    pub months: usize,
    pub kwh: f64,
}

impl CoolingGap {
    pub fn label(&self, l: Lang) -> String {
        let title = if self.comparison {
            l.t(
                "Ungedeckte Kälte im Vergleichsklima",
                "Freddo non coperto nel clima di confronto",
            )
        } else {
            l.t("Ungedeckter Kühlbedarf", "Freddo non coperto")
        };
        let period = match (self.months, self.first_month) {
            (1, Some(i)) => {
                let (de, it) = station::MONTHS[i];
                l.t(de, it).to_string()
            }
            (0, _) => l.t("Jahresbilanz", "Bilancio annuale").to_string(),
            (n, _) => format!("{} {}", n, l.t("Monate", "mesi")),
        };
        format!("{title} · {period} · {} kWh", l.num(self.kwh, 2))
    }
}

impl Balance {
    /// 0..11 are the months. Index 12 refers to the annual row.
    pub fn monthly(&self, comparison: bool, month: usize, col: &str) -> Option<f64> {
        if month > 12 {
            return None;
        }
        let row = if comparison { 176 } else { 158 };
        self.num(MONTHLY, &format!("{col}{}", row + month))
    }
    pub fn period(&self, comparison: bool, index: usize) -> CoolingMonth {
        let get = |col| self.monthly(comparison, index, col);
        let mut m = CoolingMonth {
            demand: get("OV"),
            unmet: get("QH"),
            ..Default::default()
        };
        match self.cooling {
            1 => {
                m.produced = get("OZ");
                m.supply = get("PA");
            }
            2 => {
                m.produced = get("PD");
                m.supply = get("PE");
            }
            3 => {
                m.produced = get("PH");
                m.thermal = get("PI");
                m.electricity = get("PJ");
                m.supply = get("PK");
                m.backup = get("PN");
                m.backup_energy = get("PP");
            }
            4 => {
                m.produced = get("PW");
                m.thermal = get("PV");
                m.backup = get("QA");
                m.backup_energy = get("QC");
            }
            5 => {
                m.produced = get("QF");
                m.supply = get("QG");
            }
            _ => {}
        }
        m
    }
    pub fn cooling_gap(&self) -> Option<CoolingGap> {
        if self.cooling == 0 {
            return None;
        }
        [false, true].into_iter().find_map(|comparison| {
            let kwh = self.period(comparison, 12).unmet.filter(|x| *x > 1e-6)?;
            let mut active = (0..12).filter(|i| {
                summer((*i + 1) as u8)
                    && self.period(comparison, *i).unmet.is_some_and(|x| x > 1e-6)
            });
            let first_month = active.next();
            let months = active.count() + usize::from(first_month.is_some());
            Some(CoolingGap {
                comparison,
                first_month,
                months,
                kwh,
            })
        })
    }

    pub fn unmet(&self) -> bool {
        self.cooling_gap().is_some()
    }
    pub fn has_months(&self) -> bool {
        self.monthly(false, 12, "OV").is_some()
    }
}
