//! Annual comparison between independent calculation paths. The hourly
//! energy calculation is shown only when its input stamp and period match.
use super::*;
use crate::study::{Method, Output};
pub mod assumptions;
mod calendar;
pub mod months;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hourly {
    pub hours: usize,
    pub heat: f64,
    pub cool: f64,
}
pub fn hourly(s: &Study, i: usize) -> Option<Hourly> {
    let e = calendar::year(s, i)?.energy;
    Some(Hourly {
        hours: e.hours,
        heat: e.heat,
        cool: e.cool,
    })
}
/// This is a place-name check, not an assertion that the weather series
/// and the monthly reference climate are the same data set. In particular
/// a CSV file name is never used to assign a municipality.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Location {
    Same,
    Different,
    Unknown,
}
impl Location {
    pub fn id(self) -> &'static str {
        match self {
            Self::Same => "same-city",
            Self::Different => "different-city",
            Self::Unknown => "unchecked",
        }
    }
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Same => l.t("Gleicher Ortsbezug", "Stessa località"),
            Self::Different => l.t("Abweichende Standorte", "Località diverse"),
            Self::Unknown => l.t("Ortsbezug ungeklärt", "Località da verificare"),
        }
    }
    fn check(
        group: Option<u8>,
        country: &str,
        city: &str,
        station: &str,
        qualifier: Option<&str>,
    ) -> Self {
        let text = |s: &str| {
            s.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        let (place, climate) = (text(city), text(station));
        if !matches!(group, Some(1..=3))
            || ["", "–", "-"].contains(&place.as_str())
            || ["", "–", "-"].contains(&climate.as_str())
            || country.trim().is_empty()
        {
            return Self::Unknown;
        }
        if !country.eq_ignore_ascii_case("IT") {
            return Self::Different;
        }
        // A bare duplicate cannot establish the weather location. A province
        // in the project name or a complete South Tyrol alias can resolve it.
        if let Some(q) = qualifier {
            if place == climate {
                return Self::Unknown;
            }
            let code = text(q);
            if place == format!("{climate} ({code})") || place == format!("{climate} · {code}") {
                return Self::Same;
            }
        } else if place == climate {
            return Self::Same;
        }
        if group == Some(2) {
            let code = |s: &str| review::radon::climate_station(s).map(|p| p.0);
            if let Some((a, b)) = code(city).zip(code(station)) {
                return if a == b { Self::Same } else { Self::Different };
            }
            return Self::Unknown;
        }
        Self::Different
    }
}
pub fn location(p: &Project, r: &ResultSet) -> Location {
    at_site(p, r, r.review.climate_group)
}

pub(super) fn at_site(p: &Project, r: &ResultSet, group: Option<u8>) -> Location {
    if r.issues.iter().any(|q| q == "climate-selection") {
        return Location::Unknown;
    }
    let qualifier = r
        .locality
        .as_ref()
        .filter(|q| q.ambiguous)
        .map(|q| q.code.as_str());
    Location::check(
        group,
        &p.site.country,
        &p.site.city,
        &r.string("climate"),
        qualifier,
    )
}
pub(super) fn safe(s: &str) -> String {
    let mut v = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if v.starts_with(['=', '+', '-', '@']) {
        v.insert(0, '\'');
    }
    v
}
pub fn weather_name(p: &Project) -> String {
    safe(
        p.weather
            .source
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default(),
    )
}
#[derive(Clone, Debug)]
pub struct Row {
    pub id: &'static str,
    pub local: Option<f64>,
    pub excel: Option<f64>,
    pub hourly: Option<f64>,
}
impl Row {
    pub fn label(&self, l: Lang) -> &'static str {
        match self.id {
            "heat" => l.t("Heizwärme", "Riscaldamento"),
            "cool" => l.t("Kühlung sensibel", "Raffrescamento sensibile"),
            _ => "",
        }
    }
    pub fn difference(&self, a: Option<f64>) -> Option<f64> {
        self.excel.zip(a).map(|(ref_value, x)| {
            let d = x - ref_value;
            if d.abs() < 1e-8 { 0. } else { d }
        })
    }
}
fn trusted<'a>(r: &ResultSet, ref_data: Option<&'a Comparison>) -> Option<&'a Comparison> {
    ref_data.filter(|d| {
        d.annual_complete
            && d.identical_inputs()
            && d.variant == r.variant
            && d.model_sha256 == r.model_sha256
            && d.input_sha256 == r.input_sha256
            && d.template_sha256 == r.template_sha256
    })
}
pub fn rows(r: &ResultSet, ref_data: Option<&Comparison>, e: Option<Hourly>) -> [Row; 2] {
    let valid = trusted(r, ref_data);
    ["heat", "cool"].map(|id| Row {
        id,
        local: r.num(id),
        excel: valid
            .and_then(|d| d.results.iter().find(|x| x.id == id))
            .and_then(|v| v.reference.number()),
        hourly: e.map(|e| if id == "heat" { e.heat } else { e.cool }),
    })
}
/// Annual comparison built from the same twelve monthly contributions as
/// the PDF and the seasonal view. There is no implicit fallback from a
/// selected, incomplete Excel comparison to the native calculation.
pub struct Annual {
    pub hours: Option<usize>,
    pub place: Location,
    pub items: [AnnualRow; 2],
}
pub struct AnnualRow {
    pub energy: Row,
    pub basis: Option<months::Basis>,
    pub change: Option<months::Difference>,
}
impl AnnualRow {
    pub fn percent(&self) -> Option<f64> {
        let base = match self.basis? {
            months::Basis::Local => self.energy.local,
            months::Basis::Excel => self.energy.excel,
        }?;
        if base <= 0. {
            return None;
        }
        let value = self.change?.total() / base * 100.;
        value.is_finite().then_some(value)
    }
}
pub fn annual(s: &Study, i: usize, r: &ResultSet, source: Option<&Comparison>) -> Annual {
    let calendar = calendar::year(s, i);
    let e = calendar.as_ref().map(|c| Hourly {
        hours: c.energy.hours,
        heat: c.energy.heat,
        cool: c.energy.cool,
    });
    let place = location(&s.project, r);
    let items = rows(r, source, e).map(|energy| {
        let p = months::build(r, source, calendar.as_ref(), place, energy.id == "cool");
        AnnualRow {
            energy,
            basis: p.basis,
            change: p.difference(),
        }
    });
    Annual {
        hours: e.map(|e| e.hours),
        place,
        items,
    }
}
pub fn export(
    dir: &Path,
    s: &Study,
    i: usize,
    r: &ResultSet,
    ref_data: Option<&Comparison>,
    lang: Lang,
) -> Result<()> {
    let comparison = annual(s, i, r, ref_data);
    let place = comparison.place;
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Methodenvergleich.csv"))?;
    list.write_record([
        "Variante",
        lang.t("Bedarf", "Fabbisogno"),
        lang.t("Zeitschritte h", "Durata h"),
        lang.t("Statik kWh", "Statico kWh"),
        "ProCasaClima 1.3.7 kWh",
        lang.t("Stundenrechnung kWh", "Orario kWh"),
        lang.t("Statik minus Excel kWh", "Statico meno Excel kWh"),
        lang.t("Stundenrechnung minus Excel kWh", "Orario meno Excel kWh"),
        lang.t("Stundenrechnung minus Excel %", "Orario meno Excel %"),
        lang.t("Eingaben SHA-256", "Dati SHA-256"),
        "Excel SHA-256",
        lang.t("Wetterkennung", "Identificativo meteo"),
        lang.t("Ortsbezug", "Località"),
        lang.t("Klimastandort Statik", "Località statica"),
        lang.t(
            "Projektstandort Stundenrechnung",
            "Località del progetto orario",
        ),
        lang.t("Wetterdatei", "File meteo"),
        lang.t("Basis Jahresvergleich", "Base confronto annuale"),
        lang.t("Δ in der Saison kWh", "Δ in stagione kWh"),
        lang.t("Außerhalb der Saison kWh", "Fuori stagione kWh"),
        lang.t("Stundenrechnung minus Basis kWh", "Orario meno base kWh"),
        lang.t("Stundenrechnung minus Basis %", "Orario meno base %"),
    ])?;
    for item in &comparison.items {
        let row = &item.energy;
        let number = |x: Option<f64>| x.map(|n| lang.num(n, 6)).unwrap_or_default();
        let delta = row
            .difference(row.hourly)
            .filter(|_| place == Location::Same);
        let percent = delta
            .zip(row.excel)
            .filter(|(_, y)| *y > 0.)
            .map(|(x, y)| 100. * x / y);
        let mut name = r.variant.clone();
        if name.trim_start().starts_with(['=', '+', '-', '@']) {
            name.insert(0, '\'');
        }
        list.write_record([
            name.as_str(),
            row.label(lang),
            &comparison.hours.map(|n| n.to_string()).unwrap_or_default(),
            &number(row.local),
            &number(row.excel),
            &number(row.hourly),
            &number(row.difference(row.local)),
            &number(delta),
            &number(percent),
            &r.input_sha256,
            ref_data.map_or("", |x| x.source_sha256.as_str()),
            if comparison.hours.is_some() {
                s.project.weather.digest.as_str()
            } else {
                ""
            },
            place.id(),
            &safe(&r.string("climate")),
            &safe(&s.project.site.city),
            &weather_name(&s.project),
            item.basis.map_or("", |v| v.label(lang)),
            &number(item.change.map(|d| d.inside)),
            &number(item.change.map(|d| d.outside)),
            &number(item.change.map(|d| d.total())),
            &number(item.percent()),
        ])?;
    }
    list.flush()?;
    assumptions::export(dir, s, i, r, lang)?;
    months::export(dir, s, i, r, ref_data, lang)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compare_at_project_location_only() {
        use Location::*;
        let cmp = |group, city, station| Location::check(Some(group), "IT", city, station, None);
        let named = |group, city, station, code| {
            Location::check(Some(group), "IT", city, station, Some(code))
        };
        assert_eq!(named(1, "Samone", "Samone", "TN"), Unknown);
        assert_eq!(named(1, "Samone (TN)", "Samone", "TN"), Same);
        assert_eq!(named(1, "Samone (TN)", "Samone", "TO"), Different);
        assert_eq!(named(1, "Samone · TO", "Samone", "TO"), Same);
        assert_eq!(named(2, "Corvara", "Corvara", "BZ"), Unknown);
        assert_eq!(named(2, "Corvara in Badia", "Corvara", "BZ"), Same);
        assert_eq!(named(1, "Corvara in Badia", "Corvara", "PE"), Different);
        assert_eq!(cmp(2, "Bozen", "Bolzano"), Same);
        assert_eq!(cmp(2, "Bozen", "Curon"), Different);
        assert_eq!(cmp(2, "Graun im Vinschgau", "Curon"), Same);
        assert_eq!(cmp(2, "Brixen", "–"), Unknown);
        assert_eq!(cmp(4, "Bozen", "Bozen"), Unknown);
        assert_eq!(cmp(1, "Roma", "ROMA"), Same);
        assert_eq!(cmp(1, "Bozen", "Agrigento"), Different);
        assert_eq!(safe("  =4+3"), "'=4+3");
    }
    #[test]
    fn signs_and_unavailable() {
        let base = Row {
            id: "heat",
            excel: Some(50.),
            local: Some(50. - 1e-10),
            hourly: Some(22.),
        };
        assert_eq!(base.difference(base.local), Some(0.));
        assert_eq!(base.difference(base.hourly), Some(-28.));
        assert_eq!(base.difference(None), None);
    }
    #[test]
    fn annual_change_has_no_percentage_without_a_positive_basis() {
        let mut item = AnnualRow {
            energy: Row {
                id: "heat",
                local: Some(0.),
                excel: Some(20.),
                hourly: Some(15.),
            },
            basis: None,
            change: Some(months::Difference {
                inside: -7.,
                outside: 2.,
            }),
        };
        assert_eq!(item.percent(), None);
        item.basis = Some(months::Basis::Local);
        assert_eq!(item.percent(), None);
        item.basis = Some(months::Basis::Excel);
        assert_eq!(item.percent(), Some(-25.));
        item.change = None;
        assert_eq!(item.percent(), None);
    }
}
