//! Fixed one-hour intervals, UTC end stamps. No remote data source.
use crate::{
    model::{Moisture, Site},
    store::hash,
};
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Datelike, Duration, Timelike, Utc};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
mod year;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Hour {
    #[serde(rename = "time_utc")]
    pub time: DateTime<Utc>,
    #[serde(rename = "temperature_c")]
    pub t: f64,
    #[serde(rename = "rh_pct")]
    pub rh: f64,
    #[serde(rename = "rain_mm")]
    pub rain: f64,
    #[serde(rename = "wind_ms")]
    pub wind: f64,
    #[serde(rename = "wind_from_deg")]
    pub direction: f64,
    #[serde(default, rename = "ghi_wm2")]
    pub ghi: Option<f64>,
    #[serde(default, rename = "dni_wm2")]
    pub dni: Option<f64>,
    #[serde(default, rename = "dhi_wm2")]
    pub dhi: Option<f64>,
    #[serde(default)]
    pub wdr_mm: Option<f64>,
    #[serde(default)]
    pub facade_shortwave_wm2: Option<f64>,
    #[serde(default)]
    pub facade_longwave_loss_wm2: Option<f64>,
}
impl Hour {
    pub fn middle(&self) -> DateTime<Utc> {
        self.time - Duration::minutes(30)
    }
    pub fn rain_load(&self, az: f64, exp: f64, dep: f64) -> f64 {
        self.wdr_mm.unwrap_or_else(|| {
            0.2 * exp
                * dep
                * self.rain
                * self.wind
                * (self.direction - az).to_radians().cos().max(0.)
        })
    }
    pub fn sun(&self, site: &Site) -> DVec3 {
        let mid = self.middle();
        sun_vector(site.lat, site.lon, mid.ordinal(), mid.hour() as f64 + 0.5)
    }
    pub fn solar_vertical(&self, sun: DVec3, az: f64) -> f64 {
        let d = az.to_radians();
        let dot = (d.sin() * sun.x + d.cos() * sun.y).max(0.);
        let direct = if sun.z > 0. {
            self.dni.unwrap_or(0.) * dot
        } else {
            0.
        };
        direct + 0.5 * (self.dhi.unwrap_or(0.) + 0.2 * self.ghi.unwrap_or(0.))
    }
}
/// East, north, up. UTC hour of the day expressed as decimal hours.
pub fn sun_vector(lat: f64, lon: f64, day: u32, hour: f64) -> DVec3 {
    let w = std::f64::consts::TAU / 365. * (day as f64 - 1. + (hour - 12.) / 24.);
    let eq = 229.18
        * (0.000075 + 0.001868 * w.cos()
            - 0.032077 * w.sin()
            - 0.014615 * (2. * w).cos()
            - 0.040849 * (2. * w).sin());
    let decl = 0.006918 - 0.399912 * w.cos() + 0.070257 * w.sin() - 0.006758 * (2. * w).cos()
        + 0.000907 * (2. * w).sin()
        - 0.002697 * (3. * w).cos()
        + 0.00148 * (3. * w).sin();
    let ha = (15. * (hour - 12.) + lon + eq / 4.).to_radians();
    let lat = lat.to_radians();
    DVec3::new(
        -ha.sin() * decl.cos(),
        lat.cos() * decl.sin() - lat.sin() * decl.cos() * ha.cos(),
        lat.sin() * decl.sin() + lat.cos() * decl.cos() * ha.cos(),
    )
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Weather {
    pub source: String,
    pub digest: String,
    pub hours: Vec<Hour>,
}
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Month {
    pub year: i32,
    pub month: u32,
    pub count: usize,
    pub temp: f64,
    pub humidity: f64,
    pub rain: f64,
    pub driving: f64,
    pub retained: f64,
    pub solar: f64,
    pub compass: [f64; 8],
}
impl Weather {
    pub fn example() -> Self {
        Self::from_csv(
            "Bolzano · 05.12.2020 · ERA5",
            include_bytes!("../fixtures/Bozen-24h.csv"),
        )
        .expect("weather sample")
    }
    pub fn from_csv(source: &str, bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 128 * 1024 * 1024, "CSV > 128 MiB");
        let mut csv = csv::ReaderBuilder::new()
            .trim(csv::Trim::All)
            .from_reader(bytes);
        let hdr = csv.headers()?.clone();
        let ci = hdr
            .iter()
            .position(|k| k == "time_utc")
            .context("time_utc")?;
        let mut hours = Vec::new();
        for (i, r) in csv.records().enumerate() {
            ensure!(i < 24 * 366 * 30, "CSV > 30 Jahre / anni");
            let record = r?;
            let t = record.get(ci).unwrap_or_default();
            ensure!(t.ends_with('Z') || t.ends_with("+00:00"), "UTC · {}", i + 2);
            let h: Hour = if t.len() == 17 || t.len() == 22 {
                let mut fixed = csv::StringRecord::new();
                for (j, f) in record.iter().enumerate() {
                    if ci == j && f.is_char_boundary(16) {
                        fixed.push_field(&format!("{}:00{}", &f[..16], &f[16..]))
                    } else {
                        fixed.push_field(f)
                    }
                }
                fixed.deserialize(Some(&hdr))?
            } else {
                record.deserialize(Some(&hdr))?
            };
            hours.push(h)
        }
        ensure!(!hours.is_empty(), "Leere CSV / CSV vuoto");
        let w = Self {
            source: source.into(),
            digest: hash(bytes),
            hours,
        };
        w.validate()?;
        Ok(w)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.hours.len() <= 24 * 366 * 30, "CSV > 30 Jahre / anni");
        for (i, h) in self.hours.iter().enumerate() {
            ensure!(
                (1..=9998).contains(&h.time.year())
                    && h.time.minute() == 0
                    && h.time.second() == 0
                    && h.time.nanosecond() == 0
                    && (i == 0 || h.time - self.hours[i - 1].time == Duration::hours(1)),
                "Zeitlücke / Intervallo mancante · {}",
                i + 2
            );
            ensure!(
                (-90.0..=70.0).contains(&h.t)
                    && (0.0..=100.0).contains(&h.rh)
                    && (0.0..=1000.0).contains(&h.rain)
                    && (0.0..=170.0).contains(&h.wind)
                    && (0.0..=360.0).contains(&h.direction),
                "Wetter / Meteo · {}",
                i + 2
            );
            let n = [h.ghi, h.dni, h.dhi].into_iter().flatten().count();
            ensure!(
                (n == 0 || n == 3)
                    && [
                        h.ghi,
                        h.dni,
                        h.dhi,
                        h.wdr_mm,
                        h.facade_shortwave_wm2,
                        h.facade_longwave_loss_wm2
                    ]
                    .into_iter()
                    .flatten()
                    .all(|v| v.is_finite() && (0.0..=100000.0).contains(&v)),
                "Strahlung / Radiazione · {}",
                i + 2
            );
        }
        Ok(())
    }
    pub fn csv(&self, start: usize, len: usize) -> Result<Vec<u8>> {
        let sub = self
            .hours
            .get(start..start.saturating_add(len))
            .context("Zeitraum / Periodo")?;
        ensure!(len > 0, "0 h");
        let mut w = csv::Writer::from_writer(Vec::new());
        for h in sub {
            w.serialize(h)?
        }
        Ok(w.into_inner()?)
    }
    pub fn aggregate(&self, m: &Moisture) -> Vec<Month> {
        let mut map = BTreeMap::<(i32, u32), Month>::new();
        for h in &self.hours {
            let t = h.middle();
            let key = (t.year(), t.month());
            let a = map.entry(key).or_default();
            a.year = key.0;
            a.month = key.1;
            a.count += 1;
            a.temp += h.t;
            a.humidity += h.rh;
            a.rain += h.rain;
            a.driving += h.rain_load(m.azimuth, m.exposure, m.deposition);
            a.retained = a.driving * m.retained;
            a.solar += h.ghi.unwrap_or_default() * 0.001;
            for (k, v) in a.compass.iter_mut().enumerate() {
                *v += h.rain_load(k as f64 * 45., m.exposure, m.deposition)
            }
        }
        map.into_values()
            .map(|mut v| {
                v.temp /= v.count as f64;
                v.humidity /= v.count as f64;
                v
            })
            .collect()
    }
}
