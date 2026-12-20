//! Support of a physical readout on the piecewise-constant numerical field.
//! This is an observation property. It is not a bound on the PDE error.
use super::{Domain, Project};
use crate::project::Probe;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Support {
    pub outside_bounds_by_axis: [Option<f64>; 3],
    pub outside_volume_fraction: Option<f64>,
    pub support_volume_m3: f64,
    pub largest_weight: f64,
    pub effective_count: f64,
}
pub(super) fn resolution(d: &Domain, q: &Probe, weights: &[(usize, f64)]) -> Value {
    json!(support(&d.leaves, q, weights))
}
pub(super) fn support(
    leaves: &[crate::tree::Leaf],
    q: &Probe,
    weights: &[(usize, f64)],
) -> Support {
    // w_i is |C_i ∩ Q|/|Q|, normalized on the selected material.
    // The test function acting on an exact field after cell averaging has
    // value w_i/|C_i| on C_i. Its mass outside Q (total variation distance
    // to the ideal normalized indicator) is Σ w_i(1-|C_i ∩ Q|/|C_i|).
    let finite = q.size.iter().all(|v| *v > 0.);
    let mut keep = 0.;
    let mut inside = [0.; 3];
    let mut support = 0.;
    let mut largest = 0.0_f64;
    let mut effective = 0.;
    for &(i, w) in weights {
        let l = leaves[i];
        let h = q.hit(l.lo, l.hi).expect("prepared cell intersects probe");
        support += l.volume();
        if finite {
            keep += w * (h.measure / l.volume()).clamp(0., 1.);
        }
        for (k, v) in inside.iter_mut().enumerate() {
            // The projections of a circular cross-section are its bounding
            // intervals. Do not sum axis fractions to get the 3D mismatch.
            let a = (q.xyz[k] - 0.5 * q.size[k]).max(l.lo[k]);
            let b = (q.xyz[k] + 0.5 * q.size[k]).min(l.hi[k]);
            *v += w * ((b - a) / l.width(k)).clamp(0., 1.);
        }
        effective += w * w;
        largest = largest.max(w);
    }
    let leak = |x: f64| {
        if x > 1. - 1e-12 {
            0.
        } else {
            (1. - x).clamp(0., 1.)
        }
    };
    let axis: [Option<f64>; 3] = std::array::from_fn(|k| (q.size[k] > 0.).then(|| leak(inside[k])));
    Support {
        outside_bounds_by_axis: axis,
        outside_volume_fraction: finite.then(|| leak(keep)),
        support_volume_m3: support,
        largest_weight: largest,
        effective_count: 1. / effective,
    }
}

fn write_cells(d: &Domain, mut w: impl Write) -> Result<()> {
    writeln!(
        w,
        "cell,root,material,level,x0_m,y0_m,z0_m,x1_m,y1_m,z1_m,volume_m3"
    )?;
    for (i, (c, l)) in d.cells.iter().zip(&d.leaves).enumerate() {
        writeln!(
            w,
            "{i},{},{},{},{},{},{},{},{},{},{}",
            l.root,
            c.material,
            l.level,
            l.lo[0],
            l.lo[1],
            l.lo[2],
            l.hi[0],
            l.hi[1],
            l.hi[2],
            l.volume()
        )?;
    }
    w.flush()?;
    Ok(())
}
pub fn mesh_cells_csv(p: &Project, path: &Path) -> Result<()> {
    let d = Domain::new(p, false)?;
    let f = std::fs::File::create_new(path)
        .with_context(|| format!("{} lässt sich nicht neu anlegen", path.display()))?;
    write_cells(&d, std::io::BufWriter::new(f))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Boundary, Kind};
    use crate::solver::mesh_audit;
    fn grid() -> Result<Project> {
        let mut p = Project::demo()?;
        p.is_3d = true;
        p.layers.clear();
        p.axes = [vec![0., 0.1, 0.3], vec![0., 0.2], vec![0., 0.2]];
        p.cells = vec![Some(0), Some(0)];
        p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
        p.probes = vec![Probe {
            name: "M".into(),
            material: Some(0),
            xyz: [0.1; 3],
            size: [0.10, 0.08, 0.08],
            cylinder_axis: None,
        }];
        Ok(p)
    }
    fn close(val: &Value, y: f64) {
        assert!((val.as_f64().unwrap() - y).abs() < 2e-12, "{val} vs {y}");
    }
    fn metric(p: &Project) -> Result<Value> {
        Ok(mesh_audit(p)?["probes"][0]["resolution"].clone())
    }

    #[test]
    fn exact_support_and_cylindrical_area() -> Result<()> {
        let mut p = grid()?;
        let m = metric(&p)?;
        close(&m["outside_bounds_by_axis"][0], 0.625);
        close(&m["outside_bounds_by_axis"][1], 0.6);
        close(&m["outside_volume_fraction"], 1. - 0.375 * 0.4 * 0.4);
        close(&m["support_volume_m3"], 0.012);
        close(&m["largest_weight"], 0.5);
        close(&m["effective_count"], 2.);
        let aligned = p.align_gauges()?;
        close(&metric(&aligned)?["outside_volume_fraction"], 0.);
        p.probes[0].cylinder_axis = Some(0);
        let c = metric(&p)?;
        close(
            &c["outside_volume_fraction"],
            1. - 0.375 * 0.4 * 0.4 * std::f64::consts::FRAC_PI_4,
        );
        close(
            &metric(&p.align_gauges()?)?["outside_volume_fraction"],
            1. - std::f64::consts::FRAC_PI_4,
        );
        p.probes[0].cylinder_axis = None;
        p.probes[0].size[2] = 0.;
        let v = metric(&p)?;
        assert!(v["outside_volume_fraction"].is_null() && v["outside_bounds_by_axis"][2].is_null());
        Ok(())
    }

    #[test]
    fn exported_leaf_mesh_includes_local_cells_only() -> Result<()> {
        let mut p = grid()?;
        p.refinement_axes = [true, false, false];
        p.zones = vec![crate::tree::Zone {
            lo: [0.; 3],
            hi: [0.1; 3],
            depth: 1,
        }];
        let d = Domain::new(&p, false)?;
        let mut csv = Vec::new();
        write_cells(&d, &mut csv)?;
        let csv = String::from_utf8(csv)?;
        let rows: Vec<Vec<_>> = csv
            .lines()
            .skip(1)
            .map(|s| s.split(',').collect())
            .collect();
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.len() == 11 && r[2] == "0"));
        let sum: f64 = rows.iter().map(|r| r[10].parse::<f64>().unwrap()).sum();
        assert!((sum - 0.012).abs() < 1e-14);
        assert_eq!(
            rows.iter().filter(|r| r[1] == "0" && r[3] == "1").count(),
            2
        );
        Ok(())
    }
}
