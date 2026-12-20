//! Nested normal refinement on both sides of material transitions.
//! Child cells inherit the parent material. A coincident face in any
//! parallel path splits the entire column, retaining a conforming mesh.
pub fn grade(x: &[f64], cells: &[usize], level: u8) -> Option<(Vec<f64>, Vec<usize>)> {
    let n = x.len().checked_sub(1)?;
    if n == 0
        || cells.is_empty()
        || cells.len() % n != 0
        || level > 3
        || x.iter().any(|u| !u.is_finite())
        || x.windows(2).any(|p| p[0] >= p[1])
    {
        return None;
    }
    let mut edges = vec![x[0]];
    let mut parents = vec![];
    let transition =
        |k: usize| k > 0 && k < n && cells.chunks_exact(n).any(|row| row[k - 1] != row[k]);
    for i in 0..n {
        let mut cuts = vec![];
        let width = x[i + 1] - x[i];
        for (face, sign) in [(i, 1.), (i + 1, -1.)] {
            if !transition(face) {
                continue;
            }
            // Limit the first child to half a parent. Reserve the same
            // physical 1 mm gauge at every level, including the coarse one.
            let first = (width / 2.).min(0.001);
            for j in 1..=level {
                cuts.push(x[face] + sign * first / 2_f64.powi(j.into()));
            }
            let mut distance = first;
            while distance <= width * 0.5 {
                cuts.push(x[face] + sign * distance);
                distance *= 2.;
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
        cuts.push(x[i + 1]);
        for v in cuts {
            if v - *edges.last()? < 1e-10 {
                return None;
            }
            edges.push(v);
            parents.push(i)
        }
    }
    let mut ids = Vec::new();
    for row in cells.chunks_exact(n) {
        ids.extend(parents.iter().map(|&i| row[i]))
    }
    Some((edges, ids))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_and_conservative() {
        let x = [0., 0.0055, 0.0255, 0.0375];
        let c = [0, 1, 2, 0, 3, 2];
        let mut old = x.to_vec();
        for l in 0..=3 {
            let (xx, cc) = grade(&x, &c, l).unwrap();
            assert!(old.iter().all(|v| xx.contains(v)));
            for (j, row) in cc.chunks_exact(xx.len() - 1).enumerate() {
                for (k, &id) in c[j * 3..j * 3 + 3].iter().enumerate() {
                    let w: f64 = row
                        .iter()
                        .zip(xx.windows(2))
                        .filter(|(m, _)| **m == id)
                        .map(|(_, p)| p[1] - p[0])
                        .sum();
                    assert!((w - (x[k + 1] - x[k])).abs() < 1e-12);
                }
            }
            let i = xx.iter().position(|v| *v == x[1]).unwrap();
            for w in [xx[i] - xx[i - 1], xx[i + 1] - xx[i]] {
                assert!((w - 0.001 / 2_f64.powi(l.into())).abs() < 1e-12)
            }
            old = xx;
        }
    }
    #[test]
    fn no_synthetic_contacts() {
        let x = [0., 0.01, 0.02];
        assert_eq!(grade(&x, &[1, 1, 3, 3], 2).unwrap().0, x);
        assert!(grade(&x, &[1], 1).is_none());
        assert!(grade(&[0., 0.], &[1], 1).is_none());
    }
}
