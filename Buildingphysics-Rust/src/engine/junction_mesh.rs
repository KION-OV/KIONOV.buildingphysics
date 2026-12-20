//! Idealized junction cross sections, per metre. Film temperatures 0 and 1.
//! Conductances are assembled once on a layer-conforming rectilinear grid.
use super::{Cancel, Link, Matrix, subdivide};
use crate::{
    library::joints::{Kind, Line},
    model::Case,
};
use anyhow::{Result, ensure};
use serde::Serialize;
#[derive(Clone, Debug, Serialize)]
pub struct Estimate {
    pub psi: f64,
    pub l2d: f64,
    pub factor: f64,
    pub imbalance: f64,
    pub cells: usize,
    pub delta: f64,
    pub parallel: bool,
}
struct Arm {
    bands: Vec<(f64, f64)>,
    d: f64,
    si: f64,
    se: f64,
    parallel: bool,
}
impl Arm {
    fn make(c: &Case, key: &str, invert: bool) -> Option<Self> {
        let mut bands = Vec::new();
        let mut parallel = false;
        let (si, se) = if let Some(spec) = c.parts.get(key) {
            let p = &spec.part;
            for l in &p.layers {
                let mut k = spec.materials.get(&l.material)?.lambda;
                if let Some(b) = &l.parallel {
                    k += b.fraction * (spec.materials.get(&b.material)?.lambda - k);
                    parallel = true;
                }
                bands.push((l.mm / 1000., k));
            }
            (p.rsi, p.rse)
        } else if key.starts_with("W-") && !c.assigned_walls() {
            let f = &c.fabric;
            for (i, l) in f.layers.iter().enumerate() {
                let mut k = l.conductivity;
                if let Some(b) = f.strip_at(i) {
                    k += b.fraction * (b.conductivity - k);
                    parallel = true;
                }
                bands.push((l.mm / 1000., k));
            }
            (f.rsi, f.rse)
        } else {
            return None;
        };
        if invert {
            bands.reverse();
        }
        let d = bands.iter().map(|q| q.0).sum::<f64>();
        if !(0.01..=1.5).contains(&d)
            || bands.len() > 40
            || bands.iter().any(|&(w, k)| w <= 0. || k <= 0.)
        {
            return None;
        }
        Some(Self {
            bands,
            d,
            si,
            se,
            parallel,
        })
    }
    fn u(&self) -> f64 {
        1. / (self.si + self.se + self.bands.iter().map(|(d, k)| d / k).sum::<f64>())
    }
    fn grid(&self, h: f64, tee: bool) -> Vec<f64> {
        let mut knots = vec![0.];
        let mut x = 0.;
        for &(d, _) in &self.bands {
            x += d;
            knots.push(x);
        }
        knots.push(x + 1.);
        if tee {
            knots.push(-1.);
        }
        subdivide(knots, h)
    }
    fn k(&self, mut x: f64) -> f64 {
        for &(d, k) in &self.bands {
            if x <= d {
                return k;
            }
            x -= d;
        }
        self.bands.last().unwrap().1
    }
}
pub fn estimate(c: &Case, line: &Line) -> Option<Estimate> {
    use Kind::*;
    if c.buried(line)
        || line.parts.len() < 2
        || line.zones.iter().any(|&i| {
            c.model
                .shell
                .boundary
                .unheated
                .contains(&c.model.zones[i].id)
        })
    {
        return None;
    }
    let inv = line.kind == Reentrant;
    let tee = matches!(line.kind, Slab | Partition);
    match line.kind {
        Corner | Reentrant | Partition
            if (line.angle? - if inv { 270. } else { 90. }).abs() < 0.01 => {}
        Roof if c.model.shell.roof(line.floor).is_none() => {}
        Slab if line.parts.len() == 3 => {}
        _ => return None,
    }
    if tee
        && line
            .parts
            .get(2)
            .is_some_and(|k| c.parts.assignments.get(k) != c.parts.assignments.get(&line.parts[0]))
    {
        return None;
    }
    let a = Arm::make(c, &line.parts[0], inv)?;
    let b = Arm::make(c, &line.parts[1], inv)?;
    let reference = match line.kind {
        Slab => 2. * a.u(),
        Partition => (2. + b.d) * a.u(),
        Roof => a.u() + b.u(),
        _ => (1. + b.d / 2.) * a.u() + (1. + a.d / 2.) * b.u(),
    };
    let run = |h| mesh(&a, &b, inv, tee, h, reference);
    let coarse = run(0.04).ok()?;
    let mut fine = run(0.02).ok()?;
    fine.delta = fine.psi - coarse.psi;
    Some(fine)
}
fn mesh(a: &Arm, b: &Arm, inv: bool, tee: bool, h: f64, reference: f64) -> Result<Estimate> {
    let xx = a.grid(h, false);
    let yy = b.grid(h, tee);
    let nx = xx.len() - 1;
    let ny = yy.len() - 1;
    let mut cells = vec![usize::MAX; nx * ny];
    let mut mat = Vec::new();
    let mut sys = Matrix {
        links: vec![],
        diag: vec![],
    };
    let mut rhs = Vec::new();
    let mut film = Vec::new();
    for (j, y) in yy.windows(2).enumerate() {
        let cy = (y[0] + y[1]) * 0.5;
        let dy = y[1] - y[0];
        for (i, x) in xx.windows(2).enumerate() {
            let cx = (x[0] + x[1]) * 0.5;
            let dx = x[1] - x[0];
            let wall = cx < a.d;
            let fin = cy >= 0. && cy < b.d;
            if !wall && !fin {
                continue;
            }
            let k = if wall && (tee || !fin || cx / a.d <= cy / b.d) {
                a.k(cx)
            } else {
                b.k(cy)
            };
            let n = mat.len();
            let pos = j * nx + i;
            cells[pos] = n;
            mat.push(k);
            sys.diag.push(0.);
            rhs.push(0.);
            let mut link = |other: usize, prev: f64, d: f64, area: f64| {
                if other == usize::MAX {
                    return;
                }
                let g = 2. * area / (prev / mat[other] + d / k);
                sys.links.push(Link { a: n, b: other, g });
                sys.diag[n] += g;
                sys.diag[other] += g;
            };
            if i > 0 {
                link(cells[pos - 1], x[0] - xx[i - 1], dx, dy);
            }
            if j > 0 {
                link(cells[pos - nx], y[0] - yy[j - 1], dy, dx);
            }
            let mut side = |inner: bool, arm: &Arm, d: f64, area: f64| {
                let warm = inner != inv;
                let r = if warm { arm.si } else { arm.se };
                let g = area / (r + d * 0.5 / k);
                sys.diag[n] += g;
                if warm {
                    rhs[n] += g;
                }
                film.push((n, warm, g, r / area));
            };
            if i == 0 {
                side(false, a, dx, dy);
            }
            if !tee && j == 0 {
                side(false, b, dy, dx);
            }
            if (x[1] - a.d).abs() < 1e-9 && !fin {
                side(true, a, dx, dy);
            }
            if !wall && (y[1] - b.d).abs() < 1e-9 {
                side(true, b, dy, dx);
            }
            if tee && !wall && y[0].abs() < 1e-9 {
                side(true, b, dy, dx);
            }
        }
    }
    let mut t = vec![0.5; mat.len()];
    sys.solve(&rhs, &mut t, &Cancel::default())?;
    let (mut hot, mut cold, mut factor) = (0., 0., 1f64);
    for (i, warm, g, r) in film {
        if warm {
            let q = g * (1. - t[i]);
            hot += q;
            factor = factor.min(1. - q * r);
        } else {
            cold += g * t[i];
        }
    }
    let imbalance = (hot - cold).abs();
    ensure!(
        hot > 0. && imbalance < 1e-5 && (0.0..=1.).contains(&factor),
        "FVM"
    );
    Ok(Estimate {
        psi: hot - reference,
        l2d: hot,
        factor,
        imbalance,
        cells: t.len(),
        delta: 0.,
        parallel: a.parallel || b.parallel,
    })
}
