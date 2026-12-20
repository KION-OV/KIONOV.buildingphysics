//! Compare solids on each wall axis after cutting openings. A changed
//! window has two states, but only the net change in the wall is counted.
//! Width changes preserve the common core unless replacement was requested.
//! Quantities use the wall axes, without corrections for overlapping corners.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Keep,
    Remove,
    Build,
}
impl Stage {
    pub fn layer(self) -> &'static str {
        match self {
            Self::Keep => "KH-KEEP",
            Self::Remove => "KH-DEMO",
            Self::Build => "KH-NEW",
        }
    }
    pub fn prefix(self, l: Lang) -> &'static str {
        match self {
            Self::Keep => l.t("B", "E"),
            Self::Remove => l.t("A", "D"),
            Self::Build => "N",
        }
    }
    pub fn name(self, l: Lang) -> &'static str {
        match self {
            Self::Keep => l.t("Bestand", "Esistente"),
            Self::Remove => l.t("Abbruch", "Demolizione"),
            Self::Build => l.t("Neubau", "Nuovo"),
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Piece {
    pub start: Pt,
    pub end: Pt,
    pub sill: f64,
    pub head: f64,
    pub half_core: f64,
    pub half_width: f64,
}
impl Piece {
    pub fn area(&self) -> f64 {
        (self.head - self.sill) * self.start.v().distance(self.end.v())
    }
    pub fn volume(&self) -> f64 {
        self.area() * 2. * (self.half_width - self.half_core)
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Position {
    pub floor: usize,
    pub z: f64,
    pub stage: Stage,
    pub part: String,
    pub wall: String,
    pub opening: bool,
    pub assembly: String,
    pub start: Pt,
    pub end: Pt,
    pub area_m2: f64,
    pub volume_m3: f64,
    pub pieces: Vec<Piece>,
}
impl Position {
    fn new(index: usize, f: &Floor, stage: Stage, w: &Part, v: &Part) -> Self {
        Self {
            floor: index,
            z: f.z,
            stage,
            part: v.label(),
            wall: w.label(),
            opening: !v.wall(),
            assembly: v.assembly.clone(),
            start: w.start().into(),
            end: w.end().into(),
            area_m2: 0.,
            volume_m3: 0.,
            pieces: vec![],
        }
    }
    fn add(&mut self, part: Piece) {
        self.area_m2 += part.area();
        if !self.opening {
            self.volume_m3 += part.volume();
        }
        self.pieces.push(part);
    }
}
#[derive(Default, Debug, Serialize)]
pub struct Balance {
    pub wall_m3: f64,
    pub opening_m2: f64,
}
impl Balance {
    fn read(b: &Baseline) -> Self {
        let mut v = Self::default();
        for f in &b.0 {
            let widths = f
                .walls()
                .map(|w| (w.id, w.thick))
                .collect::<BTreeMap<_, _>>();
            for p in &f.doc.items {
                let a = p.width() * p.height;
                if p.wall() {
                    v.wall_m3 += a * p.thick
                } else {
                    v.opening_m2 += a;
                    v.wall_m3 -= a * widths[&p.host]
                }
            }
        }
        v
    }
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub source: Selection,
    pub target: String,
    pub target_sha256: String,
    pub before: Balance,
    pub after: Balance,
    pub retained: Balance,
    pub removed: Balance,
    pub added: Balance,
    pub review: BTreeSet<String>,
    pub positions: Vec<Position>,
}
impl Report {
    fn totals(&self, which: Stage) -> Balance {
        let mut out = Balance::default();
        for p in self.positions.iter().filter(|p| p.stage == which) {
            if p.opening {
                out.opening_m2 += p.area_m2
            } else {
                out.wall_m3 += p.volume_m3
            }
        }
        out
    }
    fn check(&self) -> Result<()> {
        for (total, delta) in [(&self.before, &self.removed), (&self.after, &self.added)] {
            for (a, b) in [
                (total.wall_m3, self.retained.wall_m3 + delta.wall_m3),
                (
                    total.opening_m2,
                    self.retained.opening_m2 + delta.opening_m2,
                ),
            ] {
                ensure!(
                    (a - b).abs() <= 1e-5_f64.max(a.abs() * 1e-8),
                    "Bauphasen · Mengen prüfen / Fasi · verificare le quantità"
                )
            }
        }
        Ok(())
    }
}
/// Projection of a wall or an opening onto the axis under consideration.
fn interval(other: &Part, a: DVec2, d: DVec2, end: f64) -> Option<(f64, f64)> {
    let p = other.start() - a;
    let q = other.end() - a;
    if p.perp_dot(d).abs().max(q.perp_dot(d).abs()) > EPS {
        return None;
    }
    let (left, right) = (p.dot(d), q.dot(d));
    let low = left.min(right).max(0.);
    let high = left.max(right).min(end);
    (high - low > EPS).then_some((low, high))
}
fn unique(v: &mut Vec<f64>) {
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < EPS);
}
fn solid(w: &Part, hole: Option<&Part>, z: f64) -> bool {
    z < w.height && !hole.is_some_and(|o| z > o.sill && z < o.sill + o.height)
}
fn opening_at<'a>(f: &'a Floor, w: &Part, at: DVec2) -> Option<&'a Part> {
    let d = (w.end() - w.start()).normalize();
    f.openings(w.id)
        .find(|o| (o.start() - at).dot(d) * (o.end() - at).dot(d) < 0.)
}
fn wall_pass(
    report: &mut Report,
    index: usize,
    f: &Floor,
    other: Option<&Floor>,
    before: bool,
    budget: &mut usize,
) -> Result<()> {
    let change = if before { Stage::Remove } else { Stage::Build };
    let others = other
        .map(|q| q.walls().collect::<Vec<_>>())
        .unwrap_or_default();
    for w in f.walls() {
        *budget = budget
            .checked_sub(others.len() + f.doc.items.len())
            .context("Bauphasen · Modellgröße / Fasi · dimensione")?;
        let a = w.start();
        let d = (w.end() - a).normalize();
        let mut cuts = vec![0., w.width()];
        let overlaps = others
            .iter()
            .copied()
            .filter_map(|v| {
                let (lo, hi) = interval(v, a, d, w.width())?;
                cuts.extend([lo, hi]);
                Some((v, lo, hi))
            })
            .collect::<Vec<_>>();
        let mut add_holes = |f: &Floor, w: &Part| {
            for o in f.openings(w.id) {
                if let Some((lo, hi)) = interval(o, a, d, cuts[1]) {
                    cuts.extend([lo, hi]);
                }
            }
        };
        add_holes(f, w);
        if let Some(g) = other {
            for (v, _, _) in &overlaps {
                add_holes(g, v);
            }
        }
        unique(&mut cuts);
        let mut keep = Position::new(index, f, Stage::Keep, w, w);
        let mut changed = Position::new(index, f, change, w, w);
        for span in cuts.windows(2) {
            *budget = budget
                .checked_sub(f.doc.items.len() + other.map_or(0, |g| g.doc.items.len()))
                .context("Bauphasen · Flächen / Fasi · superfici")?;
            let mid = (span[0] + span[1]) / 2.;
            let mut candidates = overlaps.iter().filter(|(_, lo, hi)| mid > *lo && mid < *hi);
            let opposite = candidates.next().map(|q| q.0);
            ensure!(
                candidates.next().is_none(),
                "Überlappende Wände / Pareti sovrapposte · {}",
                w.label()
            );
            let centre = a + d * mid;
            let void = opening_at(f, w, centre);
            let mut heights = vec![0., w.height];
            if let Some(v) = void {
                heights.extend([v.sill, v.sill + v.height]);
            }
            let mut common = 0.;
            let mut hole = None;
            if let (Some(v), Some(g)) = (opposite, other) {
                let target = if before { v } else { w };
                if !report.source.replace.contains(&target.label()) {
                    common = w.thick.min(v.thick) / 2.;
                    heights.push(v.height.min(w.height));
                    hole = opening_at(g, v, centre);
                    if let Some(o) = hole {
                        heights.extend([o.sill.min(w.height), (o.sill + o.height).min(w.height)]);
                    }
                    if !report.source.retain.contains(&target.label())
                        && ((!w.assembly.is_empty()
                            && !v.assembly.is_empty()
                            && w.assembly != v.assembly)
                            || (w.thick - v.thick).abs() > EPS)
                    {
                        report.review.insert(target.label());
                    }
                }
            }
            unique(&mut heights);
            for h in heights.windows(2) {
                let z = (h[0] + h[1]) / 2.;
                if !solid(w, void, z) {
                    continue;
                }
                let retained = if opposite.is_some_and(|v| solid(v, hole, z)) {
                    common
                } else {
                    0.
                };
                let item = |half_core, half_width| Piece {
                    start: (a + d * span[0]).into(),
                    end: (a + d * span[1]).into(),
                    sill: h[0],
                    head: h[1],
                    half_core,
                    half_width,
                };
                if before && retained > EPS {
                    keep.add(item(0., retained));
                }
                if w.thick / 2. > retained + EPS {
                    changed.add(item(retained, w.thick / 2.));
                }
            }
        }
        if !keep.pieces.is_empty() {
            report.positions.push(keep);
        }
        if !changed.pieces.is_empty() {
            report.positions.push(changed);
        }
        for o in f.openings(w.id) {
            let mut found = None;
            if let Some(g) = other {
                for &(wall, _, _) in &overlaps {
                    let selected = if before { wall } else { w };
                    if report.source.replace.contains(&selected.label()) {
                        continue;
                    }
                    if let Some(v) = g.openings(wall.id).find(|v| v.same(o)) {
                        ensure!(found.is_none(), "Öffnung doppelt / Apertura duplicata");
                        let target = if before { v } else { o };
                        if !report.source.replace.contains(&target.label()) {
                            if !report.source.retain.contains(&target.label())
                                && !o.assembly.is_empty()
                                && !v.assembly.is_empty()
                                && o.assembly != v.assembly
                            {
                                report.review.insert(target.label());
                            }
                            found = Some(v);
                        }
                    }
                }
            }
            if found.is_some() && !before {
                continue;
            }
            let stage = if found.is_some() { Stage::Keep } else { change };
            let mut pos = Position::new(index, f, stage, w, o);
            pos.add(Piece {
                start: o.start().into(),
                end: o.end().into(),
                sill: o.sill,
                head: o.sill + o.height,
                half_core: 0.,
                half_width: w.thick / 2.,
            });
            report.positions.push(pos);
        }
    }
    Ok(())
}
pub(super) fn run(
    selection: &Selection,
    c: &Case,
    old: &Baseline,
    new: &Baseline,
) -> Result<Report> {
    let mut r = Report {
        source: selection.clone(),
        target: c.name.clone(),
        target_sha256: store::fingerprint(&(&c.model, &c.parts)),
        before: Balance::read(old),
        after: Balance::read(new),
        retained: Default::default(),
        removed: Default::default(),
        added: Default::default(),
        review: BTreeSet::new(),
        positions: Vec::new(),
    };
    let mut budget = 100_000_000;
    for i in 0..old.0.len().max(new.0.len()) {
        let (a, b) = (old.0.get(i), new.0.get(i));
        if let (Some(f), Some(g)) = (a, b) {
            ensure!(
                (f.z - g.z).abs() < EPS,
                "Geschossbezug geändert / Livello modificato · {i}"
            );
        }
        if let Some(f) = a {
            wall_pass(&mut r, i, f, b, true, &mut budget)?;
        }
        if let Some(f) = b {
            wall_pass(&mut r, i, f, a, false, &mut budget)?;
        }
    }
    r.retained = r.totals(Stage::Keep);
    r.removed = r.totals(Stage::Remove);
    r.added = r.totals(Stage::Build);
    r.check()?;
    r.positions
        .sort_by_key(|v| (v.floor, v.wall.clone(), v.opening, v.part.clone(), v.stage));
    Ok(r)
}
