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
    pub fn unmet(&self) -> bool {
        self.cooling != 0
            && [false, true]
                .iter()
                .any(|&v| self.period(v, 12).unmet.is_some_and(|x| x > 1e-6))
    }
    pub fn has_months(&self) -> bool {
        self.monthly(false, 12, "OV").is_some()
    }
}
