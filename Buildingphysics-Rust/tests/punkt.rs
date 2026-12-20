//! Independent vertex-centred thermal network for the quarter-symmetric
//! sample anchor. Parallel conductances on incident cells, surface nodes
//! with trapezoidal Robin boundary integration, no solver imports.
fn axis(mm: &[usize], step: usize) -> Vec<f64> {
    let mut a = vec![0.];
    for pair in mm.windows(2) {
        let n = (pair[1] - pair[0]).div_ceil(step);
        for i in 1..=n {
            a.push((pair[0] as f64 + (pair[1] - pair[0]) as f64 * i as f64 / n as f64) / 1000.);
        }
    }
    a
}
fn solve(step: usize, pin: bool) -> (f64, f64, usize) {
    let x = axis(&[0, 300, 360], step);
    let y = axis(&[0, 12, 30, 300], step);
    let z = axis(&[0, 12, 240], step);
    let stride = [1, x.len(), x.len() * y.len()];
    let n = z.len() * stride[2];
    let mut edges = vec![[0.; 3]; n];
    let mut film = vec![0.; n];
    let mut rhs = vec![0.; n];
    for (k, c) in z.windows(2).enumerate() {
        for (j, b) in y.windows(2).enumerate() {
            for (i, a) in x.windows(2).enumerate() {
                let ds = [a[1] - a[0], b[1] - b[0], c[1] - c[0]];
                let lambda = if pin && b[1] <= 0.012 && c[1] <= 0.012 {
                    15.
                } else if a[1] <= 0.3 {
                    0.960833
                } else if b[1] <= 0.03 {
                    0.85
                } else {
                    0.06895
                };
                for corner in 0..8 {
                    let node = i
                        + (corner & 1)
                        + (j + ((corner >> 1) & 1)) * stride[1]
                        + (k + (corner >> 2)) * stride[2];
                    for dim in 0..3 {
                        if corner & (1 << dim) == 0 {
                            edges[node][dim] +=
                                lambda * ds[(dim + 1) % 3] * ds[(dim + 2) % 3] / (4. * ds[dim]);
                        }
                    }
                    let outside = i == 0 && corner & 1 == 0;
                    if outside || (i + 2 == x.len() && corner & 1 == 1) {
                        let g = ds[1] * ds[2] * 0.25 / if outside { 0.04 } else { 0.13 };
                        film[node] += g;
                        rhs[node] += g * if outside { -5. } else { 20. };
                    }
                }
            }
        }
    }
    let mut diag = film.clone();
    let mut links = vec![];
    for (i, e) in edges.iter().enumerate() {
        for (d, &v) in e.iter().enumerate() {
            if v > 0. {
                let j = i + stride[d];
                diag[i] += v;
                diag[j] += v;
                links.push((i, j, v));
            }
        }
    }
    // Jacobi-scaled conjugate gradients in symmetric coordinates.
    let scale = diag.iter().map(|g| 1. / g.sqrt()).collect::<Vec<_>>();
    for (i, j, g) in &mut links {
        *g *= scale[*i] * scale[*j];
    }
    let mut r = rhs
        .iter()
        .zip(&scale)
        .map(|(v, s)| v * s)
        .collect::<Vec<_>>();
    let mut u = vec![0.; n];
    let mut p = r.clone();
    let mut ap = vec![0.; n];
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(v, w)| v * w).sum::<f64>();
    let mut rs = dot(&r, &r);
    let tol = rs * 1e-20;
    for _ in 0..4000 {
        if rs < tol {
            break;
        }
        ap.copy_from_slice(&p);
        for &(i, j, g) in &links {
            ap[i] -= p[j] * g;
            ap[j] -= p[i] * g;
        }
        let alpha = rs / dot(&p, &ap);
        for i in 0..n {
            u[i] += alpha * p[i];
            r[i] -= alpha * ap[i];
        }
        let next = dot(&r, &r);
        for i in 0..n {
            p[i] = r[i] + p[i] * (next / rs);
        }
        rs = next;
    }
    assert!(rs < tol);
    let q = |start: usize| {
        (start..n)
            .step_by(x.len())
            .map(|i| rhs[i] - film[i] * u[i] * scale[i])
            .sum::<f64>()
    };
    let t = x.len() - 1;
    assert!((q(0) + q(t)).abs() < 1e-6);
    (4. * q(t) / 25., u[t] * scale[t], n)
}
#[test]
fn anchor_network() {
    let mut last = f64::INFINITY;
    for h in [24, 12, 8, 6, 4] {
        let (a, t, n) = solve(h, true);
        let (b, _, _) = solve(h, false);
        println!(
            "quarter network h={h} nodes={n} chi={:.9} Tmin={t:.7}",
            a - b
        );
        assert!(a > b && t > 0. && t < 20.);
        let chi = a - b;
        assert!(chi < last);
        last = chi;
        if h == 4 {
            use kionov_buildingphysics::{
                engine::{Cancel, thermal},
                model::Project,
            };
            let mut c = Project::sample().cases.remove(0);
            for (refine, resolution) in [(false, 60), (true, 36), (true, 42)] {
                c.detail.refine = refine;
                c.detail.resolution = resolution;
                let b = thermal::bridge(&c, &Cancel::default()).unwrap();
                let dc = b.chi.unwrap() - chi;
                let dt = b.field.surface_min - t;
                println!(
                    "FVM {resolution} refine={refine} cells={} chi={:.9} Tmin={:.7} delta_chi={dc:.9} delta_T={dt:.7}",
                    b.field.t.len(),
                    b.chi.unwrap(),
                    b.field.surface_min
                );
                assert!(dc.abs() < 0.0005 && dt.abs() < 0.4);
            }
        }
    }
}
