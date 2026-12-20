//! Import the dimensions of native openings and room names from a working
//! drawing. The current case rebuilds its own associations. Sidecars, text,
//! dimensions, display order and the active floor have no authority.
use super::*;
use std::collections::BTreeSet;

mod identity;
pub(super) mod kplan;
pub(super) mod parcel;

pub(super) use identity::{drawing, identify};

const EPS: f64 = 1e-6;
const MODEL: &str =
    "Anderer Grundriss oder geänderter Stand / Pianta diversa o revisione modificata";
const STRUCTURE: &str = "Wände, Geschosse und Treppen im Quellmodell ändern / Modificare pareti, piani e scale nel modello di origine";
const OBJECTS: &str = "Zuordnung der Bauteile prüfen / Verificare le associazioni degli elementi";

#[derive(Serialize, Clone, Debug)]
pub struct Measure {
    pub offset: f64,
    pub width: f64,
    pub height: f64,
    pub sill: f64,
}

impl From<OpeningSize> for Measure {
    fn from(v: OpeningSize) -> Self {
        Self {
            offset: v.offset,
            width: v.width,
            height: v.height,
            sill: v.sill,
        }
    }
}
#[derive(Serialize, Clone, Debug)]
pub struct Change {
    pub id: u32,
    pub from: String,
    pub to: String,
    pub window: bool,
    pub floor: usize,
    pub before: Measure,
    pub after: Measure,
}

#[derive(Serialize, Clone, Debug)]
pub struct Rename {
    pub zone: usize,
    pub old: String,
    pub name: String,
    pub old_usage: String,
    pub usage: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct Review {
    pub project: String,
    pub variant: String,
    pub floor: usize,
    pub sha256: String,
    pub changes: Vec<Change>,
    pub rooms: Vec<Rename>,
    pub reference: bool,
    pub evidence: usize,
    pub input_override: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parcel: Option<parcel::Changes>,
}

impl Review {
    pub fn empty(&self) -> bool {
        self.changes.is_empty()
            && self.rooms.is_empty()
            && self.parcel.as_ref().is_none_or(|q| q.points.is_empty())
    }
}

pub struct Draft {
    pub review: Review,
    selected: usize,
    original: String,
    next: Case,
}

impl Draft {
    pub fn matches(&self, s: &Study) -> bool {
        s.selected == self.selected && self.original == stamp(s)
    }
    /// Apply exactly the object previewed, without reading the file again.
    /// This guard also catches a changed reference or a new piece of evidence.
    pub fn apply(self, s: &mut Study) -> Result<()> {
        s.linked_ok()?;
        ensure!(self.matches(s), "{MODEL}");
        ensure!(!self.review.empty(), "Plan unverändert / Disegno invariato");
        let index = s.selected;
        let old = std::mem::replace(&mut s.project.cases[index], self.next);
        if let Err(e) = s.validate() {
            s.project.cases[index] = old;
            return Err(e);
        }
        // Study::active compares method-specific stamps. A standalone detail
        // or a different case retains its results. Changed geometry can never
        // appear to have the previous annual balance.
        Ok(())
    }
}

fn stamp(s: &Study) -> String {
    store::fingerprint(&(
        &s.project.uid,
        s.selected,
        s.case(),
        &s.project.site,
        &s.project.source,
        static137::review::scope(
            &s.project,
            s.case(),
            &static137::Settings::for_case(&s.project, s.case()),
        ),
    ))
}

#[derive(Deserialize, Debug)]
struct Item {
    id: u32,
    kind: String,
    a: Pt,
    b: Pt,
    #[serde(default)]
    host: u32,
    #[serde(default)]
    thick: f64,
    #[serde(default)]
    height: f64,
    #[serde(default)]
    sill: f64,
}

impl Item {
    fn load(v: &Value) -> Result<Self> {
        serde_json::from_value(v.clone()).context(OBJECTS)
    }
    fn same_line(&self, other: &Self) -> bool {
        let near = |p: Pt, q: Pt| p.v().distance(q.v()) <= EPS;
        near(self.a, other.a) && near(self.b, other.b)
            || near(self.a, other.b) && near(self.b, other.a)
    }
    fn same_size(&self, other: &Self) -> bool {
        (self.sill - other.sill).abs() <= EPS && (self.height - other.height).abs() <= EPS
    }
    fn native(&self) -> bool {
        matches!(self.kind.as_str(), "window" | "door" | "wall")
    }
}

fn outgoing(f: &Face, o: &Opening) -> OpeningSize {
    OpeningSize {
        offset: f.offset(o),
        width: o.width(),
        height: o.height,
        sill: o.sill,
    }
}

fn project_size(f: &Face, op: &Opening, source: &Item, target: &Item) -> Result<OpeningSize> {
    // Axis along the analytical segment, not the longer joined wall in Plan.
    // Measured box grids can have a constant local shift relative to that axis.
    let first = point(source.a).v();
    let last = point(source.b).v();
    let old = (op.a.v() + op.b.v()) * 0.5;
    let shift = (first + last) * 0.5 - old;
    let origin = f.start().v() + shift;
    let unit = (f.a.v() + f.b.v() - 2. * f.start().v()).normalize();
    ensure!(
        ((first - last).length() - op.width()).abs() <= EPS
            && (first - last).perp_dot(unit).abs() <= EPS,
        "{STRUCTURE}"
    );
    let measure = |pt: Pt| -> Result<f64> {
        let p = point(pt).v() - origin;
        ensure!(
            p.perp_dot(unit).abs() <= EPS && p.dot(unit) >= -EPS && p.dot(unit) <= f.length() + EPS,
            "{OBJECTS} · {}",
            op.id
        );
        Ok(p.dot(unit).clamp(0., f.length()))
    };
    let a = measure(target.a)?;
    let b = measure(target.b)?;
    Ok(OpeningSize {
        offset: a.min(b),
        width: (a - b).abs(),
        height: target.height,
        sill: target.sill,
    })
}

struct Edits {
    sizes: BTreeMap<u32, OpeningSize>,
    targets: BTreeMap<u32, usize>,
    changes: Vec<Change>,
    rooms: Vec<Rename>,
}

impl Edits {
    fn floor(
        &mut self,
        model: &Model,
        doc: &Drawing,
        ix: usize,
        items: &Value,
        ids: &mut identity::Map<'_>,
    ) -> Result<()> {
        let items = items.as_array().context(OBJECTS)?;
        ensure!(items.len() <= 20000, "KIONOV.plan · 20000");
        let mut current = BTreeMap::new();
        for v in items {
            let item = Item::load(v)?;
            ids.take(&item)?;
            if item.native() {
                ensure!(current.insert(item.id, item).is_none(), "{OBJECTS}");
            }
        }
        let count = self.sizes.len();
        for raw in &doc.items {
            let old = Item::load(raw)?;
            if !old.native() {
                continue;
            }
            let key = old.id;
            let new = current
                .remove(&key)
                .with_context(|| format!("{OBJECTS} · {key}"))?;
            ensure!(
                new.kind == old.kind
                    && new.host == old.host
                    && (new.thick - old.thick).abs() <= EPS,
                "{OBJECTS} · {key}"
            );
            if old.same_line(&new) && old.same_size(&new) {
                continue;
            }
            ensure!(old.kind != "wall", "{STRUCTURE} · {key}");
            let id = *doc.apertures.get(&(key as usize)).context(OBJECTS)?;
            let (f, op) = model.opening(id).context(OBJECTS)?;
            ensure!(
                model.zones[f.from].floor == ix && op.window() == (old.kind == "window"),
                "{OBJECTS} · {id}"
            );
            let (after, to) = match project_size(f, op, &old, &new) {
                Ok(size) => (size, f.from),
                Err(err) if !model.free_depth && f.outside() => {
                    let host = doc
                        .items
                        .iter()
                        .find(|v| v["id"] == old.host)
                        .context(OBJECTS)?;
                    let host = Item::load(host)?;
                    ensure!(
                        views::native::inside(host.a, host.b, new.a, new.b),
                        "{OBJECTS} · {id}"
                    );
                    let mut targets = model
                        .faces
                        .iter()
                        .enumerate()
                        .filter(|(_, q)| {
                            q.outside()
                                && q.wall == f.wall
                                && q.token == f.token
                                && model.zones[q.from].floor == ix
                        })
                        .filter_map(|(j, q)| {
                            project_size(q, op, &old, &new)
                                .ok()
                                .map(|size| (j, q.from, size))
                        });
                    let (target, room, size) = targets.next().ok_or(err)?;
                    ensure!(targets.next().is_none(), "{OBJECTS} · {id}");
                    self.targets.insert(id, target);
                    (size, room)
                }
                Err(err) => return Err(err),
            };
            ensure!(self.sizes.insert(id, after).is_none(), "{OBJECTS} · {id}");
            self.changes.push(Change {
                id,
                window: op.window(),
                from: model.zones[f.from].name.clone(),
                to: model.zones[to].name.clone(),
                floor: ix,
                before: outgoing(f, op).into(),
                after: after.into(),
            });
        }
        ensure!(current.is_empty(), "{STRUCTURE}");
        if self.sizes.len() > count {
            ensure!(
                !doc.fallback,
                "Linienersatz im Grundriss / Pianta con elementi non nativi"
            );
        }
        Ok(())
    }

    fn room_book(&mut self, m: &Model, expected: &[&Value], incoming: &Value) -> Result<()> {
        let reason = "Raumzuordnung prüfen / Verificare l’associazione dei locali";
        let mut records = BTreeMap::new();
        if !incoming.is_null() {
            for row in incoming.as_array().context(reason)? {
                let key = row["key"].as_str().context(reason)?;
                ensure!(records.insert(key, row).is_none(), "{reason}");
            }
        }
        for r in expected {
            let item = records
                .remove(r["key"].as_str().context(reason)?)
                .context(reason)?;
            ensure!(
                item["ix"] == r["ix"] && item["slot"] == r["slot"] && item["state"] == "linked",
                "{reason}"
            );
            let a = &r["info"];
            let b = &item["info"];
            ensure!(
                a["number"] == b["number"],
                "Raumnummer beibehalten / Conservare il numero del locale"
            );
            if a["name"] == b["name"] && a["usage"] == b["usage"] {
                continue;
            }
            let zone = a["number"]
                .as_str()
                .and_then(|v| v.strip_prefix('R'))
                .and_then(|n| n.parse::<usize>().ok())
                .and_then(|i| i.checked_sub(1))
                .context(reason)?;
            let z = m.zones.get(zone).context(reason)?;
            let label = |key: &str, max: usize, original: &str| -> Result<String> {
                if a[key] == b[key] {
                    return Ok(original.into());
                }
                let v = b[key].as_str().context(reason)?;
                ensure!(
                    !v.chars().any(char::is_control) && v.chars().count() <= max && v.trim() == v,
                    "{reason}"
                );
                Ok(v.into())
            };
            let mut name = label("name", 48, &z.name)?;
            if a["name"] != b["name"] {
                ensure!(!name.is_empty(), "{reason}");
                if let Some((number, _)) = z
                    .name
                    .split_once(" · ")
                    .filter(|(p, _)| p.chars().all(|c| c.is_ascii_digit() || c == '.'))
                {
                    name = format!("{number} · {name}");
                }
            }
            self.rooms.push(Rename {
                zone,
                old: z.name.clone(),
                name,
                old_usage: z.usage.clone(),
                usage: label("usage", 40, &z.usage)?,
            });
        }
        ensure!(records.is_empty(), "{reason}");
        Ok(())
    }
}

fn read(
    s: &Study,
    raw: &Value,
    floor: usize,
    inv: &mut Inventory,
    cfg: &static137::Settings,
) -> Result<Edits> {
    let c = s.case();
    let m = &c.model;
    let src = source(&s.project, c, cfg)?;
    let measured = if inv.exterior.is_some() {
        geometry::measured_model(c)?
    } else {
        None
    };
    let docs = layouts(None, measured.as_ref().unwrap_or(m), inv, src.as_ref())?;
    let book = &raw["cad_ng"];
    let h = &book["house"];
    let mut ids = identity::Map::checked(raw)?;
    let mut edits = Edits {
        sizes: BTreeMap::new(),
        targets: BTreeMap::new(),
        changes: Vec::new(),
        rooms: Vec::new(),
    };
    let mut rooms = Vec::new();
    if let Some(src) = src {
        let house: House = serde_json::from_value(h.clone()).context(STRUCTURE)?;
        ensure!(house == src.house, "{STRUCTURE}");
        let active = h["active"].as_u64().context(STRUCTURE)? as usize;
        ensure!(active < house.levels.len(), "{STRUCTURE}");
        for (&ix, doc) in &docs {
            let rows = &h["levels"][ix]["plan"]["items"];
            let items = if active == ix {
                ensure!(rows.as_array().is_some_and(Vec::is_empty), "{STRUCTURE}");
                &raw["items"]
            } else {
                rows
            };
            edits.floor(m, doc, ix, items, &mut ids)?;
            rooms.extend(doc.rooms.iter());
        }
    } else {
        ensure!(h.is_null(), "{STRUCTURE}");
        let doc = docs.get(&floor).context(MODEL)?;
        edits.floor(m, doc, floor, &raw["items"], &mut ids)?;
        rooms.extend(doc.rooms.iter());
    }
    ids.finish()?;
    edits.room_book(m, &rooms, &book["rooms"]["records"])?;
    Ok(edits)
}

/// Preview on a cloned case. Returning a draft requires valid model areas,
/// glazing and bindings. No COM session or template is required.
pub fn preview(s: &Study, path: &Path) -> Result<Draft> {
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("kplan"))
    {
        let (raw, sha256) = kplan::project(path)?;
        return from_project(s, &raw, sha256);
    }
    ensure!(
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json")),
        "KIONOV.plan · .kplan / JSON"
    );
    let bytes = store::read(path, 256)?;
    from_project(
        s,
        &serde_json::from_slice(&bytes).context("KIONOV.plan · JSON")?,
        store::hash(&bytes),
    )
}

fn from_project(s: &Study, raw: &Value, sha256: String) -> Result<Draft> {
    s.linked_ok()?;
    if parcel::is_parcel(raw) {
        return parcel::preview(s, raw, sha256);
    }
    let c = s.case();
    let floor = identity::origin(raw, s)?;
    let mut inv = derive(&s.project, c)?;
    ensure!(inv.floors.contains_key(&floor), "{MODEL}");
    let mut cfg = static137::Settings::for_case(&s.project, c);
    let edits = read(s, raw, floor, &mut inv, &cfg)?;
    let mut next = c.clone();
    if !edits.sizes.is_empty() {
        next.model.change_openings(&edits.sizes, &edits.targets)?;
        for ix in edits
            .changes
            .iter()
            .map(|q| q.floor)
            .collect::<BTreeSet<_>>()
        {
            let measured = if inv.exterior.is_some() {
                geometry::measured_model(&next)?
            } else {
                None
            };
            let doc = Drawing::from_model(measured.as_ref().unwrap_or(&next.model), ix);
            ensure!(!doc.fallback, "Öffnungen überlappen / Aperture sovrapposte");
        }
        cfg.surfaces_confirmed = false;
    }
    for edit in &edits.rooms {
        let zone = &mut next.model.zones[edit.zone];
        zone.name = edit.name.clone();
        zone.usage = edit.usage.clone();
    }
    let report = Review {
        project: s.project.uid.clone(),
        variant: c.name.clone(),
        floor,
        sha256,
        changes: edits.changes,
        rooms: edits.rooms,
        reference: cfg.reference.take().is_some(),
        evidence: cfg.audit.evidence.values().map(Vec::len).sum(),
        input_override: cfg.envelope_manual,
        parcel: None,
    };
    next.kh_static = Some(cfg);
    next.validate()?;
    derive(&s.project, &next)?;
    Ok(Draft {
        review: report,
        selected: s.selected,
        original: stamp(s),
        next,
    })
}

/// The CLI takes an explicit case name. Do not silently use the saved tab.
pub(crate) fn select(s: &mut Study, name: &Path) -> Result<()> {
    let name = name.to_str().context("Variante")?;
    let mut list = s
        .project
        .cases
        .iter()
        .enumerate()
        .filter(|(_, c)| c.name == name);
    let (index, _) = list.next().context("Variante")?;
    ensure!(list.next().is_none(), "Variante · {name}");
    if s.selected != index {
        s.selected = index;
        s.zone = 0;
        s.opening = None;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
