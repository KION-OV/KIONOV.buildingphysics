//! Independent assembly check for the gravitational liquid transport.
//! In this material K=k/(1+s), so the inverse steady profile has a
//! closed form, including across jumps in k and unequal half widths.
use super::*;

fn advance(a: f64, length: f64, factor: f64, j: f64) -> f64 {
    let r = j * length / (factor * 1e-8);
    let rel = if r == 0. { 1. } else { r.exp_m1() / r };
    a + (1. + a) * r.exp_m1() + 9810. * length * rel
}
fn column(kind: usize) -> Result<Project> {
    let mut p = Project::demo()?;
    p.is_3d = false;
    p.gravity = true;
    p.darcy_vertical = true;
    p.axes = [vec![0., 0.17], vec![0., 0.01, 0.036], vec![0., 1.]];
    p.cells = vec![Some(0), Some(kind.min(1))];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.boundaries[2] = Boundary::new(Kind::Fixed);
    p.boundaries[3] = Boundary::new(Kind::Fixed);
    let mut m = p.materials[0].clone();
    m.retention = vec![[0., 160.], [3., 120.], [12., 0.]];
    m.liquid = vec![[0., -20.], [120., -11.], [160., -8.]];
    m.vapor = Some(vec![[0., -50.], [1000., -50.]]);
    m.liquid_axes = [1., 0.5, 1.];
    p.materials = vec![m.clone(), m];
    if kind == 2 {
        p.materials[1].liquid_axes[1] = 2.;
    }
    Ok(p)
}
#[test]
fn darcy_contact_series_and_fixed_boundary() -> Result<()> {
    for kind in [0, 1, 2] {
        let p = column(kind)?;
        let d = Domain::new(&p, false)?;
        let e = &d.edges[0];
        let k2 = if kind == 2 { 2. } else { 0.5 };
        for j in [-2e-7, 0., 1e-7, 3e-7] {
            let lower = 87.;
            let a = advance(lower, e.da, 0.5, j);
            let junction = advance(a, e.da, 0.5, j);
            let b = advance(junction, e.db, k2, j);
            let upper = advance(b, e.db, k2, j);
            let mut y = d.initial(20., 50.);
            for (i, s) in [a, b].into_iter().enumerate() {
                let w = d.materials[d.cells[i].material].storage(s);
                y[2 * i] = w;
                y[2 * i + 1] = d.state_energy(i, 20., w);
            }
            d.reset_history(&y);
            let f = d.locals(&y);
            let q = d.flux(e, f[0], f[1]);
            assert!(
                (q[0] / e.area - j).abs() < 2e-14,
                "kind={kind} q={} j={j}",
                q[0] / e.area
            );
            assert!((q[1] * MEGA / e.area - j * CW * 20.).abs() < 1e-7);
            let n = d.junction(e, f[0], f[1]);
            assert!(
                (n.mass - j).abs() < 2e-14,
                "kind={kind} mass={} j={j}",
                n.mass
            );
            assert!((-d.kelvin(20.) * n.rh.ln() - junction).abs() < 2e-5);
            let air = d.loads(None, 0., 0.);
            for s in &d.faces {
                let mut l = air[s.bc];
                l.t = 20.;
                let (p, sign) = if s.bc == 2 { (lower, 1.) } else { (upper, -1.) };
                l.rh = (-p / d.kelvin(20.)).exp();
                let n = d.outer(s, f[s.i], l);
                assert!(
                    (n.mass - sign * j).abs() < 1e-14,
                    "s={p} mass={} j={j}",
                    n.mass
                );
                assert!((n.heat - sign * j * CW * 20.).abs() < 1e-7);
            }
        }
    }
    Ok(())
}
#[test]
fn darcy_requires_gravity_and_coupled_faces() -> Result<()> {
    let mut p = column(2)?;
    p.gravity = false;
    assert!(p.validate().is_err());
    p.gravity = true;
    p.physics.faces = false;
    assert!(p.validate().is_err());
    Ok(())
}
