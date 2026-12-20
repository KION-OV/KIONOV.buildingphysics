//! Cross-check the local coordinates stored by the Plan kernel with the
//! endpoints that buildingphysics will actually use on the returned floor.
use super::*;

pub(super) struct Row {
    pub token: String,
    pub floor: u32,
    pub local: u32,
    pub kind: String,
    pub host: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    origin: Pt,
    tangent: Pt,
    normal: Pt,
    length: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Host {
    token: String,
    project: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    host: Host,
    center: f64,
    width: f64,
    sill: f64,
    height: f64,
    reversed: bool,
    #[serde(default)]
    back_swing: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Parameters {
    Drawing,
    Wall(Frame),
    Opening(Cut),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    item: Value,
    parameters: Parameters,
}

#[derive(Default)]
pub(super) struct Items {
    seen: BTreeSet<u32>,
    walls: BTreeMap<u32, (String, u32, Frame)>,
    openings: Vec<(u32, Item, Cut)>,
}

impl Items {
    pub fn add(&mut self, uid: &str, row: Row, bytes: &[u8]) -> Result<()> {
        let Record { item, parameters } = serde_json::from_slice(bytes)?;
        let saved_side = item
            .get("back_swing")
            .map(|v| v.as_bool().context(OBJECTS))
            .transpose()?
            .unwrap_or(false);
        let value = Item::load(&item)?;
        ensure!(
            value.id == row.local && self.seen.insert(value.id),
            "{OBJECTS}"
        );
        match (value.kind.as_str(), row.kind.as_str(), parameters) {
            ("wall", "WALL", Parameters::Wall(f)) => {
                let v = value.b.v() - value.a.v();
                let t = v.normalize_or_zero();
                ensure!(
                    row.host.is_none()
                        && v.length() > 0.
                        && f.origin == value.a
                        && (f.length - v.length()).abs() <= 1e-8
                        && t.distance(f.tangent.v()) <= 1e-12
                        && t.perp().distance(f.normal.v()) <= 1e-12,
                    "{STRUCTURE}"
                );
                self.walls.insert(value.id, (row.token, row.floor, f));
            }
            ("door", "DOOR", Parameters::Opening(p))
            | ("window", "WINDOW", Parameters::Opening(p)) => {
                ensure!(
                    row.host.as_ref() == Some(&p.host.token)
                        && p.host.project == uid
                        && p.back_swing == saved_side
                        && p.height == value.height
                        && p.sill == value.sill,
                    "{OBJECTS}"
                );
                self.openings.push((row.floor, value, p));
            }
            ("line", "LINE", Parameters::Drawing)
            | ("circle", "CIRCLE", Parameters::Drawing)
            | ("dim", "DIM", Parameters::Drawing)
            | ("air", "AIRTERMINAL", Parameters::Drawing)
            | ("light", "LIGHTFIXTURE", Parameters::Drawing)
                if row.host.is_none() => {}
            _ => bail!("{OBJECTS}"),
        }
        Ok(())
    }

    pub fn finish(self, count: u64) -> Result<()> {
        ensure!(self.seen.len() as u64 == count, "{OBJECTS}");
        for (floor, q, p) in self.openings {
            let (token, level, f) = self.walls.get(&q.host).context(OBJECTS)?;
            let coord = |point: Pt| (point.v() - f.origin.v()).dot(f.tangent.v());
            let (a, b) = (coord(q.a), coord(q.b));
            ensure!(
                token == &p.host.token
                    && level == &floor
                    && p.reversed == (a > b)
                    && (p.center - (a + b) * 0.5).abs() <= 1e-8
                    && (p.width - (a - b).abs()).abs() <= 1e-8,
                "{OBJECTS} · {}",
                q.id
            );
        }
        Ok(())
    }
}
