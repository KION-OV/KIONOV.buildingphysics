//! Optional storey metadata from a saved KIONOV.plan revision or JSON. Only the
//! building geometry survives. All CAD items are rebuilt from the current
//! case, including window changes. Incoming JSON never supplies item IDs.
use super::*;
use anyhow::bail;
use glam::DVec2;
use serde::Deserialize;
use serde_json::{Value, json};
use views::native::{Drawing, point};
pub mod handback;
pub mod series;
mod slopes;

/// Write to an independent working folder. The official evidence inventory
/// and previously prepared documents must remain unchanged after editing.
pub fn working(s: &Study, code: &str, dir: &Path, l: Lang) -> Result<std::path::PathBuf> {
    s.linked_ok()?;
    let c = s.case();
    let mut inv = derive(&s.project, c)?;
    ensure!(
        code.starts_with("KH-") && code.bytes().all(|v| v.is_ascii_alphanumeric() || v == b'-'),
        "Plan-ID"
    );
    fs::create_dir_all(dir.parent().context("Plan")?)?;
    fs::create_dir(dir)?;
    if inv
        .floors
        .keys()
        .any(|floor| format!("KH-02-{floor}") == code)
    {
        let measured = if inv.exterior.is_some() {
            geometry::measured_model(c)?
        } else {
            None
        };
        emit(
            dir,
            &s.project,
            c,
            measured.as_ref().unwrap_or(&c.model),
            &mut inv,
            Some((s.selected, l)),
        )?;
    } else if let Some(floor) = inv
        .floors
        .keys()
        .copied()
        .find(|f| format!("KH-03-{f}") == code)
    {
        let cfg = static137::Settings::for_case(&s.project, c);
        takeoff::Floor::make(&inv, floor, cfg.surfaces_confirmed).drawing(dir)?;
    } else if code.starts_with("KH-00-") {
        let cfg = static137::Settings::for_case(&s.project, c);
        let areas = takeoff::Sheets::new(&inv, cfg.surfaces_confirmed)?;
        let phases = super::phase::sheets(&s.project, c, &cfg, &inv, l)?;
        submission::Set::new(&inv, &areas, &s.project.name, l, &cfg, c, &phases)
            .pages
            .iter()
            .find(|p| p.code == code)
            .context("Einreichplan / Tavola di progetto")?
            .drawing(dir)?;
    } else if code.starts_with("KH-03-V") {
        let cfg = static137::Settings::for_case(&s.project, c);
        let areas = takeoff::Sheets::new(&inv, cfg.surfaces_confirmed)?;
        areas
            .volumes
            .iter()
            .find(|p| p.code == code)
            .context("Volumen / Volume")?
            .drawing(dir)?;
    } else if code.starts_with(aid::CODE) {
        let cfg = static137::Settings::for_case(&s.project, c);
        let areas = takeoff::Sheets::new(&inv, cfg.surfaces_confirmed)?;
        aid::Aid::derive(&s.project, c, &cfg, &inv, &areas, l)
            .pages
            .iter()
            .find(|p| p.code == code)
            .context("Zeichenhilfe / Guida DXF")?
            .drawing(dir, l)?;
    } else if code.starts_with("KH-06-") {
        let shell = takeoff::envelope::Schedule::derive(&inv)?;
        let pages = takeoff::envelope::pages(&inv, &shell);
        pages
            .iter()
            .find(|p| p.code == code)
            .context("Hüllflächen / Involucro")?
            .drawing(dir)?;
    } else if nature::Subject::supplement(code) {
        let sheets = nature::derive(&s.project, c, &inv, l)?;
        let sheet = sheets
            .iter()
            .find(|s| s.code == code)
            .context("Zusatzplan / Tavola integrativa")?;
        if sheet.subject == nature::Subject::Parcel {
            handback::parcel::working(dir, s, &inv, sheet, l)?;
        } else {
            nature::drawing(dir, sheet)?;
        }
    } else if let Some(view) = inv.views.iter().find(|q| q.code == code) {
        views::files(dir, code, &view.shapes.iter().collect::<Vec<_>>())?;
    } else {
        let schedule = details::derive(s, s.selected, &inv, l);
        let shapes = schedule
            .positions
            .iter()
            .find(|q| q.code == code)
            .map(|q| &q.shapes)
            .or_else(|| {
                schedule
                    .details
                    .iter()
                    .find(|q| q.code == code)
                    .map(|q| &q.shapes)
            })
            .filter(|q| !q.is_empty())
            .context("Zeichnung nicht verfügbar / Tavola non disponibile")?;
        views::files(dir, code, &shapes.iter().collect::<Vec<_>>())?;
    }
    let file = dir.join("KIONOV.plan").join(format!("{code}.json"));
    ensure!(file.is_file(), "KIONOV.plan · {code}");
    Ok(file)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Source {
    pub uid: String,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<crate::plan::Revision>,
    house: House,
    #[serde(default, skip_serializing_if = "phase::Baseline::empty")]
    pub(super) phases: phase::Baseline,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct House {
    #[serde(default)]
    datum: Datum,
    levels: Vec<Level>,
    roof: Plate,
    #[serde(default)]
    stairs: Vec<Stair>,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Datum {
    ground: usize,
    offset: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Level {
    clear: f64,
    plate: Plate,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Plate {
    outline: Vec<Pt>,
    slab: f64,
    finish: f64,
    top: f64,
    screed: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Stair {
    lower: usize,
    start: Pt,
    end: Pt,
    rises: usize,
    covered: usize,
    width: f64,
    margin: f64,
}

fn bounds(a: DVec2, b: DVec2) -> [Pt; 4] {
    let (lo, hi) = (a.min(b), a.max(b));
    [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)].map(Into::into)
}
fn matches_ring(a: &[Pt], b: &[[f64; 2]]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(&x, &y)| point(x).v().distance(DVec2::from(y)) < 1e-6)
}
impl Plate {
    fn valid(&self, roof: bool) -> bool {
        let impact = self.finish - self.top - self.screed;
        (3..=256).contains(&self.outline.len())
            && self
                .outline
                .iter()
                .all(|p| p.v().abs().max_element() <= 100000.)
            && area(&self.outline) > 0.001
            && (0.12..=0.35).contains(&self.slab)
            && (if roof {
                self.finish == 0. && self.screed == 0. && self.top == 0.
            } else {
                (0.005..=0.035).contains(&self.top)
                    && (0.035..=0.1).contains(&self.screed)
                    && (0.0099999..=0.1000001).contains(&impact)
            })
    }
}
impl Stair {
    fn step(&self) -> DVec2 {
        (self.end.v() - self.start.v()) / (self.rises - 1) as f64
    }
    fn cut(&self) -> [Pt; 4] {
        let width = self.step().normalize().perp() * (self.width * 0.5 + self.margin);
        bounds(
            self.start.v() + self.step() * self.covered as f64 - width,
            self.end.v() + width,
        )
    }
    fn valid(&self, h: &House) -> bool {
        if self.lower >= h.levels.len().saturating_sub(1)
            || !(3..=48).contains(&self.rises)
            || self.covered > self.rises - 2
            || !(0.4..=4.).contains(&self.width)
            || !(0.0..=0.4).contains(&self.margin)
        {
            return false;
        }
        let delta = self.end.v() - self.start.v();
        let lower = h.levels[self.lower].clear;
        let above = &h.levels[self.lower + 1].plate;
        let rise = (lower + above.slab + above.finish) / self.rises as f64;
        delta.abs().min_element() < 1e-8
            && (0.5..=24.).contains(&delta.length())
            && (0.04..=1.5).contains(&self.step().length())
            && (0.03..=1.5).contains(&rise)
            && lower > rise * self.covered as f64
            && [self.start, self.end]
                .iter()
                .all(|p| p.v().abs().max_element() <= 100000.)
    }
}
fn pilot() -> Source {
    serde_json::from_slice(include_bytes!("../../fixtures/Haus-am-Hof-Geschosse.json"))
        .expect("Pilot CAD")
}
#[derive(Deserialize)]
struct Book {
    meta: Meta,
    house: House,
    #[serde(default)]
    phases: Value,
}
#[derive(Deserialize)]
struct Meta {
    uid: String,
}

impl Source {
    fn from_book(
        book: Book,
        sha256: String,
        revision: Option<crate::plan::Revision>,
    ) -> Result<Self> {
        Ok(Self {
            uid: book.meta.uid,
            sha256,
            revision,
            phases: phase::Baseline::parse(&book.phases)?,
            house: book.house,
        })
    }

    /// The installed reader has verified the header and revision. A drawing
    /// without a house can still be opened as an individual floor.
    pub(crate) fn from_checked_book(
        book: &Value,
        digest: &str,
        revision: Option<crate::plan::Revision>,
    ) -> Option<Self> {
        Self::from_book(Book::deserialize(book).ok()?, digest.into(), revision).ok()
    }

    pub fn from_file(path: &Path, p: &Project, c: &Case) -> Result<Self> {
        let src = Self::read(path, p)?;
        src.check(p, c)?;
        Ok(src)
    }

    fn read(path: &Path, p: &Project) -> Result<Self> {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("kplan"))
        {
            let expected=crate::plan::Revision::of(p)
                .context("Zuerst die aktuelle Plananalyse mit Revision öffnen / Aprire prima l’analisi aggiornata con revisione")?;
            let (book, sha256) = handback::kplan::geometry(path, &expected)?;
            return Self::from_book(
                serde_json::from_value(book).context("KIONOV.plan · Geschosse / Piani")?,
                sha256,
                Some(expected),
            );
        }
        Self::json(&store::read(path, 64)?, p)
    }

    pub fn from_json(raw: &[u8], p: &Project, c: &Case) -> Result<Self> {
        let src = Self::json(raw, p)?;
        src.check(p, c)?;
        Ok(src)
    }

    fn json(raw: &[u8], p: &Project) -> Result<Self> {
        #[derive(Deserialize)]
        struct File {
            cad_ng: Book,
        }
        let book = serde_json::from_slice::<File>(raw)
            .context("KIONOV.plan · JSON")?
            .cad_ng;
        let mut src = Self::from_book(book, store::hash(raw), None)?;
        // The legacy Hof pilot used Y up in the BP snapshot. Mirror its
        // original source, and only that exact file, to match the new views.
        if src.sha256 == pilot().sha256 && p.sample {
            for plate in src
                .house
                .levels
                .iter_mut()
                .map(|q| &mut q.plate)
                .chain(std::iter::once(&mut src.house.roof))
            {
                for v in &mut plate.outline {
                    *v = point(*v);
                }
            }
            for st in &mut src.house.stairs {
                st.start = point(st.start);
                st.end = point(st.end);
            }
        }
        Ok(src)
    }
    pub(in crate::klimahaus) fn stair_plan(&self, index: usize, upper: usize) -> Option<Vec<Pt>> {
        let t = self.house.stairs.get(index)?;
        if t.lower + 1 != upper {
            return None;
        }
        let width = t.step().normalize().perp() * (t.width * 0.5 + t.margin);
        Some(
            bounds(t.start.v() - width, t.end.v() + width)
                .map(point)
                .to_vec(),
        )
    }
    pub fn count(&self) -> (usize, usize) {
        (self.house.levels.len(), self.house.stairs.len())
    }
    pub fn check(&self, p: &Project, c: &Case) -> Result<()> {
        let m = &c.model;
        self.phases.check()?;
        if let Some(rev) = &self.revision {
            ensure!(
                crate::plan::Revision::of(p).as_ref() == Some(rev),
                "Geschosse erneut zuordnen / Collegare di nuovo i piani · {}",
                c.name
            );
        }
        let h = &self.house;
        let sample = p.sample
            && p.uid == "DEMO-HUELLE-6"
            && *self == pilot()
            && self.sha256 == m.fingerprint;
        ensure!(
            sample || self.uid == p.uid && !self.uid.is_empty() && !m.shell.levels.is_empty(),
            "CAD-Projekt / Progetto CAD · {}",
            c.name
        );
        ensure!(
            self.sha256.len() == 64
                && self.sha256.bytes().all(|x| x.is_ascii_hexdigit())
                && (1..=512).contains(&h.levels.len())
                && h.datum.ground == m.shell.ground
                && h.datum.ground < h.levels.len()
                && h.datum.offset.abs() <= 100000.
                && h.roof.valid(true)
                && h.stairs.len() < h.levels.len()
                && m.zones.iter().all(|z| z.floor < h.levels.len()),
            "KIONOV.plan · Geschosse / Piani"
        );
        if !sample {
            ensure!(
                h.levels.len() == m.shell.levels.len()
                    && m.shell.voids.values().map(Vec::len).sum::<usize>() == h.stairs.len(),
                "CAD · Ebenen oder Öffnungen / Piani o fori"
            );
        }
        let mut z = h.datum.offset
            - h.levels
                .iter()
                .take(h.datum.ground)
                .enumerate()
                .map(|(i, l)| l.clear + h.levels[i + 1].plate.slab + h.levels[i + 1].plate.finish)
                .sum::<f64>();
        for (i, lv) in h.levels.iter().enumerate() {
            ensure!(
                (0.5..=100.).contains(&lv.clear) && lv.plate.valid(false),
                "KIONOV.plan · Decke / Solaio {i}"
            );
            if !sample {
                let target = &m.shell.levels[i];
                ensure!(
                    (target.z - z).abs() < 1e-5
                        && (target.clear - lv.clear).abs() < 1e-6
                        && (target.slab - lv.plate.finish - lv.plate.slab).abs() < 1e-6
                        && matches_ring(&lv.plate.outline, &target.outline),
                    "Anderer Geschossstand / Piano diverso · {i}"
                );
            }
            ensure!(
                m.zones
                    .iter()
                    .filter(|v| v.floor == i)
                    .all(|q| (q.z - z).abs() < 1e-5 && q.height <= lv.clear + 1e-7),
                "Raumhöhe / Altezza · {i}"
            );
            if let Some(next) = h.levels.get(i + 1) {
                z += lv.clear + next.plate.slab + next.plate.finish;
            }
        }
        let mut seen = BTreeSet::new();
        for stair in &h.stairs {
            ensure!(stair.valid(h) && seen.insert(stair.lower), "Treppe / Scala");
            if !sample {
                let matches = m
                    .shell
                    .voids
                    .get(&(stair.lower + 1))
                    .is_some_and(|g| g.len() == 1 && matches_ring(&stair.cut(), &g[0]));
                ensure!(
                    matches,
                    "Treppenöffnung stimmt nicht überein / Foro scala diverso · {}",
                    stair.lower + 1
                );
            }
        }
        Ok(())
    }
}
pub fn attach_file(s: &mut Study, path: &Path) -> Result<()> {
    s.linked_ok()?;
    let data = Source::read(path, &s.project)?;
    attach_all(s, data)
}

pub fn attach(s: &mut Study, raw: &[u8]) -> Result<()> {
    s.linked_ok()?;
    let data = Source::json(raw, &s.project)?;
    attach_all(s, data)
}

fn attach_all(s: &mut Study, data: Source) -> Result<()> {
    let p = &s.project;
    // Finish validation for every variant before changing any setting.
    for c in &p.cases {
        data.check(p, c)?;
    }
    let changes = p
        .cases
        .iter()
        .map(|c| {
            let mut cfg = static137::Settings::for_case(p, c);
            if source(p, c, &cfg).ok().flatten().as_ref() == Some(&data) {
                return None;
            }
            cfg.cad = Some(data.clone());
            Some(cfg)
        })
        .collect::<Vec<_>>();
    for (c, cfg) in s.project.cases.iter_mut().zip(changes) {
        if cfg.is_some() {
            c.kh_static = cfg;
        }
    }
    Ok(())
}
pub fn source(p: &Project, c: &Case, cfg: &static137::Settings) -> Result<Option<Source>> {
    if let Some(src) = &cfg.cad {
        src.check(p, c)?;
        return Ok(Some(src.clone()));
    }
    if let Some(src) = c
        .model
        .cad_source
        .as_ref()
        .filter(|v| v.check(p, c).is_ok())
    {
        return Ok(Some(src.clone()));
    }
    if p.sample && p.uid == "DEMO-HUELLE-6" {
        let candidate = pilot();
        if candidate.check(p, c).is_ok() {
            return Ok(Some(candidate));
        }
    }
    Ok(None)
}
fn outline(floor: usize, points: Vec<Pt>, id: usize) -> Shape {
    let center = points.iter().map(|q| q.v()).sum::<DVec2>() / points.len() as f64;
    Shape {
        floor,
        layer: "KH-STAIR",
        closed: true,
        anchor: center.into(),
        label: format!("ST-{id}"),
        key: format!("stair/{floor}/{id}"),
        points,
    }
}
pub(super) fn annotate(
    inv: &mut Inventory,
    p: &Project,
    c: &Case,
    cfg: &static137::Settings,
) -> Result<()> {
    if let Some(cad) = source(p, c, cfg)? {
        inv.cad_source = Some(cad.sha256);
        for (n, t) in cad.house.stairs.iter().enumerate() {
            let upper = t.lower + 1;
            if inv.floors.contains_key(&upper) {
                inv.shapes
                    .push(outline(upper, t.cut().map(point).to_vec(), n + 1));
            }
            if inv.floors.contains_key(&t.lower) {
                let step = t.step();
                let edge = step.normalize().perp() * t.width * 0.5;
                let origin = t.start.v();
                for j in 0..t.rises {
                    let mid = origin + step * j as f64;
                    let pts = vec![point((mid - edge).into()), point((mid + edge).into())];
                    inv.shapes.push(Shape {
                        floor: t.lower,
                        layer: "KH-STEP",
                        closed: false,
                        anchor: point(mid.into()),
                        label: if j == t.rises / 2 {
                            format!("ST-{}", n + 1)
                        } else {
                            String::new()
                        },
                        key: format!("step/{}/{j}", t.lower),
                        points: pts,
                    });
                }
                for v in [edge, -edge] {
                    inv.shapes.push(Shape {
                        floor: t.lower,
                        layer: "KH-STEP",
                        closed: false,
                        anchor: point((origin + v).into()),
                        label: String::new(),
                        key: format!("stair/{}/{}", t.lower, n + 1),
                        points: vec![point((origin + v).into()), point((t.end.v() + v).into())],
                    });
                }
            }
        }
    } else {
        if c.model.cad_source.is_some() {
            inv.issues.push("plan-story-source".into());
        }
        for (&floor, rings) in &c.model.shell.voids {
            if !inv.floors.contains_key(&floor) {
                continue;
            }
            for (i, ring) in rings.iter().enumerate() {
                ensure!(ring.len() >= 3, "Treppenöffnung / Foro scala");
                inv.shapes.push(outline(
                    floor,
                    ring.iter().map(|p| Pt { x: p[0], y: p[1] }).collect(),
                    i + 1,
                ));
            }
        }
        if !c.model.shell.voids.is_empty() {
            inv.issues.push("plan-stair".into());
        }
    }
    Ok(())
}
fn reindex(doc: &mut Drawing, level: usize, offset: usize) -> Result<()> {
    let remap = |v: &mut Value| -> Result<()> {
        *v = json!(v.as_u64().context("KIONOV.plan · ID")? + offset as u64);
        Ok(())
    };
    for it in &mut doc.items {
        remap(&mut it["id"])?;
        if let Some(host) = it.get_mut("host") {
            remap(host)?
        }
    }
    doc.apertures = std::mem::take(&mut doc.apertures)
        .into_iter()
        .map(|(id, op)| (id + offset, op))
        .collect();
    for link in &mut doc.links {
        remap(&mut link["item"])?;
    }
    for room in &mut doc.rooms {
        let parts = room["slot"]
            .as_str()
            .and_then(|v| v.split('/').nth(2))
            .context("Raum / Locale")?;
        let ids = parts
            .split('-')
            .map(|v| v.parse::<usize>().map(|n| (n + offset).to_string()))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let key = json!(format!("room/{level}/{}/1", ids.join("-")));
        room["ix"] = json!(level);
        room["slot"] = key.clone();
        room["key"] = key;
    }
    Ok(())
}
pub(super) fn floors(
    sub: &Path,
    p: &Project,
    c: &Case,
    model: &Model,
    inv: &mut Inventory,
) -> Result<()> {
    emit(sub, p, c, model, inv, None)
}

/// Rebuild the same native objects for export and review. A returned
/// identity map, drawing label or sidecar never chooses a model element.
fn layouts(
    sub: Option<&Path>,
    model: &Model,
    inv: &mut Inventory,
    src: Option<&Source>,
) -> Result<BTreeMap<usize, Drawing>> {
    let full = src.is_some();
    let mut docs = BTreeMap::new();
    let indices = if let Some(source) = src {
        (0..source.count().0).collect::<Vec<_>>()
    } else {
        inv.floors.keys().copied().collect()
    };
    let mut offset = 0;
    for floor in indices {
        let mut doc = Drawing::from_model(model, floor);
        for (active, key) in [(doc.fallback, "plan-lines"), (doc.doors, "plan-hinge")] {
            if active && !inv.issues.iter().any(|q| q == key) {
                inv.issues.push(key.into());
            }
        }
        if inv.floors.contains_key(&floor) {
            let rows = inv
                .shapes
                .iter()
                .filter(|v| v.floor == floor)
                .collect::<Vec<_>>();
            doc = views::drawing(sub, &format!("KH-02-{floor}"), &rows, doc, full)?;
            views::lettering::floor_areas(&mut doc, inv, model, floor);
        }
        ensure!(doc.items.len() <= 20000, "KIONOV.plan · 20000");
        if full {
            reindex(&mut doc, floor, offset)?;
            offset += doc.items.len();
        }
        docs.insert(floor, doc);
    }
    // Earlier working copies identify native items by their stable item
    // numbers. A new measurement on the ground floor must not renumber the
    // windows on upper floors. Append measurements after all existing IDs.
    for (&floor, doc) in &mut docs {
        if !full {
            offset = doc.items.len();
        }
        for sh in inv
            .shapes
            .iter()
            .filter(|s| s.floor == floor && s.layer == "KH-CHAIN")
        {
            offset += 1;
            views::dimension(doc, sh, offset);
        }
        ensure!(doc.items.len() <= 20000, "KIONOV.plan · 20000");
    }
    if offset > 1_000_000 {
        bail!("KIONOV.plan · 1000000")
    }
    Ok(docs)
}
fn emit(
    sub: &Path,
    p: &Project,
    c: &Case,
    model: &Model,
    inv: &mut Inventory,
    working: Option<(usize, Lang)>,
) -> Result<()> {
    let cfg = static137::Settings::for_case(p, c);
    let src = source(p, c, &cfg)?;
    let full = src.is_some();
    let docs = layouts(Some(sub), model, inv, src.as_ref())?;
    let all = if full {
        phase::attach(p, c, &cfg, &docs, None)?
    } else {
        None
    };
    let volumes = slopes::roof(model, inv);
    for &active in inv.floors.keys() {
        let mut book = None;
        if let Some(source) = &src {
            let mut house = serde_json::to_value(&source.house)?;
            house["active"] = json!(active);
            let mut records = vec![];
            for (&floor, sketch) in &docs {
                house["levels"][floor]["plan"] = if active == floor {
                    json!({"items":[]})
                } else {
                    json!({"items":sketch.items})
                };
                records.extend(sketch.rooms.iter());
            }
            ensure!(
                records.len() <= 20000,
                "KIONOV.plan · Raumbuch / Registro locali"
            );
            book = Some(json!({"house":house,"rooms":{"records":records}}));
        }
        if let Some(data) = &volumes {
            let target =
                book.get_or_insert_with(|| json!({"rooms":{"records":docs[&active].rooms}}));
            target["volumes"] = data.clone();
        }
        let phases = if full {
            all.clone()
        } else {
            phase::attach(p, c, &cfg, &docs, Some(active))?
        };
        if let Some(data) = phases {
            let target =
                book.get_or_insert_with(|| json!({"rooms":{"records":docs[&active].rooms}}));
            target["phases"] = data;
        }
        let name = format!("KH-02-{active}");
        let mut project = views::project(&docs[&active], book);
        if let Some((index, l)) = working {
            handback::identify(&mut project, p, c, index, active, l)?;
        }
        views::save_project(sub, &name, &docs[&active], project)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_link_requires_both_references() -> Result<()> {
        let mut p = Project::sample();
        p.uid = "DEMO-HUELLE-6".into();
        let src = pilot();
        src.check(&p, &p.cases[0])?;
        assert_eq!(src.count(), (2, 1));
        assert!((area(&src.house.stairs[0].cut()) - 3.4944).abs() < 1e-8);
        let mut altered = src.clone();
        altered.house.stairs[0].margin = 0.;
        assert!(altered.check(&p, &p.cases[0]).is_err());
        p.cases[0].model.fingerprint.push('a');
        assert!(src.check(&p, &p.cases[0]).is_err());
        assert!(source(&p, &p.cases[0], &Default::default())?.is_none());
        p.sample = false;
        assert!(src.check(&p, &p.cases[1]).is_err());
        Ok(())
    }

    #[test]
    fn synchronized_cad_checks_heights_and_openings() -> Result<()> {
        use crate::library::joints::Storey;
        let mut p = Project::sample();
        p.sample = false;
        let mut src = pilot();
        src.uid = p.uid.clone();
        let m = &mut p.cases[0].model;
        let ring = |v: &[Pt]| v.iter().map(|q| [q.x, -q.y]).collect();
        for (i, l) in src.house.levels.iter().enumerate() {
            m.shell.levels.push(Storey {
                id: i.to_string(),
                name: i.to_string(),
                z: if i == 0 { 0. } else { 3.33 },
                clear: l.clear,
                slab: l.plate.finish + l.plate.slab,
                outline: ring(&l.plate.outline),
            });
        }
        m.shell
            .voids
            .insert(1, vec![ring(&src.house.stairs[0].cut())]);
        let c = &p.cases[0];
        src.check(&p, c)?;
        src.house.stairs[0].covered += 1;
        assert!(src.check(&p, c).is_err());
        src.house.stairs[0].covered -= 1;
        src.house.levels[0].clear += 0.1;
        assert!(src.check(&p, c).is_err());
        Ok(())
    }
}
