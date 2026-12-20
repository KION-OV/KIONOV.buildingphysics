//! Local, separate weather comparison for the synthetic district heating study.
//! Input: Hoehe.kionovbp, POWER hourly UTC JSON for 2022 and a new directory.
//! No external access, no changes to the site or references in the original.
use anyhow::{Context, Result, ensure};
use chrono::{Duration, TimeZone, Utc};
use kionov_buildingphysics::{
    klimahaus::static137::{GENERAL, Input, OBJECT},
    store,
    study::Study,
    weather::Weather,
};
use serde_json::Value;
use std::path::Path;

const CSV: &str = "Graun-NASA-POWER-2022-UTC-2008m_Hotel-1520m.csv";
const COLUMNS: [(&str, &str, &str); 8] = [
    ("T2M", "C", "temperature_c"),
    ("RH2M", "%", "rh_pct"),
    ("PRECTOTCORR", "mm/hour", "rain_mm"),
    ("WS10M", "m/s", "wind_ms"),
    ("WD10M", "Degrees", "wind_from_deg"),
    ("ALLSKY_SFC_SW_DWN", "W m-2", "ghi_wm2"),
    ("ALLSKY_SFC_SW_DNI", "W m-2", "dni_wm2"),
    ("ALLSKY_SFC_SW_DIFF", "W m-2", "dhi_wm2"),
];

fn series(json: &Value) -> Result<Vec<u8>> {
    let header = &json["header"];
    ensure!(
        header["time_standard"] == "UTC"
            && header["start"] == "20220101"
            && header["end"] == "20221231",
        "NASA POWER · UTC 2022"
    );
    let point = &json["geometry"];
    ensure!(point["type"] == "Point", "Punkt / Punto");
    for (i, expected) in [10.5422, 46.8078, 2008.4].into_iter().enumerate() {
        let v = point["coordinates"][i].as_f64().context("Graun / Curon")?;
        ensure!((v - expected).abs() <= 0.00051, "Graun / Curon");
    }
    let missing = header["fill_value"].as_f64().context("fill_value")?;
    let data = &json["properties"]["parameter"];
    for (name, unit, _) in COLUMNS {
        ensure!(json["parameters"][name]["units"] == unit, "{name} · {unit}");
        ensure!(
            data[name].as_object().is_some_and(|s| s.len() == 8760),
            "{name} · 8760 h"
        );
    }
    let mut csv = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_writer(Vec::new());
    csv.write_record(std::iter::once("time_utc").chain(COLUMNS.iter().map(|c| c.2)))?;
    let begin = Utc
        .with_ymd_and_hms(2022, 1, 1, 0, 0, 0)
        .single()
        .context("UTC")?;
    for i in 0..8760 {
        // POWER uses the beginning of each UTC hour. KIONOV stores its end.
        let start = begin + Duration::hours(i);
        let key = start.format("%Y%m%d%H").to_string();
        let end = start + Duration::hours(1);
        csv.write_field(end.format("%Y-%m-%dT%H:%M:%SZ").to_string())?;
        for (name, _, _) in COLUMNS {
            let item = &data[name][&key];
            ensure!(
                item.as_f64().is_some_and(|v| v.is_finite() && v != missing),
                "{name} · {key}"
            );
            csv.write_field(item.to_string())?;
        }
        csv.write_record(None::<&[u8]>)?;
    }
    Ok(csv.into_inner()?)
}

fn study(input: &Path, csv: &[u8]) -> Result<Study> {
    let mut s = Study::open(input)?;
    let p = &mut s.project;
    ensure!(
        p.sample
            && p.uid == "DEMO-HUELLE-6"
            && p.site.country == "IT"
            && p.site.city == "Bolzano"
            && p.cases.len() == 2
            && s.link.is_none(),
        "Beispiel Haus am Hof / Esempio Haus am Hof"
    );
    let weather = Weather::from_csv(CSV, csv)?;
    ensure!(
        weather.hours.len() == 8760 && weather.hours.iter().all(|h| h.ghi.is_some()),
        "8760 h"
    );
    for (c, v) in p.cases.iter_mut().zip(["A", "B"]) {
        let cfg = c.kh_static.as_mut().context("Netz / Rete")?;
        let key = |a: &str| format!("{OBJECT}!{a}");
        ensure!(
            c.name == v
                && cfg.example
                && cfg.reference.is_none()
                && cfg.district.is_some()
                && cfg.fields.get(&key("G18")) == Some(&Input::Number(0.))
                && cfg.fields.get(&format!("{GENERAL}!E13"))
                    == Some(&Input::Text(format!("KIONOV Hof Hoehe Solar {v}"))),
            "Netz / Rete · {v}"
        );
        if v == "A" {
            // Preserve all four implicit Bolzano defaults explicitly. A keeps
            // its original static comparison and has no hourly difference.
            for addr in ["E14", "E15"] {
                ensure!(
                    cfg.fields
                        .insert(format!("{GENERAL}!{addr}"), Input::Text("Bolzano".into()))
                        .is_none()
                );
            }
            for (addr, x) in [("I15", 2.), ("I17", 9.)] {
                ensure!(cfg.fields.insert(key(addr), Input::Number(x)).is_none());
            }
            cfg.notes.push_str(" A · Statik Bozen, Stundenwetter Graun. Kein örtlicher Vergleich. / A · Calcolo statico Bolzano, meteo orario Curon. Località diverse.");
        } else {
            ensure!(
                cfg.fields.get(&key("I17")) == Some(&Input::Number(25.))
                    && cfg.fields.get(&key("I15")) == Some(&Input::Number(2.))
                    && cfg.fields.get(&key("I6")) == Some(&Input::Number(6.))
                    && cfg.fields.get(&format!("{GENERAL}!E14"))
                        == Some(&Input::Text("Curon Venosta".into()))
            );
            cfg.notes = cfg
                .notes
                .replace(
                    "Die Stundenrechnung in Bozen ist hier kein Standortvergleich. ",
                    "",
                )
                .replace(" Simulazione oraria a Bolzano non confrontabile.", "");
            cfg.notes.push_str(" B · NASA POWER 2022 UTC. Raster 2.008,4 m, Hotel 1.520 m. Keine Höhenkorrektur oder Messung am Haus. / B · NASA POWER 2022 UTC. Griglia 2.008,4 m, albergo 1.520 m. Nessuna correzione di quota o misura in loco.");
        }
    }
    p.site.city = "Curon Venosta".into();
    p.site.region = "Provincia autonoma di Bolzano".into();
    p.site.use_case = "other".into();
    p.site.lat = 46.8078;
    p.site.lon = 10.5422;
    p.weather = weather;
    p.weather_site = p.weather_key();
    p.check_weather()?;
    s.selected = 1;
    s.records.clear();
    s.joint_runs.clear();
    s.validate()?;
    Ok(s)
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    ensure!(
        args.len() == 3,
        "Hoehe.kionovbp Graun-2022-UTC.json Ausgabeordner"
    );
    let input = Path::new(&args[0]);
    let path = Path::new(&args[1]);
    let dir = Path::new(&args[2]);
    ensure!(
        !dir.exists() && path.metadata()?.len() <= 8 * 1024 * 1024,
        "Neuer Ordner / Nuova cartella"
    );
    let bytes = std::fs::read(path)?;
    let raw: Value = serde_json::from_slice(&bytes)?;
    let csv = series(&raw)?;
    let s = study(input, &csv)?;
    std::fs::create_dir(dir)?;
    std::fs::write(dir.join(CSV), &csv)?;
    let meta = serde_json::json!({
        "source":"NASA POWER · 2022 · UTC",
        "header":raw["header"],"geometry":raw["geometry"],
        "raw_sha256":store::hash(&bytes),"csv_sha256":s.project.weather.digest,
        "reference_m":1520.0,"offset_m":0.0,"project_m":1520.0,"grid_m":2008.4,"height_correction":false,
        "station":"Curon Venosta","hourly_comparison":"B"
    });
    std::fs::write(
        dir.join("Wetterquelle.json"),
        serde_json::to_vec_pretty(&meta)?,
    )?;
    s.save(&dir.join("Graun-Eingaben.kionovbp"))?;
    println!("Graun / Curon · 8760 h · {}", s.project.weather.digest);
    Ok(())
}
