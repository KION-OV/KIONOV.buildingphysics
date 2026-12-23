//! Stationary conduction on a conforming triangulation of a section.
//! The construction grid is rectilinear, with optional mapping to
//! a physical pitched roof section before assembly. Coordinates are in metres,
//! fluxes per metre of joint. All outer segments, including the cut-off planes,
//! must be specified explicitly.
use super::Cancel;
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

mod mesh;
mod plane;
pub use plane::RoofPlane;
mod system;
#[cfg(test)]
mod tests;
pub mod validation;

pub type Point = [f64; 2];

/// Length in the bounded section grid or its direction triangle. Use the same
/// binary64 operations on every target. System hypot implementations can
/// differ by one ulp, changing the film conductance and the CG stopping step.
/// The grid is limited to ±100 m and RoofPlane rejects extreme gradients.
#[inline]
pub(crate) fn section_length(dx: f64, dy: f64) -> f64 {
    (dx * dx + dy * dy).sqrt()
}

/// Replacement material below the diagonal from a to b of a rectangle.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub id: String,
    pub lambda: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Region {
    /// The upper left triangle (both triangles when `below` is absent).
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below: Option<Material>,
    pub a: Point,
    pub b: Point,
    pub lambda: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Inside,
    Outside,
    /// Remote horizontal soil cut. Insulated in a heat-loss calculation.
    Soil,
    Adiabatic,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boundary {
    pub a: Point,
    pub b: Point,
    pub side: Side,
    /// Surface resistance, m²K/W. A zero value on an air side prescribes
    /// the surface temperature itself (analytical temperature tests).
    pub r: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub inside_c: f64,
    pub outside_c: f64,
    /// Auxiliary soil temperature only for the surface calculation. Without
    /// it the soil cut has zero normal flux and must have zero film resistance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soil_c: Option<f64>,
    pub regions: Vec<Region>,
    pub edges: Vec<Boundary>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Surface {
    pub at: Point,
    pub c: f64,
    pub factor: f64,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Flux {
    pub in_w_m: f64,
    /// Total outward heat flow through all external boundaries.
    pub out_w_m: f64,
    /// Signed contribution of the prescribed lower soil boundary. Heat
    /// entering through it is negative, e.g. in the coldest month.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soil_w_m: Option<f64>,
    pub imbalance: f64,
    pub l2d_w_mk: f64,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Summary {
    pub nodes: usize,
    pub elements: usize,
    pub iterations: usize,
    pub residual: f64,
    pub surface: Surface,
    /// Deliberately absent for fixed-temperature boundary tests. A jump
    /// between adjacent prescribed sides can make the exact flux singular.
    pub flux: Option<Flux>,
}

#[derive(Debug)]
pub struct Field {
    pub summary: Summary,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// Row-major temperature array, increasing local x first. Points outside
    /// the section are unused, including those in re-entrant cutouts.
    pub c: Vec<f64>,
    /// Material indices per rectangle (width x.len()-1). Zero denotes void.
    pub material: Vec<u16>,
    /// x and y describe the construction grid. point() gives physical coordinates.
    plane: Option<RoofPlane>,
}

impl Field {
    pub fn point(&self, x: usize, y: usize) -> Point {
        let p = [self.x[x], self.y[y]];
        self.plane.map_or(p, |map| map.point(p))
    }
    fn lower(axis: &[f64], p: f64) -> Option<usize> {
        if !p.is_finite() || p < axis[0] - 1e-10 || p > axis.last()? + 1e-10 {
            return None;
        }
        Some(
            axis.partition_point(|&z| z <= p + 1e-10)
                .saturating_sub(1)
                .min(axis.len() - 2),
        )
    }
    /// Linear interpolation on the same pair of P1 triangles used in assembly.
    pub fn sample(&self, p: Point) -> Option<f64> {
        if let Some(plane) = self.plane {
            return self.physical_sample(plane, p);
        }
        let x = Self::lower(&self.x, p[0])?;
        let y = Self::lower(&self.y, p[1])?;
        let n = self.x.len();
        for j in (y.saturating_sub(1)..=y).rev() {
            for i in (x.saturating_sub(1)..=x).rev() {
                if self.material[j * (n - 1) + i] == 0
                    || p[0] > self.x[i + 1] + 1e-10
                    || p[1] > self.y[j + 1] + 1e-10
                {
                    continue;
                }
                let u = ((p[0] - self.x[i]) / (self.x[i + 1] - self.x[i])).clamp(0., 1.);
                let v = ((p[1] - self.y[j]) / (self.y[j + 1] - self.y[j])).clamp(0., 1.);
                let k = n * j + i;
                let corner = self.c[k] * (1. - u.max(v)) + self.c[k + n + 1] * u.min(v);
                return Some(
                    corner
                        + if u >= v {
                            self.c[k + 1] * (u - v)
                        } else {
                            self.c[k + n] * (v - u)
                        },
                );
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Comparison {
    pub coarse: Summary,
    pub fine: Summary,
    pub flow_delta: Option<f64>,
    pub factor_delta: f64,
    pub surface_delta_k: f64,
    pub converged: bool,
}

impl Comparison {
    fn new(coarse: Summary, fine: Summary) -> Self {
        let factor_delta = (fine.surface.factor - coarse.surface.factor).abs();
        let surface_delta_k = (fine.surface.c - coarse.surface.c).abs();
        let flow_delta = coarse
            .flux
            .zip(fine.flux)
            .map(|(a, b)| (a.l2d_w_mk / b.l2d_w_mk - 1.).abs());
        let converged = flow_delta.is_some_and(|d| d <= 0.01)
            && coarse.flux.is_some_and(|q| q.imbalance <= 0.0001)
            && fine.flux.is_some_and(|q| q.imbalance <= 0.0001)
            && factor_delta <= 0.005
            && surface_delta_k <= 0.1
            && fine.elements >= 2 * coarse.elements;
        Self {
            coarse,
            fine,
            flow_delta,
            factor_delta,
            surface_delta_k,
            converged,
        }
    }
}

impl Section {
    pub fn solve(&self, step: f64, split: usize, stop: &Cancel) -> Result<Field> {
        stop.check()?;
        let mesh = mesh::Mesh::make(self, step, split, stop)?;
        mesh.solve(self, None, stop)
    }
    /// Halve the construction-grid step in both directions. A failed
    /// convergence check is returned explicitly for the UI and the report.
    pub fn refine(
        &self,
        step: f64,
        max_split: usize,
        stop: &Cancel,
    ) -> Result<(Comparison, Field)> {
        self.refine_in(None, step, max_split, stop)
    }
    pub fn refine_in(
        &self,
        plane: Option<RoofPlane>,
        step: f64,
        max_split: usize,
        stop: &Cancel,
    ) -> Result<(Comparison, Field)> {
        stop.check()?;
        if let Some(map) = plane {
            map.check(self)?;
        }
        let solve = |split| match plane {
            Some(_) => mesh::Mesh::make(self, step, split, stop)?.solve(self, plane, stop),
            None => self.solve(step, split, stop),
        };
        ensure!(
            matches!(max_split, 2 | 4 | 8),
            "FEM · Verfeinerung / Raffinamento"
        );
        let mut coarse = solve(1)?.summary;
        let mut split = 2;
        loop {
            let field = solve(split)?;
            let comparison = Comparison::new(coarse, field.summary);
            if comparison.converged || split >= max_split {
                return Ok((comparison, field));
            }
            coarse = field.summary;
            split *= 2;
        }
    }
}
