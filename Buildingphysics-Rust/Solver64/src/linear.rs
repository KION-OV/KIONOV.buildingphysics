//! Conservative Jacobian in a fixed sparse pattern. Store scalar rows in one
//! allocation, then pack the two unknowns in a cell for repeated ILU(0) solves.
//! The block algorithm uses exactly the scalar pivot order (water, enthalpy)
//! and the same zero-fill pattern. The scalar path remains an independent test.
#[path = "column_ilu.rs"]
mod column_ilu;
#[path = "krylov.rs"]
mod krylov;
pub(crate) use krylov::{KrylovWork, gmres};
use std::ops::{Index, IndexMut};
use std::sync::Arc;
pub struct Matrix {
    pub cols: Vec<Vec<usize>>,
    diag: Vec<usize>,
    ptr: Arc<[usize]>,
    pattern: Option<BlockGraph>,
    correction: Option<column_ilu::Compensation>,
}
#[derive(Clone)]
pub struct Rows {
    ptr: Arc<[usize]>,
    values: Vec<f64>,
}
impl Index<usize> for Rows {
    type Output = [f64];
    #[inline]
    fn index(&self, i: usize) -> &[f64] {
        &self.values[self.ptr[i]..self.ptr[i + 1]]
    }
}
impl IndexMut<usize> for Rows {
    #[inline]
    fn index_mut(&mut self, i: usize) -> &mut [f64] {
        &mut self.values[self.ptr[i]..self.ptr[i + 1]]
    }
}
struct BlockGraph {
    row: Vec<usize>,
    diag: Vec<usize>,
    col: Vec<usize>,
}
type Block = [f64; 4];
pub struct Factor {
    a: Vec<Block>,
    lu: Vec<Block>,
}
impl BlockGraph {
    fn new(rows: &[Vec<usize>]) -> Option<Self> {
        if rows.len() % 2 != 0 {
            return None;
        }
        let mut row = vec![0];
        let mut diag = Vec::with_capacity(rows.len() / 2);
        let mut col = Vec::with_capacity(rows.iter().map(|r| r.len()).sum::<usize>() / 4);
        for (i, pair) in rows.chunks_exact(2).enumerate() {
            let r = &pair[0];
            if *r != pair[1] || r.len() % 2 != 0 {
                return None;
            }
            diag.push(col.len() + r.binary_search(&(i * 2)).ok()? / 2);
            for c in r.chunks_exact(2) {
                if c[0] % 2 != 0 || c[1] != c[0] + 1 {
                    return None;
                }
                col.push(c[0] / 2);
            }
            row.push(col.len());
        }
        Some(Self { row, diag, col })
    }
    fn pack(&self, a: &Rows) -> Vec<Block> {
        let mut blocks = Vec::with_capacity(self.col.len());
        for i in 0..self.diag.len() {
            let p = a[2 * i].chunks_exact(2);
            let q = a[2 * i + 1].chunks_exact(2);
            blocks.extend(p.zip(q).map(|(r, s)| [r[0], r[1], s[0], s[1]]));
        }
        blocks
    }
    fn ilu(&self, a: &[Block]) -> Option<Vec<Block>> {
        let mut lu = a.to_vec();
        for (i, &d) in self.diag.iter().enumerate() {
            let end = self.row[i + 1];
            for jslot in self.row[i]..d {
                let j = self.col[jslot];
                let dj = self.diag[j];
                let [a, b, _, c] = lu[dj];
                let [x, y, z, t] = lu[jslot];
                let l00 = x / a;
                let l10 = z / a;
                let l01 = (y - l00 * b) / c;
                let l11 = (t - l10 * b) / c;
                lu[jslot] = [l00, l01, l10, l11];
                let mut k = jslot + 1;
                for u in dj + 1..self.row[j + 1] {
                    let col = self.col[u];
                    while k < end && self.col[k] < col {
                        k += 1;
                    }
                    if k == end {
                        break;
                    }
                    if self.col[k] != col {
                        continue;
                    }
                    let [p, q, r, s] = lu[u];
                    let h = &mut lu[k];
                    h[0] -= l00 * p;
                    h[1] -= l00 * q;
                    h[2] -= l10 * p;
                    h[3] -= l10 * q;
                    h[0] -= l01 * r;
                    h[1] -= l01 * s;
                    h[2] -= l11 * r;
                    h[3] -= l11 * s;
                }
            }
            let [a, b, c, d2] = lu[d];
            if !a.is_finite() || a.abs() < 1e-14 {
                return None;
            }
            let l = c / a;
            let u = d2 - l * b;
            if !u.is_finite() || u.abs() < 1e-14 {
                return None;
            }
            lu[d] = [a, b, l, u];
            for h in &mut lu[d + 1..end] {
                h[2] -= l * h[0];
                h[3] -= l * h[1];
            }
        }
        Some(lu)
    }
    fn product(&self, a: &[Block], input: &[f64], out: &mut [f64]) {
        for (i, pair) in out.chunks_exact_mut(2).enumerate() {
            let (mut x, mut y) = (0., 0.);
            let r = self.row[i]..self.row[i + 1];
            for (&j, &[a, b, c, d]) in self.col[r.clone()].iter().zip(&a[r]) {
                let (u, v) = (input[2 * j], input[2 * j + 1]);
                x += a * u;
                x += b * v;
                y += c * u;
                y += d * v;
            }
            pair[0] = x;
            pair[1] = y;
        }
    }
    fn forward_backward(&self, lu: &[Block], b: &[f64], x: &mut [f64]) {
        for (i, &d) in self.diag.iter().enumerate() {
            let (mut u, mut v) = (b[2 * i], b[2 * i + 1]);
            let lower = self.row[i]..d;
            for (&j, &[a, b, c, d]) in self.col[lower.clone()].iter().zip(&lu[lower]) {
                let (s, t) = (x[2 * j], x[2 * j + 1]);
                u -= a * s;
                u -= b * t;
                v -= c * s;
                v -= d * t;
            }
            x[2 * i] = u;
            x[2 * i + 1] = v - lu[d][2] * u;
        }
        for (i, &d) in self.diag.iter().enumerate().rev() {
            let mut v = x[2 * i + 1];
            let upper = d + 1..self.row[i + 1];
            let pairs = self.col[upper.clone()].iter().zip(&lu[upper]);
            for (&j, &[_, _, c, d]) in pairs.clone() {
                v -= c * x[2 * j];
                v -= d * x[2 * j + 1];
            }
            v /= lu[d][3];
            let mut u = x[2 * i] - lu[d][1] * v;
            for (&j, &[a, b, _, _]) in pairs {
                u -= a * x[2 * j];
                u -= b * x[2 * j + 1];
            }
            x[2 * i + 1] = v;
            x[2 * i] = u / lu[d][0];
        }
    }
}
impl Matrix {
    pub fn new(mut cols: Vec<Vec<usize>>) -> Self {
        let mut diag = Vec::with_capacity(cols.len());
        let mut ptr = vec![0usize];
        for (i, col) in cols.iter_mut().enumerate() {
            col.sort_unstable();
            col.dedup();
            diag.push(col.binary_search(&i).unwrap());
            ptr.push(ptr[i] + col.len());
        }
        let pattern = BlockGraph::new(&cols);
        Self {
            cols,
            diag,
            ptr: ptr.into(),
            pattern,
            correction: None,
        }
    }
    pub fn weighted(mut self, volumes: Vec<f64>, theta: f64) -> Option<Self> {
        if theta != 0. {
            self.correction = Some(column_ilu::Compensation::new(
                self.pattern.as_ref()?,
                volumes,
                theta,
            )?);
        }
        Some(self)
    }
    fn block_factors(&self, g: &BlockGraph, a: &[Block]) -> Option<Vec<Block>> {
        match &self.correction {
            Some(m) => m.factor(g, a),
            None => g.ilu(a),
        }
    }
    pub fn values(&self) -> Rows {
        Rows {
            ptr: self.ptr.clone(),
            values: vec![0.; self.ptr[self.cols.len()]],
        }
    }
    fn ilu(&self, a: &Rows) -> Option<Rows> {
        let mut lu = a.clone();
        for i in 0..self.cols.len() {
            for jslot in 0..self.diag[i] {
                let j = self.cols[i][jslot];
                let factor = lu[i][jslot] / lu[j][self.diag[j]];
                lu[i][jslot] = factor;
                let mut k = jslot + 1;
                let row = &self.cols[i];
                for u in self.diag[j] + 1..self.cols[j].len() {
                    let col = self.cols[j][u];
                    while k < row.len() && row[k] < col {
                        k += 1;
                    }
                    if k == row.len() {
                        break;
                    }
                    if row[k] == col {
                        let value = lu[j][u];
                        lu[i][k] -= factor * value;
                    }
                }
            }
            let pivot = lu[i][self.diag[i]];
            if !pivot.is_finite() || pivot.abs() < 1e-14 {
                return None;
            }
        }
        Some(lu)
    }
    fn product(&self, a: &Rows, x: &[f64], y: &mut [f64]) {
        for (i, r) in self.cols.iter().enumerate() {
            y[i] = r.iter().zip(&a[i]).map(|(j, v)| x[*j] * v).sum();
        }
    }
    fn forward_backward(&self, lu: &Rows, b: &[f64], x: &mut [f64]) {
        x.copy_from_slice(b);
        for i in 0..x.len() {
            for k in 0..self.diag[i] {
                x[i] -= lu[i][k] * x[self.cols[i][k]];
            }
        }
        for i in (0..x.len()).rev() {
            for k in self.diag[i] + 1..lu[i].len() {
                x[i] -= lu[i][k] * x[self.cols[i][k]];
            }
            x[i] /= lu[i][self.diag[i]];
        }
    }
    /// Conjugate gradients for the symmetric positive definite stationary
    /// heat operator. On this symmetric pattern ILU(0) is an incomplete
    /// LDL^T factorization. Advective systems and multipoint faces use
    /// the nonsymmetric solver. Always re-evaluate the *actual* residual.
    pub fn solve_spd(&self, a: &Rows, b: &[f64]) -> Option<Vec<f64>> {
        let lu = self.ilu(a)?;
        let n = b.len();
        if self.diag.iter().enumerate().any(|(i, &d)| lu[i][d] <= 0.) {
            return None;
        }
        let mut x = vec![0.; n];
        let mut p = vec![0.; n];
        let mut z = vec![0.; n];
        let mut ap = vec![0.; n];
        let mut r = b.to_vec();
        let base = norm(b);
        if !base.is_finite() {
            return None;
        }
        if base == 0. {
            return Some(x);
        }
        let tolerance = (base * 1e-10).max(1e-13);
        let mut old = 0.;
        for _ in 0..4000 {
            self.forward_backward(&lu, &r, &mut z);
            let rz = dot(&r, &z);
            if !rz.is_finite() || rz <= 0. {
                return None;
            }
            let beta = if old > 0. { rz / old } else { 0. };
            for i in 0..n {
                p[i] = z[i] + beta * p[i];
            }
            old = rz;
            self.product(a, &p, &mut ap);
            let curv = dot(&p, &ap);
            if curv <= 0. || !curv.is_finite() {
                return None;
            }
            let alpha = rz / curv;
            for i in 0..n {
                x[i] += alpha * p[i];
                r[i] -= alpha * ap[i];
            }
            if norm(&r) <= tolerance {
                self.product(a, &x, &mut ap);
                for i in 0..n {
                    r[i] = b[i] - ap[i];
                }
                // High conductivity contrasts limit attainable precision.
                // Include a bound for one rounded sparse matrix product.
                let mut scale = 0.;
                for (i, c) in self.cols.iter().enumerate() {
                    let bound: f64 = c.iter().zip(&a[i]).map(|(&j, v)| (v * x[j]).abs()).sum();
                    scale += bound * bound;
                }
                if norm(&r) <= tolerance * 2. + 16. * f64::EPSILON * scale.sqrt() {
                    return Some(x);
                }
                old = 0.;
            }
        }
        None
    }

    pub fn solve(&self, a: &Rows, b: &[f64]) -> Option<Vec<f64>> {
        self.audited(a, b, &mut LinearChecks::default())
    }
    pub fn audited(&self, a: &Rows, b: &[f64], work: &mut LinearChecks) -> Option<Vec<f64>> {
        if self.correction.is_some() {
            let g = self.pattern.as_ref()?;
            let packed = g.pack(a);
            let lu = self.block_factors(g, &packed)?;
            return self.reused(&Factor { a: packed, lu }, b, work);
        }
        let lu = self.ilu(a)?;
        audited_bicg(
            b,
            work,
            |x, y| self.product(a, x, y),
            |x, y| self.forward_backward(&lu, x, y),
        )
    }
    // Joint Newton system [D C; -B A]. Only D (storage and stationary
    // faces at fixed volume flows) has the cell graph used by ILU.
    // The projected momentum rows and both couplings are matrix-free.
    pub(crate) fn augmented(
        &self,
        a: &Rows,
        b: &[f64],
        modes: usize,
        audit: &mut KrylovWork,
        tolerance: f64,
        coupling: impl Fn(&[f64], &[f64], &mut [f64], &mut [f64]),
    ) -> Option<Vec<f64>> {
        let n = b.len();
        let g = self.pattern.as_ref()?;
        let packed = g.pack(a);
        let lu = self.block_factors(g, &packed)?;
        let mut rhs = vec![0.; n + modes];
        g.forward_backward(&lu, b, &mut rhs[..n]);
        // Left preconditioning keeps each component of the two residuals
        // close to the units of its own unknown. This does not change the
        // subsequent unpreconditioned nonlinear acceptance test.
        let mut work = vec![0.; n];
        let x = krylov::with_tolerance(&rhs, audit, tolerance, |x, y| {
            let (dy, dz) = x.split_at(n);
            let (hy, hz) = y.split_at_mut(n);
            g.product(&packed, dy, &mut work);
            coupling(dy, dz, &mut work, hz);
            g.forward_backward(&lu, &work, hy);
        })?;
        // The optional predictor needs the displacement of the flow modes, too.
        Some(x)
    }
    pub fn factor(&self, a: Rows) -> Option<Factor> {
        let graph = self.pattern.as_ref()?;
        let packed = graph.pack(&a);
        let lu = self.block_factors(graph, &packed)?;
        Some(Factor { a: packed, lu })
    }
    pub fn reused(&self, f: &Factor, b: &[f64], work: &mut LinearChecks) -> Option<Vec<f64>> {
        let graph = self.pattern.as_ref()?;
        audited_bicg(
            b,
            work,
            |x, y| graph.product(&f.a, x, y),
            |x, y| graph.forward_backward(&f.lu, x, y),
        )
    }
}
/// Per-domain accounting for all transportation linear systems (including
/// attempts later rejected by the nonlinear or time-step controller).
#[derive(Default, Copy, Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct LinearChecks {
    pub products: u64,
    pub checks: u64,
    pub accepted: u64,
    pub drift: u64,
    pub restarts: u64,
    pub gmres: u64,
    pub worst_ratio: f64,
}

fn audited_bicg(
    b: &[f64],
    work: &mut LinearChecks,
    multiply: impl Fn(&[f64], &mut [f64]),
    precondition: impl Fn(&[f64], &mut [f64]),
) -> Option<Vec<f64>> {
    let initial = norm(b);
    if !initial.is_finite() {
        return None;
    }
    let tol = (initial * 1e-8).max(5e-12);
    let mut x = vec![0.; b.len()];
    let mut residual = b.to_vec();
    let mut previous = initial;
    if initial <= tol {
        work.accepted += 1;
        work.worst_ratio = work.worst_ratio.max(initial / tol);
        return Some(x);
    }
    for cycle in 0..3 {
        if cycle != 0 {
            work.restarts += 1;
        }
        let mut products = 0;
        let mut delta = bicg(
            &residual,
            |v, y| {
                multiply(v, y);
                products += 1;
            },
            &precondition,
            if cycle == 0 { tol } else { 0.25 * tol },
        );
        work.products += products;
        if delta.is_none() && products < 100 {
            // A nonsingular system can have <r, A M^-1 r> = 0. Use a
            // different Krylov space, still checking b-Ax at the same
            // absolute tolerance. Right preconditioning retains the units
            // and weighting of the original residual.
            work.gmres += 1;
            let mut tmp = vec![0.; b.len()];
            let mut audit = KrylovWork::default();
            let z = krylov::verified(&residual, &mut audit, |v, y| {
                precondition(v, &mut tmp);
                multiply(&tmp, y);
            });
            work.products += audit.products;
            if let Some(q) = z {
                precondition(&q, &mut tmp);
                delta = Some(tmp);
            }
        }
        let delta = delta?;
        for (u, v) in x.iter_mut().zip(delta) {
            *u += v;
        }
        multiply(&x, &mut residual);
        work.checks += 1;
        work.products += 1;
        for (r, w) in residual.iter_mut().zip(b) {
            *r = w - *r;
        }
        let actual = norm(&residual);
        if actual <= tol {
            work.accepted += 1;
            work.worst_ratio = work.worst_ratio.max(actual / tol);
            return Some(x);
        }
        work.drift += 1;
        if !actual.is_finite() || actual >= previous {
            return None;
        }
        previous = actual;
    }
    None
}

#[test]
fn right_preconditioned_recovery_needs_true_residual() {
    let mut s = LinearChecks::default();
    let x = audited_bicg(
        &[1., 0.],
        &mut s,
        |v, y| {
            y[0] = -v[1];
            y[1] = v[0];
        },
        |v, y| {
            y[0] = 2. * v[0];
            y[1] = v[1];
        },
    )
    .unwrap();
    assert!(x[0].abs() < 1e-14 && (x[1] + 1.).abs() < 1e-14);
    assert_eq!((s.gmres, s.checks, s.accepted), (1, 1, 1));
    let before = s.accepted;
    assert!(
        audited_bicg(
            &[1., 3.],
            &mut s,
            |_, y| y.fill(0.),
            |x, y| y.copy_from_slice(x)
        )
        .is_none()
    );
    assert!(audited_bicg(&[f64::NAN], &mut s, |_, _| panic!(), |_, _| panic!()).is_none());
    assert_eq!(before, s.accepted);
}

#[test]
fn false_recursive_convergence_is_not_accepted() {
    // Fault injection: a corrupted matrix application after the first
    // recurrence cannot be mistaken for an accurate correction.
    use std::cell::Cell;
    let count = Cell::new(0);
    let mut s = LinearChecks::default();
    let x = audited_bicg(
        &[3., -4.],
        &mut s,
        |v, y| {
            count.set(count.get() + 1);
            y.copy_from_slice(v);
            if count.get() == 2 {
                y[0] = f64::NAN;
            }
        },
        |v, y| y.copy_from_slice(v),
    );
    assert!(x.is_none());
    assert_eq!((s.checks, s.drift, s.accepted), (1, 1, 0));
    // A one-time perturbation in the first product is repaired by solving
    // the true residual from the second one with a fresh shadow vector.
    count.set(0);
    let x = audited_bicg(
        &[2., 4.],
        &mut s,
        |v, y| {
            count.set(count.get() + 1);
            y.copy_from_slice(v);
            if count.get() == 1 {
                y.iter_mut().for_each(|q| *q *= 2.);
            }
        },
        |v, y| y.copy_from_slice(v),
    )
    .unwrap();
    assert_eq!(x, [2., 4.]);
    assert_eq!((s.restarts, s.checks, s.drift, s.accepted), (1, 3, 2, 1));
}
fn bicg(
    b: &[f64],
    mut mul: impl FnMut(&[f64], &mut [f64]),
    precondition: impl Fn(&[f64], &mut [f64]),
    tolerance: f64,
) -> Option<Vec<f64>> {
    let n = b.len();
    let mut x = vec![0.; n];
    let mut r = b.to_vec();
    let mut p = b.to_vec();
    let mut y = vec![0.; n];
    let mut v = vec![0.; n];
    let mut s = vec![0.; n];
    let mut t = vec![0.; n];
    let mut z = vec![0.; n];
    let mut rho_old = 1.;
    let mut alpha = 1.;
    let mut omega = 1.;
    let initial = norm(b);
    if !initial.is_finite() {
        return None;
    }
    if initial < tolerance {
        return Some(x);
    }
    for i in 0..250 {
        let rho = dot(b, &r);
        if !rho.is_finite() || rho.abs() < 1e-35 {
            return None;
        }
        if i > 0 {
            let beta = (rho / rho_old) * (alpha / omega);
            for k in 0..n {
                p[k] = r[k] + beta * (p[k] - omega * v[k]);
            }
        }
        precondition(&p, &mut y);
        mul(&y, &mut v);
        alpha = rho / dot(b, &v);
        if !alpha.is_finite() {
            return None;
        }
        for k in 0..n {
            s[k] = r[k] - alpha * v[k];
            x[k] += alpha * y[k];
        }
        if norm(&s) < tolerance {
            return Some(x);
        }
        precondition(&s, &mut z);
        mul(&z, &mut t);
        omega = dot(&t, &s) / dot(&t, &t);
        if !omega.is_finite() || omega.abs() < 1e-35 {
            return None;
        }
        for k in 0..n {
            x[k] += omega * z[k];
            r[k] = s[k] - omega * t[k];
        }
        let size = norm(&r);
        if size < tolerance {
            return Some(x);
        }
        if !size.is_finite() {
            return None;
        }
        rho_old = rho;
    }
    None
}
fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
fn norm(x: &[f64]) -> f64 {
    dot(x, x).sqrt()
}

#[test]
fn paired_factor_matches_independent_scalars() {
    for width in [1, 2, 7, 17] {
        let n = width * 5;
        let m = Matrix::new(
            (0usize..2 * n)
                .map(|r| {
                    let i = r / 2;
                    (0..n)
                        .filter(|j| {
                            i == *j
                                || i.abs_diff(*j) == 1
                                || i.abs_diff(*j) == width
                                || (*j == i + 2 && i % 5 == 1)
                        })
                        .flat_map(|j| [2 * j, 2 * j + 1])
                        .collect()
                })
                .collect(),
        );
        let mut a = m.values();
        for (i, col) in m.cols.iter().enumerate() {
            for (p, &j) in col.iter().enumerate() {
                a[i][p] = if j == i {
                    6.
                } else {
                    (13. * i as f64 - 7. * j as f64).sin() * 0.32
                };
            }
        }
        let expected = m.ilu(&a).unwrap();
        let graph = m.pattern.as_ref().unwrap();
        let f = m.factor(a.clone()).unwrap();
        assert_eq!(f.lu, graph.pack(&expected));
        let b = (0..n * 2).map(|i| (i as f64).cos()).collect::<Vec<_>>();
        let mut scalar = b.clone();
        let mut pair = b.clone();
        m.forward_backward(&expected, &b, &mut scalar);
        graph.forward_backward(&f.lu, &b, &mut pair);
        assert_eq!(scalar, pair);
        m.product(&a, &b, &mut scalar);
        graph.product(&f.a, &b, &mut pair);
        assert_eq!(scalar, pair);
        let x = m.reused(&f, &b, &mut LinearChecks::default()).unwrap();
        assert_eq!(m.solve(&a, &b).unwrap(), x);
        m.product(&a, &x, &mut scalar);
        assert!(
            norm(
                &scalar
                    .iter()
                    .zip(&b)
                    .map(|(v, q)| v - q)
                    .collect::<Vec<_>>()
            ) < 1.01e-8 * norm(&b)
        );
    }
}
#[test]
fn reject_singular_paired_matrix() {
    let m = Matrix::new(vec![vec![0, 1]; 2]);
    assert!(m.factor(m.values()).is_none());
    assert!(m.solve(&m.values(), &[1., 2.]).is_none());
}
