//! GMRES for the projected momentum problem and for the augmented
//! transport/momentum Newton step. The latter is not symmetric and
//! may have a zero shadow product even when its inverse exists.
use super::{dot, norm};

fn axpy(y: &mut [f64], x: &[f64], alpha: f64) {
    for (a, b) in y.iter_mut().zip(x) {
        *a += alpha * b;
    }
}
// Fuse the update for vector i with the inner product for i+1.
// Modified Gram-Schmidt must use the updated w, not the original
// Arnoldi column. Independent partial sums remove a long dependency
// chain. Reorthogonalization and final true residual checks are retained.
fn update_and_dot(w: &mut [f64], v: &[f64], a: f64, next: &[f64]) -> f64 {
    let n = w.len();
    assert!(v.len() == n && next.len() == n);
    let mut sums = [0.; 8];
    let mut start = 0;
    while start + 8 <= n {
        for j in 0..8 {
            let k = start + j;
            let x = w[k] - a * v[k];
            w[k] = x;
            sums[j] += x * next[k];
        }
        start += 8;
    }
    let mut total = sums.iter().sum::<f64>();
    for k in start..n {
        w[k] -= a * v[k];
        total += w[k] * next[k];
    }
    total
}

fn orthogonalize(w: &mut [f64], basis: &[Vec<f64>], h: &mut [Vec<f64>], j: usize) {
    let mut v = dot(&basis[0], w);
    for i in 0..j {
        h[i][j] += v;
        v = update_and_dot(w, &basis[i], v, &basis[i + 1]);
    }
    h[j][j] += v;
    axpy(w, &basis[j], -v);
}
pub(crate) fn gmres(
    mut apply: impl FnMut(&[f64]) -> Vec<f64>,
    r: &[f64],
    rel: f64,
) -> Option<Vec<f64>> {
    let n = r.len();
    let m = n.min(38);
    let beta = norm(r);
    if beta == 0. {
        return Some(vec![0.; n]);
    }
    let mut basis = vec![r.iter().map(|x| x / beta).collect::<Vec<_>>()];
    let mut rhs = vec![0.; m + 1];
    rhs[0] = beta;
    let mut h = vec![vec![0.; m]; m + 1];
    let mut rotations = Vec::<(f64, f64)>::new();
    for j in 0..m {
        let mut w = apply(&basis[j]);
        let old = norm(&w);
        for pass in 0..2 {
            if n >= 1024 {
                orthogonalize(&mut w, &basis, &mut h, j);
            } else {
                for i in 0..=j {
                    let v = dot(&basis[i], &w);
                    h[i][j] += v;
                    axpy(&mut w, &basis[i], -v);
                }
            }
            if pass != 0 || norm(&w) > 0.5 * old {
                break;
            }
        }
        let length = norm(&w);
        h[j + 1][j] = length;
        for (i, &(cs, sn)) in rotations.iter().enumerate() {
            let (a, b) = (h[i][j], h[i + 1][j]);
            h[i][j] = cs * a + sn * b;
            h[i + 1][j] = cs * b - sn * a;
        }
        let diag = h[j][j].hypot(length);
        if !diag.is_finite() || diag <= 1e-30 {
            return None;
        }
        let cs = h[j][j] / diag;
        let sn = length / diag;
        rotations.push((cs, sn));
        h[j][j] = diag;
        h[j + 1][j] = 0.;
        rhs[j + 1] = -sn * rhs[j];
        rhs[j] *= cs;
        if rhs[j + 1].abs() <= rel * beta || j + 1 == m || length < 1e-14 * old {
            break;
        }
        for v in &mut w {
            *v /= length;
        }
        basis.push(w);
    }
    let k = rotations.len();
    let mut result = vec![0.; n];
    for i in (0..k).rev() {
        rhs[i] = (rhs[i] - dot(&rhs[i + 1..k], &h[i][i + 1..k])) / h[i][i];
        axpy(&mut result, &basis[i], rhs[i]);
    }
    Some(result)
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct KrylovWork {
    pub products: u64,
    pub cycles: u64,
    pub worst_ratio: f64,
}

/// Recheck b-Ax using a fresh operator application at *every* restart.
/// Arnoldi's rotated last component can underestimate that residual.
/// Keep the nonlinear residual test and the time controller independent.
pub(super) fn verified(
    b: &[f64],
    work: &mut KrylovWork,
    multiply: impl FnMut(&[f64], &mut [f64]),
) -> Option<Vec<f64>> {
    with_tolerance(b, work, 1e-8, multiply)
}
pub(super) fn with_tolerance(
    b: &[f64],
    work: &mut KrylovWork,
    eta: f64,
    mut multiply: impl FnMut(&[f64], &mut [f64]),
) -> Option<Vec<f64>> {
    if !(1e-8..=0.05).contains(&eta) {
        return None;
    }
    let n = b.len();
    let mut x = vec![0.; n];
    let mut r = b.to_vec();
    let mut mag = norm(b);
    if !mag.is_finite() {
        return None;
    }
    let tol = (mag * eta).max(5e-12);
    if mag <= tol {
        return Some(x);
    }
    for _ in 0..5 {
        work.cycles += 1;
        let change = gmres(
            |v| {
                let mut y = vec![0.; n];
                multiply(v, &mut y);
                work.products += 1;
                y
            },
            &r,
            0.75 * tol / mag,
        )?;
        axpy(&mut x, &change, 1.);
        multiply(&x, &mut r);
        work.products += 1;
        for (z, q) in r.iter_mut().zip(b) {
            *z = q - *z;
        }
        let next = norm(&r);
        if next <= tol {
            work.worst_ratio = work.worst_ratio.max(next / tol);
            return Some(x);
        }
        if !next.is_finite() || next >= mag * (1. - 1e-5) {
            return None;
        }
        mag = next;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zero_shadow_product_is_solvable() {
        // Rotation by 90 degrees. <b,Ab>=0 breaks the BiCGStab step.
        let mut w = KrylovWork::default();
        let x = verified(&[1., 0.], &mut w, |x, y| {
            y[0] = -x[1];
            y[1] = x[0];
        })
        .unwrap();
        assert!((x[1] + 1.).abs() < 1e-14 && x[0].abs() < 1e-14);
        assert!(w.cycles == 1 && w.products == 3 && w.worst_ratio <= 1.);
    }
    #[test]
    fn arnoldi_prediction_cannot_replace_the_linear_residual() {
        let mut w = KrylovWork::default();
        let mut k = 0;
        // Exact solution of the first operator is wrong for the second.
        assert!(
            verified(&[1., 2.], &mut w, |x, y| {
                k += 1;
                for (p, q) in y.iter_mut().zip(x) {
                    *p = if k == 1 { *q } else { -*q };
                }
            })
            .is_none()
        );
        assert_eq!(k, 2);
        let mut w = KrylovWork::default();
        assert!(verified(&[1., 0.], &mut w, |_, y| y.fill(0.)).is_none());
        assert!(verified(&[f64::NAN], &mut w, |_, _| panic!()).is_none());
        assert_eq!(
            verified(&[0., 0.], &mut w, |_, _| panic!()).unwrap(),
            vec![0., 0.]
        );
    }
    #[test]
    fn fused_orthogonalization_matches_scalar_mgs() {
        for n in [7, 8, 1024, 1035, 12099] {
            let vec = |k: f64| {
                (0..n)
                    .map(|i| (k * (i + 1) as f64).sin() / (n as f64).sqrt())
                    .collect::<Vec<_>>()
            };
            let basis = (1..=5).map(|i| vec(i as f64)).collect::<Vec<_>>();
            let mut u = vec(1.002);
            let mut w = u.clone();
            let mut h = vec![vec![0.; 5]; 5];
            orthogonalize(&mut w, &basis, &mut h, 4);
            for (i, v) in basis.iter().enumerate() {
                let a = dot(v, &u);
                axpy(&mut u, v, -a);
                assert!((a - h[i][4]).abs() < 5e-14);
            }
            assert!(u.iter().zip(w).all(|(x, y)| (x - y).abs() < 2e-14));
        }
    }
    #[test]
    fn multiple_restarts_check_actual_residual() {
        for n in [90usize, 1087] {
            check_restarts(n);
        }
    }
    fn check_restarts(n: usize) {
        let apply = |x: &[f64], y: &mut [f64]| {
            for i in 0..n {
                y[i] = x[i] - 0.86 * x[(i + 1) % n];
            }
        };
        let mut b = vec![0.; n];
        b[0] = 1.;
        let mut w = KrylovWork::default();
        let x = verified(&b, &mut w, apply).unwrap();
        let mut y = vec![0.; n];
        apply(&x, &mut y);
        axpy(&mut y, &b, -1.);
        assert!(norm(&y) <= 1e-8 && w.cycles >= 2 && w.worst_ratio <= 1.);
    }
}
