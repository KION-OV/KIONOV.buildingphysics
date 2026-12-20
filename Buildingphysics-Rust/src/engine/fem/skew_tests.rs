use super::*;

// The cell diagonal carries heat for a skew element. Compare against
// the energy of an affine physical field integrated over both triangles.
#[test]
fn skew_cell_energy_and_reversed_orientation() -> Result<()> {
    let point = [[0.08, -0.16], [0.83, 0.27], [0.21, 0.53], [0.94, 1.03]];
    let mut k = System::new(2, 2);
    k.mapped(0, point, 0.073, 1.51)?;
    let temp = point.map(|[x, y]| 2.3 * x - 4.7 * y + 9.);
    let mut flux = [0.; 4];
    k.product(&temp, &mut flux);
    let area = |b: usize, c: usize| {
        let [x, y] = point[0];
        let [u, v] = point[b];
        let [s, t] = point[c];
        ((u - x) * (t - y) - (v - y) * (s - x)) * 0.5
    };
    let expected = (2.3 * 2.3 + 4.7 * 4.7) * (0.073 * area(3, 2) + 1.51 * area(1, 3));
    assert!((dot(&temp, &flux) - expected).abs() < 2e-12);
    assert!(flux.iter().sum::<f64>().abs() < 1e-12);
    assert!(k.southwest[3].abs() > 1e-4);
    for id in [0, 1, 2, 3] {
        let mut bad = point;
        bad[id] = point[3 - id];
        assert!(System::new(2, 2).mapped(0, bad, 0.073, 1.51).is_err());
    }
    Ok(())
}

#[test]
fn projected_rectangles_match_the_cartesian_stiffness() -> Result<()> {
    let mut k = System::new(2, 2);
    k.triangles(0, 0.7, 0.4, 0.071, 1.52);
    for degrees in [-47.0_f64, 0., 72.] {
        let mut other = System::new(2, 2);
        let (s, c) = degrees.to_radians().sin_cos();
        let pts = [[0., 0.], [0.7, 0.], [0., 0.4], [0.7, 0.4]]
            .map(|[x, y]| [c * x - s * y + 0.2, s * x + c * y - 1.3]);
        other.mapped(0, pts, 0.071, 1.52)?;
        for j in 0..4 {
            let mut u = [0.; 4];
            u[j] = 1.;
            let mut a = [0.; 4];
            let mut b = [0.; 4];
            k.product(&u, &mut a);
            other.product(&u, &mut b);
            assert!(a.iter().zip(b).all(|(p, q)| (p - q).abs() < 3e-14));
        }
    }
    Ok(())
}

#[test]
fn distorted_patch_reproduces_affine_solution_with_dirichlet_boundary() -> Result<()> {
    let w = 19;
    let h = 14;
    let stop = Cancel::default();
    for slope in [-1.4, -0.64, 0.7, 1.4] {
        let mut k = System::new(w, h);
        let point = |i: usize, j: usize| {
            let x = i as f64 / (w - 1) as f64;
            let y = j as f64 / (h - 1) as f64;
            [x + 0.08 * x * y, y + slope * x + 0.03 * x * y]
        };
        let exact = |[x, y]: Point| 7.5 + 3.1 * x - 5.3 * y;
        let mut ref_t = Vec::new();
        for j in 0..h {
            for i in 0..w {
                let idx = j * w + i;
                let t = exact(point(i, j));
                ref_t.push(t);
                if i == 0 || j == 0 || i + 1 == w || j + 1 == h {
                    k.fix(idx, t);
                }
                if i + 1 < w && j + 1 < h {
                    k.mapped(
                        idx,
                        [
                            point(i, j),
                            point(i + 1, j),
                            point(i, j + 1),
                            point(i + 1, j + 1),
                        ],
                        0.82,
                        0.82,
                    )?;
                }
            }
        }
        let (sol, nodes, _, res) = k.solve(&stop)?;
        assert_eq!(nodes, w * h);
        assert!(res < 1e-9);
        let err = sol
            .iter()
            .zip(ref_t)
            .map(|(a, b)| (a - b).abs())
            .fold(0., f64::max);
        assert!(err < 2e-8, "{slope} · {err}");
    }
    Ok(())
}
