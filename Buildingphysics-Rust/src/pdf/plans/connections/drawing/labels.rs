//! Lettering is in print points, independent of the model scale. Draw all
//! geometry first so the following layer cannot paint over a dimension.
use super::*;

#[derive(Clone, Copy)]
struct Area {
    lo: DVec2,
    hi: DVec2,
}
impl Area {
    fn new(p: DVec2, half: DVec2) -> Self {
        Self {
            lo: p - half,
            hi: p + half,
        }
    }
    fn fits(self) -> bool {
        self.lo.x >= 576. && self.lo.y >= 63. && self.hi.x <= 1158. && self.hi.y <= 777.
    }
    fn touches(self, b: &Self) -> bool {
        self.hi.cmpge(b.lo).all() && self.lo.cmple(b.hi).all()
    }
    fn corners(self) -> [DVec2; 4] {
        [
            self.lo,
            DVec2::new(self.hi.x, self.lo.y),
            self.hi,
            DVec2::new(self.lo.x, self.hi.y),
        ]
    }
    fn cuts(self, a: DVec2, b: DVec2) -> bool {
        if a.cmpge(self.lo).all() && a.cmple(self.hi).all() {
            return true;
        }
        edges(&self.corners()).any(|(c, d)| cross(a, b, c, d))
    }
}
fn edges(p: &[DVec2]) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}
fn cross(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let side = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
    side(a, b, c) * side(a, b, d) < 0. && side(c, d, a) * side(c, d, b) < 0.
}
fn inside(p: &[DVec2], q: DVec2) -> bool {
    edges(p)
        .filter(|(a, b)| {
            (a.y > q.y) != (b.y > q.y) && q.x < a.x + (b.x - a.x) * (q.y - a.y) / (b.y - a.y)
        })
        .count()
        % 2
        == 1
}
struct Mark {
    p: Vec<DVec2>,
    anchor: DVec2,
    name: String,
    closed: bool,
    dimension: bool,
}

impl Mark {
    fn thin(&self) -> Option<(usize, f64)> {
        if !self.closed || self.name.is_empty() {
            return None;
        }
        let (lo, hi) = self
            .p
            .iter()
            .fold((self.anchor, self.anchor), |(a, b), &p| {
                (a.min(p), b.max(p))
            });
        let v = hi - lo;
        if v.min_element() > 20. || v.max_element() < 45. || v.max_element() < v.min_element() * 3.
        {
            return None;
        }
        let axis = usize::from(v.y > v.x);
        Some((axis, v[axis]))
    }
}

fn stagger(marks: &mut [Mark]) {
    // Several coats can share the same centre line. Spread the leader
    // endpoints along each coat, keeping every dot strictly in its polygon.
    let mut groups = std::collections::BTreeMap::new();
    for (i, m) in marks.iter().enumerate() {
        if let Some((axis, span)) = m.thin() {
            groups
                .entry((axis, (m.anchor[axis] * 2.).round() as i64))
                .or_insert_with(Vec::new)
                .push((i, span));
        }
    }
    for ((axis, _), mut group) in groups {
        if group.len() < 2 {
            continue;
        }
        group.sort_by(|(a, _), (b, _)| {
            marks[*a].anchor[1 - axis].total_cmp(&marks[*b].anchor[1 - axis])
        });
        let span = group.iter().map(|(_, v)| *v).fold(f64::INFINITY, f64::min);
        let step = (0.68 * span / (group.len() - 1) as f64).min(if axis == 1 { 22. } else { 29. });
        let mid = (group.len() - 1) as f64 * 0.5;
        for (i, (index, _)) in group.into_iter().enumerate() {
            let mark = &mut marks[index];
            let mut at = mark.anchor;
            at[axis] += (i as f64 - mid) * step;
            if inside(&mark.p, at) {
                mark.anchor = at;
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Notes {
    parts: Vec<Mark>,
}

struct Label<'a> {
    mark: &'a Mark,
    place: DVec2,
    half: DVec2,
    leader: bool,
}
impl Label<'_> {
    fn area(&self) -> Area {
        Area::new(self.place, self.half)
    }
    fn free(&self, others: &[Self]) -> bool {
        let r = self.area();
        r.fits()
            && others
                .iter()
                .all(|e| !r.touches(&e.area()) && (!e.leader || !r.cuts(e.mark.anchor, e.place)))
    }
    fn offset(&mut self, others: &[Self], parts: &[Mark]) {
        // Search outwards from the real layer centre. A thin plaster coat
        // keeps its real thickness and receives a leader in clear space.
        let mut best = None;
        let a = self.mark.anchor;
        let thin = self.mark.thin();
        for ring in 1..=42 {
            let r = ring as f64 * 8.;
            if best.is_some_and(|(score, _)| score < r) {
                break;
            }
            for step in 0..24 {
                let t = std::f64::consts::TAU * (step as f64 / 24.);
                let direction = DVec2::new(t.cos(), t.sin());
                self.place = a + direction * (r + 7.);
                if !self.free(others) {
                    continue;
                }
                let area = self.area();
                let mut score = r;
                if let Some((axis, _)) = thin {
                    score += direction[axis].abs() * 72.;
                }
                if area.cuts(a, a) {
                    continue;
                }
                if self.mark.dimension {
                    score += 1.5
                        * (self.place - a)
                            .dot((self.mark.p[1] - self.mark.p[0]).normalize_or_zero())
                            .abs();
                }
                for e in others {
                    if e.area().cuts(a, self.place) {
                        score += 2000.;
                    }
                    // Neighbouring paper-thin layers often lie on one line.
                    // Even non-crossing leaders must fan out at the anchor.
                    if e.leader && a.distance(e.mark.anchor) < 50. {
                        let parallel = (e.place - e.mark.anchor).normalize_or_zero().dot(direction);
                        if parallel > 0.85 && (a - e.mark.anchor).perp_dot(direction).abs() < 10. {
                            score += 140.;
                        }
                    }
                    if e.leader && cross(a, self.place, e.mark.anchor, e.place) {
                        score += 400.;
                    }
                }
                for e in parts {
                    if e.closed && inside(&e.p, self.place) {
                        score += 120.;
                    }
                    if e.p.windows(2).any(|p| area.cuts(p[0], p[1]))
                        || (e.closed && area.cuts(*e.p.last().unwrap(), e.p[0]))
                    {
                        score += 120.;
                    }
                    if e.closed && edges(&e.p).any(|(v, w)| cross(a, self.place, v, w)) {
                        score += 4.;
                    }
                }
                if best.is_none_or(|(old, _)| score < old) {
                    best = Some((score, self.place));
                }
            }
        }
        if let Some((_, pt)) = best {
            self.place = pt;
        } else {
            self.place = a.clamp(
                DVec2::new(577., 64.) + self.half,
                DVec2::new(1157., 776.) - self.half,
            );
        }
        self.leader = true;
    }
}

impl Notes {
    pub(super) fn add(
        &mut self,
        p: Vec<DVec2>,
        anchor: DVec2,
        name: &str,
        closed: bool,
        dimension: bool,
    ) {
        if p.len() >= 2 {
            self.parts.push(Mark {
                p,
                anchor,
                name: name.to_string(),
                closed,
                dimension,
            });
        }
    }

    pub(super) fn draw(&mut self, b: &mut impl Plot) {
        stagger(&mut self.parts);
        let mut labels = Vec::new();
        let mut pending = Vec::new();
        for mark in self.parts.iter().filter(|e| !e.name.is_empty()) {
            let width = b.width(&mark.name) as f64;
            let half = DVec2::new(0.5 * width + 2.5, 6.8);
            let mut item = Label {
                mark,
                place: mark.anchor,
                half,
                leader: false,
            };
            if mark.dimension {
                let v = mark.p[1] - mark.p[0];
                let dir = if v.y.abs() > v.x.abs() {
                    DVec2::new(half.x + 2., 0.)
                } else {
                    DVec2::new(0., -half.y - 2.)
                };
                item.place += dir;
                if !item.free(&labels) {
                    item.place -= dir * 2.;
                }
                if item.free(&labels) {
                    labels.push(item);
                } else {
                    pending.push(item);
                }
            } else if mark.closed
                && item.free(&labels)
                && item.area().corners().iter().all(|p| inside(&mark.p, *p))
            {
                labels.push(item);
            } else {
                pending.push(item);
            }
        }
        for mut item in pending {
            item.offset(&labels, &self.parts);
            labels.push(item);
        }
        for item in &labels {
            if !item.leader {
                continue;
            }
            let a = item.mark.anchor;
            let p = item.place;
            b.leader((a.x as f32, a.y as f32), (p.x as f32, p.y as f32));
            b.block(a.x as f32 - 1., a.y as f32 - 1., 2., 2., DARK);
        }
        for item in &labels {
            let area = item.area();
            if item.leader || item.mark.dimension {
                b.block(
                    area.lo.x as f32 + 0.5,
                    area.lo.y as f32 + 0.6,
                    (item.half.x * 2.) as f32 - 1.,
                    (item.half.y * 2.) as f32 - 1.2,
                    "1 1 1",
                );
            }
            b.label(
                area.lo.x as f32 + 2.5,
                item.place.y as f32 + 3.1,
                &item.mark.name,
                if item.mark.dimension { PET } else { DARK },
                (item.half.x * 2.) as f32 - 4.,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels_stay_separate_on_a_thin_finish() {
        let mark = Mark {
            p: vec![
                DVec2::new(665., 83.),
                DVec2::new(666., 83.),
                DVec2::new(666., 697.),
                DVec2::new(665., 697.),
            ],
            anchor: DVec2::new(665.5, 390.),
            name: "A1".into(),
            closed: true,
            dimension: false,
        };
        let build = || Label {
            mark: &mark,
            place: mark.anchor,
            half: DVec2::new(9., 6.8),
            leader: false,
        };
        let mut labels = vec![];
        for _ in 0..6 {
            let mut item = build();
            item.offset(&labels, std::slice::from_ref(&mark));
            assert!(item.leader && item.free(&labels));
            assert!(!inside(&mark.p, item.place));
            labels.push(item);
        }
    }
}
