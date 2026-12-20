//! Automatic spatial and temporal refinement for a planar outer layer.
use crate::engine::hygro::Solver;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, io::BufReader, process::Command};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Study {
    project: String,
    hours: usize,
    thickness_mm: f64,
    field_mm: [f64; 2],
    grid: Vec<usize>,
    minutes: Vec<usize>,
    time_grid: usize,
    water_pp: f64,
    rh_pp: f64,
    temp_k: f64,
    duration_h: usize,
}
impl Study {
    fn check(&self) -> Result<()> {
        ensure!(
            (1..=1_000_000).contains(&self.hours)
                && self.thickness_mm > 0.
                && self.field_mm[0] < self.field_mm[1],
            "Zeitraum oder Geometrie ungültig"
        );
        ensure!(
            self.grid.len() >= 3
                && self.grid.contains(&self.time_grid)
                && self
                    .grid
                    .iter()
                    .all(|n| (4..=512).contains(n) && n % 4 == 0)
                && self.grid.windows(2).all(|a| a[0] < a[1]),
            "Gitterfolge prüfen"
        );
        ensure!(
            self.minutes.len() >= 3
                && self.minutes.iter().all(|m| *m > 0 && 60 % m == 0)
                && self.minutes.windows(2).all(|a| a[0] > a[1]),
            "Zeitfolge prüfen"
        );
        ensure!(
            self.water_pp > 0.
                && self.rh_pp > 0.
                && self.temp_k > 0.
                && self.duration_h <= self.hours,
            "Toleranz prüfen"
        );
        Ok(())
    }
    fn mesh(&self, mut p: Value, n: usize, dt: usize) -> Result<(Value, f64)> {
        let x: Vec<f64> = serde_json::from_value(p["axes"][0].clone())?;
        let y: Vec<f64> = serde_json::from_value(p["axes"][1].clone())?;
        let z: Vec<f64> = serde_json::from_value(p["axes"][2].clone())?;
        let c: Vec<usize> = serde_json::from_value(p["cells"].clone())?;
        ensure!(
            p["is_3d"] == false
                && [&x, &y, &z]
                    .iter()
                    .all(|v| v.len() > 1 && v[0] == 0. && v.windows(2).all(|a| a[1] > a[0]))
                && z.len() == 2
                && c.len() == (x.len() - 1) * (y.len() - 1),
            "Nur kartesische 2D-Modelle ab Ursprung"
        );
        for k in [
            "overrides",
            "layers",
            "air_ports",
            "starts",
            "initial_regions",
            "sources",
            "zones",
            "time_control",
            "moving_front",
        ] {
            ensure!(
                p[k].is_null() || p[k] == json!([]) || p[k] == json!({}),
                "Nicht unterstützte Zuordnung {k}"
            );
        }
        let [a, b] = self.field_mm.map(|v| v / 1000.);
        let d = self.thickness_mm / 1000.;
        let k = x
            .iter()
            .position(|v| (*v - d).abs() < 1e-10)
            .context("Schichtgrenze fehlt")?;
        ensure!(
            k > 0 && k < x.len() - 1 && a >= 0. && b <= *y.last().unwrap(),
            "Messbereich ungültig"
        );
        let d = x[k];
        if let Some(regions) = p["regions"].as_array() {
            for region in regions {
                for side in ["lo", "hi"] {
                    let edge = region[side][0]
                        .as_f64()
                        .context("Startfeld unvollständig")?;
                    if edge > 0. && edge < d {
                        let u = edge * n as f64 / d;
                        ensure!(
                            (u - u.round()).abs() < 1e-8,
                            "Startfeld schneidet neue Zelle"
                        );
                    }
                }
            }
        }
        let m = c[0];
        let mut cells = Vec::new();
        for (j, row) in c.chunks_exact(x.len() - 1).enumerate() {
            ensure!(
                row[..k].iter().all(|v| *v == m) && row[k] != m,
                "Außenschicht nicht durchgehend"
            );
            if y[j] < b && y[j + 1] > a {
                ensure!(
                    row[k] < p["materials"].as_array().context("Materialien")?.len(),
                    "Leerstelle im Messfeld"
                );
            }
            cells.extend(std::iter::repeat_n(m, n));
            cells.extend_from_slice(&row[k..]);
        }
        let rho = p["materials"][m]["density"]
            .as_f64()
            .context("Dichte fehlt")?;
        ensure!(rho > 0., "Dichte");
        let mut edges: Vec<_> = (0..n).map(|i| d * i as f64 / n as f64).collect();
        edges.extend_from_slice(&x[k..]);
        p["axes"][0] = json!(edges);
        p["cells"] = json!(cells);
        p["step_minutes"] = json!(dt);
        let mut probes = vec![];
        for (name, w) in [
            ("edge", d / n as f64),
            ("quarter", d / 4.),
            ("half", d / 2.),
            ("layer", d),
        ] {
            probes.push(json!({"name":name,"xyz":[d-w/2.,(a+b)/2.,z[1]/2.],"size":[w,b-a,z[1]],"material":m}));
        }
        p["probes"] = json!(probes);
        p["flux_probes"] = json!([{"name":"interface","axis":0,"lo":[d,a,0.],"hi":[d,b,z[1]]}]);
        Ok((p, rho))
    }
}
#[derive(Deserialize)]
struct Reading {
    end: chrono::DateTime<chrono::Utc>,
    values: Vec<[f64; 3]>,
    face_states: Vec<Option<[f64; 2]>>,
}
#[derive(Deserialize)]
struct Output {
    #[serde(default)]
    iterations: Value,
    hours: usize,
    cells: usize,
    steps: usize,
    readings: Vec<Reading>,
    mass_error_kg: f64,
    heat_error_j: f64,
}
#[derive(Clone, Serialize, Debug)]
struct Stats {
    #[serde(skip_serializing_if = "Option::is_none")]
    control: Option<super::dynamic::Control>,
    capacity_fraction: f64,
    near_limit: bool,
    balance_and_gauges_ok: bool,
    nominal_steps: bool,
    cells: usize,
    steps: usize,
    mass_error_kg: f64,
    heat_error_j: f64,
    water_max_pct: [f64; 4],
    water_end_pct: [f64; 4],
    peak_utc: [String; 4],
    face_max_rh: f64,
    face_min_c: f64,
    face_peak_c: f64,
    face_peak_utc: String,
    above_80_h: usize,
    above_95_h: usize,
    #[serde(skip)]
    series: Vec<[f64; 6]>,
    start: chrono::DateTime<chrono::Utc>,
}
impl Output {
    fn stats(self, s: &Study, cells: usize, rho: f64, dt: usize) -> Result<Stats> {
        ensure!(
            self.hours == s.hours
                && self.cells == cells
                && self.readings.len() == s.hours + 1
                && self.steps >= s.hours * (60 / dt),
            "Unvollständige Rechnung oder falsches Gitter"
        );
        let start = self.readings[0].end;
        let mut r = Stats {
            control: None,
            capacity_fraction: 0.,
            near_limit: false,
            balance_and_gauges_ok: self.mass_error_kg.abs() <= 1e-5
                && self.heat_error_j.abs() <= 2.,
            nominal_steps: self.steps == s.hours * (60 / dt),
            cells,
            steps: self.steps,
            mass_error_kg: self.mass_error_kg,
            heat_error_j: self.heat_error_j,
            water_max_pct: [-1.; 4],
            water_end_pct: [0.; 4],
            peak_utc: Default::default(),
            face_max_rh: -1.,
            face_min_c: f64::MAX,
            face_peak_c: 0.,
            face_peak_utc: String::new(),
            above_80_h: 0,
            above_95_h: 0,
            series: vec![],
            start,
        };
        for (i, h) in self.readings.into_iter().enumerate().skip(1) {
            ensure!(
                h.end == start + chrono::Duration::hours(i as i64) && h.values.len() == 4,
                "Messreihe unvollständig"
            );
            let [t, rh] = h
                .face_states
                .first()
                .copied()
                .flatten()
                .context("Grenzfläche fehlt")?;
            ensure!(rh >= 0., "Ungültige Grenzfeuchte");
            if rh > r.face_max_rh {
                r.face_max_rh = rh;
                r.face_peak_c = t;
                r.face_peak_utc = h.end.to_rfc3339();
            }
            r.face_min_c = r.face_min_c.min(t);
            r.above_80_h += usize::from(rh > 80.);
            r.above_95_h += usize::from(rh > 95.);
            let mut v = [0., 0., 0., 0., rh, t];
            for (j, m) in h.values.iter().enumerate() {
                let w = m[2] * 100. / rho;
                ensure!(w >= 0. && w.is_finite(), "Wassergehalt");
                v[j] = w;
                r.water_end_pct[j] = w;
                if w > r.water_max_pct[j] {
                    r.water_max_pct[j] = w;
                    r.peak_utc[j] = h.end.to_rfc3339();
                }
            }
            r.series.push(v);
        }
        Ok(r)
    }
}
impl Stats {
    fn check_capacity(&mut self, p: &Value, rho: f64) -> Result<()> {
        let material = p["cells"][0].as_u64().context("Plattenmaterial fehlt")? as usize;
        let wet = p["materials"][material]["retention"][0][1]
            .as_f64()
            .context("Speichergrenze fehlt")?;
        ensure!(wet > 0., "Speichergrenze ungültig");
        let peak = self.water_max_pct.iter().copied().fold(0., f64::max) * rho / 100.;
        self.capacity_fraction = peak / wet;
        self.near_limit = self.capacity_fraction >= 0.99;
        self.balance_and_gauges_ok &= peak <= wet + 1e-6;
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Delta {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    adaptive_checked: bool,
    balance_and_gauges_ok: bool,
    fixed_water_stable: bool,
    nominal_steps: bool,
    max_abs: [f64; 6],
    duration_delta_h: [usize; 2],
    stable: bool,
}
fn compare(s: &Study, a: &Stats, b: &Stats) -> Result<Delta> {
    ensure!(
        a.start == b.start && a.series.len() == b.series.len() && !a.series.is_empty(),
        "Zeitachsen ungleich"
    );
    let mut max_abs = [0_f64; 6];
    for (u, v) in a.series.iter().zip(&b.series) {
        for j in 0..6 {
            max_abs[j] = max_abs[j].max((u[j] - v[j]).abs());
        }
    }
    let duration_delta_h = [
        a.above_80_h.abs_diff(b.above_80_h),
        a.above_95_h.abs_diff(b.above_95_h),
    ];
    let nominal_steps = a.nominal_steps && b.nominal_steps;
    let adaptive_checked =
        a.control.is_some() && b.control.is_some() && (a.cells != b.cells || b.steps > a.steps);
    let fixed_water_stable = max_abs[1..4].iter().all(|d| *d <= s.water_pp);
    let balance_and_gauges_ok = a.balance_and_gauges_ok && b.balance_and_gauges_ok;
    let stable = balance_and_gauges_ok
        && (nominal_steps || adaptive_checked)
        && fixed_water_stable
        && max_abs[0] <= s.water_pp
        && max_abs[4] <= s.rh_pp
        && max_abs[5] <= s.temp_k
        && duration_delta_h.iter().all(|d| *d <= s.duration_h);
    Ok(Delta {
        adaptive_checked,
        balance_and_gauges_ok,
        fixed_water_stable,
        nominal_steps,
        max_abs,
        duration_delta_h,
        stable,
    })
}
fn accepted(d: &[Delta]) -> bool {
    d.len() >= 2 && d.iter().rev().take(2).all(|a| a.stable)
}
pub fn cli() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    ensure!(args.len() == 2, "konvergenz STUDIE.json NEUER_ORDNER");
    let file = std::path::absolute(&args[0])?;
    let config = fs::read(&file)?;
    let s: Study = serde_json::from_slice(&config)?;
    s.check()?;
    let source = file.parent().unwrap().join(&s.project);
    let mut base: Value = serde_json::from_slice(&fs::read(&source)?)?;
    for ptr in [
        "/climate/csv",
        "/boundaries/0/profile_csv",
        "/boundaries/1/profile_csv",
        "/boundaries/2/profile_csv",
        "/boundaries/3/profile_csv",
        "/boundaries/4/profile_csv",
        "/boundaries/5/profile_csv",
    ] {
        if let Some(Value::String(v)) = base.pointer_mut(ptr) {
            if !v.is_empty() {
                let path = source.parent().unwrap().join(&*v);
                ensure!(path.is_file(), "Klimadatei fehlt {}", path.display());
                *v = path.to_str().context("Pfad")?.into();
            }
        }
    }
    let solver = Solver::local();
    let exe = solver.checked()?;
    let dir = std::path::absolute(&args[1])?;
    fs::create_dir(&dir)?;
    fs::write(dir.join("study.json"), config)?;
    let mut results = std::collections::BTreeMap::new();
    let mut failures = std::collections::BTreeMap::new();
    let mut report = json!({"solver_sha256":solver.digest,"stable":false});
    for (label, levels) in [
        (
            "grid",
            s.grid
                .iter()
                .map(|n| (*n, s.minutes[0]))
                .collect::<Vec<_>>(),
        ),
        (
            "time",
            s.minutes.iter().map(|dt| (s.time_grid, *dt)).collect(),
        ),
    ] {
        let mut last = None;
        let mut pairs = Vec::new();
        let mut compared = Vec::new();
        let mut order = Vec::new();
        for (n, dt) in levels {
            let key = format!("n{n}-m{dt}");
            if failures.contains_key(&key) {
                last = None;
                continue;
            }
            if !results.contains_key(&key) {
                eprintln!("{key}");
                let (p, rho) = s.mesh(base.clone(), n, dt)?;
                let input = dir.join(format!("{key}.hygro.json"));
                let output = dir.join(format!("{key}.json"));
                fs::write(&input, serde_json::to_vec(&p)?)?;
                let status = Command::new(&exe)
                    .arg("--detail-run")
                    .arg(&input)
                    .arg(s.hours.to_string())
                    .arg(&output)
                    .status()?;
                if !status.success() {
                    eprintln!("{key} abgebrochen, keine Konvergenzaussage für {label}");
                    failures.insert(key, status.to_string());
                    last = None;
                    continue;
                }
                let data: Output =
                    serde_json::from_reader(BufReader::new(fs::File::open(output)?))?;
                let mut r = data.stats(&s, p["cells"].as_array().unwrap().len(), rho, dt)?;
                r.check_capacity(&p, rho)?;
                results.insert(key.clone(), r);
            }
            if let Some(prev) = last {
                pairs.push(compare(&s, &results[&prev], &results[&key])?);
                compared.push([prev, key.clone()]);
            }
            last = Some(key.clone());
            order.push(key);
        }
        let complete = order.len()
            == if label == "grid" {
                s.grid.len()
            } else {
                s.minutes.len()
            };
        let fixed_water_stable = complete
            && pairs.len() >= 2
            && pairs
                .iter()
                .rev()
                .take(2)
                .all(|d| d.fixed_water_stable && d.nominal_steps && d.balance_and_gauges_ok);
        report[label] = json!({"complete":complete,"order":order,"stable":complete&&accepted(&pairs),"fixed_water_stable":fixed_water_stable,"compared":compared,"pairs":pairs});
    }
    report["stable"] = json!(report["grid"]["stable"] == true && report["time"]["stable"] == true);
    report["runs"] = serde_json::to_value(results)?;
    report["failures"] = json!(failures);
    fs::write(dir.join("report.json"), serde_json::to_vec_pretty(&report)?)?;
    println!(
        "Gitter {} | Zeitschritt {} | stabil {}",
        report["grid"]["stable"], report["time"]["stable"], report["stable"]
    );
    ensure!(failures.is_empty(), "Unvollständige Studie, siehe failures");
    if report["stable"] != true {
        std::process::exit(2);
    }
    Ok(())
}

// The editor and CLI share mesh generation, field gauges, balance checks and
// hourly pair comparisons. Only the decision data travels with a project.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Refinement {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bilateral: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sdirk2: bool,
    pub hours: usize,
    pub start: chrono::DateTime<chrono::Utc>,
    pub field_mm: [f64; 2],
    pub grid: Vec<Delta>,
    pub time: Vec<Delta>,
    pub near_limit: bool,
    pub edge_peaks: Vec<f64>,
    pub layer_peaks: Vec<f64>,
}
impl Refinement {
    pub fn summary(&self, l: crate::model::Lang) -> String {
        let state = |p: &[Delta]| {
            if accepted(p) {
                l.t("stabil", "stabile")
            } else {
                l.t("offen", "da verificare")
            }
        };
        format!(
            "{} · {} h · {} {} · {} {}",
            self.start.date_naive(),
            self.hours,
            l.t("Gitter", "Griglia"),
            state(&self.grid),
            l.t("Zeitschritt", "Passo temporale"),
            state(&self.time)
        )
    }
    pub fn details(&self, l: crate::model::Lang) -> String {
        let state = |test: fn(&Delta) -> bool| {
            if [&self.grid, &self.time].iter().all(|pairs| {
                pairs.len() >= 2
                    && pairs.iter().rev().take(2).all(|p| {
                        (p.nominal_steps || p.adaptive_checked)
                            && p.balance_and_gauges_ok
                            && test(p)
                    })
            }) {
                l.t("stabil", "stabile")
            } else {
                l.t("offen", "da verificare")
            }
        };
        format!(
            "{} {} · {} {} · {} {}{}",
            l.t("Feste Messbreiten", "Spessori fissi"),
            state(|p| p.fixed_water_stable),
            l.t("Randzelle", "Cella di bordo"),
            state(|p| p.max_abs[0] <= WATER),
            l.t("Grenzfläche", "Interfaccia"),
            state(|p| p.max_abs[4] <= RH
                && p.max_abs[5] <= TEMP
                && p.duration_delta_h.iter().all(|d| *d <= HOURS)),
            if self.near_limit {
                l.t(" · Speichergrenze nahe", " · Vicino alla saturazione")
            } else {
                ""
            }
        )
    }
    pub fn stable(&self) -> bool {
        accepted(&self.grid) && accepted(&self.time) && !self.near_limit
    }
}
const WATER: f64 = 0.5;
const RH: f64 = 1.;
const TEMP: f64 = 0.2;
const HOURS: usize = 24;
impl Delta {
    pub fn deviations(&self) -> [f64; 4] {
        [
            self.max_abs[1..4].iter().copied().fold(0., f64::max),
            self.max_abs[0],
            self.max_abs[4],
            self.max_abs[5],
        ]
    }
    pub fn duration(&self) -> usize {
        self.duration_delta_h[0].max(self.duration_delta_h[1])
    }
}
pub(crate) fn refine(
    base: Value,
    hours: usize,
    bilateral: bool,
    adaptive: bool,
    cancel: &std::sync::atomic::AtomicBool,
    exe: &std::path::Path,
) -> Result<Refinement> {
    let probe = &base["flux_probes"][0];
    let mm = |v: &Value| {
        v.as_f64().map(|n|1000.*n).context("Durchgehende Außenschicht und Folgeschicht nötig / Servono uno strato esterno continuo e uno adiacente")
    };
    let sdirk2 = base["sdirk2"] == true;
    let [coarse, medium, fine] = if sdirk2 { [30, 15, 5] } else { [60, 30, 15] };
    let s = Study {
        project: String::new(),
        hours,
        thickness_mm: mm(&probe["hi"][0])?,
        field_mm: [mm(&probe["lo"][1])?, mm(&probe["hi"][1])?],
        grid: vec![4, 8, 16, 32],
        minutes: vec![coarse, medium, fine],
        time_grid: 8,
        water_pp: WATER,
        rh_pp: RH,
        temp_k: TEMP,
        duration_h: HOURS.min(hours),
    };
    s.check()?;
    let mut grid = vec![];
    let mut time = vec![];
    let mut near_limit = false;
    let mut edge_peaks = vec![];
    let mut layer_peaks = vec![];
    let mut previous: Option<Stats> = None;
    let mut anchor = None;
    let mut start = None;
    for (n, dt) in [
        (4, coarse),
        (8, coarse),
        (16, coarse),
        (32, coarse),
        (8, medium),
        (8, fine),
    ] {
        let (mut p, rho) = s.mesh(base.clone(), if bilateral { 4 } else { n }, dt)?;
        if bilateral {
            // Use the identical baseline as the primary run, including thin
            // layers with two cells. Only inherit the comparison gauges.
            p["axes"] = base["axes"].clone();
            p["cells"] = base["cells"].clone();
            super::dynamic::grade_model(&mut p, (n / 4).ilog2() as u8)?;
            let d = p["flux_probes"][0]["hi"][0].as_f64().context("x")?;
            let x = p["axes"][0].as_array().context("x")?;
            let prev = x
                .iter()
                .filter_map(Value::as_f64)
                .take_while(|a| *a < d - 1e-12)
                .last()
                .context("dx")?;
            p["probes"][0]["size"][0] = json!(d - prev);
            p["probes"][0]["xyz"][0] = json!((d + prev) / 2.);
        }
        if adaptive {
            super::dynamic::adaptive(&mut p, dt);
        }
        let output = super::dynamic::execute(&p, hours, cancel, exe)?;
        let data: Output = serde_json::from_slice(&fs::read(&output)?)?;
        fs::remove_file(output)?;
        let control = if adaptive {
            Some(super::dynamic::Control::check(
                &data.iterations,
                data.steps,
                hours,
                dt,
            )?)
        } else {
            None
        };
        let mut stats = data.stats(&s, p["cells"].as_array().unwrap().len(), rho, dt)?;
        stats.control = control;
        stats.check_capacity(&p, rho)?;
        ensure!(
            stats.start.date_naive().to_string()
                == base["climate"]["first"].as_str().context("UTC")?,
            "UTC"
        );
        near_limit |= stats.near_limit;
        start.get_or_insert(stats.start);
        if dt == coarse {
            if let Some(last) = &previous {
                grid.push(compare(&s, last, &stats)?);
            }
            edge_peaks.push(stats.water_max_pct[0]);
            layer_peaks.push(stats.water_max_pct[3]);
            if n == 8 {
                anchor = Some(stats.clone())
            }
        } else {
            if dt == medium {
                previous = anchor.take();
            }
            time.push(compare(
                &s,
                previous.as_ref().context("Zeittest / Prova temporale")?,
                &stats,
            )?);
        }
        previous = Some(stats);
    }
    Ok(Refinement {
        sdirk2,
        bilateral,
        hours,
        start: start.context("UTC")?,
        field_mm: s.field_mm,
        grid,
        time,
        near_limit,
        edge_peaks,
        layer_peaks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn study() -> Study {
        Study {
            project: String::new(),
            hours: 1,
            thickness_mm: 20.,
            field_mm: [0., 100.],
            grid: vec![4, 8, 16],
            minutes: vec![60, 30, 15],
            time_grid: 8,
            water_pp: 0.5,
            rh_pp: 1.,
            temp_k: 0.2,
            duration_h: 0,
        }
    }
    fn base() -> Value {
        json!({"is_3d":false,"axes":[[0,0.01,0.02,0.1],[0,0.05,0.1],[0,1]],"cells":[0,0,1,0,0,2],"materials":[{"density":500}, {}, {}],"contacts":[{"pair":[1,2]}]})
    }
    #[test]
    fn refinement_keeps_field_and_neighbours() {
        let (p, rho) = study().mesh(base(), 8, 15).unwrap();
        assert_eq!(rho, 500.);
        assert_eq!(p["cells"][8], 1);
        assert_eq!(p["cells"][17], 2);
        assert_eq!(p["axes"][0][8], 0.02);
        assert_eq!(p["contacts"], base()["contacts"]);
        assert_eq!(p["probes"][1]["size"][0], 0.005);
        assert_eq!(p["flux_probes"][0]["lo"][0], 0.02);
    }
    #[test]
    fn refuses_aliases() {
        let mut s = study();
        s.grid[1] = 4;
        assert!(s.check().is_err());
        let mut p = base();
        p["overrides"] = json!({"3":{}});
        assert!(study().mesh(p, 8, 30).is_err());
        let mut p = base();
        p["regions"] = json!([{"lo":[0.001,0,0],"hi":[0.02,0.05,1]}]);
        assert!(study().mesh(p, 8, 30).is_err());
    }
    fn sample(w: f64, rh: f64) -> Output {
        let a = chrono::DateTime::UNIX_EPOCH;
        Output {
            hours: 1,
            cells: 10,
            steps: 1,
            iterations: Value::Null,
            mass_error_kg: 0.,
            heat_error_j: 0.,
            readings: (0..2)
                .map(|i| Reading {
                    end: a + chrono::Duration::hours(i),
                    values: vec![[20., 70., w]; 4],
                    face_states: vec![Some([18., rh])],
                })
                .collect(),
        }
    }
    #[test]
    fn checks_thresholds_and_two_successive_pairs() {
        let s = study();
        let a = sample(75., 95.).stats(&s, 10, 500., 60).unwrap();
        let b = sample(75., 95.1).stats(&s, 10, 500., 60).unwrap();
        assert_eq!(a.water_max_pct, [15.; 4]);
        assert_eq!(a.above_95_h, 0);
        assert_eq!(b.above_95_h, 1);
        let ok = || compare(&s, &a, &a).unwrap();
        let bad = || compare(&s, &a, &b).unwrap();
        assert!(!accepted(&[ok()]));
        assert!(!accepted(&[ok(), bad(), ok()]));
        assert!(accepted(&[bad(), ok(), ok()]));
    }
    #[test]
    fn capacity_and_balance_block_false_stability() {
        let s = study();
        let mut a = sample(75., 90.).stats(&s, 10, 500., 60).unwrap();
        a.check_capacity(
            &json!({"cells":[0],"materials":[{"retention":[[0,74]]}]}),
            500.,
        )
        .unwrap();
        assert!(a.near_limit);
        assert!(!compare(&s, &a, &a).unwrap().stable);
        let mut data = sample(75., 90.);
        data.heat_error_j = 3.;
        let b = data.stats(&s, 10, 500., 60).unwrap();
        assert!(!compare(&s, &b, &b).unwrap().stable);
    }
    #[test]
    fn adaptive_comparison_requires_refinement_and_balance() {
        let s = study();
        let mut a = sample(75., 90.).stats(&s, 10, 500., 60).unwrap();
        a.nominal_steps = false;
        a.steps = 4;
        a.control = Some(super::super::dynamic::Control {
            steps: 4,
            min_s: 900.,
            max_s: 900.,
            fraction: 0.6,
        });
        assert!(!compare(&s, &a, &a).unwrap().stable);
        let mut b = a.clone();
        b.steps = 8;
        b.control = Some(super::super::dynamic::Control {
            steps: 8,
            min_s: 450.,
            max_s: 450.,
            fraction: 0.5,
        });
        assert!(compare(&s, &a, &b).unwrap().stable);
        b.balance_and_gauges_ok = false;
        assert!(!compare(&s, &a, &b).unwrap().stable);
        b.balance_and_gauges_ok = true;
        b.control = None;
        assert!(!compare(&s, &a, &b).unwrap().stable);
    }
    #[test]
    fn editor_distinguishes_edge_and_fixed_gauges() {
        let s = study();
        let a = sample(75., 90.).stats(&s, 10, 500., 60).unwrap();
        let mut b = a.clone();
        b.series[0][0] += 0.6;
        let good = compare(&s, &a, &a).unwrap();
        let edge = compare(&s, &a, &b).unwrap();
        let mut report = Refinement {
            bilateral: false,
            sdirk2: false,
            hours: 1,
            start: a.start,
            field_mm: [0., 100.],
            grid: vec![good.clone(), edge, good.clone()],
            time: vec![good.clone(), good.clone()],
            near_limit: false,
            edge_peaks: vec![],
            layer_peaks: vec![],
        };
        assert!(!report.stable());
        assert!(
            report
                .details(crate::model::Lang::De)
                .contains("Feste Messbreiten stabil · Randzelle offen")
        );
        assert!(
            report
                .summary(crate::model::Lang::It)
                .contains("Griglia da verificare")
        );
        report.grid.push(good);
        assert!(report.stable());
        report.near_limit = true;
        assert!(!report.stable());
    }
    #[test]
    fn rejects_partial_or_shifted_data() {
        let mut extra = sample(75., 90.);
        extra.steps = 2;
        let a = extra.stats(&study(), 10, 500., 60).unwrap();
        assert!(!compare(&study(), &a, &a).unwrap().stable);
        let mut o = sample(75., 90.);
        o.readings[1].face_states.clear();
        assert!(o.stats(&study(), 10, 500., 60).is_err());
        let mut o = sample(75., 90.);
        o.readings[1].end = o.readings[0].end;
        assert!(o.stats(&study(), 10, 500., 60).is_err());
        assert!(sample(75., 90.).stats(&study(), 10, 500., 30).is_err());
    }
}
