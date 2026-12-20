//! Independent nodal bilinear FEM, uniform square elements. The half-width
//! model uses symmetry at y=0 and adiabatic edges. Robin films are integrated
//! on edges with consistent (not lumped) shape functions. Direct band LDL^T.
use kionov_buildingphysics::{
    engine::{Cancel, thermal},
    model::Project,
};
fn reference(n: usize) -> (f64, f64) {
    let nx = 12 * n;
    let ny = 10 * n;
    let h = 0.03 / n as f64;
    let stride = ny + 1;
    let size = (nx + 1) * stride;
    let bw = stride + 1;
    let mut a = vec![vec![0.; bw + 1]; size];
    let mut rhs = vec![0.; size];
    for i in 0..nx {
        for j in 0..ny {
            let k = if i < 10 * n {
                0.960833
            } else if j < n {
                0.85
            } else {
                0.06895
            };
            let q = i * stride + j;
            let ids = [q, q + stride, q + stride + 1, q + 1];
            for (l, &u) in ids.iter().enumerate() {
                for (r, &v) in ids.iter().enumerate() {
                    if v <= u {
                        a[u][u - v] += k * match l.abs_diff(r) {
                            0 => 4.,
                            2 => -2.,
                            _ => -1.,
                        } / 6.;
                    }
                }
            }
        }
    }
    for (i, t, r) in [(0, -5., 0.04), (nx, 20., 0.13)] {
        for j in 0..ny {
            let q = i * stride + j;
            for node in [q, q + 1] {
                a[node][0] += h / (3. * r);
                rhs[node] += t * h / (2. * r);
            }
            a[q + 1][1] += h / (6. * r);
        }
    }
    for i in 0..size {
        for j in i.saturating_sub(bw)..i {
            let mut value = a[i][i - j];
            for m in i.saturating_sub(bw)..j {
                value -= a[i][i - m] * a[m][0] * a[j][j - m];
            }
            let factor = value / a[j][0];
            a[i][i - j] = factor;
            a[i][0] -= value * factor;
            rhs[i] -= factor * rhs[j];
        }
        assert!(a[i][0] > 0.);
    }
    for i in (0..size).rev() {
        rhs[i] /= a[i][0];
        for j in i + 1..size.min(i + bw + 1) {
            rhs[i] -= a[j][j - i] * rhs[j];
        }
    }
    let inside = &rhs[nx * stride..];
    let q = inside
        .windows(2)
        .map(|p| h * (40. - p[0] - p[1]) / 0.13)
        .sum::<f64>();
    let u = 1. / (0.17 + 0.3 / 0.960833 + 0.06 / 0.06895);
    (q / 25. - 0.6 * u, inside[0])
}
#[test]
fn separate_fem() -> anyhow::Result<()> {
    let mut c = Project::sample().cases.remove(0);
    c.detail.three_d = false;
    let mut prev = f64::INFINITY;
    for n in [1, 2, 4, 6] {
        let (psi, t) = reference(n);
        c.detail.resolution = 12 * n;
        let b = thermal::bridge(&c, &Cancel::default())?;
        let diff = (psi - b.psi).abs();
        println!(
            "FEM h={}mm psi={psi:.8} T={t:.6} FVM n={} psi={:.8} T={:.6} gap={diff:.8}",
            30. / n as f64,
            12 * n,
            b.psi,
            b.field.surface_min
        );
        assert!(diff < prev);
        prev = diff;
    }
    assert!(prev < 0.003);
    Ok(())
}
