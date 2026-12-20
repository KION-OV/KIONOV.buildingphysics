//! Explicit surface-to-surface exchange across an IR-transparent air layer.
//!
//! Each projected overlap is a parallel-plate model (view factor one).
//! This deliberately does not pretend to trace oblique rays around corners.
//! Both massless nodes solve water and total energy together. There is no
//! radiative storage or emission in the intervening gas.
use super::{Cell, Domain, Link, Local, MEGA, exchange::Node, subface::Patch};
use crate::{linear::Rows, project::Project, tree::Leaf};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const SIGMA: f64 = 5.670374419e-8;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Coverage {
    /// Projected areas, each pair counted once.
    pub paired_m2: f64,
    pub pairs: usize,
    /// Sum over both sides of unmatched solid-gas interfaces.
    pub unmatched_m2: f64,
    pub longest_cells: usize,
}
#[derive(Clone, Copy)]
struct Window {
    lo: [f64; 3],
    hi: [f64; 3],
}
impl Window {
    fn intersect(self, c: &Leaf, axis: usize) -> Option<Self> {
        let mut v = self;
        for i in 0..3 {
            if i == axis {
                continue;
            }
            v.lo[i] = v.lo[i].max(c.lo[i]);
            v.hi[i] = v.hi[i].min(c.hi[i]);
            if v.hi[i] <= v.lo[i] {
                return None;
            }
        }
        Some(v)
    }
    fn area(self, axis: usize) -> f64 {
        (0..3)
            .filter(|i| *i != axis)
            .map(|i| self.hi[i] - self.lo[i])
            .product()
    }
}
struct Pair {
    ends: [usize; 2],
    cells: [usize; 4],
    stencil: Vec<usize>,
    area: f64,
    coefficient: f64,
}
#[derive(Clone, Copy)]
enum Side {
    End(usize),
    Interior(f64),
}
#[derive(Clone, Copy)]
struct Through {
    nodes: [Node; 2],
    q: f64,
}
impl Through {
    // At either junction, Node.heat is the power into cell b divided
    // by the area. Power leaving a excludes the additional node source.
    fn fluxes(self, area: f64) -> [[f64; 2]; 4] {
        let [a, b] = self.nodes;
        let s = area / MEGA;
        [
            [-area * a.mass, -s * (a.heat + self.q)],
            [area * a.mass, s * a.heat],
            [-area * b.mass, -s * (b.heat - self.q)],
            [area * b.mass, s * b.heat],
        ]
    }
}

pub(super) struct Plan {
    pairs: Vec<Pair>,
    uncovered: Vec<f64>,
    by_edge: BTreeMap<usize, Vec<(usize, Side)>>,
    pub(super) coverage: Coverage,
}
fn oriented(e: &Link, leaves: &[Leaf]) -> (usize, usize, f64) {
    if leaves[e.a].lo[e.axis] < leaves[e.b].lo[e.axis] {
        (e.a, e.b, 1.)
    } else {
        (e.b, e.a, -1.)
    }
}

pub(super) fn plan(
    p: &Project,
    leaves: &[Leaf],
    cells: &[Cell],
    edges: &[Link],
    patches: &[Option<Box<Patch>>],
    cols: &mut [Vec<usize>],
) -> Result<Option<Plan>> {
    if !p.gap_radiation {
        return Ok(None);
    }
    let gas = |i: usize| p.materials[cells[i].material].air_gap;
    let mut matched = vec![0.; edges.len()];
    let mut forward = BTreeMap::<usize, Vec<usize>>::new();
    let mut start = vec![];
    let mut possible = 0.;
    for (n, e) in edges.iter().enumerate() {
        let (a, b, _) = oriented(e, leaves);
        if gas(a).is_some_and(|g| g.normal == e.axis) {
            forward.entry(a).or_default().push(n);
            if gas(b).is_none() {
                possible += e.area;
            }
        }
        if gas(a).is_none() && gas(b).is_some_and(|g| g.normal == e.axis) {
            start.push(n);
            possible += e.area;
        }
    }
    let mut plan = Plan {
        pairs: vec![],
        uncovered: vec![],
        by_edge: BTreeMap::new(),
        coverage: Coverage::default(),
    };
    for first in start {
        let left = &edges[first];
        let axis = left.axis;
        let (wall, inlet, _) = oriented(left, leaves);
        let gap = gas(inlet).unwrap();
        let [ea, eb] = gap.emissivities;
        let coefficient = if ea * eb > 0. {
            SIGMA / (1. / ea + 1. / eb - 1.)
        } else {
            0.
        };
        let span = Window {
            lo: leaves[wall].lo,
            hi: leaves[wall].hi,
        }
        .intersect(&leaves[inlet], axis)
        .ok_or_else(|| anyhow::anyhow!("Leere Luftspaltfläche."))?;
        let mut stack = vec![(inlet, span, Vec::<(usize, f64)>::new())];
        while let Some((cell, span, mut crossed)) = stack.pop() {
            let Some(candidates) = forward.get(&cell) else {
                continue;
            };
            for &last in candidates {
                let right = &edges[last];
                let (_, other, sign) = oriented(right, leaves);
                let Some(sub) = span.intersect(&leaves[other], axis) else {
                    continue;
                };
                if cells[other].material == cells[inlet].material {
                    // Advance strictly along the increasing coordinate.
                    // A long uniform column has only one successor.
                    let mut path = if candidates.len() == 1 {
                        std::mem::take(&mut crossed)
                    } else {
                        crossed.clone()
                    };
                    path.push((last, sign));
                    stack.push((other, sub, path));
                    continue;
                }
                // A perpendicular branch or an opening has no opposing
                // opaque boundary along this normal. It is counted below.
                if gas(other).is_some() {
                    continue;
                }
                let dist = leaves[other].lo[axis] - leaves[wall].hi[axis];
                ensure!(
                    (1000. * dist - gap.thickness_mm).abs() <= 1e-6,
                    "Lichter Luftspalt {:.6} mm stimmt nicht mit der Eingabe {:.6} mm überein.",
                    dist * 1000.,
                    gap.thickness_mm
                );
                ensure!(
                    left.contact == [0.; 3] && right.contact == [0.; 3],
                    "Die Flächenstrahlung im Spalt setzt unbeschichtete Kontakte ohne Zusatzwiderstände voraus."
                );
                let ends = [first, last];
                let area = sub.area(axis);
                let slots = [left.a, left.b, right.a, right.b];
                let mut stencil = slots.to_vec();
                let id = plan.pairs.len();
                for (j, &k) in ends.iter().enumerate() {
                    if let Some(q) = &patches[k] {
                        stencil.extend_from_slice(&q.stencil);
                    }
                    matched[k] += area;
                    plan.by_edge.entry(k).or_default().push((id, Side::End(j)));
                }
                for &(k, direction) in &crossed {
                    plan.by_edge
                        .entry(k)
                        .or_default()
                        .push((id, Side::Interior(direction)));
                }
                stencil.sort_unstable();
                stencil.dedup();
                for &i in &slots {
                    for row in &mut cols[2 * i..2 * i + 2] {
                        for &j in &stencil {
                            row.extend([2 * j, 2 * j + 1]);
                        }
                    }
                }
                plan.pairs.push(Pair {
                    ends,
                    cells: slots,
                    stencil,
                    area,
                    coefficient,
                });
                plan.coverage.paired_m2 += area;
                plan.coverage.longest_cells = plan.coverage.longest_cells.max(crossed.len() + 1);
            }
        }
    }
    ensure!(
        !plan.pairs.is_empty(),
        "Keine gegenüberliegenden Feststoffflächen für Strahlung durch den Luftspalt gefunden."
    );
    plan.coverage.pairs = plan.pairs.len();
    plan.coverage.unmatched_m2 = (possible - 2. * plan.coverage.paired_m2).max(0.);
    for (v, e) in matched.iter().zip(edges) {
        ensure!(
            *v <= e.area * (1. + 1e-9),
            "Doppelt erfasste Strahlungsfläche."
        );
    }
    plan.uncovered = matched
        .into_iter()
        .zip(edges)
        .map(|(v, e)| {
            if (v - e.area).abs() < 1e-10 * e.area {
                0.
            } else {
                1. - v / e.area
            }
        })
        .collect();
    Ok(Some(plan))
}

impl Pair {
    fn evaluate(&self, d: &Domain, f: &[Local], delta: Option<(usize, Local)>) -> Through {
        let [l, r] = self.ends;
        let (a, b) = d.face_pair(l, f, delta);
        let (c, e) = d.face_pair(r, f, delta);
        let mut q = 0.;
        let mut old = None;
        let mut slope = 1.;
        for _ in 0..18 {
            let left = d.contact_heat(&d.edges[l], a, b, -q);
            let right = d.contact_heat(&d.edges[r], c, e, q);
            let x = left.t + 273.15;
            let y = right.t + 273.15;
            let target = self.coefficient * (left.t - right.t) * (x + y) * (x * x + y * y);
            let error = q - target;
            if !error.is_finite() || x <= 0. || y <= 0. {
                break;
            }
            if error.abs() < 1e-10 {
                return Through {
                    nodes: [left, right],
                    q,
                };
            }
            if let Some((v, g)) = old {
                let t: f64 = (error - g) / (q - v);
                if t.is_finite() && t > 0.1 {
                    slope = t;
                }
            }
            old = Some((q, error));
            let next = q - error / slope;
            if next == q && error.abs() < 1e-8 {
                return Through {
                    nodes: [left, right],
                    q,
                };
            }
            q = next;
        }
        let mut n = Node::default();
        n.t = f64::NAN;
        n.heat = f64::NAN;
        n.mass = f64::NAN;
        n.rh = f64::NAN;
        Through {
            nodes: [n, n],
            q: f64::NAN,
        }
    }
}
impl Plan {
    pub(super) fn remaining(&self, n: usize) -> f64 {
        self.uncovered[n]
    }
    pub(super) fn transfer(&self, d: &Domain, fields: &[Local], rates: &mut [f64]) {
        for pair in &self.pairs {
            let power = pair.evaluate(d, fields, None).fluxes(pair.area);
            for (i, v) in pair.cells.into_iter().zip(power) {
                rates[2 * i] += v[0];
                rates[2 * i + 1] += v[1];
            }
        }
    }
    pub(super) fn linearize(
        &self,
        d: &Domain,
        base: &[Local],
        perturbed: &[Vec<Local>; 2],
        values: &mut Rows,
        dt: f64,
        eps: impl Fn(usize) -> f64,
    ) {
        for pair in &self.pairs {
            let old = pair.evaluate(d, base, None).fluxes(pair.area);
            for &j in &pair.stencil {
                for k in 0..2 {
                    let new = pair
                        .evaluate(d, base, Some((j, perturbed[k][j])))
                        .fluxes(pair.area);
                    let weight = -dt / eps(2 * j + k);
                    for (pos, i) in pair.cells.iter().copied().enumerate() {
                        let col = d.matrix.cols[2 * i].binary_search(&(2 * j)).unwrap() + k;
                        for b in 0..2 {
                            values[2 * i + b][col] +=
                                (new[pos][b] - old[pos][b]) * weight / d.cells[i].volume;
                        }
                    }
                }
            }
        }
    }
}
/// At the solid/gas interface, the meter measures all heat crossing
/// the plane. The local refinement indicator on the gas side needs
/// heat delivered to the gas, which excludes transmitted radiation.
#[derive(Clone, Copy)]
pub(super) struct Surface {
    pub node: Node,
    pub total: f64,
    pub gas: f64,
    pub solid_first: bool,
}
impl Domain {
    pub(super) fn radiating_surface(&self, index: usize, f: &[Local]) -> Option<Surface> {
        let plan = self.gap.as_ref()?;
        if plan.remaining(index) >= 1. {
            return None;
        }
        let e = &self.edges[index];
        let solid_first = self.materials[self.cells[e.a].material]
            .spec
            .air_gap
            .is_none();
        let frac = plan.remaining(index);
        let mut n = Node::default();
        if frac > 0. {
            let (a, b) = self.face_pair(index, f, None);
            n = self.junction(e, a, b);
            n.mass *= frac;
            n.t *= frac;
            n.rh *= frac;
            n.heat *= frac;
            n.material_rh *= frac;
        }
        let mut gas = n.heat;
        for &(id, side) in &plan.by_edge[&index] {
            let Side::End(k) = side else { unreachable!() };
            let pair = &plan.pairs[id];
            let weight = pair.area / e.area;
            let v = pair.evaluate(self, f, None);
            let a = v.nodes[k];
            let source = if k == 0 { -v.q } else { v.q };
            let qa = a.heat - source;
            n.mass += weight * a.mass;
            n.t += weight * a.t;
            n.rh += weight * a.rh;
            n.material_rh += weight * a.material_rh;
            n.heat += weight * if solid_first { qa } else { a.heat };
            gas += weight * if solid_first { a.heat } else { qa };
        }
        Some(Surface {
            node: n,
            total: n.heat,
            gas,
            solid_first,
        })
    }
    pub(super) fn through_gas_w(&self, index: usize, f: &[Local]) -> f64 {
        let Some(parts) = self.gap.as_ref().and_then(|v| v.by_edge.get(&index)) else {
            return 0.;
        };
        let plan = self.gap.as_ref().unwrap();
        let mut heat = 0.;
        for &(id, s) in parts {
            if let Side::Interior(sign) = s {
                let p = &plan.pairs[id];
                heat += sign * p.area * p.evaluate(self, f, None).q;
            }
        }
        heat
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        material::Material,
        project::{Boundary, FluxProbe, Kind},
        solver::Balance,
        tree::Zone,
    };
    fn slab(axis: usize, n: usize, spatial: bool) -> Result<Project> {
        let mut p = Project::demo()?;
        p.gravity = false;
        p.is_3d = spatial;
        p.layers.clear();
        p.contacts.clear();
        p.gap_radiation = true;
        p.materials.truncate(1);
        p.materials.push(Material::still_air(axis, 12.5));
        p.cells = vec![Some(1); n + 2];
        p.cells[0] = Some(0);
        p.cells[n + 1] = Some(0);
        let mut x = vec![0.];
        x.extend((0..=n).map(|i| 0.02 + i as f64 * 0.0125 / n as f64));
        x.push(0.06);
        p.axes = std::array::from_fn(|_| vec![0., 1.]);
        p.axes[axis] = x;
        p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
        p.flux_probes = p.axes[axis][1..=n + 1]
            .iter()
            .map(|&v| {
                let mut lo = [0.; 3];
                let mut hi = [1.; 3];
                lo[axis] = v;
                hi[axis] = v;
                FluxProbe {
                    name: format!("Fläche {v}"),
                    axis,
                    lo,
                    hi,
                    under_coating: false,
                }
            })
            .collect();
        Ok(p)
    }
    fn state(d: &Domain, direction: usize) -> Vec<f64> {
        let mut x = d.initial(19., 48.);
        for (i, c) in d.leaves.iter().enumerate() {
            let t = if c.hi[direction] <= 0.02000001 {
                26.
            } else if c.lo[direction] >= 0.032499999 {
                12.
            } else {
                18.
            };
            let w = d.initial_water(i, t, if t == 26. { 0.69 } else { 0.51 });
            x[2 * i] = w;
            x[2 * i + 1] = d.state_energy(i, t, w);
        }
        x
    }
    #[test]
    fn exact_two_plate_power_both_directions() -> Result<()> {
        for axis in 0..3 {
            for [l, r] in [[0.37, 0.87], [0., 0.9], [1., 1.]] {
                let mut p = slab(axis, 4, true)?;
                p.materials[1].air_gap.as_mut().unwrap().emissivities = [l, r];
                let d = Domain::new(&p, false)?;
                let pair = &d.gap.as_ref().unwrap().pairs[0];
                assert_eq!(pair.cells, [0, 1, 4, 5]);
                assert_eq!(d.materials[1].spec.air_gap.unwrap().emissivities, [0., 0.]);
                for (u, v) in [(25_f64, 13_f64), (10., 26.), (19., 19.)] {
                    // Manufactured node solution. The two solid cells
                    // are in equilibrium with their own surface. The two
                    // adjacent gas half-cells supply / receive the entire
                    // radiative load by ordinary conduction.
                    let q = if l * r == 0. {
                        0.
                    } else {
                        SIGMA * ((u + 273.15).powi(4) - (v + 273.15).powi(4))
                            / (1. / l + 1. / r - 1.)
                    };
                    let mut x = d.initial(20., 40.);
                    for (i, t) in [(0, u), (5, v)] {
                        x[2 * i] = d.initial_water(i, t, 0.4);
                        x[2 * i + 1] = d.state_energy(i, t, x[2 * i]);
                    }
                    let mut f = d.locals(&x);
                    for (wall, air, sign) in [(0, 1, 1.), (5, 4, -1.)] {
                        f[air].t = f[wall].t + sign * q * 0.0125 / 8. / f[air].lambda;
                        f[air].pressure = f[wall].pressure;
                    }
                    let h = pair.evaluate(&d, &f, None);
                    assert!((h.q - q).abs() < 2e-8, "{} {q}", h.q);
                    for (a, t) in h.nodes.into_iter().zip([u, v]) {
                        assert!((a.t - t).abs() < 1e-8 && a.mass.abs() < 1e-11);
                    }
                    let y = h.fluxes(1.);
                    assert!(y[0][1].abs() < 1e-12 && y[3][1].abs() < 1e-12);
                    assert!((y[1][1] * MEGA + q).abs() < 2e-6 && (y[2][1] * MEGA - q).abs() < 2e-6);
                    assert!((d.through_gas_w(2, &f) - q).abs() < 2e-8);
                }
            }
        }
        Ok(())
    }
    #[test]
    fn plane_meters_include_radiation_without_gas_storage() -> Result<()> {
        for (axis, three) in [(0, false), (1, false), (0, true), (2, true)] {
            for n in [1, 3] {
                for part in 0..4 {
                    let mut p = slab(axis, n, three)?;
                    if part != 0 {
                        let [a, b] = match part {
                            1 => [0., 0.02],
                            2 => [0.02, 0.0325],
                            _ => [0.0325, 0.06],
                        };
                        let mut lo = [0.; 3];
                        let mut hi = [1.; 3];
                        lo[axis] = a;
                        hi[axis] = b;
                        p.zones = vec![Zone { lo, hi, depth: 1 }];
                    }
                    let d = Domain::new(&p, false)?;
                    let g = d.gap.as_ref().unwrap().coverage;
                    assert!((g.paired_m2 - 1.).abs() < 1e-12 && g.unmatched_m2 < 1e-13);
                    assert_eq!(
                        g.pairs,
                        if part == 0 {
                            1
                        } else if three {
                            4
                        } else {
                            2
                        }
                    );
                    let mut x = state(&d, axis);
                    let initial = x.clone();
                    let loads = d.loads(None, 0., 0.);
                    d.advance(&mut x, &loads, 30., &mut Balance::default())?;
                    let q = d.flux_values();
                    for j in 0..=n + 1 {
                        let mut change = [0., 0.];
                        for (i, c) in d.cells.iter().enumerate() {
                            if c.id == j {
                                change[0] += c.volume * (x[2 * i] - initial[2 * i]);
                                change[1] += c.volume * MEGA * (x[2 * i + 1] - initial[2 * i + 1]);
                            }
                        }
                        for k in 0..2 {
                            let left = if j == 0 { 0. } else { q[j - 1][k] };
                            let right = if j > n { 0. } else { q[j][k] };
                            let err = change[k] - left + right;
                            assert!(
                                err.abs() < [1e-8, 0.005][k],
                                "axis={axis} n={n} part={part} j={j} k={k} err={err}"
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn condensed_nodes_cross_couple_both_temperatures() -> Result<()> {
        for depth in [0, 1] {
            let mut p = slab(0, 2, true)?;
            if depth == 1 {
                p.zones = vec![Zone {
                    lo: [0.; 3],
                    hi: [0.02, 1., 1.],
                    depth,
                }];
            }
            let d = Domain::new(&p, false)?;
            let x = state(&d, 0);
            let l = d.loads(None, 0., 0.);
            let dt = 11.;
            d.trial_dt.set(dt);
            let j = d.jacobian(&x, &l, dt);
            let mut remote = 0_f64;
            for k in (1..x.len()).step_by(2) {
                let h = 2e-6 * x[k].abs().max(0.001);
                let mut a = x.clone();
                let mut b = x.clone();
                a[k] -= h;
                b[k] += h;
                let ra = d.rates(&a, &l).0;
                let rb = d.rates(&b, &l).0;
                for i in 0..x.len() {
                    let dx = if i == k { 1. } else { 0. } - dt * (rb[i] - ra[i]) / (2. * h);
                    let val = d.matrix.cols[i].binary_search(&k).map_or(0., |m| j[i][m]);
                    if d.leaves[k / 2].root == 3 && d.leaves[i / 2].root == 0 {
                        remote = remote.max(val.abs());
                    }
                    assert!(
                        (dx - val).abs() < 4e-4 * (0.01 + dx.abs()),
                        "{depth} row={i} col={k} {dx} vs {val}"
                    );
                }
            }
            assert!(remote > 1e-5);
        }
        Ok(())
    }
    #[test]
    fn unmatched_area_is_reported_and_never_acts_as_a_heater() -> Result<()> {
        let mut p = slab(0, 2, false)?;
        p.axes[1] = vec![0., 0.4, 1.];
        p.cells.extend([Some(0), Some(1), Some(1), None]);
        p.flux_probes.clear();
        let d = Domain::new(&p, false)?;
        let c = d.gap.as_ref().unwrap().coverage;
        assert_eq!(c.pairs, 1);
        assert!((c.paired_m2 - 0.4).abs() < 1e-14);
        assert!((c.unmatched_m2 - 0.6).abs() < 1e-14);
        let x = state(&d, 0);
        let (r, _) = d.rates(&x, &d.loads(None, 0., 0.));
        for k in 0..2 {
            let sum: f64 = d
                .cells
                .iter()
                .enumerate()
                .map(|(i, c)| r[2 * i + k] * c.volume)
                .sum();
            assert!(sum.abs() < 1e-14);
        }
        p.materials[1].air_gap.as_mut().unwrap().emissivities[0] = 0.;
        let blacked = Domain::new(&p, false)?;
        p.gap_radiation = false;
        let equivalent = Domain::new(&p, false)?;
        let rate = |d: &Domain| d.rates(&x, &d.loads(None, 0., 0.)).0;
        let difference = rate(&blacked)
            .iter()
            .zip(rate(&equivalent))
            .map(|(a, b)| (a - b).abs())
            .fold(0., f64::max);
        assert!(difference < 1e-12);
        Ok(())
    }
    #[test]
    fn geometry_is_checked_instead_of_rescaling_the_gap() -> Result<()> {
        let mut p = slab(0, 2, false)?;
        p.materials[1].air_gap.as_mut().unwrap().thickness_mm = 12.;
        assert!(Domain::new(&p, false).is_err());
        p.materials[1].air_gap.as_mut().unwrap().thickness_mm = 12.5;
        p.cells[0] = Some(1);
        assert!(Domain::new(&p, false).is_err());
        Ok(())
    }
}
