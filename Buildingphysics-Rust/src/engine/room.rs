//! Shared local-coordinate room intersections. +Z points up, X/Y are plan axes.
use crate::model::*;
use anyhow::{Context, Result, ensure};
use glam::{DVec2, DVec3};
use std::f64::consts::TAU;
pub const BIAS: f64 = 1e-6;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Wall,
    Floor,
    Ceiling,
    Glass,
}
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub point: DVec3,
    pub normal: DVec3,
    pub distance: f64,
    pub kind: Surface,
    pub side: Option<usize>,
    pub opening: Option<u32>,
}
pub struct Room<'a> {
    pub zone: &'a Zone,
    pub sides: Vec<&'a Face>,
    pub outside: Vec<(&'a Face, f64, f64)>,
    pub lo: DVec2,
    pub size: DVec2,
}
impl<'a> Room<'a> {
    pub fn new(c: &'a Case, i: usize) -> Result<Self> {
        let m = &c.model;
        m.ready()?;
        let z = m.zones.get(i).context("Raum / Ambiente")?;
        c.verify_parts()?;
        let mut seen = std::collections::BTreeSet::new();
        let sides: Vec<&Face> = m
            .faces
            .iter()
            .filter(|f| f.contains_zone(i))
            .filter(|f| {
                f.outside()
                    || seen.insert((
                        f.wall,
                        f.other(i),
                        f.a.x.min(f.b.x).to_bits(),
                        f.a.y.min(f.b.y).to_bits(),
                        f.a.x.max(f.b.x).to_bits(),
                        f.a.y.max(f.b.y).to_bits(),
                    ))
            })
            .collect();
        let (lo, hi) = z.bounds();
        ensure!(
            sides.len() >= 3 && hi.x > lo.x && hi.y > lo.y,
            "Raumgeometrie / Geometria"
        );
        let outside = m
            .faces
            .iter()
            .filter(|f| f.outside() && f.from != i)
            .map(|f| {
                let a = &m.zones[f.from];
                (f, a.z - z.z, a.z - z.z + a.height)
            })
            .collect();
        Ok(Self {
            zone: z,
            sides,
            outside,
            lo,
            size: hi - lo,
        })
    }
    pub fn at(&self, p: [f64; 3]) -> Result<DVec3> {
        let pt = self.lo + self.size * DVec2::new(p[0], p[1]);
        ensure!(
            self.zone.contains(pt) && p[2] > 0. && p[2] < 1.,
            "Messpunkt außerhalb / Punto esterno"
        );
        Ok(pt.extend(self.zone.height * p[2]))
    }
    pub fn points(&self, n: usize, height: f64) -> (usize, usize, Vec<Option<DVec3>>) {
        let scale = n as f64 / self.size.max_element();
        let cols = (self.size.x * scale).round().max(1.) as usize;
        let rows = (self.size.y * scale).round().max(1.) as usize;
        let mut points = Vec::with_capacity(cols * rows);
        for y in 0..rows {
            for x in 0..cols {
                let xy = self.lo
                    + self.size
                        * DVec2::new(
                            (x as f64 + 0.5) / cols as f64,
                            (y as f64 + 0.5) / rows as f64,
                        );
                points.push(self.zone.contains(xy).then_some(xy.extend(height)))
            }
        }
        (cols, rows, points)
    }
    pub fn cast(&self, o: DVec3, d: DVec3) -> Option<Hit> {
        let mut best = if d.z > 1e-12 {
            (self.zone.height - o.z) / d.z
        } else if d.z < -1e-12 {
            -o.z / d.z
        } else {
            f64::INFINITY
        };
        let mut hit = best.is_finite().then(|| Hit {
            point: o + best * d,
            normal: if d.z > 0. { -DVec3::Z } else { DVec3::Z },
            distance: best,
            side: None,
            opening: None,
            kind: if d.z > 0. {
                Surface::Ceiling
            } else {
                Surface::Floor
            },
        });
        for (idx, f) in self.sides.iter().enumerate() {
            let Some(t) = wall_t(f, o.truncate(), d.truncate()) else {
                continue;
            };
            if t >= best {
                continue;
            }
            let q = o + d * t;
            let side = f.b.v() - f.a.v();
            let mut normal = DVec2::new(side.y, -side.x).normalize().extend(0.);
            if normal.dot(d) > 0. {
                normal = -normal
            }
            let opening = f.openings.iter().find(|a| {
                q.z >= a.sill
                    && q.z <= a.sill + a.height
                    && (a.a.v() - q.truncate()).dot(a.b.v() - q.truncate()) <= 1e-9
            });
            best = t;
            hit = Some(Hit {
                point: q,
                normal,
                distance: t,
                side: Some(idx),
                opening: opening.map(|o| o.id),
                kind: if f.outside() && opening.is_some_and(|o| o.window()) {
                    Surface::Glass
                } else {
                    Surface::Wall
                },
            });
        }
        hit
    }
    pub fn visible_sky(&self, o: DVec3, d: DVec3) -> bool {
        !self.outside.iter().any(|(f, low, high)| {
            wall_t(f, o.truncate(), d.truncate()).is_some_and(|s| {
                let z = o.z + s * d.z;
                z >= *low && z <= *high
            })
        })
    }
    pub fn clear(&self, a: DVec3, b: DVec3) -> bool {
        let ray = b - a;
        ray.length() > BIAS
            && self
                .cast(a, ray.normalize())
                .is_some_and(|h| h.distance + BIAS >= ray.length())
    }
}
fn wall_t(f: &Face, o: DVec2, d: DVec2) -> Option<f64> {
    let a = f.a.v();
    let e = f.b.v() - a;
    let den = d.perp_dot(e);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = (a - o).perp_dot(e) / den;
    if t <= BIAS {
        return None;
    }
    let b = (a - o).perp_dot(d) / den;
    (-1e-9..=1.000000001).contains(&b).then_some(t)
}
pub fn hemisphere(n: DVec3, u: f64, v: f64) -> DVec3 {
    let w = if n.z.abs() < 0.8 { DVec3::Z } else { DVec3::X };
    let x = w.cross(n).normalize();
    let y = n.cross(x);
    let phi = TAU * v;
    n * (1. - u).sqrt() + u.sqrt() * (phi.cos() * x + phi.sin() * y)
}
/// Repeatable sequence, independent of thread schedule.
pub struct Rng(pub u64);
impl Rng {
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        ((z ^ (z >> 31)) >> 11) as f64 / 9007199254740992.
    }
}
