//! Independent, revision-bound component studies inside a normal project.
use crate::{
    engine::hygro,
    klimahaus::static137::review::moisture::{Climate, Layer, Month, Section, saturation},
    model::{Case, Lang},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
pub mod convergence;
pub mod dynamic;
mod interface;
pub use dynamic::{Run, Scenario};
pub fn stamp<T: Serialize>(v: &T) -> String {
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(v).unwrap_or_default())
    )
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Material {
    pub name: String,
    pub source: String,
    pub lambda: f64,
    pub mu: f64,
    pub density: f64,
    pub capacity: f64,
    #[serde(default)]
    pub curve: Option<Value>,
}
impl Material {
    pub fn from_curve(v: &Value) -> Self {
        Self {
            name: v["name"].as_str().unwrap_or("Material").into(),
            source: v["source"].as_str().unwrap_or("Hygro3D").into(),
            lambda: v["lambda_dry"].as_f64().unwrap_or_default(),
            mu: v["mu"].as_f64().unwrap_or_default(),
            density: v["density"].as_f64().unwrap_or_default(),
            capacity: v["heat_capacity"].as_f64().unwrap_or_default(),
            curve: Some(v.clone()),
        }
    }
    pub fn matching(&self) -> bool {
        self.curve.as_ref().is_some_and(|v| {
            [
                ("lambda_dry", self.lambda),
                ("mu", self.mu),
                ("density", self.density),
                ("heat_capacity", self.capacity),
            ]
            .iter()
            .all(|(k, x)| v[*k].as_f64().is_some_and(|y| (y - x).abs() < 1e-7))
        })
    }
    pub fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && [self.lambda, self.mu, self.density, self.capacity]
                .iter()
                .all(|v| v.is_finite() && *v > 0.)
    }
    pub fn title(&self, l: Lang) -> &str {
        self.name
            .split_once(" / ")
            .map_or(self.name.as_str(), |v| l.pair(v))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ply {
    pub mat: Material,
    pub mm: f64,
    #[serde(default)]
    pub sd: Option<f64>,
    #[serde(default)]
    pub rib: Option<Material>,
    #[serde(default)]
    pub points: Vec<[f64; 2]>,
}
impl Ply {
    pub fn resistance(&self, rib: bool) -> f64 {
        if self.sd.is_some() {
            return 0.;
        }
        self.mm
            / 1000.
            / if rib {
                self.rib.as_ref().unwrap_or(&self.mat)
            } else {
                &self.mat
            }
            .lambda
    }
    pub fn vapor(&self, rib: bool, rh: f64) -> f64 {
        if let Some(sd) = self.sd {
            if self.points.is_empty() {
                return sd;
            }
            let idx = self.points.partition_point(|p| p[0] < rh);
            if idx == 0 {
                return self.points[0][1];
            }
            if idx >= self.points.len() {
                return self.points[idx - 1][1];
            }
            let [x, a] = self.points[idx - 1];
            let [y, b] = self.points[idx];
            return a + (b - a) * (rh - x) / (y - x);
        }
        self.mm / 1000.
            * if rib {
                self.rib.as_ref().unwrap_or(&self.mat)
            } else {
                &self.mat
            }
            .mu
    }
    pub fn membrane() -> Self {
        Self {
            mat: Material {
                name: "Dampfbremse / Freno al vapore".into(),
                source: "".into(),
                lambda: 1.,
                density: 1.,
                capacity: 1.,
                mu: 1.,
                curve: None,
            },
            mm: 0.,
            sd: Some(10.),
            rib: None,
            points: vec![],
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Assembly {
    pub layers: Vec<Ply>,
    pub rsi: f64,
    pub rse: f64,
    pub pitch: f64,
    pub width: f64,
    pub climate: Climate,
    pub month: usize,
    pub initial_rh: f64,
    pub ventilated: bool,
    #[serde(default)]
    pub cover: String,
}
impl Assembly {
    pub fn from_case(c: &Case) -> Self {
        let f = &c.fabric;
        let mut width = 60.;
        let layers = f
            .layers
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let rib = f.strip_at(i).map(|r| {
                    width = 625. * r.fraction;
                    Material {
                        name: "Parallelpfad / Percorso parallelo".into(),
                        source: "".into(),
                        lambda: r.conductivity,
                        mu: x.mu,
                        density: r.density,
                        capacity: r.capacity,
                        curve: None,
                    }
                });
                Ply {
                    mat: Material {
                        name: x.name.clone(),
                        source: x.origin.clone().unwrap_or_default(),
                        lambda: x.conductivity,
                        mu: x.mu,
                        density: x.density,
                        capacity: x.capacity,
                        curve: hygro::curve_for(x).map(|i| hygro::CURVES[i].clone()),
                    },
                    mm: x.mm,
                    sd: None,
                    rib,
                    points: vec![],
                }
            })
            .collect();
        Self {
            layers,
            rsi: f.rsi,
            rse: f.rse,
            pitch: 625.,
            width,
            climate: Climate {
                ti: f.inside,
                te: f.outside,
                rh_i: c.moisture.room_rh,
                rh_e: 80.,
            },
            month: 1,
            initial_rh: c.moisture.initial_rh,
            ventilated: false,
            cover: String::new(),
        }
    }
    pub fn fraction(&self) -> f64 {
        if self.layers.iter().any(|p| p.rib.is_some()) {
            self.width / self.pitch
        } else {
            0.
        }
    }
    pub fn u(&self) -> f64 {
        let f = self.fraction();
        let u = |r| {
            1. / (self.rsi + self.rse + self.layers.iter().map(|p| p.resistance(r)).sum::<f64>())
        };
        (1. - f) * u(false) + f * u(true)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=32).contains(&self.layers.len())
                && self.layers.iter().any(|p| p.sd.is_none())
                && self.width > 0.
                && self.width < self.pitch
                && self.pitch <= 10000.
                && (0.001..=2.).contains(&self.rsi)
                && (0.001..=2.).contains(&self.rse)
                && (1..=12).contains(&self.month)
                && self.climate.valid()
                && (0.1..=99.99).contains(&self.initial_rh),
            "Aufbau oder Klima prüfen / Verificare stratigrafia e clima"
        );
        for p in &self.layers {
            ensure!(
                p.mat.valid() && p.rib.as_ref().is_none_or(Material::valid),
                "Material · {}",
                p.mat.name
            );
            if let Some(sd) = p.sd {
                ensure!(
                    (0.0001..=100000.).contains(&sd)
                        && p.rib.is_none()
                        && (p.points.is_empty()
                            || p.points.len() >= 2
                                && p.points.windows(2).all(|a| a[0][0] < a[1][0])
                                && p.points.iter().all(|[x, y]| (0.0..=100.).contains(x)
                                    && (0.0001..=100000.).contains(y))),
                    "sd / RH · {}",
                    p.mat.name
                )
            } else {
                ensure!(
                    (0.001..=5000.).contains(&p.mm) && p.points.is_empty(),
                    "mm · {}",
                    p.mat.name
                )
            }
        }
        Ok(())
    }
    pub fn profile(&self, climate: Climate, month: usize, rib: bool) -> Result<(Section, Month)> {
        self.validate()?;
        let mut rh = vec![50.; self.layers.len()];
        for _ in 0..80 {
            let mut layers = Vec::new();
            for (i, p) in self.layers.iter().enumerate() {
                let mat = if rib {
                    p.rib.as_ref().unwrap_or(&p.mat)
                } else {
                    &p.mat
                };
                let mm = if p.sd.is_some() { 1. } else { p.mm };
                layers.push(Layer {
                    name: mat.name.clone(),
                    material: mat.source.clone(),
                    lambda: if p.sd.is_some() { 1. } else { mat.lambda },
                    mm,
                    mu: p.vapor(rib, rh[i]) * 1000. / mm,
                });
            }
            let mut s = Section::new(1., self.rsi, self.rse, layers).context("Glaser · R / sd")?;
            // Pure membranes contribute sd, but neither depth nor heat resistance.
            for n in &mut s.nodes {
                let k = self.layers[..n.layer]
                    .iter()
                    .filter(|p| p.sd.is_some())
                    .count() as f64;
                n.mm -= k;
                n.r -= 0.001 * k;
            }
            let m = s.dry_month(month, climate).context("Klima / Clima")?;
            let mut error = 0_f64;
            for (i, n) in s.nodes.iter().enumerate().skip(1) {
                let j = n.layer - 1;
                if !self.layers[j].points.is_empty() {
                    let h = |k: usize| 100. * m.pressure[k] / saturation(m.temperature[k]);
                    let next = (0.5 * (h(i - 1) + h(i))).clamp(0., 100.);
                    error = error.max((next - rh[j]).abs());
                    rh[j] = 0.5 * (next + rh[j]);
                }
            }
            if error < 0.0001 {
                return Ok((s, m));
            }
        }
        anyhow::bail!("sd-Kurve konvergiert nicht / Curva sd non convergente")
    }
    pub fn variable(&self) -> bool {
        self.layers.iter().any(|p| !p.points.is_empty())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct File {
    pub title: String,
    pub site: String,
    pub author: String,
    pub client: String,
    pub date: String,
    pub comments: [String; 2],
    pub source: String,
    pub revision: String,
    pub assembly: Assembly,
    #[serde(default)]
    pub library: Vec<Material>,
    #[serde(default)]
    pub scenarios: Vec<Scenario>,
    #[serde(default)]
    pub runs: Vec<Run>,
}
impl File {
    pub fn new(c: &Case, name: &str) -> Self {
        let assembly = Assembly::from_case(c);
        Self {
            title: name.into(),
            site: String::new(),
            author: String::new(),
            client: String::new(),
            date: chrono::Local::now().format("%d.%m.%Y").to_string(),
            comments: Default::default(),
            source: stamp(&assembly),
            revision: c.name.clone(),
            assembly,
            library: vec![],
            scenarios: vec![],
            runs: vec![],
        }
    }
    pub fn current(&self) -> bool {
        !self.runs.is_empty()
            && self.runs.len() == self.scenarios.len()
            && self
                .runs
                .iter()
                .zip(&self.scenarios)
                .all(|(r, s)| r.key == stamp(&(&self.assembly, s)))
    }
    pub fn critical(&self) -> Result<(Section, Month, String)> {
        let a = &self.assembly;
        let (s, m) = a.profile(a.climate, a.month, false)?;
        let mut best = (s, m, String::new());
        if self.current() {
            let mut smallest = f64::INFINITY;
            let mut mass = -1.;
            for run in &self.runs {
                for (id, b) in &run.climates {
                    let (s, m) = a.profile(*b, id.get(5..7).context("YYYY-MM")?.parse()?, false)?;
                    let score = m
                        .temperature
                        .iter()
                        .zip(&m.pressure)
                        .map(|(&t, p)| saturation(t) - p)
                        .fold(f64::INFINITY, f64::min);
                    if m.total > mass || m.total == mass && score < smallest {
                        mass = m.total;
                        smallest = score;
                        best = (s, m, format!("{} · {}", run.name, id))
                    }
                }
            }
        }
        Ok(best)
    }
}

pub fn batch() -> Result<()> {
    let mut args = std::env::args_os().skip(2);
    let input = PathBuf::from(args.next().context("JSON")?);
    let target = PathBuf::from(args.next().context("Output")?);
    if std::env::args_os().nth(1).unwrap() == "--expertise-check" {
        let mut study = crate::study::Study::open(&input)?;
        let hours = args
            .next()
            .context("h")?
            .to_string_lossy()
            .parse::<usize>()?;
        let i = study.selected;
        let f = study.dossiers.get_mut(i).context("Bauteil / Elemento")?;
        ensure!(f.current(), "Neu berechnen / Ricalcolare");
        std::fs::create_dir(&target)?;
        for (r, s) in f.runs.iter_mut().zip(&f.scenarios) {
            *r = dynamic::check(&f.assembly, s, r.clone(), hours, &Default::default())?;
        }
        let path = target.join("Bauteil.kionovbp");
        study.save(&path)?;
        return crate::study::Study::open(&path)?.dossiers[i].export(&target);
    }
    if std::env::args_os().nth(1).unwrap() == "--expertise-export" {
        let s = crate::study::Study::open(&input)?;
        let f = s.dossiers.get(s.selected).context("Bauteil / Elemento")?;
        std::fs::create_dir(&target)?;
        return f.export(&target);
    }
    let collect = std::env::args_os().nth(1).unwrap() == "--expertise-collect";
    let mut f: File = serde_json::from_slice(&std::fs::read(input)?)?;
    f.assembly.validate()?;
    std::fs::create_dir(&target)?;
    f.runs.clear();
    for (i, s) in f.scenarios.iter().enumerate() {
        let r = if collect {
            let part = crate::study::Study::open(Path::new(&args.next().context("*.kionovbp")?))?;
            let r = part
                .dossiers
                .first()
                .and_then(|f| f.runs.first())
                .context("Run")?
                .clone();
            ensure!(
                r.key == stamp(&(&f.assembly, s)),
                "Variante / Variante · {}",
                i + 1
            );
            r
        } else {
            dynamic::solve(&f.assembly, s, &Default::default())?
        };
        std::fs::write(target.join(format!("{i}.json")), serde_json::to_vec(&r)?)?;
        f.runs.push(r);
    }
    save_case(f, &target)
}
pub fn save_case(mut f: File, target: &Path) -> Result<()> {
    use crate::study::Study;
    let mut study = Study::new(crate::model::Project::new_detail(&f.title)?);
    // The ordinary heat page can only represent a finite thickness. Project
    // ideal films there as 0.1 mm at high conductivity, preserving sd.
    for case in &mut study.project.cases {
        let a = &f.assembly;
        let mut fabric = case.fabric.clone();
        fabric.rsi = a.rsi;
        fabric.rse = a.rse;
        fabric.inside = a.climate.ti;
        fabric.outside = a.climate.te;
        fabric.layers.clear();
        fabric.strip = None;
        fabric.extra_strips.clear();
        for (i, p) in a.layers.iter().enumerate() {
            let film = p.sd.is_some();
            let mat = &p.mat;
            fabric.layers.push(crate::model::Layer {
                name: mat.name.clone(),
                mm: if film { 0.1 } else { p.mm },
                conductivity: if film { 500. } else { mat.lambda },
                mu: if film {
                    p.vapor(false, 50.) * 10000.
                } else {
                    mat.mu
                },
                density: mat.density,
                capacity: mat.capacity,
                material: None,
                finish: None,
                origin: Some(mat.source.clone()),
            });
            if let Some(q) = &p.rib {
                let strip = crate::model::Strip {
                    layer: i,
                    fraction: a.fraction(),
                    conductivity: q.lambda,
                    density: q.density,
                    capacity: q.capacity,
                };
                if fabric.strip.is_none() {
                    fabric.strip = Some(strip)
                } else {
                    fabric.extra_strips.push(strip)
                }
            }
        }
        fabric.validate()?;
        case.fabric = fabric;
        case.moisture.room_rh = a.climate.rh_i;
        case.moisture.initial_rh = a.initial_rh;
    }
    f.source = stamp(&Assembly::from_case(study.case()));
    study.dossiers = vec![f];
    let path = target.join("Bauteil.kionovbp");
    study.save(&path)?;
    let s = Study::open(&path)?;
    s.dossiers[0].export(target)
}
impl File {
    pub fn export(&self, target: &Path) -> Result<()> {
        self.assembly.validate()?;
        ensure!(!self.title.trim().is_empty(), "Titel / Titolo");
        ensure!(
            self.scenarios.is_empty() && self.runs.is_empty() || self.current(),
            "Szenarien neu berechnen / Ricalcolare gli scenari"
        );
        for (r, s) in self.runs.iter().zip(&self.scenarios) {
            ensure!(
                r.sources == s.sources()?
                    && r.worker == crate::store::file_hash(&hygro::Solver::local().checked()?)?,
                "CSV / Solver · {}",
                s.name
            );
        }
        let de = crate::pdf::expertise::report(self, Lang::De)?;
        let it = crate::pdf::expertise::report(self, Lang::It)?;
        for (name, data) in [
            ("Gutachten-DE.pdf", de),
            ("Perizia-IT.pdf", it),
            ("Bauteil.json", serde_json::to_vec_pretty(self)?),
        ] {
            let mut out = std::fs::File::create_new(target.join(name))?;
            std::io::Write::write_all(&mut out, &data)?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> File {
        let study = crate::study::Study::sample();
        let mut f = File::new(study.case(), "Test");
        let a = &mut f.assembly;
        let mut p = Ply::membrane();
        p.sd = None;
        p.mm = 100.;
        p.mat.lambda = 0.1;
        p.mat.mu = 10.;
        p.mat.name = "Holz / Legno".into();
        let mut r = p.mat.clone();
        r.lambda = 0.2;
        p.rib = Some(r);
        a.layers = vec![p, Ply::membrane()];
        a.width = 50.;
        a.pitch = 500.;
        a.rsi = 0.1;
        a.rse = 0.1;
        a.climate = Climate {
            te: 0.,
            ti: 20.,
            rh_e: 80.,
            rh_i: 50.,
        };
        f
    }
    #[test]
    fn membrane_and_paths() -> Result<()> {
        let f = example();
        let a = &f.assembly;
        assert!((a.u() - (0.9 / 1.2 + 0.1 / 0.7)).abs() < 1e-10);
        let (s, m) = a.profile(a.climate, 1, false)?;
        let n = s.nodes.last().unwrap();
        assert!(
            (n.mm - 100.).abs() < 1e-10 && (n.sd - 11.).abs() < 1e-10 && (n.r - 1.1).abs() < 1e-9
        );
        assert!((m.temperature[0] - 20. / 12.).abs() < 1e-8);
        Ok(())
    }
    #[test]
    fn variable_sd_is_bound_to_humidity() -> Result<()> {
        let mut a = example().assembly;
        a.layers[1].points = vec![[20., 20.], [80., 2.]];
        assert_eq!(a.layers[1].vapor(false, 50.), 11.);
        a.profile(a.climate, 1, false)?;
        a.layers[1].points.reverse();
        assert!(a.validate().is_err());
        Ok(())
    }
    #[test]
    fn both_reports_and_roundtrip() -> Result<()> {
        let mut s = crate::study::Study::sample();
        s.dossiers.push(example());
        let path = std::env::temp_dir().join(format!("{}.kionovbp", crate::store::unique()));
        s.save(&path)?;
        let mut f = crate::study::Study::open(&path)?.dossiers.remove(0);
        std::fs::remove_file(path)?;
        for l in [Lang::De, Lang::It] {
            let bytes = crate::pdf::expertise::report(&f, l)?;
            assert_eq!(lopdf::Document::load_mem(&bytes)?.get_pages().len(), 3);
        }
        f.scenarios.push(Scenario::default());
        assert!(f.export(&std::env::temp_dir()).is_err());
        Ok(())
    }
}
