//! Boolean operations on a single integer grid prevent inconsistent snap
//! tolerances between adjacent plots, courtyards, roofs and surface patches.
use super::*;
use i_overlay::{
    core::{fill_rule::FillRule, overlay::Overlay, overlay_rule::OverlayRule},
    i_float::int::point::IntPoint,
};
const SCALE: f64 = 1_000_000.;
type Ring = Vec<IntPoint<i64>>;
#[derive(Default, Clone)]
pub(super) struct Region(Vec<Vec<Ring>>);
fn signed(r: &Ring) -> i128 {
    let Some(o) = r.first() else {
        return 0;
    };
    r.windows(2)
        .map(|p| {
            let (a, b) = (p[0], p[1]);
            (a.x - o.x) as i128 * (b.y - o.y) as i128 - (a.y - o.y) as i128 * (b.x - o.x) as i128
        })
        .sum()
}
fn grid(r: &[Pt]) -> Result<Ring> {
    ensure!(
        r.len() >= 3
            && r.iter()
                .all(|p| p.v().is_finite() && p.v().abs().max_element() <= 1e7),
        "Grundstückskoordinaten / Coordinate del lotto"
    );
    let ring = r
        .iter()
        .map(|p| IntPoint::new((p.x * SCALE).round() as i64, (p.y * SCALE).round() as i64))
        .collect::<Ring>();
    ensure!(signed(&ring) != 0, "Nullfläche / Area nulla");
    Ok(ring)
}
fn points(r: Ring) -> Vec<Pt> {
    r.into_iter()
        .map(|p| Pt {
            x: p.x as f64 / SCALE,
            y: p.y as f64 / SCALE,
        })
        .collect()
}
impl Region {
    pub fn from_ring(r: &[Pt]) -> Result<Self> {
        let mut ring = grid(r)?;
        if signed(&ring) < 0 {
            ring.reverse();
        }
        Ok(Self(vec![vec![ring]]))
    }
    pub fn building(rings: &[Vec<Pt>]) -> Result<Self> {
        // Thermal contours have positive outer rings and clockwise courtyards.
        let subject = rings.iter().map(|r| grid(r)).collect::<Result<Vec<_>>>()?;
        let shapes = Overlay::from_subj(&subject).overlay(OverlayRule::Subject, FillRule::Positive);
        Ok(Self(shapes))
    }
    pub fn area(&self) -> f64 {
        let twice = self.0.iter().flatten().map(signed).sum::<i128>();
        twice as f64 / (2. * SCALE * SCALE)
    }
    pub fn occupied(&self) -> bool {
        !self.0.is_empty()
    }
    fn boolean(&self, b: &Self, op: OverlayRule) -> Self {
        Self(Overlay::from_subj_and_clip(&self.0, &b.0).overlay(op, FillRule::NonZero))
    }
    pub fn subtract(&self, b: &Self) -> Self {
        if !b.occupied() {
            return self.clone();
        }
        self.boolean(b, OverlayRule::Difference)
    }
    pub fn union(&self, b: &Self) -> Self {
        if !self.occupied() {
            return b.clone();
        }
        if !b.occupied() {
            return self.clone();
        }
        self.boolean(b, OverlayRule::Union)
    }
    pub fn intersects(&self, b: &Self) -> bool {
        self.occupied() && b.occupied() && self.boolean(b, OverlayRule::Intersect).occupied()
    }
    pub fn parts(self) -> Result<Vec<Geometry>> {
        let mut out = Vec::new();
        for piece in self.0 {
            let twice = piece.iter().map(signed).sum::<i128>();
            let mut rings = piece.into_iter().map(points);
            let outer = rings.next().context("Umriss / Contorno")?;
            let holes = rings.collect::<Vec<_>>();
            let center = anchor(&outer, &holes).context("Beschriftung / Etichetta")?;
            let area_m2 = twice as f64 / (2. * SCALE * SCALE);
            ensure!(
                area_m2 > 0. && outer.len() >= 3 && holes.iter().all(|r| r.len() >= 3),
                "Teilfläche / Superficie parziale"
            );
            out.push(Geometry {
                outer,
                holes,
                center,
                area_m2,
            });
        }
        out.sort_by(|a, b| {
            b.area_m2
                .total_cmp(&a.area_m2)
                .then_with(|| a.center.x.total_cmp(&b.center.x))
                .then_with(|| a.center.y.total_cmp(&b.center.y))
        });
        Ok(out)
    }
}
/// Find a label position inside the visible part, including polygons with holes.
/// Use the widest clear intervals between successive vertex heights.
fn anchor(outer: &[Pt], holes: &[Vec<Pt>]) -> Option<Pt> {
    if holes.is_empty() {
        return Some(polygon::point(outer));
    }
    let rings = || std::iter::once(outer).chain(holes.iter().map(Vec::as_slice));
    let mut heights = rings().flatten().map(|p| p.y).collect::<Vec<_>>();
    heights.sort_by(f64::total_cmp);
    heights.dedup();
    let mut best = None;
    let mut score = 0.;
    let mut xs = vec![];
    for pair in heights.windows(2) {
        let y = (pair[0] + pair[1]) * 0.5;
        xs.clear();
        for ring in rings() {
            for (p, q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                if (p.y > y) != (q.y > y) {
                    xs.push(p.x + (q.x - p.x) * (y - p.y) / (q.y - p.y));
                }
            }
        }
        xs.sort_by(f64::total_cmp);
        for span in xs.chunks_exact(2) {
            let available = (span[1] - span[0]).min(3. * (pair[1] - pair[0]));
            if available > score {
                score = available;
                best = Some(Pt {
                    x: (span[0] + span[1]) * 0.5,
                    y,
                });
            }
        }
    }
    best
}
