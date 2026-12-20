//! Stable project envelope, explicit data dependencies and reusable calculation API.
use crate::{
    engine::{hygro::Solver, *},
    model::*,
    store::*,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::path::Path;
pub const RELEASE: &str = env!("CARGO_PKG_VERSION");
#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Method {
    Heat,
    Bridge,
    Energy,
    Light,
    Sound,
    Hygro,
}
impl Method {
    pub const LOCAL: [Self; 5] = [
        Self::Heat,
        Self::Bridge,
        Self::Energy,
        Self::Light,
        Self::Sound,
    ];
    pub const ALL: [Self; 6] = [
        Self::Heat,
        Self::Bridge,
        Self::Energy,
        Self::Light,
        Self::Sound,
        Self::Hygro,
    ];
    pub fn applies(self, p: &Project) -> bool {
        !p.component || matches!(self, Self::Heat | Self::Bridge | Self::Hygro)
    }
    pub fn version(self) -> &'static str {
        [
            "HT-1.2",
            "FVM-1.3",
            "RC-1.3",
            "DAY-1.1",
            "AC-1.3",
            "HAM-adapter-1.0",
        ][self.index()]
    }
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn zone(self, i: usize) -> usize {
        if matches!(self, Self::Light | Self::Sound) {
            i
        } else {
            0
        }
    }
    pub fn name(self, l: Lang) -> &'static str {
        l.pair(
            [
                SUBJECTS[0],
                SUBJECTS[1],
                SUBJECTS[3],
                SUBJECTS[6],
                ("Akustik", "Acustica"),
                ("Hygrothermik", "Igrotermia"),
            ][self.index()],
        )
    }
    pub fn stamp(self, p: &Project, i: usize, z: usize) -> String {
        self.stamp_for(p, i, z, None)
    }
    fn stamp_for(self, p: &Project, i: usize, z: usize, solver: Option<&str>) -> String {
        let Some(c) = p.cases.get(i) else {
            return String::new();
        };
        // Optical and acoustical surface data have no influence on heat or vapour.
        let mut thermal;
        let f = if matches!(self, Self::Heat | Self::Bridge | Self::Hygro)
            && c.fabric.layers.iter().any(|d| d.finish.is_some())
        {
            thermal = c.fabric.clone();
            for layer in &mut thermal.layers {
                layer.finish = None
            }
            &thermal
        } else {
            &c.fabric
        };
        let content = match self {
            Self::Heat => fingerprint(&(&c.model, f)),
            Self::Bridge => fingerprint(&(
                &f.layers, &f.strip, f.rsi, f.rse, f.inside, f.outside, &c.detail,
            )),
            Self::Energy => fingerprint(&(
                c.energy_steps,
                &c.model,
                &c.usage,
                &c.per_zone,
                &p.weather.digest,
                &p.weather_site,
                (
                    p.site.lat,
                    p.site.lon,
                    p.site.utc_offset,
                    p.site.north,
                    p.site.oriented,
                    p.weather_key(),
                ),
                (
                    if c.assigned_walls() { 0. } else { f.u() },
                    f.uw,
                    f.door_u,
                    f.floor_u,
                    f.roof_u,
                    c.edge_length(),
                    f.psi,
                    f.chi,
                ),
            )),
            Self::Light => fingerprint(&(
                &c.model,
                z,
                c.optical_input(),
                c.finish().map(|q| &q.source),
                c.model.zones.get(z).map(|zone| c.usage_for(zone).shade),
                p.site.north,
                p.site.oriented,
                p.site.lat,
                p.site.lon,
                p.site.utc_offset,
            )),
            Self::Sound => {
                let mut a = c.acoustic_input();
                a.target_s = 0.;
                if let Some(e) = c.active_wall() {
                    fingerprint(&(&c.model, z, &a, e))
                } else {
                    if c.detached_wall() {
                        fingerprint(&(&c.model, z, &a, "no facade R"))
                    } else {
                        fingerprint(&(&c.model, z, &a, c.finish().map(|q| &q.source)))
                    }
                }
            }
            Self::Hygro => fingerprint(&(
                &c.moisture,
                c.detail.width,
                c.detail.height,
                &f.layers,
                &f.strip,
                f.inside,
                &p.weather.digest,
                &p.weather_site,
                p.weather_key(),
                solver
                    .map(str::to_string)
                    .unwrap_or_else(|| Solver::local().digest),
            )),
        };
        let content = if matches!(self, Self::Energy | Self::Heat) && c.bridges.active {
            let current = fingerprint(&(content, &c.bridges, &c.parts));
            if let Some(stamp) = crate::klimahaus::static137::cladding::detail_stamp(c) {
                fingerprint(&(current, stamp))
            } else {
                current
            }
        } else {
            content
        };
        let content = if matches!(self, Self::Energy | Self::Heat)
            && let Some(key) = crate::klimahaus::static137::cladding::thermal_stamp(c)
        {
            fingerprint(&(content, key))
        } else {
            content
        };
        let content = match c.parts_stamp(self) {
            Some(extra) => fingerprint(&("parts/2", content, extra)),
            None => content,
        };
        let content = if matches!(self, Self::Bridge | Self::Hygro) && !f.extra_strips.is_empty() {
            fingerprint(&(content, &f.extra_strips))
        } else {
            content
        };
        // Keep the envelope schema salt stable. Numeric revisions are method-specific.
        const ENGINE_SCHEMA: &str = "0.6.0-alpha.1";
        fingerprint(&(ENGINE_SCHEMA, self.version(), self, content))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "method", content = "values")]
pub enum Output {
    Heat(thermal::Heat),
    Bridge(thermal::Bridge),
    Energy(energy::Energy),
    Light(light::Light),
    Sound(acoustic::Sound),
    Hygro(hygro::Run),
}
impl Output {
    pub fn method(&self) -> Method {
        match self {
            Self::Heat(_) => Method::Heat,
            Self::Bridge(_) => Method::Bridge,
            Self::Energy(_) => Method::Energy,
            Self::Light(_) => Method::Light,
            Self::Sound(_) => Method::Sound,
            Self::Hygro(_) => Method::Hygro,
        }
    }
    pub fn validate(&self) -> Result<()> {
        let map = |m: &light::Map| {
            m.cols > 0 && m.rows > 0 && m.cols.checked_mul(m.rows) == Some(m.values.len())
        };
        let valid = match self {
            Self::Heat(v) => !v.interfaces.is_empty() && v.u > 0.,
            Self::Bridge(v) => {
                let n = v.field.shape();
                n.iter().all(|i| *i > 0)
                    && n.iter().try_fold(1usize, |x, y| x.checked_mul(*y)) == Some(v.field.t.len())
                    && v.field.t.len() == v.field.conductivity.len()
                    && v.field
                        .axes
                        .iter()
                        .all(|axis| axis.windows(2).all(|p| p[1] > p[0]))
                    && v.field.conductivity.iter().all(|k| *k > 0.)
            }
            Self::Light(v) => [&v.direct, &v.total, &v.diffuse, &v.reflected]
                .into_iter()
                .all(|m| map(m) && m.cols == v.total.cols && m.rows == v.total.rows),
            Self::Energy(v) => {
                (1..=24 * 366 * 30).contains(&v.hours)
                    && !v.zones.is_empty()
                    && !v.monthly.is_empty()
                    && v.zones.iter().all(|z| z.len() == v.hours)
                    && v.monthly
                        .iter()
                        .all(|m| m.hours > 0 && m.hours <= 31 * 24 && (1..=12).contains(&m.month))
                    && v.monthly.iter().map(|m| m.hours as usize).sum::<usize>() == v.hours
                    && v.start
                        .checked_add_signed(chrono::Duration::hours(v.hours as i64))
                        .is_some()
            }
            Self::Sound(v) => {
                v.bands.len() == 7 && map(&v.map) && v.bands.iter().all(|q| !q.decay.is_empty())
            }
            Self::Hygro(v) => {
                v.result.verify()?;
                true
            }
        };
        ensure!(valid, "Ergebnis unvollständig / Risultato incompleto");
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    pub version: String,
    pub case: usize,
    pub zone: usize,
    pub stamp: String,
    pub elapsed_ms: u64,
    pub result: Output,
}
pub fn calculate(
    p: &Project,
    i: usize,
    z: usize,
    method: Method,
    root: &Path,
    stop: &Cancel,
) -> Result<Record> {
    ensure!(method.applies(p), "Raum erforderlich / Locale necessario");
    stop.check()?;
    let now = std::time::Instant::now();
    let c = p.cases.get(i).context("Variante")?;
    if method != Method::Light {
        p.check_wall(c)?;
    }
    let stamp = method.stamp(p, i, z);
    let result = match method {
        Method::Heat => Output::Heat(thermal::heat(c)?),
        Method::Bridge => Output::Bridge(thermal::bridge(c, stop)?),
        Method::Energy => Output::Energy(energy::calculate(p, c, stop)?),
        Method::Light => Output::Light(light::calculate(p, c, z, stop)?),
        Method::Sound => Output::Sound(acoustic::calculate(c, z, stop)?),
        Method::Hygro => Output::Hygro(hygro::run(root, &Solver::local(), p, c, stop)?),
    };
    stop.check()?;
    result.validate()?;
    let id = if let Output::Hygro(v) = &result {
        v.id.clone()
    } else {
        unique()
    };
    Ok(Record {
        id,
        version: method.version().into(),
        case: i,
        zone: method.zone(z),
        stamp,
        elapsed_ms: now.elapsed().as_millis() as u64,
        result,
    })
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Study {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<crate::link::Link>,
    pub project: Project,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub dossiers:Vec<crate::expertise::File>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub joint_runs: Vec<joint_hygro::Survey>,
    pub records: Vec<Record>,
    pub lang: Lang,
    pub selected: usize,
    pub zone: usize,
    pub opening: Option<u32>,
}
#[derive(Serialize, Deserialize)]
struct File<T> {
    format: String,
    sha256: String,
    data: T,
}
impl Study {
    pub fn new(project: Project) -> Self {
        let m = &project.cases[0].model;
        let first = m
            .opening(21)
            .or_else(|| m.openings().find(|(f, o)| f.outside() && o.window()));
        let (zone, opening) = first
            .map(|(f, o)| (f.from, Some(o.id)))
            .unwrap_or((0, None));
        Self {
            link: None,
            project,
            lang: Lang::De,
            dossiers:vec![],joint_runs:Vec::new(),
            records: Vec::new(),
            selected: 0,
            zone,
            opening,
        }
    }
    pub fn sample() -> Self {
        Self::new(Project::sample())
    }
    /// Begin a separate project from the current proposal. Old files, calculations
    /// and source identifiers are never rewritten to make a run look new.
    pub fn baseline(&self) -> Self {
        let original = &self.project;
        let mut a = self.case().clone();
        let from = a.name.clone();
        a.name = "A".into();
        let mut b = a.clone();
        b.name = "B".into();
        let project = Project {
            catalog: Default::default(),
            plan_inputs: original.plan_inputs.clone(),
            format: original.format.clone(),
            uid: format!("BP-{}", unique()),
            name: format!(
                "{} · {} {}",
                original.name,
                self.lang.t("Basis", "Base"),
                from
            ),
            sheet: original.sheet.clone(),
            site: original.site.clone(),
            cases: vec![a, b],
            weather: original.weather.clone(),
            weather_site: original.weather_site.clone(),
            sample: original.sample,
            notes: original.notes.clone(),
            source: format!(
                "{} · {} · {} · {}",
                original.source,
                original.uid,
                from,
                fingerprint(self.case())
            ),
            component: original.component,
        };
        Self {
            link: None,
            project,
            lang: self.lang,
            dossiers:vec![],joint_runs:Vec::new(),
            records: vec![],
            selected: 1,
            zone: self.zone,
            opening: self.opening,
        }
    }
    pub fn case(&self) -> &Case {
        &self.project.cases[self.selected]
    }
    pub fn active(&self, method: Method, index: usize, zone: usize) -> Option<&Record> {
        if self.link.as_ref().is_some_and(|l| l.issue.is_some()) || !method.applies(&self.project) {
            return None;
        }
        let r = self.records.iter().rev().find(|a| {
            a.result.method() == method && a.case == index && a.zone == method.zone(zone)
        })?;
        // A recorded result remains viewable on a second platform even if
        // its solver executable is unavailable there. New jobs always use the local pin.
        let solver = if let Output::Hygro(h) = &r.result {
            Some(h.solver.as_str())
        } else {
            None
        };
        (r.version == method.version()
            && method.stamp_for(&self.project, index, zone, solver) == r.stamp)
            .then_some(r)
    }
    pub fn output(&self, method: Method) -> Option<&Output> {
        self.active(method, self.selected, self.zone)
            .map(|r| &r.result)
    }
    pub fn insert(&mut self, record: Record) -> bool {
        let method = record.result.method();
        if record.stamp != method.stamp(&self.project, record.case, record.zone) {
            return false;
        }
        self.records.retain(|r| {
            !(r.case == record.case && r.zone == record.zone && r.result.method() == method)
        });
        self.records.push(record);
        true
    }
    /// The envelope is unchanged when inspecting another wall. Recompute just
    /// its inexpensive temperature profile if a current balance already exists.
    pub fn select_section(&mut self, key: &str) -> Result<()> {
        let i = self.selected;
        let refresh = self.output(Method::Heat).is_some();
        let old = self.case().clone();
        self.project.cases[i].select_part(key)?;
        if refresh {
            match calculate(
                &self.project,
                i,
                self.zone,
                Method::Heat,
                Path::new("."),
                &Cancel::default(),
            ) {
                Ok(record) => {
                    self.insert(record);
                }
                Err(e) => {
                    self.project.cases[i] = old;
                    return Err(e);
                }
            }
        }
        Ok(())
    }
    pub fn preset(&mut self) -> Result<()> {
        self.linked_ok()?;
        let stop = Cancel::default();
        for i in 0..self.project.cases.len() {
            for method in Method::LOCAL {
                if !method.applies(&self.project) {
                    continue;
                }
                let r = calculate(&self.project, i, self.zone, method, Path::new("."), &stop)?;
                self.insert(r);
            }
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<()> {
        self.project.validate()?;
        if let Some(l) = &self.link {
            l.base.validate()?;
            ensure!(l.base.uid == self.project.uid, "Plan-ID");
        }
        ensure!(
            self.selected < self.project.cases.len() && self.zone < self.case().model.zones.len(),
            "Auswahl / Selezione"
        );
        self.validate_joint_runs()?;
        for rec in &self.records {
            ensure!(
                self.project
                    .cases
                    .get(rec.case)
                    .is_some_and(|c| rec.zone < c.model.zones.len())
                    && rec.zone == rec.result.method().zone(rec.zone),
                "Variante / Zona"
            );
            rec.result.validate()?;
            if let Output::Energy(e) = &rec.result {
                ensure!(
                    e.zones.len() == self.project.cases[rec.case].model.zones.len(),
                    "Zone / Zona"
                )
            }
            if let Output::Hygro(r) = &rec.result {
                ensure!(r.result.frames.len() > 0, "Zeitreihe / Sequenza")
            }
        }
        Ok(())
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        ensure!(
            path.extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("kionovbp")),
            ".kionovbp"
        );
        let file = File {
            format: SCHEMA.into(),
            sha256: fingerprint(self),
            data: self,
        };
        atomic_file(path, |out| {
            use std::io::Write;
            let mut buffer = std::io::BufWriter::with_capacity(64 * 1024, &mut *out);
            serde_json::to_writer(&mut buffer, &file)?;
            buffer.flush()?;
            drop(buffer);
            ensure!(
                out.metadata()?.len() <= 512 * 1024 * 1024,
                "Projekt > 512 MiB / Progetto > 512 MiB"
            );
            Ok(())
        })
    }
    /// Verify and migrate the project without reopening a linked drawing.
    pub(crate) fn from_envelope(b: &[u8]) -> Result<Self> {
        let b = b.strip_prefix(&[239, 187, 191]).unwrap_or(b);
        let f: File<Study> = serde_json::from_slice(b)?;
        ensure!(
            f.format == SCHEMA && f.sha256 == fingerprint(&f.data),
            "Prüfsumme / Impronta progetto"
        );
        f.data.validate()?;
        let mut data = f.data;
        data.project.migrate_stacks()?;
        if let Some(link) = &mut data.link {
            link.base.migrate_stacks()?;
        }
        Ok(data)
    }
    pub fn open(path: &Path) -> Result<Self> {
        if crate::link::is_plan(path) {
            return Self::from_cad(path);
        }
        let b = read(path, 512)?;
        let b = b.strip_prefix(&[239, 187, 191]).unwrap_or(&b);
        if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("kionovbp"))
        {
            let mut data = Self::from_envelope(b)?;
            if data.link.is_some() {
                let _ = data.refresh();
            }
            Ok(data)
        } else {
            let v: serde_json::Value = serde_json::from_slice(b)?;
            if v["schema"] == PLAN {
                return Ok(Self::new(Project::from_plan(b)?));
            }
            if v.get("format").is_some() {
                return Ok(Self::new(Project::import_study(&v)?));
            }
            bail!("KIONOV.plan Studie 1 / .kionovbp / Pilot JSON")
        }
    }
}
