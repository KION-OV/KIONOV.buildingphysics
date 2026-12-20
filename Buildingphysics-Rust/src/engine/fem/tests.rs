use super::*;
use validation::{area, slab};

#[test]
fn soil_cut_distinguishes_temperature_and_loss() -> Result<()> {
    let stop = Cancel::default();
    let mut q = slab(14., 0.4, 0.25, 0.04);
    q.regions.push(area("S", [0., 14.], [0., 0.4], 1.6));
    let mut remote = q.edges[1];
    remote.side = Side::Soil;
    remote.a[0] = 7.;
    q.edges[1].b[0] = 7.;
    q.edges.push(remote);
    // No implicit assumption of a second outdoor temperature.
    assert!(q.solve(0.04, 1, &stop).is_err());
    q.soil_c = Some(0.);
    let (a, t) = q.refine(0.04, 4, &stop)?;
    assert!(a.converged && t.summary.nodes < 50000);
    let all = 14. * 20. / (0.25 + 0.4 / 1.6 + 0.04);
    let flux = a.fine.flux.unwrap();
    assert!((flux.out_w_m - all).abs() < 1e-6);
    assert!((flux.soil_w_m.unwrap() - all / 2.).abs() < 1e-6);
    // Superposition for independently prescribed exterior and soil films.
    q.soil_c = Some(12.);
    let b = q.solve(0.04, 2, &stop)?;
    q.soil_c = Some(6.);
    let c = q.solve(0.04, 2, &stop)?;
    let phi = c.summary.flux.unwrap();
    assert!((phi.in_w_m - all * 0.85).abs() < 1e-6);
    assert!(phi.imbalance < 1e-8);
    for p in [[0., 0.], [7., 0.4], [9.2, 0.2], [14., 0.]] {
        assert!(
            (2. * c.sample(p).unwrap() - b.sample(p).unwrap() - t.sample(p).unwrap()).abs() < 1e-7
        );
    }
    q.edges.last_mut().unwrap().r = 0.;
    assert!(q.solve(0.04, 1, &stop).is_err());
    q.soil_c = None;
    let field = q.solve(0.04, 2, &stop)?;
    let f = field.summary.flux.unwrap();
    assert!(f.soil_w_m.is_none() && f.imbalance < 1e-8);
    assert!(f.out_w_m > all / 2. && f.in_w_m < phi.in_w_m);
    Ok(())
}

#[test]
fn scaled_mitre_conserves_flux_and_interpolates_boundary_edges() -> Result<()> {
    let (w, h) = (0.425, 0.316);
    let mut q = slab(w, h, 0.13, 0.13);
    let mut c = area("A", [0., w], [0., h], 0.042);
    c.below = Some(Material {
        id: "B".into(),
        lambda: 0.042,
    });
    q.regions.push(c);
    // Two arbitrary additional splits on different sides of the rectangle.
    let mut ext = q.edges[1];
    let mut vertical = q.edges[2];
    ext.a[0] = 0.167;
    vertical.a[1] = 0.281;
    q.edges[1].b = ext.a;
    q.edges[2].b = vertical.a;
    q.edges.extend([ext, vertical]);
    let stop = Cancel::default();
    let (diff, field) = q.refine(0.055, 2, &stop)?;
    assert!(diff.converged);
    assert_eq!(field.x.len(), field.y.len());
    for (x, y) in field.x.iter().zip(&field.y) {
        assert!((x / w - y / h).abs() < 1e-10);
    }
    let val = w / (0.26 + h / 0.042);
    assert!((field.summary.flux.unwrap().l2d_w_mk - val).abs() < 1e-8);
    q.regions[0].below.as_mut().unwrap().lambda = 1.6;
    let a = q.solve(0.034, 2, &stop)?;
    let phi = a.summary.flux.unwrap();
    assert!(phi.l2d_w_mk > val && phi.l2d_w_mk < w / (0.26 + h / 1.6));
    assert!(phi.imbalance < 1e-8);
    let c = &mut q.regions[0];
    std::mem::swap(&mut c.lambda, &mut c.below.as_mut().unwrap().lambda);
    let b = q.solve(0.034, 2, &stop)?;
    // Rotate the materials, heat source, sink and mesh by half a turn.
    let mut rotated = slab(w, h, 0.13, 0.13);
    rotated.regions = q.regions.clone();
    let mut bottom = rotated.edges[0];
    bottom.a[0] = w - 0.167;
    rotated.edges[0].b = bottom.a;
    let mut right = rotated.edges[3];
    right.a[1] = h - 0.281;
    rotated.edges[3].b = right.a;
    rotated.edges.extend([bottom, right]);
    let paired = rotated.solve(0.034, 2, &stop)?;
    assert!((paired.summary.flux.unwrap().l2d_w_mk - phi.l2d_w_mk).abs() < 1e-8);
    for p in [[0., 0.], [w, 0.], [0.12, 0.19], [0.280, 0.055], [0.3, h]] {
        assert!(
            (a.sample(p).unwrap() + paired.sample([w - p[0], h - p[1]]).unwrap() - 20.).abs()
                < 1e-7
        );
    }
    assert!(a.sample([0., h]).unwrap() < b.sample([0., h]).unwrap());
    q.regions[0].below.as_mut().unwrap().lambda = 0.;
    assert!(q.solve(0.05, 1, &stop).is_err());
    Ok(())
}

#[test]
fn exact_layered_slab_and_cancel() -> Result<()> {
    let mut q = slab(1.33, 0.248, 0.13, 0.04);
    q.inside_c = 20.;
    q.outside_c = -11.;
    q.regions = vec![
        area("A", [0., 1.33], [0., 0.16], 1.61),
        area("B", [0., 1.33], [0.16, 0.248], 0.034),
    ];
    let stop = Cancel::default();
    let (diff, fine) = q.refine(0.055, 2, &stop)?;
    let u = 1. / (0.13 + 0.16 / 1.61 + 0.088 / 0.034 + 0.04);
    assert!(diff.converged, "{diff:?}");
    let flux = fine.summary.flux.unwrap();
    assert!((flux.l2d_w_mk - u * 1.33).abs() < 1e-8, "{flux:?}");
    assert!(flux.imbalance < 1e-8);
    assert!((fine.summary.surface.c - (20. - 31. * u * 0.13)).abs() < 1e-7);
    for p in [
        [0., 0.],
        [0.004, 0.0007],
        [0.2, 0.159],
        [1.33, 0.16],
        [0.772, 0.194],
        [0.41, 0.248],
    ] {
        let r = 0.13 + f64::min(p[1], 0.16) / 1.61 + f64::max(p[1] - 0.16, 0.) / 0.034;
        assert!((fine.sample(p).unwrap() - (20. - 31. * u * r)).abs() < 1e-7);
    }
    assert!(fine.sample([0., -0.01]).is_none());
    stop.stop();
    assert!(q.solve(0.05, 1, &stop).is_err());
    Ok(())
}

#[test]
fn unambiguous_section_and_edges_required() {
    let mut q = slab(1., 0.2, 0.25, 0.04);
    q.regions.push(area("wall", [0., 1.], [0., 0.2], 0.25));
    let solve = |s: &Section| s.solve(0.05, 1, &Cancel::default());
    assert!(solve(&q).is_ok());
    let mut a = q.clone();
    a.regions.push(a.regions[0].clone());
    assert!(solve(&a).is_err());
    let mut a = q.clone();
    a.edges.pop();
    assert!(solve(&a).is_err());
    let mut a = q.clone();
    a.edges.push(a.edges[1]);
    assert!(solve(&a).is_err());
    let mut a = q.clone();
    a.edges[0].a = [0., 0.2];
    assert!(solve(&a).is_err());
    let mut a = q.clone();
    a.regions
        .push(area("separate", [1., 1.1], [0.2, 0.3], 0.035));
    assert!(solve(&a).is_err());
    let mut a = q.clone();
    a.regions[0].lambda = 0.;
    assert!(solve(&a).is_err());
    q.edges[0].r = f64::NAN;
    assert!(solve(&q).is_err());
}

#[test]
fn iso_10211_square_column_28_points() -> Result<()> {
    let v = validation::verify(&Cancel::default())?;
    println!(
        "column · ΔT {:.7} K · ΔT rounded {:.7} K",
        v.max_fourier_k, v.max_column_k
    );
    assert_eq!(v.column.len(), 28);
    assert!(v.max_fourier_k <= 0.01 && v.max_column_k <= 0.1);
    Ok(())
}
#[test]
fn iso_10211_metal_profile_9_points_and_flux() -> Result<()> {
    let v = validation::verify(&Cancel::default())?;
    println!(
        "wall · ΔT {:.7} K · ΔΦ {:.7} W/m",
        v.max_wall_k, v.max_flow_delta_w_m
    );
    assert_eq!(v.wall.len(), 9);
    assert!(v.passed && v.wall_mesh.converged && v.wall_mesh.fine.flux.unwrap().imbalance < 1e-5);
    Ok(())
}
