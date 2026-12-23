//! Physical section normal to a straight roof/wall junction. In the
//! construction grid the wall occupies [0,w] × [0,h], the roof lies
//! above it. The outer wall is plumb in the section, the outer fascia
//! is flush. The remote cuts are normal to each laminate's centre line.
//! Only the nodes are mapped. Each physical element is a straight P1
//! triangle, including those next to the indoor corner.
use super::*;

#[cfg(test)]
#[path = "plane_tests.rs"]
mod plane_tests;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct RoofPlane {
    wall_m: f64,
    roof_m: f64,
    wall_height_m: f64,
    roof_run_m: f64,
    gradient: f64,
    #[serde(skip)]
    cos: f64,
    #[serde(skip)]
    sin: f64,
}

impl RoofPlane {
    /// Gradient along the inward direction in the section, not necessarily
    /// the building's roof pitch. Both reaches are minimum cut distances.
    pub fn new(
        wall_m: f64,
        roof_m: f64,
        wall_reach: f64,
        roof_reach: f64,
        gradient: f64,
    ) -> Result<Self> {
        let msg = "FEM · Dachquerschnitt prüfen / Verificare la sezione del tetto";
        ensure!(
            [wall_m, roof_m, wall_reach, roof_reach]
                .iter()
                .all(|d| d.is_finite() && *d > 1e-7)
                && gradient.is_finite(),
            "{msg}"
        );
        let cos = 1. / section_length(gradient, 1.);
        let sin = gradient * cos;
        // Keep even the short side of each arm beyond its requested cut.
        let wall_height_m = wall_reach + wall_m * gradient.max(0.);
        let roof_run_m = roof_reach + roof_m * gradient.max(0.);
        ensure!(
            cos > 1e-6
                && wall_height_m.is_finite()
                && roof_run_m.is_finite()
                && wall_height_m - wall_m * gradient > 1e-7
                && roof_run_m * cos - roof_m * sin > 1e-7,
            "{msg}"
        );
        let result = Self {
            wall_m,
            roof_m,
            wall_height_m,
            roof_run_m,
            gradient,
            cos,
            sin,
        };
        ensure!(
            result.exterior().iter().all(|x| x.is_finite() && *x > 0.),
            "{msg}"
        );
        Ok(result)
    }

    pub fn reaches(self) -> [f64; 2] {
        [self.wall_height_m, self.roof_run_m]
    }

    /// Lengths measured on the exterior surface, from the two cuts
    /// to the intersection of the wall and roof exterior planes.
    pub fn exterior(self) -> [f64; 2] {
        [
            self.wall_height_m - self.wall_m * self.gradient + self.roof_m / self.cos,
            self.roof_run_m + self.wall_m / self.cos - self.roof_m * self.gradient,
        ]
    }

    pub fn point(self, [u, v]: Point) -> Point {
        let h = self.wall_height_m;
        let w = self.wall_m;
        // At the underside the axis may have been reconstructed by
        // subtraction. Beyond the wall no node belongs to the wall arm.
        if v < h && u <= w + 1e-10 {
            return [u, v * (1. + (u - w) * self.gradient / h)];
        }
        let d = v - h;
        let x = if u <= w {
            u
        } else {
            w + (u - w) * (self.cos - d * self.sin / self.roof_run_m)
        };
        [x, h + (x - w) * self.gradient + d / self.cos]
    }

    /// The grid lines bound straight-sided cells even though their
    /// interiors are bilinear. Use the inverse only to find the cell.
    fn local(self, [x, y]: Point) -> Option<Point> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let h = self.wall_height_m;
        let w = self.wall_m;
        let d = (y - h - (x - w) * self.gradient) * self.cos;
        if d < -1e-10 {
            if x > w + 1e-10 || x < -1e-10 {
                return None;
            }
            return Some([x, y * h / (h + (x - w) * self.gradient)]);
        }
        if d > self.roof_m + 1e-10 {
            return None;
        }
        let u = if x <= w {
            x
        } else {
            w + (x - w) / (self.cos - d * self.sin / self.roof_run_m)
        };
        Some([u, h + d])
    }

    pub(super) fn check(self, q: &Section) -> Result<()> {
        let [w, h] = [self.wall_m, self.wall_height_m];
        let (x2, y2) = (w + self.roof_run_m, h + self.roof_m);
        let same = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let ok = |[x, y]: Point| x >= -1e-10 && y >= -1e-10 && x <= x2 + 1e-10 && y <= y2 + 1e-10;
        // Restrict this mapping to a full, flush roof over one wall.
        // Holes and material overlaps are additionally checked by Mesh.
        let mut area = 0.;
        for r in &q.regions {
            let [a, b] = r.a;
            let [c, d] = r.b;
            ensure!(
                ok(r.a)
                    && ok(r.b)
                    && r.below.is_none()
                    && ((same(b, 0.) && same(d, h) && c <= w + 1e-10)
                        || (same(a, 0.) && same(c, x2) && b >= h - 1e-10)),
                "FEM · Schichtverlauf / Andamento degli strati"
            );
            area += (c - a) * (d - b);
        }
        ensure!(
            q.soil_c.is_none() && same(area, w * h + x2 * self.roof_m),
            "FEM · Dachfläche / Superficie del tetto"
        );
        Ok(())
    }
}

fn cross(a: Point, b: Point, c: Point) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

impl Field {
    pub(super) fn physical_sample(&self, plane: RoofPlane, p: Point) -> Option<f64> {
        let local = plane.local(p)?;
        let x = Self::lower(&self.x, local[0])?;
        let y = Self::lower(&self.y, local[1])?;
        let n = self.x.len();
        for j in (y.saturating_sub(1)..=y).rev() {
            for i in (x.saturating_sub(1)..=x).rev() {
                if self.material[j * (n - 1) + i] == 0 {
                    continue;
                }
                let a = self.point(i, j);
                let d = self.point(i + 1, j + 1);
                let k = j * n + i;
                for (b, key) in [(self.point(i + 1, j), k + 1), (self.point(i, j + 1), k + n)] {
                    let det = cross(a, b, d);
                    let u = cross(p, b, d) / det;
                    let v = cross(a, p, d) / det;
                    let w = 1. - u - v;
                    if [u, v, w].iter().all(|&z| z >= -1e-8 && z <= 1. + 1e-8) {
                        return Some(u * self.c[k] + v * self.c[key] + w * self.c[k + n + 1]);
                    }
                }
            }
        }
        None
    }
}
