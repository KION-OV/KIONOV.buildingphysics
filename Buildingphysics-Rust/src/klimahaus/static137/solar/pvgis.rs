//! Offline checks for a user-supplied JRC PVcalc JSON export.
//! A digest identifies the selected file. It cannot certify its author.
//! Do not make a network request or use annual production from another model.
use super::*;
use crate::model::Site;
use anyhow::anyhow;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Report {
    pub lat: f64,
    pub lon: f64,
    pub elevation: f64,
    pub database: String,
    pub first: i32,
    pub last: i32,
    pub horizon: bool,
    pub mounting: String,
    pub technology: String,
    pub loss: f64,
    pub kw: f64,
    pub tilt: f64,
    pub azimuth: f64,
    pub optimal: bool,
    pub months: [f64; 12],
    pub annual: f64,
    pub specific: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    pub source: Source,
    pub report: Option<Report>,
    pub distance_m: Option<f64>,
    pub coordinates: bool,
    pub station: bool,
    pub orientation: Option<bool>,
    pub conflict: bool,
}
impl Check {
    pub fn matches(&self) -> bool {
        self.coordinates
            && self.station
            && self.orientation != Some(false)
            && !self.conflict
            && self.report.is_some()
    }
    pub fn specific(&self) -> Option<f64> {
        if self.matches() {
            self.report.as_ref().map(|r| r.specific)
        } else {
            None
        }
    }
    pub fn state(&self, l: Lang) -> &'static str {
        if self.report.is_none() {
            l.t("Quelle fehlt oder geändert", "Fonte mancante o modificata")
        } else if !self.coordinates {
            l.t("Standort weicht ab", "Località diversa")
        } else if !self.station {
            l.t("Klimastandort prüfen", "Verificare la località climatica")
        } else if self.orientation == Some(false) {
            l.t(
                "Dachrichtung oder Neigung abweichend",
                "Orientamento o inclinazione diversi",
            )
        } else if self.conflict {
            l.t("Manueller Ertrag weicht ab", "Resa manuale diversa")
        } else if self.orientation.is_none() {
            l.t(
                "Standort gleich, Ausrichtung prüfen",
                "Stessa località, verificare gli angoli",
            )
        } else {
            l.t(
                "Standort und Winkel stimmen überein",
                "Località e angoli corrispondono",
            )
        }
    }
}
impl Source {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.sha256.len() == 64
                && self
                    .sha256
                    .bytes()
                    .all(|v| v.is_ascii_hexdigit() && !v.is_ascii_uppercase()),
            "PVGIS · SHA-256"
        );
        Ok(())
    }
    fn path(&self) -> Result<PathBuf> {
        self.validate()?;
        Ok(store::local()
            .join("KlimaHaus")
            .join("PVGIS")
            .join(format!("{}.json", self.sha256)))
    }
    pub fn register(path: &Path) -> Result<Self> {
        let bytes = store::read(path, 2)?;
        let _ = Report::parse(&bytes)?;
        let source = Self {
            sha256: store::hash(&bytes),
        };
        let local = source.path()?;
        if !local.exists() {
            std::fs::create_dir_all(local.parent().unwrap())?;
            store::write(&local, &bytes)?;
        }
        source.load()?;
        Ok(source)
    }
    pub fn load(&self) -> Result<Report> {
        let raw = store::read(&self.path()?, 2)?;
        ensure!(store::hash(&raw) == self.sha256, "PVGIS · SHA-256");
        Report::parse(&raw)
    }
    pub fn verify(
        &self,
        site: &Site,
        station: bool,
        orientation: Option<(f64, f64)>,
        manual: Option<f64>,
    ) -> Check {
        self.check(site, station, orientation, manual, self.load().ok())
    }
    fn check(
        &self,
        site: &Site,
        station: bool,
        orientation: Option<(f64, f64)>,
        manual: Option<f64>,
        report: Option<Report>,
    ) -> Check {
        let mut check = Check {
            source: self.clone(),
            report: None,
            distance_m: None,
            coordinates: false,
            station,
            orientation: None,
            conflict: false,
        };
        if let Some(q) = report {
            if (-90.0..=90.0).contains(&site.lat) && (-180.0..=180.0).contains(&site.lon) {
                let phi = site.lat.to_radians();
                let lat = q.lat.to_radians();
                let dl = delta(site.lon, q.lon).to_radians();
                let h = ((phi - lat) * 0.5).sin().powi(2)
                    + phi.cos() * lat.cos() * (dl * 0.5).sin().powi(2);
                check.distance_m = Some(12742000. * h.clamp(0., 1.).sqrt().asin());
                // A fixed comparison precision, never a permitted distance under law.
                check.coordinates =
                    (site.lat - q.lat).abs() <= 0.0000005 && delta(site.lon, q.lon) <= 0.0000005;
            }
            check.orientation = orientation.map(|(tilt, azimuth)| {
                (tilt - q.tilt).abs() < 1e-6
                    && (tilt.abs() < 1e-6 || delta(azimuth, q.azimuth) < 1e-6)
            });
            check.conflict = manual.is_some_and(|x| (x - q.specific).abs() > 1e-7);
            check.report = Some(q);
        }
        check
    }
}

#[derive(Deserialize)]
struct File {
    inputs: Inputs,
    outputs: Outputs,
    meta: Meta,
}
#[derive(Deserialize)]
struct Inputs {
    location: Location,
    meteo_data: Meteo,
    mounting_system: Fixed<Installation>,
    pv_module: Module,
}
#[derive(Deserialize)]
struct Location {
    latitude: f64,
    longitude: f64,
    elevation: f64,
}
#[derive(Deserialize)]
struct Meteo {
    radiation_db: String,
    year_min: i32,
    year_max: i32,
    use_horizon: bool,
}
#[derive(Deserialize)]
struct Installation {
    slope: Angle,
    azimuth: Angle,
    #[serde(rename = "type")]
    mounting: String,
}
#[derive(Deserialize)]
struct Angle {
    value: f64,
    optimal: bool,
}
#[derive(Deserialize)]
struct Module {
    technology: String,
    peak_power: f64,
    system_loss: f64,
}
#[derive(Deserialize)]
struct Fixed<T> {
    fixed: T,
}
#[derive(Deserialize)]
struct Outputs {
    monthly: Fixed<[Row; 12]>,
    totals: Fixed<Total>,
}
#[derive(Deserialize)]
struct Row {
    month: u8,
    #[serde(rename = "E_m")]
    energy: f64,
}
#[derive(Deserialize)]
struct Total {
    #[serde(rename = "E_y")]
    energy: f64,
}
#[derive(Deserialize)]
struct Meta {
    outputs: Metadata,
}
#[derive(Deserialize)]
struct Metadata {
    monthly: Variables,
    totals: Variables,
}
#[derive(Deserialize)]
struct Variables {
    variables: BTreeMap<String, Measure>,
}
#[derive(Deserialize)]
struct Measure {
    units: String,
}

impl Report {
    fn parse(raw: &[u8]) -> Result<Self> {
        let d: File = serde_json::from_slice(raw.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(raw))
            .map_err(|e| anyhow!("PVGIS · PVcalc JSON · {e}"))?;
        let Inputs {
            location: p,
            meteo_data: m,
            mounting_system: Fixed { fixed: a },
            pv_module: b,
        } = d.inputs;
        ensure!(
            d.meta
                .outputs
                .monthly
                .variables
                .get("E_m")
                .is_some_and(|v| v.units == "kWh/mo")
                && d.meta
                    .outputs
                    .totals
                    .variables
                    .get("E_y")
                    .is_some_and(|v| v.units == "kWh/y"),
            "PVGIS · kWh/mo · kWh/y"
        );
        ensure!(
            (-90.0..=90.).contains(&p.latitude)
                && (-180.0..=180.).contains(&p.longitude)
                && (-550.0..=9000.).contains(&p.elevation),
            "PVGIS · Standort / Località"
        );
        ensure!(
            (1900..=2200).contains(&m.year_min) && (m.year_min..=2200).contains(&m.year_max),
            "PVGIS · Zeitraum / Periodo"
        );
        for v in [&m.radiation_db, &b.technology, &a.mounting] {
            ensure!(
                !v.trim().is_empty()
                    && v.len() <= 99
                    && !v.trim_start().starts_with(['=', '+', '-', '@'])
                    && !v.chars().any(char::is_control),
                "PVGIS · Metadaten / Metadati"
            );
        }
        ensure!(
            (0.0..=90.).contains(&a.slope.value)
                && (-180.0..=180.).contains(&a.azimuth.value)
                && (0.0..=100.).contains(&b.system_loss)
                && b.peak_power > 0.
                && b.peak_power <= 1e9,
            "PVGIS · Anlage / Impianto"
        );
        let mut months = [0.; 12];
        for (i, row) in d.outputs.monthly.fixed.into_iter().enumerate() {
            ensure!(
                row.month as usize == i + 1 && row.energy >= 0.,
                "PVGIS · Monat / Mese · {}",
                i + 1
            );
            months[i] = row.energy;
        }
        let annual = d.outputs.totals.fixed.energy;
        let specific = annual / b.peak_power;
        // Twelve inputs and one total each have at most 0.005 kWh rounding error.
        ensure!(
            (0.0..=8784.).contains(&specific)
                && (months.iter().sum::<f64>() - annual).abs() <= 0.0650001,
            "PVGIS · Jahressumme / Somma annuale"
        );
        Ok(Self {
            lat: p.latitude,
            lon: p.longitude,
            elevation: p.elevation,
            database: m.radiation_db,
            first: m.year_min,
            last: m.year_max,
            horizon: m.use_horizon,
            mounting: a.mounting,
            technology: b.technology,
            loss: b.system_loss,
            kw: b.peak_power,
            tilt: a.slope.value,
            azimuth: a.azimuth.value,
            optimal: a.azimuth.optimal || a.slope.optimal,
            months,
            annual,
            specific,
        })
    }
}

pub fn attach(s: &mut Study, name: &str, path: &Path) -> Result<()> {
    let mut indices = s
        .project
        .cases
        .iter()
        .enumerate()
        .filter(|(_, q)| q.name == name);
    let (i, c) = indices.next().context("Variante")?;
    ensure!(indices.next().is_none(), "Variante");
    let mut cfg = Settings::for_case(&s.project, c);
    let source = Source::register(path)?;
    cfg.solar.pvgis = Some(source);
    s.project.cases[i].kh_static = Some(cfg);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value as J, json};
    fn json_case() -> J {
        let months = (1..=12)
            .map(|k| json!({"month":k,"E_m":150.0}))
            .collect::<Vec<_>>();
        json!({"inputs":{
    "location":{"latitude":46.5,"longitude":11.35,"elevation":250.},
    "meteo_data":{"radiation_db":"Test","year_min":2005,"year_max":2023,"use_horizon":true},
    "mounting_system":{"fixed":{"slope":{"value":35.,"optimal":false},"azimuth":{"value":90.,"optimal":false},"type":"building-integrated"}},
    "pv_module":{"technology":"c-Si","peak_power":2.,"system_loss":14.}
 },
 "outputs":{"monthly":{"fixed":months},"totals":{"fixed":{"E_y":1800.}}},
 "meta":{"outputs":{"monthly":{"variables":{"E_m":{"units":"kWh/mo"}}},"totals":{"variables":{"E_y":{"units":"kWh/y"}}}}}})
    }
    fn parse(v: &J) -> Result<Report> {
        Report::parse(&serde_json::to_vec(v)?)
    }

    #[test]
    fn export_requires_twelve_months_correct_units_and_rounding_tolerance() {
        let mut value = json_case();
        let report = parse(&value).unwrap();
        assert_eq!(report.specific, 900.);
        value["outputs"]["totals"]["fixed"]["E_y"] = json!(1800.05);
        assert!(parse(&value).is_ok());
        for (k, v) in [
            ("/outputs/totals/fixed/E_y", json!(1800.07)),
            ("/outputs/monthly/fixed/8/month", json!(8)),
            ("/outputs/monthly/fixed/11/E_m", json!(-1)),
            ("/inputs/pv_module/peak_power", json!(0.)),
            ("/inputs/location/latitude", json!(91.)),
            ("/inputs/mounting_system/fixed/azimuth/value", json!(181.)),
            ("/meta/outputs/totals/variables/E_y/units", json!("MWh/y")),
            ("/inputs/meteo_data/radiation_db", json!("=EX")),
            ("/inputs/meteo_data/year_max", json!(2004)),
            ("/outputs/monthly/fixed", json!([])),
            ("/inputs/mounting_system", json!({"tracking":{}})),
        ] {
            let mut copy = json_case();
            *copy.pointer_mut(k).unwrap() = v;
            assert!(parse(&copy).is_err(), "{k}");
        }
        assert!(
            Source {
                sha256: "../file".into()
            }
            .path()
            .is_err()
        );
    }
    #[test]
    fn project_coordinates_climate_orientation_and_declared_yield_must_agree() {
        let source = Source {
            sha256: "a".repeat(64),
        };
        let site = Site::preset("IT");
        let report = parse(&json_case()).unwrap();
        let check = |p: &Site, s: bool, a, m| source.check(p, s, a, m, Some(report.clone()));
        let same = Some((35., 90.));
        assert_eq!(check(&site, true, same, None).specific(), Some(900.));
        assert!(check(&site, true, None, Some(900.)).matches());
        assert!(!check(&site, true, same, Some(899.99)).matches());
        assert!(!check(&site, false, same, None).matches());
        assert!(!check(&site, true, Some((35., -90.)), None).matches());
        let mut other = site.clone();
        other.lat -= 0.01;
        let mismatch = check(&other, true, same, None);
        assert!(mismatch.distance_m.unwrap() > 1100. && !mismatch.matches());
        assert!(
            source
                .check(&site, true, same, None, None)
                .specific()
                .is_none()
        );
    }
}
