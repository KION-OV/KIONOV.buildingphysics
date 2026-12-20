//! Independent capacity and balance checks for a fixed mesh. No artificial
//! storage extension and no carry-over of a failed nonlinear step.
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Utc};
use kionov_buildingphysics::engine::hygro::{Outcome, Solver};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

#[derive(Deserialize)]
struct Pressure {
    peak_liquid_pressure_pa: f64,
    max_pressurized_m3: f64,
    pressurized_m3_s: f64,
}
fn within(mass: f64, heat: f64, overshoot: f64, p: &Pressure) -> bool {
    mass.abs() <= 1e-5
        && heat.abs() <= 2.0
        && (0.0..=1e-6).contains(&overshoot)
        && [
            p.peak_liquid_pressure_pa,
            p.max_pressurized_m3,
            p.pressurized_m3_s,
        ]
        .iter()
        .all(|v| v.is_finite() && *v >= 0.)
        && (p.peak_liquid_pressure_pa > 0.) == (p.max_pressurized_m3 > 0.)
        && (p.max_pressurized_m3 > 0.) == (p.pressurized_m3_s > 0.)
}
fn evaluate(path: &Path, start: DateTime<Utc>, hours: usize, mixed: bool) -> Result<Value> {
    let bytes = fs::read(path)?;
    let out: Outcome = serde_json::from_slice(&bytes)?;
    out.verify()?;
    ensure!(
        out.frames[0].time == start
            && out.weather_hours == hours
            && out.project["mixed_pressure"].as_bool().unwrap_or(false) == mixed,
        "Falscher Zeitraum oder Druckmodus"
    );
    #[derive(Deserialize)]
    struct Meta {
        boundary_totals: Pressure,
    }
    let pressure = serde_json::from_slice::<Meta>(&bytes)?.boundary_totals;
    let mut peak = 0.;
    let mut sample_excess = 0_f64;
    let mut detail = Value::Null;
    let p = &out.project;
    let [nx, ny, _] = out.shape();
    for f in &out.frames {
        for (i, c) in f.fields.iter().enumerate() {
            let Some(c) = c else { continue };
            let id = p["cells"][i].as_u64().context("Index")? as usize;
            let wet = p["materials"][id]["retention"][0][1]
                .as_f64()
                .context("Speichergrenze fehlt")?;
            ensure!(wet > 0., "Speichergrenze");
            let ratio = c.water / wet;
            sample_excess = sample_excess.max(c.water - wet);
            if ratio > peak {
                let ijk = [i % nx, (i / nx) % ny, i / (nx * ny)];
                let ranges: Vec<_> = ijk
                    .iter()
                    .enumerate()
                    .map(|(d, &j)| json!([p["axes"][d][j], p["axes"][d][j + 1]]))
                    .collect();
                detail = json!({"time":f.time,"index":i,"extent_m":ranges,"material":id,"limit_kg_m3":wet,"water_kg_m3":c.water,"remaining_kg_m3":wet-c.water,"rh_pct":c.rh,"temperature_c":c.t});
                peak = ratio;
            }
        }
    }
    let ok = within(
        out.water_balance_kg,
        out.heat_balance_j,
        out.curve_overshoot_kg_m3,
        &pressure,
    ) && sample_excess <= 1e-6
        && (mixed || pressure.peak_liquid_pressure_pa == 0.);
    Ok(
        json!({"hours":hours,"steps":out.accepted_steps,"snapshots":out.frames.len(),"highest_sample_fraction":peak,"closest_sample":detail,"near_limit":peak>=0.99,"sample_excess_kg_m3":sample_excess,
 "mass_error_kg":out.water_balance_kg,"heat_error_j":out.heat_balance_j,"overshoot_kg_m3":out.curve_overshoot_kg_m3,
 "peak_pressure_pa":pressure.peak_liquid_pressure_pa,"max_pressure_volume_m3":pressure.max_pressurized_m3,"pressure_volume_seconds":pressure.pressurized_m3_s,"balance_and_bounds_ok":ok}),
    )
}

fn run(
    exe: &Path,
    dir: &Path,
    key: &str,
    p: &Value,
    start: DateTime<Utc>,
    n: usize,
) -> Result<Value> {
    let input = dir.join(format!("{key}.hygro.json"));
    let output = dir.join(format!("{key}.json"));
    fs::write(&input, serde_json::to_vec(p)?)?;
    let proc = Command::new(exe)
        .arg("--run")
        .arg(&input)
        .arg(output.as_os_str())
        .output()?;
    if !proc.status.success() {
        let msg = String::from_utf8_lossy(&proc.stderr);
        ensure!(
            msg.contains("Impliziter Zeitschritt konvergiert nicht")
                || (p["mixed_pressure"] == true && msg.contains("Flüssigwasserdruck setzt")),
            "Solver: {msg}"
        );
        return Ok(json!({"failed":msg.trim()}));
    }
    evaluate(&output, start, n, p["mixed_pressure"] == true)
}
fn failed_prefix(msg: &str, start: DateTime<Utc>, n: usize) -> Option<usize> {
    let raw = msg.split_once(" UTC:")?.0;
    let at = chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S")
        .ok()?
        .and_utc();
    let hours = (at - start).num_hours();
    (hours > 1 && hours <= n as i64).then(|| hours as usize - 1)
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    ensure!(args.len() == 2, "saettigung PROJEKT NEUER_ORDNER");
    let src = std::path::absolute(&args[0])?;
    let dest = std::path::absolute(&args[1])?;
    let mut p: Value = serde_json::from_slice(&fs::read(&src)?)?;
    ensure!(
        p["climate"]["mode"] == "Csv"
            && p["climate"]["csv_text"].is_null()
            && p["climate"]["window"].is_null()
            && p["physics"]["faces"] == true,
        "Gekoppelte Flächen und stündliche Wetter-CSV erforderlich"
    );
    let pressure_only = p["mixed_pressure"] == true;
    let base = src.parent().unwrap();
    let path = base.join(p["climate"]["csv"].as_str().context("Wetterdatei fehlt")?);
    let weather = fs::read_to_string(&path)?;
    let mut lines = weather.lines();
    ensure!(
        lines
            .next()
            .context("Leere CSV")?
            .trim_start_matches('\u{feff}')
            .starts_with("time_utc,"),
        "time_utc erforderlich"
    );
    let mut first = None;
    let mut n = 0_usize;
    for line in lines {
        let time = line
            .split_once(',')
            .context("CSV")?
            .0
            .parse::<DateTime<Utc>>()?;
        let start = first.get_or_insert(time - chrono::Duration::hours(1));
        n += 1;
        ensure!(
            time == *start + chrono::Duration::hours(n as i64),
            "Lücke im Klima"
        );
    }
    let start = first.context("Keine Stunden")?;
    p["climate"]["csv"] = json!(path);
    for b in p["boundaries"].as_array_mut().context("Randbedingungen")? {
        for field in ["profile_csv", "rain_distribution_csv"] {
            if let Some(v) = b[field].as_str().filter(|v| !v.is_empty()) {
                b[field] = json!(base.join(v));
            }
        }
    }
    let dt = p["step_minutes"].as_f64().context("Zeitschritt")?;
    ensure!(
        [60., 30., 15., 5.].contains(&dt),
        "Unterstützt werden 60, 30, 15 und 5 Minuten"
    );
    let solver = Solver::local();
    let exe = solver.checked()?;
    fs::create_dir(&dest)?;
    p["probes"] = json!([]);
    p["flux_probes"] = json!([]);
    p["output_hours"] = json!(1);
    let mut report =
        json!({"solver_sha256":solver.digest,"hours":n,"start":start,"runs":{},"accepted":null});
    let mut prefix = None;
    let pressure_eligible =
        p["pore_ice"] != true && p["circulation"] != true && p["storage_trace"] != true;
    ensure!(
        !pressure_only || pressure_eligible,
        "Nicht unterstützte Kombination im Druckmodus"
    );
    for minutes in [60, 30, 15, 5].into_iter().filter(|&v| v as f64 <= dt) {
        for mixed in [false, true] {
            if pressure_only && !mixed {
                continue;
            }
            if mixed && !pressure_eligible {
                continue;
            }
            let key = format!("{}-{minutes}", if mixed { "pressure" } else { "standard" });
            p["mixed_pressure"] = json!(mixed);
            p["step_minutes"] = json!(minutes);
            let r = run(&exe, &dest, &key, &p, start, n)?;
            if prefix.is_none()
                && mixed == pressure_only
                && let Some(s) = r["failed"].as_str()
                && let Some(h) = failed_prefix(s, start, n)
            {
                let mut q = p.clone();
                let sub = dest.join("prefix.csv");
                fs::write(
                    &sub,
                    weather.lines().take(h + 1).collect::<Vec<_>>().join("\n") + "\n",
                )?;
                q["climate"]["csv"] = json!(sub);
                prefix = Some(run(&exe, &dest, "prefix", &q, start, h)?);
                report["diagnostic_prefix"] = json!(prefix);
            }
            let good = r["balance_and_bounds_ok"] == true;
            report["runs"][&key] = r;
            if good {
                report["accepted"] = json!(key);
            }
            fs::write(
                dest.join("status.json"),
                serde_json::to_vec_pretty(&report)?,
            )?;
            if good {
                println!("{key} · Bilanz und Speichergrenzen eingehalten");
                return Ok(());
            }
        }
    }
    anyhow::bail!(
        "Keine numerisch belastbare Lösung. Kennlinien und Randwerte prüfen, siehe status.json"
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saturated_column_matches_linear_pressure() -> Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "bp-pressure-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        fs::create_dir(&dir)?;
        let csv = dir.join("climate.csv");
        fs::write(
            &csv,
            "time_utc,temperature_c,rh_pct,rain_mm,wind_ms,wind_from_deg\n2020-01-01T01:00:00Z,20,50,0,0,0\n2020-01-01T02:00:00Z,20,50,0,0,0\n",
        )?;
        let mut b = vec![
            json!({"kind":"Sealed","t":20,"rh":100,"h":8,"beta":2.5e-8,"azimuth":0,"tilt":90,"exposure":1,"deposition":0.5,"retained":0,"absorptivity":0,"weather":false});
            6
        ];
        b[0]["kind"] = json!("Fixed");
        b[1]["kind"] = json!("Fixed");
        b[0]["head_mm"] = json!(20);
        let p = json!({"name":"Saturated column","version":2,"is_3d":false,
          "axes":[[0,0.005,0.01,0.015,0.02],[0,1],[0,1]],"cells":[0,0,0,0],"boundaries":b,
          "materials":[{"name":"synthetic","source":"analytic test","density":500,"heat_capacity":1000,
             "lambda_dry":0.2,"lambda_slope":0,"mu":1,"retention":[[0,160],[3,120],[12,0]],
             "liquid":[[0,-7],[160,-7]],"vapor":[[0,-50],[1000,-50]]}],
          "mixed_pressure":true,"physics":{"thermal":false,"faces":true,"kelvin":true},
          "initial_t":20,"initial_rh":100,"step_minutes":60,"layers":[],"overrides":{},"gravity":false,
          "output_hours":1,"provenance":[],"climate":{"mode":"Csv","csv":csv,"lat":45,"lon":12,
           "first":"2020-01-01","last":"2020-01-01","hours":2,"constant_t":20,"constant_rh":50}});
        let worker = Solver::local().checked()?;
        let a = run(
            &worker,
            &dir,
            "column",
            &p,
            "2020-01-01T00:00:00Z".parse()?,
            2,
        )?;
        assert_eq!(a["balance_and_bounds_ok"], true);
        // Linear head loss from 20 to 0 mm. The first cell is centred at L/8.
        assert!((a["peak_pressure_pa"].as_f64().unwrap() - 9.81 * 20. * 0.875).abs() < 1e-6);
        assert_eq!(a["overshoot_kg_m3"], 0.);
        for f in ["climate.csv", "column.hygro.json", "column.json"] {
            fs::remove_file(dir.join(f))?;
        }
        fs::remove_dir(dir)?;
        Ok(())
    }
    #[test]
    fn failed_hour_is_excluded() {
        let start = "2002-02-05T00:00:00Z".parse().unwrap();
        assert_eq!(
            failed_prefix("2002-02-05 03:00:00 UTC: Fehler", start, 168),
            Some(2)
        );
        assert_eq!(
            failed_prefix("2002-02-05 01:00:00 UTC: Fehler", start, 168),
            None
        );
        assert_eq!(
            failed_prefix("2002-02-05 04:00:00 UTC: Fehler", start, 3),
            None
        );
    }
    #[test]
    fn capacity_pressure_and_balance_are_independent() {
        let mut p = Pressure {
            peak_liquid_pressure_pa: 171.675,
            max_pressurized_m3: 0.02,
            pressurized_m3_s: 72.,
        };
        assert!(within(0., 0., 0., &p));
        assert!(!within(0., 0., 0.001, &p));
        assert!(!within(0.01, 0., 0., &p));
        assert!(!within(0., 3., 0., &p));
        p.peak_liquid_pressure_pa = 0.;
        assert!(!within(0., 0., 0., &p));
    }
}
