//! Solver 64 runs locally in its own cancellable process.
//! No simulator code is linked. Input files never select an executable.
use super::Cancel;
use crate::{
    model::{Case, Project},
    store,
};
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

pub const SOURCE_SHA256: &str = "e33129d0c0d906ed3e4f435398914680b16a00cf8d23df75c86b9cc5b3b0b7f5";
pub const REFERENCE_SHA256: &str =
    "74e12a189591a5723b7f75e8019e259d2a3a547f59b987d94d72f25781daf859";
const WORKER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/solver64.bin"));
pub fn worker_digest() -> &'static str {
    static HASH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HASH.get_or_init(|| store::hash(WORKER))
}
pub const MATERIALS: &str = include_str!("../../fixtures/Materialdaten.json");
pub static CURVES:std::sync::LazyLock<Vec<Value>>=std::sync::LazyLock::new(||{
 let mut v=serde_json::from_str::<Vec<Value>>(MATERIALS).expect("OpenHAM");
 v.extend(serde_json::from_str::<Vec<Value>>(include_str!("../../fixtures/Tampere/Mittel.json")).expect("Tampere"));
 v.extend(serde_json::from_str::<Vec<Value>>(include_str!("../../fixtures/Tampere/Pfade.json")).expect("Tampere ADS/DES"));
 v
});

pub fn curve_for(l:&crate::model::Layer)->Option<usize>{
 let source=l.origin.as_ref().and_then(|s|s.split_once(" · ")).map(|(_,s)|s);
 CURVES.iter().enumerate().position(|(i,m)|{
 (if let Some(index)=l.material {index==i} else {source.is_some() && m["source"].as_str()==source})
 && ["lambda_dry","density","heat_capacity","mu"].into_iter().zip([l.conductivity,l.density,l.capacity,l.mu])
 .all(|(k,x)|m[k].as_f64().is_some_and(|v|(v-x).abs()<1e-6))
 })
}

// Keep historical indices for the first three materials. Never export unrelated laboratory curves.
pub(super) fn compact(cells:&mut [Option<usize>],mats:&[Value])->Vec<Value>{
 let mut used=mats[..3].to_vec();
 let mut ids=std::collections::BTreeMap::new();
 for id in cells.iter_mut().flatten().filter(|v|**v>=3){
 *id=*ids.entry(*id).or_insert_with(||{used.push(mats[*id].clone());used.len()-1});
 }
 used
}
#[derive(Clone, Debug)]
pub struct Solver {
    pub path: PathBuf,
    pub digest: String,
}
fn bundled_path() -> PathBuf {
    let base = store::local().join("Solver").join(worker_digest());
    let path = base.join(if cfg!(windows) {
        "Hygro3D-64.exe"
    } else {
        "hygro3d-64"
    });
    std::path::absolute(&path).unwrap_or(path)
}
impl Solver {
    pub fn local() -> Self {
        match (
            std::env::var_os("KIONOV_BP_SOLVER"),
            std::env::var_os("KIONOV_BP_SOLVER_SHA256"),
        ) {
            (None, None) => Self {
                path: bundled_path(),
                digest: worker_digest().into(),
            },
            (path, hash) => Self {
                path: path.map(PathBuf::from).unwrap_or_default(),
                digest: hash
                    .unwrap_or_default()
                    .to_string_lossy()
                    .trim()
                    .to_ascii_lowercase(),
            },
        }
    }
    pub fn integrated(&self) -> bool {
        self.digest == worker_digest() && self.path == bundled_path()
    }
    pub fn label(&self, it: bool) -> &'static str {
        if self.integrated() {
            "Hygro3D · Solver 64"
        } else if self.digest == REFERENCE_SHA256 {
            "Hygro3D · 64 · EXE"
        } else if it {
            "Hygro3D · esterno"
        } else {
            "Hygro3D · extern"
        }
    }
    fn install(&self) -> Result<()> {
        // Publish only complete workers. Local and removable filesystems need
        // regular file creation and rename, without any hard-link requirement.
        use std::io::Write;
        fs::create_dir_all(self.path.parent().context("Hygro3D")?)?;
        let published = store::atomic_file(&self.path, |file| {
            file.write_all(WORKER)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(0o700))?;
            }
            Ok(())
        });
        // Another instance may have finished first. checked() verifies the
        // bytes on disk immediately before each launch in either case.
        if self.path.is_file() {
            Ok(())
        } else {
            published
        }
    }
    pub fn checked(&self) -> Result<PathBuf> {
        ensure!(
            self.path.is_absolute() && !self.path.to_string_lossy().starts_with(r"\\"),
            "Lokaler Solverpfad / Percorso locale del solutore"
        );
        if self.integrated() && !self.path.try_exists()? {
            self.install()
                .context("Hygro3D · lokale Installation / installazione locale")?;
        }
        ensure!(
            self.path.is_file() && !self.path.is_symlink(),
            "Lokaler Solver fehlt / Solutore locale assente"
        );
        ensure!(
            self.digest.len() == 64 && store::file_hash(&self.path)? == self.digest,
            "Solver-Prüfsumme / Impronta solutore"
        );
        Ok(fs::canonicalize(&self.path)?)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Field {
    pub t: f64,
    pub rh: f64,
    pub water: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Frame {
    pub time: DateTime<Utc>,
    pub fields: Vec<Option<Field>>,
    pub water_kg: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Totals {
    pub mass: f64,
    pub heat_mj: f64,
    pub rain_in: f64,
    pub rain_incident: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Outcome {
    pub project: Value,
    pub weather_source: String,
    pub frames: Vec<Frame>,
    pub water_balance_kg: f64,
    pub heat_balance_j: f64,
    pub outdoor_area_m2: f64,
    pub boundary_totals: Totals,
    pub curve_overshoot_kg_m3: f64,
    pub accepted_steps: usize,
    pub weather_hours: usize,
    #[serde(default)]
    pub leaves: Vec<Value>,
    #[serde(default)]
    pub adaptation: Vec<Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    pub solver: String,
    pub digest: String,
    pub weather_hash: String,
    pub result: Outcome,
}
/// Solver 64 fixed grid without additional air zones (solver.rs, stride).
pub fn output_stride(hours:usize, requested:usize, cells:usize)->usize{
    requested.max(hours.div_ceil((1_000_000/cells.max(1)).clamp(10,1000)))
}
impl Outcome {
    pub fn shape(&self) -> [usize; 3] {
        std::array::from_fn(|i| {
            self.project["axes"][i]
                .as_array()
                .map_or(0, |x| x.len().saturating_sub(1))
        })
    }
    pub fn verify(&self) -> Result<()> {
        let p = &self.project;
        let shape = self.shape();
        ensure!(
            p["version"] == 2 && self.leaves.is_empty() && self.adaptation.is_empty(),
            "Festes Netz v2 erforderlich / È richiesta una griglia fissa v2"
        );
        ensure!(
            shape.iter().all(|n| (1..=120000).contains(n))
                && shape
                    .iter()
                    .try_fold(1usize, |x, y| x.checked_mul(*y))
                    .is_some_and(|n| n <= 120000)
                && (p["is_3d"] == true || (p["is_3d"] == false && shape[2] == 1)),
            "Netz / griglia"
        );
        for a in 0..3 {
            let axis = p["axes"][a].as_array().context("axes")?;
            ensure!(
                axis.windows(2)
                    .all(|x| matches!((x[0].as_f64(),x[1].as_f64()),(Some(l),Some(h)) if h>l)),
                "Netzachse / asse"
            );
        }
        let cells = p["cells"].as_array().context("cells")?;
        let materials = p["materials"].as_array().context("materials")?;
        ensure!(
            cells.len() == shape.iter().product::<usize>()
                && cells.iter().any(|v| !v.is_null())
                && cells
                    .iter()
                    .all(|v| v.is_null() || v.as_u64().is_some_and(|i| i < materials.len() as u64)),
            "Materialnetz / materiali"
        );
        let dt = p["output_hours"].as_u64().context("output_hours")? as usize;
        let stride=output_stride(self.weather_hours,dt,cells.len());
        ensure!(
            (1..=24 * 366 * 30).contains(&self.weather_hours)
                && dt > 0
                && dt <= 24 * 366 * 30
                && self.frames.len() == self.weather_hours.div_ceil(stride) + 1
                && self.accepted_steps > 0,
            "Zeitreihe / sequenza temporale"
        );
        let begin = self.frames[0].time;
        for (i, f) in self.frames.iter().enumerate() {
            ensure!(
                f.fields.len() == cells.len()
                    && f.time - begin
                        == chrono::Duration::hours((stride * i).min(self.weather_hours) as i64),
                "Ergebnisraster / griglia dei risultati · {i}"
            );
            for (cell, val) in cells.iter().zip(&f.fields) {
                ensure!(
                    cell.is_null() == val.is_none()
                        && val.as_ref().is_none_or(|v| v.rh >= 0.
                            && v.rh <= 100.0001
                            && v.water >= -1e-7
                            && v.t.is_finite()),
                    "Zellwerte / valori di cella · {i}"
                );
            }
        }
        Ok(())
    }
    pub fn open(path: &Path) -> Result<Run> {
        let bytes = store::read(path, 384)?;
        let out: Self = serde_json::from_slice(&bytes)?;
        out.verify()?;
        Ok(Run {
            id: "Archiv / Archivio".into(),
            solver: String::new(),
            weather_hash: String::new(),
            digest: store::hash(&bytes),
            result: out,
        })
    }
}
fn grid(length: f64, n: usize) -> Vec<f64> {
    (0..=n).map(|i| length * i as f64 / n as f64).collect()
}
pub fn build(p: &Project, c: &Case) -> Result<(Value, Vec<u8>)> {
    p.check_weather()?;
    c.fabric.validate()?;
    ensure!(
        c.fabric.strips().next().is_none(),
        "Für den Feuchtelauf Aufbau ohne Parallelpfad wählen / Per il calcolo igrotermico selezionare strati senza percorso parallelo"
    );
    let opt = &c.moisture;
    let d = &c.detail;
    ensure!(
        opt.nx > 0
            && opt.ny > 0
            && opt.nz > 0
            && [opt.nx, opt.ny, opt.nz].iter().all(|&x| x <= 120000)
            && opt.hours > 0
            && opt.hours <= 24 * 366 * 30
            && opt.output_hours > 0
            && opt.output_hours <= opt.hours
            && (1.0..=60.0).contains(&opt.step_min),
        "Laufparameter / parametri"
    );
    let mut mats=CURVES[..3].to_vec();
    let mut ids=std::collections::BTreeMap::new();
    let mut x = vec![0.];
    let mut map = Vec::new();
    let mut layers = Vec::new();
    let thickness = c.fabric.layers.iter().map(|l| l.mm).sum::<f64>();
    for l in &c.fabric.layers {
        let source=curve_for(l).context("Materialkurve fehlt / Curva mancante")?;
        let index=if source<3{source}else{*ids.entry(source).or_insert_with(||{mats.push(CURVES[source].clone());mats.len()-1})};
        let m = mats.get(index).context("Material / Materiale")?;
        for (key, current) in [
            ("lambda_dry", l.conductivity),
            ("density", l.density),
            ("heat_capacity", l.capacity),
            ("mu", l.mu),
        ] {
            ensure!(
                (m[key].as_f64().context("Material")? - current).abs() < 1e-6,
                "Kennlinie passt nicht zur Schicht / Curva non coerente · {}",
                l.name
            )
        }
        let n = ((opt.nx as f64 * l.mm / thickness).round() as usize).max(1);
        let start = *x.last().unwrap();
        for j in 1..=n {
            x.push(start + l.mm * 0.001 * j as f64 / n as f64);
            map.push(index)
        }
        layers.push(json!({"name":l.name,"material":index,"mm":l.mm,"cells":n}))
    }
    let nx = map.len();
    let ny = opt.ny;
    let nz = if opt.three_d { opt.nz } else { 1 };
    let size = nx
        .checked_mul(ny)
        .and_then(|v| v.checked_mul(nz))
        .context("Netz / Griglia")?;
    ensure!(
        size <= 120000 && size * (1 + opt.hours.div_ceil(output_stride(opt.hours,opt.output_hours,size))) <= 2_000_000,
        "Netz oder Ausgabe zu groß / Griglia o dati troppo grandi"
    );
    let mut cells = Vec::with_capacity(size);
    for z in 0..nz {
        for y in 0..ny {
            for (i, &id) in map.iter().enumerate() {
                let seam = opt.cut
                    && layers.len() > 1
                    && i >= nx - layers.last().unwrap()["cells"].as_u64().unwrap() as usize
                    && y == ny / 2
                    && (!opt.three_d || z == nz / 2);
                cells.push(if seam { map[0] } else { id })
            }
        }
    }
    let axes=json!([x,grid(d.width,ny),grid(if opt.three_d{d.height}else{1.},nz)]);
    let mut project=template(p,c,axes,json!(cells),mats)?;
    project["layers"]=json!(layers);
    Ok((project,p.weather.csv(opt.period_start,opt.hours)?))
}
pub(super) fn template(p:&Project,c:&Case,axes:Value,cells:Value,mats:Vec<Value>)->Result<Value>{
    let opt=&c.moisture;
    let boundary = |kind: &str| {
        let outside = kind == "Outdoor";
        json!({"kind":kind,"t":c.fabric.inside,"rh":opt.room_rh,
 "h":if outside{25.0}else{7.7},"beta":if outside{7.5e-8}else{2.5e-8},"azimuth":opt.azimuth,"tilt":90.0,
 "exposure":opt.exposure,"deposition":opt.deposition,"retained":opt.retained,"absorptivity":0.6,"emissivity":0.0,"radiant_offset":0.0,"weather":outside})
    };
    let first = p.weather.hours[opt.period_start].middle();
    let last = p.weather.hours[opt.period_start + opt.hours - 1].middle();
    let project = json!({
     "version":2,"name":format!("{} · {}",p.name,c.name),"is_3d":opt.three_d,
     "physics":{"faces":true,"thermal":true,"kelvin":true},"zones":[],"contacts":[],
     "axes":axes,"cells":cells,"layers":[],"materials":mats,
     "boundaries":(["Outdoor","Indoor","Sealed","Sealed","Sealed","Sealed"].map(boundary)),"overrides":{},
     "initial_t":opt.initial_t,"initial_rh":opt.initial_rh,"gravity":opt.gravity,"step_minutes":opt.step_min,"output_hours":opt.output_hours,
     "climate":{"mode":"Csv","csv":"weather.csv","lat":p.site.lat,"lon":p.site.lon,"first":first.date_naive(),"last":last.date_naive(),"constant_t":5.0,"constant_rh":85.0,"hours":opt.hours},
     "provenance":[format!("KIONOV.buildingphysics / {} / technical test",p.uid)]
    });
    Ok(project)
}
/// Compare only the supplied JSON members. Solver defaults added on output are tolerated.
pub(super) fn matches_input(input: &Value, out: &Value, path: &str) -> Result<()> {
    match input {
        Value::Object(o) => {
            for (k, v) in o {
                if !(path == "project.climate" && k == "csv") {
                    matches_input(v, &out[k], &format!("{path}.{k}"))?
                }
            }
        }
        Value::Array(a) => {
            ensure!(
                out.as_array().is_some_and(|v| v.len() == a.len()),
                "Array · {path}"
            );
            for (i, v) in a.iter().enumerate() {
                matches_input(v, &out[i], &format!("{path}[{i}]"))?
            }
        }
        Value::Number(n) => {
            let x = n.as_f64().context("Zahl / Numero")?;
            ensure!(
                out.as_f64()
                    .is_some_and(|y| (x - y).abs() <= 1e-12 * x.abs().max(1.)),
                "Eingabe / Input · {path}"
            )
        }
        _ => ensure!(input == out, "Eingabe / Input · {path}"),
    };
    Ok(())
}
pub fn run(root: &Path, solver: &Solver, p: &Project, c: &Case, stop: &Cancel) -> Result<Run> {
    stop.check()?;
    execute(root, solver, p, c, stop, build(p,c)?)
}
pub(super) fn execute(root:&Path,solver:&Solver,p:&Project,c:&Case,stop:&Cancel,(inp,csv):(Value,Vec<u8>))->Result<Run>{
    stop.check()?;
    let exe = solver.checked()?;
    let id = store::unique();
    let dir = root.join(&id);
    let data = dir.join("input");
    fs::create_dir_all(root)?;
    fs::create_dir(&dir)?;
    fs::create_dir(&data)?;
    let json = serde_json::to_vec_pretty(&inp)?;
    let ip = data.join("project.hygro.json");
    let wp = data.join("weather.csv");
    store::write(&ip, &json)?;
    store::write(&wp, &csv)?;
    let meta = |status: &str, msg: &str| -> Result<()> {
        store::write(
            &dir.join("run.json"),
            &serde_json::to_vec_pretty(
                &json!({"format":"KIONOV.run/1","id":id,"status":status,"message":msg,"technical_test":true,
 "solver":solver.digest,"solver_source":if solver.integrated()||solver.digest==REFERENCE_SHA256{Some(SOURCE_SHA256)}else{None},"integrated":solver.integrated(),"input_sha256":store::hash(&json),"weather_sha256":store::hash(&csv),"os":std::env::consts::OS}),
            )?,
        )
    };
    meta("starting", "")?;
    let result = (|| -> Result<Run> {
        stop.check()?;
        let mut cmd = Command::new(exe);
        cmd.current_dir(&dir)
            .args(["--run", "input/project.hygro.json", "result.tmp.json"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::from(fs::File::create(dir.join("stderr.txt"))?));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd.spawn().context("Hygro3D · Start / Avvio")?;
        let status = loop {
            if stop.stopped() {
                let _ = child.kill();
                let _ = child.wait();
                stop.check()?
            }
            match child.try_wait() {
                Ok(Some(code)) => break code,
                Ok(None) => std::thread::sleep(Duration::from_millis(32)),
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(e.into());
                }
            }
        };
        stop.check()?;
        if !status.success() {
            let error = ["Hygro3D-Fehler.txt", "stderr.txt"]
                .iter()
                .filter_map(|s| fs::read_to_string(dir.join(s)).ok())
                .find(|s| !s.trim().is_empty())
                .unwrap_or_default();
            bail!(
                "Hygro3D · {status} · {}",
                error.chars().take(500).collect::<String>()
            )
        }
        let tmp = dir.join("result.tmp.json");
        let bytes = store::read(&tmp, 384)?;
        let out: Outcome = serde_json::from_slice(&bytes)?;
        out.verify()?;
        matches_input(&inp, &out.project, "project")?;
        let end = p.weather.hours[c.moisture.period_start + c.moisture.hours - 1].time;
        let actual = fs::canonicalize(&wp)?;
        for s in [
            &out.weather_source,
            out.project["climate"]["csv"].as_str().context("CSV")?,
        ] {
            ensure!(fs::canonicalize(s)? == actual, "Wetterquelle / Fonte meteo")
        }
        ensure!(
            out.frames.last().unwrap().time == end
                && out.weather_hours == c.moisture.hours
                && store::file_hash(&ip)? == store::hash(&json)
                && store::file_hash(&wp)? == store::hash(&csv),
            "Zuordnung / Corrispondenza"
        );
        let digest = store::hash(&bytes);
        stop.check()?;
        fs::rename(tmp, dir.join("result.json"))?;
        meta("complete", &digest)?;
        Ok(Run {
            id: id.clone(),
            digest,
            solver: solver.digest.clone(),
            weather_hash: store::hash(&csv),
            result: out,
        })
    })();
    if let Err(e) = &result {
        let _ = meta(
            if stop.stopped() { "cancelled" } else { "error" },
            &e.to_string(),
        );
    }
    result
}
