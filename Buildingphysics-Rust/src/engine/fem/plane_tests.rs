use super::*;
use validation::area;

/// A small, homogeneous wall and roof. The top plane slopes from a flush
/// vertical fascia to a normal cut. The left edge includes the roof end.
fn elbow(g: f64) -> Result<(Section, RoofPlane)> {
    let (a, b) = (0.21, 0.28);
    let p = RoofPlane::new(a, b, 1.05, 1.15, g)?;
    let [h, r] = p.reaches();
    let (x, y) = (a + r, h + b);
    let mut q = Section {
        inside_c: 20.,
        outside_c: -2.,
        soil_c: None,
        regions: vec![
            area("wall", [0., a], [0., h], 0.44),
            area("roof", [0., x], [h, y], 0.23),
        ],
        edges: vec![],
    };
    for (a, b, side, r) in [
        ([0., 0.], [0., y], Side::Outside, 0.04),
        ([a, h], [a, 0.], Side::Inside, 0.13),
        ([0., y], [x, y], Side::Outside, 0.04),
        ([a, h], [x, h], Side::Inside, 0.1),
        ([x, h], [x, y], Side::Adiabatic, 0.),
        ([0., 0.], [a, 0.], Side::Adiabatic, 0.),
    ] {
        q.edges.push(Boundary { a, b, side, r });
    }
    Ok((q, p))
}

fn dist(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[test]
fn lengths_of_two_mapped_edges_at_35_degrees() {
    // Measured coordinate differences in metres from the coarse renovation
    // mesh. With system hypot the two platforms rounded in opposite directions.
    for (dx, dy, expected) in [
        (
            0.008500993032384496,
            0.0059524594035438305,
            0.010377796273173178,
        ),
        (
            0.0033207004032749232,
            0.002325179454508941,
            0.004053826669207841,
        ),
    ] {
        assert_eq!(section_length(dx, dy), expected);
        assert_eq!(section_length(-dy, dx), expected);
        assert_eq!(section_length(dx, 0.), dx);
    }
}

#[test]
fn true_roof_depth_perpendicular_cut_and_exterior_lengths() -> Result<()> {
    for degrees in [-47.0_f64, 0., 20., 35., 54.] {
        let g = degrees.to_radians().tan();
        let (_, map) = elbow(g)?;
        let [h, r] = map.reaches();
        let a = map.point([0., h + 0.28]);
        let b = map.point([0.21 + r, h + 0.28]);
        let c = map.point([0.21 + r, h]);
        // Subtracting a run of layers can put the underside one ulp below h.
        assert!(dist(c, map.point([0.21 + r, h.next_down()])) < 1e-12);
        let t = map.point([0.21, h]);
        let [wall, roof] = map.exterior();
        assert!((dist(a, [0., 0.]) - wall).abs() < 1e-12 && (dist(a, b) - roof).abs() < 1e-12);
        assert!(wall > 1.05 && roof > 1.15);
        assert!((dist(c, b) - 0.28).abs() < 1e-12);
        assert!((dist(c, t) - r).abs() < 1e-12);
        assert!(((b[0] - c[0]) * (c[0] - t[0]) + (b[1] - c[1]) * (c[1] - t[1])).abs() < 1e-12);
        assert!(((b[1] - a[1]) / (b[0] - a[0]) - g).abs() < 1e-12);
        // Every material plane has the same normal thickness everywhere.
        for u in [0., 0.11, 0.21, 0.41, 0.21 + r] {
            for depth in [0., 0.06, 0.17, 0.28] {
                let z = map.point([u, h + depth]);
                let normal = ((z[1] - t[1]) - g * (z[0] - t[0])) / g.hypot(1.);
                assert!((normal - depth).abs() < 1e-12);
                assert!(dist([u, h + depth], map.local(z).unwrap()) < 1e-12);
            }
        }
        let z = map.point([0.07, h * 0.9]);
        assert!(dist(map.local(z).unwrap(), [0.07, h * 0.9]) < 1e-12);
    }
    Ok(())
}

#[test]
fn sample_uses_physical_triangles_not_the_unmapped_grid() -> Result<()> {
    for g in [-0.70, 0.70] {
        let (q, map) = elbow(g)?;
        let mut f = q.refine_in(Some(map), 0.073, 2, &Cancel::default())?.1;
        let s = f.summary.surface;
        assert!((f.sample(s.at).unwrap() - s.c).abs() < 1e-8);
        let (w, h) = (f.x.len(), f.y.len());
        let exact = |[x, y]: Point| 3. * x - 3.2 * y + 4.;
        for j in 0..h {
            for i in 0..w {
                let t = exact(f.point(i, j));
                f.c[j * w + i] = t;
            }
        }
        for j in 0..h - 1 {
            for i in 0..w - 1 {
                if f.material[j * (w - 1) + i] == 0 {
                    continue;
                }
                let a = f.point(i, j);
                let d = f.point(i + 1, j + 1);
                for b in [f.point(i + 1, j), f.point(i, j + 1)] {
                    for p in [
                        a,
                        b,
                        d,
                        [
                            0.25 * a[0] + 0.5 * b[0] + 0.25 * d[0],
                            0.25 * a[1] + 0.5 * b[1] + 0.25 * d[1],
                        ],
                    ] {
                        let found = f.sample(p).with_context(|| format!("{i} {j} {p:?}"))?;
                        assert!((found - exact(p)).abs() < 1e-9);
                    }
                }
            }
        }
        let [height, r] = map.reaches();
        assert!(f.sample([0.25, 0.1]).is_none());
        assert!(f.sample(map.point([0.04, height + 0.3])).is_none());
        assert!(f.sample(map.point([0.22 + r, height + 0.12])).is_none());
        assert!(f.sample([f64::NAN, 0.3]).is_none());
    }
    Ok(())
}

#[test]
fn projected_roof_converges_conserves_and_reproduces_zero_pitch() -> Result<()> {
    let stop = Cancel::default();
    let (q, flat) = elbow(0.)?;
    let (ref0, _) = q.refine(0.048, 4, &stop)?;
    let (ref1, _) = q.refine_in(Some(flat), 0.048, 4, &stop)?;
    assert!((ref0.fine.surface.c - ref1.fine.surface.c).abs() < 1e-7);
    assert!((ref0.fine.flux.unwrap().in_w_m - ref1.fine.flux.unwrap().in_w_m).abs() < 1e-6);
    for angle in [-35.0_f64, 35.] {
        let (q, map) = elbow(angle.to_radians().tan())?;
        let (data, t) = q.refine_in(Some(map), 0.04, 4, &stop)?;
        assert!(data.converged, "{angle} {data:?}");
        assert!(data.fine.flux.unwrap().imbalance < 1e-8);
        // Integrate the indoor films independently in physical coordinates.
        let mut phi = 0.;
        let [h, r] = map.reaches();
        let inner = [0.21, h];
        let mut integrate = |from: Point, to: Point, film: f64| {
            let a = map.point(from);
            let b = map.point(to);
            phi += dist(a, b) / film
                * (q.inside_c - 0.5 * (t.sample(a).unwrap() + t.sample(b).unwrap()));
        };
        for y in t.y.windows(2).filter(|z| z[1] <= h + 1e-10) {
            integrate([inner[0], y[0]], [inner[0], y[1]], 0.13);
        }
        for x in t.x.windows(2).filter(|z| z[0] >= inner[0] - 1e-10) {
            integrate([x[0], h], [x[1], h], 0.1);
        }
        assert!((phi - data.fine.flux.unwrap().in_w_m).abs() < 1e-7);
        assert!(dist(inner, map.point([0.21 + r, h])) >= 1.15 - 1e-10);
    }
    stop.stop();
    assert!(q.refine_in(Some(flat), 0.04, 4, &stop).is_err());
    Ok(())
}

#[test]
fn incompatible_roof_profiles_are_not_projected() -> Result<()> {
    for d in [0., -0.03, f64::INFINITY, f64::NAN] {
        assert!(RoofPlane::new(d, 0.23, 1., 1., 0.7).is_err());
        assert!(RoofPlane::new(0.3, d, 1., 1., -0.7).is_err());
    }
    assert!(RoofPlane::new(0.18, 0.22, 1., 1., f64::NAN).is_err());
    let (mut q, p) = elbow(0.7)?;
    q.regions[0].b[0] += 0.01;
    assert!(q.refine_in(Some(p), 0.08, 2, &Cancel::default()).is_err());
    Ok(())
}
