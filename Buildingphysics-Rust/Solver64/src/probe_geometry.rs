//! Exact weights for an axis-aligned drilled cylindrical specimen.
//! The numerical state is piecewise constant in each finite volume.
//! Integrate its support, not a circle sampled at the cell centres.
use crate::project::{Probe, Project};
use anyhow::{Result, ensure};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default)]
struct Moments {
    area: f64,
    first_x: f64,
    first_y: f64,
}

/// Height of a unit semicircle, factored near the tangent.
fn height(x: f64) -> f64 {
    ((1. - x) * (1. + x)).max(0.).sqrt()
}

/// Intersect a first-quadrant rectangle with the unit disk.
/// From left to right there is a full strip, a circular segment, or neither.
fn quadrant(x0: f64, x1: f64, y0: f64, y1: f64) -> Moments {
    let l = x0.max(0.);
    let u = x1.min(1.);
    let b = y0.max(0.);
    let t = y1.min(1.);
    if l >= u || b >= t || l >= height(b) {
        return Moments::default();
    }
    let mut m = Moments::default();
    let cut = height(t).clamp(l, u);
    if cut > l {
        m.area = (cut - l) * (t - b);
        m.first_x = m.area * 0.5 * (cut + l);
        m.first_y = m.area * 0.5 * (t + b);
    }
    let right = u.min(height(b));
    if right > cut {
        let u = right;
        let l = cut;
        let h0 = height(l);
        let h1 = height(u);
        let d = u - l;
        // x=sin(a), h=cos(a). Compute the sector angle by atan2
        // and avoid a subtraction of nearly equal inverse sines.
        let delta = (u * h0 - l * h1).atan2(l * u + h0 * h1);
        let a = 0.5 * (delta + u * h1 - l * h0) - b * d;
        let a = a.clamp(0., d * (t - b));
        let m_x = (h0 - h1) * (h0 * h0 + h0 * h1 + h1 * h1) / 3. - b * 0.5 * d * (u + l);
        let m_y = 0.5 * d * ((1. - b) * (1. + b) - (l * l + l * u + u * u) / 3.);
        m.area += a;
        m.first_x += m_x.clamp(l * a, u * a);
        m.first_y += m_y.clamp(b * a, t * a);
    }
    m
}
fn disk(lo: [f64; 2], hi: [f64; 2]) -> Moments {
    let mut out = Moments::default();
    for sx in [-1., 1.] {
        let (x0, x1) = if sx > 0. {
            (lo[0], hi[0])
        } else {
            (-hi[0], -lo[0])
        };
        for sy in [-1., 1.] {
            let (y0, y1) = if sy > 0. {
                (lo[1], hi[1])
            } else {
                (-hi[1], -lo[1])
            };
            let m = quadrant(x0, x1, y0, y1);
            out.area += m.area;
            out.first_x += sx * m.first_x;
            out.first_y += sy * m.first_y;
        }
    }
    out
}
pub(crate) struct Hit {
    pub measure: f64,
    pub centre: [f64; 3],
}
impl Probe {
    pub fn check_shape(&self) -> Result<()> {
        if let Some(axis) = self.cylinder_axis {
            ensure!(
                axis < 3,
                "Messstelle {} braucht eine Bohrungsachse X, Y oder Z",
                self.name
            );
            ensure!(
                self.size
                    .iter()
                    .all(|s| s.is_finite() && *s >= 1.0e-6 && *s <= 100.)
                    && self.xyz.iter().all(|x| x.is_finite()),
                "Bohrkern {} braucht positive Abmessungen von mindestens 0,001 mm",
                self.name
            );
            let d = self.size[(axis + 1) % 3];
            ensure!(
                (d - self.size[(axis + 2) % 3]).abs() <= 1.0e-10 * d,
                "Bohrkern {} braucht zwei gleiche Durchmesser quer zur Bohrung",
                self.name
            );
        }
        Ok(())
    }
    pub fn full_measure(&self) -> f64 {
        if let Some(axis) = self.cylinder_axis {
            self.size[axis] * PI * (0.5 * self.size[(axis + 1) % 3]).powi(2)
        } else {
            self.size.iter().filter(|v| **v > 0.).product()
        }
    }
    pub fn hit(&self, lo: [f64; 3], hi: [f64; 3]) -> Option<Hit> {
        let mut h = Hit {
            measure: 1.,
            centre: self.xyz,
        };
        let mut low = [0.; 3];
        let mut high = [0.; 3];
        for i in 0..3 {
            let x = self.xyz[i];
            let half = 0.5 * self.size[i];
            if half == 0. {
                if !(lo[i]..hi[i]).contains(&x) {
                    return None;
                }
            } else {
                low[i] = lo[i].max(x - half);
                high[i] = hi[i].min(x + half);
                if low[i] >= high[i] {
                    return None;
                }
                h.measure *= high[i] - low[i];
                h.centre[i] = 0.5 * (high[i] + low[i]);
            }
        }
        if let Some(axis) = self.cylinder_axis {
            let (j, k) = ((axis + 1) % 3, (axis + 2) % 3);
            let r = 0.5 * self.size[j];
            let normalize = |x: [f64; 3]| [j, k].map(|i| (x[i] - self.xyz[i]) / r);
            let m = disk(normalize(low), normalize(high));
            if m.area <= 0. {
                return None;
            }
            h.measure = m.area * r * r * (high[axis] - low[axis]);
            h.centre[j] = self.xyz[j] + r * m.first_x / m.area;
            h.centre[k] = self.xyz[k] + r * m.first_y / m.area;
        }
        Some(h)
    }
    pub fn moisture_dry_pct(&self, p: &Project, w: f64) -> Option<f64> {
        let m = p.materials.get(self.material?)?;
        (m.air_gap.is_none() && m.density > 0.).then(|| 100. * w / m.density)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn close(q: f64, z: f64) {
        assert!((q - z).abs() < 2.0e-12, "{q} vs {z}");
    }
    #[test]
    fn exact_circular_caps_and_centres() {
        let m = disk([-2.; 2], [2.; 2]);
        close(m.area, PI);
        close(m.first_x, 0.);
        close(m.first_y, 0.);
        let m = disk([0.; 2], [2.; 2]);
        close(m.area, 0.25 * PI);
        close(m.first_x, 1. / 3.);
        close(m.first_y, 1. / 3.);
        let x = 0.4_f64;
        let s = disk([x, -1.], [1., 1.]);
        close(s.area, x.acos() - x * height(x));
        close(s.first_x, 2. / 3. * height(x).powi(3));
        close(s.first_y, 0.);
        let m = disk([0.6, 0.8], [1., 1.]);
        close(m.area, 0.);
        let q = disk([0.2, 0.05], [0.8, 0.9]);
        let r = disk([-0.9, 0.2], [-0.05, 0.8]);
        close(q.area, r.area);
        close(q.first_x, r.first_y);
        close(q.first_y, -r.first_x);
    }
    #[test]
    fn reconstruct_cylinders_on_irregular_grids() -> Result<()> {
        for axis in 0..3 {
            let mut size = [0.08; 3];
            size[axis] = 0.1;
            let probe = Probe {
                name: "Kern".into(),
                xyz: [0.298, 0.795, 0.215],
                size,
                cylinder_axis: Some(axis),
                material: Some(0),
            };
            probe.check_shape()?;
            let grid = [
                -0.1, -0.05, -0.042, -0.04, -0.03993, -0.030, -0.011, 0.008, 0.0163, 0.017, 0.037,
                0.082,
            ];
            let mut vol = 0.;
            let mut first = [0.; 3];
            for x in grid.windows(2) {
                for y in grid.windows(2) {
                    for z in grid.windows(2) {
                        let q = [x, y, z];
                        let point = |s: usize| std::array::from_fn(|i| probe.xyz[i] + q[i][s]);
                        let (lo, hi) = (point(0), point(1));
                        if let Some(h) = probe.hit(lo, hi) {
                            assert!(h.measure > 0.);
                            vol += h.measure;
                            for i in 0..3 {
                                assert!(
                                    h.centre[i] >= lo[i] - 1.0e-13
                                        && h.centre[i] <= hi[i] + 1.0e-13
                                );
                                first[i] += h.measure * h.centre[i];
                            }
                        }
                    }
                }
            }
            close(vol / probe.full_measure(), 1.);
            for i in 0..3 {
                close(first[i] / vol, probe.xyz[i]);
            }
        }
        Ok(())
    }
    #[test]
    fn incomplete_core_is_rejected_and_partial_cells_are_weighted() -> Result<()> {
        let mut p = Project::demo()?;
        p.is_3d = true;
        p.layers.clear();
        p.cells = vec![Some(0), Some(0)];
        p.axes = [vec![0., 0.1], vec![0., 0.06, 0.1], vec![0., 0.1]];
        p.probes = vec![Probe {
            name: "Kern".into(),
            xyz: [0.05; 3],
            size: [0.10, 0.08, 0.08],
            cylinder_axis: Some(0),
            material: Some(0),
        }];
        let q = &p.probes[0];
        let d = p.materials[0].density;
        close(q.moisture_dry_pct(&p, 0.23 * d).unwrap(), 23.);
        let r = crate::solver::mesh_audit(&p)?;
        let a = &r["probes"][0];
        close(a["covered_fraction"].as_f64().unwrap(), 1.);
        let cap = (0.25_f64.acos() - 0.25 * height(0.25)) / PI;
        let bias = 30. * (1. - cap) + 80. * cap - 50.;
        close(a["centroid_error_mm"][1].as_f64().unwrap(), bias);
        for k in 0..3 {
            close(a["overlap_centroid_mm"][k].as_f64().unwrap(), 50.);
        }
        p.cells[0] = Some(1);
        assert!(crate::solver::mesh_audit(&p).is_err());
        p.cells[0] = Some(0);
        p.probes[0].xyz[2] = 0.029;
        assert!(crate::solver::mesh_audit(&p).is_err());
        p.probes[0].size[2] = 0.07;
        assert!(p.validate().is_err());
        p.probes[0].cylinder_axis = Some(4);
        assert!(p.validate().is_err());
        Ok(())
    }
}
