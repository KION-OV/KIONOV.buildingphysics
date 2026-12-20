//! Quasi-steady Boussinesq momentum on the staggered gas-cell graph.
//! The momentum operator is skew with respect to the velocity power
//! pairing: advection neither adds nor removes kinetic energy. With the
//! cycle factor K=LL' set v=L'z. Solve v+B(v,v)=L^-1 b by damped Newton.
//! The full momentum Jacobian acts matrix-free on every Krylov vector.
use super::*;
use std::cell::RefCell;

struct Pair {
    from: usize,
    to: usize,
    primary: usize,
    secondary: usize,
}
pub(super) struct Inertia {
    pairs: Vec<Pair>,
    last: RefCell<Option<Cache>>,
    proposed: RefCell<Option<Vec<f64>>>,
    work: std::cell::Cell<Work>,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Work {
    pub calls: u64,
    pub exact_cache: u64,
    pub predictions: u64,
    pub immediate: u64,
    pub retries: u64,
    pub failures: u64,
    pub products: u64,
    pub residuals: u64,
    pub largest_ratio: f64,
}
/// Keep a snapshot at the linearisation point. A rejected trial must
/// not overwrite the origin of the next damped velocity increment.
pub(in crate::solver) struct Prediction<'a> {
    anchor: Vec<f64>,
    delta: Vec<f64>,
    owner: &'a Inertia,
}
impl Prediction<'_> {
    pub(in crate::solver) fn stage(&self, alpha: f64) {
        let v: Vec<_> = self
            .anchor
            .iter()
            .zip(&self.delta)
            .map(|(x, dx)| x + alpha * dx)
            .collect();
        self.owner
            .proposed
            .replace(v.iter().all(|x| x.is_finite()).then_some(v));
    }
}
struct Cache {
    forcing: Vec<f64>,
    volumes: Vec<f64>,
    steps: usize,
    error: f64,
    scaled: Vec<f64>,
}
impl Inertia {
    pub(super) fn build(axes: usize, ids: &[usize], adj: &[[usize; 6]], faces: &[Face]) -> Self {
        let mut pairs = Vec::new();
        for &i in ids {
            for axis in 0..axes {
                let left = adj[i][2 * axis];
                let right = adj[i][2 * axis + 1];
                if left != NONE && right != NONE {
                    pairs.push(Pair {
                        from: left,
                        to: right,
                        primary: left,
                        secondary: right,
                    });
                }
                for dir in 0..axes {
                    if dir == axis {
                        continue;
                    }
                    let cross = adj[i][2 * dir + 1];
                    if cross == NONE {
                        continue;
                    }
                    for k in [2 * axis, 2 * axis + 1] {
                        let from = adj[i][k];
                        let to = adj[faces[cross].b][k];
                        if from != NONE && to != NONE {
                            pairs.push(Pair {
                                from,
                                to,
                                primary: cross,
                                secondary: NONE,
                            });
                        }
                    }
                }
            }
        }
        Self {
            pairs,
            last: Default::default(),
            proposed: Default::default(),
            work: Default::default(),
        }
    }
    // Project the dual finite-volume momentum transfer into cycle space.
    // Two half fluxes form one longitudinal interface. In the transverse
    // direction each of the two neighboring pressure cells supplies half.
    fn apply(&self, c: &Network, carry: &[f64], q: &[f64], f: &mut [f64]) {
        let mut g = vec![0.; q.len()];
        self.face_advection(c, carry, q, &mut g);
        for (face, g) in c.faces.iter().zip(g) {
            for &(m, s) in &face.coeff {
                f[m] += s * g;
            }
        }
    }
    fn face_advection(&self, c: &Network, carry: &[f64], q: &[f64], g: &mut [f64]) {
        for e in &self.pairs {
            let (i, j) = (e.from, e.to);
            let area = c.faces[i].area * c.faces[j].area;
            let rate = carry[e.primary]
                + if e.secondary == NONE {
                    0.
                } else {
                    carry[e.secondary]
                };
            let a = 0.25 * c.density * rate / area;
            g[i] += a * q[j];
            g[j] -= a * q[i];
        }
    }
    // Derivative of the skew momentum transfer with respect to both
    // the transporting and the transported velocity. Construct face
    // contributions once so the Jacobian needs only one projection.
    pub(super) fn face_direction(&self, c: &Network, q: &[f64], dq: &[f64], out: &mut [f64]) {
        if let Some(grid) = &c.rectangular {
            for ((g, x), a) in out.iter_mut().zip(dq).zip(&grid.shear) {
                *g += x * a;
            }
            if !grid.inertial {
                return;
            }
        } else if !c.convective {
            return;
        }
        for e in &self.pairs {
            let (i, j) = (e.from, e.to);
            let area = c.faces[i].area * c.faces[j].area;
            let rate = |x: &[f64]| {
                0.25 * c.density
                    * (x[e.primary]
                        + if e.secondary == NONE {
                            0.
                        } else {
                            x[e.secondary]
                        })
                    / area
            };
            let u = rate(q);
            let du = rate(dq);
            out[i] += u * dq[j] + du * q[j];
            out[j] -= u * dq[i] + du * q[i];
        }
    }
    pub(super) fn extra(&self, c: &Network, q: &[f64], dq: Option<&[f64]>, n: usize) -> Vec<f64> {
        if let Some(grid) = &c.rectangular {
            let x = dq.unwrap_or(q);
            let mut g = grid
                .shear
                .iter()
                .zip(x)
                .map(|(a, b)| a * b)
                .collect::<Vec<_>>();
            if grid.inertial {
                self.face_advection(c, q, x, &mut g);
                if let Some(d) = dq {
                    self.face_advection(c, d, q, &mut g);
                }
            }
            return grid.force(&g);
        }
        let mut f = vec![0.; n];
        if c.convective {
            if let Some(d) = dq {
                self.apply(c, q, d, &mut f);
                self.apply(c, d, q, &mut f);
            } else {
                self.apply(c, q, q, &mut f);
            }
        }
        c.drag(q, dq, &mut f);
        c.factor.forward(&mut f);
        f
    }
    fn count(&self, update: impl FnOnce(&mut Work)) {
        let mut v = self.work.get();
        update(&mut v);
        self.work.set(v);
    }
    pub(super) fn stats(&self, reset: bool) -> Work {
        if reset {
            self.work.take()
        } else {
            self.work.get()
        }
    }
    pub(super) fn prediction(&self, dz: &[f64], scale: f64) -> Option<Prediction<'_>> {
        let last = self.last.borrow();
        let base = last.as_ref()?;
        if base.scaled.len() != dz.len() || dz.is_empty() {
            return None;
        }
        Some(Prediction {
            anchor: base.scaled.clone(),
            delta: dz.iter().map(|z| z / scale).collect(),
            owner: self,
        })
    }
    fn residual(&self, c: &Network, b: &[f64], v: &[f64]) -> (Vec<f64>, Vec<f64>) {
        self.count(|m| m.residuals += 1);
        let q = c.expand(v);
        let mut r = self.extra(c, &q, None, v.len());
        for i in 0..v.len() {
            r[i] = b[i] - v[i] - r[i];
        }
        (q, r)
    }
    pub(super) fn directional(&self, c: &Network, q: &[f64], x: &[f64]) -> Vec<f64> {
        let dv = c.expand(x);
        let mut df = self.extra(c, q, Some(&dv), x.len());
        for (u, &y) in df.iter_mut().zip(x) {
            *u += y;
        }
        df
    }
    fn newton(&self, c: &Network, b: &[f64], mut v: Vec<f64>) -> Option<Cache> {
        let bnorm = norm(b);
        if !bnorm.is_finite() {
            return None;
        }
        let threshold = 3e-10 * bnorm + 1e-19;
        let (mut q, mut r) = self.residual(c, b, &v);
        for k in 0..26 {
            let mag = norm(&r);
            if mag.is_finite() && mag <= threshold {
                self.count(|m| m.largest_ratio = m.largest_ratio.max(mag / threshold));
                return Some(Cache {
                    forcing: b.to_vec(),
                    volumes: q,
                    steps: k,
                    error: mag,
                    scaled: v,
                });
            }
            if !mag.is_finite() || mag > 256. * bnorm {
                return None;
            }
            let eps = (0.15 * mag / bnorm).clamp(2e-6, 0.12);
            let correction = gmres(
                |x| {
                    self.count(|m| m.products += 1);
                    self.directional(c, &q, x)
                },
                &r,
                eps,
            )?;
            let mut s = 1.;
            loop {
                let trial = v
                    .iter()
                    .zip(&correction)
                    .map(|(x, y)| x + s * y)
                    .collect::<Vec<_>>();
                let (qt, rt) = self.residual(c, b, &trial);
                if norm(&rt) < mag * (1. - 1e-4 * s) {
                    v = trial;
                    q = qt;
                    r = rt;
                    break;
                }
                s *= 0.5;
                if s < 0.0002 {
                    return None;
                }
            }
        }
        None
    }
    pub(super) fn solve(&self, c: &Network, b: &[f64]) -> Vec<f64> {
        self.count(|m| m.calls += 1);
        let prediction = self.proposed.take();
        if let Some(prev) = self.last.borrow().as_ref()
            && prev.forcing == b
        {
            self.count(|m| m.exact_cache += 1);
            return prev.volumes.clone();
        }
        if let Some(v) = prediction.filter(|x| x.len() == b.len()) {
            self.count(|m| m.predictions += 1);
            if let Some(cache) = self.newton(c, b, v) {
                if cache.steps == 0 {
                    self.count(|m| m.immediate += 1);
                }
                let q = cache.volumes.clone();
                self.last.replace(Some(cache));
                return q;
            }
            self.count(|m| m.retries += 1);
        }
        let prev = self
            .last
            .borrow()
            .as_ref()
            .filter(|s| {
                s.scaled.len() == b.len()
                    && s.forcing
                        .iter()
                        .zip(b)
                        .map(|(a, b)| (a - b).powi(2))
                        .sum::<f64>()
                        < 0.25 * dot(b, b)
            })
            .map(|s| s.scaled.clone());
        let next = prev
            .and_then(|v| self.newton(c, b, v))
            .or_else(|| self.newton(c, b, b.to_vec()));
        if let Some(cache) = next {
            let q = cache.volumes.clone();
            self.last.replace(Some(cache));
            return q;
        }
        // No implicit switch to a linear model. A failed algebraic solve
        // rejects the entire thermal/moisture trial.
        self.count(|m| m.failures += 1);
        self.last.replace(None);
        vec![f64::NAN; c.faces.len()]
    }
    pub(super) fn data(&self) -> (usize, f64) {
        self.last
            .borrow()
            .as_ref()
            .map_or((0, f64::INFINITY), |s| (s.steps, s.error))
    }
}
fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(u, v)| u * v).sum()
}
fn norm(a: &[f64]) -> f64 {
    dot(a, a).sqrt()
}
use crate::linear::gmres;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nonsymmetric_gmres() {
        let mut f = |v: &[f64]| {
            vec![
                2. * v[0] - v[1],
                v[0] + 4. * v[2],
                -3. * v[0] + v[1] + 2. * v[2],
            ]
        };
        let x = [1.5, -3., 0.4];
        let r = f(&x);
        let z = gmres(&mut f, &r, 1e-10).unwrap();
        assert!(x.iter().zip(z).all(|(a, b)| (a - b).abs() < 1e-12));
    }
}
