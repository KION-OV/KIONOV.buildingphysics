//! Convert a floor to the editable KIONOV.plan object model. A wall can be
//! split into several calculation faces where partitions meet it. Rejoin
//! only consecutive, geometrically identical pieces of the same source.
use super::*;
use serde_json::{Value, json};

const EPS: f64 = 1e-8;
const MIN: f64 = 0.001;
pub(in crate::klimahaus) fn point(p: Pt) -> Pt {
    Pt { x: p.x, y: -p.y }
}

#[derive(Default)]
pub(in crate::klimahaus) struct Drawing {
    pub items: Vec<Value>,
    pub links: Vec<Value>,
    pub rooms: Vec<Value>,
    /// Local drawing number to model opening, regenerated on every export.
    pub apertures: BTreeMap<usize, u32>,
    walls: Vec<(usize, Pt, Pt)>,
    by_source: BTreeMap<(String, String), Vec<usize>>,
    by_room: BTreeMap<String, Vec<usize>>,
    pub fallback: bool,
    pub doors: bool,
}

fn span(a: Pt, b: Pt, p: Pt, q: Pt) -> Option<[f64; 2]> {
    let axis = (b.v() - a.v()).try_normalize()?;
    let v = p.v() - a.v();
    let w = q.v() - a.v();
    if axis.perp_dot(v).abs() > EPS || axis.perp_dot(w).abs() > EPS {
        return None;
    }
    let (x, y) = (axis.dot(v), axis.dot(w));
    Some([x.min(y), x.max(y)])
}
pub(in crate::klimahaus) fn inside(a: Pt, b: Pt, p: Pt, q: Pt) -> bool {
    span(a, b, p, q).is_some_and(|[x, y]| x >= -EPS && y <= a.v().distance(b.v()) + EPS)
}
fn fits(a: Pt, b: Pt, height: f64, thick: f64, openings: &[&Opening]) -> bool {
    if !(MIN..=1000.).contains(&height)
        || !(MIN..=20.).contains(&thick)
        || a.v().distance(b.v()) < MIN
    {
        return false;
    }
    let mut spans = Vec::new();
    for o in openings {
        let Some([l, r]) = span(a, b, o.a, o.b) else {
            return false;
        };
        if l < -EPS
            || r > a.v().distance(b.v()) + EPS
            || r - l < MIN
            || o.sill < 0.
            || o.height < MIN
            || o.height + o.sill > height + EPS
            || !matches!(o.kind.as_str(), "window" | "door")
        {
            return false;
        }
        spans.push((l, r));
    }
    spans.sort_by(|x, y| x.0.total_cmp(&y.0));
    !spans.windows(2).any(|p| p[1].0 < p[0].1 - EPS)
}

struct Run<'a> {
    a: Pt,
    b: Pt,
    height: f64,
    parts: Vec<&'a Face>,
}
impl<'a> Run<'a> {
    fn new(f: &'a Face, height: f64) -> Self {
        Self {
            a: f.a,
            b: f.b,
            height,
            parts: vec![f],
        }
    }
    fn extend(&mut self, f: &'a Face, height: f64) -> bool {
        let first = self.parts[0];
        if first.wall != f.wall
            || first.token != f.token
            || (first.thickness - f.thickness).abs() > EPS
            || (self.height - height).abs() > EPS
        {
            return false;
        }
        let Some([l, r]) = span(self.a, self.b, f.a, f.b) else {
            return false;
        };
        let end = self.a.v().distance(self.b.v());
        let [near, far] = if (f.a.v() - self.a.v()).dot(self.b.v() - self.a.v())
            < (f.b.v() - self.a.v()).dot(self.b.v() - self.a.v())
        {
            [f.a, f.b]
        } else {
            [f.b, f.a]
        };
        if (l - end).abs() < EPS && r > end {
            self.b = far;
        } else if r.abs() < EPS && l < 0. {
            self.a = near;
        } else {
            return false;
        }
        self.parts.push(f);
        true
    }
}
impl Drawing {
    pub fn from_model(m: &Model, floor: usize) -> Self {
        let mut runs = Vec::<Run>::new();
        // Keep model order for stable object IDs. Disjoint parts stay separate.
        let mut last = BTreeMap::new();
        let mut pairs = BTreeMap::<_, &Face>::new();
        let mut conflict = false;
        for f in &m.faces {
            let z = &m.zones[f.from];
            if z.floor != floor {
                continue;
            }
            // The live Plan reader describes an interior wall from both
            // rooms. Its reciprocal face carries the very same openings.
            // Rejoin consecutive pieces only after checking those pairs.
            if let Some(other) = f.to {
                let point = |p: Pt| ((p.x * 1e7).round() as i64, (p.y * 1e7).round() as i64);
                let ab = |a, b| (point(a).min(point(b)), point(a).max(point(b)));
                let id = (f.wall, f.from.min(other), f.from.max(other), ab(f.a, f.b));
                if let Some(peer) = pairs.get(&id) {
                    let same = peer.from == other
                        && peer.to == Some(f.from)
                        && peer.token == f.token
                        && (peer.thickness - f.thickness).abs() < EPS
                        && peer.openings.len() == f.openings.len()
                        && peer.openings.iter().all(|q| {
                            f.openings.iter().any(|o| {
                                o.id == q.id
                                    && o.token == q.token
                                    && o.kind == q.kind
                                    && ab(o.a, o.b) == ab(q.a, q.b)
                                    && (o.sill - q.sill).abs() < EPS
                                    && (o.height - q.height).abs() < EPS
                            })
                        });
                    if same {
                        continue;
                    }
                    conflict = true;
                } else {
                    pairs.insert(id, f);
                }
            }
            if let Some(&i) = last.get(&f.wall) {
                let run: &mut Run = &mut runs[i];
                if run.extend(f, z.height) {
                    continue;
                }
            }
            last.insert(f.wall, runs.len());
            runs.push(Run::new(f, z.height));
        }
        let mut doc = Self {
            fallback: conflict,
            ..Self::default()
        };
        for run in runs {
            doc.add_wall(m, run);
        }
        doc.room_book(m, floor);
        doc
    }
    // Every exported file is a separate Plan drawing with one local storey.
    // In the unversioned interchange format Plan addresses a room by the
    // sorted set of its wall IDs. The source room ID stays in the link file.
    fn room_book(&mut self, model: &Model, floor: usize) {
        let short = |v: &str, max: usize| {
            v.chars()
                .filter(|c| !c.is_control())
                .take(max)
                .collect::<String>()
                .trim()
                .to_owned()
        };
        let mut candidates = BTreeMap::<String, Vec<Value>>::new();
        for (i, z) in model
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| z.floor == floor)
        {
            let Some(indices) = self.by_room.get(&z.id) else {
                continue;
            };
            if indices.len() < 3 || !z.area.is_finite() || !(0.0..=4.1e10).contains(&z.area) {
                continue;
            }
            let mut ids = BTreeSet::new();
            let boundary = z.outline();
            let mut closed = true;
            for (&a, &b) in boundary.iter().zip(boundary.iter().cycle().skip(1)) {
                if a.v().distance(b.v()) < MIN {
                    continue;
                }
                if let Some(matches) = self.covering(indices, a, b) {
                    ids.extend(matches);
                } else {
                    closed = false;
                    break;
                }
            }
            if !closed
                || ids.len() != indices.len()
                || ids.iter().any(|id| self.items[id - 1]["kind"] != "wall")
            {
                continue;
            }
            let boundary = ids
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join("-");
            let slot = format!("room/0/{boundary}/1");
            if slot.len() > 32768 {
                continue;
            }
            let name = z
                .name
                .split_once(" · ")
                .filter(|(p, _)| p.chars().all(|c| c.is_ascii_digit() || c == '.'))
                .map_or(z.name.as_str(), |v| v.1);
            let info = json!({"number":format!("R{}",i+1),"name":short(name,48),"usage":short(&z.usage,40),"target":0.0,"offset":0.0,"finish":""});
            let record = json!({"key":slot,"slot":slot,"ix":0,"info":info,"state":"linked","last_area":z.area});
            candidates.entry(slot).or_default().push(record);
        }
        self.rooms = candidates
            .into_values()
            .filter(|v| v.len() == 1)
            .flatten()
            .collect();
    }

    fn covering(&self, indices: &[usize], a: Pt, b: Pt) -> Option<Vec<usize>> {
        let len = a.v().distance(b.v());
        let mut ranges = indices
            .iter()
            .filter_map(|&i| {
                let (id, x, y) = self.walls[i];
                let [l, r] = span(a, b, x, y)?;
                (l < len - EPS && r > EPS).then_some((l, r, id))
            })
            .collect::<Vec<_>>();
        ranges.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut end = 0f64;
        for &(l, r, _) in &ranges {
            if l > end + EPS {
                return None;
            }
            end = end.max(r);
        }
        (end >= len - EPS).then(|| ranges.into_iter().map(|(_, _, id)| id).collect())
    }
    fn add_wall(&mut self, m: &Model, run: Run<'_>) {
        let Run {
            a,
            b,
            height,
            parts,
        } = run;
        let f = parts[0];
        let thick = f.thickness;
        let ops = parts
            .iter()
            .flat_map(|x| x.openings.iter())
            .collect::<Vec<_>>();
        let native = fits(a, b, height, thick, &ops);
        if !native {
            self.fallback = true;
        }
        if a.v().distance(b.v()) < MIN {
            return;
        }
        let host = self.items.len() + 1;
        let wall = if native {
            json!({"id":host,"kind":"wall","a":point(a),"b":point(b),"thick":thick,"height":height})
        } else {
            json!({"id":host,"kind":"line","a":point(a),"b":point(b)})
        };
        self.items.push(wall);
        self.walls.push((host, a, b));
        let label = format!("W-{}", f.wall);
        self.by_source
            .entry((f.token.clone(), label.clone()))
            .or_default()
            .push(host);
        self.links.push(
            json!({"item":host,"source":f.token,"label":label,"layer":"KH-WALL","native":native}),
        );
        for face in &parts {
            for i in [Some(face.from), face.to].into_iter().flatten() {
                let room = &m.zones[i].id;
                let list = self.by_room.entry(room.clone()).or_default();
                if !list.contains(&(self.walls.len() - 1)) {
                    list.push(self.walls.len() - 1);
                }
            }
        }
        for o in ops {
            if o.width() < MIN {
                continue;
            }
            let id = self.items.len() + 1;
            let (pref, kind, layer) = if o.window() {
                ("F", "window", "KH-WINDOW")
            } else {
                ("T", "door", "KH-DOOR")
            };
            let label = format!("{pref}-{}", o.id);
            let obj = if native {
                json!({"id":id,"kind":kind,"a":point(o.a),"b":point(o.b),"height":o.height,"sill":o.sill,"host":host,"thick":thick})
            } else {
                json!({"id":id,"kind":"line","a":point(o.a),"b":point(o.b)})
            };
            self.items.push(obj);
            if native {
                self.apertures.insert(id, o.id);
            }
            self.by_source
                .entry((o.token.clone(), label.clone()))
                .or_default()
                .push(id);
            let mut link =
                json!({"item":id,"source":o.token,"label":label,"layer":layer,"native":native});
            if !o.window() && native {
                self.doors = true;
                link["hinge"] = json!("unspecified");
            }
            self.links.push(link);
        }
    }

    /// Keep a link for every room edge but avoid a line across a real
    /// opening. Missing wall segments are retained as contour linework.
    pub fn mapped(&mut self, s: &Shape, a: Pt, b: Pt) -> bool {
        match s.layer {
            "KH-WALL" | "KH-WINDOW" | "KH-DOOR" => {
                let Some(ids) = self.by_source.get(&(s.key.clone(), s.label.clone())) else {
                    return false;
                };
                ids.iter().any(|id| {
                    let item = &self.items[id - 1];
                    let xy = |p: &str| Pt {
                        x: item[p]["x"].as_f64().unwrap(),
                        y: -item[p]["y"].as_f64().unwrap(),
                    };
                    inside(xy("a"), xy("b"), a, b)
                })
            }
            "KH-ZONE" | "KH-COLD" => {
                let Some(indices) = self.by_room.get(&s.key) else {
                    return false;
                };
                let Some(ids) = self.covering(indices, a, b) else {
                    return false;
                };
                for id in ids {
                    self.links
                        .push(json!({"item":id,"source":s.key,"label":s.label,"layer":s.layer}));
                }
                true
            }
            _ => false,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn p(x: f64) -> Pt {
        Pt { x, y: 0. }
    }
    fn opening(id: u32, a: f64, b: f64) -> Opening {
        Opening {
            id,
            token: format!("id/{id}"),
            kind: "window".into(),
            a: p(a),
            b: p(b),
            sill: 0.9,
            height: 1.5,
            area: (b - a).abs() * 1.5,
        }
    }
    #[test]
    fn native_guard_matches_plan_intervals() {
        let a = opening(5, 2., 1.);
        let b = opening(6, 2., 3.);
        assert!(fits(p(0.), p(3.), 2.4, 0.3, &[&a, &b]));
        assert!(!fits(p(0.), p(3.), 2.39, 0.3, &[&a]));
        assert!(!fits(p(0.), p(3.), 2.4, 0.3, &[&a, &opening(7, 1.99, 2.1)]));
        assert!(!fits(p(0.), p(3.), 2.4, 0.3, &[&opening(8, 2.1, 3.01)]));
        assert!(!fits(p(0.), p(3.), 2.4, 0., &[&a]));
    }
    #[test]
    fn interior_faces_share_one_door() {
        let mut p = Project::sample();
        let m = &mut p.cases[0].model;
        let f = m
            .faces
            .iter()
            .find(|f| f.to.is_some() && !f.openings.is_empty())
            .unwrap()
            .clone();
        let n = f.openings.len();
        let mut other = f.clone();
        let storey = m.zones[f.from].floor;
        other.from = f.to.unwrap();
        other.to = Some(f.from);
        other.a = f.b;
        other.b = f.a;
        m.faces = vec![f, other];
        let d = Drawing::from_model(m, storey);
        assert!(!d.fallback);
        assert_eq!(d.items.len(), n + 1);
        assert_eq!(d.by_room.len(), 2);
        m.faces[1].openings[0].height -= 0.1;
        assert!(Drawing::from_model(m, storey).fallback);
    }
    #[test]
    fn join_only_adjacent_faces() -> Result<()> {
        let mut p0 = Project::new_room("D", 9., 4., 3.)?;
        let m = &mut p0.cases[0].model;
        let mut f = m.faces[0].clone();
        f.a = p(0.);
        f.b = p(2.);
        f.openings = vec![opening(10, 0.5, 1.5)];
        f.thickness = 0.3;
        let mut g = f.clone();
        g.a = p(4.);
        g.b = p(2.);
        g.openings = vec![opening(11, 2., 3.)];
        let mut h = f.clone();
        h.a = p(5.);
        h.b = p(6.);
        h.openings.clear();
        m.faces = vec![f, g, h];
        let d = Drawing::from_model(m, m.zones[0].floor);
        assert_eq!(d.items.len(), 4);
        assert_eq!(d.items[0]["b"]["x"], 4.);
        assert_eq!(d.items[2]["host"], 1);
        assert_eq!(d.items[2]["sill"], 0.9);
        assert_eq!(d.items[3]["kind"], "wall");
        assert!(!d.fallback);
        m.faces[1].openings[0].sill = 9.;
        let bad = Drawing::from_model(m, m.zones[0].floor);
        assert!(bad.fallback);
        assert_eq!(bad.items[2]["kind"], "line");
        Ok(())
    }
}
