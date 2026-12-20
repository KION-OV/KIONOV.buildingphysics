use super::*;
use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use std::{
    fs,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scenario {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bilateral: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub adaptive: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equivalent_h: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sdirk2: bool,
    pub name: String,
    pub weather: String,
    pub inside: String,
    pub hours: usize,
    pub tilt: f64,
    pub azimuth: f64,
    pub absorption: f64,
    pub emissivity: f64,
    pub lat: f64,
    pub lon: f64,
    pub rain: f64,
}
impl Default for Scenario {
    fn default() -> Self {
        Self {
            bilateral: true,
            adaptive: false,
            equivalent_h: None,
            sdirk2: false,
            name: "01".into(),
            weather: String::new(),
            inside: String::new(),
            hours: 8760,
            tilt: 90.,
            azimuth: 180.,
            absorption: 0.6,
            emissivity: 0.9,
            lat: 46.,
            lon: 11.,
            rain: 0.,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control: Option<Control>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refinement: Option<super::convergence::Refinement>,
    pub key: String,
    pub name: String,
    pub sources: [String; 2],
    pub worker: String,
    pub hours: usize,
    pub cells: usize,
    pub climates: Vec<(String, Climate)>,
    pub maxima: Vec<f64>,
    pub peak: f64,
    pub mean: f64,
    pub last: f64,
    pub rolling: Option<f64>,
    pub when: String,
    pub h95: Option<usize>,
    pub mass_error_kg: f64,
    pub heat_error_j: f64,
}
impl Scenario {
    pub fn sources(&self) -> Result<[String; 2]> {
        let hash = |p: &str| {
            ensure!(
                Path::new(p).is_absolute()
                    && !p.starts_with("\\\\")
                    && !p.starts_with("//")
                    && p.to_lowercase().ends_with(".csv"),
                "CSV · {p}"
            );
            crate::store::file_hash(Path::new(p))
        };
        Ok([hash(&self.weather)?, hash(&self.inside)?])
    }
}
#[derive(Deserialize)]
struct Hour {
    time_utc: DateTime<Utc>,
    temperature_c: f64,
    rh_pct: f64,
}
fn climates(s: &Scenario) -> Result<(String, String, Vec<(String, Climate)>)> {
    let mut out = csv::Reader::from_path(&s.weather)?;
    let mut room = csv::Reader::from_path(&s.inside)?;
    let mut first = None;
    let mut prev = None;
    let mut groups = std::collections::BTreeMap::new();
    for (a, b) in out
        .deserialize::<Hour>()
        .zip(room.deserialize::<Hour>())
        .take(s.hours)
    {
        let (a, b) = (a?, b?);
        let t = a.time_utc - Duration::hours(1);
        ensure!(
            a.time_utc == b.time_utc && prev.is_none_or(|p| p == t),
            "UTC · {t}"
        );
        first.get_or_insert(t);
        prev = Some(a.time_utc);
        let g = groups
            .entry(t.format("%Y-%m").to_string())
            .or_insert([0.; 5]);
        for (i, h) in [(0, a), (2, b)] {
            ensure!(
                (-80.0..=70.).contains(&h.temperature_c) && (0.0..=100.).contains(&h.rh_pct),
                "CSV · {t}"
            );
            g[i] += h.temperature_c;
            g[i + 1] += saturation(h.temperature_c) * h.rh_pct;
        }
        g[4] += 1.;
    }
    let f = first.context("CSV")?;
    let end = prev.context("UTC")?;
    ensure!(
        (end - f).num_hours() == s.hours as i64,
        "CSV < {} h",
        s.hours
    );
    let mut months = vec![];
    for (k, [a, b, c, d, n]) in groups {
        let te = a / n;
        let ti = c / n;
        let cl = Climate {
            te,
            ti,
            rh_e: b / n / saturation(te),
            rh_i: d / n / saturation(ti),
        };
        ensure!(cl.valid(), "RH · {k}");
        months.push((k, cl))
    }
    Ok((
        f.date_naive().to_string(),
        (end - Duration::hours(1)).date_naive().to_string(),
        months,
    ))
}
fn model(a: &Assembly, s: &Scenario, first: &str, last: &str) -> Result<Value> {
    a.validate()?;
    ensure!(
        !a.variable(),
        "Variables sd nur für Glaser / sd variabile solo per Glaser"
    );
    ensure!(
        (-90.0..=90.).contains(&s.lat)
            && (-180.0..=180.).contains(&s.lon)
            && (0.0..=180.).contains(&s.tilt)
            && (0.0..=360.).contains(&s.azimuth)
            && [s.rain, s.absorption, s.emissivity]
                .iter()
                .all(|n| (0.0..=1.).contains(n)),
        "Klima / Clima"
    );
    let mut x = vec![0.];
    let b = a.width / 2000.;
    let end = a.pitch / 2000.;
    let y = if a.fraction() > 0. {
        vec![
            0.,
            b / 2.,
            b,
            b + (end - b) * 25. / 282.5,
            b + (end - b) * 90. / 282.5,
            end,
        ]
    } else {
        vec![0., end]
    };
    let mut materials = vec![];
    let mut contacts = vec![];
    let mut field = vec![];
    let mut timber = vec![];
    let mut film = 0.;
    let mut ext = 0.;
    let mut d = 0.;
    let mut h = 0.;
    const RV: f64 = 5183476053.639846;
    for p in &a.layers {
        if let Some(sd) = p.sd {
            film += sd;
            continue;
        }
        let i = materials.len();
        for m in std::iter::once(&p.mat).chain(&p.rib) {
            ensure!(m.matching(), "Kennlinie / Curva · {}", m.name);
            materials.push(m.curve.clone().unwrap());
        }
        let j = i + usize::from(p.rib.is_some());
        if i == 0 {
            ext = film;
            d = p.mm / 1000.;
            h = if j != i { b } else { 0. };
        } else if film > 0. {
            let pair = [*field.last().unwrap(), i];
            let other = [*timber.last().unwrap(), j];
            for q in [pair, other]
                .into_iter()
                .take(if pair == other { 1 } else { 2 })
            {
                contacts.push(json!({"pair":q,"liquid":1e30,"thermal":0,"vapor":film*RV}));
            }
        }
        film = 0.;
        let n = if p.mm > 22. && p.mm <= 30. { 2 } else { 4 };
        let start = *x.last().unwrap();
        for k in 1..=n {
            x.push(start + p.mm / 1000. * k as f64 / n as f64);
            field.push(i);
            timber.push(j);
        }
    }
    let mut cells = vec![];
    for v in y.windows(2) {
        cells.extend_from_slice(if v[1] <= b { &timber } else { &field });
    }
    let mut boundaries = vec![
        json!({"kind":"Sealed","h":7.7,"beta":2.5e-8,"weather":false,"t":20,"rh":50,"tilt":90,"azimuth":270,"absorptivity":0.6,"retained":0.7,"exposure":1,"deposition":0.5});
        6
    ];
    boundaries[0] = json!({"kind":"Outdoor","weather":true,"t":20,"rh":50,"azimuth":s.azimuth,"tilt":s.tilt,"absorptivity":s.absorption,"emissivity":s.emissivity,"retained":s.rain,"exposure":1,"deposition":0.5,"beta":1./(1./5e-8+ext*RV),"h":1./a.rse});
    ensure!(!(s.sdirk2 && s.adaptive), "SDIRK2 / Euler");
    if let Some(h) = s.equivalent_h {
        ensure!((0.01..=1000.).contains(&h), "h [W/(m² K)]");
        boundaries[0]["h"] = json!(h);
        boundaries[0]["equivalent_end"] = json!(true);
    }
    boundaries[1]["kind"] = json!("Indoor");
    boundaries[1]["profile_csv"] = json!(s.inside);
    boundaries[1]["h"] = json!(1. / a.rsi);
    boundaries[1]["beta"] = json!(1. / (1. / 2.5e-8 + film * RV));
    let lo = y[y.len() - 2];
    let mut flux = vec![];
    if d < *x.last().unwrap() {
        flux.push(json!({"axis":0,"hi":[d,end,1],"lo":[d,lo,0],"name":"Interface"}))
    }
    Ok(
        json!({"version":2,"name":s.name,"physics":{"faces":true,"thermal":true,"kelvin":true},"axes":[x,y,[0,1]],"cells":cells,"materials":materials,"contacts":contacts,"boundaries":boundaries,"gravity":false,"climate":{"mode":"Csv","csv":s.weather,"lat":s.lat,"lon":s.lon,"first":first,"last":last,"constant_t":5,"constant_rh":85,"hours":72},"probes":[{"material":0,"name":"01","size":[d,end-h,1],"xyz":[d/2.,(end+h)/2.,0.5]}],"flux_probes":flux,"initial_t":20,"initial_rh":a.initial_rh,"sdirk2":s.sdirk2,"step_minutes":if s.sdirk2 {30}else{60},"output_hours":24,"layers":[],"overrides":{},"is_3d":false,"provenance":[]}),
    )
}
#[derive(Deserialize)]
struct ResultSet {
    steps: usize,
    iterations: serde_json::Value,
    hours: usize,
    project: String,
    cells: usize,
    mass_error_kg: f64,
    heat_error_j: f64,
    readings: Vec<Reading>,
}
#[derive(Deserialize)]
struct Reading {
    end: DateTime<Utc>,
    values: Vec<[f64; 3]>,
    face_states: Vec<Option<[f64; 2]>>,
}
pub fn solve(a: &Assembly, s: &Scenario, cancel: &AtomicBool) -> Result<Run> {
    ensure!((1..=440000).contains(&s.hours), "1–440000 h");
    let sources = s.sources()?;
    let (first, last, climates) = climates(s)?;
    let mut m = model(a, s, &first, &last)?;
    if s.bilateral {
        grade_model(&mut m, 1)?;
    }
    let worker = hygro::Solver::local().checked()?;
    if s.adaptive {
        adaptive(&mut m, 60);
    }
    let output = execute(&m, s.hours, cancel, &worker)?;
    ensure!(sources == s.sources()?, "CSV geändert / CSV modificato");
    let data: ResultSet = serde_json::from_slice(&fs::read(&output)?)?;
    ensure!(
        data.hours == s.hours
            && data.project == s.name
            && data.readings.len() == s.hours + 1
            && data.cells == m["cells"].as_array().unwrap().len(),
        "Solver · JSON"
    );
    let density = m["materials"][0]["density"].as_f64().context("ρ")?;
    let mut r = Run {
        control: if s.adaptive {
            Some(Control::check(&data.iterations, data.steps, s.hours, 60)?)
        } else {
            None
        },
        refinement: None,
        key: stamp(&(a, s)),
        name: s.name.clone(),
        sources,
        worker: crate::store::file_hash(&worker)?,
        hours: s.hours,
        cells: data.cells,
        mass_error_kg: data.mass_error_kg,
        heat_error_j: data.heat_error_j,
        maxima: vec![0.; climates.len()],
        climates,
        peak: 0.,
        mean: 0.,
        last: 0.,
        rolling: None,
        when: String::new(),
        h95: if m["flux_probes"][0].is_null() {
            None
        } else {
            Some(0)
        },
    };
    let mut window = std::collections::VecDeque::new();
    let mut sum = 0.;
    let mut month = 0;
    let start = data.readings[0].end;
    ensure!(start.date_naive().to_string() == first, "UTC");
    for (i, v) in data.readings.into_iter().enumerate().skip(1) {
        ensure!(v.end == start + Duration::hours(i as i64), "UTC");
        let id = (v.end - Duration::hours(1)).format("%Y-%m").to_string();
        if r.climates[month].0 != id {
            month += 1;
            ensure!(r.climates.get(month).is_some_and(|x| x.0 == id), "UTC")
        }
        let u = v.values.first().context("Probe")?[2] * 100. / density;
        r.maxima[month] = r.maxima[month].max(u);
        r.last = u;
        r.mean += u;
        if u > r.peak {
            r.peak = u;
            r.when = v.end.to_rfc3339()
        }
        if let Some(n) = &mut r.h95 {
            if v.face_states
                .first()
                .copied()
                .flatten()
                .context("Interface")?[1]
                > 95.
            {
                *n += 1
            }
        }
        sum += u;
        window.push_back(u);
        if window.len() > 720 {
            sum -= window.pop_front().unwrap()
        }
        if window.len() == 720 {
            r.rolling = Some(r.rolling.unwrap_or(0.).max(sum / 720.))
        }
    }
    r.mean /= s.hours as f64;
    fs::remove_file(output)?;
    Ok(r)
}

pub(super) fn execute(
    m: &Value,
    hours: usize,
    cancel: &AtomicBool,
    worker: &Path,
) -> Result<PathBuf> {
    ensure!(!cancel.load(Ordering::Relaxed), "Abbruch / Interrotto");
    let root = crate::store::local()
        .join("Expertise")
        .join(crate::store::unique());
    fs::create_dir_all(&root)?;
    let input = root.join("model.hygro.json");
    let output = root.join("detail.json");
    fs::write(&input, serde_json::to_vec(&m)?)?;

    let mut cmd = Command::new(worker);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .arg("--detail-run")
        .arg(&input)
        .arg(hours.to_string())
        .arg(&output)
        .stdout(Stdio::null())
        .stderr(fs::File::create(root.join("solver.log"))?)
        .spawn()?;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("Abbruch / Interrotto")
        }
        if let Some(status) = child.try_wait()? {
            ensure!(status.success(), "Solver · {}", root.display());
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }

    Ok(output)
}
pub fn check(
    a: &Assembly,
    s: &Scenario,
    mut run: Run,
    hours: usize,
    cancel: &AtomicBool,
) -> Result<Run> {
    ensure!(
        run.key == stamp(&(a, s)) && run.hours == s.hours && run.sources == s.sources()?,
        "Eingaben geändert / Dati modificati"
    );
    let worker = hygro::Solver::local().checked()?;
    ensure!(run.worker == crate::store::file_hash(&worker)?, "Solver");
    let mut sample = s.clone();
    sample.hours = hours.min(s.hours);
    ensure!((1..=440000).contains(&sample.hours), "1–440000 h");
    let (first, last, _) = climates(&sample)?;
    let base = model(a, &sample, &first, &last)?;
    run.refinement = Some(super::convergence::refine(
        base,
        sample.hours,
        s.bilateral,
        s.adaptive,
        cancel,
        &worker,
    )?);
    ensure!(
        run.sources == s.sources()? && run.worker == crate::store::file_hash(&worker)?,
        "CSV / Solver"
    );
    Ok(run)
}

/// Rebuild only the normal axis and the material map. Probe extents, contact
/// pairs, boundary coefficients and all transverse coordinates are physical.
pub(super) fn grade_model(model: &mut Value, level: u8) -> Result<()> {
    let x: Vec<f64> = serde_json::from_value(model["axes"][0].clone())?;
    let ids: Vec<usize> = serde_json::from_value(model["cells"].clone())?;
    let (x, ids) = super::interface::grade(&x, &ids, level)
        .context("Grenzflächengitter / Griglia di interfaccia")?;
    model["axes"][0] = json!(x);
    model["cells"] = json!(ids);
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Control {
    pub steps: usize,
    pub min_s: f64,
    pub max_s: f64,
    pub fraction: f64,
}
impl Control {
    pub(super) fn check(
        v: &serde_json::Value,
        steps: usize,
        hours: usize,
        minutes: usize,
    ) -> Result<Self> {
        let c = &v["controller"];
        let number = |k: &str| c[k].as_f64().context("Solver · controller");
        let min_s = number("min_accepted_dt_s")?;
        let max_s = number("max_accepted_dt_s")?;
        let fraction = number("max_accepted_fraction")?;
        let mean = 3600. * hours as f64 / steps as f64;
        ensure!(
            steps > 0
                && c["accepted_pairs"].as_u64().and_then(|n| n.checked_mul(2))
                    == Some(steps as u64)
                && min_s > 0.
                && min_s <= max_s
                && min_s <= mean + 1e-6
                && mean <= max_s + 1e-6
                && max_s <= 30. * minutes as f64 + 1e-6
                && (0.0..=1.0).contains(&fraction),
            "Solver · Δt"
        );
        Ok(Self {
            steps,
            min_s,
            max_s,
            fraction,
        })
    }
}
pub(super) fn adaptive(m: &mut serde_json::Value, minutes: usize) {
    let scale = minutes as f64 / 60.;
    m["time_control"] = json!({"temperature_k":0.04*scale,"humidity_pp":0.2*scale,"water_kg_m3":0.04*scale,"water_relative":0.002*scale});
}
#[test]
fn verify_adaptive_budget() {
    let mut m = json!({});
    adaptive(&mut m, 15);
    assert_eq!(m["time_control"]["temperature_k"], 0.01);
    let mut v = json!({"controller":{"accepted_pairs":2,"min_accepted_dt_s":600.,"max_accepted_dt_s":1200.,"max_accepted_fraction":0.99}});
    assert!(Control::check(&v, 4, 1, 60).is_ok());
    assert!(Control::check(&v, 4, 1, 30).is_err());
    assert!(Control::check(&v, 6, 1, 60).is_err());
    assert!(Control::check(&json!({}), 4, 1, 60).is_err());
    v["controller"]["max_accepted_fraction"] = json!(1.01);
    assert!(Control::check(&v, 4, 1, 60).is_err());
}
