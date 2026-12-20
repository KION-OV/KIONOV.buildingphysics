//! Tangential discontinuities at a 2:1 interface. A front perpendicular to
//! axis a is identical on both sides of the plane with normal b != a.
//! Assign exact means of *conserved* states on all cells. Any flux through
//! the b plane at t = 0 is spurious. Also keep a nonzero normal control.
use super::*;
use crate::{project::uniform, tree::Zone};
use serde_json::{Value, json};

fn problem(
    source: &Project,
    mat: usize,
    dim: usize,
    tangent: usize,
    normal: usize,
    projected: bool,
) -> Result<Project> {
    ensure!(
        mat < source.materials.len(),
        "Materialindex außerhalb der Liste"
    );
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = dim == 3;
    p.gravity = false;
    p.materials = vec![source.materials[mat].clone()];
    p.storage_trace = projected;
    p.refinement_axes = std::array::from_fn(|a| a == tangent);
    p.axes = [
        vec![0., 0.04],
        vec![0., 0.04],
        vec![0., if dim == 2 { 1. } else { 0.04 }],
    ];
    p.axes[tangent] = uniform(0.06, 3);
    p.axes[normal] = uniform(0.04, 2);
    p.cells = vec![Some(0); 6];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    let mut zone = Zone {
        lo: [0.; 3],
        hi: [1.; 3],
        depth: 1,
    };
    zone.hi[normal] = 0.02;
    p.zones = vec![zone];
    p.initial_rh = 50.;
    Ok(p)
}

#[derive(Default, Serialize, Clone, Copy)]
struct Error {
    water_kg_m2s: f64,
    heat_w_m2: f64,
    kelvin_pp: f64,
    mean_water_kg_m2s: f64,
    mean_heat_w_m2: f64,
}
impl Error {
    fn combine(&mut self, other: Self) {
        self.water_kg_m2s = self.water_kg_m2s.max(other.water_kg_m2s);
        self.heat_w_m2 = self.heat_w_m2.max(other.heat_w_m2);
        self.kelvin_pp = self.kelvin_pp.max(other.kelvin_pp);
        self.mean_water_kg_m2s = self.mean_water_kg_m2s.max(other.mean_water_kg_m2s);
        self.mean_heat_w_m2 = self.mean_heat_w_m2.max(other.mean_heat_w_m2);
    }
    fn closed(self) -> bool {
        self.water_kg_m2s <= 1e-12 && self.heat_w_m2 <= 1e-8 && self.kelvin_pp <= 1e-10
    }
}
fn front(
    d: &Domain,
    tang: usize,
    norm: usize,
    f0: f64,
    f1: f64,
    tilt: f64,
    normal: bool,
) -> Result<(Error, [f64; 2])> {
    let m = &d.materials[0];
    let initial = m.storage(-d.kelvin(20.) * 0.5f64.ln());
    let wet = m.storage(0.);
    ensure!(wet > initial, "Kein Speicherintervall");
    let pair = |fraction: f64, t: f64| {
        let w = initial + (wet - initial) * fraction;
        [w, d.state_energy(0, t, w)]
    };
    let a = pair(f0, 20. - tilt);
    let b = pair(f1, 20. + tilt);
    let mut y = Vec::new();
    for x in &d.leaves {
        let side = if normal {
            if x.hi[norm] <= 0.02 + 1e-12 { a } else { b }
        } else if x.hi[tang] <= 0.03 + 1e-12 {
            a
        } else if x.lo[tang] >= 0.03 - 1e-12 {
            b
        } else {
            std::array::from_fn(|j| 0.5 * (a[j] + b[j]))
        };
        y.extend(side);
    }
    let field = d.locals(&y);
    let mut count = 0;
    let mut error = Error::default();
    let mut sum = [0.; 2];
    let mut area = 0.;
    for (n, e) in d.edges.iter().enumerate() {
        if e.axis != norm || d.leaves[e.a].level == d.leaves[e.b].level {
            continue;
        }
        let v = d.leaves[e.b];
        if !(v.lo[tang] < 0.03 && v.hi[tang] > 0.03) {
            continue;
        }
        let (u, w) = d.face_pair(n, &field, None);
        for x in [u, w] {
            let defect =
                100. * (x.pressure / saturation(x.t) - (-x.suction / d.kelvin(x.t)).exp()).abs();
            ensure!(defect.is_finite(), "Nichtendliche Kelvin-Abweichung");
            error.kelvin_pp = error.kelvin_pp.max(defect);
        }
        let [m, h] = d.flux(e, u, w);
        ensure!(m.is_finite() && h.is_finite(), "Nichtendlicher Querfluss");
        error.water_kg_m2s = error.water_kg_m2s.max(m.abs() / e.area);
        error.heat_w_m2 = error.heat_w_m2.max(h.abs() * MEGA / e.area);
        sum[0] += m;
        sum[1] += h * MEGA;
        area += e.area;
        count += 1;
    }
    ensure!(
        count == 2 && area > 0.,
        "Genau zwei Teilflächen erforderlich"
    );
    sum = sum.map(|v| v / area);
    error.mean_water_kg_m2s = sum[0].abs();
    error.mean_heat_w_m2 = sum[1].abs();
    Ok((error, sum))
}

pub(crate) fn audit(src: &Project, mat: usize) -> Result<Value> {
    let mut rows = Vec::new();
    let mut old = Error::default();
    let mut projected = Error::default();
    let mut max_normal = [0f64; 2];
    let mut min_normal = [f64::INFINITY; 2];
    let mut examples = Vec::new();
    for dim in [2, 3] {
        for tang in 0..dim {
            for norm in 0..dim {
                if tang == norm {
                    continue;
                }
                let make =
                    |method| Domain::new(&problem(src, mat, dim, tang, norm, method)?, false);
                let legacy = make(false)?;
                let common = make(true)?;
                let mut traces = [Error::default(); 2];
                let mut cases = 0;
                for (u, v) in [
                    (0., 0.),
                    (0., 0.1),
                    (0., 0.5),
                    (0., 0.98),
                    (0., 1.),
                    (0.8, 0.999),
                    (0.99, 1.),
                    (0.99, 0.001),
                ] {
                    for dt in [0., 3.] {
                        let prev = front(&legacy, tang, norm, u, v, dt, false)?.0;
                        let next = front(&common, tang, norm, u, v, dt, false)?.0;
                        if dim == 2 && tang == 0 {
                            examples.push(json!({"left":u,"right":v,"delta_T":dt*2.,"original":prev,"restricted":next}));
                        }
                        traces[0].combine(prev);
                        traces[1].combine(next);
                        cases += 1;
                    }
                }
                let normal = front(&legacy, tang, norm, 0.2, 0.7, 2., true)?.1;
                let other = front(&common, tang, norm, 0.2, 0.7, 2., true)?.1;
                for i in 0..2 {
                    max_normal[i] = max_normal[i].max((normal[i] - other[i]).abs());
                    min_normal[i] = min_normal[i].min(normal[i].abs());
                }
                old.combine(traces[0]);
                projected.combine(traces[1]);
                rows.push(json!({"dim":dim,"tangent":tang,"normal":norm,"cases":cases,
                  "original":traces[0],"restricted":traces[1],"normal_control":normal,"normal_restricted":other}));
            }
        }
    }
    Ok(
        json!({"material":src.materials[mat].name,"all":rows,"examples_xy":examples,"original":old,"restricted":projected,
       "normal_abs_difference":max_normal,"normal_minimum_abs":min_normal,"original_closed":old.closed(),
       "passed":projected.closed()&&min_normal[0]>0.&&min_normal[1]>0.&&max_normal[0]<1e-12&&max_normal[1]<1e-8}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equilibrium_of_parallel_front_and_nonzero_normal_control() -> Result<()> {
        let study = audit(&Project::demo()?, 0)?;
        assert_eq!(study["all"].as_array().unwrap().len(), 8);
        assert!(study["passed"] == true, "{study}");
        assert_eq!(study["original_closed"], false);
        Ok(())
    }
    #[test]
    fn both_sibling_columns_enter_flux_jacobian_and_integral() -> Result<()> {
        for dim in [2, 3] {
            let mut p = problem(&Project::demo()?, 0, dim, 0, 1, true)?;
            let d = Domain::new(&p, false)?;
            let mut state = d.initial(19., 64.);
            for i in 0..d.cells.len() {
                let temp = 19. + i as f64 * 0.18;
                let water = d.initial_water(i, temp, 0.65 + 0.013 * i as f64);
                state[2 * i] = water;
                state[2 * i + 1] = d.state_energy(i, temp, water);
            }
            let dt = 180.;
            let l = d.loads(None, 0., 0.);
            let a = d.jacobian(&state, &l, dt);
            let f = d.rates(&state, &l).0;
            let mut nonlocal = 0;
            for j in 0..state.len() {
                let mut y = state.clone();
                let eps = 2e-8 * y[j].abs().max(1.);
                y[j] += eps;
                let other = d.rates(&y, &l).0;
                for i in 0..state.len() {
                    let actual = d.matrix.cols[i]
                        .binary_search(&j)
                        .ok()
                        .map_or(0., |k| a[i][k]);
                    let reference = if i == j { 1. } else { 0. } - dt * (other[i] - f[i]) / eps;
                    assert!(
                        (actual - reference).abs() < 2e-6 * (1. + reference.abs()),
                        "{i} {j} {actual} vs {reference}"
                    );
                    if i % 2 == 0
                        && j % 2 == 0
                        && i != j
                        && actual.abs() > 1e-10
                        && d.leaves[i / 2].level != d.leaves[j / 2].level
                    {
                        nonlocal += 1;
                    }
                }
            }
            assert!(nonlocal >= 12);
            let (after, _) = d.step(&state, &l, dt).unwrap();
            let start = d.totals(&state);
            let end = d.totals(&after);
            assert!((start[0] - end[0]).abs() < 1e-10 && (start[1] - end[1]).abs() < 1e-10);
            p.refinement_axes = [true, true, false];
            assert!(p.validate().is_err());
            p.refinement_axes = [true, false, false];
            p.mixed_pressure = true;
            assert!(p.validate().is_err());
        }
        Ok(())
    }
}
