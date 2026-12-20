//! Accept the frozen geometry of KIONOV.plan. No commands, paths or
//! editable drawing content are carried over from a source project.
use super::*;
use crate::klimahaus::views::native::Drawing;
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Baseline(pub(super) Vec<Floor>);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Floor {
    pub uid: String,
    pub z: f64,
    pub doc: Doc,
    pub keys: BTreeMap<u32, String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Doc {
    pub items: Vec<Part>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Part {
    pub id: u32,
    pub kind: String,
    pub a: Pt,
    pub b: Pt,
    #[serde(default)]
    pub thick: f64,
    #[serde(default)]
    pub height: f64,
    #[serde(default)]
    pub sill: f64,
    #[serde(default)]
    pub host: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub back_swing: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) assembly: String,
}
impl Part {
    pub fn wall(&self) -> bool {
        self.kind == "wall"
    }
    pub fn label(&self) -> String {
        format!(
            "{}-{}",
            match self.kind.as_str() {
                "window" => "F",
                "door" => "T",
                _ => "W",
            },
            self.id
        )
    }
    pub fn start(&self) -> DVec2 {
        DVec2::new(self.a.x, -self.a.y)
    }
    pub fn end(&self) -> DVec2 {
        DVec2::new(self.b.x, -self.b.y)
    }
    pub fn width(&self) -> f64 {
        self.start().distance(self.end())
    }
    pub fn length_on(&self, wall: &Part) -> Result<(f64, f64)> {
        let d = (wall.end() - wall.start()).normalize();
        let x = self.start() - wall.start();
        let y = self.end() - wall.start();
        let a = x.dot(d);
        let b = y.dot(d);
        ensure!(
            x.perp_dot(d).abs().max(y.perp_dot(d).abs()) < EPS
                && a.min(b) >= -EPS
                && a.max(b) <= wall.width() + EPS,
            "Öffnung / Apertura {}",
            self.label()
        );
        Ok((a.min(b).max(0.), a.max(b).min(wall.width())))
    }
    pub fn same(&self, v: &Part) -> bool {
        let aligned =
            |a: DVec2, b: DVec2| self.start().distance(a) < EPS && self.end().distance(b) < EPS;
        self.kind == v.kind
            && (aligned(v.start(), v.end()) || aligned(v.end(), v.start()))
            && (self.sill - v.sill).abs() < EPS
            && (self.height - v.height).abs() < EPS
            && (!self.wall() || (self.thick - v.thick).abs() < EPS)
    }
}
impl Floor {
    pub fn walls(&self) -> impl Iterator<Item = &Part> {
        self.doc.items.iter().filter(|v| v.wall())
    }
    pub fn openings(&self, host: u32) -> impl Iterator<Item = &Part> {
        self.doc
            .items
            .iter()
            .filter(move |v| !v.wall() && v.host == host)
    }
}
impl Baseline {
    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn parse(raw: &Value) -> Result<Self> {
        if raw.is_null() {
            return Ok(Self::default());
        }
        let mut data: Self = serde_json::from_value(raw.clone())
            .context("KIONOV.plan · Bestand / Stato di fatto")?;
        for floor in &mut data.0 {
            floor
                .doc
                .items
                .retain(|v| !matches!(v.kind.as_str(), "air" | "light"));
            let ids = floor
                .doc
                .items
                .iter()
                .map(|v| v.id)
                .collect::<BTreeSet<_>>();
            floor.keys.retain(|id, _| ids.contains(id));
            for item in &mut floor.doc.items {
                item.assembly.clear()
            }
        }
        data.check()?;
        Ok(data)
    }
    pub(in crate::klimahaus) fn check(&self) -> Result<()> {
        let title = "KIONOV.plan · Bestand / Stato di fatto";
        let mut count = 0;
        let mut seen = BTreeSet::new();
        let key_ok = |v: &str| {
            !v.is_empty()
                && v.len() < 128
                && v.as_bytes()[0].is_ascii_alphanumeric()
                && v.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"/-_".contains(&c))
        };
        ensure!(self.0.len() <= 512, "{title}");
        for floor in &self.0 {
            count += floor.doc.items.len();
            ensure!(
                count <= 1000000
                    && floor.doc.items.len() <= 20000
                    && floor.z.abs() <= 1e5
                    && key_ok(&floor.uid)
                    && seen.insert(&floor.uid)
                    && floor.keys.len() == floor.doc.items.len(),
                "{title}"
            );
            let walls = floor.walls().map(|v| (v.id, v)).collect::<BTreeMap<_, _>>();
            let mut offsets = BTreeMap::<u32, Vec<(f64, f64)>>::new();
            for v in &floor.doc.items {
                ensure!(
                    v.id > 0
                        && floor
                            .keys
                            .get(&v.id)
                            .is_some_and(|k| key_ok(k) && seen.insert(k))
                        && matches!(v.kind.as_str(), "wall" | "door" | "window")
                        && v.start().abs().max(v.end().abs()).max_element() <= 1e5
                        && v.width() >= 0.001 - EPS
                        && (0.001..=1000.).contains(&v.height)
                        && v.assembly.len() <= 256,
                    "{title} · {}",
                    v.id
                );
                if v.wall() {
                    ensure!(
                        (0.001..=20.).contains(&v.thick) && v.sill.abs() < EPS,
                        "{title} · {}",
                        v.id
                    );
                } else {
                    let wall = walls.get(&v.host).context(title)?;
                    ensure!(
                        v.sill >= 0. && v.height + v.sill <= wall.height + EPS,
                        "{title} · {}",
                        v.id
                    );
                    offsets.entry(v.host).or_default().push(v.length_on(wall)?);
                }
            }
            for positions in offsets.values_mut() {
                positions.sort_by(|a, b| a.0.total_cmp(&b.0));
                ensure!(
                    positions.windows(2).all(|p| p[0].1 <= p[1].0 + EPS),
                    "{title}"
                );
            }
        }
        Ok(())
    }
    pub(super) fn capture(c: &Case) -> Result<Self> {
        let measured = geometry::measured_model(c)?;
        let m = measured.as_ref().unwrap_or(&c.model);
        let n = m
            .zones
            .iter()
            .map(|v| v.floor)
            .max()
            .context("Geschosse / Piani")?;
        ensure!(
            n < 512 && !m.stale && m.gaps.is_empty(),
            "Plan prüfen / Verificare pianta"
        );
        let mut floors = Vec::new();
        for floor in 0..=n {
            let z = m
                .zones
                .iter()
                .find(|q| q.floor == floor)
                .map(|q| q.z)
                .or_else(|| m.shell.levels.get(floor).map(|v| v.z))
                .context("Geschossbezug / Livello")?;
            let drawn = Drawing::from_model(m, floor);
            ensure!(
                !drawn.fallback,
                "Wand oder Öffnung prüfen / Verificare parete o apertura · {floor}"
            );
            let links = drawn
                .links
                .iter()
                .map(|l| (l["item"].as_u64(), l))
                .collect::<BTreeMap<_, _>>();
            let mut items = Vec::new();
            let mut keys = BTreeMap::new();
            let mut ids = BTreeMap::<u32, u32>::new();
            for value in drawn.items {
                let mut v: Part = serde_json::from_value(value)?;
                let link = links.get(&Some(v.id as u64)).context("Plan-ID")?;
                let label = link["label"].as_str().context("Plan-ID")?;
                let id = label.split_once('-').context("Plan-ID")?.1.parse::<u32>()?;
                ensure!(
                    keys.insert(id, format!("item/{id}")).is_none(),
                    "Wandabschnitte prüfen / Verificare segmenti · {label}"
                );
                ids.insert(v.id, id);
                v.id = id;
                if !v.wall() {
                    v.host = *ids.get(&v.host).context("Öffnung / Apertura")?;
                }
                let assembly = c.parts.assignments.get(label).or_else(|| {
                    v.wall()
                        .then(|| c.parts.assignments.get(&format!("I-{id}")))
                        .flatten()
                });
                v.assembly = assembly.cloned().unwrap_or_default();
                items.push(v);
            }
            floors.push(Floor {
                uid: format!("storey/{floor}"),
                z,
                doc: Doc { items },
                keys,
            });
        }
        let result = Self(floors);
        result.check()?;
        Ok(result)
    }
}
