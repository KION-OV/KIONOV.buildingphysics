//! Thermal transmittance and steady conduction in a rectilinear detail.
//! Each internal link is assembled once with two half-cell resistances.
use super::Cancel;
#[path="junction_mesh.rs"]
pub mod junction_mesh;
use crate::model::*;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transmission {
    pub key: String,
    pub area: f64,
    pub u: f64,
    pub h: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Heat {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<Transmission>,
    pub u: f64,
    pub resistance: f64,
    pub interfaces: Vec<f64>,
    pub flux: f64,
    pub mass: f64,
    pub capacity: f64,
    pub opaque: f64,
    pub openings: f64,
    pub envelope: f64,
    pub h: f64,
    pub sd: f64,
}
pub fn heat(c: &Case) -> Result<Heat> {
    let f = &c.fabric;
    f.validate()?;
    c.model.ready()?;
    c.require_envelope()?;
    let ventilated = crate::klimahaus::static137::cladding::Local::for_case(c)?;
    let u = f.u();
    let q = u * (f.inside - f.outside);
    let q1 = f.path_u(false, 0.) * (f.inside - f.outside);
    let mut t = f.outside + f.rse * q1;
    let mut interfaces = vec![t];
    let mut mass = 0.;
    let mut capacity = 0.;
    let mut sd = 0.;
    for (i, l) in f.layers.iter().enumerate() {
        let d = l.mm / 1000.;
        let strip = f.strip_at(i);
        let frac = strip.map_or(0., |s| s.fraction);
        mass += d * ((1. - frac) * l.density + frac * strip.map_or(0., |s| s.density));
        capacity += d
            * ((1. - frac) * l.density * l.capacity
                + frac * strip.map_or(0., |s| s.density * s.capacity))
            / 1000.;
        sd += d * l.mu;
        t += q1 * d / l.conductivity;
        interfaces.push(t);
    }
    let mut openings = 0.;
    let mut opaque = 0.;
    let mut envelope = 0.;
    let mut h = c.bridge_h()?;
    let mut wall_h = 0.;
    let panes = c.window_data()?;
    let mut rows = std::collections::BTreeMap::new();
    let mut add = |key: String, area: f64, transmittance: f64| {
        h += area * transmittance;
        if !c.parts.is_empty() {
            let row = rows.entry(key.clone()).or_insert(Transmission {
                key,
                area: 0.,
                u: transmittance,
                h: 0.,
            });
            row.area += area;
            row.h += area * transmittance;
        }
    };
    for face in c.model.faces.iter().filter(|x| x.outside()) {
        opaque += face.opaque;
        envelope += face.gross;
        let local = ventilated.face(c, face)
            .unwrap_or_else(|| c.wall_part(face).map_or(u, |s| s.opaque_u()));
        wall_h += local * face.opaque;
        add(
            crate::library::components::wall(face.wall, true),
            face.opaque,
            local,
        );
        for o in &face.openings {
            openings += o.area;
            if o.window() {
                add(
                    crate::library::components::window(o.id),
                    o.area,
                    panes.get(&o.id).map_or(f.uw, |p| p.uw),
                );
            } else {
                add(
                    crate::library::components::door(o.id),
                    o.area,
                    c.door_u(o.id),
                );
            }
        }
    }
    for d in c
        .model
        .horizontal
        .iter()
        .filter(|d| d.to.is_none() && !d.junction)
    {
        let key = c.model.slab_key(d);
        let local = ventilated.deck(c, d).unwrap_or_else(|| {
            c.parts.get(&key)
                .map_or(if d.top { f.roof_u } else { f.floor_u }, |s| s.opaque_u())
        });
        add(key, d.area, local);
        envelope += d.area;
    }
    ensure!(h >= 0. && h.is_finite(), "Hüllwert / Trasmissione");
    Ok(Heat {
        components: rows.into_values().collect(),
        u: if opaque > 0. && c.assigned_walls() {
            wall_h / opaque
        } else {
            u
        },
        resistance: 1. / u,
        interfaces,
        flux: q,
        mass,
        capacity,
        opaque,
        openings,
        envelope,
        h,
        sd,
    })
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Field3 {
    pub axes: [Vec<f64>; 3],
    pub t: Vec<f64>,
    pub conductivity: Vec<f64>,
    pub surface_min: f64,
    pub surface_max: f64,
    pub q_outer: f64,
    pub q_inner: f64,
    pub residual: f64,
    pub steps: usize,
}
impl Field3 {
    pub fn shape(&self) -> [usize; 3] {
        self.axes.each_ref().map(|a| a.len().saturating_sub(1))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MeshDelta {
    pub from_resolution: usize,
    pub cells: usize,
    pub delta_psi: f64,
    pub delta_chi: Option<f64>,
    pub delta_min: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bridge {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<MeshDelta>,
    pub field: Field3,
    pub psi: f64,
    pub chi: Option<f64>,
    pub reference_u: f64,
    pub linear_conductance: f64,
    pub coupling: f64,
    pub factor: f64,
}
pub(super) fn subdivide(mut knots: Vec<f64>, spacing: f64) -> Vec<f64> {
    knots.sort_by(f64::total_cmp);
    knots.dedup_by(|a, b| (*a - *b).abs() < 1e-10);
    let mut nodes = vec![knots[0]];
    for e in knots.windows(2) {
        let n = (((e[1] - e[0]) / spacing - 1e-9).ceil() as usize).clamp(1, 84);
        for i in 1..=n {
            nodes.push(e[0] + (e[1] - e[0]) * i as f64 / n as f64)
        }
    }
    nodes
}
fn mesh(mut knots: Vec<f64>, length: f64, n: usize, focus: bool) -> Vec<f64> {
    let h = length / n as f64;
    if focus {
        for p in knots.clone() {
            if p > 1e-8 && p < length - 1e-8 {
                for d in [0.25 * h, 0.65 * h] {
                    for t in [p - d, p + d] {
                        if t > 0. && t < length && knots.iter().all(|q| (*q - t).abs() >= 0.15 * h)
                        {
                            knots.push(t)
                        }
                    }
                }
            }
        }
    }
    subdivide(knots, h)
}
fn limits_for_axis(length: f64, sizes: &[f64]) -> Vec<f64> {
    let mut edges = vec![0., length];
    for &mm in sizes {
        let gap = mm * 0.001;
        if gap > 1e-6 && gap < length {
            edges.extend([(length - gap) * 0.5, (length + gap) * 0.5])
        }
    }
    edges
}
#[derive(Clone, Copy)]
struct Link {
    a: usize,
    b: usize,
    g: f64,
}
struct Matrix {
    links: Vec<Link>,
    diag: Vec<f64>,
}
impl Matrix {
    fn apply(&self, x: &[f64], b: &mut [f64]) {
        for ((q, d), p) in b.iter_mut().zip(&self.diag).zip(x) {
            *q = *d * *p
        }
        for edge in &self.links {
            let Link { a, b: j, g } = *edge;
            b[a] -= g * x[j];
            b[j] -= g * x[a]
        }
    }
    fn solve(&self, rhs: &[f64], t: &mut [f64], stop: &Cancel) -> Result<(usize, f64)> {
        let n = t.len();
        let mut ap = vec![0.; n];
        self.apply(t, &mut ap);
        let mut r: Vec<f64> = rhs.iter().zip(&ap).map(|(b, q)| b - q).collect();
        let dot = |x: &[f64], y: &[f64]| x.iter().zip(y).map(|(a, b)| a * b).sum::<f64>();
        let mut z: Vec<f64> = r.iter().zip(&self.diag).map(|(a, b)| a / b).collect();
        let mut v = z.clone();
        let mut rz = dot(&r, &z);
        let scale = dot(rhs, rhs).sqrt().max(1.);
        for it in 0..5000 {
            if it % 8 == 0 {
                stop.check()?
            }
            let res = dot(&r, &r).sqrt() / scale;
            if res < 1e-10 {
                return Ok((it, res));
            }
            self.apply(&v, &mut ap);
            let pap = dot(&v, &ap);
            ensure!(
                pap > 0. && pap.is_finite(),
                "Singuläres System / Sistema singolare"
            );
            let alpha = rz / pap;
            for i in 0..n {
                t[i] += alpha * v[i];
                r[i] -= alpha * ap[i];
                z[i] = r[i] / self.diag[i]
            }
            let next = dot(&r, &z);
            let beta = next / rz;
            for i in 0..n {
                v[i] = z[i] + beta * v[i]
            }
            rz = next
        }
        anyhow::bail!("Keine Konvergenz / Convergenza non raggiunta")
    }
}
fn conduction(f: &Fabric, d: &Detail, spatial: bool, stop: &Cancel) -> Result<Field3> {
    let mut limits = vec![0.];
    let mut k = Vec::new();
    for l in &f.layers {
        limits.push(limits.last().unwrap() + l.mm * 0.001);
        k.push(l.conductivity)
    }
    if d.end_insulation_mm > 0. {
        limits.push(limits.last().unwrap() + d.end_insulation_mm * 0.001);
        k.push(f.layers.last().unwrap().conductivity)
    }
    let length = *limits.last().unwrap();
    let anchor = if spatial { d.anchor_mm } else { 0. };
    let mut strip_edges = vec![d.strip_mm, anchor];
    strip_edges.extend(f.strips().map(|s| 1000. * d.width * s.fraction));
    let mut a = [
        limits.clone(),
        limits_for_axis(d.width, &strip_edges),
        if spatial {
            limits_for_axis(d.height, &[anchor])
        } else {
            vec![0., 1.]
        },
    ];
    let lens = [length, d.width, d.height];
    let active = if spatial { 3 } else { 2 };
    for part in d.inserts.iter().filter(|v| spatial || !v.local_3d) {
        ensure!(
            part.conductivity > 0. && part.conductivity <= 500.,
            "λ · {}",
            part.label
        );
        for axis in 0..if part.local_3d { 3 } else { 2 } {
            let lo = part.from_mm[axis] * 0.001;
            let hi = part.to_mm[axis] * 0.001;
            ensure!(
                lo >= 0. && hi >= lo + 0.00001 && hi <= lens[axis] + 1e-8,
                "Einsatz außerhalb / Inserto esterno · {} · {}",
                part.label,
                ["X", "Y", "Z"][axis]
            );
            a[axis].extend([lo, hi.min(lens[axis])]);
        }
    }
    let axes = std::array::from_fn(|i| {
        if i < active {
            mesh(a[i].clone(), lens[i], d.resolution, d.refine)
        } else {
            vec![0., 1.]
        }
    });
    let [nx, ny, nz] = axes.each_ref().map(|x| x.len() - 1);
    let n = nx * ny * nz;
    ensure!(n <= 250_000, "Netz zu groß / Griglia troppo grande");
    let widths = axes
        .each_ref()
        .map(|a| a.windows(2).map(|x| x[1] - x[0]).collect::<Vec<_>>());
    let mut mat = Vec::with_capacity(n);
    let mut t = Vec::with_capacity(n);
    let mut rhs = vec![0.; n];
    let mut m = Matrix {
        links: Vec::with_capacity(n * 3),
        diag: vec![0.; n],
    };
    let (mut outer, mut inner) = (Vec::new(), Vec::new());
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let i = x + nx * (y + ny * z);
                let idx = [x, y, z];
                let ds = std::array::from_fn::<_, 3, _>(|a| widths[a][idx[a]]);
                let [u, v, w] = std::array::from_fn(|a| axes[a][idx[a]] + 0.5 * ds[a]);
                let layer = limits.partition_point(|edge| *edge <= u) - 1;
                let strip = (v - 0.5 * d.width).abs() * 2000. < d.strip_mm;
                let pin = spatial
                    && ((v - 0.5 * d.width).abs().max((w - 0.5 * d.height).abs()) * 2000. < anchor);
                let base = f
                    .strip_at(layer)
                    .filter(|s| (v - d.width * 0.5).abs() * 2. <= d.width * s.fraction)
                    .map_or(k[layer], |s| s.conductivity);
                let mut lambda = if pin {
                    d.anchor_k
                } else if strip && layer + 1 == f.layers.len() {
                    d.strip_k
                } else {
                    base
                };
                for part in &d.inserts {
                    if part.local_3d && !spatial {
                        continue;
                    }
                    if [u, v, w]
                        .iter()
                        .enumerate()
                        .take(if part.local_3d { 3 } else { 2 })
                        .all(|(i, x)| part.from_mm[i] <= x * 1000. && x * 1000. < part.to_mm[i])
                    {
                        lambda = part.conductivity
                    }
                }
                mat.push(lambda);
                t.push(f.outside + (f.inside - f.outside) * u / length);
                for a in 0..3 {
                    if idx[a] == 0 {
                        continue;
                    }
                    let j = i - [1, nx, nx * ny][a];
                    let area = ds[(a + 1) % 3] * ds[(a + 2) % 3];
                    let g = area / (0.5 * ds[a] / lambda + 0.5 * widths[a][idx[a] - 1] / mat[j]);
                    m.links.push(Link { a: i, b: j, g });
                    m.diag[i] += g;
                    m.diag[j] += g;
                }
                let area = ds[1] * ds[2];
                if x == 0 {
                    let g = area / (f.rse + 0.5 * ds[0] / lambda);
                    m.diag[i] += g;
                    rhs[i] += g * f.outside;
                    outer.push((i, g))
                }
                if x + 1 == nx {
                    let g = area / (f.rsi + 0.5 * ds[0] / lambda);
                    m.diag[i] += g;
                    rhs[i] += g * f.inside;
                    inner.push((i, g, area))
                }
            }
        }
    }
    let (steps, residual) = m.solve(&rhs, &mut t, stop)?;
    let q_outer = outer
        .iter()
        .map(|(i, g)| g * (t[*i] - f.outside))
        .sum::<f64>();
    let mut q_inner = 0.;
    let mut surface_min = f64::INFINITY;
    let mut surface_max = f64::NEG_INFINITY;
    for (i, g, a) in inner {
        let flow = g * (f.inside - t[i]);
        let surface = f.inside - f.rsi * flow / a;
        q_inner += flow;
        surface_min = surface_min.min(surface);
        surface_max = surface_max.max(surface)
    }
    ensure!(
        (q_inner - q_outer).abs() < 1e-5 * q_inner.abs().max(1.),
        "Wärmebilanz / Bilancio termico"
    );
    Ok(Field3 {
        axes,
        t,
        conductivity: mat,
        surface_min,
        surface_max,
        q_outer,
        q_inner,
        residual,
        steps,
    })
}
pub fn bridge(c: &Case, stop: &Cancel) -> Result<Bridge> {
    let mut fine = solve_detail(&c.fabric, &c.detail, stop)?;
    if c.detail.resolution >= 6 {
        let mut d = c.detail.clone();
        d.resolution /= 2;
        stop.check()?;
        let coarse = solve_detail(&c.fabric, &d, stop)?;
        fine.change = Some(MeshDelta {
            from_resolution: d.resolution,
            cells: coarse.field.t.len(),
            delta_psi: fine.psi - coarse.psi,
            delta_chi: fine.chi.zip(coarse.chi).map(|(x, y)| x - y),
            delta_min: fine.field.surface_min - coarse.field.surface_min,
        });
    }
    Ok(fine)
}
fn solve_detail(f: &Fabric, d: &Detail, stop: &Cancel) -> Result<Bridge> {
    f.validate()?;
    ensure!(
        (0.05..=10.).contains(&d.width)
            && (0.05..=10.).contains(&d.height)
            && d.strip_k > 0.
            && d.anchor_k > 0.
            && (0.0..=d.width * 1000.).contains(&d.strip_mm)
            && (0.0..=d.height.min(d.width) * 1000.).contains(&d.anchor_mm)
            && (0.0..=500.).contains(&d.end_insulation_mm)
            && (3..=72).contains(&d.resolution),
        "Detailgrenzen / Parametri del nodo"
    );
    let delta = f.inside - f.outside;
    ensure!(delta.abs() > 1e-5, "ΔT = 0");
    let reference_u =
        f.with_resistance(d.end_insulation_mm * 0.001 / f.layers.last().unwrap().conductivity);
    let section = conduction(f, d, false, stop)?;
    let linear_conductance = section.q_inner / delta;
    let psi = linear_conductance - reference_u * d.width;
    let field = if d.three_d {
        conduction(f, d, true, stop)?
    } else {
        section
    };
    let coupling = field.q_inner / delta;
    let chi = d
        .three_d
        .then_some(coupling - linear_conductance * d.height);
    let factor = (if delta > 0. {
        field.surface_min
    } else {
        field.surface_max
    } - f.outside)
        / delta;
    Ok(Bridge {
        change: None,
        field,
        psi,
        chi,
        reference_u,
        linear_conductance,
        coupling,
        factor,
    })
}
/// Signed heat flow per unit area, positive from the inside boundary towards
/// the outside. Interior interfaces use the same series resistance as the solve.
impl Field3 {
    pub fn flux(
        &self,
        index: usize,
        axis: usize,
        inside: f64,
        outside: f64,
        rsi: f64,
        rse: f64,
    ) -> f64 {
        let sh = self.shape();
        let stride = [1, sh[0], sh[0] * sh[1]][axis];
        let k = (index / stride) % sh[axis];
        let h = |i: usize| self.axes[axis][i + 1] - self.axes[axis][i];
        let a = h(k) / (2. * self.conductivity[index]);
        let left = if k > 0 {
            let j = index - stride;
            (self.t[index] - self.t[j]) / (a + h(k - 1) / (2. * self.conductivity[j]))
        } else if axis == 0 {
            (self.t[index] - outside) / (a + rse)
        } else {
            0.
        };
        let right = if k + 1 < sh[axis] {
            let j = index + stride;
            (self.t[j] - self.t[index]) / (a + h(k + 1) / (2. * self.conductivity[j]))
        } else if axis == 0 {
            (inside - self.t[index]) / (a + rsi)
        } else {
            0.
        };
        (left + right) * 0.5
    }
}
