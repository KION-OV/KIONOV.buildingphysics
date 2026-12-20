//! Robust box-constrained fit of a local forward response. Measurements enter
//! only through explicitly masked and weighted block residuals supplied by the caller.
use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;
const N: usize = 12;
type Vec12 = [f64; N];

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Row {
    wall: usize,
    end: usize,
    channel: usize,
    censored: bool,
    weight: f64,
    r: f64,
    j: Vec12,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Study {
    rows: Vec<Row>,
    omit: usize,
}
fn cost(t: f64) -> f64 {
    if t.abs() <= 1.5 {
        0.5 * t * t
    } else {
        1.5 * (t.abs() - 0.75)
    }
}
fn penalty(i: usize) -> f64 {
    if i < 8 { 0.02 } else { 0.10 }
}
fn bound(i: usize, x: f64) -> f64 {
    x.clamp(if i == 3 { 0. } else { -1. }, 1.)
}
fn dot(a: Vec12, b: Vec12) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
fn residual(r: &Row, x: Vec12) -> f64 {
    let t = r.r + dot(x, r.j);
    if r.censored { t.min(0.) } else { t }
}
fn loss(rows: &[Row], x: Vec12) -> f64 {
    rows.iter()
        .map(|r| r.weight * cost(residual(r, x)))
        .sum::<f64>()
        + (0..N).map(|i| penalty(i) * x[i] * x[i]).sum::<f64>()
}
fn fit(mut study: Study, check_data: bool) -> Result<Value> {
    ensure!(study.omit <= 4, "Ungültige Auslassung");
    study.rows.retain(|r| r.wall != study.omit);
    let rows = &mut study.rows;
    let mut weights = [0.; 4];
    for r in rows.iter() {
        ensure!(
            (1..=4).contains(&r.wall)
                && r.channel < 13
                && r.weight > 0.
                && r.weight.is_finite()
                && r.j.iter().all(|v| v.is_finite())
                && r.r.is_finite()
                && (1..=744).contains(&r.end)
                && (!(6..=8).contains(&r.channel) || matches!(r.end, 164 | 405))
                && (!r.censored || matches!(r.channel, 4 | 5 | 12)),
            "Ungültiger Trainingsblock"
        );
        weights[r.wall - 1] += r.weight;
    }
    if check_data {
        for (i, w) in weights.iter().enumerate() {
            if i + 1 != study.omit {
                ensure!(
                    (w - 1.).abs() < 1e-8,
                    "Unvollständige Wandgewichte WA{}",
                    i + 1
                );
            }
        }
    }
    let sum: f64 = weights.iter().sum();
    ensure!(sum > 0., "Leere Messreihe");
    for r in rows.iter_mut() {
        r.weight /= sum;
    }
    let mut x = [0.; N];
    let mut gram = [[0.; N]; N];
    for r in rows.iter() {
        for i in 0..N {
            for j in 0..N {
                gram[i][j] += r.weight * r.j[i] * r.j[j];
            }
        }
    }
    let mut trace = vec![loss(rows, x)];
    let mut projected = 1.;
    for _ in 0..300 {
        let mut h = [[0.; N]; N];
        let mut g = [0.; N];
        for i in 0..N {
            h[i][i] = 2. * penalty(i);
            g[i] = h[i][i] * x[i];
        }
        for r in rows.iter() {
            let v = residual(r, x);
            if r.censored && v == 0. {
                continue;
            }
            let w = r.weight * (1.5 / v.abs().max(1.5));
            for i in 0..N {
                let b = w * r.j[i];
                g[i] += v * b;
                for j in 0..N {
                    h[i][j] += b * r.j[j];
                }
            }
        }
        projected = (0..N)
            .map(|i| (x[i] - bound(i, x[i] - g[i])).abs())
            .fold(0., f64::max);
        if projected < 1e-8 {
            break;
        }
        // Solve the strictly convex reweighted quadratic on the box. Never
        // clamp an unconstrained coupled solution after the fact.
        let mut dx = [0.; N];
        for _ in 0..1000 {
            let mut change = 0_f64;
            for i in 0..N {
                let next = bound(i, x[i] + dx[i] - (g[i] + dot(h[i], dx)) / h[i][i]) - x[i];
                change = change.max((dx[i] - next).abs());
                dx[i] = next;
            }
            if change < 1e-12 {
                break;
            }
        }
        let mut step = 1.;
        let previous = *trace.last().unwrap();
        loop {
            let y = std::array::from_fn(|i| bound(i, x[i] + step * dx[i]));
            let next = loss(rows, y);
            if next <= previous + 1e-14 {
                trace.push(next);
                x = y;
                break;
            }
            step *= 0.5;
            ensure!(step > 1e-9, "Kein Abstieg");
        }
    }
    ensure!(projected < 1e-7, "Projizierter Gradient {projected}");
    let sensitivities: Vec<_> = (0..N).map(|i| gram[i][i].sqrt()).collect();
    Ok(
        json!({"x":x,"initial":trace[0],"objective":trace.last(),"iterations":trace.len()-1,
        "max_projected_gradient":projected,"sensitivity_rms":sensitivities,"gram":gram,
        "rows":rows.len(),"weights":weights,"omit":study.omit}),
    )
}

pub fn solve(path: &Path) -> Result<Value> {
    fit(serde_json::from_slice(&std::fs::read(path)?)?, true)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn row(wall: usize, j: usize, r: f64) -> Row {
        let mut v = [0.; N];
        v[j] = 1.;
        Row {
            wall,
            channel: 4,
            end: 600,
            censored: false,
            weight: 1.,
            r,
            j: v,
        }
    }
    #[test]
    fn known_solution_and_omission() {
        let a = fit(
            Study {
                rows: vec![row(1, 0, -0.52), row(2, 0, 100.)],
                omit: 2,
            },
            false,
        )
        .unwrap();
        assert!((a["x"][0].as_f64().unwrap() - 0.5).abs() < 1e-9);
        assert!(a["objective"].as_f64().unwrap() < a["initial"].as_f64().unwrap());
    }
    #[test]
    fn bound_and_censor() {
        let mut r = row(1, 1, 1.);
        r.censored = true;
        let a = fit(
            Study {
                rows: vec![r, row(1, 3, 1.), row(1, 5, -10.)],
                omit: 0,
            },
            false,
        )
        .unwrap();
        assert_eq!(a["x"][1], 0.);
        assert_eq!(a["x"][3], 0.);
        assert_eq!(a["x"][5], 1.);
    }
    #[test]
    fn held_out_time_and_mass_not_admissible() {
        for (channel, end) in [(0, 745), (7, 744), (6, 748)] {
            let mut r = row(1, 0, 1.);
            r.channel = channel;
            r.end = end;
            assert!(
                fit(
                    Study {
                        rows: vec![r],
                        omit: 0
                    },
                    false
                )
                .is_err()
            );
        }
    }
}
