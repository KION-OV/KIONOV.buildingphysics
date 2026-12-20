//! Common geometry kernel. Coordinates in metres, faces on wall axes.
//! No default psi: a detected line is not a measured thermal bridge.
use super::components::{deck, wall, Bindings};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
pub type P = [f64; 2];
pub type Xyz = [f64; 3];
const EPS: f64 = 1e-6;
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn norm(a: P) -> f64 {
    a[0].hypot(a[1])
}
fn unit(v: P) -> P {
    let n = norm(v).max(1e-12);
    [v[0] / n, v[1] / n]
}
fn at(a: P, u: P, t: f64) -> P {
    [a[0] + u[0] * t, a[1] + u[1] * t]
}
fn xyz(p: P, z: f64) -> Xyz {
    [p[0], p[1], z]
}
fn vertex(p: P) -> (i64, i64) {
    ((p[0] * 1e6).round() as i64, (p[1] * 1e6).round() as i64)
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Boundaries {
    pub unheated: BTreeSet<String>,
    /// None means insulation in the horizontal ceiling.
    pub insulated_roof: Option<String>,
    pub buried: BTreeSet<u32>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Storey {
    pub id: String,
    pub name: String,
    pub z: f64,
    pub clear: f64,
    pub slab: f64,
    pub outline: Vec<P>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Body {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub floor: Option<usize>,
    pub z: f64,
    pub depth: f64,
    pub ring: Vec<P>,
    pub holes: Vec<Vec<P>>,
    pub pitch: f64,
    pub normal: P,
    pub ridge: f64,
    pub area: f64,
}
impl Boundaries {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
}
impl Body {
    pub fn level(&self, p: P) -> f64 {
        let d = |q| (dot(q, self.normal) - self.ridge).abs();
        self.z
            + (self.ring.iter().copied().map(d).fold(0., f64::max) - d(p))
                * self.pitch.to_radians().tan()
    }
    pub fn crossing(&self, a: P, b: P) -> Option<f64> {
        let x = dot(a, self.normal) - self.ridge;
        let y = dot(b, self.normal) - self.ridge;
        (x * y < 0.).then(|| x / (x - y))
    }
    /// Integral of additional gable height along an axis.
    pub fn extra(&self, a: P, b: P, ceiling: f64) -> f64 {
        let h = |p| (self.level(p) - ceiling).max(0.);
        let m = self.crossing(a, b).unwrap_or(0.5);
        let c = at(a, sub(b, a), m);
        norm(sub(b, a)) * 0.5 * (m * h(a) + h(c) + (1. - m) * h(b))
    }
    /// Sum over triangles. Split across the ridge so both halves are planar.
    pub fn volume(&self, tri: [P; 3], base: f64) -> f64 {
        let mut sum = 0.;
        for sign in [-1., 1.] {
            let mut ring = Vec::new();
            for i in 0..3 {
                let (a, b) = (tri[i], tri[(i + 1) % 3]);
                if (dot(a, self.normal) - self.ridge) * sign >= 0. {
                    ring.push(a)
                }
                if let Some(t) = self.crossing(a, b) {
                    ring.push(at(a, sub(b, a), t))
                }
            }
            for j in 2..ring.len() {
                let (a, b, c) = (ring[0], ring[j - 1], ring[j]);
                sum += cross(sub(a, b), sub(c, b)).abs()
                    * (self.level(a) + self.level(b) + self.level(c) - 3. * base)
                    / 6.;
            }
        }
        sum
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Shell {
    pub ground: usize,
    pub levels: Vec<Storey>,
    pub bodies: Vec<Body>,
    pub voids: BTreeMap<usize, Vec<Vec<P>>>,
    pub boundary: Boundaries,
}
impl Shell {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn roof(&self, floor: usize) -> Option<&Body> {
        let id = self.boundary.insulated_roof.as_ref()?;
        self.bodies
            .iter()
            .find(|r| r.kind == "roof" && r.floor == Some(floor) && r.id == *id)
    }
    pub fn flip_y(&mut self) {
        for b in &mut self.bodies {
            b.normal[1] *= -1.;
            for p in b.ring.iter_mut().chain(b.holes.iter_mut().flatten()) {
                p[1] *= -1.;
            }
        }
        for p in self
            .voids
            .values_mut()
            .flatten()
            .flatten()
            .chain(self.levels.iter_mut().flat_map(|l| &mut l.outline))
        {
            p[1] *= -1.;
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Corner,
    Reentrant,
    Partition,
    Seam,
    Slab,
    Roof,
    Ground,
    Exposed,
    Step,
    Head,
    Jamb,
    Sill,
    DoorHead,
    DoorJamb,
    Threshold,
    Balcony,
}
impl Kind {
    pub fn name(self, it: bool) -> &'static str {
        use Kind::*;
        let (a, b) = match self {
            Corner => ("Außenecke", "Angolo esterno"),
            Reentrant => ("Innenecke", "Angolo interno"),
            Partition => ("Innenwand", "Tramezzo"),
            Seam => ("Aufbauwechsel", "Cambio di tipo"),
            Slab => ("Deckenrand", "Bordo solaio"),
            Roof => ("Dachrand", "Bordo tetto"),
            Ground => ("Sockel", "Basamento"),
            Exposed => ("Auskragung", "Aggetto"),
            Step => ("Rücksprung", "Arretramento"),
            Head => ("Fenstersturz", "Architrave"),
            Jamb => ("Fensterlaibung", "Spalletta"),
            Sill => ("Fensterbank", "Davanzale"),
            DoorHead => ("Türsturz", "Architrave porta"),
            DoorJamb => ("Türlaibung", "Spalletta porta"),
            Threshold => ("Türschwelle", "Soglia"),
            Balcony => ("Kragplatte", "Sbalzo soletta"),
        };
        if it {
            b
        } else {
            a
        }
    }
    pub fn group(self) -> usize {
        use Kind::*;
        match self {
            Corner | Reentrant | Partition | Seam => 1,
            Slab | Roof | Ground | Exposed | Step | Balcony => 2,
            _ => 3,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Line {
    pub kind: Kind,
    pub floor: usize,
    pub zones: Vec<usize>,
    pub parts: Vec<String>,
    pub a: Xyz,
    pub b: Xyz,
    pub metres: f64,
    pub angle: Option<f64>,
}
impl Line {
    pub fn label(&self) -> String {
        self.parts
            .iter()
            .map(|k| {
                if let Some((a, b)) = k.split_once('-') {
                    if let Ok(i) = b.parse::<u32>() {
                        format!("{a}-{i:02}")
                    } else {
                        match a {
                            "D" => "GD",
                            "B" => "BP",
                            "R" => "DA",
                            _ => a,
                        }
                        .to_string()
                    }
                } else {
                    k.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" / ")
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Graph {
    pub lines: Vec<Line>,
    pub issues: Vec<String>,
}
impl Graph {
    pub fn length(&self) -> f64 {
        self.lines.iter().map(|l| l.metres).sum()
    }
    fn add(
        &mut self,
        kind: Kind,
        floor: usize,
        zones: Vec<usize>,
        parts: Vec<String>,
        mut a: Xyz,
        mut b: Xyz,
        angle: Option<f64>,
    ) {
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        let metres = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
        if metres > EPS && metres.is_finite() {
            self.lines.push(Line {
                kind,
                floor,
                zones,
                parts,
                a,
                b,
                metres,
                angle,
            })
        }
    }
}
pub struct Room {
    pub id: String,
    pub floor: usize,
    pub z: f64,
    pub h: f64,
    pub outline: Vec<P>,
}
pub struct Edge {
    pub wall: u32,
    pub room: usize,
    pub other: Option<usize>,
    pub a: P,
    pub b: P,
    pub n: P,
    pub openings: Vec<Hole>,
}
pub struct Hole {
    pub key: String,
    pub glass: bool,
    pub a: P,
    pub b: P,
    pub sill: f64,
    pub h: f64,
}
pub struct Geometry {
    pub rooms: Vec<Room>,
    pub edges: Vec<Edge>,
    pub contacts: BTreeSet<String>,
}

#[macro_export]
macro_rules! joint_geometry {
    ($model:expr,$is_window:expr) => {{
        use $crate::library::joints::{Edge, Geometry, Hole, Room};
        let m = $model;
        let rooms = m
            .zones
            .iter()
            .map(|z| Room {
                id: z.id.clone(),
                floor: z.floor,
                z: z.z,
                h: z.height,
                outline: (if z.axes.len() >= 3 {
                    &z.axes
                } else {
                    &z.contour
                })
                .iter()
                .map(|q| [q.x, q.y])
                .collect(),
            })
            .collect();
        let edges = m
            .faces
            .iter()
            .map(|f| Edge {
                wall: f.wall,
                room: f.from,
                other: f.to,
                a: [f.a.x, f.a.y],
                b: [f.b.x, f.b.y],
                n: [f.outward.x, f.outward.y],
                openings: f
                    .openings
                    .iter()
                    .map(|o| {
                        let glass = ($is_window)(o);
                        Hole {
                            key: if glass {
                                $crate::library::components::window(o.id)
                            } else {
                                $crate::library::components::door(o.id)
                            },
                            glass,
                            a: [o.a.x, o.a.y],
                            b: [o.b.x, o.b.y],
                            sill: o.sill,
                            h: o.height,
                        }
                    })
                    .collect(),
            })
            .collect();
        let contacts = m
            .horizontal
            .iter()
            .filter(|d| !d.junction)
            .map(|d| {
                $crate::library::components::deck(
                    &m.zones[d.from].id,
                    d.to.map(|i| m.zones[i].id.as_str()),
                    d.top,
                )
            })
            .collect();
        Geometry {
            rooms,
            edges,
            contacts,
        }
    }};
}
fn contains(poly: &[P], p: P) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}
fn crossings(a: P, u: P, len: f64, c: P, d: P, ts: &mut Vec<f64>) {
    let v = sub(d, c);
    let w = sub(c, a);
    let div = cross(u, v);
    if div.abs() < 1e-10 {
        if cross(w, u).abs() < EPS {
            ts.extend([dot(w, u), dot(sub(d, a), u)])
        }
    } else {
        let r = cross(w, u) / div;
        let t = cross(w, v) / div;
        if (-EPS..=1. + EPS).contains(&r) && t > 0. && t < len {
            ts.push(t)
        }
    }
}
impl Geometry {
    pub fn scan(&self, shell: &Shell, parts: &Bindings) -> Graph {
        use Kind::*;
        let mut g = Graph::default();
        let mut vertices = BTreeMap::<_, Vec<(&Edge, P)>>::new();
        let mut holes = BTreeMap::<String, Vec<(&Edge, &Hole)>>::new();
        let mut levels = BTreeMap::<usize, Vec<usize>>::new();
        for (i, r) in self.rooms.iter().enumerate() {
            levels.entry(r.floor).or_default().push(i);
        }
        let mut budget = 8_000_000usize;
        for e in &self.edges {
            let r = &self.rooms[e.room];
            let u = unit(sub(e.b, e.a));
            let len = norm(sub(e.b, e.a));
            if len < EPS {
                g.issues.push(wall(e.wall, e.other.is_none()));
                continue;
            }
            for (p, q) in [(e.a, e.b), (e.b, e.a)] {
                vertices
                    .entry((r.floor, vertex(p)))
                    .or_default()
                    .push((e, q));
            }
            if e.other.is_some() {
                continue;
            }
            for o in &e.openings {
                holes.entry(o.key.clone()).or_default().push((e, o));
            }
            for top in [true, false] {
                let next = if top {
                    Some(r.floor + 1)
                } else {
                    r.floor.checked_sub(1)
                };
                let adjacent = next
                    .and_then(|k| levels.get(&k))
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                let roof = shell.roof(r.floor).filter(|_| top);
                let z = if top { r.z + r.h } else { r.z };
                let mut ts = vec![0., len];
                let mut skips = vec![];
                for op in &e.openings {
                    if (!top && op.sill.abs() < EPS)
                        || (top && (op.sill + op.h - r.h).abs() < EPS && roof.is_none())
                    {
                        let (x, y) = (dot(sub(op.a, e.a), u), dot(sub(op.b, e.a), u));
                        skips.push((x.min(y), x.max(y)));
                        ts.extend([x, y]);
                    }
                }
                if let Some(t) = roof.and_then(|v| v.crossing(e.a, e.b)) {
                    ts.push(t * len)
                }
                let mut polys = Vec::new();
                for &i in adjacent {
                    polys.push(&self.rooms[i].outline);
                }
                let plates: Vec<_> = shell
                    .bodies
                    .iter()
                    .filter(|v| v.kind == "slab" && (v.z - z).abs() <= v.depth + 0.15)
                    .collect();
                for b in &plates {
                    polys.push(&b.ring);
                    polys.extend(&b.holes);
                }
                let cost = polys.iter().map(|p| p.len()).sum::<usize>();
                if cost > budget {
                    g.issues.push("Limit · Geometrie / geometria".into());
                    return g;
                }
                budget -= cost;
                for poly in polys {
                    for i in 0..poly.len() {
                        crossings(e.a, u, len, poly[i], poly[(i + 1) % poly.len()], &mut ts)
                    }
                }
                ts.retain(|t| *t >= 0. && *t <= len);
                ts.sort_by(f64::total_cmp);
                ts.dedup_by(|a, b| (*a - *b).abs() < EPS);
                for s in ts.windows(2) {
                    let mid = (s[0] + s[1]) / 2.;
                    if skips.iter().any(|&(a, b)| a < mid && mid < b) {
                        continue;
                    }
                    let p = at(e.a, u, mid);
                    let pi = at(p, e.n, -1e-4);
                    let po = at(p, e.n, 1e-4);
                    if budget < cost {
                        g.issues.push("Limit · Geometrie / geometria".into());
                        return g;
                    }
                    budget -= cost;
                    let neighbor = |x: P| {
                        adjacent
                            .iter()
                            .copied()
                            .find(|&j| contains(&self.rooms[j].outline, x))
                    };
                    let (inside, outside) = (neighbor(pi), neighbor(po));
                    // A flush facade belongs to the lower storey only.
                    if !top && inside.is_some() && outside.is_none() {
                        continue;
                    }
                    let mut keys = vec![wall(e.wall, true)];
                    let mut zones = vec![e.room];
                    let kind = if let Some(other) = inside {
                        zones.push(other);
                        let n = &self.rooms[other];
                        if let Some(outer) = outside {
                            let key = deck(&self.rooms[outer].id, None, !top);
                            keys.push(key);
                            if !zones.contains(&outer) {
                                zones.push(outer)
                            }
                            if top {
                                Exposed
                            } else {
                                Step
                            }
                        } else {
                            keys.push(deck(&r.id, Some(&n.id), top));
                            if let Some(edge) = self.edges.iter().find(|q| {
                                q.room == other
                                    && q.other.is_none()
                                    && cross(sub(p, q.a), unit(sub(q.b, q.a))).abs() < EPS
                                    && dot(sub(p, q.a), sub(p, q.b)) <= EPS
                            }) {
                                keys.push(wall(edge.wall, true));
                            }
                            Slab
                        }
                    } else {
                        keys.push(deck(&r.id, None, top));
                        if top {
                            Roof
                        } else if r.floor <= shell.ground {
                            Ground
                        } else {
                            Exposed
                        }
                    };
                    let plate = plates.iter().find(|v| {
                        contains(&v.ring, po)
                            && contains(&v.ring, pi)
                            && !v.holes.iter().any(|q| contains(q, po) || contains(q, pi))
                    });
                    let kind = if let Some(v) = plate.filter(|_| kind == Slab || kind == Step) {
                        keys.push(format!("P-{}", v.id));
                        Balcony
                    } else {
                        kind
                    };
                    let point = |t| {
                        let xy = at(e.a, u, t);
                        xyz(xy, roof.map_or(z, |v| v.level(xy)))
                    };
                    g.add(kind, r.floor, zones, keys, point(s[0]), point(s[1]), None);
                }
            }
        }
        for ((floor, pt), es) in vertices {
            let p = [pt.0 as f64 / 1e6, pt.1 as f64 / 1e6];
            let mut ext: Vec<_> = es.iter().filter(|(e, _)| e.other.is_none()).collect();
            if ext.is_empty() {
                continue;
            }
            if ext.len() != 2 {
                g.issues.push(format!("{} · {} / {}", floor, p[0], p[1]));
                continue;
            }
            ext.sort_by_key(|(e, _)| e.wall);
            let ((f, q), (b, s)) = (*ext[0], *ext[1]);
            let r = &self.rooms[f.room];
            let other = &self.rooms[b.room];
            let z = r.z.max(other.z);
            let end = shell
                .roof(floor)
                .map_or((r.z + r.h).min(other.z + other.h), |v| v.level(p));
            let low = xyz(p, z);
            let high = xyz(p, end);
            let mut ids = vec![f.room];
            if f.room != b.room {
                ids.push(b.room)
            }
            let a = unit(sub(q, p));
            let c = unit(sub(s, p));
            let angle = dot(a, c).clamp(-1., 1.).acos().to_degrees();
            let k1 = wall(f.wall, true);
            let k2 = wall(b.wall, true);
            if cross(a, c).abs() > 1e-5 {
                let inward = dot(f.n, c) > 0.;
                g.add(
                    if inward { Reentrant } else { Corner },
                    floor,
                    ids.clone(),
                    vec![k1.clone(), k2.clone()],
                    low,
                    high,
                    Some(if inward { 360. - angle } else { angle }),
                );
            } else if f.wall != b.wall && parts.assignments.get(&k1) != parts.assignments.get(&k2) {
                g.add(
                    Seam,
                    floor,
                    ids.clone(),
                    vec![k1.clone(), k2.clone()],
                    low,
                    high,
                    Some(180.),
                );
            }
            let mut used = BTreeSet::new();
            for (e, v) in es.iter().filter(|(e, _)| e.other.is_some()) {
                if !used.insert(e.wall) {
                    continue;
                }
                let mut kk = vec![k1.clone(), wall(e.wall, false)];
                if k2 != k1 {
                    kk.push(k2.clone());
                }
                let h = &self.rooms[e.room];
                let top = end.min(h.z + h.h);
                g.add(
                    Partition,
                    floor,
                    ids.clone(),
                    kk,
                    low,
                    xyz(p, top),
                    Some(dot(a, unit(sub(*v, p))).clamp(-1., 1.).acos().to_degrees()),
                );
            }
        }
        // A window split by room boundaries has one perimeter, not four edges per fragment.
        for (key, items) in holes {
            let (f, first) = items[0];
            let r = &self.rooms[f.room];
            let mut axis = unit(sub(first.b, first.a));
            if axis[0] < 0. || (axis[0] == 0. && axis[1] < 0.) {
                axis = [-axis[0], -axis[1]];
            }
            let origin = first.a;
            let mut spans = Vec::new();
            let mut ok = true;
            for (e, o) in items {
                let a = dot(sub(o.a, origin), axis);
                let b = dot(sub(o.b, origin), axis);
                ok &= e.wall == f.wall
                    && self.rooms[e.room].floor == r.floor
                    && (o.sill - first.sill).abs() < EPS
                    && (o.h - first.h).abs() < EPS
                    && cross(sub(o.a, origin), axis).abs() < EPS
                    && cross(sub(o.b, origin), axis).abs() < EPS;
                spans.push((a.min(b), a.max(b), e.room));
            }
            spans.sort_by(|x, y| x.0.total_cmp(&y.0));
            if !ok || spans.windows(2).any(|p| (p[1].0 - p[0].1).abs() > EPS) {
                g.issues.push(key);
                continue;
            }
            let (l, _, i) = spans[0];
            let (_, h, j) = *spans.last().unwrap();
            let a = at(origin, axis, l);
            let b = at(origin, axis, h);
            let z = r.z + first.sill;
            let t = z + first.h;
            let ids = spans
                .iter()
                .map(|v| v.2)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>();
            let parts = vec![wall(f.wall, true), key];
            for (k, v) in [
                (if first.glass { Head } else { DoorHead }, t),
                (if first.glass { Sill } else { Threshold }, z),
            ] {
                g.add(
                    k,
                    r.floor,
                    ids.clone(),
                    parts.clone(),
                    xyz(a, v),
                    xyz(b, v),
                    None,
                );
            }
            for (p, m) in [(a, i), (b, j)] {
                g.add(
                    if first.glass { Jamb } else { DoorJamb },
                    r.floor,
                    vec![m],
                    parts.clone(),
                    xyz(p, z),
                    xyz(p, t),
                    None,
                );
            }
        }
        g.lines.sort_by(|a, b| {
            (a.kind, a.floor, &a.parts)
                .cmp(&(b.kind, b.floor, &b.parts))
                .then_with(|| a.a.partial_cmp(&b.a).unwrap_or(std::cmp::Ordering::Equal))
        });
        g
    }
}
