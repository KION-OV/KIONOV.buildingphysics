//! Conservative buoyancy-driven circulation in a closed orthogonal cavity.
//!
//! Use volume fluxes on a staggered (MAC) grid. Writing q = C z in a
//! fundamental cycle basis makes the divergence identically zero at every
//! cell, including corners, obstacles and disconnected pockets. Pressure is
//! a constraint and drops out after projection. This is a quasi-static,
//! Boussinesq model with optional convective inertia and sub-grid slit ports.
//! No porous air flow through the solid matrix or turbulence closure.
use super::*;
#[path = "air_jacobian.rs"]
mod air_jacobian;
#[path = "air_sparse.rs"]
mod air_sparse;
pub(super) use air_jacobian::Response;
#[path = "air_ports.rs"]
mod air_ports;
#[path = "cavity_box.rs"]
mod cavity_box;
pub use air_ports::Flow as PortFlow;
#[path = "momentum.rs"]
mod momentum;
pub use momentum::Work as MomentumWork;
use crate::{linear::Rows, tree::Leaf};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};
const MU: f64 = 1.81e-5; // dynamic viscosity of air [Pa s]
const G: f64 = 9.80665;
const TR: f64 = 293.15;
const RV: f64 = 461.5;
const RD: f64 = 287.05;
const NONE: usize = usize::MAX;
type Stencil = Vec<(usize, f64)>;

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
pub struct Summary {
    #[serde(default)]
    pub air_in_m3_s: f64,
    #[serde(default)]
    pub air_out_m3_s: f64,
    #[serde(default)]
    pub peak_slit_re: f64,
    pub gas_cells: usize,
    pub modes: usize,
    #[serde(default)]
    pub factor_entries: usize,
    #[serde(default)]
    pub rectangular_projection: bool,
    pub peak_speed_m_s: f64,
    pub peak_re_gap: f64,
    pub max_volume_defect_m3_s: f64,
    pub peak_cell_peclet: f64,
    pub dissipation_w: f64,
    pub work_error_w: f64,
    pub peak_buoyancy_fraction: f64,
    #[serde(default)]
    pub inertia_iterations: usize,
    #[serde(default)]
    pub inertia_residual_sqrt_w: f64,
}
struct Cholesky {
    // At most 6,500 independent modes in the direct solver. A tight
    // index array avoids alignment padding beside each f64 coefficient.
    row: Vec<usize>,
    col: Vec<u16>,
    value: Vec<f64>,
    diag: Vec<f64>,
}
impl Cholesky {
    fn packed(diag: Vec<f64>, rows: Vec<Stencil>) -> Result<Self> {
        ensure!(
            diag.len() == rows.len() && diag.len() <= u16::MAX as usize,
            "Ungültige Dimension des Luftnetzes."
        );
        let nnz = rows.iter().map(Vec::len).sum();
        let mut row = Vec::with_capacity(rows.len() + 1);
        let mut col = Vec::with_capacity(nnz);
        let mut value = Vec::with_capacity(nnz);
        row.push(0);
        for (i, r) in rows.into_iter().enumerate() {
            for (j, a) in r {
                ensure!(j < i, "Ungültiger Spaltenindex der Luftstromzerlegung.");
                col.push(j as u16);
                value.push(a);
            }
            row.push(col.len());
        }
        Ok(Self {
            row,
            col,
            value,
            diag,
        })
    }
    // Skyline factorization, applied repeatedly at every nonlinear residual.
    // Allocate only the active part of the lower triangle. Drop exact zeros
    // when building the sparse triangular solves.
    fn build(n: usize, losses: &[(Stencil, f64)]) -> Result<Self> {
        let mut start = (0..n).collect::<Vec<_>>();
        for (row, _) in losses {
            if let Some(&(lo, _)) = row.first() {
                for &(i, _) in row {
                    start[i] = start[i].min(lo);
                }
            }
        }
        let count: usize = start.iter().enumerate().map(|(i, j)| i + 1 - j).sum();
        ensure!(
            count <= 8_000_000,
            "Luftnetz zu groß für die direkte Faktorisierung. Spalt kleiner ausschneiden."
        );
        let mut a: Vec<_> = start
            .iter()
            .enumerate()
            .map(|(i, j)| vec![0.; i + 1 - j])
            .collect();
        for (row, k) in losses {
            for &(i, u) in row {
                for &(j, v) in row.iter().take_while(|(j, _)| *j <= i) {
                    a[i][j - start[i]] += k * u * v;
                }
            }
        }
        let mut diag = Vec::with_capacity(n);
        let mut rows = Vec::with_capacity(n);
        for i in 0..n {
            let from = start[i];
            let mut row = Stencil::new();
            for j in from..=i {
                let left = from.max(start[j]);
                let dot = a[i][left - from..j - from]
                    .iter()
                    .zip(&a[j][left - start[j]..j - start[j]])
                    .map(|(x, y)| x * y)
                    .sum::<f64>();
                let x = a[i][j - from] - dot;
                if i == j {
                    ensure!(
                        x > 0. && x.is_finite(),
                        "Singuläre viskose Dissipation im Luftspalt"
                    );
                    diag.push(1. / x.sqrt());
                } else {
                    let v = x * diag[j];
                    a[i][j - from] = v;
                    if v != 0. {
                        row.push((j, v));
                    }
                }
            }
            rows.push(row);
        }
        Self::packed(diag, rows)
    }
    fn forward(&self, z: &mut [f64]) {
        for i in 0..z.len() {
            let r = self.row[i]..self.row[i + 1];
            let q: f64 = self.col[r.clone()]
                .iter()
                .zip(&self.value[r])
                .map(|(&j, a)| z[usize::from(j)] * a)
                .sum();
            z[i] = (z[i] - q) * self.diag[i];
        }
    }
    fn backward(&self, z: &mut [f64]) {
        for i in (0..z.len()).rev() {
            z[i] *= self.diag[i];
            let r = self.row[i]..self.row[i + 1];
            let x = z[i];
            for (&j, &a) in self.col[r.clone()].iter().zip(&self.value[r]) {
                z[usize::from(j)] -= a * x;
            }
        }
    }
}

struct Face {
    index: usize,
    a: usize,
    b: usize,
    area: f64,
    da: f64,
    db: f64,
    axis: usize,
    coeff: Stencil,
}
pub(super) struct Network {
    rectangular: Option<cavity_box::BoxGrid>,
    ports: Vec<air_ports::Opening>,
    bulk: usize,
    convective: bool,
    inertia: Option<momentum::Inertia>,
    cells: Vec<usize>,
    faces: Vec<Face>,
    factor: Cholesky,
    density: f64,
    capacity: f64,
    losses: Vec<(usize, usize, f64)>,
}
impl Network {
    pub(super) fn build(
        p: &Project,
        leaves: &[Leaf],
        cells: &[Cell],
        materials: &[Properties],
        edges: &[Link],
    ) -> Result<Self> {
        Self::build_using(p, leaves, cells, materials, edges, true)
    }
    fn build_using(
        p: &Project,
        leaves: &[Leaf],
        cells: &[Cell],
        materials: &[Properties],
        edges: &[Link],
        allow_rectangular: bool,
    ) -> Result<Self> {
        let gas = |i: usize| materials[cells[i].material].spec.air_gap.is_some();
        let indices = (0..cells.len()).filter(|&i| gas(i)).collect::<Vec<_>>();
        ensure!(
            !indices.is_empty(),
            "Auftrieb erfordert eine als Luftspalt markierte Zelle."
        );
        ensure!(
            p.gravity,
            "Auftrieb im Luftspalt erfordert aktive Schwerkraft."
        );
        let first = &materials[cells[indices[0]].material].spec;
        for &i in &indices {
            let m = &materials[cells[i].material].spec;
            ensure!(
                first.density == m.density && first.heat_capacity == m.heat_capacity,
                "Alle Luftzellen benötigen die gleiche Bezugsdichte und Wärmekapazität."
            );
        }
        let dim = if p.is_3d { 3 } else { 2 };
        let mut adj = vec![[NONE; 6]; cells.len()];
        let mut list = edges
            .iter()
            .enumerate()
            .filter(|(_, e)| gas(e.a) && gas(e.b))
            .collect::<Vec<_>>();
        ensure!(
            !list.is_empty() || !p.air_ports.is_empty(),
            "Für die Luftströmung werden benachbarte Luftzellen benötigt."
        );
        // Earlier faces serve as paths for later chords. Adding the smallest
        // grid face cycles first limits the width of the viscous operator.
        list.sort_by_key(|(_, e)| (e.axis, e.a));
        let mut rectangular = if allow_rectangular && p.air_ports.is_empty() && indices.len() >= 256
        {
            cavity_box::BoxGrid::detect(&indices, leaves, dim, list.len(), p.momentum)
        } else {
            None
        };
        let mut faces = Vec::<Face>::new();
        let mut cycles = 0;
        let mut parent = vec![NONE; cells.len()];
        let mut touched = Vec::new();
        let mut queue = VecDeque::new();
        for (index, e) in list {
            let (a, b) = (e.a, e.b);
            ensure!(
                leaves[a].level == leaves[b].level
                    && leaves[a].hi[e.axis] == leaves[b].lo[e.axis]
                    && (0..dim).all(|d| d == e.axis
                        || (leaves[a].lo[d] == leaves[b].lo[d]
                            && leaves[a].hi[d] == leaves[b].hi[d])),
                "Für Strömung muss das Luftnetz an allen Luft-Luft-Flächen konform sein. Den ganzen Luftspalt einheitlich verfeinern."
            );
            ensure!(
                e.contact == [0.; 3],
                "Expliziter Kontakt im Luftspalt. Die Luftverbindung muss offen sein."
            );
            // Edge a -> b, previous path b -> a. The newly added edge occurs
            // in no earlier column of C, so all cycles are independent.
            let mut coeff = Stencil::new();
            if rectangular.is_none() {
                for j in touched.drain(..) {
                    parent[j] = NONE;
                }
                queue.clear();
                queue.push_back(a);
                parent[a] = faces.len();
                touched.push(a);
                'find: while let Some(i) = queue.pop_front() {
                    for &f in &adj[i][..2 * dim] {
                        if f == NONE {
                            continue;
                        }
                        let x = &faces[f];
                        let j = if i == x.a { x.b } else { x.a };
                        if parent[j] != NONE {
                            continue;
                        }
                        parent[j] = f;
                        touched.push(j);
                        if j == b {
                            break 'find;
                        }
                        queue.push_back(j);
                    }
                }
                if parent[b] != NONE {
                    let mut i = b;
                    while i != a {
                        let q = &mut faces[parent[i]];
                        let forward = i == q.a;
                        q.coeff.push((cycles, if forward { 1. } else { -1. }));
                        i = if forward { q.b } else { q.a };
                    }
                    coeff.push((cycles, 1.));
                    cycles += 1;
                    ensure!(
                        cycles <= 6500,
                        "Mehr als 6500 unabhängige Luftströmungen. Detailausschnitt verkleinern."
                    );
                }
            }
            adj[a][e.axis * 2 + 1] = faces.len();
            adj[b][e.axis * 2] = faces.len();
            faces.push(Face {
                index,
                a,
                b,
                area: e.area,
                da: e.da,
                db: e.db,
                axis: e.axis,
                coeff,
            });
        }
        let bulk = faces.len();
        let ports = air_ports::connect(
            p,
            leaves,
            &indices,
            &mut faces,
            &adj,
            &mut cycles,
            first.density,
        )?;
        if let Some(b) = &mut rectangular {
            b.index(&faces, leaves)?;
        }
        ensure!(
            rectangular.is_some() || cycles > 0,
            "Eine Zirkulation benötigt einen geschlossenen Weg. Bitte mindestens zwei Zellen in zwei Richtungen vorsehen."
        );
        let mut losses = Vec::new();
        let mut gradients = Vec::new();
        // Dirichlet velocity at solid walls. Each transverse dual area
        // receives half the two pressure-cell faces straddling a velocity.
        let mut dissipate = |a: usize, b: usize, k: f64| {
            if a == NONE && b == NONE {
                return;
            }
            if rectangular.is_some() {
                losses.push((a, b, k));
                return;
            }
            let mut entries = BTreeMap::<usize, f64>::new();
            for (f, s) in [(a, 1.), (b, -1.)] {
                if f != NONE {
                    for &(m, v) in &faces[f].coeff {
                        *entries.entry(m).or_default() += s * v / faces[f].area;
                    }
                }
            }
            let row: Stencil = entries.into_iter().filter(|(_, v)| *v != 0.).collect();
            if !row.is_empty() {
                gradients.push((row, k));
                losses.push((a, b, k));
            }
        };
        for &i in &indices {
            for d in 0..dim {
                let w = leaves[i].width(d);
                dissipate(
                    adj[i][2 * d],
                    adj[i][2 * d + 1],
                    MU * cells[i].volume / (w * w),
                );
                for side in [2 * d, 2 * d + 1] {
                    let u = adj[i][side];
                    for n in 0..2 * dim {
                        if n / 2 == d {
                            continue;
                        }
                        let h = leaves[i].width(n / 2);
                        let f = adj[i][n];
                        let k = MU * 0.5 * cells[i].volume / h;
                        if f == NONE {
                            dissipate(u, NONE, k / (0.5 * h));
                        } else if n % 2 == 1 {
                            let j = faces[f].b;
                            let v = adj[j][side];
                            let hh = leaves[j].width(n / 2);
                            let ds = if u == NONE {
                                0.5 * hh
                            } else if v == NONE {
                                0.5 * h
                            } else {
                                0.5 * (h + hh)
                            };
                            dissipate(u, v, k / ds);
                        }
                    }
                }
            }
        }
        for port in &ports {
            gradients.push((faces[port.face].coeff.clone(), port.r))
        }
        let factor = if p.coupled_air && cycles > 0 {
            Cholesky::sparse(cycles, &mut gradients, &mut faces)?
        } else {
            Cholesky::build(cycles, &gradients)?
        };
        Ok(Self {
            inertia: (p.momentum || rectangular.is_some() || ports.iter().any(|v| v.k > 0.))
                .then(|| momentum::Inertia::build(dim, &indices, &adj, &faces)),
            cells: indices,
            rectangular,
            bulk,
            ports,
            convective: p.momentum,
            faces,
            factor,
            density: first.density,
            capacity: first.density * first.heat_capacity,
            losses,
        })
    }
    fn buoyancy(&self, f: Local) -> f64 {
        // Linearized ideal moist-air density at fixed total pressure.
        G * (self.density * (f.t - 20.) / TR + (RV / RD - 1.) * f.pressure / (RV * TR))
    }
    fn lift(&self, face: &Face, state: &[Local]) -> f64 {
        if face.axis == 1 {
            face.da * self.buoyancy(state[face.a]) + face.db * self.buoyancy(state[face.b])
        } else {
            0.
        }
    }
    fn volumes(&self, state: &[Local]) -> Vec<f64> {
        debug_assert!(self.ports.is_empty());
        self.volumes_at(state, &[])
    }
    fn volumes_at(&self, state: &[Local], loads: &[Load]) -> Vec<f64> {
        if let Some(b) = &self.rectangular {
            let force = self
                .faces
                .iter()
                .map(|f| self.lift(f, state))
                .collect::<Vec<_>>();
            return self.inertia.as_ref().unwrap().solve(self, &b.force(&force));
        }
        let mut z = vec![0.; self.factor.diag.len()];
        for f in &self.faces {
            let lift = if f.axis == 3 {
                self.ports[f.index].driving(self, state[f.a], loads)
            } else {
                self.lift(f, state)
            };
            if lift != 0. {
                for &(m, s) in &f.coeff {
                    z[m] += s * lift;
                }
            }
        }
        self.factor.forward(&mut z);
        if let Some(inertia) = &self.inertia {
            return inertia.solve(self, &z);
        }
        self.expand(&z)
    }
    fn expand(&self, v: &[f64]) -> Vec<f64> {
        if let Some(b) = &self.rectangular {
            return b.expand(v);
        }
        let mut z = v.to_vec();
        self.factor.backward(&mut z);
        self.faces
            .iter()
            .map(|f| f.coeff.iter().map(|&(m, s)| s * z[m]).sum())
            .collect()
    }
    // Excess over the existing diffusive flux for the local steady
    // advection-diffusion solution. For positive Pe the downwind weight
    // recovers 1/2 for Pe->0 and 1/Pe for Pe->infinity. This avoids
    // adding the artificial k = |u| rho cp h / 2 of donor-cell differencing.
    fn downstream(pe: f64) -> f64 {
        if pe < 1e-3 {
            0.5 - pe * (1. / 12. - pe * pe / 720.)
        } else if pe > 50. {
            1. / pe
        } else {
            1. / pe - 1. / pe.exp_m1()
        }
    }
    fn advect(&self, face: &Face, q: f64, a: Local, b: Local) -> [f64; 2] {
        if q == 0. {
            return [0.; 2];
        }
        let (up, down) = if q > 0. { (a, b) } else { (b, a) };
        // The molecular conductance excludes direct grey-surface radiation.
        // In the isothermal limit the mass formula is exact. Taking the
        // downwind temperature in Pe preserves the sign of the coefficient
        // of downstream vapor pressure in a non-isothermal cell pair.
        let rv = (face.da / a.vapor + face.db / b.vapor) / face.area;
        let pe_v = q.abs() * rv / (RV * (down.t + 273.15));
        let cu = up.pressure / (RV * (up.t + 273.15));
        let cd = down.pressure / (RV * (down.t + 273.15));
        let rho_v = cu + (cd - cu) * Self::downstream(pe_v);
        let capacity = self.capacity + CV * rho_v;
        let rt = (face.da / a.lambda + face.db / b.lambda) / face.area;
        let t = up.t + (down.t - up.t) * Self::downstream(q.abs() * capacity * rt);
        [q * rho_v, q * (capacity * t + rho_v * LATENT) / MEGA]
    }
    fn transport(&self, _d: &Domain, state: &[Local], rates: &mut [f64]) {
        self.transfer(state, &[], rates, &mut Balance::default())
    }
    pub(super) fn transfer(
        &self,
        state: &[Local],
        loads: &[Load],
        rates: &mut [f64],
        budget: &mut Balance,
    ) {
        let q = self.volumes_at(state, loads);
        for p in &self.ports {
            let i = self.faces[p.face].a;
            let flow = p.flow(self, q[p.face], state[i], loads);
            let v = flow.vapor_in_kg_s;
            let h = flow.heat() / MEGA;
            rates[2 * i] += v;
            rates[2 * i + 1] += h;
            budget.mass += v;
            budget.heat_mj += h;
            budget.vapor_in += v.max(0.);
            budget.vapor_out += (-v).max(0.);
            budget.air_in_m3 += flow.inlet_m3_s.max(0.);
            budget.air_out_m3 += (-flow.inlet_m3_s).max(0.);
            budget.advected_vapor_kg += v;
            budget.advected_heat_j += flow.heat();
        }
        for (f, v) in self.faces[..self.bulk].iter().zip(q) {
            let flux = self.advect(f, v, state[f.a], state[f.b]);
            for k in 0..2 {
                rates[2 * f.a + k] -= flux[k];
                rates[2 * f.b + k] += flux[k];
            }
        }
    }
    pub(super) fn linearize(
        &self,
        d: &Domain,
        state: &[Local],
        loads: &[Load],
        perturbed: &[Vec<Local>; 2],
        a: &mut Rows,
        dt: f64,
        eps: impl Fn(usize) -> f64,
    ) -> Option<Response> {
        // Fixed velocities for this local Newton preconditioner only.
        // Every trial residual recomputes the projected velocity field.
        let q = self.volumes_at(state, loads);
        for p in &self.ports {
            let i = self.faces[p.face].a;
            let v = q[p.face];
            if v <= 0. {
                continue;
            }
            let u = p.flow(self, v, state[i], loads);
            for k in 0..2 {
                let b = p.flow(self, v, perturbed[k][i], loads);
                let col = d.matrix.cols[2 * i].binary_search(&(2 * i + k)).unwrap();
                let a0 = dt / (d.cells[i].volume * eps(2 * i + k));
                a[2 * i][col] -= a0 * (b.vapor_in_kg_s - u.vapor_in_kg_s);
                a[2 * i + 1][col] -= a0 * (b.heat() - u.heat()) / MEGA;
            }
        }
        for (f, &v) in self.faces[..self.bulk].iter().zip(&q) {
            let ref_flux = self.advect(f, v, state[f.a], state[f.b]);
            for up in [f.a, f.b] {
                for k in 0..2 {
                    let get = |i: usize| if i == up { perturbed[k][i] } else { state[i] };
                    let next = self.advect(f, v, get(f.a), get(f.b));
                    for (i, s) in [(f.a, 1.), (f.b, -1.)] {
                        let col = d.matrix.cols[2 * i].binary_search(&(2 * up + k)).unwrap();
                        for r in 0..2 {
                            a[2 * i + r][col] += s * dt / d.cells[i].volume
                                * (next[r] - ref_flux[r])
                                / eps(2 * up + k);
                        }
                    }
                }
            }
        }
        d.coupled_air
            .then(|| self.response(state, loads, perturbed, q, dt, eps))
    }
    pub(super) fn metered(&self, d: &Domain, state: &[Local], loads: &[Load]) -> Vec<[f64; 2]> {
        let mut x = vec![[0.; 2]; d.edges.len()];
        for (f, v) in self.faces[..self.bulk]
            .iter()
            .zip(self.volumes_at(state, loads))
        {
            x[f.index] = self.advect(f, v, state[f.a], state[f.b]);
        }
        x
    }
    fn summary(&self, d: &Domain, state: &[Local]) -> Summary {
        self.summary_at(d, state, &[])
    }
    pub(super) fn summary_at(&self, d: &Domain, state: &[Local], loads: &[Load]) -> Summary {
        let mut s = Summary {
            gas_cells: self.cells.len(),
            modes: self
                .rectangular
                .as_ref()
                .map_or(self.factor.diag.len(), |d| d.modes),
            rectangular_projection: self.rectangular.is_some(),
            factor_entries: self.factor.diag.len() + self.factor.value.len(),
            ..Default::default()
        };
        let mut net = vec![0.; state.len()];
        let q = self.volumes_at(state, loads);
        if let Some(inertia) = &self.inertia {
            (s.inertia_iterations, s.inertia_residual_sqrt_w) = inertia.data();
        }
        let mut work = 0.;
        let u = |i: usize| {
            if i == NONE {
                0.
            } else {
                q[i] / self.faces[i].area
            }
        };
        for &(i, j, k) in &self.losses {
            s.dissipation_w += k * (u(i) - u(j)).powi(2);
        }
        for p in &self.ports {
            let face = &self.faces[p.face];
            let i = face.a;
            let v = q[p.face];
            net[i] -= v;
            s.air_out_m3_s += v.max(0.);
            s.air_in_m3_s += (-v).max(0.);
            s.peak_slit_re = s
                .peak_slit_re
                .max(2. * p.spec.gap_mm * 0.001 * v.abs() * self.density / (MU * face.area));
            s.dissipation_w += (p.r + p.k * v.abs()) * v * v;
            work += p.driving(self, state[i], loads) * v;
        }
        for (f, &v) in self.faces[..self.bulk].iter().zip(&q) {
            let speed = (v / f.area).abs();
            s.peak_speed_m_s = s.peak_speed_m_s.max(speed);
            net[f.a] -= v;
            net[f.b] += v;
            work += self.lift(f, state) * v;
            for i in [f.a, f.b] {
                let spec = &d.materials[d.cells[i].material].spec;
                let b = spec.air_gap.unwrap().thickness_mm * 0.001;
                s.peak_re_gap = s.peak_re_gap.max(self.density * b * speed / MU);
                s.peak_cell_peclet = s
                    .peak_cell_peclet
                    .max(self.capacity * speed * d.leaves[i].width(f.axis) / spec.lambda_dry);
                s.peak_buoyancy_fraction = s
                    .peak_buoyancy_fraction
                    .max((self.buoyancy(state[i]) / (self.density * G)).abs());
            }
        }
        s.max_volume_defect_m3_s = net.iter().map(|x| x.abs()).fold(0., f64::max);
        s.work_error_w = (work - s.dissipation_w).abs();
        s
    }
}
#[path = "cavity_audit.rs"]
mod audit_flow;
pub use audit_flow::{audit, reference};
