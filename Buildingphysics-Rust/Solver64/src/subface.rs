//! Conservative fluxes at nonconforming quadtree/octree interfaces.
use super::*;
use crate::{project::uniform, tree::Zone};
use serde_json::{Value, json};

/// Coarse-cell trace at the tangential coordinate of the fine face.
/// If the coarse material terminates, average the *fine* traces on that
/// axis instead of extrapolating across a material discontinuity or void.
pub(super) struct Patch {
    pub(super) storage: bool,
    pub(super) coarse: Vec<(usize, f64)>,
    pub(super) fine: Vec<usize>,
    pub(super) stencil: Vec<usize>,
}
pub(super) fn build(
    mesh: &crate::tree::Mesh,
    edges: &[Link],
    cells: &[Cell],
    cols: &mut [Vec<usize>],
    dim: usize,
    storage: bool,
) -> Result<Vec<Option<Box<Patch>>>> {
    let leaves = &mesh.leaves;
    let mid = |i: usize, d: usize| (leaves[i].lo[d] + leaves[i].hi[d]) * 0.5;
    let mut patches = Vec::with_capacity(edges.len());
    for e in edges {
        let (a, b) = (e.a, e.b);
        if leaves[a].level == leaves[b].level {
            patches.push(None);
            continue;
        }
        ensure!(
            leaves[a].level == leaves[b].level + 1,
            "Ungültiger Stufenwechsel"
        );
        let mut coarse = Vec::new();
        let mut fine = vec![a];
        for d in 0..dim {
            if d == e.axis {
                continue;
            }
            let shift = mid(a, d) - mid(b, d);
            if shift == 0. {
                continue;
            } // tangential axis not subdivided
            // Same-level, same-material coplanar values only. A centred
            // secant is linear-exact even for non-uniform Cartesian slabs.
            let neighbor = |side: usize| {
                mesh.neighbors[b][2 * d + side].filter(|&j| {
                    leaves[j].level == leaves[b].level && cells[j].material == cells[b].material
                })
            };
            let (l, r) = (neighbor(0).unwrap_or(b), neighbor(1).unwrap_or(b));
            if !storage && l != r {
                let factor = shift / (mid(r, d) - mid(l, d));
                if r != b {
                    coarse.push((r, factor));
                }
                if l != b {
                    coarse.push((l, -factor));
                }
            } else {
                let side = usize::from(shift < 0.);
                for k in 0..fine.len() {
                    let Some(j) = mesh.neighbors[fine[k]][2 * d + side] else {
                        bail!("Fehlende Teilfläche am Netzsprung");
                    };
                    ensure!(
                        leaves[j].level == leaves[a].level
                            && leaves[j].root == leaves[a].root
                            && cells[j].material == cells[a].material,
                        "Unpassender Nachbar am Netzsprung"
                    );
                    fine.push(j);
                }
            }
        }
        if fine.len() == 1 && coarse.is_empty() {
            patches.push(None);
            continue;
        }
        if storage {
            ensure!(
                fine.len() == 2 && coarse.is_empty(),
                "Gemeinsame Speicherfläche erfordert zwei gleich große Nachbarflächen."
            );
        }
        let mut stencil = fine.clone();
        stencil.push(b);
        stencil.extend(coarse.iter().map(|x| x.0));
        stencil.sort_unstable();
        stencil.dedup();
        for id in [a, b] {
            for row in &mut cols[2 * id..2 * id + 2] {
                for &j in &stencil {
                    row.extend([2 * j, 2 * j + 1]);
                }
            }
        }
        patches.push(Some(Box::new(Patch {
            storage,
            fine,
            coarse,
            stencil,
        })));
    }
    Ok(patches)
}

impl Domain {
    #[inline]
    pub(super) fn face_pair(
        &self,
        n: usize,
        f: &[Local],
        delta: Option<(usize, Local)>,
    ) -> (Local, Local) {
        let e = &self.edges[n];
        let value = |i: usize| match delta {
            Some((j, x)) if i == j => x,
            _ => f[i],
        };
        let (a, b) = (value(e.a), value(e.b));
        let Some(patch) = &self.patches[n] else {
            return (a, b);
        };
        if patch.storage {
            // Directional refinement gives two equal subfaces on the fine
            // side with the same material and lateral extent as b. Restrict
            // *before* evaluating Kelvin's relation or the capillary integral.
            // Every fine edge retains its true area, opposite signed flux
            // and the Jacobian columns of both fine neighbours.
            let c = value(patch.fine[1]);
            let state: [f64; 2] = std::array::from_fn(|j| 0.5 * (a.conserved[j] + c.conserved[j]));
            return (self.local_state(e.a, &state), b);
        }
        let (mut left, mut right) = (a, b);
        // Use the same stencil for all driving potentials. Material
        // coefficients themselves remain local and positive.
        let add = |q: &mut Local, base: Local, other: Local, c: f64| {
            q.t += c * (other.t - base.t);
            q.pressure += c * (other.pressure - base.pressure);
            q.suction += c * (other.suction - base.suction);
            q.potential += c * (other.potential - base.potential);
        };
        for &i in &patch.fine[1..] {
            add(&mut left, a, value(i), 1. / patch.fine.len() as f64);
        }
        for &(i, c) in &patch.coarse {
            add(&mut right, b, value(i), c);
        }
        // Bound one-sided extrapolation at sharp wetting fronts. Use a
        // common factor so suction and its Kirchhoff transform stay aligned.
        let mut theta = 1.0_f64;
        let floor = if self.mixed_pressure {
            patch
                .stencil
                .iter()
                .map(|&j| value(j).suction)
                .fold(0., f64::min)
        } else {
            0.
        };
        for (u, v) in [
            (b.suction - floor, right.suction - floor),
            (b.pressure, right.pressure),
            (b.t + 273.15, right.t + 273.15),
        ] {
            if v < 0. && u >= 0. {
                theta = theta.min(u / (u - v));
            }
        }
        if theta < 1. {
            let trace = right;
            right = b;
            add(&mut right, b, trace, theta);
        }
        if self.exact_diffusion.is_none() {
            // Interpolation and the nonlinear Kirchhoff transform do not
            // commute. A transformed trace must represent its reconstructed
            // suction on this subface, not a second extrapolated state.
            for (id, q) in [(e.a, &mut left), (e.b, &mut right)] {
                let m = &self.materials[self.cells[id].material];
                if m.exact_primitive() {
                    q.suction = q.suction.max(floor);
                    if q.suction < 0. {
                        q.pressure = saturation(q.t);
                    }
                    q.potential = m.potential(q.suction);
                }
            }
        }
        (left, right)
    }
}

/// A purely tangential linear patch must produce *zero* normal heat,
/// vapour and capillary flux on each subface, not just on their union.
pub fn subface_audit() -> Result<Value> {
    let mut cases = Vec::new();
    let mut worst = 0.0_f64;
    for dim in [2, 3] {
        for axes in 1..1 << dim {
            let mut p = Project::demo()?;
            p.refinement_axes = std::array::from_fn(|a| axes & (1 << a) != 0);
            p.layers.clear();
            p.is_3d = dim == 3;
            p.axes = [
                uniform(0.12, 3),
                uniform(0.09, 3),
                if dim == 3 {
                    uniform(0.06, 3)
                } else {
                    vec![0., 1.]
                },
            ];
            p.cells = vec![Some(0); if dim == 3 { 27 } else { 9 }];
            p.zones = vec![Zone {
                lo: [0.041, 0.031, 0.021],
                hi: [0.079, 0.059, 0.039],
                depth: 1,
            }];
            p.gravity = false;
            p.physics.thermal = false;
            let d = Domain::new(&p, false)?;
            let mut peak = [0.0_f64; 3];
            let mut count = 0;
            for axis in 0..dim {
                // Frozen coefficients, unit gradient in each independent potential.
                let f = d
                    .leaves
                    .iter()
                    .map(|l| {
                        let s = 0.5 * (l.lo[axis] + l.hi[axis]);
                        Local {
                            conserved: [0.; 2],
                            t: 20. + s,
                            pressure: 1000. + s,
                            suction: 50. + s,
                            k: 1.,
                            vapor: 1.,
                            potential: s,
                            lambda: 1.,
                        }
                    })
                    .collect::<Vec<_>>();
                for (n, e) in d.edges.iter().enumerate() {
                    if d.leaves[e.a].level == d.leaves[e.b].level {
                        continue;
                    }
                    let (a, b) = d.face_pair(n, &f, None);
                    let target = if axis == e.axis {
                        (d.leaves[e.a].lo[axis] - d.leaves[e.b].lo[axis]).signum()
                    } else {
                        0.
                    };
                    for (i, diff) in [a.t - b.t, a.pressure - b.pressure, a.suction - b.suction]
                        .into_iter()
                        .enumerate()
                    {
                        peak[i] = peak[i].max((diff / (e.da + e.db) - target).abs());
                    }
                    count += 1;
                }
            }
            ensure!(count > 0, "Prüfnetz ohne Stufenwechsel");
            worst = peak.iter().copied().fold(worst, f64::max);
            cases.push(json!({"dimension":dim,"split_axes":p.refinement_axes,"component_checks":count*3,"peak_gradient_error":peak}));
        }
    }
    Ok(json!({"passed":worst<1e-8,"max_error":worst,"cases":cases}))
}
#[test]
fn tangential_patch() {
    let result = subface_audit().unwrap();
    assert_eq!(result["passed"], true, "{result}");
}

#[test]
fn reconstructed_capillary_flow_obeys_local_pressure_drop() -> Result<()> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = false;
    p.axes = [uniform(0.12, 3), uniform(0.09, 3), vec![0., 1.]];
    p.cells = vec![Some(0); 9];
    p.zones = vec![Zone {
        lo: [0.041, 0.031, 0.],
        hi: [0.079, 0.059, 1.],
        depth: 1,
    }];
    p.gravity = false;
    p.physics.faces = true;
    p.physics.thermal = false;
    p.materials[0].retention = vec![[0., 100.], [10., 0.]];
    p.materials[0].liquid = vec![[0., -18.], [100., -8.]]; // 1e-8/(1+s)
    let d = Domain::new(&p, false)?;
    let m = &d.materials[0];
    let field = |s: f64| Local {
        conserved: [0.; 2],
        t: 20.,
        pressure: 1500.,
        suction: s,
        k: 1e-8 / (1. + s),
        vapor: 1e-11,
        potential: m.potential(s),
        lambda: 0.6,
    };
    let mut count = 0;
    for (n, e) in d.edges.iter().enumerate() {
        let Some(patch) = &d.patches[n] else {
            continue;
        };
        let Some(&(j, c)) = patch.coarse.iter().find(|(_, c)| *c > 0.1) else {
            continue;
        };
        let mut f = vec![field(100.); d.cells.len()];
        f[e.a] = field(900.);
        f[j] = field(10000.);
        let (a, b) = d.face_pair(n, &f, None);
        assert!(b.suction > a.suction);
        // The previous independent affine interpolation of the primitive
        // would drive the liquid in the opposite direction in this case.
        let old = f[e.b].potential + c * (f[j].potential - f[e.b].potential) - f[e.a].potential;
        assert!(old < 0.);
        let exact = 1e-8 * ((1. + b.suction) / (1. + a.suction)).ln();
        let flux = d.transport_flux(e, a, b)[0] * (e.da + e.db) / e.area;
        assert!((flux / exact - 1.).abs() < 1e-10, "{flux} vs {exact}");
        count += 1;
    }
    assert!(count >= 4);
    Ok(())
}

#[test]
fn anisotropic_steady_wall_with_local_refinement() -> Result<()> {
    let lengths = [0.12, 0.09, 0.06];
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = true;
    p.gravity = false;
    p.physics.faces = true;
    p.axes = lengths.map(|x| uniform(x, 3));
    p.cells = vec![Some(0); 27];
    p.zones = vec![Zone {
        lo: [0.041, 0.031, 0.021],
        hi: [0.079, 0.059, 0.039],
        depth: 1,
    }];
    p.materials[0].thermal_axes = [2.5, 0.4, 1.3];
    for axes in 1..8 {
        p.refinement_axes = std::array::from_fn(|a| axes & (1 << a) != 0);
        for axis in 0..3 {
            p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
            for side in 0..2 {
                let mut b = Boundary::new(Kind::Fixed);
                b.t = 5. + 20. * side as f64;
                p.boundaries[2 * axis + side] = b;
            }
            let d = Domain::new(&p, false)?;
            let (temperatures, faces) = d.steady_dry()?;
            assert_eq!(d.leaves.len(), 26 + (1 << p.split_dimensions()));
            assert!(
                (d.leaves.iter().map(|l| l.volume()).sum::<f64>()
                    - lengths.iter().product::<f64>())
                .abs()
                    < 1e-14
            );
            let mut err = 0.0_f64;
            for (&t, l) in temperatures.iter().zip(&d.leaves) {
                let exact = 5. + 10. * (l.lo[axis] + l.hi[axis]) / lengths[axis];
                err = err.max((t - exact).abs());
            }
            let exact = 20.
                * lengths.iter().product::<f64>()
                * p.materials[0].lambda_dry
                * p.materials[0].thermal_axes[axis]
                / lengths[axis].powi(2);
            let thermal = faces
                .iter()
                .filter(|(i, _, _)| *i == 2 * axis + 1)
                .map(|v| v.2)
                .sum::<f64>();
            assert!(
                err < 1e-6 && (thermal - exact).abs() < 1e-7 * exact,
                "Achse {axis}, max {err}, Fluss {thermal} statt {exact}"
            );
            let mut air = d.loads(None, 0., 0.);
            air[2 * axis].rh = 0.65;
            air[2 * axis + 1].rh = 0.65;
            let (_, b) = d.rates(&d.initial(20., 40.), &air);
            assert!(
                b.mass != 0.
                    && b.fixed_exchange_kg == b.mass
                    && b.vapor_in == 0.
                    && b.vapor_out == 0.
            );
        }
    }
    Ok(())
}

#[test]
fn nested_depth_only_keeps_transverse_widths_and_balanced_faces() -> Result<()> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = true;
    p.axes = [uniform(0.1, 5), uniform(0.2, 5), uniform(0.3, 5)];
    p.cells = vec![Some(0); 125];
    p.zones = vec![Zone {
        lo: [0.011, 0.083, 0.13],
        hi: [0.057, 0.11, 0.17],
        depth: 4,
    }];
    p.refinement_axes = [true, false, false];
    let d = Domain::new(&p, false)?;
    assert!(d.leaves.iter().any(|l| l.level == 4));
    assert!(d.leaves.iter().all(
        |l| (l.width(0) - 0.02 / 2f64.powi(i32::from(l.level))).abs() < 1e-14
            && (l.width(1) - 0.04).abs() < 1e-14
            && (l.width(2) - 0.06).abs() < 1e-14
    ));
    assert!(
        d.edges
            .iter()
            .all(|e| d.leaves[e.a].level.abs_diff(d.leaves[e.b].level) <= 1)
    );
    assert!((d.leaves.iter().map(|l| l.volume()).sum::<f64>() - 0.006).abs() < 1e-13);
    p.refinement_axes = [false; 3];
    assert!(Domain::new(&p, false).is_err());
    Ok(())
}
