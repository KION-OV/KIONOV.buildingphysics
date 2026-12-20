use crate::project::{Boundary, Climate, WeatherMode};
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Datelike, Days, Duration, NaiveDate, Timelike, Utc};
use serde::Deserialize;
use std::{path::PathBuf, time::Duration as StdDuration};

#[path="solar.rs"]
pub mod solar;
#[path="rain_panel.rs"]
pub mod panel;
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Hour {
    #[serde(rename = "time_utc", deserialize_with = "timestamp")]
    pub end: DateTime<Utc>,
    #[serde(rename = "temperature_c")]
    pub t: f64,
    #[serde(rename = "rh_pct")]
    pub rh: f64,
    pub rain_mm: f64,
    pub wind_ms: f64,
    pub wind_from_deg: f64,
    pub ghi_wm2: Option<f64>,
    pub dni_wm2: Option<f64>,
    pub dhi_wm2: Option<f64>,
    pub wdr_mm: Option<f64>,
    pub facade_shortwave_wm2: Option<f64>,
    pub facade_longwave_loss_wm2: Option<f64>,
    pub sky_longwave_wm2: Option<f64>,
    pub ground_shortwave_wm2: Option<f64>,
}
fn timestamp<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<DateTime<Utc>, D::Error> {
    let t = String::deserialize(d)?;
    if !(t.ends_with('Z') || t.ends_with("+00:00")) {
        return Err(serde::de::Error::custom(
            "UTC-Zeitstempel benötigt Z oder +00:00",
        ));
    }
    let normalized = if t.len() == 17 || t.len() == 22 {
        format!("{}:00{}", &t[..16], &t[16..])
    } else {
        t
    };
    normalized.parse().map_err(serde::de::Error::custom)
}
impl Hour {
    fn verify(&self) -> bool {
        self.end.minute() == 0
            && self.end.second() == 0
            && self.end.nanosecond() == 0
            && (-90. ..=70.).contains(&self.t)
            && (0. ..=100.).contains(&self.rh)
            && (0. ..=1000.).contains(&self.rain_mm)
            && (0. ..=170.).contains(&self.wind_ms)
            && (0. ..=360.).contains(&self.wind_from_deg)
            && [
                self.ghi_wm2,
                self.dni_wm2,
                self.dhi_wm2,
                self.wdr_mm,
                self.facade_shortwave_wm2,
                self.sky_longwave_wm2,
                self.ground_shortwave_wm2,
            ]
            .iter()
            .flatten()
            .all(|v| v.is_finite() && *v >= 0.)
            && self.facade_longwave_loss_wm2.is_none_or(|x|x.is_finite() && x.abs()<=2000.)
            && (self.facade_longwave_loss_wm2.is_none() || self.sky_longwave_wm2.is_none())
            && [self.ghi_wm2, self.dni_wm2, self.dhi_wm2]
                .iter()
                .filter(|v| v.is_some())
                .count()
                % 3
                == 0
    }
}
#[derive(Clone)]
pub struct Weather {
    pub hours: Vec<Hour>,
    pub source: String,
    pub lat: f64,
    pub lon: f64,
}
impl Weather {
    pub fn from_csv(path: &str, lat: f64, lon: f64) -> Result<Self> {
        let path = PathBuf::from(path);
        let reader = csv::Reader::from_path(&path).context("Wetter-CSV öffnen")?;
        Self::parse(reader, path.display().to_string(), lat, lon)
    }
    fn parse(
        reader: csv::Reader<impl std::io::Read>,
        source: String,
        lat: f64,
        lon: f64,
    ) -> Result<Self> {
        let mut reader = reader;
        let mut hours = Vec::new();
        for row in reader.deserialize() {
            ensure!(hours.len() < 24 * 366 * 30, "CSV überschreitet 30 Jahre.");
            hours.push(row.context("Wetter-CSV lesen. Sekunden im ISO-Zeitstempel angeben.")?);
        }
        let weather = Self {
            hours,
            source,
            lat,
            lon,
        };
        weather.validate()?;
        Ok(weather)
    }
    fn validate(&self) -> Result<()> {
        ensure!(!self.hours.is_empty(), "Keine Wetterstunden.");
        for (i, hour) in self.hours.iter().enumerate() {
            ensure!(
                hour.verify() && (i == 0 || hour.end - self.hours[i - 1].end == Duration::hours(1)),
                "Wetterstunde {} ungültig oder Lücke vor dieser Stunde.",
                hour.end
            );
        }
        Ok(())
    }
    pub fn load(config: &Climate, progress: &dyn Fn(String, f32) -> Result<()>) -> Result<Self> {
        #[cfg(not(feature="desktop"))]
        let _ = progress;
        let Climate { lat, lon, .. } = *config;
        ensure!(
            (-90. ..=90.).contains(&lat) && (-180. ..=180.).contains(&lon),
            "Ungültige Koordinaten."
        );
        match config.mode {
            WeatherMode::Csv => match &config.csv_text {
                Some(text) => Self::parse(
                    csv::Reader::from_reader(text.as_bytes()),
                    config.csv.clone(),
                    lat,
                    lon,
                ),
                None => Self::from_csv(&config.csv, lat, lon),
            },
            #[cfg(feature="desktop")]
            WeatherMode::Era5 => archive(config, progress),
            #[cfg(not(feature="desktop"))]
            WeatherMode::Era5 => bail!("Im Konsolenbetrieb ohne Netzwerk ist die Wetter-CSV erforderlich."),
            WeatherMode::Constant => {
                ensure!(
                    (1..=24 * 365).contains(&config.hours),
                    "Konstantes Klima: 1 bis 8760 Stunden."
                );
                let start = NaiveDate::from_ymd_opt(2020, 1, 1)
                    .unwrap()
                    .and_hms_opt(0, 0, 0)
                    .unwrap()
                    .and_utc();
                let hours = (1..=config.hours)
                    .map(|h| Hour {
                        end: start + Duration::hours(h as i64),
                        t: config.constant_t,
                        rh: config.constant_rh,
                        rain_mm: 0.,
                        wind_ms: 0.,
                        wind_from_deg: 0.,
                        ghi_wm2: None,
                        dni_wm2: None,
                        dhi_wm2: None,
                        wdr_mm: None,
                        facade_shortwave_wm2: None,
                        facade_longwave_loss_wm2: None, sky_longwave_wm2:None, ground_shortwave_wm2:None,
                    })
                    .collect();
                let weather = Self {
                    hours,
                    source: "Konstantes Außenklima".into(),
                    lat,
                    lon,
                };
                weather.validate()?;
                Ok(weather)
            }
        }
    }
}

#[derive(Deserialize)]
struct Reply {
    hourly: Hourly,
}
#[derive(Deserialize)]
struct Hourly {
    time: Vec<String>,
    temperature_2m: Vec<f64>,
    relative_humidity_2m: Vec<f64>,
    rain: Vec<f64>,
    wind_speed_10m: Vec<f64>,
    wind_direction_10m: Vec<f64>,
    shortwave_radiation: Vec<f64>,
    direct_normal_irradiance: Vec<f64>,
    diffuse_radiation: Vec<f64>,
}
#[cfg(feature="desktop")]
fn archive(config: &Climate, progress: &dyn Fn(String, f32) -> Result<()>) -> Result<Weather> {
    let first =
        NaiveDate::parse_from_str(&config.first, "%Y-%m-%d").context("Startdatum JJJJ-MM-TT")?;
    let last =
        NaiveDate::parse_from_str(&config.last, "%Y-%m-%d").context("Enddatum JJJJ-MM-TT")?;
    let days = (last - first).num_days() + 1;
    ensure!(
        first.year() >= 1940 && (1..=30 * 366).contains(&days) && last.year() < 9999,
        "ERA5: Zeitraum ab 1940, maximal 30 Jahre."
    );
    let begin = first.and_hms_opt(0, 0, 0).unwrap().and_utc();
    let end = begin + Duration::days(days);
    let ends_on = last.checked_add_days(Days::new(1)).unwrap();
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let cache = local.join("Hygro3D").join("era5");
    std::fs::create_dir_all(&cache)?;
    let key = std::env::var("OPEN_METEO_API_KEY")
        .ok()
        .filter(|s| !s.is_empty());
    let host = if key.is_some() {
        "customer-archive-api.open-meteo.com"
    } else {
        "archive-api.open-meteo.com"
    };
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .build(),
        )
        .timeout_global(Some(StdDuration::from_secs(90)))
        .build()
        .into();
    let mut cursor = first;
    let mut hours = Vec::new();
    while cursor <= ends_on {
        let till = NaiveDate::from_ymd_opt(cursor.year(), 12, 31)
            .unwrap()
            .min(ends_on);
        progress(
            format!("ERA5 · {}", cursor.year()),
            ((cursor - first).num_days() as f32 / days as f32).min(1.),
        )?;
        let file = cache.join(format!(
            "{host}_{:.7}_{:.7}_{cursor}_{till}.json",
            config.lat, config.lon
        ));
        let response = if let Ok(bytes) = std::fs::read(&file) {
            bytes
        } else {
            let url = format!("https://{host}/v1/archive");
            let mut query=agent.get(&url)
                .query("latitude",&config.lat.to_string()).query("longitude",&config.lon.to_string())
                .query("start_date",&cursor.to_string()).query("end_date",&till.to_string())
                .query("timezone","GMT").query("wind_speed_unit","ms").query("models","era5")
                .query("hourly","temperature_2m,relative_humidity_2m,rain,wind_speed_10m,wind_direction_10m,shortwave_radiation,direct_normal_irradiance,diffuse_radiation");
            if let Some(key) = &key {
                query = query.query("apikey", key);
            }
            let mut response = query.call().map_err(|_| {
                anyhow::anyhow!(
                    "ERA5-Abruf {cursor} bis {till} fehlgeschlagen (Dienst, Zugang oder Netzwerk)."
                )
            })?;
            let bytes = response.body_mut().read_to_vec()?;
            serde_json::from_slice::<Reply>(&bytes)
                .context("ERA5 lieferte fehlende oder unerwartete Wetterwerte")?;
            std::fs::write(&file, &bytes)?;
            bytes
        };
        let Hourly {
            time,
            temperature_2m,
            relative_humidity_2m,
            rain,
            wind_speed_10m,
            wind_direction_10m,
            shortwave_radiation,
            direct_normal_irradiance,
            diffuse_radiation,
        } = serde_json::from_slice::<Reply>(&response)?.hourly;
        let size = time.len();
        if [
            &temperature_2m,
            &relative_humidity_2m,
            &rain,
            &wind_speed_10m,
            &wind_direction_10m,
            &shortwave_radiation,
            &direct_normal_irradiance,
            &diffuse_radiation,
        ]
        .iter()
        .any(|a| a.len() != size)
        {
            bail!("Unvollständige ERA5-Daten.");
        }
        for (i, value) in time.iter().enumerate() {
            let stamp = chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M")?.and_utc();
            if stamp > begin && stamp <= end {
                hours.push(Hour {
                    end: stamp,
                    t: temperature_2m[i],
                    rh: relative_humidity_2m[i],
                    rain_mm: rain[i],
                    wind_ms: wind_speed_10m[i],
                    wind_from_deg: wind_direction_10m[i],
                    ghi_wm2: Some(shortwave_radiation[i]),
                    dni_wm2: Some(direct_normal_irradiance[i]),
                    dhi_wm2: Some(diffuse_radiation[i]),
                    wdr_mm: None,
                    facade_shortwave_wm2: None,
                    facade_longwave_loss_wm2: None, sky_longwave_wm2:None, ground_shortwave_wm2:None,
                });
            }
        }
        cursor = till.checked_add_days(Days::new(1)).unwrap();
    }
    ensure!(
        hours.len() == 24 * days as usize,
        "ERA5-Zeitachse unvollständig."
    );
    let weather = Weather {
        hours,
        source: format!(
            "Copernicus ERA5 via Open-Meteo · {}, {} · {first} bis {last}",
            config.lat, config.lon
        ),
        lat: config.lat,
        lon: config.lon,
    };
    weather.validate()?;
    Ok(weather)
}

#[derive(Copy, Clone)]
pub struct Load {
    pub t: f64,
    pub rh: f64,
    pub incident: f64,
    pub available: f64,
    pub radiation: f64,
    pub absorbed_solar:f64,
    pub measured_lw: bool,
    pub wind_ms:f64,
}
/// Liquid equivalent in mm over the observation interval. No retention,
/// surface inventory or material limitation is included in this quantity.
pub(crate) fn facade_rain(b: &Boundary, wind: f64, from: f64, rain: f64, seconds:f64) -> f64 {
    if let Some(p)=b.rain_panel {return panel::amount(p,b,wind,from,rain,seconds);}
    let tilt=b.tilt.to_radians();
    let directional=(from.to_radians()-b.azimuth.to_radians()).cos().max(0.);
    // Odgaard (DTU, pp. 33–34), Eqs. 4, 6–8. The wind reference
    // height conversion, if known, belongs in exposure. The limits
    // bound the empirical terminal velocity fit for extreme intensities.
    let drf=if b.intensity_drf && rain>0. {
        let d=(1.105*(rain*3600./seconds).powf(0.232)).clamp(0.1,5.8);
        100./(-16.6033+d*(491.8441+d*(-88.8016+5.4888*d)))
    }else{0.2};
    let driving=drf*b.exposure*b.deposition*wind*rain*directional;
    let amount=driving*tilt.sin()+rain*tilt.cos().max(0.);
    if amount.abs()<1e-12 {0.}else{amount}
}

pub fn rain_check(path: &std::path::Path) -> Result<Vec<f64>> {
    #[derive(Deserialize)]
    struct Row {
        wind_ms:f64, wind_from_deg:f64, rain_mm:f64, azimuth:f64,
        exposure:f64, deposition:f64, tilt:f64, seconds:f64,
        #[serde(default)]
        intensity_drf:bool,
    }
    let mut reader=csv::Reader::from_path(path)?;
    let mut result=Vec::new();
    for (i,row) in reader.deserialize::<Row>().enumerate(){
        let r=row?;
        ensure!((0. ..=170.).contains(&r.wind_ms) && (0. ..=360.).contains(&r.wind_from_deg) &&
            (0. ..=1000.).contains(&r.rain_mm) && (0. ..=360.).contains(&r.azimuth) &&
            (0. ..=180.).contains(&r.tilt) && (0. ..=10.).contains(&r.exposure) &&
            (0. ..=10.).contains(&r.deposition) && (0.1..=86400.).contains(&r.seconds), "Unplausible Beregnung in Zeile {}",i+2);
        let mut b=Boundary::new(crate::project::Kind::Outdoor);
        b.azimuth=r.azimuth;b.tilt=r.tilt;b.exposure=r.exposure;b.deposition=r.deposition;
        b.intensity_drf=r.intensity_drf;
        result.push(facade_rain(&b,r.wind_ms,r.wind_from_deg,r.rain_mm,r.seconds));
    }
    ensure!(!result.is_empty(),"Regenreihe ist leer");
    Ok(result)
}
#[test]
fn rain_interval_direction() {
    let mut b=Boundary::new(crate::project::Kind::Outdoor);
    b.azimuth=270.;b.tilt=90.;b.exposure=1.;b.deposition=0.5;
    assert!((facade_rain(&b,5.,270.,2.,3600.)-1.).abs()<1e-12);
    assert_eq!(facade_rain(&b,5.,90.,2.,3600.),0.);
    b.intensity_drf=true;
    let hour=facade_rain(&b,5.,270.,2.,3600.);
    assert!((hour-60.*facade_rain(&b,5.,270.,2./60.,60.)).abs()<1e-12);
    assert!(hour>facade_rain(&b,5.,270.,2.,60.));
    assert_eq!(facade_rain(&b,5.,270.,0.,60.),0.);
    b.tilt=0.;
    assert_eq!(facade_rain(&b,50.,90.,2.,3600.),2.);
}
pub fn load(b: &Boundary, h: Option<Hour>, lat: f64, lon: f64) -> Load {
    let constant = Load {
        t: b.t,
        rh: b.rh / 100.,
        incident: 0.,
        available: 0.,
        radiation: 0.,absorbed_solar:0.,
        measured_lw: false,wind_ms:0.,
    };
    let Some(h) = h.filter(|_| b.weather || !b.profile_csv.is_empty()) else {
        return constant;
    };
    let tilt = b.tilt.to_radians();
    let rain = h.wdr_mm.unwrap_or_else(||facade_rain(b,h.wind_ms,h.wind_from_deg,h.rain_mm,3600.));
    let outside=b.kind==crate::project::Kind::Outdoor;
    let short=if outside {solar::plane(b,h,lat,lon)} else {0.};
    let rain = if !outside || rain.abs() < 1e-12 { 0. } else { rain };
    // Replace the visible fraction of the terrestrial radiative hemisphere
    // by the measured hemispherical long-wave irradiance of the sky.
    let sky=if outside {h.sky_longwave_wm2.map_or(0.,|lw|
        b.emissivity*(1.+tilt.cos())*0.5*(lw-5.670374419e-8*(h.t+b.radiant_offset+273.15).powi(4)))}else{0.};
    Load {
        t: h.t,
        rh: h.rh / 100.,
        incident: rain / 3600.,
        available: b.retained * rain / 3600.,
        measured_lw: outside && h.facade_longwave_loss_wm2.is_some(),
        wind_ms:if outside {h.wind_ms}else{0.},
        absorbed_solar:if outside {b.absorptivity*short}else{0.},
        radiation: if outside {b.absorptivity * short +sky- h.facade_longwave_loss_wm2.unwrap_or(0.)}else{0.},
    }
}
