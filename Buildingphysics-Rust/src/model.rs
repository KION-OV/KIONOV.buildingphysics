//! Project and analytical geometry. Units in persistent data are SI unless named otherwise.
use crate::{store::hash, weather::Weather};
use anyhow::{Context, Result, bail, ensure};
use glam::DVec2;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA: &str = "KIONOV.buildingphysics/1";
pub const PLAN: &str = "KIONOV.plan Studie 1";
pub const HOF: &str = include_str!("../fixtures/Haus-am-Hof.plan.json");
pub const BANDS: [i32; 7] = [63, 125, 250, 500, 1000, 2000, 4000];
pub const COUNTRIES: [&str; 3] = ["DE", "AT", "IT"];
pub const SUBJECTS: [(&str, &str); 13] = [
    ("Wärmeschutz", "Isolamento termico"),
    ("Wärmebrücken", "Ponti termici"),
    ("Feuchteschutz", "Protezione dall’umidità"),
    ("Energiebedarf", "Fabbisogno energetico"),
    ("Sommerkomfort", "Comfort estivo"),
    (
        "Lüftung und Luftqualität",
        "Ventilazione e qualità dell’aria",
    ),
    ("Tageslicht", "Luce naturale"),
    ("Raumakustik", "Acustica degli ambienti"),
    ("Luftschall", "Rumore aereo"),
    ("Trittschall", "Calpestio"),
    ("Anlagengeräusche", "Rumore degli impianti"),
    ("Außenlärm", "Rumore esterno"),
    ("Fensterprüfung", "Prestazioni delle finestre"),
];

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    De,
    It,
}
impl Lang {
    pub fn t<'a>(self, de: &'a str, it: &'a str) -> &'a str {
        if self == Self::De { de } else { it }
    }
    pub fn pair<'a>(self, pair: (&'a str, &'a str)) -> &'a str {
        self.t(pair.0, pair.1)
    }
    pub fn num(self, n: f64, places: usize) -> String {
        if n.is_finite() {
            format!(
                "{:.*}",
                places,
                if n.abs() < 0.5 * 10f64.powi(-(places as i32)) {
                    0.
                } else {
                    n
                }
            )
            .replace('.', ",")
        } else {
            "–".into()
        }
    }
}
#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}
impl Pt {
    pub fn v(self) -> DVec2 {
        DVec2::new(self.x, self.y)
    }
}
impl From<DVec2> for Pt {
    fn from(p: DVec2) -> Self {
        Self { x: p.x, y: p.y }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Zone {
    pub id: String,
    pub floor: usize,
    pub name: String,
    #[serde(default)]
    pub usage: String,
    pub z: f64,
    pub height: f64,
    pub area: f64,
    pub volume: f64,
    pub contour: Vec<Pt>,
    #[serde(default)]
    pub axes: Vec<Pt>,
    pub inside: bool,
}
impl Zone {
    pub fn outline(&self) -> &[Pt] {
        if self.axes.len() >= 3 {
            &self.axes
        } else {
            &self.contour
        }
    }
    pub fn bounds(&self) -> (DVec2, DVec2) {
        self.outline().iter().fold(
            (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p.v()), hi.max(p.v())),
        )
    }
    pub fn contains(&self, p: DVec2) -> bool {
        let mut inside = false;
        let q = self.outline();
        for i in 0..q.len() {
            let a = q[i].v();
            let b = q[(i + 1) % q.len()].v();
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside
            }
        }
        inside
    }
    pub fn center(&self) -> DVec2 {
        let (l, h) = self.bounds();
        let p = 0.5 * (l + h);
        if self.contains(p) {
            return p;
        }
        for i in 1..16 {
            for j in 1..16 {
                let q = l + (h - l) * DVec2::new(i as f64 / 16., j as f64 / 16.);
                if self.contains(q) {
                    return q;
                }
            }
        }
        p
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Opening {
    pub id: u32,
    pub token: String,
    pub kind: String,
    pub a: Pt,
    pub b: Pt,
    pub sill: f64,
    pub height: f64,
    pub area: f64,
}
impl Opening {
    pub fn width(&self) -> f64 {
        (self.b.v() - self.a.v()).length()
    }
    pub fn window(&self) -> bool {
        self.kind == "window"
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Face {
    pub wall: u32,
    pub token: String,
    pub from: usize,
    pub to: Option<usize>,
    pub a: Pt,
    pub b: Pt,
    pub outward: Pt,
    pub plan_angle_deg: f64,
    pub thickness: f64,
    pub gross: f64,
    pub opaque: f64,
    pub openings: Vec<Opening>,
    #[serde(default)]
    pub azimuth: Option<f64>,
}
#[derive(Clone, Copy, Debug)]
pub struct OpeningSize {
    pub offset: f64,
    pub width: f64,
    pub height: f64,
    pub sill: f64,
}
impl Face {
    pub fn start(&self) -> Pt {
        if (self.a.x, self.a.y) < (self.b.x, self.b.y) {
            self.a
        } else {
            self.b
        }
    }
    fn axis(&self) -> DVec2 {
        (self.a.v() + self.b.v() - 2. * self.start().v()).normalize()
    }
    pub fn offset(&self, o: &Opening) -> f64 {
        let origin = self.start().v();
        let dir = self.axis();
        (o.a.v() - origin)
            .dot(dir)
            .min((o.b.v() - origin).dot(dir))
            .max(0.)
    }
    fn place(&mut self, i: usize, mut op: Opening, g: OpeningSize) -> Result<()> {
        let OpeningSize {
            offset,
            width,
            height,
            sill,
        } = g;
        ensure!(
            (0.05..=100.0).contains(&width)
                && (0.05..=100.).contains(&height)
                && offset >= 0.
                && sill >= 0.
                && sill.is_finite()
                && offset + width <= self.length() + 1e-6,
            "Maße außerhalb des Abschnitts / Misure fuori dal tratto"
        );
        for other in &self.openings {
            let x = self.offset(other);
            ensure!(
                x >= offset + width - 1e-6
                    || x + other.width() <= offset + 1e-6
                    || other.sill >= sill + height - 1e-6
                    || other.sill + other.height <= sill + 1e-6,
                "Öffnungen überlappen / Aperture sovrapposte"
            );
        }
        let axis = self.axis();
        let a = self.start().v() + axis * offset;
        op.a = a.into();
        op.b = (a + axis * width).into();
        op.sill = sill;
        op.height = height;
        op.area = width * height;
        self.opaque -= op.area;
        self.openings.insert(i, op);
        Ok(())
    }
    /// Widest uninterrupted horizontal strip. The user can change all suggested dimensions.
    pub fn window_gap(&self, room_height: f64) -> Option<OpeningSize> {
        if !self.outside() {
            return None;
        }
        let mut ranges = self
            .openings
            .iter()
            .map(|o| {
                let a = self.offset(o);
                (a, a + o.width())
            })
            .collect::<Vec<_>>();
        ranges.sort_by(|a, b| a.0.total_cmp(&b.0));
        ranges.push((self.length(), self.length()));
        let (mut lo, mut gap, mut edge) = (0.0_f64, 0.0_f64, 0.0_f64);
        for (start, end) in ranges {
            if start - edge > gap {
                lo = edge;
                gap = start - edge
            }
            edge = edge.max(end)
        }
        if gap < 0.08 {
            return None;
        }
        let w = (gap * 0.68).min(1.4);
        Some(OpeningSize {
            offset: lo + (gap - w) * 0.5,
            width: w,
            height: (0.50 * room_height).min(1.5),
            sill: (0.30 * room_height).min(0.9),
        })
    }

    pub fn length(&self) -> f64 {
        self.a.v().distance(self.b.v())
    }
    pub fn bearing(&self, north: f64) -> f64 {
        self.azimuth
            .unwrap_or((self.plan_angle_deg - north).rem_euclid(360.))
    }
    pub fn outside(&self) -> bool {
        self.to.is_none()
    }
    pub fn other(&self, i: usize) -> Option<usize> {
        if self.from == i {
            self.to
        } else if self.to == Some(i) {
            Some(self.from)
        } else {
            None
        }
    }
    pub fn contains_zone(&self, i: usize) -> bool {
        self.from == i || self.to == Some(i)
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Deck {
    pub from: usize,
    pub to: Option<usize>,
    pub top: bool,
    pub junction: bool,
    pub area: f64,
}
/// Window installation in Plan's detail units (mm), keyed by opening id.
#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct Installation {
    pub recess:f64, pub frame:f64, pub gap:f64, pub overlap:f64,
    pub outside:f64,pub insulation:f64,pub core:f64,pub inside:f64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Model {
    /// Whitelisted geometry from a Plan revision verified by the local reader.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub cad_source:Option<crate::klimahaus::cad::Source>,
    #[serde(default,skip_serializing_if="std::collections::BTreeMap::is_empty")]
    pub window_details:std::collections::BTreeMap<u32,Installation>,
    #[serde(default,skip_serializing_if="crate::library::joints::Shell::empty")]
    pub shell:crate::library::joints::Shell,
    pub revision: String,
    /// Only locally constructed boxes have free wall depths. CAD dimensions
    /// remain authoritative for all imports, even for an editable variant.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub free_depth: bool,
    pub fingerprint: String,
    pub zones: Vec<Zone>,
    pub faces: Vec<Face>,
    pub horizontal: Vec<Deck>,
    #[serde(default)]
    pub gaps: Vec<serde_json::Value>,
    #[serde(default)]
    pub stale: bool,
    #[serde(default)]
    pub questions: Vec<String>,
}
#[derive(Deserialize)]
struct Analysis {
    schema: String,
    model: Model,
    stale: bool,
    #[serde(default)]
    face_azimuth_deg: Vec<Option<f64>>,
    #[serde(default)]
    open_inputs: Vec<String>,
    #[serde(default)]
    meta: serde_json::Value,
}
/// Interpret known plan input codes only for display. Keep the saved identifiers
/// and any project-specific free text unchanged.
pub(crate) fn question_text(id: &str, l: Lang) -> &str {
    match id {
        "north" => l.t(
            "Nordrichtung vor der Berechnung klären.",
            "Verificare l’orientamento a nord.",
        ),
        "materials" => l.t(
            "Fehlende Bauteilaufbauten ergänzen.",
            "Completare le stratigrafie.",
        ),
        "use" => l.t("Nutzung prüfen.", "Verificare la destinazione d’uso."),
        "gaps" => l.t(
            "Lücken in der Gebäudehülle prüfen.",
            "Controllare le discontinuità nell’involucro.",
        ),
        _ => id,
    }
}

impl Model {
    pub fn from_plan(bytes: &[u8]) -> Result<(Model, String, String, String)> {
        let mut src: Analysis = serde_json::from_slice(bytes).context("KIONOV.plan · JSON")?;
        ensure!(src.schema == PLAN, "KIONOV.plan Studie 1");
        let m = &mut src.model;
        ensure!(
            src.face_azimuth_deg.is_empty() || src.face_azimuth_deg.len() == m.faces.len(),
            "Azimut / azimut"
        );
        for (i, face) in m.faces.iter_mut().enumerate() {
            face.azimuth = src.face_azimuth_deg.get(i).copied().flatten()
        }
        m.free_depth = false;
        m.stale = src.stale;
        m.questions = src.open_inputs;
        m.validate()?;
        let field = |k: &str, d: &str| {
            src.meta
                .get(k)
                .and_then(|v| v.as_str())
                .unwrap_or(d)
                .to_string()
        };
        Ok((
            src.model,
            field("project", "KIONOV.plan"),
            field("uid", &hash(bytes)[..16]),
            field("code", "–"),
        ))
    }
    pub fn validate(&self) -> Result<()> {
        self.check_shell()?;
        let n = self.zones.len();
        ensure!(
            (1..=20000).contains(&n)
                && self.faces.len() <= 250000
                && self.horizontal.len() <= 250000,
            "Modellgröße / dimensione modello"
        );
        ensure!(
            !self.revision.trim().is_empty() && !self.fingerprint.trim().is_empty(),
            "Planrevision / revisione"
        );
        let mut ids = BTreeSet::new();
        for z in &self.zones {
            ensure!(
                ids.insert(&z.id)
                    && !z.id.is_empty()
                    && z.area > 0.
                    && z.height > 0.
                    && z.volume > 0.
                    && z.height <= 500.
                    && z.floor < 10000
                    && z.z.abs() <= 100000.,
                "Zone / zona {}",
                z.id
            );
            let points = z.outline();
            ensure!(
                (3..=20000).contains(&points.len())
                    && points.iter().all(|p| p.v().abs().max_element() <= 1e7),
                "Kontur / contorno {}",
                z.id
            );
            let signed: f64 = (0..points.len())
                .map(|i| points[i].v().perp_dot(points[(i + 1) % points.len()].v()))
                .sum();
            ensure!(signed.abs() > 1e-8, "Kontur / contorno {}", z.id);
        }
        for f in &self.faces {
            ensure!(
                f.from < n
                    && f.to.is_none_or(|k| k < n && k != f.from)
                    && f.length() > 1e-6
                    && f.gross > 0.
                    && f.opaque >= -1e-6
                    && f.thickness > 0.
                    && f.outward.v().length() > 0.9
                    && f.azimuth.is_none_or(|d| (0.0..=360.0).contains(&d)),
                "Fläche / superficie {}",
                f.token
            );
            ensure!(
                (f.opaque + f.openings.iter().map(|o| o.area).sum::<f64>() - f.gross).abs() < 1e-3,
                "Flächenbilanz / bilancio {}",
                f.token
            );
            let axis = (f.b.v() - f.a.v()).normalize();
            let mut seen = BTreeSet::new();
            for o in &f.openings {
                ensure!(
                    seen.insert(o.id)
                        && o.height > 0.
                        && o.width() > 0.
                        && o.sill >= 0.
                        && o.sill + o.height <= self.zones[f.from].height + 1e-4
                        && (o.area - o.width() * o.height).abs() < 1e-3,
                    "Öffnung / apertura {}",
                    o.token
                );
                for p in [o.a, o.b] {
                    let v = p.v() - f.a.v();
                    ensure!(
                        v.dot(axis) >= -1e-4
                            && v.dot(axis) <= f.length() + 1e-4
                            && v.perp_dot(axis).abs() < 1e-3,
                        "Zuordnung / assegnazione {}",
                        o.token
                    )
                }
            }
        }
        for d in &self.horizontal {
            ensure!(
                d.area >= 0. && d.from < n && d.to.is_none_or(|i| i < n && i != d.from),
                "Decke / solaio"
            )
        }
        Ok(())
    }
    pub fn ready(&self) -> Result<()> {
        ensure!(!self.stale, "Planstand veraltet / Revisione superata");
        ensure!(
            self.gaps.is_empty(),
            "Offene Geometrie / Geometria incompleta"
        );
        ensure!(!self.faces.is_empty(), "Keine Wand / Nessuna parete");
        Ok(())
    }
    pub fn openings(&self) -> impl Iterator<Item = (&Face, &Opening)> {
        self.faces
            .iter()
            .flat_map(|f| f.openings.iter().map(move |o| (f, o)))
    }
    pub fn opening(&self, id: u32) -> Option<(&Face, &Opening)> {
        self.openings().find(|(_, o)| o.id == id)
    }
    pub fn wall_stats(&self, id: u32) -> (f64, f64) {
        self.faces
            .iter()
            .filter(|f| f.wall == id && f.outside())
            .fold((0., 0.), |(a, b), f| (a + f.gross, b + f.opaque))
    }
    pub fn resize(&mut self, id: u32, width: f64, sill: f64) -> Result<()> {
        let (f, o) = self.opening(id).context("Öffnung / Apertura")?;
        self.change_opening(
            id,
            OpeningSize {
                offset: f.offset(o),
                width,
                height: o.height,
                sill,
            },
        )
    }
    pub fn change_opening(&mut self, id: u32, size: OpeningSize) -> Result<()> {
        self.change_openings(&BTreeMap::from([(id, size)]), &BTreeMap::new())
    }
    /// Several apertures can move in the same edit. Check the finished
    /// arrangement, even when two windows exchange their positions.
    pub(crate) fn change_openings(
        &mut self,
        sizes: &BTreeMap<u32, OpeningSize>,
        targets: &BTreeMap<u32, usize>,
    ) -> Result<()> {
        let mut draft = self.clone();
        let mut found = BTreeSet::new();
        let mut moved = BTreeMap::new();
        // An exterior wall can serve multiple rooms. Remove transfers
        // before restoring the order of openings that stay in each room.
        for f in &mut draft.faces {
            for i in (0..f.openings.len()).rev() {
                let id = f.openings[i].id;
                if let Some(&ix) = targets.get(&id) {
                    let to = self.faces.get(ix).context("Wand / Parete")?;
                    ensure!(
                        f.outside() && to.outside() && f.wall == to.wall && f.token == to.token
                            && self.zones[f.from].floor == self.zones[to.from].floor,
                        "Wandzuordnung / Parete {id}"
                    );
                    let old = f.openings.remove(i);
                    f.opaque += old.area;
                    ensure!(moved.insert(id, (ix, old)).is_none(), "ID {id}");
                }
            }
        }
        ensure!(moved.len() == targets.len(), "Öffnungen / Aperture");
        for f in &mut draft.faces {
            let mut moving = Vec::new();
            for i in (0..f.openings.len()).rev() {
                let id = f.openings[i].id;
                if let Some(&size) = sizes.get(&id) {
                    let old = f.openings.remove(i);
                    f.opaque += old.area;
                    moving.push((i, old, size));
                    found.insert(id);
                }
            }
            for (i, old, size) in moving.into_iter().rev() {
                f.place(i, old, size)?;
            }
        }
        for (id, (ix, op)) in moved {
            let f = &mut draft.faces[ix];
            let size = sizes.get(&id).context("Maße / Misure")?;
            f.place(f.openings.len(), op, *size)?;
            found.insert(id);
        }
        for id in sizes.keys() {
            ensure!(found.contains(id), "Öffnung / Apertura {id}");
        }
        draft.validate()?;
        *self = draft;
        Ok(())
    }
    pub fn new_window(&mut self, index: usize, id: u32, size: OpeningSize) -> Result<()> {
        ensure!(
            self.opening(id).is_none(),
            "Doppelte Kennung / ID duplicato"
        );
        let mut draft = self.clone();
        let f = draft.faces.get_mut(index).context("Wand / Parete")?;
        ensure!(f.outside(), "Außenwand / Parete esterna");
        f.place(
            f.openings.len(),
            Opening {
                id,
                token: format!("bp/window/{id}"),
                kind: "window".into(),
                a: f.a,
                b: f.b,
                height: 0.,
                sill: 0.,
                area: 0.,
            },
            size,
        )?;
        draft.validate()?;
        *self = draft;
        Ok(())
    }
    pub fn room(width: f64, depth: f64, height: f64) -> Result<Self> {
        ensure!(
            [width, depth, height]
                .iter()
                .all(|x| (1.0..=100.0).contains(x)),
            "Raummaße 1–100 m / Dimensioni 1–100 m"
        );
        let pts = vec![
            Pt { x: 0., y: 0. },
            Pt { x: width, y: 0. },
            Pt { x: width, y: depth },
            Pt { x: 0., y: depth },
        ];
        let z = Zone {
            id: "room/1".into(),
            floor: 0,
            name: "01".into(),
            usage: String::new(),
            z: 0.,
            height,
            area: width * depth,
            volume: width * depth * height,
            inside: true,
            contour: pts.clone(),
            axes: pts.clone(),
        };
        let mut faces = Vec::new();
        for i in 0..4 {
            let a = pts[i];
            let b = pts[(i + 1) % 4];
            let axis = (b.v() - a.v()).normalize();
            let outward = DVec2::new(axis.y, -axis.x);
            let gross = a.v().distance(b.v()) * height;
            let mut f = Face {
                wall: i as u32 + 1,
                token: format!("wall/{}", i + 1),
                from: 0,
                to: None,
                a,
                b,
                outward: outward.into(),
                plan_angle_deg: outward.x.atan2(outward.y).to_degrees().rem_euclid(360.),
                thickness: 0.36,
                gross,
                opaque: gross,
                openings: vec![],
                azimuth: None,
            };
            if i == 2 {
                let w = (width * 0.45).min(2.);
                let h = (height * 0.5).min(1.5);
                let sill = (height * 0.3).min(0.9);
                f.openings.push(Opening {
                    id: 1,
                    token: "opening/1".into(),
                    kind: "window".into(),
                    a: Pt {
                        x: (width - w) * 0.5,
                        y: depth,
                    },
                    b: Pt {
                        x: (width + w) * 0.5,
                        y: depth,
                    },
                    height: h,
                    area: w * h,
                    sill,
                });
                f.opaque -= w * h;
            }
            faces.push(f)
        }
        let horizontal = [true, false]
            .into_iter()
            .map(|top| Deck {
                from: 0,
                to: None,
                top,
                junction: false,
                area: width * depth,
            })
            .collect();
        let m = Self {
            cad_source:None,
            window_details: Default::default(),
            shell:Default::default(),
            revision: "A".into(),
            free_depth: true,
            fingerprint: hash(&serde_json::to_vec(&pts)?),
            zones: vec![z],
            faces,
            horizontal,
            gaps: vec![],
            stale: false,
            questions: vec![],
        };
        m.validate()?;
        Ok(m)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Site {
    pub country: String,
    pub region: String,
    pub city: String,
    pub date: String,
    pub kind: String,
    pub use_case: String,
    pub lat: f64,
    pub lon: f64,
    pub utc_offset: f64,
    pub north: f64,
    pub oriented: bool,
}
impl Site {
    pub fn preset(code: &str) -> Self {
        let (city, lat, lon) = match code {
            "IT" => ("Bolzano", 46.50, 11.35),
            "AT" => ("Wien", 48.21, 16.37),
            _ => ("Berlin", 52.52, 13.405),
        };
        Self {
            country: code.into(),
            region: String::new(),
            city: city.into(),
            date: chrono::Local::now().format("%Y-%m-%d").to_string(),
            kind: "new".into(),
            use_case: "residential".into(),
            lat,
            lon,
            utc_offset: 1.,
            north: 0.,
            oriented: true,
        }
    }
    pub fn key(&self) -> String {
        self.key_at(&crate::rules::pack(self).edition)
    }
    pub fn key_at(&self, edition: &str) -> String {
        crate::store::fingerprint(&(
            edition,
            &self.country,
            &self.region,
            &self.city,
            &self.date,
            &self.kind,
            &self.use_case,
        ))
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            COUNTRIES.contains(&self.country.as_str())
                && (-90.0..=90.0).contains(&self.lat)
                && (-180.0..=180.0).contains(&self.lon)
                && (-14.0..=14.0).contains(&self.utc_offset)
                && self.north.is_finite(),
            "Standort / Sito"
        );
        chrono::NaiveDate::parse_from_str(&self.date, "%Y-%m-%d").context("Datum / Data")?;
        Ok(())
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Note {
    pub source: String,
    pub edition: String,
    pub clause: String,
    pub contact: String,
    pub question: String,
    pub include: bool,
    #[serde(default)]
    pub reference: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Finish {
    pub reflectance: f64,
    pub alpha: [f64; 7],
    pub source: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish: Option<Finish>,
    pub name: String,
    pub mm: f64,
    pub conductivity: f64,
    pub density: f64,
    pub capacity: f64,
    pub mu: f64,
    pub material: Option<usize>,
}
/// One strip aligned across a repeating bay. The two paths are also represented
/// geometrically in the stationary finite-volume model.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Strip {
    pub layer: usize,
    pub fraction: f64,
    pub conductivity: f64,
    pub density: f64,
    pub capacity: f64,
}
impl Default for Strip {
    fn default() -> Self {
        Self {
            layer: 0,
            fraction: 0.15,
            conductivity: 0.13,
            density: 500.,
            capacity: 1600.,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Insert {
    pub label: String,
    pub from_mm: [f64; 3],
    pub to_mm: [f64; 3],
    pub conductivity: f64,
    pub local_3d: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fabric {
    #[serde(default)]
    pub strip: Option<Strip>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_strips: Vec<Strip>,
    #[serde(default)]
    pub edge_auto: bool,
    pub layers: Vec<Layer>,
    pub rsi: f64,
    pub rse: f64,
    pub uw: f64,
    pub ug: f64,
    pub roof_u: f64,
    pub floor_u: f64,
    pub door_u: f64,
    pub inside: f64,
    pub outside: f64,
    pub psi_length: f64,
    pub psi: f64,
    pub chi: f64,
}
impl Default for Fabric {
    fn default() -> Self {
        Self {
            strip: None,
            extra_strips: vec![],
            edge_auto: false,
            layers: vec![
                Layer {
                    origin: None,
                    finish: None,
                    name: "Ziegel / Laterizio".into(),
                    mm: 300.,
                    conductivity: 0.960833,
                    density: 1952.21,
                    capacity: 862.624,
                    mu: 19.368,
                    material: Some(0),
                },
                Layer {
                    origin: None,
                    finish: None,
                    name: "Klimaplatte / Silicato di calcio".into(),
                    mm: 60.,
                    conductivity: 0.06895,
                    density: 270.137,
                    capacity: 1157.88,
                    mu: 3.84795,
                    material: Some(1),
                },
            ],
            rsi: 0.13,
            rse: 0.04,
            uw: 1.3,
            ug: 1.,
            roof_u: 0.20,
            floor_u: 0.32,
            door_u: 1.5,
            inside: 20.,
            outside: -5.,
            psi_length: 0.,
            psi: 0.,
            chi: 0.,
        }
    }
}
impl Fabric {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=32).contains(&self.layers.len())
                && self.rsi > 0.
                && self.rse > 0.
                && self.uw > 0.
                && self.roof_u > 0.
                && self.floor_u > 0.
                && self.door_u > 0.
                && self.psi_length >= 0.,
            "Aufbau / Stratigrafia"
        );
        ensure!(
            self.extra_strips.is_empty() || self.strip.is_some(),
            "Parallelpfade / Percorsi paralleli"
        );
        let mut seen = std::collections::BTreeSet::new();
        for s in self.strips() {
            ensure!(
                s.layer < self.layers.len()
                    && seen.insert(s.layer)
                    && (0.001..=0.999).contains(&s.fraction)
                    && (0.0001..=500.).contains(&s.conductivity)
                    && s.density > 0.
                    && s.capacity > 0.,
                "Parallelpfad / Percorso parallelo"
            )
        }
        for l in &self.layers {
            if let Some(q) = &l.finish {
                ensure!(
                    (0.0..=1.).contains(&q.reflectance)
                        && q.alpha.iter().all(|v| (0.0..=1.).contains(v)),
                    "Oberfläche / Superficie"
                )
            }
            ensure!(
                (0.1..=5000.0).contains(&l.mm)
                    && (0.0001..=500.0).contains(&l.conductivity)
                    && l.density > 0.
                    && l.capacity > 0.
                    && l.mu > 0.
                    && l.material.is_none_or(|i| i < crate::engine::hygro::CURVES.len()),
                "Material / Materiale {}",
                l.name
            )
        }
        Ok(())
    }
    pub fn strips(&self) -> impl Iterator<Item = &Strip> {
        self.strip.iter().chain(&self.extra_strips)
    }
    pub fn strip_at(&self, index: usize) -> Option<&Strip> {
        self.strips().find(|s| s.layer == index)
    }
    pub fn path_u(&self, alternate: bool, extra_r: f64) -> f64 {
        self.u_at(if alternate { 0. } else { 1. }, extra_r)
    }
    fn u_at(&self, position: f64, extra_r: f64) -> f64 {
        1. / (self.rsi
            + self.rse
            + extra_r
            + self
                .layers
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    let k = self
                        .strip_at(i)
                        .filter(|s| position < s.fraction)
                        .map_or(x.conductivity, |s| s.conductivity);
                    x.mm / (1000. * k)
                })
                .sum::<f64>())
    }
    pub fn with_resistance(&self, r: f64) -> f64 {
        if self.strip.is_none() {
            return self.path_u(false, r);
        }
        crate::library::components::path_average(self.strips().map(|s| s.fraction), |pos| {
            self.u_at(pos, r)
        })
    }
    pub fn u(&self) -> f64 {
        self.with_resistance(0.)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Detail {
    #[serde(default)]
    pub refine: bool,
    #[serde(default)]
    pub inserts: Vec<Insert>,
    pub width: f64,
    pub height: f64,
    pub strip_mm: f64,
    pub anchor_mm: f64,
    pub strip_k: f64,
    pub anchor_k: f64,
    pub resolution: usize,
    pub three_d: bool,
    pub end_insulation_mm: f64,
}
impl Default for Detail {
    fn default() -> Self {
        Self {
            refine: false,
            inserts: vec![],
            width: 0.6,
            height: 0.48,
            strip_mm: 60.,
            anchor_mm: 24.,
            strip_k: 0.85,
            anchor_k: 15.,
            resolution: 12,
            three_d: true,
            end_insulation_mm: 0.,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Usage {
    pub heat: f64,
    pub cool: f64,
    pub start_t: f64,
    pub air_change: f64,
    pub night_air: f64,
    /// Optional May–September operation in the hourly air and energy model.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub summer_night_air: bool,
    pub recovery: f64,
    pub occupancy: f64,
    pub watt_per_m2: f64,
    pub capacity: f64,
    pub gain_factor: f64,
    pub shade: f64,
    /// Independent of monthly CasaClima device inputs and the daylight scene.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub summer_shade: bool,
    pub ground: f64,
    pub initial_rh: f64,
    pub start_hour: u32,
    pub end_hour: u32,
    pub free_floating: bool,
}
impl Default for Usage {
    fn default() -> Self {
        Self {
            heat: 20.,
            cool: 26.,
            start_t: 20.,
            air_change: 0.45,
            night_air: 0.,
            summer_night_air: false,
            recovery: 0.,
            occupancy: 1.,
            watt_per_m2: 3.,
            capacity: 150.,
            gain_factor: 0.56,
            shade: 0.,
            summer_shade: false,
            ground: 10.,
            initial_rh: 50.,
            start_hour: 8,
            end_hour: 18,
            free_floating: false,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Optics {
    pub resolution: usize,
    pub sky_lux: f64,
    pub sun_lux: f64,
    pub transmittance: f64,
    pub wall: f64,
    pub ceiling: f64,
    pub floor: f64,
    pub workplane: f64,
    pub hour: f64,
    pub day: u32,
    pub bounces: usize,
    pub rays: usize,
}
impl Default for Optics {
    fn default() -> Self {
        Self {
            resolution: 12,
            sky_lux: 14000.,
            sun_lux: 42000.,
            transmittance: 0.70,
            wall: 0.55,
            ceiling: 0.78,
            floor: 0.24,
            workplane: 0.8,
            hour: 12.,
            day: 172,
            bounces: 3,
            rays: 160,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Acoustics {
    pub absorption: [f64; 7],
    pub ceiling: [f64; 7],
    pub floor: [f64; 7],
    pub glazing: [f64; 7],
    pub partition: [f64; 7],
    pub impact: [f64; 7],
    pub power: [f64; 7],
    pub outside: [f64; 7],
    pub flank_db: f64,
    pub flooring_db: f64,
    pub silencer_db: f64,
    pub lining_db: f64,
    pub glass_db: f64,
    pub ceiling_fraction: f64,
    pub target_s: f64,
    pub source: [f64; 3],
    pub receiver: [f64; 3],
    pub rays: usize,
    pub provenance: String,
    #[serde(default)]
    pub data_hash: String,
    #[serde(default)]
    pub changed: bool,
    #[serde(default)]
    pub present: [bool; 7],
    #[serde(default)]
    pub flank: Option<[f64; 7]>,
    #[serde(default)]
    pub path_delta: [f64; 4],
    #[serde(default)]
    pub structure: [f64; 7],
}
impl Default for Acoustics {
    fn default() -> Self {
        Self {
            absorption: [0.05, 0.07, 0.1, 0.12, 0.12, 0.13, 0.15],
            ceiling: [0.18, 0.37, 0.65, 0.85, 0.9, 0.86, 0.8],
            floor: [0.08, 0.1, 0.13, 0.16, 0.19, 0.23, 0.25],
            glazing: [18., 21., 24., 29., 33., 36., 39.],
            partition: [29., 34., 40., 45., 50., 54., 57.],
            impact: [64., 68., 71., 68., 65., 61., 58.],
            power: [78., 74., 71., 67., 64., 59., 55.],
            outside: [66., 68., 67., 64., 62., 59., 54.],
            flank_db: 55.,
            flooring_db: 0.,
            silencer_db: 0.,
            lining_db: 0.,
            glass_db: 0.,
            ceiling_fraction: 0.,
            target_s: 0.65,
            source: [0.26, 0.32, 0.52],
            receiver: [0.7, 0.62, 0.43],
            rays: 2800,
            data_hash: String::new(),
            changed: false,
            present: [true; 7],
            flank: None,
            path_delta: [0.; 4],
            structure: [22., 28., 30., 34., 38., 43., 47.],
            provenance: "Modellannahme / Ipotesi".into(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Moisture {
    pub initial_rh: f64,
    pub initial_t: f64,
    pub room_rh: f64,
    pub azimuth: f64,
    pub exposure: f64,
    pub deposition: f64,
    pub retained: f64,
    pub output_hours: usize,
    pub step_min: f64,
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    pub three_d: bool,
    pub gravity: bool,
    pub cut: bool,
    pub period_start: usize,
    pub hours: usize,
}
impl Default for Moisture {
    fn default() -> Self {
        Self {
            initial_rh: 70.,
            initial_t: 18.,
            room_rh: 50.,
            azimuth: 270.,
            exposure: 1.,
            deposition: 0.5,
            retained: 0.7,
            output_hours: 3,
            step_min: 30.,
            nx: 12,
            ny: 6,
            nz: 4,
            three_d: false,
            gravity: false,
            cut: false,
            period_start: 0,
            hours: 24,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Case {
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub kh_static:Option<crate::klimahaus::static137::Settings>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub kh:Option<crate::klimahaus::balance::Input>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub ham_details:Option<crate::engine::joint_hygro::Settings>,
    #[serde(default,skip_serializing_if="crate::junctions::Schedule::empty")]
    pub bridges:crate::junctions::Schedule,
    #[serde(default, skip_serializing_if = "crate::parts::Map::is_empty")]
    pub parts: crate::parts::Map,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_default: Option<crate::parts::WallDefault>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalogue: Option<crate::library::Entry>,
    #[serde(default = "one_step", skip_serializing_if = "is_hourly")]
    pub energy_steps: usize,
    pub name: String,
    pub model: Model,
    pub fabric: Fabric,
    pub detail: Detail,
    pub usage: Usage,
    pub optics: Optics,
    pub sound: Acoustics,
    pub moisture: Moisture,
    #[serde(default)]
    pub per_zone: BTreeMap<String, Usage>,
}
fn one_step() -> usize {
    1
}
fn is_hourly(n: &usize) -> bool {
    *n == 1
}
impl Case {
    pub fn new(name: &str, model: Model) -> Self {
        Self {
            kh_static:None,
            kh:None,
            ham_details:None,
            bridges:Default::default(),
            parts: Default::default(),
            section: None,
            wall_default: None,
            catalogue: None,
            energy_steps: 1,
            name: name.into(),
            model,
            fabric: Fabric::default(),
            detail: Detail::default(),
            usage: Usage::default(),
            optics: Optics::default(),
            sound: Acoustics::default(),
            moisture: Moisture::default(),
            per_zone: BTreeMap::new(),
        }
    }
    pub fn finish(&self) -> Option<&Finish> {
        self.fabric.layers.last()?.finish.as_ref()
    }
    pub fn optical_input(&self) -> Optics {
        let mut data = self.optics.clone();
        if let Some(q) = self.finish() {
            data.wall = q.reflectance
        }
        data
    }
    pub fn acoustic_input(&self) -> Acoustics {
        let mut data = self.sound.clone();
        if let Some(alpha) = self
            .active_wall()
            .filter(|_| !self.assigned_walls())
            .and_then(|e| e.materials[3].alpha)
        {
            data.absorption = alpha;
        }
        if let Some(q) = self.finish() {
            data.absorption = q.alpha
        }
        data
    }
    pub fn window_perimeter(&self) -> f64 {
        let mut seen = BTreeSet::new();
        self.model
            .openings()
            .filter(|(f, o)| f.outside() && o.window())
            .map(|(_, o)| 2. * (o.width() + if seen.insert(o.id) { o.height } else { 0. }))
            .sum()
    }
    pub fn edge_length(&self) -> f64 {
        if self.fabric.edge_auto {
            self.window_perimeter()
        } else {
            self.fabric.psi_length
        }
    }
    pub fn usage_for(&self, z: &Zone) -> &Usage {
        self.per_zone.get(&z.id).unwrap_or(&self.usage)
    }
    pub fn validate(&self) -> Result<()> {
        self.model.validate()?;
        self.bridges.check()?;
        self.fabric.validate()?;
        self.verify_parts()?;
        if let Some(e) = &self.catalogue {
            e.check().map_err(anyhow::Error::msg)?;
        }
        ensure!(
            [1, 2, 4, 8].contains(&self.energy_steps),
            "Zeitschritt / Passo temporale"
        );
        ensure!(
            self.detail.inserts.len() <= 40,
            "Max. 40 Einsätze / inserti"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub catalog: BTreeMap<u32, crate::library::Entry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_inputs: Option<serde_json::Value>,
    #[serde(default)]
    pub component: bool,
    pub format: String,
    pub uid: String,
    pub name: String,
    pub sheet: String,
    pub site: Site,
    pub cases: Vec<Case>,
    pub weather: Weather,
    pub weather_site: String,
    pub sample: bool,
    pub notes: BTreeMap<String, BTreeMap<usize, Note>>,
    #[serde(default)]
    pub source: String,
}
impl Project {
    pub fn from_plan(bytes: &[u8]) -> Result<Self> {
        let (model, name, uid, sheet) = Model::from_plan(bytes)?;
        let mut p = Self::from_model(model, &name, &uid, &sheet);
        p.site.oriented = p.cases[0].model.faces.iter().all(|f| f.azimuth.is_some());
        p.source = hash(bytes);
        p.read_catalog(bytes)?;
        crate::plan::apply(&mut p, bytes)?;
        Ok(p)
    }
    pub fn from_model(model: Model, name: &str, uid: &str, sheet: &str) -> Self {
        let mut a = Case::new("A", model);
        a.sound.provenance.clear();
        let mut b = a.clone();
        b.name = "B".into();
        Self {
            catalog: BTreeMap::new(),
            plan_inputs: None,
            component: false,
            format: SCHEMA.into(),
            name: name.into(),
            uid: uid.into(),
            sheet: sheet.into(),
            site: Site::preset("DE"),
            cases: vec![a, b],
            weather: Weather::default(),
            weather_site: String::new(),
            sample: false,
            notes: BTreeMap::new(),
            source: String::new(),
        }
    }
    pub fn sample() -> Self {
        let mut p = Self::from_plan(HOF.as_bytes()).expect("Embedded model");
        p.site = Site::preset("IT");
        p.site.date = "2026-12-12".into();
        p.sample = true;
        p.weather = Weather::example();
        p.weather_site = p.weather_key();
        for c in &mut p.cases {
            c.sound = Acoustics::default()
        }
        let c = &mut p.cases[1];
        c.model.resize(21, 2.2, 0.85).unwrap();
        c.fabric.uw = 1.1;
        c.usage.shade = 0.38;
        c.usage.night_air = 1.5;
        c.sound.ceiling_fraction = 0.6;
        c.sound.glass_db = 4.;
        c.sound.lining_db = 5.;
        c.sound.flooring_db = 8.;
        c.sound.silencer_db = 10.;
        c.detail.end_insulation_mm = 20.;
        p
    }
    pub fn new_room(name: &str, width: f64, depth: f64, height: f64) -> Result<Self> {
        let m = Model::room(width, depth, height)?;
        Ok(Self::from_model(
            m,
            name,
            &format!("BP-{}", chrono::Utc::now().timestamp_micros()),
            "01",
        ))
    }
    /// Rectangular primary model. One window per room, a single shared wall
    /// between neighbours and one storey contact for each pair above one another.
    pub fn new_block(
        name: &str,
        width: f64,
        depth: f64,
        height: f64,
        columns: usize,
        floors: usize,
    ) -> Result<Self> {
        ensure!(
            (1..=16).contains(&columns) && (1..=24).contains(&floors),
            "Raster / Griglia"
        );
        if columns == 1 && floors == 1 {
            return Self::new_room(name, width, depth, height);
        }
        let base = Model::room(width, depth, height)?;
        let mut m = base.clone();
        m.zones.clear();
        m.faces.clear();
        m.horizontal.clear();
        for floor in 0..floors {
            let z = floor as f64 * height;
            for col in 0..columns {
                let id = floor * columns + col;
                let shift = |p: &mut Pt| p.x += col as f64 * width;
                let mut room = base.zones[0].clone();
                room.id = format!("zone/{floor}/{col}");
                room.name = format!("{floor}.{:02}", col + 1);
                room.z = z;
                room.floor = floor;
                room.axes.iter_mut().for_each(shift);
                room.contour.iter_mut().for_each(shift);
                m.zones.push(room);
                for (side, f) in base.faces.iter().enumerate() {
                    if side == 3 && col > 0 {
                        continue;
                    }
                    let mut wall = f.clone();
                    wall.from = id;
                    wall.wall = (id * 4 + side + 1) as u32;
                    wall.token = format!("wall/{}", wall.wall);
                    shift(&mut wall.a);
                    shift(&mut wall.b);
                    if side == 1 && col + 1 < columns {
                        wall.to = Some(id + 1);
                        wall.thickness = 0.18;
                    }
                    for op in &mut wall.openings {
                        op.id = (id + 1) as u32;
                        op.token = format!("opening/{}", op.id);
                        shift(&mut op.a);
                        shift(&mut op.b);
                    }
                    m.faces.push(wall)
                }
                let area = width * depth;
                m.horizontal.push(Deck {
                    from: id,
                    to: (floor + 1 < floors).then_some(id + columns),
                    top: true,
                    junction: false,
                    area,
                });
                if floor == 0 {
                    m.horizontal.push(Deck {
                        from: id,
                        to: None,
                        top: false,
                        junction: false,
                        area,
                    })
                }
            }
        }
        m.fingerprint = crate::store::fingerprint(&(&m.zones, &m.faces, &m.horizontal));
        m.validate()?;
        let p = Self::from_model(
            m,
            name,
            &format!("BP-{}", chrono::Utc::now().timestamp_micros()),
            "01",
        );
        p.validate()?;
        Ok(p)
    }
    pub fn new_detail(name: &str) -> Result<Self> {
        let mut p = Self::new_room(name, 1., 1., 1.)?;
        p.component = true;
        p.sheet = "1 m²".into();
        for c in &mut p.cases {
            let m = &mut c.model;
            m.zones[0].name = "1 m²".into();
            m.zones[0].id = "component/1".into();
            m.faces.truncate(1);
            m.horizontal.clear();
            m.fingerprint = crate::store::fingerprint(&m.faces);
        }
        p.validate()?;
        Ok(p)
    }
    pub fn weather_key(&self) -> String {
        hash(
            &serde_json::to_vec(&(
                &self.site.country,
                &self.site.city,
                self.site.lat,
                self.site.lon,
                &self.weather.digest,
            ))
            .unwrap(),
        )
    }
    pub fn check_weather(&self) -> Result<()> {
        ensure!(
            !self.weather.hours.is_empty(),
            "Wetter-CSV fehlt / Dati meteo mancanti"
        );
        ensure!(
            self.weather_key() == self.weather_site,
            "Wetterzuordnung bestätigen / Confermare il sito dei dati meteo"
        );
        Ok(())
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.format == SCHEMA
                && !self.uid.is_empty()
                && !self.name.trim().is_empty()
                && self.cases.len() >= 2,
            "Projektformat / Formato progetto"
        );
        for e in self.catalog.values() {
            e.check().map_err(anyhow::Error::msg)?;
        }
        self.site.validate()?;
        self.weather.validate()?;
        for c in &self.cases {
            c.validate()?;
            ensure!(
                c.model.zones.iter().map(|z| &z.id).eq(self.cases[0]
                    .model
                    .zones
                    .iter()
                    .map(|z| &z.id)),
                "Zonen der Varianten / Zone delle varianti"
            );
        }
        for map in self.notes.values() {
            ensure!(
                map.keys().all(|i| *i < SUBJECTS.len()),
                "Prüfthema / Ambito"
            )
        }
        Ok(())
    }
    pub fn add_variant(&mut self, source: usize) -> Result<usize> {
        let mut c = self.cases.get(source).context("Variante")?.clone();
        let i = self.cases.len();
        c.name = if i < 26 {
            ((65 + i as u8) as char).to_string()
        } else {
            format!("V{}", i + 1)
        };
        self.cases.push(c);
        Ok(i)
    }
    pub fn import_study(v: &serde_json::Value) -> Result<Self> {
        let mut p = Self::sample();
        let field = |j: &serde_json::Value, k: &str| -> Result<f64> {
            j[k].as_f64().with_context(|| k.to_string())
        };
        match v["format"].as_str() {
            Some("KIONOV.buildingphysics/BZ-Pilot/1") => {
                let c = &v["context"];
                ensure!(
                    c["plan"] == p.uid
                        && c["revision"] == "A"
                        && c["sha256"] == p.cases[0].model.fingerprint
                        && c["opening"] == "item/21"
                        && c["host"] == "item/5"
                        && c["room"] == "room/0/5-6-8-11/1",
                    "Referenz / Riferimento"
                );
                p.cases[1].model.resize(
                    21,
                    field(v, "widthMm")? / 1000.,
                    field(v, "sillMm")? / 1000.,
                )?;
                if let Some(ms) = v["targetMs"].as_f64() {
                    ensure!(ms > 0. && ms <= 30000., "Ziel / Obiettivo");
                    p.cases[1].sound.target_s = ms / 1000.;
                }
                p.site.region = c["region"].as_str().unwrap_or_default().into();
                if p.site.region == "Südtirol / Alto Adige" && c["country"] == "IT" {
                    p.site.region = "Provincia autonoma di Bolzano".to_owned()
                }
                if let Some(t) = c["town"].as_str() {
                    p.site.city = t.into()
                }
                if let Some(t) = c["asOf"].as_str() {
                    p.site.date = t.into()
                }
                if let Some(t) = c["work"].as_str() {
                    p.site.kind = t.into()
                }
                if let Some(t) = c["use"].as_str() {
                    p.site.use_case = t.into()
                }
                if let Some(t) = c["country"].as_str() {
                    p.site.country = t.into()
                }
                if p.site.country == "IT" && p.site.city.contains("Bolzano") {
                    p.weather_site = p.weather_key()
                }
                let key = p.site.key();
                if let Some(notes) = v["notes"].as_object() {
                    for (k, n) in notes {
                        if let Some(i) = k
                            .parse::<usize>()
                            .ok()
                            .or_else(|| crate::rules::IDS.iter().position(|v| *v == k))
                        {
                            if i < SUBJECTS.len() {
                                let read =
                                    |field: &str| n[field].as_str().unwrap_or_default().to_owned();
                                let mut note = Note {
                                    source: read("source"),
                                    edition: read("edition"),
                                    clause: read("clause"),
                                    contact: read("contact"),
                                    question: read("question"),
                                    include: n["include"].as_bool().unwrap_or(false),
                                    reference: read("reference"),
                                };
                                if note.source.is_empty() {
                                    note.source = n
                                        .as_str()
                                        .map(str::to_owned)
                                        .unwrap_or_else(|| n.to_string())
                                }
                                p.notes.entry(key.clone()).or_default().insert(i, note);
                            }
                        }
                    }
                }
            }
            Some("KIONOV.buildingphysics-Studie/1" | "KIONOV.buildingphysics-Studie/2") => {
                ensure!(v["uid"] == p.uid, "Projekt / Progetto");
                let b = &v["b"];
                p.cases[1].model.resize(
                    21,
                    field(b, "width")? / 1000.,
                    field(b, "sill")? / 1000.,
                )?;
                p.cases[1].fabric.uw = field(b, "uw")?;
            }
            _ => bail!("Dateiformat / Formato file"),
        }
        p.source = format!(
            "{} · {}",
            v["format"].as_str().unwrap(),
            hash(&serde_json::to_vec(v)?)
        );
        p.validate()?;
        Ok(p)
    }
}
