//! Block MILU for finite-volume conservation laws.
//!
//! The residual at cell i is divided by V_i. A flux column therefore
//! cancels in the V-weighted *sum of rows*, independently for water and
//! enthalpy. Ordinary ILU drops off-stencil Schur updates. Compensate a
//! fraction of each missing update in the same column at the diagonal:
//!   A_kk -= omega * (V_i / V_k) L_ij U_jk.
//! Eliminating one block column at a time ensures both i and k are still
//! active. Keeping omega=1 preserves both weighted left actions exactly in
//! real arithmetic. This does not imply stability for arbitrary materials.
//! A remains untouched. It is A that determines every residual, not LU.
use super::{Block, BlockGraph};

pub(super) struct Compensation {
    volume: Vec<f64>,
    ptr: Vec<usize>,
    below: Vec<(usize, usize)>,
    theta: f64,
}
impl Compensation {
    pub(super) fn new(g: &BlockGraph, volume: Vec<f64>, theta: f64) -> Option<Self> {
        let n = g.diag.len();
        if !(0.0..=1.0).contains(&theta)
            || volume.len() != n
            || volume.iter().any(|v| !v.is_finite() || *v <= 0.)
        {
            return None;
        }
        let mut ptr = vec![0usize; n + 1];
        for (i, &d) in g.diag.iter().enumerate() {
            for &j in &g.col[g.row[i]..d] {
                ptr[j + 1] += 1;
            }
        }
        for j in 0..n {
            ptr[j + 1] += ptr[j];
        }
        let mut below = vec![(0, 0); ptr[n]];
        let mut cursor = ptr.clone();
        for (i, &d) in g.diag.iter().enumerate() {
            for slot in g.row[i]..d {
                let j = g.col[slot];
                below[cursor[j]] = (i, slot);
                cursor[j] += 1;
            }
        }
        Some(Self {
            volume,
            ptr,
            below,
            theta,
        })
    }
    pub(super) fn factor(&self, g: &BlockGraph, matrix: &[Block]) -> Option<Vec<Block>> {
        let mut lu = matrix.to_vec();
        for (j, &d) in g.diag.iter().enumerate() {
            let end = g.row[j + 1];
            let [a, b, c, h] = lu[d];
            if !a.is_finite() || a.abs() < 1e-14 {
                return None;
            }
            let l = c / a;
            let u = h - l * b;
            if !u.is_finite() || u.abs() < 1e-14 {
                return None;
            }
            lu[d] = [a, b, l, u];
            for v in &mut lu[d + 1..end] {
                v[2] -= l * v[0];
                v[3] -= l * v[1];
            }
            for &(i, ij) in &self.below[self.ptr[j]..self.ptr[j + 1]] {
                let [x, y, z, t] = lu[ij];
                let la = x / a;
                let lc = z / a;
                let lb = (y - la * b) / u;
                let ld = (t - lc * b) / u;
                lu[ij] = [la, lb, lc, ld];
                let mut m = ij + 1;
                let stop = g.row[i + 1];
                for right in d + 1..end {
                    let k = g.col[right];
                    while m < stop && g.col[m] < k {
                        m += 1;
                    }
                    let [p, q, r, s] = lu[right];
                    if m < stop && g.col[m] == k {
                        let h = &mut lu[m];
                        h[0] -= la * p;
                        h[1] -= la * q;
                        h[2] -= lc * p;
                        h[3] -= lc * q;
                        h[0] -= lb * r;
                        h[1] -= lb * s;
                        h[2] -= ld * r;
                        h[3] -= ld * s;
                    } else {
                        let weight = self.theta * (self.volume[i] / self.volume[k]);
                        let h = &mut lu[g.diag[k]];
                        h[0] -= weight * (la * p + lb * r);
                        h[1] -= weight * (la * q + lb * s);
                        h[2] -= weight * (lc * p + ld * r);
                        h[3] -= weight * (lc * q + ld * s);
                    }
                }
            }
        }
        Some(lu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linear::{LinearChecks, Matrix, norm};
    #[test]
    fn compensation_keeps_both_left_actions_on_unequal_cells() {
        for n in [7usize, 19, 57] {
            let cols = (0..2 * n)
                .map(|k| {
                    let i = k / 2;
                    (0..n)
                        .filter(|&j| {
                            i.abs_diff(j) <= 1
                                || i.abs_diff(j) == 4
                                || (i == 2 && j == 6 - 1)
                                || (i > 9 && j == i - 7)
                        })
                        .flat_map(|j| [2 * j, 2 * j + 1])
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let vol = (0..n)
                .map(|i| (0.4 + (0.43 * i as f64).sin().abs()).powi(3))
                .collect::<Vec<_>>();
            let m = Matrix::new(cols).weighted(vol.clone(), 1.).unwrap();
            let g = m.pattern.as_ref().unwrap();
            let mut a = m.values();
            for (i, c) in m.cols.iter().enumerate() {
                for (idx, &k) in c.iter().enumerate() {
                    a[i][idx] = if i == k {
                        24. / vol[i / 2]
                    } else {
                        1.37 * ((i * 13 + k * 17) as f64).cos() / vol[i / 2]
                    };
                }
            }
            let packed = g.pack(&a);
            let lu = g.ilu(&packed).unwrap();
            let unmodified = Compensation::new(g, vol.clone(), 0.)
                .unwrap()
                .factor(g, &packed)
                .unwrap();
            assert_eq!(lu, unmodified);
            let factor = m.factor(a.clone()).unwrap();
            let mut max_loss = 0_f64;
            for k in 0..n * 2 {
                let mut b = vec![0.; n * 2];
                b[k] = 1.;
                let mut x = vec![0.; n * 2];
                let mut r = x.clone();
                for (f, fixed) in [(&factor.lu, true), (&lu, false)] {
                    g.forward_backward(f, &b, &mut x);
                    g.product(&packed, &x, &mut r);
                    for c in 0..2 {
                        let balance: f64 = vol
                            .iter()
                            .enumerate()
                            .map(|(i, v)| (r[i * 2 + c] - b[i * 2 + c]) * v)
                            .sum();
                        if fixed {
                            assert!(balance.abs() < 2e-13, "{balance}");
                        } else {
                            max_loss = max_loss.max(balance.abs());
                        }
                    }
                }
            }
            assert!(max_loss > 1e-4);
            let b = (0..2 * n).map(|i| (i as f64).sin()).collect::<Vec<_>>();
            let mut stats = LinearChecks::default();
            let x = m.audited(&a, &b, &mut stats).unwrap();
            let mut v = b.clone();
            m.product(&a, &x, &mut v);
            let error = norm(&v.iter().zip(&b).map(|(x, y)| x - y).collect::<Vec<_>>());
            assert!(error < 1e-8 * norm(&b) && stats.worst_ratio <= 1.);
            assert_eq!(stats.accepted, 1);
        }
    }
    #[test]
    fn invalid_volume_or_relaxation_is_rejected() {
        let m = || Matrix::new(vec![vec![0, 1]; 2]);
        for w in [f64::NAN, -0.01, 1.00001] {
            assert!(m().weighted(vec![1.], w).is_none());
        }
        for v in [vec![], vec![-1.], vec![0.], vec![f64::INFINITY]] {
            assert!(m().weighted(v, 0.5).is_none());
        }
    }
}
