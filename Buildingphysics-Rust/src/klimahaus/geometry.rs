//! Derivation of the external thermal boundary (Annex 8, appendix A).
//! CAD axes stay untouched. Each oriented edge contributes its strip up to
//! the mitered exterior corner to the adjacent heated room.
use super::*;
use glam::DVec2;
use serde::Deserialize;
pub mod atria;
pub mod roof;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Foundation {
    #[default]
    Unspecified,
    Strip,
    Raft,
    Ventilated,
    Insulated,
    FoamGlass,
}
impl Foundation {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unspecified => l.t("Anschluss noch offen", "Nodo da definire"),
            Self::Strip => l.t("F1 · Streifenfundament", "F1 · Fondazione continua"),
            Self::Raft => l.t("F2 · Gründungsplatte", "F2 · Platea di fondazione"),
            Self::Ventilated => l.t("F4 · Belüftete Bodenplatte", "F4 · Vespaio aerato"),
            Self::Insulated => l.t("F5 · Belüftet, unten gedämmt", "F5 · Vespaio isolato sotto"),
            Self::FoamGlass => l.t("F6 · Schaumglasschotter", "F6 · Vetro cellulare granulare"),
        }
    }
}
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Gauge {
    pub foundation: Foundation,
    pub floor_depth_mm: Option<f64>,
    pub roof_depth_mm: Option<f64>,
}
impl Gauge {
    pub fn validate(self) -> Result<()> {
        for d in [self.floor_depth_mm, self.roof_depth_mm]
            .into_iter()
            .flatten()
        {
            ensure!(
                (0.1..=10000.).contains(&d),
                "Höhenbezug in mm / Riferimento quota in mm"
            );
        }
        Ok(())
    }
}
#[derive(Serialize, Debug)]
pub struct Band {
    pub floor: usize,
    pub base_m: f64,
    pub top_m: f64,
    pub gross_m2: f64,
    pub gross_m3: f64,
    pub outer: Vec<Vec<Pt>>,
}
#[derive(Serialize, Debug)]
pub struct Exterior {
    pub gauge: Gauge,
    #[serde(skip)]
    pub(crate) prisms: Vec<Prism>,
    pub bands: BTreeMap<usize, Band>,
    pub wall_m2: Vec<Option<f64>>,
    pub wall_span: Vec<Option<[Pt; 2]>>,
    pub levels: Vec<[f64; 2]>,
    pub space_m2: Vec<f64>,
    pub space_m3: Vec<f64>,
    pub deck_m2: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub roofs: BTreeMap<String, roof::Roof>,
    pub issues: BTreeSet<String>,
}
/// Store the outside strips and the separate ceiling and floor allowances.
/// A stepped cap uses the area-weighted allowance, never the maximum level.
#[derive(Clone, Debug, Default)]
pub(crate) struct Prism {
    pub edges: Vec<[Pt; 4]>,
    pub allowance_m: [f64; 2],
    pub stepped: bool,
    pub deck_shares: BTreeMap<String, f64>,
}
#[derive(Clone, Copy, Debug)]
struct Edge {
    start: DVec2,
    end: DVec2,
    n: DVec2,
    face: usize,
    zone: usize,
    half: f64,
}
impl Edge {
    fn offset(self) -> DVec2 {
        self.n * self.half
    }
    fn dir(self) -> DVec2 {
        (self.end - self.start).normalize()
    }
}
fn snap(v: DVec2) -> (i64, i64) {
    (
        (v.x * 100000.).round() as i64,
        (v.y * 100000.).round() as i64,
    )
}
fn corner(a: Edge, b: Edge) -> Result<DVec2> {
    let j = (a.end + b.start) * 0.5;
    let u = a.dir();
    let v = b.dir();
    let den = u.perp_dot(v);
    if den.abs() <= 1e-8 {
        ensure!(
            u.dot(v) > 0. && (a.half - b.half).abs() <= 1e-5,
            "Dickenversatz in gerader Flucht / Salto di spessore in linea"
        );
        return Ok(j + a.offset());
    }
    let p = j + a.offset() + u * (b.offset() - a.offset()).perp_dot(v) / den;
    ensure!(
        p.is_finite() && p.distance(j) < (a.half + b.half) * 10.,
        "Spitzer Eckanschluss / Angolo acuto"
    );
    Ok(p)
}
fn signed(pts: &[DVec2]) -> f64 {
    let anchor = pts[0];
    pts.iter()
        .zip(pts.iter().cycle().skip(1))
        .map(|(a, b)| (*a - anchor).perp_dot(*b - anchor))
        .sum::<f64>()
        * 0.5
}
fn crosses(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let orient = |a: DVec2, b: DVec2, c: DVec2| (b - a).perp_dot(c - a);
    let common =
        |x: DVec2, y: DVec2, p: DVec2| orient(x, y, p).abs() < 1e-8 && (p - x).dot(p - y) <= 1e-9;
    (orient(a, b, c) * orient(a, b, d) < 0. && orient(c, d, a) * orient(c, d, b) < 0.)
        || common(a, b, c)
        || common(a, b, d)
        || common(c, d, a)
        || common(c, d, b)
}
fn rings(edges: &[Edge]) -> Result<Vec<Vec<usize>>> {
    let mut start = BTreeMap::new();
    for (i, e) in edges.iter().enumerate() {
        ensure!(
            e.start.distance(e.end) > 1e-5 && e.half > 0. && e.half < 5.,
            "Wandlänge oder Dicke / Lunghezza o spessore"
        );
        ensure!(
            start.insert(snap(e.start), i).is_none(),
            "Mehrdeutige Hüllenecke / Vertice ambiguo"
        );
    }
    let mut rings = vec![];
    while let Some((&p, _)) = start.first_key_value() {
        let mut ring = vec![];
        let mut next = p;
        loop {
            let i = start
                .remove(&next)
                .context("Offene Außenkontur / Perimetro esterno aperto")?;
            ring.push(i);
            next = snap(edges[i].end);
            if next == p {
                break;
            }
        }
        ensure!(ring.len() >= 3, "Außenkontur / Perimetro");
        rings.push(ring);
    }
    Ok(rings)
}
fn boundary(
    edges: &[Edge],
    zone_areas: &mut [f64],
    spans: &mut [Option<[Pt; 2]>],
) -> Result<Vec<Vec<Pt>>> {
    let rings = rings(edges)?;
    let mut outlines = vec![];
    let mut segments = Vec::<(DVec2, DVec2)>::new();
    for ring in rings {
        let n = ring.len();
        let outer = (0..n)
            .map(|i| corner(edges[ring[(i + n - 1) % n]], edges[ring[i]]))
            .collect::<Result<Vec<_>>>()?;
        let axes = ring.iter().map(|&i| edges[i].start).collect::<Vec<_>>();
        ensure!(
            signed(&axes) * signed(&outer) > 1e-8,
            "Konturrichtung / Verso del contorno"
        );
        for (i, &j) in ring.iter().enumerate() {
            let e = edges[j];
            let (a, b) = (outer[i], outer[(i + 1) % n]);
            ensure!(
                (b - a).dot(e.dir()) > 1e-5,
                "Außenmaß nicht positiv / Misura esterna non positiva"
            );
            let strip = signed(&[e.start, a, b, e.end]);
            ensure!(strip >= -1e-6, "Versatz / Offset");
            zone_areas[e.zone] += strip;
            spans[e.face] = Some([a.into(), b.into()]);
            for (k, &(c, d)) in segments.iter().enumerate() {
                if i > 0 && k + 1 == segments.len() || i == n - 1 && k + n - 1 == segments.len() {
                    continue;
                }
                ensure!(
                    !crosses(a, b, c, d),
                    "Schnitt der Außenkontur / Autointersezione contorno"
                );
            }
            segments.push((a, b));
        }
        outlines.push(outer.into_iter().map(Pt::from).collect());
    }
    Ok(outlines)
}
fn depth(c: &Case, key: &str) -> Option<f64> {
    c.parts
        .get(key)
        .map(|s| s.part.layers.iter().map(|v| v.mm * 0.001).sum::<f64>())
        .filter(|v| *v > 0. && *v <= 10.)
}
/// For a shared slab, the vertical difference of the finished floor levels
/// is authoritative. A differing assembly thickness remains visible as a check.
#[derive(Clone)]
struct Side {
    key: String,
    other: Option<usize>,
    area: f64,
}
/// Free room grids in buildingphysics use clear interior lengths. Split
/// partition thickness between adjacent rooms and insert the slab thickness
/// once between storeys. Imported Plan drawings already have their own axes.
pub(crate) fn measured_model(c: &Case) -> Result<Option<Model>> {
    if !c.model.free_depth {
        return Ok(None);
    }
    let mut m = c.model.clone();
    let mut shifts = BTreeMap::<usize, Vec<(f64, f64)>>::new();
    for f in &m.faces {
        if let Some(other) = f.to {
            ensure!(
                (f.a.x - f.b.x).abs() < 0.00001 && other < m.zones.len(),
                "Raumraster / Griglia"
            );
            let list = shifts.entry(m.zones[f.from].floor).or_default();
            if !list.iter().any(|(x, _)| (*x - f.a.x).abs() < 1e-6) {
                list.push((f.a.x, f.thickness));
            }
        }
    }
    let offset = |floor: usize, x: f64| {
        shifts
            .get(&floor)
            .into_iter()
            .flatten()
            .map(|(at, d)| {
                if (x - at).abs() <= 1e-6 {
                    d * 0.5
                } else if x > *at {
                    *d
                } else {
                    0.
                }
            })
            .sum::<f64>()
    };
    let mut level = BTreeMap::<usize, f64>::new();
    for d in m.deck_rows().into_iter().filter(|d| d.to.is_some()) {
        let floor = m.zones[if d.top { d.from } else { d.to.unwrap() }].floor;
        if let Some(v) = depth(c, &m.slab_key(d)) {
            if let Some(old) = level.insert(floor, v) {
                ensure!(
                    (old - v).abs() < 0.002,
                    "Unterschiedliche Rasterdecken / Solai della griglia diversi"
                );
            }
        }
    }
    for z in &mut m.zones {
        z.z += level.range(..z.floor).map(|(_, v)| v).sum::<f64>();
        for p in &mut z.axes {
            p.x += offset(z.floor, p.x);
        }
        let shift = offset(
            z.floor,
            z.contour.iter().map(|p| p.x).sum::<f64>() / z.contour.len() as f64,
        );
        for p in &mut z.contour {
            p.x += shift;
        }
    }
    for f in &mut m.faces {
        let floor = m.zones[f.from].floor;
        for p in [&mut f.a, &mut f.b] {
            p.x += offset(floor, p.x);
        }
        for o in &mut f.openings {
            for p in [&mut o.a, &mut o.b] {
                p.x += offset(floor, p.x);
            }
        }
    }
    Ok(Some(m))
}
fn chains(
    m: &Model,
    selected: impl Fn(usize) -> bool + Copy,
) -> Result<BTreeMap<usize, Vec<Edge>>> {
    let mut edges = BTreeMap::<usize, Vec<Edge>>::new();
    let mut seen = BTreeSet::new();
    for (i, f) in m.faces.iter().enumerate() {
        let back = f.to.is_some_and(selected);
        if selected(f.from) == back {
            continue;
        }
        let zone = if back { f.to.unwrap() } else { f.from };
        let n = f.outward.v().normalize() * if back { -1. } else { 1. };
        let (mut a, mut b) = (f.a.v(), f.b.v());
        if (b - a).perp_dot(n) > 0. {
            std::mem::swap(&mut a, &mut b);
        }
        if !seen.insert((f.wall, zone, snap(a), snap(b))) {
            continue;
        }
        ensure!(
            n.is_finite() && (b - a).normalize().dot(n).abs() < 0.0001,
            "Wandnormalen / Normali pareti"
        );
        let floor = m.zones[zone].floor;
        edges.entry(floor).or_default().push(Edge {
            start: a,
            end: b,
            n,
            face: i,
            zone,
            half: f.thickness * if m.free_depth && f.outside() { 1. } else { 0.5 },
        });
    }
    Ok(edges)
}

/// Oriented outer axes for a single connected group of rooms on one floor.
/// Both sides of a partition belong to the same group, so the partition
/// itself contributes no perimeter. Courtyards and disjoint rings need a
/// separate survey. Do not lose their area by silently joining polygons.
pub(crate) fn group_axes<'a>(
    m: &'a Model,
    rooms: &BTreeSet<usize>,
) -> Option<(Vec<Pt>, Vec<&'a Face>)> {
    use atria::polygon::{contained, simple};
    if rooms.is_empty() || m.free_depth || rooms.iter().any(|&i| i >= m.zones.len()) {
        return None;
    }
    let inside = |i| rooms.contains(&i);
    let mut chains = chains(m, inside).ok()?;
    if chains.len() != 1 {
        return None;
    }
    let (floor, edges) = chains.pop_first()?;
    let rings = rings(&edges).ok()?;
    let [order] = rings.as_slice() else {
        return None;
    };
    let axes = order
        .iter()
        .map(|&i| Pt::from(edges[i].start))
        .collect::<Vec<_>>();
    if !simple(&axes) {
        return None;
    }
    let mut sum = 0.;
    for &i in rooms {
        let z = &m.zones[i];
        if z.floor != floor || !simple(&z.axes) || !contained(&z.axes, &axes) {
            return None;
        }
        sum += area(&z.axes);
    }
    if (area(&axes) - sum).abs() > 1e-6 * sum.max(1.) {
        return None;
    }
    // Keep coincident faces in the wall lookup. Inconsistent depths
    // must prevent the offset, including on an otherwise closed path.
    let walls = m
        .faces
        .iter()
        .filter(|f| inside(f.from) != f.to.is_some_and(inside))
        .collect();
    Some((axes, walls))
}

pub fn derive(c: &Case, m: &Model, gauge: Gauge) -> Result<Exterior> {
    gauge.validate()?;
    let heated =
        |i: usize| m.zones[i].inside && !m.shell.boundary.unheated.contains(&m.zones[i].id);
    let mut ext = Exterior {
        gauge,
        prisms: vec![Prism::default(); m.zones.len()],
        bands: BTreeMap::new(),
        wall_m2: vec![None; m.faces.len()],
        wall_span: vec![None; m.faces.len()],
        levels: vec![[0.; 2]; m.zones.len()],
        space_m2: m
            .zones
            .iter()
            .enumerate()
            .map(|(i, z)| if heated(i) { area(z.outline()) } else { 0. })
            .collect(),
        space_m3: vec![0.; m.zones.len()],
        deck_m2: BTreeMap::new(),
        roofs: BTreeMap::new(),
        issues: BTreeSet::new(),
    };
    let mut sides = vec![[Vec::<Side>::new(), Vec::new()]; m.zones.len()];
    for d in m.deck_rows() {
        let key = m.slab_key(d);
        sides[d.from][d.top as usize].push(Side {
            key: key.clone(),
            other: d.to,
            area: d.area,
        });
        if let Some(other) = d.to {
            sides[other][(!d.top) as usize].push(Side {
                key,
                other: Some(d.from),
                area: d.area,
            });
        }
    }
    let edges = chains(m, heated)?;
    let mut strips = vec![Vec::<[DVec2; 4]>::new(); m.zones.len()];
    for (floor, chain) in edges {
        let outer = boundary(&chain, &mut ext.space_m2, &mut ext.wall_span)?;
        for edge in &chain {
            let [a, b] = ext.wall_span[edge.face].context("Außenkante / Bordo esterno")?;
            ext.prisms[edge.zone]
                .edges
                .push([edge.start.into(), a, b, edge.end.into()]);
            if m.shell.roof(floor).is_some() {
                strips[edge.zone].push([edge.start, a.v(), b.v(), edge.end]);
            }
        }
        let gross = outer
            .iter()
            .map(|pts| signed(&pts.iter().map(|p| p.v()).collect::<Vec<_>>()))
            .sum::<f64>();
        let zone_sum = m
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| z.floor == floor)
            .map(|(i, _)| ext.space_m2[i])
            .sum::<f64>();
        ensure!(
            gross > 0. && (gross - zone_sum).abs() <= 0.001 + 1e-6 * gross,
            "Geschoss {floor} · Achsen und Räume passen nicht zusammen / Piano {floor} · Assi e locali non coincidono"
        );
        ext.bands.insert(
            floor,
            Band {
                floor,
                base_m: f64::INFINITY,
                top_m: f64::NEG_INFINITY,
                gross_m2: gross,
                gross_m3: 0.,
                outer,
            },
        );
    }
    for (i, z) in m.zones.iter().enumerate().filter(|(i, _)| heated(*i)) {
        let a = ext.space_m2[i];
        let mut height = z.height;
        let mut lower = z.z;
        let mut upper = z.z + z.height;
        for (face, decks) in sides[i].iter().enumerate() {
            let top = face == 1;
            if decks.is_empty() {
                ext.issues.insert("missing-cap".into());
                continue;
            }
            let total = decks.iter().map(|d| d.area).sum::<f64>();
            ensure!(total > 1e-5, "Deckenfläche / Superficie solaio");
            let mut offsets = vec![];
            let mut active = 0;
            for d in decks {
                let link = d.other.filter(|j| heated(*j));
                let depth = depth(c, &d.key);
                let mut extra = 0.;
                if let Some(other) = link {
                    if top {
                        let gap = m.zones[other].z - z.z - z.height;
                        ensure!(gap >= -0.001, "Geschossüberschneidung / Piani sovrapposti");
                        extra = gap.max(0.);
                        if m.free_depth && depth.is_none() {
                            ext.issues.insert("cap-thickness".into());
                        }
                        if depth.is_some_and(|v| (v - extra).abs() > 0.002) {
                            ext.issues.insert("slab-difference".into());
                        }
                    }
                } else {
                    active += 1;
                    ext.deck_m2.insert(d.key.clone(), a * d.area / total);
                    ext.prisms[i]
                        .deck_shares
                        .insert(d.key.clone(), d.area / total);
                    let ground = !top && d.other.is_none() && z.floor <= m.shell.ground;
                    let manual = if ground {
                        if gauge.foundation == Foundation::Unspecified
                            || gauge.foundation != Foundation::Raft
                                && gauge.floor_depth_mm.is_none()
                        {
                            ext.issues.insert("foundation".into());
                        }
                        gauge.floor_depth_mm
                    } else if top && d.other.is_none() {
                        gauge.roof_depth_mm
                    } else {
                        None
                    };
                    let measured = manual.map(|d| d * 0.001).or(depth);
                    if measured.is_none() {
                        ext.issues.insert("cap-thickness".into());
                    }
                    extra = measured.unwrap_or_default();
                }
                offsets.push(extra);
                ext.prisms[i].allowance_m[face] += extra * d.area / total;
                height += extra * d.area / total;
            }
            if offsets.iter().any(|d| (*d - offsets[0]).abs() > 0.002)
                || active > 0 && active != decks.len()
                || active > 1
                    && decks
                        .iter()
                        .any(|d| d.other.is_none() != decks[0].other.is_none())
            {
                ext.issues.insert("stepped-cap".into());
                ext.prisms[i].stepped = true;
            }
            let edge = offsets.into_iter().fold(0., f64::max);
            if top {
                upper += edge;
            } else {
                lower -= edge;
            }
        }
        let band = ext
            .bands
            .get_mut(&z.floor)
            .context("Keine Außenkante / Perimetro assente")?;
        band.base_m = band.base_m.min(lower);
        band.top_m = band.top_m.max(upper);
        let volume = a * height;
        ensure!(
            volume > 0. && volume.is_finite(),
            "Bruttovolumen / Volume lordo"
        );
        band.gross_m3 += volume;
        ext.space_m3[i] = volume;
        ext.levels[i] = [lower, upper];
        for (idx, _) in m
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| f.from == i || f.to == Some(i))
        {
            if let Some([a, b]) = ext.wall_span[idx] {
                ext.wall_m2[idx] = Some(a.v().distance(b.v()) * height);
            }
        }
    }
    roof::integrate(c, m, &mut ext, &strips, &sides)?;
    for b in ext.bands.values() {
        if m.shell.roof(b.floor).is_none()
            && ((b.top_m - b.base_m) * b.gross_m2 - b.gross_m3).abs() > 0.002
        {
            ext.issues.insert("stepped-level".into());
        }
    }
    Ok(ext)
}
pub fn warning(id: &str, l: Lang) -> &'static str {
    match id {
        "attic-height"=>l.t("Dachgeschoss ab 1,50 m lichter Höhe in der Bruttogeschossfläche. Nettofläche und Heizgrenze prüfen.","Superficie lorda del sottotetto con altezza utile da 1,50 m. Verificare superficie netta e confine riscaldato."),
        "roof-depth"=>l.t("Dachdicke in Plan und Aufbau abgleichen. Außenmaß mit senkrecht zur Dachfläche gemessener Bauteildicke.","Confrontare spessore di progetto e stratigrafia. Spessore misurato normalmente alla falda."),
        "missing-cap" => l.t(
            "Randfläche oben oder unten fehlt.",
            "Manca una chiusura superiore o inferiore.",
        ),
        "slab-difference" => l.t(
            "Geschosshöhe aus CAD. Deckenaufbau weicht um mehr als 2 mm ab.",
            "Quota dal CAD. Scarto della stratigrafia del solaio superiore a 2 mm.",
        ),
        "foundation" => l.t(
            "Maßbezug des Fundaments nach Tabelle A4 festlegen.",
            "Definire la quota di fondazione secondo tabella A4.",
        ),
        "cap-thickness" => l.t(
            "Dicke von Boden oder Dach ergänzen.",
            "Inserire lo spessore di pavimento o tetto.",
        ),
        "stepped-cap" => l.t(
            "Teilflächen eines Raums anteilig berechnet. Deckenversatz prüfen.",
            "Ripartizione proporzionale nel locale. Verificare i dislivelli dei solai.",
        ),
        "stepped-level" => l.t(
            "Unterschiedliche Höhen im Geschoss prüfen.",
            "Verificare le diverse altezze del piano.",
        ),
        _ => l.t(
            "Maßbezug der Hülle prüfen.",
            "Verificare i riferimenti dell’involucro.",
        ),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn contour(xy: &[(f64, f64)], base: usize) -> Vec<Edge> {
        let p = xy
            .iter()
            .map(|&(x, y)| DVec2::new(x, y))
            .collect::<Vec<_>>();
        let mut edges = Vec::new();
        for (i, &start) in p.iter().enumerate() {
            let end = p[(i + 1) % p.len()];
            let v = (end - start).normalize();
            edges.push(Edge {
                start,
                end,
                n: DVec2::new(v.y, -v.x),
                half: 0.2,
                zone: 0,
                face: i + base,
            });
        }
        edges.reverse();
        edges
    }
    #[test]
    fn thickness_at_concave_corner() {
        let chain = contour(
            &[(0., 0.), (5., 0.), (5., 3.), (2., 3.), (2., 5.), (0., 5.)],
            0,
        );
        let mut a = [19.];
        let mut len = [None; 6];
        let p = boundary(&chain, &mut a, &mut len).unwrap();
        assert_eq!(p.len(), 1);
        assert!((a[0] - 23.16).abs() < 1e-8);
        assert!(
            (len.into_iter()
                .flatten()
                .map(|[a, b]| a.v().distance(b.v()))
                .sum::<f64>()
                - 21.6)
                .abs()
                < 1e-8
        );
    }
    #[test]
    fn courtyard_subtracts_open_air() {
        let mut chain = contour(&[(0., 0.), (10., 0.), (10., 10.), (0., 10.)], 0);
        chain.extend(contour(&[(3., 3.), (3., 7.), (7., 7.), (7., 3.)], 4));
        let mut a = [84.];
        assert_eq!(boundary(&chain, &mut a, &mut [None; 8]).unwrap().len(), 2);
        assert!((a[0] - (10.4 * 10.4 - 3.6 * 3.6)).abs() < 1e-8);
        chain.pop();
        assert!(rings(&chain).is_err());
    }
}
