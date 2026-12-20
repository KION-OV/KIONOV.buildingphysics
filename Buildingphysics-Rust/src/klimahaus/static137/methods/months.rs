//! The workbook exposes monthly loads even outside its annual accounting
//! periods. Keep the raw cells visible, but only subtract the contribution
//! included in the annual total.
use super::*;
use calendar::Calendar;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Basis {
    Excel,
    Local,
}
impl Basis {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Excel => "Excel",
            Self::Local => l.t("Statik", "Statico"),
        }
    }
}

#[derive(Default, Debug)]
pub struct Line {
    pub included: bool,
    pub local: Option<f64>,
    pub excel: Option<f64>,
    pub hourly: Option<f64>,
    pub hours: Option<u32>,
    pub static_temperature: Option<f64>,
    pub weather_temperature: Option<f64>,
}
impl Line {
    pub fn booked(&self, value: Option<f64>) -> Option<f64> {
        value.map(|x| if self.included { x } else { 0. })
    }
    pub fn delta(&self, basis: Option<Basis>) -> Option<f64> {
        let base = match basis? {
            Basis::Local => self.local,
            Basis::Excel => self.excel,
        };
        Some(self.hourly? - self.booked(base)?)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difference {
    pub inside: f64,
    pub outside: f64,
}
impl Difference {
    pub fn total(self) -> f64 {
        self.inside + self.outside
    }
}

#[derive(Debug)]
pub struct Profile {
    pub lines: [Line; 12],
    pub year: Option<i32>,
    pub basis: Option<Basis>,
}
impl Profile {
    pub fn difference(&self) -> Option<Difference> {
        let mut d = Difference {
            inside: 0.,
            outside: 0.,
        };
        for m in &self.lines {
            let value = m.delta(self.basis)?;
            if m.included {
                d.inside += value;
            } else {
                d.outside += value;
            }
        }
        Some(d)
    }
}
fn balanced(lines: &[Line; 12], which: Basis, annual: Option<f64>) -> bool {
    let monthly: Option<f64> = lines
        .iter()
        .map(|m| {
            m.booked(match which {
                Basis::Excel => m.excel,
                Basis::Local => m.local,
            })
        })
        .sum();
    monthly
        .zip(annual)
        .is_some_and(|(x, y)| (x - y).abs() < 1e-6)
}

pub fn profile(
    s: &Study,
    i: usize,
    r: &ResultSet,
    source: Option<&Comparison>,
    cooling: bool,
) -> Profile {
    build(
        r,
        source,
        calendar::year(s, i).as_ref(),
        location(&s.project, r),
        cooling,
    )
}

pub(super) fn build(
    r: &ResultSet,
    source: Option<&Comparison>,
    calendar: Option<&Calendar<'_>>,
    place: Location,
    cooling: bool,
) -> Profile {
    let valid = trusted(r, source);
    let series = report::SERIES[usize::from(cooling)];
    let excel = |id: &str, cell: Option<&str>| {
        let mut it = valid?.results.iter().filter(|v| v.id == id);
        let check = it.next()?;
        if it.next().is_some() || cell.is_some_and(|addr| addr != check.cell) {
            return None;
        }
        check.reference.number().filter(|x| x.is_finite())
    };
    let year = calendar.map(|c| c.energy.monthly[0].year);
    let lines = std::array::from_fn(|i| {
        let month = i + 1;
        let local = r
            .months
            .get(i)
            .filter(|m| m.month == month)
            .and_then(|m| if cooling { m.cooling } else { m.heating })
            .filter(|x| x.is_finite());
        let hourly = calendar.map(|c| &c.energy.monthly[i]);
        Line {
            included: production::summer(month as u8) == cooling,
            local,
            excel: excel(
                &format!("{}-{month:02}", series.reference),
                Some(&format!("{MONTHLY}!{}", series.address(month))),
            ),
            hourly: hourly.map(|h| if cooling { h.cool } else { h.heat }),
            hours: hourly.map(|h| h.hours),
            static_temperature: r
                .review
                .moisture
                .as_ref()
                .and_then(|v| v.weather.as_ref())
                .map(|w| w[i][0])
                .filter(|x| x.is_finite()),
            weather_temperature: calendar.map(|c| c.temperature[i]),
        }
    });
    let local_complete = r.months.len() == 12
        && r.seasonal_sum_ok
        && balanced(&lines, Basis::Local, r.num(series.reference));
    // A selected but inconsistent or incomplete reference must never silently
    // change the basis of comparison to the local result.
    let basis = if year.is_none() || place != Location::Same || !local_complete {
        None
    } else if source.is_none() {
        Some(Basis::Local)
    } else if balanced(&lines, Basis::Excel, excel(series.reference, None)) {
        Some(Basis::Excel)
    } else {
        None
    };
    Profile { lines, year, basis }
}

pub(super) fn export(
    dir: &Path,
    s: &Study,
    i: usize,
    r: &ResultSet,
    source: Option<&Comparison>,
    l: Lang,
) -> Result<()> {
    let calendar = calendar::year(s, i);
    let place = location(&s.project, r);
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Methodenmonate.csv"))?;
    list.write_record([
        "Variante",
        l.t("Bedarf", "Fabbisogno"),
        l.t("Monat", "Mese"),
        l.t("Im statischen Jahr", "Nel totale statico"),
        l.t("Statik roh kWh", "Statico grezzo kWh"),
        l.t("Excel roh kWh", "Excel grezzo kWh"),
        l.t("Statik Anteil kWh", "Quota statica kWh"),
        l.t("Excel Anteil kWh", "Quota Excel kWh"),
        l.t("Wetterjahr UTC", "Anno meteo UTC"),
        l.t("Stunden", "Ore"),
        l.t("Stundenrechnung kWh", "Calcolo orario kWh"),
        l.t("Basis für Differenz", "Base per differenza"),
        l.t("Δ innerhalb kWh", "Δ in stagione kWh"),
        l.t("Δ außerhalb kWh", "Δ fuori stagione kWh"),
        l.t("Δ zum Jahr kWh", "Δ sul totale annuo kWh"),
        l.t(
            "Außentemperatur Statik °C",
            "Temperatura esterna statica °C",
        ),
        l.t(
            "Außentemperatur Wetterjahr °C",
            "Temperatura esterna anno meteo °C",
        ),
        l.t("Quelle Bedarf", "Origine fabbisogno"),
        l.t("Quelle Temperatur", "Origine temperatura"),
        l.t("Ortsbezug", "Località"),
        l.t("Eingaben SHA-256", "Dati SHA-256"),
        "Excel SHA-256",
        l.t("Wetterkennung", "Identificativo meteo"),
    ])?;
    let num = |n: Option<f64>| n.map(|x| l.num(x, 6)).unwrap_or_default();
    for cooling in [false, true] {
        let series = report::SERIES[usize::from(cooling)];
        let profile = build(r, source, calendar.as_ref(), place, cooling);
        for (j, m) in profile.lines.iter().enumerate() {
            let month = j + 1;
            let delta = m.delta(profile.basis);
            list.write_record([
                safe(&r.variant).as_str(),
                l.t(series.de, series.it),
                &month.to_string(),
                if m.included { "1" } else { "0" },
                &num(m.local),
                &num(m.excel),
                &num(m.booked(m.local)),
                &num(m.booked(m.excel)),
                &profile.year.map(|v| v.to_string()).unwrap_or_default(),
                &m.hours.map(|v| v.to_string()).unwrap_or_default(),
                &num(m.hourly),
                profile.basis.map_or("", |b| b.label(l)),
                &num(delta.filter(|_| m.included)),
                &num(delta.filter(|_| !m.included)),
                &num(delta),
                &num(m.static_temperature),
                &num(m.weather_temperature),
                &format!("{MONTHLY}!{}", series.address(month)),
                &format!("{MONTHLY}!C{}", 158 + j),
                place.id(),
                &r.input_sha256,
                trusted(r, source).map_or("", |v| v.source_sha256.as_str()),
                if calendar.is_some() {
                    &s.project.weather.digest
                } else {
                    ""
                },
            ])?;
        }
    }
    list.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn demo(cooling: bool) -> Profile {
        let lines = std::array::from_fn(|i| {
            let included = production::summer(i as u8 + 1) == cooling;
            Line {
                included,
                local: Some(12.),
                excel: Some(10.),
                hourly: Some(if included { 7. } else { 2. }),
                ..Default::default()
            }
        });
        Profile {
            lines,
            year: Some(2022),
            basis: Some(Basis::Excel),
        }
    }
    #[test]
    fn only_booked_months_are_subtracted_and_diverging_effects_are_additive() {
        for (cooling, n) in [(false, 7.), (true, 5.)] {
            let mut p = demo(cooling);
            assert!(balanced(&p.lines, Basis::Local, Some(12. * n)));
            assert!(balanced(&p.lines, Basis::Excel, Some(10. * n)));
            assert!(!balanced(&p.lines, Basis::Excel, Some(120.)));
            let d = p.difference().unwrap();
            assert_eq!(d.inside, -3. * n);
            assert_eq!(d.outside, 2. * (12. - n));
            assert_eq!(
                d.total(),
                p.lines.iter().map(|m| m.hourly.unwrap()).sum::<f64>() - 10. * n
            );
            p.basis = Some(Basis::Local);
            assert_eq!(p.difference().unwrap().inside, -5. * n);
            p.basis = None;
            assert!(p.difference().is_none());
        }
    }
    #[test]
    fn missing_cell_outside_season_is_not_evidence_of_a_zero_load() {
        let mut p = demo(false);
        p.lines[7].excel = None;
        assert!(!balanced(&p.lines, Basis::Excel, Some(70.)));
        assert!(p.difference().is_none());
        assert_eq!(p.lines[7].booked(Some(10.)), Some(0.));
        assert_eq!(p.lines[7].booked(None), None);
    }
}
