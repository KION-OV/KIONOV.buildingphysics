//! Stationary verification (ISO 10211:2017, Annex A). Independent meshes
//! with material interfaces placed on faces. The solution uses exactly the
//! dry operator of the application. Temperatures in C, lengths in m.
use super::{
    Boundary, Domain, Kind, Material, Project, Result, Value, coordinates, ensure, json, slab,
    uniform,
};
use crate::project::cell_index;

fn condition(t: f64, h: f64, k: Kind) -> Boundary {
    Boundary {
        t,
        h,
        weather: false,
        ..Boundary::new(k)
    }
}

fn set_materials(p: &mut Project, data: &[(&str, f64)]) {
    let base = p.materials[0].clone();
    p.materials = data
        .iter()
        .map(|&(name, k)| Material {
            name: name.into(),
            source: "EN ISO 10211:2017 Anhang A".into(),
            lambda_dry: k,
            lambda_slope: 0.,
            thermal_axes: [1.; 3],
            ..base.clone()
        })
        .collect();
}

// Odd sine modes of Laplace's equation on the full square. Evaluate
// sinh(a)/sinh(b) using decaying exponentials to avoid overflow.
fn square_exact(x: f64, y: f64) -> f64 {
    (1..200)
        .step_by(2)
        .map(|k| {
            let p = k as f64 * std::f64::consts::PI;
            let a = p * y / 0.8;
            let r = (a - p).exp() * (-2. * a).exp_m1() / (-2. * p).exp_m1();
            80. / p * (p * x / 0.8).sin() * r
        })
        .sum()
}

fn temperatures(p: &Project) -> Result<Vec<f64>> {
    let domain = Domain::new(p, false)?;
    let (t, _) = domain.steady_dry()?;
    let mut field = vec![f64::NAN; p.cells.len()];
    for (leaf, value) in domain.leaves.iter().zip(t) {
        field[leaf.root] = value;
    }
    Ok(field)
}

fn square(mult: usize) -> Result<Value> {
    let mut p = slab(
        [uniform(0.4, 4 * mult), uniform(0.8, 8 * mult), vec![0., 1.]],
        false,
    )?;
    set_materials(&mut p, &[("Homogen", 1.)]);
    for f in [0, 2, 3] {
        p.boundaries[f] = condition(if f == 3 { 20. } else { 0. }, 1., Kind::Fixed);
    }
    let field = temperatures(&p)?;
    let mut err = 0_f64;
    let mut de = 0_f64;
    let mut points = vec![];
    for j in 1..8 {
        for i in 1..=4 {
            let at =
                |ia: usize, ja: usize| field[cell_index(p.shape(), [ia.min(4 * mult - 1), ja, 0])];
            let x = i * mult;
            let y = j * mult;
            let t = 0.25 * (at(x - 1, y - 1) + at(x - 1, y) + at(x, y - 1) + at(x, y));
            let x = i as f64 / 10.;
            let y = j as f64 / 10.;
            let exact = square_exact(x, y);
            let expected = (10. * exact).round() / 10.;
            ensure!(t.is_finite(), "Fehlender Punkt in A.1");
            err = err.max((t - expected).abs());
            de = de.max((t - exact).abs());
            points.push(
                json!({"xy_m":[x,y],"temperature_c":t,"analytical_c":exact,"reference_c":expected}),
            );
        }
    }
    Ok(
        json!({"active_cells":p.cells.len(),"points":points,"max_abs_error_k":err,"max_vs_analytical_k":de,"passed":err<=0.1 && de<=0.1}),
    )
}

fn axis(begin_mm: f64, segments: &[(f64, usize)], mult: usize) -> Vec<f64> {
    let mut a = vec![begin_mm * 0.001];
    for &(to, k) in segments {
        let start = *a.last().unwrap();
        let n = k * mult;
        a.extend((1..n).map(|i| start + (to * 0.001 - start) * i as f64 / n as f64));
        a.push(to * 0.001);
    }
    a
}

fn centers(p: &Project, i: usize) -> [f64; 3] {
    let c = coordinates(p.shape(), i);
    std::array::from_fn(|a| 0.5 * (p.axes[a][c[a]] + p.axes[a][c[a] + 1]))
}

fn composite(mult: usize) -> Result<Value> {
    let x = axis(
        0.,
        &[
            (1.5, 2),
            (12., 7),
            (14.5, 5),
            (14.88, 3),
            (15., 3),
            (15.12, 3),
            (15.5, 3),
            (18., 5),
            (60., 14),
            (180., 17),
            (500., 25),
        ],
        mult,
    );
    let y = axis(
        0.,
        &[
            (1.5, 2),
            (8., 4),
            (30., 8),
            (35., 4),
            (36.38, 4),
            (36.5, 3),
            (36.62, 3),
            (41.38, 7),
            (41.5, 3),
            (41.62, 3),
            (47.5, 6),
        ],
        mult,
    );
    let mut p = slab([x, y, vec![0., 1.]], false)?;
    set_materials(
        &mut p,
        &[
            ("Beton", 1.15),
            ("Holz", 0.12),
            ("Dämmung", 0.029),
            ("Aluminium", 230.),
        ],
    );
    p.boundaries[2] = condition(20., 1. / 0.11, Kind::Indoor);
    p.boundaries[3] = condition(0., 1. / 0.06, Kind::Outdoor);
    for i in 0..p.cells.len() {
        let [x, y, _] = centers(&p, i);
        p.cells[i] = Some(if y > 0.0415 {
            0
        } else if x < 0.015 && y > 0.0365 {
            1
        } else if y < 0.0015 || x < 0.0015 || (x < 0.015 && y > 0.035 && y < 0.0365) {
            3
        } else {
            2
        });
    }
    let d = Domain::new(&p, false)?;
    let (t, faces) = d.steady_dry()?;
    let mut field = vec![f64::NAN; p.cells.len()];
    for (leaf, value) in d.leaves.iter().zip(t) {
        field[leaf.root] = value;
    }
    let heat = |id| faces.iter().filter(|x| x.0 == id).map(|x| x.2).sum::<f64>();
    let q = heat(2);
    let other = -heat(3);
    let mut points = vec![];
    let mut err = 0_f64;
    for (x, y, reference) in [
        (0., 47.5, 7.1),
        (0., 41.5, 7.9),
        (0., 36.5, 16.4),
        (0., 0., 16.8),
        (15., 41.5, 6.3),
        (15., 36.5, 16.3),
        (500., 47.5, 0.8),
        (500., 41.5, 0.8),
        (500., 0., 18.3),
    ] {
        let ix = p.axes[0]
            .iter()
            .position(|v| (v * 1000. - x).abs() < 1e-8)
            .unwrap();
        let iy = p.axes[1]
            .iter()
            .position(|v| (v * 1000. - y).abs() < 1e-8)
            .unwrap();
        let [nx, ny, _] = p.shape();
        // Reconstruct y-interface temperatures from the same
        // conductances as in the FV balance. At an adiabatic boundary
        // use the first adjacent value (even extension).
        let trace = |col| {
            let side = |row: usize| {
                let k = cell_index(p.shape(), [col, row, 0]);
                let lambda = p.materials[p.cells[k].unwrap()].lambda_dry;
                (
                    field[k],
                    2. * lambda / (p.axes[1][row + 1] - p.axes[1][row]),
                )
            };
            let (a, ga) = if iy == 0 {
                (20., p.boundaries[2].h)
            } else {
                side(iy - 1)
            };
            let (b, gb) = if iy == ny {
                (0., p.boundaries[3].h)
            } else {
                side(iy)
            };
            (a * ga + b * gb) / (ga + gb)
        };
        let t = if ix == 0 || ix == nx {
            trace(ix.min(nx - 1))
        } else {
            let l = p.axes[0][ix] - p.axes[0][ix - 1];
            let r = p.axes[0][ix + 1] - p.axes[0][ix];
            (r * trace(ix - 1) + l * trace(ix)) / (l + r)
        };
        ensure!(t.is_finite(), "Fehlender Punkt in A.2");
        err = err.max((t - reference).abs());
        points.push(json!({"xy_mm":[x,y],"temperature_c":t,"reference_c":reference}));
    }
    let dq = (q / 9.5 - 1.).abs().max((other / 9.5 - 1.).abs());
    Ok(
        json!({"active_cells":p.cells.len(),"points":points,"max_abs_error_k":err,"heat_in_w_m":q,"heat_out_w_m":other,"reference_w_m":9.5,"max_relative_error":dq,"passed":err<=0.1 && dq<=0.001 && (q-other).abs()<0.0001}),
    )
}
fn floors(mult: usize) -> Result<Value> {
    // Same physical corner as the published model. x,y are horizontal.
    // The free balcony edge at y=-700 mm is exposed, the cuts at
    // x=1200 mm and y=1200 mm are insulated, also through the slab.
    let xparts = [
        (0., 2),
        (50., 2),
        (170., 2),
        (200., 1),
        (212., 1),
        (400., 2),
        (1200., 4),
    ];
    let x = axis(-100., &xparts, mult);
    let mut yp = vec![(-100., 3)];
    yp.extend(xparts);
    let y = axis(-700., &yp, mult);
    let z = axis(
        0.,
        &[
            (800., 3),
            (988., 2),
            (1000., 1),
            (1150., 3),
            (1200., 2),
            (1212., 1),
            (1400., 2),
            (2150., 3),
        ],
        mult,
    );
    let mut p = slab([x, y, z], true)?;
    set_materials(
        &mut p,
        &[
            ("Innenschale", 0.7),
            ("Dämmung", 0.04),
            ("Außenschale", 1.),
            ("Decke", 2.5),
            ("Fußboden", 1.),
        ],
    );
    for i in 0..p.cells.len() {
        let [x, y, z] = centers(&p, i);
        let r = x.min(y);
        p.cells[i] = if x > 0.05 && z > 1. && z < 1.15 {
            Some(3)
        } else if y < -0.1 {
            None
        } else if r < 0. {
            Some(2)
        } else if r < 0.05 {
            Some(1)
        } else if r < 0.2 {
            Some(0)
        } else if z > 1.15 && z < 1.2 {
            Some(4)
        } else {
            None
        };
    }
    let sides = [
        condition(20., 5., Kind::Indoor),
        condition(15., 5., Kind::Indoor),
        condition(0., 20., Kind::Outdoor),
    ];
    let mut area = [0.; 3];
    for i in 0..p.cells.len() {
        if p.cells[i].is_none() {
            continue;
        }
        let [x, y, z] = centers(&p, i);
        let c = coordinates(p.shape(), i);
        for f in 0..6 {
            if !p.free(i, f) {
                continue;
            }
            // Adiabatic cut planes. Remaining boundaries enclose two
            // interior voids and the continuous outdoor region.
            if [1, 3, 4, 5].contains(&f) && p.adjacent(i, f).is_none() {
                continue;
            }
            let b = if x < 0. || y < 0. || f == 0 || f == 2 {
                2
            } else if z < 1.075 {
                0
            } else {
                1
            };
            let a = (0..3)
                .filter(|&j| j != f / 2)
                .map(|j| p.axes[j][c[j] + 1] - p.axes[j][c[j]])
                .product::<f64>();
            area[b] += a;
            p.overrides.insert(6 * i + f, sides[b].clone());
        }
    }
    let d = Domain::new(&p, false)?;
    let (_, faces) = d.steady_dry()?;
    let mut t = [f64::INFINITY; 3];
    let mut q = [0.; 3];
    for (id, surface, flux) in faces {
        let air = d.steady_boundary_air(id);
        let group = sides
            .iter()
            .position(|b| b.t == air)
            .ok_or_else(|| anyhow::anyhow!("Unbekannte Randbedingung in Fall 3"))?;
        t[group] = t[group].min(surface);
        q[group] += flux;
    }
    ensure!(
        t.iter().all(|v| v.is_finite()),
        "Fehlende Oberfläche in A.3"
    );
    let dt = (t[0] - 11.32).abs().max((t[1] - 11.11).abs());
    let dq = (q[0] / 46.09 - 1.)
        .abs()
        .max((q[1] / 13.89 - 1.).abs())
        .max((q[2] / 59.98 + 1.).abs());
    let balance = q.iter().sum::<f64>();
    Ok(
        json!({"active_cells":d.leaves.len(),"surface_area_m2":area,"min_c":t,"heat_in_w":q,
        "reference_min_c":[11.32,11.11,null],"reference_in_w":[46.09,13.89,-59.98],"max_abs_error_k":dt,"max_relative_error":dq,
        "net_w":balance,"passed":dt<=0.1 && dq<=0.01 && balance.abs()<0.001}),
    )
}

fn series<const N: usize>(
    name: &str,
    levels: [usize; N],
    f: fn(usize) -> Result<Value>,
) -> Result<Value> {
    let mut rows = vec![];
    for level in levels {
        let v = f(level).map_err(|e| anyhow::anyhow!("{name}, Stufe {level}: {e}"))?;
        eprintln!(
            "{name} · {level} · {} Zellen · ΔT {} K · Wärme {} · {}",
            v["active_cells"], v["max_abs_error_k"], v["max_relative_error"], v["passed"]
        );
        rows.push(v);
    }
    Ok(json!({"name":name,"passed":rows.last().unwrap()["passed"],"meshes":rows}))
}

pub fn all() -> Result<Value> {
    let mut cases = [
        series("A.1 · Quadratische Stütze", [4, 8, 16], square)?,
        series(
            "A.2 · Schichtbauteil mit Aluminiumprofil",
            [1, 2, 3, 4],
            composite,
        )?,
        series("A.3 · Gebäudeecke mit Decke", [1, 2, 3], floors)?,
        super::bridge()?,
    ];
    cases[3]["name"] = json!("A.4 · Stahlstab");
    Ok(
        json!({"scope":"Stationäre Wärmeleitung · Vergleich nach veröffentlichten Angaben zu EN ISO 10211:2017, Anhang A",
        "passed":cases.iter().all(|v|v["passed"]==true),"cases":cases}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn square_analytical_and_discrete() {
        assert!((square_exact(0.4, 0.4) - 5.).abs() < 1e-12);
        assert!(square(8).unwrap()["passed"] == true);
    }
}
