//! P1 triangles on a structured grid. A rectangular cell has zero
//! stiffness across its diagonal. Skew cells also use the fourth band
//! between the lower-left and upper-right nodes.
use super::*;
use std::borrow::Cow;

#[cfg(test)]
#[path = "skew_tests.rs"]
mod skew_tests;

const LINEAR: &str = "FEM · Gleichungssystem nicht konvergiert / Sistema non convergente";

pub(super) struct System {
    width: usize,
    diagonal: Vec<f64>,
    west: Vec<f64>,
    south: Vec<f64>,
    southwest: Vec<f64>,
    rhs: Vec<f64>,
    fixed: Vec<Option<(f64, usize)>>,
}

#[test]
fn exact_triangle_energy_with_unequal_materials() {
    let mut k = System::new(2, 2);
    k.triangles(0, 0.7, 0.4, 0.071, 1.52);
    let temp = [0.1, 1.4, 0.35, 0.55];
    let mut flux = [0.; 4];
    k.product(&temp, &mut flux);
    let grad = |u: f64, v: f64| (u / 0.7).powi(2) + (v / 0.4).powi(2);
    let exact = 0.5
        * 0.7
        * 0.4
        * (0.071 * grad(0.55 - 0.35, 0.35 - 0.1) + 1.52 * grad(1.4 - 0.1, 0.55 - 1.4));
    assert!((dot(&temp, &flux) - exact).abs() < 1e-12);
    assert!(flux.iter().sum::<f64>().abs() < 1e-14);
}

#[inline]
fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

struct Factors<'a> {
    inv: Vec<f64>,
    west: Cow<'a, [f64]>,
    south: Cow<'a, [f64]>,
}

impl System {
    pub fn new(width: usize, height: usize) -> Self {
        let n = width * height;
        Self {
            width,
            diagonal: vec![0.; n],
            west: vec![0.; n],
            south: vec![0.; n],
            southwest: Vec::new(),
            rhs: vec![0.; n],
            fixed: vec![None; n],
        }
    }
    pub fn triangles(&mut self, a: usize, dx: f64, dy: f64, upper: f64, lower: f64) {
        let b = a + 1;
        let c = a + self.width;
        let d = c + 1;
        // a-b-d is below the positive diagonal, a-c-d above it.
        let ux = upper * dy / (2. * dx);
        let uy = upper * dx / (2. * dy);
        let lx = lower * dy / (2. * dx);
        let ly = lower * dx / (2. * dy);
        self.diagonal[a] += lx + uy;
        self.diagonal[b] += lx + ly;
        self.diagonal[c] += ux + uy;
        self.diagonal[d] += ux + ly;
        self.west[b] -= lx;
        self.west[d] -= ux;
        self.south[c] -= uy;
        self.south[d] -= ly;
    }
    /// Local stiffness of a-b-d and a-d-c in physical coordinates. For
    /// nodes i,j the off-diagonal entry is −λ/2 times the cotangent at
    /// the opposite vertex. Signs must be retained for obtuse triangles.
    pub fn mapped(&mut self, a: usize, p: [Point; 4], upper: f64, lower: f64) -> Result<()> {
        fn weights(a: Point, b: Point, c: Point, lambda: f64) -> Result<[f64; 3]> {
            let [u, v] = [b[0] - a[0], b[1] - a[1]];
            let [x, y] = [c[0] - a[0], c[1] - a[1]];
            let twice = u * y - v * x;
            ensure!(
                twice.is_finite() && twice > 0. && lambda.is_finite() && lambda > 0.,
                "FEM · Dreieck prüfen / Verificare il triangolo"
            );
            let k = 0.5 * lambda / twice;
            let w = [
                k * (u * x + v * y),
                k * ((x - u) * -u + (y - v) * -v),
                k * ((u - x) * -x + (v - y) * -y),
            ];
            ensure!(w.iter().all(|v| v.is_finite()), "{LINEAR}");
            Ok(w)
        }
        let [bd, ad1, ab] = weights(p[0], p[1], p[3], lower)?;
        let [cd, ac, ad2] = weights(p[0], p[3], p[2], upper)?;
        let ad = ad1 + ad2;
        if self.southwest.is_empty() {
            self.southwest.resize(self.diagonal.len(), 0.);
        }
        let b = a + 1;
        let c = a + self.width;
        let d = c + 1;
        self.diagonal[a] += ab + ac + ad;
        self.diagonal[b] += ab + bd;
        self.diagonal[c] += ac + cd;
        self.diagonal[d] += ad + bd + cd;
        self.west[b] -= ab;
        self.west[d] -= cd;
        self.south[c] -= ac;
        self.south[d] -= bd;
        self.southwest[d] -= ad;
        Ok(())
    }
    pub fn film(&mut self, a: usize, b: usize, g: f64, t: f64) {
        // Exact integrals of the trace functions on the boundary edge.
        for i in [a, b] {
            self.diagonal[i] += g / 3.;
            self.rhs[i] += t * g / 2.;
        }
        if b == a + 1 {
            self.west[b] += g / 6.;
        } else {
            self.south[b] += g / 6.;
        }
    }
    pub fn fix(&mut self, i: usize, t: f64) {
        let e = self.fixed[i].get_or_insert((0., 0));
        e.0 += t;
        e.1 += 1;
    }
    fn constrain(&mut self) -> usize {
        let mut active = 0;
        for i in 0..self.rhs.len() {
            if self.diagonal[i] == 0. {
                self.diagonal[i] = 1.;
                continue;
            }
            active += 1;
            if let Some((sum, k)) = self.fixed[i] {
                let v = sum / k as f64;
                for (offset, band) in [
                    (1, &mut self.west),
                    (self.width, &mut self.south),
                    (self.width + 1, &mut self.southwest),
                ] {
                    if band.is_empty() {
                        continue;
                    }
                    if i >= offset {
                        self.rhs[i - offset] -= band[i] * v;
                        band[i] = 0.;
                    }
                    if i + offset < band.len() {
                        self.rhs[i + offset] -= band[i + offset] * v;
                        band[i + offset] = 0.;
                    }
                }
                self.diagonal[i] = 1.;
                self.rhs[i] = v;
            }
        }
        active
    }
    fn product(&self, x: &[f64], out: &mut [f64]) {
        let n = x.len();
        for ((target, a), v) in out.iter_mut().zip(&self.diagonal).zip(x) {
            *target = a * v;
        }
        for (off, band) in [
            (1, &self.west),
            (self.width, &self.south),
            (self.width + 1, &self.southwest),
        ] {
            if band.is_empty() {
                continue;
            }
            let other = &x[off..];
            let diag = &band[off..];
            for i in 0..n - off {
                out[i] += diag[i] * other[i];
                out[i + off] += diag[i] * x[i];
            }
        }
    }

    /// Incomplete LDLᵀ on the original sparsity pattern. For a skew grid
    /// each pair of adjacent predecessors shares the south-west node.
    /// A positive shift, if required, is applied to the preconditioner
    /// only. The residual is always evaluated on the unmodified system.
    fn preconditioner(&self) -> Result<Factors<'_>> {
        if self.southwest.is_empty() {
            let mut inv = Vec::with_capacity(self.rhs.len());
            for (i, &d) in self.diagonal.iter().enumerate() {
                let mut value = d;
                if i >= 1 {
                    value -= self.west[i] * self.west[i] * inv[i - 1];
                }
                if i >= self.width {
                    value -= self.south[i] * self.south[i] * inv[i - self.width];
                }
                ensure!(value.is_finite() && value > 0., "{LINEAR}");
                inv.push(1. / value);
            }
            return Ok(Factors {
                inv,
                west: Cow::Borrowed(&self.west),
                south: Cow::Borrowed(&self.south),
            });
        }
        let w = self.width;
        for shift in [0., 0.001, 0.01, 0.1, 1.] {
            let mut west = self.west.clone();
            let mut south = self.south.clone();
            let mut inv = Vec::with_capacity(self.rhs.len());
            for (i, &diag) in self.diagonal.iter().enumerate() {
                let mut d = (1. + shift) * diag;
                if i > w {
                    let sw = self.southwest[i];
                    let mult = sw * inv[i - w - 1];
                    west[i] -= mult * south[i - 1];
                    south[i] -= mult * west[i - w];
                    d -= mult * sw;
                }
                if i > 0 {
                    d -= west[i] * west[i] * inv[i - 1];
                }
                if i >= w {
                    d -= south[i] * south[i] * inv[i - w];
                }
                if !d.is_finite() || d <= 1e-14 * diag {
                    break;
                }
                inv.push(1. / d);
            }
            if inv.len() == self.rhs.len() {
                return Ok(Factors {
                    inv,
                    west: Cow::Owned(west),
                    south: Cow::Owned(south),
                });
            }
        }
        bail!("{LINEAR}")
    }
    fn apply(&self, f: &Factors<'_>, source: &[f64], out: &mut [f64]) {
        let n = source.len();
        let stride = self.width;
        let skew = !self.southwest.is_empty();
        for i in 0..n {
            let mut x = source[i];
            if i > 0 {
                x -= f.west[i] * out[i - 1];
            }
            if i >= stride {
                x -= f.south[i] * out[i - stride];
            }
            if skew && i > stride {
                x -= self.southwest[i] * out[i - stride - 1];
            }
            out[i] = x * f.inv[i];
        }
        for i in (0..n).rev() {
            let mut y = 0.;
            if i + 1 < n {
                y += f.west[i + 1] * out[i + 1];
            }
            if i + stride < n {
                y += f.south[i + stride] * out[i + stride];
            }
            if skew && i + stride + 1 < n {
                y += self.southwest[i + stride + 1] * out[i + stride + 1];
            }
            out[i] -= y * f.inv[i];
        }
    }
    pub fn solve(mut self, stop: &Cancel) -> Result<(Vec<f64>, usize, usize, f64)> {
        stop.check()?;
        let nodes = self.constrain();
        self.fixed = Vec::new();
        let n = self.rhs.len();
        let factors = self.preconditioner()?;
        let mut x = vec![0.; n];
        let mut r = self.rhs.clone();
        let mut work = vec![0.; n];
        let mut p = vec![0.; n];
        let norm = dot(&r, &r).sqrt();
        ensure!(norm.is_finite() && norm > 0., "{LINEAR}");
        self.apply(&factors, &r, &mut p);
        let mut rz = dot(&r, &p);
        let limit = (25. * (nodes as f64).sqrt()).ceil().clamp(128., 6000.) as usize;
        for k in 1..=limit {
            if k % 8 == 1 {
                stop.check()?;
            }
            self.product(&p, &mut work);
            let alpha = rz / dot(&p, &work);
            ensure!(alpha.is_finite() && alpha > 0., "{LINEAR}");
            let mut rr = 0.;
            for i in 0..n {
                x[i] += alpha * p[i];
                r[i] -= alpha * work[i];
                rr += r[i] * r[i];
            }
            if rr.sqrt() <= norm * 1e-11 || k == limit {
                self.product(&x, &mut work);
                let residual = work
                    .iter()
                    .zip(&self.rhs)
                    .map(|(y, b)| (y - b) * (y - b))
                    .sum::<f64>()
                    .sqrt()
                    / norm;
                ensure!(residual <= 1e-8, "{LINEAR} · {residual:.2e}");
                return Ok((x, nodes, k, residual));
            }
            self.apply(&factors, &r, &mut work);
            let next = dot(&r, &work);
            let beta = next / rz;
            for i in 0..n {
                p[i] = work[i] + beta * p[i];
            }
            rz = next;
        }
        bail!("{LINEAR}")
    }
}
