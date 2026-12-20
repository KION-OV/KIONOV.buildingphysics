//! Exact MAC projection on a single rectangular, uniform, closed air grid.
//!
//! A sine transform normal to a velocity plane and cosine transforms on
//! the other axes diagonalise free-slip diffusion. In each mode we remove
//! the component along the discrete gradient. This is a preconditioner:
//! the missing tangential no-slip wall stresses are included explicitly in
//! the projected residual and Jacobian, not dropped from the equation.
//! The irregular-grid cycle solver is retained for steps and obstacles.
use super::*;
use std::f64::consts::PI;

struct Transform {
    n: usize,
    // type I at integer internal faces, type II at cell centres
    cos: Vec<f64>,
    cos_t: Vec<f64>,
    sin: Vec<f64>,
}
impl Transform {
    fn new(n: usize) -> Self {
        let mut cos = vec![0.; n * n];
        let mut cos_t = cos.clone();
        let mut sin = cos.clone();
        for k in 0..n {
            for j in 0..n {
                let v = ((if k == 0 { 1. } else { 2. }) / n as f64).sqrt()
                    * (PI * k as f64 * (j as f64 + 0.5) / n as f64).cos();
                cos[k * n + j] = v;
                cos_t[j * n + k] = v;
                sin[k * n + j] = (2. / n as f64).sqrt() * (PI * (k * j) as f64 / n as f64).sin();
            }
        }
        Self { n, cos, cos_t, sin }
    }
    // Move the transformed dimension to the slow end of the buffer.
    // After 2/3 applications the original (x,y,z) order is restored.
    fn apply(&self, src: &[f64], dest: &mut [f64], normal: bool, back: bool) {
        if self.n == 1 {
            if normal {
                dest.fill(0.)
            } else {
                dest.copy_from_slice(src)
            }
            return;
        }
        let m = if normal {
            &self.sin
        } else if back {
            &self.cos_t
        } else {
            &self.cos
        };
        let n = self.n;
        let len = src.len() / n;
        for (coeff, out) in m.chunks_exact(n).zip(dest.chunks_exact_mut(len)) {
            for (p, r) in out.iter_mut().zip(src.chunks_exact(n)) {
                // Independent partial sums avoid one long scalar dependency.
                let mut blocks = [0.; 4];
                let mut k = 0;
                for (u, v) in coeff.chunks_exact(4).zip(r.chunks_exact(4)) {
                    for j in 0..4 {
                        blocks[j] += u[j] * v[j];
                    }
                    k += 4;
                }
                let mut dot = blocks[0] + blocks[1] + blocks[2] + blocks[3];
                for j in k..n {
                    dot += coeff[j] * r[j];
                }
                *p = dot;
            }
        }
    }
}
struct Metric {
    normal: [f64; 3],
    scale: f64,
}
pub(super) struct BoxGrid {
    shape: [usize; 3],
    dim: usize,
    id: Vec<usize>,
    stride: [usize; 3],
    tx: [Transform; 3],
    map: Vec<(usize, f64)>,
    metric: Vec<Metric>,
    pub(super) shear: Vec<f64>,
    pub(super) inertial: bool,
    pub(super) modes: usize,
}
impl BoxGrid {
    pub(super) fn detect(
        ids: &[usize],
        leaves: &[Leaf],
        dim: usize,
        nfaces: usize,
        inertial: bool,
    ) -> Option<Self> {
        let a = &leaves[ids[0]];
        let mut origin = a.lo;
        let width: [f64; 3] = std::array::from_fn(|i| a.width(i));
        for &i in ids {
            for j in 0..3 {
                origin[j] = origin[j].min(leaves[i].lo[j]);
                if (leaves[i].width(j) / width[j] - 1.).abs() > 1e-10 {
                    return None;
                }
            }
        }
        let mut shape = [1usize; 3];
        let mut pos = Vec::new();
        for &i in ids {
            let mut k = [0usize; 3];
            for j in 0..3 {
                let u = (leaves[i].lo[j] - origin[j]) / width[j];
                if (u - u.round()).abs() > 1e-8 || u > 95. {
                    return None;
                }
                k[j] = u.round() as usize;
                shape[j] = shape[j].max(k[j] + 1);
            }
            pos.push(k);
        }
        let vol = shape.iter().product::<usize>();
        if vol != ids.len()
            || shape.iter().take(dim).filter(|x| **x > 1).count() < 2
            || (dim == 2 && shape[2] > 1)
            || vol > 160000
        {
            return None;
        }
        let expect = shape.iter().take(dim).map(|d| vol - vol / d).sum::<usize>();
        if nfaces != expect {
            return None;
        }
        let stride = [1, shape[0], shape[0] * shape[1]];
        let mut id = vec![NONE; leaves.len()];
        let mut used = vec![false; vol];
        for (&i, k) in ids.iter().zip(&pos) {
            let j = k[0] + stride[1] * k[1] + stride[2] * k[2];
            if used[j] {
                return None;
            }
            used[j] = true;
            id[i] = j;
        }
        let v = width.iter().product::<f64>();
        let mut metric = Vec::with_capacity(vol);
        for i in 0..vol {
            let mut normal = [0.; 3];
            let mut lambda = 0.;
            for j in 0..dim {
                let k = i / stride[j] % shape[j];
                normal[j] = 2. * (0.5 * PI * k as f64 / shape[j] as f64).sin() / width[j];
                lambda += normal[j] * normal[j];
            }
            let scale = if lambda > 0. {
                for a in &mut normal {
                    *a /= lambda.sqrt();
                }
                (MU * v * lambda).sqrt().recip()
            } else {
                0.
            };
            metric.push(Metric { normal, scale });
        }
        Some(Self {
            shape,
            dim,
            id,
            stride,
            tx: shape.map(Transform::new),
            map: Vec::new(),
            metric,
            shear: Vec::new(),
            inertial,
            modes: nfaces + 1 - vol,
        })
    }
    pub(super) fn index(&mut self, faces: &[Face], leaves: &[Leaf]) -> Result<()> {
        for f in faces {
            let i = self.id[f.b];
            ensure!(
                i == self.id[f.a] + self.stride[f.axis],
                "Unstimmiges Luftvolumen"
            );
            self.map.push((self.metric.len() * f.axis + i, f.area));
            let mut drag = 0.;
            for j in 0..self.dim {
                if f.axis == j {
                    continue;
                }
                let pos = i / self.stride[j] % self.shape[j];
                let sides = usize::from(pos == 0) + usize::from(pos + 1 == self.shape[j]);
                let d = leaves[f.a].width(j);
                // Pressure per volume flow at this tangential face.
                drag += sides as f64 * 2. * MU * (f.da + f.db) / (d * d * f.area);
            }
            self.shear.push(drag);
        }
        Ok(())
    }
    fn transform(&self, x: &mut [f64], inverse: bool) {
        let n = self.metric.len();
        let mut temp = vec![0.; n];
        for (d, v) in x.chunks_exact_mut(n).enumerate() {
            self.tx[0].apply(v, &mut temp, d == 0, inverse);
            self.tx[1].apply(&temp, v, d == 1, inverse);
            if self.dim == 3 {
                self.tx[2].apply(v, &mut temp, d == 2, inverse);
                v.copy_from_slice(&temp);
            }
        }
    }
    fn project(&self, x: &mut [f64]) {
        let n = self.metric.len();
        for (i, p) in self.metric.iter().enumerate() {
            let mut a = 0.;
            for j in 0..self.dim {
                if p.normal[j] == 0. {
                    x[i + j * n] = 0.;
                }
                a += x[i + j * n] * p.normal[j];
            }
            for j in 0..self.dim {
                x[i + j * n] = p.scale * (x[i + j * n] - a * p.normal[j]);
            }
        }
    }
    // Includes constrained components projected to zero by expand/force.
    pub(super) fn dimension(&self) -> usize {
        self.dim * self.metric.len()
    }
    // Z^T times the face pressure difference vector [Pa].
    pub(super) fn force(&self, g: &[f64]) -> Vec<f64> {
        let mut x = vec![0.; self.metric.len() * self.dim];
        for (&(i, area), &v) in self.map.iter().zip(g) {
            x[i] = area * v;
        }
        self.transform(&mut x, false);
        self.project(&mut x);
        x
    }
    // Z times a normalised velocity vector, result in m³/s.
    pub(super) fn expand(&self, v: &[f64]) -> Vec<f64> {
        let mut x = v.to_vec();
        self.project(&mut x);
        self.transform(&mut x, true);
        self.map.iter().map(|&(i, a)| x[i] * a).collect()
    }
}
