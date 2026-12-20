//! Exact sparse Cholesky for non-rectangular air pockets. Each row of
//! the discrete viscous energy contributes a clique. Eliminate a current
//! minimum-degree vertex, completing its active neighbours to a clique.
//! This is an ordering and a symbolic factor, not a dropping tolerance.
//! The permutation acts on flow coordinates only, never on physical faces.
use super::*;

struct Pattern {
    // old coordinate -> new coordinate and sorted row indices below pivot
    order: Vec<usize>,
    columns: Vec<Vec<usize>>,
}
fn members(row: &[u64]) -> Vec<usize> {
    let mut list = Vec::new();
    for (k, &word) in row.iter().enumerate() {
        let mut w = word;
        while w != 0 {
            list.push(64 * k + w.trailing_zeros() as usize);
            w &= w - 1;
        }
    }
    list
}
impl Pattern {
    fn new(n: usize, losses: &[(Stencil, f64)]) -> Result<Self> {
        let words = n.div_ceil(64);
        // Keep the topology pass bounded even when many ports are present.
        ensure!(
            words.saturating_mul(n) <= 1_000_000,
            "Luftnetz zu groß für die symbolische Zerlegung"
        );
        let mut neighbours = vec![vec![0u64; words]; n];
        for (row, _) in losses {
            for &(i, _) in row {
                for &(j, _) in row {
                    if i != j {
                        neighbours[i][j / 64] |= 1u64 << (j % 64);
                    }
                }
            }
        }
        let mut degrees = neighbours
            .iter()
            .map(|r| r.iter().map(|x| x.count_ones() as usize).sum::<usize>())
            .collect::<Vec<_>>();
        let mut order = vec![NONE; n];
        let mut columns = Vec::with_capacity(n);
        let mut entries = n;
        for k in 0..n {
            let pivot = (0..n).min_by_key(|&i| degrees[i]).unwrap();
            let links = std::mem::take(&mut neighbours[pivot]);
            let rows = members(&links);
            debug_assert_eq!(degrees[pivot], rows.len());
            degrees[pivot] = NONE;
            order[pivot] = k;
            entries += rows.len();
            ensure!(
                entries <= 4_000_000,
                "Zu große Füllung der Luftmatrix. Hohlraum kleiner ausschneiden."
            );
            for &i in &rows {
                let r = &mut neighbours[i];
                // Remove the pivot and exclude the diagonal of the clique.
                r[pivot / 64] &= !(1u64 << (pivot % 64));
                for (u, &v) in r.iter_mut().zip(&links) {
                    *u |= v;
                }
                r[i / 64] &= !(1u64 << (i % 64));
                degrees[i] = r.iter().map(|u| u.count_ones() as usize).sum();
            }
            columns.push(rows);
        }
        for (k, c) in columns.iter_mut().enumerate() {
            for j in c.iter_mut() {
                *j = order[*j];
                debug_assert!(*j > k);
            }
            c.sort_unstable();
        }
        Ok(Self { order, columns })
    }
    fn permute(&self, row: &mut Stencil) {
        for (j, _) in row.iter_mut() {
            *j = self.order[*j];
        }
        row.sort_unstable_by_key(|t| t.0);
    }
}
impl Cholesky {
    pub(super) fn sparse(
        n: usize,
        losses: &mut [(Stencil, f64)],
        faces: &mut [Face],
    ) -> Result<Self> {
        let pattern = Pattern::new(n, losses)?;
        for f in faces {
            pattern.permute(&mut f.coeff);
        }
        let mut support = vec![Vec::<(usize, usize)>::new(); n];
        for (r, (row, _)) in losses.iter_mut().enumerate() {
            pattern.permute(row);
            for (p, &(j, _)) in row.iter().enumerate() {
                support[j].push((r, p));
            }
        }
        let mut diag = Vec::with_capacity(n);
        let mut rows = vec![Stencil::new(); n];
        let mut columns = Vec::<Stencil>::with_capacity(n);
        let mut work = vec![0.; n];
        // Left-looking column update. Reuse earlier columns only where
        // their product contributes to the current lower triangle.
        for (j, indices) in pattern.columns.into_iter().enumerate() {
            for &(r, p) in &support[j] {
                let (row, w) = &losses[r];
                let mult = *w * row[p].1;
                for &(i, x) in &row[p..] {
                    work[i] += x * mult;
                }
            }
            for &(k, ljk) in &rows[j] {
                let c = &columns[k];
                let start = c.partition_point(|&(i, _)| i < j);
                for &(i, lik) in &c[start..] {
                    work[i] -= ljk * lik;
                }
            }
            let pivot = work[j];
            ensure!(
                pivot.is_finite() && pivot > 0.,
                "Singuläre viskose Dissipation im Luftspalt"
            );
            let inv = 1. / pivot.sqrt();
            diag.push(inv);
            work[j] = 0.;
            let mut c = Vec::with_capacity(indices.len());
            for i in indices {
                let x = work[i] * inv;
                if x != 0. {
                    c.push((i, x));
                    rows[i].push((j, x));
                }
                work[i] = 0.;
            }
            columns.push(c);
        }
        Self::packed(diag, rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_factor_with_fill_and_isolated_components() -> Result<()> {
        for n in [1, 8, 66, 257] {
            let mut gradients = Vec::new();
            for i in 0..n {
                gradients.push((vec![(i, 1.)], 0.51 + (i % 7) as f64));
                if i % 11 != 0 {
                    let mut row = vec![(i, 0.3), ((i * 11 + 3) % n, -0.6), ((i + 5) % n, 1.4)];
                    row.sort_by_key(|x| x.0);
                    row.dedup_by_key(|x| x.0);
                    gradients.push((row, 1.7));
                }
            }
            let baseline = Cholesky::build(n, &gradients)?;
            let mut rhs: Vec<_> = (0..n).map(|i| (i as f64 + 0.1).cos()).collect();
            let mut faces: Vec<Face> = (0..n)
                .map(|i| Face {
                    index: i,
                    a: 0,
                    b: 1,
                    axis: 0,
                    area: 1.,
                    da: 0.5,
                    db: 0.5,
                    coeff: vec![(i, 1.)],
                })
                .collect();
            let sparse = Cholesky::sparse(n, &mut gradients, &mut faces)?;
            let mut rhs2 = vec![0.; n];
            for i in 0..n {
                rhs2[faces[i].coeff[0].0] = rhs[i];
            }
            baseline.forward(&mut rhs);
            baseline.backward(&mut rhs);
            sparse.forward(&mut rhs2);
            sparse.backward(&mut rhs2);
            for i in 0..n {
                assert!((rhs[i] - rhs2[faces[i].coeff[0].0]).abs() < 1e-12);
            }
        }
        assert!(Cholesky::sparse(2, &mut [(vec![(0, 1.), (1, -1.)], 1.)], &mut []).is_err());
        Ok(())
    }
}
