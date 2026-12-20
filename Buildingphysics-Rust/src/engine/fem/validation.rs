//! Independent, reproducible checks for the two stationary 2D reference
//! problems. Passing them validates these numerical comparisons only.
use super::*;
use Side::*;

pub(super) fn area(name: &str, x: [f64; 2], y: [f64; 2], lambda: f64) -> Region {
    Region {
        id: name.into(),
        below: None,
        a: [x[0], y[0]],
        b: [x[1], y[1]],
        lambda,
    }
}

pub(super) fn slab(width: f64, height: f64, inside_r: f64, outside_r: f64) -> Section {
    let mut q = Section {
        inside_c: 20.,
        outside_c: 0.,
        soil_c: None,
        regions: vec![],
        edges: vec![],
    };
    for (a, b, side, r) in [
        ([0., 0.], [width, 0.], Inside, inside_r),
        ([0., height], [width, height], Outside, outside_r),
        ([0., 0.], [0., height], Adiabatic, 0.),
        ([width, 0.], [width, height], Adiabatic, 0.),
    ] {
        q.edges.push(Boundary { a, b, side, r });
    }
    q
}

#[derive(Serialize, Debug)]
pub struct Reading {
    pub id: String,
    pub point_m: Point,
    pub c: f64,
    pub reference_c: f64,
}

#[derive(Serialize, Debug)]
pub struct Check {
    pub column: Vec<Reading>,
    pub max_fourier_k: f64,
    pub max_column_k: f64,
    pub wall: Vec<Reading>,
    pub max_wall_k: f64,
    pub wall_reference_w_m: f64,
    pub max_flow_delta_w_m: f64,
    pub wall_mesh: Comparison,
    pub passed: bool,
    pub reference: &'static str,
}

fn insulated_wall() -> Section {
    let mut q = slab(0.5, 0.0475, 0.06, 0.11);
    q.edges[0].side = Outside;
    q.edges[1].side = Inside;
    q.regions = vec![
        area("concrete", [0., 0.5], [0., 0.006], 1.15),
        area("timber", [0., 0.015], [0.006, 0.011], 0.12),
        area("insulation", [0.015, 0.5], [0.006, 0.0125], 0.029),
        area("aluminium", [0., 0.015], [0.011, 0.0125], 230.),
        area("aluminium", [0., 0.0015], [0.0125, 0.046], 230.),
        area("insulation", [0.0015, 0.5], [0.0125, 0.046], 0.029),
        area("aluminium", [0., 0.5], [0.046, 0.0475], 230.),
    ];
    q
}
pub fn verify(stop: &Cancel) -> Result<Check> {
    let mut column = Vec::new();
    let mut q = slab(0.5, 1., 0., 0.);
    q.edges[2].side = Outside;
    q.regions.push(area("column", [0., 0.5], [0., 1.], 1.));
    let field = q.solve(0.03125, 2, stop)?;
    ensure!(field.summary.flux.is_none(), "FEM · ΔT");
    let mut worst = 0f64;
    let mut rounded = 0f64;
    for j in 1..8 {
        for i in 1..=4 {
            let (x, y) = (i as f64 / 8., j as f64 / 8.);
            // Fourier solution on the whole square, restricted to one half.
            let exact = (1..200)
                .step_by(2)
                .map(|k| {
                    let a = std::f64::consts::PI * k as f64;
                    let ratio = (-a * y).exp() * (-2. * a * (1. - y)).exp_m1() / (-2. * a).exp_m1();
                    80. / a * (a * x).sin() * ratio
                })
                .sum::<f64>();
            let result = field.sample([x, y]).context("FEM · C.1")?;
            let reference = (exact * 10.).round() / 10.;
            column.push(Reading {
                id: format!("{i}/{j}"),
                point_m: [x, y],
                c: result,
                reference_c: reference,
            });
            worst = worst.max((result - exact).abs());
            rounded = rounded.max((result - reference).abs());
        }
    }
    let mut wall = Vec::new();
    let (diff, fine) = insulated_wall().refine(0.004, 4, stop)?;
    let mut max_error = 0f64;
    for (label, p, t) in [
        ("A", [0., 0.], 7.1),
        ("B", [0.5, 0.], 0.8),
        ("C", [0., 0.006], 7.9),
        ("D", [0.015, 0.006], 6.3),
        ("E", [0.5, 0.006], 0.8),
        ("F", [0., 0.011], 16.4),
        ("G", [0.015, 0.011], 16.3),
        ("H", [0., 0.0475], 16.8),
        ("I", [0.5, 0.0475], 18.3),
    ] {
        let v = fine.sample(p).context("FEM · C.2")?;
        wall.push(Reading {
            id: label.into(),
            point_m: p,
            c: v,
            reference_c: t,
        });
        max_error = max_error.max((v - t).abs());
    }
    let flow = fine.summary.flux.context("FEM · W/m")?;
    let max_flow = (flow.in_w_m - 9.5).abs().max((flow.out_w_m - 9.5).abs());
    let passed =
        worst <= 0.1 && rounded <= 0.1 && max_error <= 0.1 && max_flow <= 0.1 && diff.converged;
    Ok(Check {
        column,
        max_fourier_k: worst,
        max_column_k: rounded,
        wall,
        max_wall_k: max_error,
        wall_reference_w_m: 9.5,
        max_flow_delta_w_m: max_flow,
        wall_mesh: diff,
        passed,
        reference: "https://holzbauphysik.de/media/waerme/pdf/pruefreferenzfaelle_en_iso_10211_2018.pdf",
    })
}
