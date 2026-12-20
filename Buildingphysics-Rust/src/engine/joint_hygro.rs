//! Transient, per-metre idealised junction sections. No transfer into psi values.
#[path = "joint_sections.rs"]
mod sections;
use super::{
    Cancel,
    hygro::{self, Solver},
};
use crate::{
    library::joints::{Kind, Line},
    model::*,
    store::fingerprint,
    study::Study,
};
use anyhow::{Context, Result, bail, ensure};
pub use sections::{PRODUCTS, Settings};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Survey {
    pub case: usize,
    pub stamp: String,
    pub solver: String,
    pub weather: String,
    pub issues: Vec<String>,
    pub rows: Vec<Row>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub line: Line,
    pub bearings: Vec<f64>,
    pub standard: bool,
    pub status: Status,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Status {
    Ready,
    Open(String),
    Failed(String),
    Done(Reading),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reading {
    pub run: String,
    pub digest: String,
    pub cells: usize,
    pub rh: f64,
    pub t: f64,
    pub peak_hour: i64,
    pub peak_cell: usize,
    pub delta_kg: f64,
    pub rain_kg: f64,
    pub balance_kg: f64,
    pub balance_j: f64,
    pub overshoot: f64,
    #[serde(default)]
    pub incident_kg: f64,
    #[serde(default)]
    pub stride: i64,
    #[serde(default)]
    pub reused: bool,
    #[serde(default)]
    pub input_hash: String,
    #[serde(default)]
    pub periods: Vec<Period>,
}
/// Changes between consecutive saved states grouped by the end of the interval.
/// Units refer to a one-metre section. Gross changes are sampled, not fluxes.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Period {
    pub start: chrono::DateTime<chrono::Utc>,
    pub end: chrono::DateTime<chrono::Utc>,
    pub start_kg: f64,
    pub end_kg: f64,
    pub wetting_kg: f64,
    pub drying_kg: f64,
    pub peak_rh: f64,
    pub min_t: f64,
}
impl Period {
    pub fn delta(&self) -> f64 {
        self.end_kg - self.start_kg
    }
}
impl Reading {
    pub fn fields(&self, root: &Path) -> Result<hygro::Outcome> {
        ensure!(
            !self.run.is_empty()
                && self.run.len() < 96
                && self
                    .run
                    .bytes()
                    .all(|v| v.is_ascii_alphanumeric() || v == b'-' || v == b'.')
                && !self.run.starts_with('.'),
            "Laufkennung / ID calcolo"
        );
        let file = root.join(&self.run).join("result.json").canonicalize()?;
        ensure!(
            file.starts_with(root.canonicalize()?),
            "Laufordner / Cartella calcolo"
        );
        let run = hygro::Outcome::open(&file)?;
        ensure!(
            run.digest == self.digest && run.result.shape()[2] == 1,
            "Prüfsumme / Impronta"
        );
        Ok(run.result)
    }
}
impl Row {
    pub fn reading(&self) -> Option<&Reading> {
        if let Status::Done(x) = &self.status {
            Some(x)
        } else {
            None
        }
    }
    pub fn state(&self, l: Lang) -> &'static str {
        match &self.status {
            Status::Ready => l.t("Bereit", "Pronto"),
            Status::Open(_) => l.t("Offen", "Aperto"),
            Status::Failed(_) => l.t("Fehler", "Errore"),
            Status::Done(v) if v.overshoot > 1e-6 => l.t("Kurve prüfen", "Verifica curva"),
            Status::Done(_) => l.t("Berechnet", "Calcolato"),
        }
    }
}
impl Survey {
    pub fn count(&self) -> usize {
        self.rows.iter().filter(|r| r.reading().is_some()).count()
    }
}
pub fn stamp(p: &Project, i: usize) -> String {
    let c = &p.cases[i];
    let base = fingerprint(&(
        "junction-ham/2",
        &c.ham_details,
        &p.uid,
        &p.source,
        p.sample,
        p.component,
        &p.site,
        &p.weather.digest,
        &p.weather_site,
        &c.model,
        &c.parts,
        &c.fabric,
        &c.moisture,
        Solver::local().digest,
    ));
    if let Some(key) = crate::klimahaus::static137::cladding::detail_stamp(c) {
        fingerprint(&(base, key))
    } else {
        base
    }
}
impl Study {
    pub fn survey(&self, i: usize) -> Option<&Survey> {
        let s = self.joint_runs.iter().find(|x| x.case == i)?;
        (i < self.project.cases.len()
            && s.stamp == stamp(&self.project, i)
            && self.linked_ok().is_ok())
        .then_some(s)
    }
    pub fn accept_survey(&mut self, s: Survey) -> Result<()> {
        self.linked_ok()?;
        ensure!(
            s.case < self.project.cases.len() && s.stamp == stamp(&self.project, s.case),
            "Eingaben geändert / Dati modificati"
        );
        check(&s, &self.project)?;
        self.joint_runs.retain(|x| x.case != s.case);
        self.joint_runs.push(s);
        Ok(())
    }
    pub(crate) fn validate_joint_runs(&self) -> Result<()> {
        for (n, s) in self.joint_runs.iter().enumerate() {
            ensure!(
                !self.joint_runs[..n].iter().any(|q| q.case == s.case),
                "Doppelt / Duplicato"
            );
            check(s, &self.project)?;
        }
        Ok(())
    }
}
fn check(s: &Survey, p: &Project) -> Result<()> {
    ensure!(
        s.case < p.cases.len() && !p.component && s.solver.len() == 64,
        "Variante / Variante"
    );
    if s.stamp == stamp(p, s.case) {
        let g = p.cases[s.case].junctions().graph;
        ensure!(
            s.rows.iter().map(|r| &r.line).eq(g.lines.iter())
                && s.issues == g.issues
                && s.solver == Solver::local().digest,
            "Anschlüsse / Nodi"
        );
    }
    for r in &s.rows {
        ensure!(
            !matches!(r.status, Status::Ready),
            "Unvollständig / Incompleto"
        );
        if let Some(v) = r.reading() {
            ensure!(
                (0.0..=100.0001).contains(&v.rh)
                    && v.t.is_finite()
                    && v.peak_hour > 0
                    && v.cells > 0
                    && v.digest.len() == 64
                    && s.weather.len() == 64,
                "Ergebnis / Risultato"
            );
        }
    }
    Ok(())
}
#[derive(Clone, Serialize)]
struct Arm {
    bands: Vec<(f64, usize)>,
    d: f64,
    standard: bool,
}
impl Arm {
    fn make(c: &Case, key: &str, mats: &[Value], reverse: bool) -> Result<Self> {
        let mut bands = vec![];
        let standard = c.parts.get(key).is_none();
        if let Some(spec) = c.parts.get(key) {
            for layer in &spec.part.layers {
                ensure!(
                    layer.parallel.is_none(),
                    "Parallelpfad / Percorso parallelo · {key}"
                );
                let m = &spec.materials[&layer.material];
                let id = mats
                    .iter()
                    .position(|v| {
                        v["source"] == m.source && matches(v, [m.lambda, m.rho, m.cp, m.mu])
                    })
                    .with_context(|| {
                        format!("Kennlinie fehlt / Curva mancante · {key} · {}", m.name)
                    })?;
                bands.push((layer.mm / 1000., id));
            }
        } else {
            ensure!(
                key.starts_with("W-") && !c.assigned_walls(),
                "Aufbau fehlt / Stratigrafia mancante · {key}"
            );
            ensure!(
                c.fabric.strips().next().is_none(),
                "Parallelpfad / Percorso parallelo · {key}"
            );
            for layer in &c.fabric.layers {
                let id = layer
                    .material
                    .filter(|i| {
                        mats.get(*i).is_some_and(|v| {
                            matches(
                                v,
                                [layer.conductivity, layer.density, layer.capacity, layer.mu],
                            )
                        })
                    })
                    .with_context(|| {
                        format!("Kennlinie fehlt / Curva mancante · {key} · {}", layer.name)
                    })?;
                bands.push((layer.mm / 1000., id));
            }
        }
        if reverse {
            bands.reverse()
        }
        let d = bands.iter().map(|q| q.0).sum::<f64>();
        ensure!(
            (0.01..=1.5).contains(&d) && bands.len() <= 40,
            "Schichtdicke / Spessore · {key}"
        );
        Ok(Self { bands, d, standard })
    }
    fn at(&self, mut x: f64) -> usize {
        for &(dx, id) in &self.bands {
            if x <= dx {
                return id;
            }
            x -= dx;
        }
        self.bands.last().unwrap().1
    }
    fn grid(&self, tee: bool, step: f64) -> Vec<f64> {
        let mut knots = vec![0.];
        if tee {
            knots.push(-1.);
        }
        let mut x = 0.;
        for &(d, _) in &self.bands {
            x += d;
            knots.push(x)
        }
        knots.push(x + 1.);
        super::thermal::subdivide(knots, step)
    }
}
fn matches(m: &Value, values: [f64; 4]) -> bool {
    ["lambda_dry", "density", "heat_capacity", "mu"]
        .into_iter()
        .zip(values)
        .all(|(k, x)| m[k].as_f64().is_some_and(|v| (v - x).abs() < 1e-6))
}
#[derive(Clone, Serialize)]
struct Detail {
    kind: Kind,
    a: Arm,
    b: Arm,
    az: Vec<f64>,
    shape: Option<sections::Shape>,
}
fn detail(p: &Project, c: &Case, q: &Line, mats: &[Value]) -> Result<Detail> {
    use Kind::*;
    ensure!(
        q.kind == Ground || !c.buried(q),
        "Erdreichdetail fehlt / Manca dettaglio del terreno"
    );
    ensure!(
        !q.zones.iter().any(|&i| c
            .model
            .shell
            .boundary
            .unheated
            .contains(&c.model.zones[i].id)),
        "Unbeheizte Zone / Zona non riscaldata"
    );
    let inv = q.kind == Reentrant;
    match q.kind {
        Partition if q.parts.len() == 3 && q.angle.is_some_and(|x| (x - 180.).abs() < 0.01) => {}
        Corner | Reentrant | Partition => ensure!(
            (q.angle.unwrap_or_default() - if inv { 270. } else { 90. }).abs() < 0.01,
            "Winkel prüfen / Verificare angolo"
        ),
        Roof => ensure!(
            c.model.shell.roof(q.floor).is_none(),
            "Dachneigung / Pendenza tetto"
        ),
        Slab => ensure!(
            q.parts.len() == 3,
            "Deckenrand prüfen / Verificare bordo solaio"
        ),
        Ground | Jamb | Head | Sill | Balcony | DoorHead | DoorJamb | Threshold => {}
        _ => bail!("Detailgeometrie fehlt / Manca geometria di dettaglio"),
    }
    ensure!(q.parts.len() >= 2, "Bauteile / Elementi");
    let bearing = |key: &str, arm: &Arm| -> Result<f64> {
        let id = key
            .strip_prefix("W-")
            .context("Wand / Parete")?
            .parse::<u32>()?;
        let mut az = None::<f64>;
        for f in c.model.faces.iter().filter(|f| f.wall == id && f.outside()) {
            let value = f.bearing(p.site.north);
            ensure!(
                az.is_none_or(|a| (a - value).to_radians().cos() > 0.999999),
                "Richtung uneindeutig / Orientamento ambiguo · {key}"
            );
            ensure!(
                c.model.free_depth || (f.thickness - arm.d).abs() <= 0.00051,
                "Planstärke prüfen / Verificare spessore · {key}"
            );
            az = Some(value);
        }
        az.context("Wandrichtung / Orientamento")
    };
    let installed = crate::klimahaus::static137::cladding::Placements::new(c, c.kh_static.as_ref());
    ensure!(
        q.parts.iter().all(|k| installed.get(k).is_none()),
        "Hinterlüfteter Anschluss erfordert eigene Randbedingungen / Condizioni specifiche per nodo ventilato"
    );
    let a = Arm::make(c, &q.parts[0], mats, inv)?;
    let (b, shape) = if matches!(
        q.kind,
        Ground | Jamb | Head | Sill | Balcony | DoorHead | DoorJamb | Threshold
    ) {
        let (b, shape) = sections::profile(c, q, &a, mats)?;
        (b, Some(shape))
    } else {
        (Arm::make(c, &q.parts[1], mats, inv)?, None)
    };
    let mut az = vec![bearing(&q.parts[0], &a)?];
    if matches!(q.kind, Corner | Reentrant) {
        az.push(bearing(&q.parts[1], &b)?);
        ensure!(
            (az[0] - az[1]).to_radians().cos().abs() < 0.0002,
            "Nordrichtung prüfen / Verificare nord"
        );
    }
    if q.kind == Partition {
        let faces = c
            .model
            .faces
            .iter()
            .filter(|f| q.parts[1] == format!("I-{}", f.wall))
            .collect::<Vec<_>>();
        ensure!(
            !faces.is_empty()
                && faces
                    .iter()
                    .all(|f| !f.outside() && (f.thickness - b.d).abs() < 0.00051),
            "Innenwandstärke prüfen / Verificare spessore tramezzo"
        );
        if q.angle.unwrap_or_default() > 179. {
            let k = &q.parts[2];
            let other = bearing(k, &a)?;
            ensure!(
                c.parts.assignments.get(k) == c.parts.assignments.get(&q.parts[0])
                    && (az[0] - other).to_radians().cos().abs() < 0.0002
                    && b.d < a.d,
                "Eckaufbau prüfen / Verificare stratigrafia angolo"
            );
            let origin = glam::DVec2::new(q.a[0], q.a[1]);
            let f = faces
                .iter()
                .find(|f| f.a.v().distance(origin) < 1e-5 || f.b.v().distance(origin) < 1e-5)
                .context("Achse / Asse")?;
            let dir = (f.a.v() + f.b.v() - 2. * origin).normalize();
            ensure!(
                c.model
                    .faces
                    .iter()
                    .filter(|w| w.outside() && *k == format!("W-{}", w.wall))
                    .all(|w| dir.dot(w.outward.v().normalize()) < -0.999999),
                "Innenwandrichtung / Direzione tramezzo"
            );
            az.push(other);
            return Ok(Detail {
                shape: Some(sections::Shape::Return),
                kind: q.kind,
                a,
                b,
                az,
            });
        }
    }
    if let Some(k) = q.parts.get(2) {
        ensure!(
            c.parts.assignments.get(k) == c.parts.assignments.get(&q.parts[0])
                && (bearing(k, &a)? - az[0]).to_radians().cos() > 0.999999,
            "Wandwechsel / Cambio parete"
        );
    }
    Ok(Detail {
        shape,
        kind: q.kind,
        a,
        b,
        az,
    })
}

// Y is up in the solver. Draw vertical sections from top to bottom here,
// then reflect cell rows, coordinates and face numbers together.
fn input(p: &Project, c: &Case, d: &Detail, mats: &[Value]) -> Result<(Value, Vec<usize>)> {
    if let Some(shape) = &d.shape {
        return sections::section(p, c, d, mats, shape);
    }
    let tee = matches!(d.kind, Kind::Partition | Kind::Slab);
    let inv = d.kind == Kind::Reentrant;
    let vertical = matches!(d.kind, Kind::Roof | Kind::Slab);
    let a = &d.a;
    let b = &d.b;
    let step = (1. / c.moisture.nx as f64).clamp(0.02, 0.10);
    let x = a.grid(false, step);
    let y = b.grid(tee, step);
    let nx = x.len() - 1;
    let ny = y.len() - 1;
    let m = &c.moisture;
    ensure!(
        nx * ny
            * (1 + m
                .hours
                .div_ceil(hygro::output_stride(m.hours, m.output_hours, nx * ny)))
            <= 2_000_000,
        "Ausgabe zu groß / Output troppo grande"
    );
    let mut cells = vec![None; nx * ny];
    let mut faces = Vec::new();
    for (j, ys) in y.windows(2).enumerate() {
        let cy = (ys[0] + ys[1]) * 0.5;
        let fin = cy >= 0. && cy < b.d;
        for (i, xs) in x.windows(2).enumerate() {
            let cx = (xs[0] + xs[1]) * 0.5;
            let wall = cx < a.d;
            if !wall && !fin {
                continue;
            }
            let id = nx * (if vertical { ny - 1 - j } else { j }) + i;
            cells[id] = Some(if wall && (tee || !fin || cx / a.d <= cy / b.d) {
                a.at(cx)
            } else {
                b.at(cy)
            });
            let mut face = |f: usize, inside: bool| {
                faces.push((
                    id,
                    if vertical && f >= 2 { 5 - f } else { f },
                    inside != inv,
                ))
            };
            if i == 0 {
                face(0, false)
            }
            if !tee && j == 0 {
                face(2, false)
            }
            if (xs[1] - a.d).abs() < 1e-9 && !fin {
                face(1, true)
            }
            if !wall && (ys[1] - b.d).abs() < 1e-9 {
                face(3, true)
            }
            if tee && !wall && ys[0].abs() < 1e-9 {
                face(2, true)
            }
        }
    }
    let mut y = y;
    if vertical {
        let h = *y.last().unwrap();
        y.reverse();
        for v in &mut y {
            *v = h - *v;
        }
    }
    let used = hygro::compact(&mut cells, mats);
    let mut v = hygro::template(p, c, json!([x, y, [0., 1.]]), json!(cells), used)?;
    v["name"] = json!(format!("{} · {} · {}", p.name, c.name, d.kind.name(false)));
    v["is_3d"] = json!(false);
    v["gravity"] = json!(vertical && m.gravity);
    let defaults = v["boundaries"].clone();
    v["boundaries"] = json!(vec![defaults[2].clone(); 6]);
    let mut inside = vec![];
    for (id, f, warm) in faces {
        let mut bc = defaults[usize::from(warm)].clone();
        if warm {
            inside.push(id);
        }
        let roof = f >= 2 && d.kind == Kind::Roof;
        bc["azimuth"] = json!(if f < 2 {
            d.az[0]
        } else {
            d.az.get(1).copied().unwrap_or(0.)
        });
        bc["tilt"] = json!(if roof { 0. } else { 90. });
        v["overrides"][(id * 6 + f).to_string()] = bc;
    }
    inside.sort_unstable();
    inside.dedup();
    ensure!(!inside.is_empty(), "Innenrand / Bordo interno");
    Ok((v, inside))
}
fn ready(p: &Project, c: &Case) -> Result<()> {
    p.check_weather()?;
    ensure!(p.site.oriented, "Nordrichtung fehlt / Manca nord");
    let m = &c.moisture;
    ensure!(
        m.nx > 0
            && m.hours > 0
            && m.hours <= 24 * 366 * 30
            && m.output_hours > 0
            && m.output_hours <= m.hours
            && (1.0..=60.0).contains(&m.step_min),
        "Laufparameter / Parametri"
    );
    let hours = p
        .weather
        .hours
        .get(m.period_start..m.period_start.saturating_add(m.hours))
        .context("Zeitraum / Periodo")?;
    ensure!(
        hours.iter().all(|h| h.wdr_mm.is_none()
            && h.facade_shortwave_wm2.is_none()
            && h.facade_longwave_loss_wm2.is_none()),
        "Richtungsneutrale Wetterdaten nötig / Servono dati meteo non direzionali"
    );
    Ok(())
}
fn prepare(p: &Project, i: usize, mats: &[Value]) -> Result<(Survey, Vec<Option<Detail>>)> {
    let c = p.cases.get(i).context("Variante")?;
    ensure!(!p.component, "Gebäude erforderlich / Serve un edificio");
    let g = c.junctions().graph;
    let issue = if !g.issues.is_empty() {
        Some("Plan prüfen / Verificare pianta".to_string())
    } else {
        ready(p, c).err().map(|e| e.to_string())
    };
    let mut rows = vec![];
    let mut details = vec![];
    for line in g.lines {
        let result = detail(p, c, &line, mats);
        let standard = result.as_ref().is_ok_and(|d| d.a.standard || d.b.standard);
        let bearings = result.as_ref().map(|d| d.az.clone()).unwrap_or_default();
        let status = match &result {
            Err(e) => Status::Open(e.to_string()),
            Ok(_) if issue.is_some() => Status::Open(issue.clone().unwrap()),
            Ok(_) if standard && !p.sample && !c.model.free_depth => Status::Open(
                "Planaufbau mit Kennlinien zuweisen / Assegnare stratigrafia con curve".into(),
            ),
            Ok(_) => Status::Ready,
        };
        details.push(result.ok());
        rows.push(Row {
            line,
            bearings,
            standard,
            status,
        });
    }
    Ok((
        Survey {
            case: i,
            stamp: stamp(p, i),
            solver: Solver::local().digest,
            weather: String::new(),
            issues: g.issues,
            rows,
        },
        details,
    ))
}
pub fn preview(p: &Project, i: usize) -> Result<Survey> {
    Ok(prepare(p, i, &hygro::CURVES)?.0)
}
fn read(r: hygro::Run, inside: &[usize]) -> Result<Reading> {
    let o = &r.result;
    let first = &o.frames[0];
    let last = o.frames.last().unwrap();
    let mut t = f64::INFINITY;
    let mut rh = -1.;
    let mut peak_hour = 0;
    let mut peak_cell = 0;
    let mut periods: Vec<Period> = Vec::new();
    use chrono::Datelike;
    let month = |date: chrono::DateTime<chrono::Utc>| {
        let t = date - chrono::Duration::seconds(1);
        (t.year(), t.month())
    };
    for states in o.frames.windows(2) {
        let prev = &states[0];
        let frame = &states[1];
        if periods
            .last()
            .is_none_or(|v| month(v.end) != month(frame.time))
        {
            periods.push(Period {
                start: prev.time,
                end: frame.time,
                start_kg: prev.water_kg,
                end_kg: prev.water_kg,
                wetting_kg: 0.,
                drying_kg: 0.,
                peak_rh: 0.,
                min_t: f64::INFINITY,
            });
        }
        let period = periods.last_mut().unwrap();
        let delta = frame.water_kg - prev.water_kg;
        period.wetting_kg += delta.max(0.);
        period.drying_kg += (-delta).max(0.);
        period.end = frame.time;
        period.end_kg = frame.water_kg;
        for &id in inside {
            let f = frame.fields[id]
                .as_ref()
                .context("Randzelle / Cella di bordo")?;
            period.min_t = period.min_t.min(f.t);
            period.peak_rh = period.peak_rh.max(f.rh);
            t = t.min(f.t);
            if f.rh > rh {
                rh = f.rh;
                peak_hour = (frame.time - first.time).num_hours();
                peak_cell = id;
            }
        }
    }
    Ok(Reading {
        periods,
        reused: false,
        input_hash: String::new(),
        stride: (o.frames[1].time - first.time).num_hours(),
        incident_kg: o.boundary_totals.rain_incident,
        run: r.id,
        digest: r.digest,
        cells: first.fields.iter().flatten().count(),
        t,
        rh,
        peak_hour,
        peak_cell,
        delta_kg: last.water_kg - first.water_kg,
        rain_kg: o.boundary_totals.rain_in,
        balance_kg: o.water_balance_kg,
        balance_j: o.heat_balance_j,
        overshoot: o.curve_overshoot_kg_m3,
    })
}
pub fn calculate_one(
    p: &Project,
    i: usize,
    index: usize,
    root: &Path,
    stop: &Cancel,
) -> Result<Reading> {
    let s = calculate_selected(p, i, root, stop, None, Some(index), |_, _| {})?;
    match s
        .rows
        .into_iter()
        .nth(index)
        .context("Anschluss / Nodo")?
        .status
    {
        Status::Done(v) => Ok(v),
        Status::Open(msg) | Status::Failed(msg) => bail!("{msg}"),
        Status::Ready => bail!("Anschluss / Nodo"),
    }
}
pub fn calculate(
    p: &Project,
    i: usize,
    root: &Path,
    stop: &Cancel,
    progress: impl FnMut(usize, usize),
) -> Result<Survey> {
    calculate_revision(p, i, root, stop, None, progress)
}
pub fn calculate_revision(
    p: &Project,
    i: usize,
    root: &Path,
    stop: &Cancel,
    previous: Option<&Survey>,
    progress: impl FnMut(usize, usize),
) -> Result<Survey> {
    calculate_selected(p, i, root, stop, previous, None, progress)
}
pub fn calculate_selected(
    p: &Project,
    i: usize,
    root: &Path,
    stop: &Cancel,
    previous: Option<&Survey>,
    only: Option<usize>,
    mut progress: impl FnMut(usize, usize),
) -> Result<Survey> {
    stop.check()?;
    p.validate()?;
    let mats = &hygro::CURVES[..];
    let (mut s, details) = prepare(p, i, &mats)?;
    let c = &p.cases[i];
    let m = &c.moisture;
    if let Some(selected) = only {
        ensure!(selected < s.rows.len(), "Anschluss / Nodo");
        for (index, row) in s.rows.iter_mut().enumerate() {
            if selected == index || !matches!(row.status, Status::Ready) {
                continue;
            }
            row.status = previous
                .filter(|q| q.case == i && q.stamp == s.stamp)
                .and_then(|q| q.rows.get(index))
                .and_then(Row::reading)
                .cloned()
                .map(Status::Done)
                .unwrap_or_else(|| Status::Open("Nicht ausgewählt / Non selezionato".into()));
        }
        ensure!(
            matches!(s.rows[selected].status, Status::Ready),
            "Anschluss offen / Nodo incompleto"
        );
    }
    let total = s
        .rows
        .iter()
        .filter(|r| matches!(r.status, Status::Ready))
        .count();
    if total == 0 {
        return Ok(s);
    }
    let solver = Solver::local();
    solver.checked()?;
    let csv = p.weather.csv(m.period_start, m.hours)?;
    s.weather = crate::store::hash(&csv);
    let mut reusable = BTreeMap::new();
    if let Some(old) =
        previous.filter(|q| q.case == i && q.solver == s.solver && q.weather == s.weather)
    {
        for r in old.rows.iter().filter_map(Row::reading) {
            if r.input_hash.len() == 64 {
                reusable.insert(&r.input_hash, r);
            }
        }
    }
    let mut cache = BTreeMap::new();
    let mut n = 0;
    for (row, d) in s.rows.iter_mut().zip(details) {
        if !matches!(row.status, Status::Ready) {
            continue;
        }
        stop.check()?;
        let d = d.context("Detail")?;
        n += 1;
        progress(n, total);
        let key = fingerprint(&d);
        let status = cache.entry(key).or_insert_with(|| {
            let result = (|| -> Result<Reading> {
                let (v, inside) = input(p, c, &d, &mats)?;
                let key = crate::store::hash(&serde_json::to_vec_pretty(&v)?);
                if let Some(old) = reusable.get(&key)
                    && let Ok(result) = old.fields(root)
                    && let Ok(bytes) = crate::store::read(&root.join(&old.run).join("run.json"), 1)
                    && let Ok(meta) = serde_json::from_slice::<Value>(&bytes)
                    && meta["format"] == "KIONOV.run/1"
                    && meta["status"] == "complete"
                    && meta["id"] == old.run
                    && meta["solver"] == s.solver
                    && meta["weather_sha256"] == s.weather
                    && meta["message"] == old.digest
                    && meta["input_sha256"] == key
                    && hygro::matches_input(&v, &result.project, "project").is_ok()
                    && result.weather_hours == m.hours
                    && result.frames.last().is_some_and(|f| {
                        f.time == p.weather.hours[m.period_start + m.hours - 1].time
                    })
                {
                    let mut value = read(
                        hygro::Run {
                            id: old.run.clone(),
                            solver: s.solver.clone(),
                            digest: old.digest.clone(),
                            weather_hash: s.weather.clone(),
                            result,
                        },
                        &inside,
                    )?;
                    value.reused = true;
                    value.input_hash = key;
                    return Ok(value);
                }
                let r = hygro::execute(root, &solver, p, c, stop, (v, csv.clone()))?;
                let mut value = read(r, &inside)?;
                value.input_hash = key;
                Ok(value)
            })();
            match result {
                Ok(v) => Status::Done(v),
                Err(e) => Status::Failed(format!("{e:#}").chars().take(640).collect()),
            }
        });
        stop.check()?;
        row.status = status.clone();
    }
    Ok(s)
}

pub fn example(balcony: bool) -> Result<Study> {
    demo(balcony, false)
}
/// Synthetic Plan D02/D03 section with deliberately substituted joint materials.
pub fn installation_example() -> Result<Study> {
    use crate::library::components::Catalogue;
    let mut study = complete_example()?;
    let c = &mut study.project.cases[1];
    let lib = Catalogue::parse(include_bytes!("../../fixtures/Tampere/Bibliothek.json"))
        .map_err(anyhow::Error::msg)?;
    let wall = lib.iter().find(|p| p.part.id == "BP12-A3").context("A3")?;
    let mut parts = c.parts.clone();
    for slot in c
        .model
        .slots()
        .into_iter()
        .filter(|v| v.key.starts_with("W-"))
    {
        parts.set(&slot.key, wall).map_err(anyhow::Error::msg)?;
    }
    c.set_parts(parts)?;
    let h = c.ham_details.as_mut().unwrap();
    h.gap_curve = Some(1);
    h.seal_curve = Some(2);
    c.model.window_details = c
        .model
        .openings()
        .filter(|(_, o)| o.window())
        .map(|(_, o)| {
            (
                o.id,
                Installation {
                    recess: if o.id % 2 == 0 { 145. } else { 125. },
                    frame: 82.,
                    gap: 12.,
                    overlap: 28.,
                    outside: 10.,
                    insulation: 150.,
                    core: 185.,
                    inside: 15.,
                },
            )
        })
        .collect();
    study.validate()?;
    Ok(study)
}
pub fn complete_example() -> Result<Study> {
    demo(false, true)
}
fn demo(balcony: bool, full: bool) -> Result<Study> {
    use crate::library::{components::Catalogue, joints::Body};
    let mut s = if balcony {
        let mut p = Project::new_block("Balkon · Balcone", 5., 4., 3., 1, 2)?;
        p.sample = true;
        p.site = Site::preset("IT");
        p.weather = crate::weather::Weather::example();
        p.weather_site = p.weather_key();
        for c in &mut p.cases {
            c.model.shell.levels = (0..2)
                .map(|i| crate::library::joints::Storey {
                    id: format!("E{i}"),
                    name: format!("E{i}"),
                    z: i as f64 * 3.,
                    clear: 3.,
                    slab: 0.2,
                    outline: vec![[0., 0.], [5., 0.], [5., 4.], [0., 4.]],
                })
                .collect();
            c.model.shell.bodies.push(Body {
                id: "B1".into(),
                kind: "slab".into(),
                name: "Balkon".into(),
                floor: None,
                z: 3.,
                depth: 0.2,
                ring: vec![[1., -1.68], [4., -1.68], [4., 1.], [1., 1.]],
                holes: vec![],
                pitch: 0.,
                normal: [0., 1.],
                ridge: 0.,
                area: 8.04,
            });
        }
        Study::new(p)
    } else {
        Study::sample()
    };
    s.selected = 1;
    let c = &mut s.project.cases[1];
    let lib = Catalogue::parse(include_bytes!("../../fixtures/Tampere/Bibliothek.json"))
        .map_err(anyhow::Error::msg)?;
    let mut b = c.parts.clone();
    for slot in c.model.slots() {
        let id = match slot.key.chars().next().unwrap() {
            'B' => "HAM-B",
            'D' => "H-D",
            'I' if full => "H-I120",
            'R' if full => "H-R",
            _ => continue,
        };
        b.set(
            &slot.key,
            lib.iter()
                .find(|p| p.part.id == id)
                .context("Bibliothek / Libreria")?,
        )
        .map_err(anyhow::Error::msg)?;
    }
    c.set_parts(b)?;
    c.ham_details = Some(Settings {
        windows: !balcony,
        doors: full,
        frame: 0,
        base: !balcony,
        cantilever: balcony,
        ..Default::default()
    });
    s.validate()?;
    Ok(s)
}

pub fn export(s: &Survey, dir: &Path, l: Lang) -> Result<()> {
    let mut w = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    w.write_record([
        l.t("Anschluss", "Nodo"),
        l.t("Ebene", "Piano"),
        l.t("Bauteile", "Elementi"),
        "m",
        "Azimut °",
        l.t("Stand", "Stato"),
        l.t("Hinweis", "Nota"),
        l.t("Min Randzelle °C", "Min cella °C"),
        l.t("Max Randzelle r.F. %", "Max cella UR %"),
        l.t("Spitze h", "Picco h"),
        "Δ g/m",
        l.t("Regen g/m", "Pioggia g/m"),
        l.t("Lauf", "Calcolo"),
        "SHA-256",
        l.t("Ausgabe h", "Intervallo h"),
        l.t("Schlagregen g/m", "Pioggia battente g/m"),
    ])?;
    for q in &s.rows {
        let v = q.reading();
        let msg = match &q.status {
            Status::Failed(e) | Status::Open(e) => e.as_str(),
            _ if matches!(q.line.kind, Kind::Jamb | Kind::Head | Kind::Sill) => l.t(
                "Ersatzrahmen · ohne Glas",
                "Telaio equivalente · senza vetro",
            ),
            _ if matches!(q.line.kind, Kind::DoorHead | Kind::DoorJamb) => l.t(
                "Ersatzrahmen ohne Türblatt",
                "Telaio equivalente senza anta",
            ),
            _ if q.line.kind == Kind::Threshold => l.t(
                "Ersatzschwelle auf Bodenplatte · fester Erdrand",
                "Soglia equivalente su pavimento · terreno costante",
            ),
            _ if q.line.kind == Kind::Roof => l.t(
                "Flachdach · idealisierte Gehrung",
                "Tetto piano · giunto idealizzato",
            ),
            _ if q.line.kind == Kind::Partition && q.bearings.len() == 2 => l.t(
                "Innenwand an einspringender Ecke · zentriert",
                "Tramezzo centrato su angolo rientrante",
            ),
            _ if q.line.kind == Kind::Partition => {
                l.t("Rechtwinkliger T-Stoß", "Giunto a T ortogonale")
            }
            _ if q.line.kind == Kind::Ground => l.t("Fester Erdrand", "Terreno costante"),
            _ if q.line.kind == Kind::Balcony => l.t("Durchgehende Platte", "Soletta continua"),
            _ if q.standard => l.t("Standardwand", "Parete standard"),
            _ => "",
        };
        let num = |f: fn(&Reading) -> f64| v.map(|r| l.num(f(r), 4)).unwrap_or_default();
        w.write_record([
            q.line.kind.name(l == Lang::It).to_owned(),
            q.line.floor.to_string(),
            q.line.parts.join(" / "),
            l.num(q.line.metres, 3),
            q.bearings
                .iter()
                .map(|a| l.num(*a, 2))
                .collect::<Vec<_>>()
                .join(" / "),
            q.state(l).to_string(),
            msg.replace(['\n', '\r'], " "),
            num(|r| r.t),
            num(|r| r.rh),
            v.map(|r| r.peak_hour.to_string()).unwrap_or_default(),
            num(|r| r.delta_kg * 1000.),
            num(|r| r.rain_kg * 1000.),
            v.map(|r| r.run.clone()).unwrap_or_default(),
            v.map(|r| r.digest.clone()).unwrap_or_default(),
            v.filter(|r| r.stride > 0)
                .map(|r| r.stride.to_string())
                .unwrap_or_default(),
            if v.is_some_and(|r| r.stride > 0) {
                num(|r| r.incident_kg * 1000.)
            } else {
                String::new()
            },
        ])?;
    }
    if s.rows
        .iter()
        .filter_map(Row::reading)
        .any(|v| !v.periods.is_empty())
    {
        let mut monthly = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        monthly.write_record([
            "ID",
            l.t("Anschluss", "Nodo"),
            l.t("Bauteile", "Elementi"),
            "UTC 1",
            "UTC 2",
            l.t("Zunahme g/m", "Aumento g/m"),
            l.t("Trocknung g/m", "Asciugatura g/m"),
            "Δ g/m",
            "Σ Δ g/m",
            "Min °C",
            "Max %",
            l.t("Lauf", "Calcolo"),
            l.t("Wiederverwendet", "Riutilizzato"),
        ])?;
        for (i, row) in s.rows.iter().enumerate() {
            if let Some(v) = row.reading() {
                for q in &v.periods {
                    let grams = |n: f64| l.num(n * 1000., 5);
                    monthly.write_record([
                        (i + 1).to_string(),
                        row.line.kind.name(l == Lang::It).to_string(),
                        row.line.parts.join(" / "),
                        q.start.to_rfc3339(),
                        q.end.to_rfc3339(),
                        grams(q.wetting_kg),
                        grams(q.drying_kg),
                        grams(q.delta()),
                        grams(q.end_kg - v.periods[0].start_kg),
                        l.num(q.min_t, 3),
                        l.num(q.peak_rh, 3),
                        v.run.clone(),
                        if v.reused {
                            l.t("Ja", "Sì")
                        } else {
                            l.t("Nein", "No")
                        }
                        .into(),
                    ])?;
                }
            }
        }
        crate::store::write(
            &dir.join(l.t("Wasserbilanz-DE.csv", "Bilancio-idrico-IT.csv")),
            &[&[239u8, 187, 191][..], &monthly.into_inner()?].concat(),
        )?;
    }
    crate::store::write(
        &dir.join(l.t("Anschlussfeuchte-DE.csv", "Umidita-nodi-IT.csv")),
        &[&[239u8, 187, 191][..], &w.into_inner()?].concat(),
    )
}
