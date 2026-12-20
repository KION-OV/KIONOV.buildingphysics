//! Exact integrals over planar roof halves. A horizontal ceiling remains in
//! effect unless Plan explicitly selected the insulated roof as the boundary.
use super::*;
use crate::library::joints::Body;

#[derive(Clone, Debug, Serialize)]
pub struct SideArea {
    pub projected_m2: f64,
    pub area_m2: f64,
    pub plan_deg: f64,
    pub tilt_deg: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Slope {
    pub normal: [f64; 2],
    pub ridge: f64,
    pub ridge_z: f64,
    pub pitch_deg: f64,
    pub rise: f64,
    pub top_shift_m: f64,
    pub footprint_m2: f64,
    pub clear_area_m2: f64,
    pub roof_m2: f64,
    pub sides: Vec<SideArea>,
}
impl Slope {
    pub fn from_body(b: &Body) -> Result<Self> {
        ensure!(
            b.ring.len() >= 3
                && b.holes.is_empty()
                && b.pitch.abs() < 89.
                && (b.normal[0].hypot(b.normal[1]) - 1.).abs() < 1e-6,
            "Dachgeometrie / Geometria tetto"
        );
        let normal = DVec2::from_array(b.normal);
        let width = b
            .ring
            .iter()
            .map(|p| (DVec2::from_array(*p).dot(normal) - b.ridge).abs())
            .fold(0., f64::max);
        let rise = b.pitch.to_radians().tan();
        let ridge_z = b.z + rise * width;
        ensure!(ridge_z.is_finite() && width > 0., "Dachfirst / Colmo");
        Ok(Self {
            normal: b.normal,
            ridge: b.ridge,
            ridge_z,
            pitch_deg: b.pitch,
            rise,
            top_shift_m: 0.,
            footprint_m2: 0.,
            clear_area_m2: 0.,
            roof_m2: 0.,
            sides: vec![],
        })
    }
    fn normal(&self) -> DVec2 {
        DVec2::from_array(self.normal)
    }
    fn distance(&self, p: DVec2) -> f64 {
        self.normal().dot(p) - self.ridge
    }
    pub fn level(&self, p: DVec2) -> f64 {
        self.ridge_z - self.rise * self.distance(p).abs() + self.top_shift_m
    }
    pub fn profile(&self, a: DVec2, b: DVec2) -> Vec<(f64, f64)> {
        let (x, y) = (self.distance(a), self.distance(b));
        let mut points = vec![(0., self.level(a))];
        if x * y < 0. {
            let k = x / (x - y);
            if k > 1e-8 && k < 1. - 1e-8 {
                points.push((k, self.ridge_z + self.top_shift_m));
            }
        }
        points.push((1., self.level(b)));
        points
    }
    pub fn height_area(&self, a: DVec2, b: DVec2, base: f64) -> f64 {
        let len = a.distance(b);
        self.profile(a, b)
            .windows(2)
            .map(|w| len * (w[1].0 - w[0].0) * ((w[0].1 + w[1].1) * 0.5 - base))
            .sum()
    }
    pub(super) fn eligible_area(&self, p: &[Pt], floor: f64) -> f64 {
        let mut result = Integral::default();
        self.patch(
            &p.iter().map(|q| q.v()).collect::<Vec<_>>(),
            floor,
            floor,
            &mut result,
        );
        result.clear
    }
    fn patch(&self, poly: &[DVec2], base: f64, floor: f64, result: &mut Integral) {
        let dir = signed(poly).signum();
        for (i, s) in [-1., 1.].into_iter().enumerate() {
            let half = clip(poly, |p| s * self.distance(p));
            if half.len() < 3 {
                continue;
            }
            // Within one half-plane the height function is affine. Signed
            // triangle integrals also work for concave and disconnected clips.
            let (a, volume) = measure(&half, |q| self.level(q) - base);
            result.projected[i] += dir * a;
            result.volume += dir * volume;
            let clear = clip(&half, |q| self.level(q) - self.top_shift_m - floor - 1.5);
            if clear.len() >= 3 {
                result.clear += dir * signed(&clear);
            }
            for &p in &half {
                let z = self.level(p);
                result.min = result.min.min(z);
                result.max = result.max.max(z);
            }
        }
    }
}

fn clip(poly: &[DVec2], side: impl Fn(DVec2) -> f64) -> Vec<DVec2> {
    let mut out = vec![];
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (x, y) = (side(a), side(b));
        if x >= 0. {
            out.push(a);
        }
        if x * y < 0. {
            out.push(a.lerp(b, x / (x - y)));
        }
    }
    out
}
fn measure(poly: &[DVec2], value: impl Fn(DVec2) -> f64) -> (f64, f64) {
    let a = poly[0];
    let h = value(a);
    let mut area = 0.;
    let mut volume = 0.;
    for i in 2..poly.len() {
        let (b, c) = (poly[i - 1], poly[i]);
        let da = (b - a).perp_dot(c - a) * 0.5;
        area += da;
        volume += da * (h + value(b) + value(c)) / 3.;
    }
    (area, volume)
}
struct Integral {
    projected: [f64; 2],
    volume: f64,
    clear: f64,
    min: f64,
    max: f64,
}
impl Default for Integral {
    fn default() -> Self {
        Self {
            projected: [0.; 2],
            volume: 0.,
            clear: 0.,
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
        }
    }
}
pub(super) fn integrate(
    c: &Case,
    m: &Model,
    ext: &mut Exterior,
    strips: &[Vec<[DVec2; 4]>],
    sides: &[[Vec<Side>; 2]],
) -> Result<()> {
    for (i, z) in m.zones.iter().enumerate() {
        let Some(body) = m.shell.roof(z.floor) else {
            continue;
        };
        if ext.space_m2[i] <= 0. {
            continue;
        }
        let mut slope = Slope::from_body(body)?;
        let decks = &sides[i][1];
        ensure!(
            decks.len() == 1 && decks[0].other.is_none(),
            "Dachabschluss / Chiusura tetto · {}",
            z.id
        );
        let key = &decks[0].key;
        let cos = body.pitch.to_radians().cos();
        let thickness = ext
            .gauge
            .roof_depth_mm
            .map(|v| v * 0.001)
            .or_else(|| depth(c, key))
            .unwrap_or(body.depth);
        if (body.depth - thickness).abs() > 0.002 {
            ext.issues.insert("roof-depth".into());
        }
        slope.top_shift_m = thickness / cos;
        let lower = ext.levels[i][0];
        let outline = z.outline().iter().map(|p| p.v()).collect::<Vec<_>>();
        let mut result = Integral::default();
        slope.patch(&outline, lower, z.z, &mut result);
        for poly in &strips[i] {
            slope.patch(poly, lower, z.z, &mut result);
        }
        let total = result.projected.iter().sum::<f64>();
        ensure!(
            (total - ext.space_m2[i]).abs() < 1e-5
                && result.clear >= -1e-6
                && result.clear <= total + 1e-6
                && result.min > lower
                && result.volume > 0.
                && result.volume.is_finite(),
            "Dachbilanz / Bilancio tetto · {}",
            z.id
        );
        slope.footprint_m2 = total;
        slope.clear_area_m2 = result.clear.clamp(0., total);
        slope.roof_m2 = total / cos;
        for (side, projected) in result.projected.into_iter().enumerate() {
            if projected < 1e-8 {
                continue;
            }
            let n = slope.normal()
                * if side == 0 { -1. } else { 1. }
                * if body.pitch < 0. { -1. } else { 1. };
            slope.sides.push(SideArea {
                projected_m2: projected,
                area_m2: projected / cos,
                plan_deg: n.x.atan2(n.y).to_degrees().rem_euclid(360.),
                tilt_deg: body.pitch.abs(),
            });
        }
        if total - slope.clear_area_m2 > 0.001 {
            ext.issues.insert("attic-height".into());
        }
        let band = ext.bands.get_mut(&z.floor).context("Dach / Tetto")?;
        if ext.roofs.values().all(|other| other.floor != z.floor) {
            band.top_m = result.max;
        } else {
            band.top_m = band.top_m.max(result.max);
        }
        band.gross_m2 += slope.clear_area_m2 - total;
        band.gross_m3 += result.volume - ext.space_m3[i];
        ext.space_m2[i] = slope.clear_area_m2;
        ext.space_m3[i] = result.volume;
        ext.levels[i][1] = result.max;
        ext.deck_m2.insert(key.clone(), slope.roof_m2);
        for (idx, face) in m
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| f.from == i || f.to == Some(i))
        {
            for opening in &face.openings {
                let top = z.z + opening.sill + opening.height;
                ensure!(
                    slope
                        .profile(opening.a.v(), opening.b.v())
                        .iter()
                        .all(|(_, h)| *h - slope.top_shift_m + 1e-6 >= top),
                    "Öffnung ragt über die Dachunterseite / Apertura oltre l’intradosso della falda · {}",
                    opening.id
                );
            }
            if let Some([a, b]) = ext.wall_span[idx] {
                let area = slope.height_area(a.v(), b.v(), lower);
                ensure!(area > 0., "Dachrand / Gronda · {}", face.wall);
                ext.wall_m2[idx] = Some(area);
            }
        }
        ext.roofs.insert(
            key.clone(),
            Roof {
                floor: z.floor,
                zone: i,
                slope,
            },
        );
    }
    Ok(())
}
#[derive(Clone, Debug, Serialize)]
pub struct Roof {
    pub floor: usize,
    pub zone: usize,
    pub slope: Slope,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn gable() -> Slope {
        Slope::from_body(&Body {
            id: "test".into(),
            kind: "roof".into(),
            floor: Some(0),
            name: String::new(),
            z: 0.5,
            depth: 0.3,
            pitch: 45.,
            normal: [1., 0.],
            ridge: 0.,
            ring: vec![[-3., 0.], [3., 0.], [3., 5.], [-3., 5.]],
            holes: vec![],
            area: 30. * 2f64.sqrt(),
        })
        .unwrap()
    }
    #[test]
    fn roof_and_clear_height() {
        let s = gable();
        let a = [[-3., 0.], [3., 0.], [3., 5.], [-3., 5.]].map(DVec2::from_array);
        {
            let mut p = a;
            let mut r = Integral::default();
            s.patch(&p, 0., 0., &mut r);
            assert!((r.volume - 60.).abs() < 1e-7);
            assert!((r.clear - 20.).abs() < 1e-7);
            assert_eq!(r.projected, [15., 15.]);
            assert!((s.height_area(p[0], p[1], 0.) - 12.).abs() < 1e-7);
            p.reverse();
            let mut q = Integral::default();
            s.patch(&p, 0., 0., &mut q);
            assert!((q.volume - r.volume).abs() < 1e-8);
        }
    }
    #[test]
    fn opening_at_low_eaves() {
        let mut s = gable();
        let mut hole = [[-2.75, 1.], [-1., 1.], [-1., 3.], [-2.75, 3.]].map(|[x, y]| Pt { x, y });
        assert!((s.eligible_area(&hole, 0.) - 2.).abs() < 1e-8);
        s.top_shift_m = 0.25;
        hole.reverse();
        // Raising the outer face of the roof leaves the underside unchanged.
        assert!((s.eligible_area(&hole, 0.) - 2.).abs() < 1e-8);
        assert!((s.eligible_area(&hole, 0.25) - 1.5).abs() < 1e-8);
        assert!((s.eligible_area(&hole, 1.)).abs() < 1e-8);
    }
    #[test]
    fn concave_gable() {
        let mut s = gable();
        s.top_shift_m = 0.25;
        let a =
            [[-3., 0.], [3., 0.], [3., 2.], [0., 2.], [0., 5.], [-3., 5.]].map(DVec2::from_array);
        let mut r = Integral::default();
        s.patch(&a, 0., 0., &mut r);
        assert_eq!(r.projected, [15., 6.]);
        assert!((r.volume - 21. * 2.25).abs() < 1e-7);
        assert!((r.clear - 14.).abs() < 1e-7);
    }
}
