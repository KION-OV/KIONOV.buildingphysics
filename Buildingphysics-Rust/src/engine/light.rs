use super::{Cancel, room::*};
use crate::{model::*, weather::sun_vector};
use anyhow::{Result, ensure};
use glam::DVec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Map {
    pub cols: usize,
    pub rows: usize,
    pub values: Vec<Option<f64>>,
}
impl Map {
    pub fn stats(&self) -> (f64, f64, f64) {
        let (mut lo, mut hi, mut sum, mut count) = (f64::INFINITY, f64::NEG_INFINITY, 0., 0);
        for v in self.values.iter().flatten() {
            lo = lo.min(*v);
            hi = hi.max(*v);
            sum += v;
            count += 1
        }
        if count == 0 {
            (0., 0., 0.)
        } else {
            (lo, sum / count as f64, hi)
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Light {
    pub total: Map,
    pub direct: Map,
    pub diffuse: Map,
    pub reflected: Map,
    pub altitude: f64,
    pub points: usize,
    pub rays: usize,
    pub bounces: usize,
}
/// Cosine-weighted backward light paths, uniform diffuse sky, ground albedo 20%,
/// direct solar beam by next-event visibility at every bounce. Lux at the workplane.
pub fn calculate(p: &Project, c: &Case, z: usize, stop: &Cancel) -> Result<Light> {
    solve(p, c, z, stop, false)
}

/// Preliminary daylight factor in percent, normalized to 100 lx outdoors.
/// The traditional CIE overcast sky is independent of date and orientation.
/// The same room, frame, interior reflectances and obstructions are used as
/// in the illuminance view. No direct or reflected sunlight is included.
pub fn overcast(p: &Project, c: &Case, z: usize, stop: &Cancel) -> Result<Light> {
    solve(p, c, z, stop, true)
}

fn sky_weight(vertical: f64) -> f64 {
    // L proportional to 1 + 2 sin(elevation). The mean of sin(elevation)
    // for a cosine-weighted hemisphere is 2/3, hence the factor 3/7.
    (3. / 7.) * (1. + 2. * vertical.clamp(0., 1.))
}
fn solve(p: &Project, c: &Case, z: usize, stop: &Cancel, overcast: bool) -> Result<Light> {
    let room = Room::new(c, z)?;
    let mut setup = c.optical_input();
    if overcast {
        setup.sky_lux = 100.;
        setup.sun_lux = 0.;
        setup.resolution = setup.resolution.clamp(12, 24);
        setup.rays = setup.rays.clamp(512, 2048);
        setup.bounces = setup.bounces.clamp(3, 8);
        setup.day = 1;
        setup.hour = 12.;
    }
    let l = &setup;
    ensure!(
        c.finish().is_none_or(|q| !q.source.trim().is_empty()),
        "Quelle der Oberfläche fehlt / Manca la fonte della finitura"
    );
    ensure!(overcast || p.site.oriented, "Norden / Nord");
    ensure!(
        (2..=64).contains(&l.resolution)
            && (8..=8192).contains(&l.rays)
            && l.bounces <= 16
            && l.workplane > 0.
            && l.workplane < room.zone.height
            && l.sky_lux >= 0.
            && l.sun_lux >= 0.
            && (1..=366).contains(&l.day)
            && (0.0..=24.).contains(&l.hour),
        "Licht / Luce"
    );
    ensure!(
        [
            l.wall,
            l.ceiling,
            l.floor,
            l.transmittance,
            c.usage_for(room.zone).shade
        ]
        .iter()
        .all(|v| (0.0..=1.0).contains(v)),
        "Reflexion / Riflessione"
    );
    let raw = if overcast {
        DVec3::ZERO
    } else {
        sun_vector(p.site.lat, p.site.lon, l.day, l.hour - p.site.utc_offset)
    };
    let angle = if overcast {
        0.
    } else {
        p.site.north.to_radians()
    };
    let sun = DVec3::new(
        raw.x * angle.cos() + raw.y * angle.sin(),
        -raw.x * angle.sin() + raw.y * angle.cos(),
        raw.z,
    );
    let beam = if sun.z > 0. { l.sun_lux } else { 0. };
    let ground = 0.2 * (l.sky_lux + beam * sun.z.max(0.));
    // Build the frame against the entire opening. A face split at a room
    // boundary must never introduce an extra mullion.
    let mut panes = std::collections::BTreeMap::new();
    for (_, o) in c
        .model
        .openings()
        .filter(|(f, o)| f.outside() && o.window())
    {
        let Some(w) = c
            .parts
            .get(&crate::library::components::window(o.id))
            .and_then(|s| s.part.window.as_ref())
        else {
            continue;
        };
        let axis = (o.b.v() - o.a.v()).normalize();
        let (_, unit, lo, hi, _, _) = panes.entry(o.id).or_insert((
            w,
            axis,
            f64::INFINITY,
            f64::NEG_INFINITY,
            o.sill,
            o.sill + o.height,
        ));
        for pt in [o.a, o.b] {
            let t = pt.v().dot(*unit);
            *lo = lo.min(t);
            *hi = hi.max(t);
        }
    }
    let sun_factor = 1. - c.usage_for(room.zone).shade;
    let tau = |h: &Hit| {
        let Some((w, axis, lo, hi, sill, head)) = h.opening.and_then(|id| panes.get(&id)) else {
            return l.transmittance * sun_factor;
        };
        let pos = h.point.truncate().dot(*axis);
        let edge = (pos - lo)
            .min(hi - pos)
            .min(h.point.z - sill)
            .min(head - h.point.z);
        if edge < w.frame_mm / 1000. {
            0.
        } else {
            w.tau * sun_factor
        }
    };
    let (cols, rows, points) = room.points(l.resolution, l.workplane);
    let empty = Map {
        cols,
        rows,
        values: vec![None; points.len()],
    };
    let mut r = Light {
        total: empty.clone(),
        direct: empty.clone(),
        diffuse: empty.clone(),
        reflected: empty,
        altitude: sun.z.asin().to_degrees(),
        points: 0,
        rays: l.rays,
        bounces: l.bounces,
    };
    let direct = |at: DVec3, n: DVec3| -> f64 {
        let q = n.dot(sun);
        if beam > 0. && q > 0. {
            room.cast(at, sun)
                .filter(|h| h.kind == Surface::Glass && room.visible_sky(h.point, sun))
                .map_or(0., |h| tau(&h) * beam * q)
        } else {
            0.
        }
    };
    for (i, pt) in points.into_iter().enumerate() {
        stop.check()?;
        let Some(point) = pt else { continue };
        r.points += 1;
        let ds = direct(point, DVec3::Z);
        let (mut diffuse, mut reflected) = (0., 0.);
        let mut rng = Rng(1 + i as u64);
        let offset = rng.unit();
        for j in 0..l.rays {
            if j % 128 == 0 {
                stop.check()?
            }
            let mut at = point;
            let mut d = hemisphere(
                DVec3::Z,
                (j as f64 + 0.5) / l.rays as f64,
                (j as f64 * 0.618033988749895 + offset).fract(),
            );
            let mut weight = 1.;
            for k in 0..=l.bounces {
                let Some(h) = room.cast(at, d) else { break };
                if h.kind == Surface::Glass {
                    if room.visible_sky(h.point, d) {
                        let exterior = if d.z < 0. {
                            ground
                        } else if overcast {
                            l.sky_lux * sky_weight(d.z)
                        } else {
                            l.sky_lux
                        };
                        let e = weight * tau(&h) * exterior;
                        if k == 0 { diffuse += e } else { reflected += e }
                    }
                    break;
                }
                if k == l.bounces {
                    break;
                }
                weight *= match h.kind {
                    Surface::Ceiling => l.ceiling,
                    Surface::Floor => l.floor,
                    _ => l.wall,
                };
                if weight < 1e-6 {
                    break;
                }
                at = h.point + h.normal * (BIAS * 4.);
                reflected += weight * direct(at, h.normal);
                d = hemisphere(h.normal, rng.unit(), rng.unit());
            }
        }
        diffuse /= l.rays as f64;
        reflected /= l.rays as f64;
        r.direct.values[i] = Some(ds);
        r.diffuse.values[i] = Some(diffuse);
        r.reflected.values[i] = Some(reflected);
        r.total.values[i] = Some(ds + diffuse + reflected)
    }
    ensure!(r.points > 0, "Kein Messpunkt / Nessun punto");
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overcast_has_unit_horizontal_illuminance() {
        assert!((sky_weight(1.) / sky_weight(0.) - 3.).abs() < 1e-12);
        let n = 10000;
        let value = (0..n)
            .map(|i| sky_weight(hemisphere(DVec3::Z, (i as f64 + 0.5) / n as f64, 0.).z))
            .sum::<f64>()
            / n as f64;
        assert!((value - 1.).abs() < 1e-6);
    }
    #[test]
    fn factor_is_sunless_and_independent_of_location() {
        let mut p = Project::new_room("Licht", 4., 5., 3.).unwrap();
        let calc = |p: &Project| overcast(p, &p.cases[0], 0, &Cancel::default()).unwrap();
        let first = calc(&p);
        assert!(first.total.stats().1 > 0.);
        assert_eq!(first.direct.stats(), (0., 0., 0.));
        p.site.oriented = false;
        p.site.north = 133.;
        let c = &mut p.cases[0];
        c.optics.sun_lux = 95000.;
        c.optics.sky_lux = 0.;
        c.optics.hour = 22.;
        assert_eq!(calc(&p).total.values, first.total.values);
        p.cases[0].usage.shade = 1.;
        assert_eq!(calc(&p).total.stats(), (0., 0., 0.));
    }
}
