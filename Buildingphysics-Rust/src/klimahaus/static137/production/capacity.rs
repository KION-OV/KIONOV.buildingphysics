//! Monthly upper bounds read from the same calculation as the dispatch.
//! The hours in N are workbook hours, not observed machine run times.
use super::*;

struct Source {
    power: &'static str,
    factor: &'static str,
    limit: &'static str,
}

fn source(kind: u8) -> Option<Source> {
    let (power, factor, limit) = match kind {
        1 => ("J42", "OX", "OY"),
        2 => ("J51", "PB", "PC"),
        3 => ("J61", "PF", "PG"),
        4 => ("J80", "PQ", "PR"),
        5 => ("J95", "QD", "QE"),
        _ => return None,
    };
    Some(Source {
        power,
        factor,
        limit,
    })
}

// Supplementary formula operands. Keep the existing selected reference
// series stable. The complete formula comparison includes these cells.
pub(super) fn read(t: &Template, calc: &mut Calculation<'_>, kind: u8) -> BTreeMap<String, f64> {
    let mut limits = BTreeMap::new();
    if let Some(s) = source(kind) {
        for row in (162..=166).chain(180..=184) {
            for col in ["N", s.factor, s.limit] {
                let addr = format!("{col}{row}");
                if let Ok(key) = t.book.key(MONTHLY, &addr)
                    && t.book.is_formula(key)
                    && let Ok(Input::Number(value)) = Input::from_value(calc.value(key))
                    && value.is_finite()
                {
                    limits.insert(addr, value);
                }
            }
        }
    }
    limits
}

#[derive(Clone, Debug)]
pub struct Capacity {
    pub row: usize,
    pub cell: &'static str,
    pub factor_column: &'static str,
    pub limit_column: &'static str,
    pub power: f64,
    pub hours: f64,
    pub factor: f64,
    pub available: f64,
    pub demand: f64,
    pub delivered: f64,
    pub missing: f64,
    /// Rounded up to the next hundredth of a kW for this one month.
    /// No automatic change to the original input or the device rating.
    pub trial_kw: Option<f64>,
}

fn close(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-7 + 1e-9 * b.abs()
}

fn step(need: f64, yield_per_kw: f64) -> Option<f64> {
    if yield_per_kw <= 0. || !yield_per_kw.is_finite() {
        return None;
    }
    let hundredths = need / yield_per_kw * 100.;
    if !hundredths.is_finite() || hundredths <= 0. {
        return None;
    }
    // A mathematically exact hundredth can be one ULP above the integer.
    let low = hundredths.floor() / 100.;
    let kw = if low * yield_per_kw + 1e-9 >= need {
        low
    } else {
        hundredths.ceil() / 100.
    };
    (kw * yield_per_kw + 1e-9 >= need && (kw - 0.01) * yield_per_kw < need).then_some(kw)
}

impl Balance {
    pub fn capacity(&self, comparison: bool, month: usize) -> Option<Capacity> {
        if !(4..=8).contains(&month) {
            return None;
        }
        let src = source(self.cooling)?;
        let row = (if comparison { 176 } else { 158 }) + month;
        let number = |col: &str| self.limits.get(&format!("{col}{row}")).copied();
        let m = self.period(comparison, month);
        let power = self.num(COOL, src.power)?;
        let (hours, factor, available) = (number("N")?, number(src.factor)?, number(src.limit)?);
        let (delivered, missing, need) = (m.produced?, m.unmet?, m.demand?);
        if !m.closed()
            || ![power, hours, factor, available, delivered, missing, need]
                .iter()
                .all(|n| n.is_finite() && *n >= -1e-7)
            || hours < 0.
            || available < 0.
            || factor <= 0.
            || power <= 0.
            || !close(available, power * hours * factor)
            || (delivered > available && !close(delivered, available))
        {
            return None;
        }
        // Direct systems take the smaller of monthly need and output limit.
        // Combined systems can also be restricted by coverage and solar heat.
        if matches!(self.cooling, 1 | 2)
            && (!close(delivered, available.min(need)) || !close(m.supply? * factor, delivered))
        {
            return None;
        }
        let trial_kw = if self.cooling == 1 && missing > 1e-6 {
            step(need, hours * factor).filter(|kw| *kw > power)
        } else {
            None
        };
        Some(Capacity {
            cell: src.power,
            factor_column: src.factor,
            limit_column: src.limit,
            row,
            power,
            hours,
            factor,
            available,
            demand: need,
            delivered,
            missing,
            trial_kw,
        })
    }
}

impl Capacity {
    pub fn monthly_totals(&self, l: Lang) -> String {
        let q = l.num(self.demand, 2);
        let u = self.residual(l);
        match l {
            Lang::De => format!("Bedarf {q} kWh · ungedeckt {u} kWh"),
            Lang::It => format!("Fabbisogno {q} kWh · scoperti {u} kWh"),
        }
    }

    pub fn residual(&self, l: Lang) -> String {
        if self.missing > 1e-6 && self.missing < 0.005 {
            "< 0,01".to_string()
        } else {
            l.num(self.missing, 2)
        }
    }

    pub fn formula(&self, l: Lang) -> String {
        let display = |x| {
            l.num(x, 4)
                .trim_end_matches('0')
                .trim_end_matches([',', '.'])
                .to_owned()
        };
        format!(
            "{} · {} kW × {} × {} h ≈ {} kWh",
            self.cell,
            display(self.power),
            display(self.factor),
            display(self.hours),
            l.num(self.available, 2)
        )
    }

    pub fn trial(&self, l: Lang) -> Option<String> {
        Some(format!(
            "{} · {} kW",
            l.t("Rechenprobe J42", "Prova J42"),
            l.num(self.trial_kw?, 2)
        ))
    }

    pub fn explanation(&self, l: Lang) -> &'static str {
        if self.trial_kw.is_some() {
            l.t(
              "Bei gleichem Faktor und denselben Stunden würde diese elektrische Leistung den Monatsbedarf rechnerisch decken. Auf 0,01 kW aufgerundet. Die Geräteauslegung erfordert eine eigene Kühllastberechnung.",
              "A parità di fattore e ore, questa potenza elettrica coprirebbe il fabbisogno mensile. Arrotondamento per eccesso a 0,01 kW. Per dimensionare la macchina serve un calcolo del carico frigorifero.",
            )
        } else if self.hours == 0. && self.missing > 1e-6 {
            l.t("Der Monat hat keine anrechenbaren Stunden. Eine höhere Leistung allein schließt die Lücke nicht.",
                "Il mese non ha ore utili. Aumentare la sola potenza non copre il deficit.")
        } else if matches!(self.cell, "J61" | "J80" | "J95") {
            l.t("Die Obergrenze gilt für die Hauptanlage. Deckungsanteil, Wärmeangebot und Zusatzanlage separat prüfen.",
                "Il limite riguarda l’impianto principale. Verificare a parte quota di copertura, calore disponibile e integrazione.")
        } else {
            l.t("Die Obergrenze nutzt die Stunden des Rechenblatts. Die erzeugte Kälte ist zusätzlich durch den Bedarf begrenzt.",
                "Il limite usa le ore del foglio di calcolo. La produzione è limitata anche dal fabbisogno.")
        }
    }
}
