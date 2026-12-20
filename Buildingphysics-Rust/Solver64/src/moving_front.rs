//! Directional, conservative adaptation during a transient simulation.
//! The base cells and permanent zones stay in place. Slopes, margins and
//! sizes are physical, independent of the number of leaves per column.
//! A mesh is changed only between accepted time intervals.
use super::*;
use crate::{
    project::MovingFront,
    tree::{Leaf, Mesh},
};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stats {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub readouts: Vec<super::front_log::Epoch>,
    pub axis: usize,
    pub checks: u64,
    pub changes: u64,
    pub refines: u64,
    pub merges: u64,
    pub min_cells: usize,
    pub max_cells: usize,
    pub current_cells: usize,
    pub min_width_mm: f64,
    pub intervals: u64,
    pub cell_intervals: u64,
    pub peak_mass_transfer_kg: f64,
    pub peak_heat_transfer_j: f64,
    pub peak_film_transfer_kg: f64,
    pub peak_film_heat_transfer_j: f64,
    pub sum_abs_mass_transfer_kg: f64,
    pub sum_abs_heat_transfer_j: f64,
    pub peak_storage_residual_kg_m3: f64,
    pub peak_storage_residual_j_m3: f64,
}
impl Stats {
    pub(super) fn start(d: &Domain, p: &Project, q: MovingFront) -> Result<Self> {
        q.check(p)?;
        let axis = p.refinement_axes.iter().position(|&b| b).unwrap();
        ensure!(
            d.cells.len() <= q.max_cells,
            "Das Anfangsnetz überschreitet die Zellgrenze der Frontverfolgung."
        );
        ensure!(
            d.cells.iter().all(|c| {
                let m = &d.materials[c.material];
                !m.spec.has_pools()
                    && !m.multiple()
                    && m.spec.adsorption.is_empty()
                    && m.spec.slow_fraction == 0.
                    && m.rpm.is_none()
                    && m.spec.air_gap.is_none()
            }),
            "Frontverfolgung erfordert einwertige Kennlinien ohne Hysterese, verzögerte Bindung oder Luftspalte."
        );
        ensure!(
            d.faces
                .iter()
                .all(|s| s.axis == axis
                    || !d.conditions[s.bc].rain_panel.is_some_and(|v| v.per_face)),
            "Bei örtlichem Schlagregen muss die Teilungsrichtung normal zur beregneten Fläche liegen."
        );
        let n = d.cells.len();
        Ok(Self {
            readouts: vec![],
            axis,
            checks: 0,
            changes: 0,
            refines: 0,
            merges: 0,
            min_cells: n,
            max_cells: n,
            current_cells: n,
            min_width_mm: min_width(&d.leaves, axis),
            intervals: 0,
            cell_intervals: 0,
            peak_mass_transfer_kg: 0.,
            peak_heat_transfer_j: 0.,
            peak_film_transfer_kg: 0.,
            peak_film_heat_transfer_j: 0.,
            sum_abs_mass_transfer_kg: 0.,
            sum_abs_heat_transfer_j: 0.,
            peak_storage_residual_kg_m3: 0.,
            peak_storage_residual_j_m3: 0.,
        })
    }
}
fn min_width(cells: &[Leaf], axis: usize) -> f64 {
    cells
        .iter()
        .map(|x| x.width(axis) * 1000.)
        .fold(f64::INFINITY, f64::min)
}
fn column(p: &Project, axis: usize) -> impl Fn(usize) -> usize + use<> {
    let n = p.shape();
    let stride: usize = n[..axis].iter().product();
    let span = n[axis];
    move |id| id - (id / stride % span) * stride
}
fn center(v: Leaf, axis: usize) -> f64 {
    (v.hi[axis] + v.lo[axis]) * 0.5
}
fn minmod(a: f64, b: f64) -> f64 {
    if a * b > 0. {
        a.signum() * a.abs().min(b.abs())
    } else {
        0.
    }
}

struct Bands {
    axis: usize,
    ranges: HashMap<usize, Vec<[f64; 2]>>,
}
impl Bands {
    fn new(axis: usize) -> Self {
        Self {
            axis,
            ranges: HashMap::new(),
        }
    }
    fn add(&mut self, c: usize, x: f64, radius: f64) {
        self.ranges
            .entry(c)
            .or_default()
            .push([x - radius, x + radius]);
    }
    fn mesh(mut self, p: &Project, q: MovingFront) -> Result<Mesh> {
        let a = self.axis;
        let id = column(p, a);
        for r in self.ranges.values_mut() {
            r.sort_unstable_by(|u, v| u[0].total_cmp(&v[0]));
            let mut j = 0;
            for k in 1..r.len() {
                if r[k][0] <= r[j][1] + 1e-12 {
                    r[j][1] = r[j][1].max(r[k][1]);
                } else {
                    j += 1;
                    r[j] = r[k];
                }
            }
            r.truncate(j + 1);
        }
        let target = q.width_mm * 0.001;
        let mesh = Mesh::marked(p, |v| {
            let dims = if p.is_3d { 3 } else { 2 };
            if v.width(a) <= target + 1e-12
                || q.region_m.is_some_and(|[lo, hi]| {
                    (0..dims).any(|k| v.hi[k] <= lo[k] + 1e-12 || v.lo[k] >= hi[k] - 1e-12)
                })
            {
                return false;
            }
            let Some(r) = self.ranges.get(&id(v.root)) else {
                return false;
            };
            let k = r.partition_point(|x| x[1] <= v.lo[a] + 1e-12);
            k < r.len() && r[k][0] < v.hi[a] - 1e-12
        })?;
        ensure!(
            mesh.leaves.len() <= q.max_cells,
            "Dynamisches Netz braucht {} Zellen, erlaubt sind {}. Größere Zielweite wählen oder die Zellgrenze erhöhen.",
            mesh.leaves.len(),
            q.max_cells
        );
        Ok(mesh)
    }
}

impl Domain {
    pub(super) fn revision(&self) -> u64 {
        self.movement.as_ref().map_or(0, |s| s.changes)
    }
    pub(super) fn face_bindings(&self) -> HashMap<usize, usize> {
        self.faces
            .iter()
            .map(|s| {
                (
                    6 * self.cells[s.i].id + 2 * s.axis + usize::from(s.upper),
                    s.bc,
                )
            })
            .collect()
    }
    fn mark_bands(
        &self,
        p: &Project,
        fields: &[(usize, Field)],
        loads: &[Load],
        axis: usize,
        q: MovingFront,
    ) -> Bands {
        let mut b = Bands::new(axis);
        let id = column(p, axis);
        // Keep at least one target-width cell on both sides of the feature.
        let margin = 0.001 * q.margin_mm.max(q.width_mm);
        for e in self.edges.iter().filter(|e| e.axis == axis) {
            let v = self.leaves[e.a];
            let u = self.leaves[e.b];
            let f = fields[e.a].1;
            let g = fields[e.b].1;
            let mm = 1000. * (e.da + e.db);
            let mut ratio = if e.moisture_continuous() {
                (f.rh - g.rh).abs() / (mm * q.rh_pp_per_mm)
            } else {
                0.
            };
            // Unlike materials may have different equilibrium water contents.
            // A jump in w across a material interface alone is not a front.
            if self.cells[e.a].material == self.cells[e.b].material {
                ratio = ratio.max((f.water - g.water).abs() / (mm * q.water_per_mm));
            }
            let threshold = if v.level.max(u.level) > 0 { 0.5 } else { 1. };
            if ratio >= threshold {
                let x = v.lo[axis].max(u.lo[axis]);
                b.add(id(v.root), x, margin);
            }
        }
        for f in &self.faces {
            let bc = &self.conditions[f.bc];
            let incident = loads[f.bc].incident;
            let liquid = incident > 0.
                || self.film_stock(f.index) > 1e-12
                || (bc.kind == Kind::Fixed && bc.rh >= 99.999);
            if liquid && f.axis == axis {
                let v = self.leaves[f.i];
                b.add(
                    id(v.root),
                    if f.upper { v.hi[axis] } else { v.lo[axis] },
                    margin,
                );
            }
        }
        b
    }
    /// Limited reconstruction for subdivision, in conserved coordinates.
    /// The sensible heat carried with the water increment is essential for
    /// invariance of an isothermal wetting trajectory. Bound the temperature
    /// slope by the lowest capacity within this cell.
    fn transfer_slopes(&self, fields: &[(usize, Field)], axis: usize) -> Vec<[f64; 2]> {
        let mut nb = vec![[None; 2]; self.cells.len()];
        for e in self.edges.iter().filter(|e| e.axis == axis) {
            if self.cells[e.a].material != self.cells[e.b].material {
                continue;
            }
            let right = usize::from(self.leaves[e.b].lo[axis] > self.leaves[e.a].lo[axis]);
            nb[e.a][right] = Some(e.b);
            nb[e.b][1 - right] = Some(e.a);
        }
        nb.iter()
            .enumerate()
            .map(|(i, &row)| {
                let [Some(a), Some(b)] = row else {
                    return [0.; 2];
                };
                let x = center(self.leaves[i], axis);
                let l = x - center(self.leaves[a], axis);
                let r = center(self.leaves[b], axis) - x;
                let f = fields[i].1;
                let dw = minmod(
                    (f.water - fields[a].1.water) / l,
                    (fields[b].1.water - f.water) / r,
                );
                let dt = minmod((f.t - fields[a].1.t) / l, (fields[b].1.t - f.t) / r);
                let cap =
                    self.state_capacity(i, f.water - 0.5 * self.leaves[i].width(axis) * dw.abs());
                [dw, (cap * dt + CW * f.t * dw) / MEGA]
            })
            .collect()
    }
    fn map_state(
        &self,
        mesh: &Mesh,
        state: &[f64],
        fields: &[(usize, Field)],
        stats: &mut Stats,
    ) -> Result<Vec<f64>> {
        let axis = stats.axis;
        let slopes = self.transfer_slopes(fields, axis);
        let mut next = Vec::with_capacity(2 * mesh.leaves.len());
        let mut i = 0;
        let mut j = 0;
        // Both meshes are ordered by root then lower coordinate. The two
        // dyadic partitions are nested within each common ancestor.
        while i < self.leaves.len() && j < mesh.leaves.len() {
            let prev = self.leaves[i];
            let new = mesh.leaves[j];
            ensure!(
                prev.root == new.root && prev.lo[axis] == new.lo[axis],
                "Netzübertragung am Zellanfang"
            );
            let mut u = i + 1;
            let mut v = j + 1;
            if prev == new {
                next.extend_from_slice(&state[2 * i..2 * i + 2]);
            } else if prev.level > new.level {
                let mut avg = [0.; 2];
                while self.leaves[u - 1].hi[axis] < new.hi[axis] {
                    ensure!(
                        u < self.leaves.len() && self.leaves[u].root == prev.root,
                        "Grenze beim Zusammenlegen"
                    );
                    u += 1;
                }
                stats.merges += (u - i - 1) as u64;
                for k in i..u {
                    let fraction =
                        2f64.powi(i32::from(new.level) - i32::from(self.leaves[k].level));
                    for h in 0..2 {
                        avg[h] += state[2 * k + h] * fraction;
                    }
                }
                next.extend(avg);
            } else {
                while mesh.leaves[v - 1].hi[axis] < prev.hi[axis] {
                    ensure!(
                        v < mesh.leaves.len() && mesh.leaves[v].root == prev.root,
                        "Grenze beim Unterteilen"
                    );
                    v += 1;
                }
                stats.refines += (v - j - 1) as u64;
                for w in &mesh.leaves[j..v] {
                    let delta = center(*w, axis) - center(prev, axis);
                    for h in 0..2 {
                        next.push(state[2 * i + h] + slopes[i][h] * delta);
                    }
                }
            }
            ensure!(
                self.leaves[u - 1].hi[axis] == mesh.leaves[v - 1].hi[axis],
                "Netzübertragung am Zellende"
            );
            if prev != new {
                let volume = prev.volume().max(new.volume());
                for h in 0..2 {
                    let a = (i..u)
                        .map(|k| state[2 * k + h] * self.leaves[k].volume())
                        .sum::<f64>();
                    let b = (j..v)
                        .map(|k| next[2 * k + h] * mesh.leaves[k].volume())
                        .sum::<f64>();
                    let gap = (a - b).abs() / volume;
                    if h == 0 {
                        stats.peak_storage_residual_kg_m3 =
                            stats.peak_storage_residual_kg_m3.max(gap);
                    } else {
                        stats.peak_storage_residual_j_m3 =
                            stats.peak_storage_residual_j_m3.max(gap * MEGA);
                    }
                    ensure!(
                        gap < 1e-8 * (1. + a.abs() / volume),
                        "Lokale Speicherbilanz beim Netzwechsel verletzt"
                    );
                }
            }
            i = u;
            j = v;
        }
        ensure!(
            i == self.leaves.len() && j == mesh.leaves.len(),
            "Unvollständige Netzübertragung"
        );
        Ok(next)
    }
    fn map_film(&self, next: &Domain, axis: usize) -> Result<()> {
        if self.films.is_empty() {
            return Ok(());
        }
        let key = |s: &Surface, d: &Domain| 6 * d.cells[s.i].id + 2 * s.axis + usize::from(s.upper);
        let mut indices: HashMap<usize, Vec<usize>> = HashMap::new();
        for f in &self.faces {
            indices.entry(key(f, self)).or_default().push(f.index);
        }
        for f in &next.faces {
            let target = next.leaves[f.i];
            let mut m = 0.;
            let mut mt = 0.;
            let mut area = 0.;
            let Some(group) = indices.get(&key(f, next)) else {
                bail!("Oberflächenzuordnung beim Netzwechsel");
            };
            for &j in group {
                let s = &self.faces[j];
                let old = self.leaves[s.i];
                if f.axis != axis
                    && (target.hi[axis] <= old.lo[axis] || old.hi[axis] <= target.lo[axis])
                {
                    continue;
                }
                let a = f.area.min(s.area);
                let stock = self.films[j].get();
                m += stock.mass * a;
                mt += stock.mass * a * stock.t;
                area += a;
            }
            ensure!(
                (area / f.area - 1.).abs() < 1e-8,
                "Flächendeckung beim Übertragen des Wasserfilms"
            );
            if m > 0. {
                next.films[f.index].set(film::Film {
                    mass: m / area,
                    t: mt / m,
                });
            }
        }
        Ok(())
    }
    fn change_mesh(
        &mut self,
        p: &Project,
        state: &mut Vec<f64>,
        fields: &[(usize, Field)],
        mesh: Mesh,
        mut stats: Stats,
    ) -> Result<()> {
        let y = self.map_state(&mesh, state, fields, &mut stats)?;
        let before = self.totals(state);
        let film = self.film_inventory();
        let overshoot = self.bounds(state);
        let materials = std::mem::take(&mut self.materials);
        let mut new = Self::assemble(p, materials, mesh, Some(self), false)?;
        ensure!(
            (new.outdoor_area - self.outdoor_area).abs() < 1e-9 * (1. + self.outdoor_area)
                && self.flux_meters.len() == new.flux_meters.len()
                && self.conditions.len() == new.conditions.len(),
            "Außenflächen beim Netzwechsel"
        );
        self.map_film(&new, stats.axis)?;
        for (now, old) in new.flux_meters.iter().zip(&self.flux_meters) {
            now.continue_from(old);
        }
        new.energy_ledger = self.energy_ledger.take();
        new.study_clock = self.study_clock.take();
        new.iterations.set(self.iterations.get());
        let after = new.totals(&y);
        let wet = new.film_inventory();
        let m = (after[0] - before[0]).abs();
        let h = (after[1] - before[1]).abs() * MEGA;
        let mf = (wet[0] - film[0]).abs();
        let hf = (wet[1] - film[1]).abs();
        ensure!(
            m < 2e-10 * (1. + before[0])
                && h < 2e-4 * (1. + before[1].abs())
                && mf < 2e-10 * (1. + film[0])
                && hf < 2e-4 + 2e-10 * film[1].abs()
                && new.bounds(&y) <= overshoot + 1e-8
                && y.iter().all(|v| v.is_finite()),
            "Wasser-, Energie- oder Bereichsfehler beim Netzwechsel"
        );
        stats.changes += 1;
        stats.peak_mass_transfer_kg = stats.peak_mass_transfer_kg.max(m);
        stats.peak_heat_transfer_j = stats.peak_heat_transfer_j.max(h);
        stats.peak_film_transfer_kg = stats.peak_film_transfer_kg.max(mf);
        stats.peak_film_heat_transfer_j = stats.peak_film_heat_transfer_j.max(hf);
        stats.sum_abs_mass_transfer_kg += m + mf;
        stats.sum_abs_heat_transfer_j += h + hf;
        stats.min_width_mm = stats.min_width_mm.min(min_width(&new.leaves, stats.axis));
        stats.min_cells = stats.min_cells.min(new.cells.len());
        stats.max_cells = stats.max_cells.max(new.cells.len());
        stats.current_cells = new.cells.len();
        new.movement = Some(stats);
        *self = new;
        *state = y;
        Ok(())
    }
    /// Called only on accepted states, before the next nominal interval.
    pub(super) fn adapt_front(
        &mut self,
        p: &Project,
        state: &mut Vec<f64>,
        loads: &[Load],
        force: bool,
    ) -> Result<()> {
        let Some(q) = p.moving_front else {
            return Ok(());
        };
        let mut s = self
            .movement
            .take()
            .ok_or_else(|| anyhow::anyhow!("Fehlende Netzhistorie"))?;
        if force || s.intervals % q.every_steps as u64 == 0 {
            s.checks += 1;
            let fields = self.fields(state);
            let ranges = self.mark_bands(p, &fields, loads, s.axis, q);
            let mesh = ranges.mesh(p, q)?;
            if mesh.leaves != self.leaves {
                self.change_mesh(p, state, &fields, mesh, s)?;
                s = self.movement.take().unwrap();
            }
        }
        s.intervals += 1;
        s.cell_intervals += self.cells.len() as u64;
        self.movement = Some(s);
        Ok(())
    }
}
impl Outcome {
    /// Rebuild each advertised tree from its ancestors. This checks coverage,
    /// ordering, unchanged material boundaries, permanent zones and 2:1 balance
    /// before the viewer uses per-frame indices.
    pub(crate) fn check_moving_mesh(&self) -> Result<()> {
        let p = &self.project;
        let Some(q) = p.moving_front else {
            ensure!(
                self.movement.is_none() && self.frames.iter().all(|f| f.moving_leaves.is_empty()),
                "Unerwartetes zeitabhängiges Netz"
            );
            return Ok(());
        };
        q.check(p)?;
        let Some(s) = self.movement.as_ref() else {
            bail!("Fehlende Statistik der Frontverfolgung")
        };
        self.check_front_log(s)?;
        let axis = p.refinement_axes.iter().position(|v| *v).unwrap();
        ensure!(
            s.axis == axis
                && self
                    .frames
                    .last()
                    .is_some_and(|f| f.moving_leaves == self.leaves)
                && s.current_cells == self.leaves.len()
                && s.current_cells > 0
                && s.max_cells <= q.max_cells,
            "Endnetz und Projekt stimmen nicht überein"
        );
        for f in &self.frames {
            let cells = &f.moving_leaves;
            ensure!(
                cells.len() == f.local.len()
                    && !cells.is_empty()
                    && cells.len() <= s.max_cells
                    && cells.len() >= s.min_cells,
                "Zellzahl im Verlauf"
            );
            let mut split = std::collections::HashSet::new();
            for w in cells {
                ensure!(
                    w.level <= crate::tree::MAX_DEPTH
                        && p.cells.get(w.root).is_some_and(Option::is_some),
                    "Unbekannte Zelle im Verlauf"
                );
                let r = crate::project::coordinates(p.shape(), w.root)[axis];
                let mut a = p.axes[axis][r];
                let mut b = p.axes[axis][r + 1];
                for level in 0..w.level {
                    split.insert((w.root, level, a.to_bits()));
                    let m = 0.5 * (a + b);
                    if w.lo[axis] >= m {
                        a = m;
                    } else {
                        b = m;
                    }
                }
            }
            let rebuilt = Mesh::marked(p, |v| {
                split.contains(&(v.root, v.level, v.lo[axis].to_bits()))
            })?;
            ensure!(
                &rebuilt.leaves == cells,
                "Zellgrenzen des dynamischen Netzes ungültig"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solver::rain_clock::tests::specimen;
    use crate::{
        project::{FluxProbe, Probe, WeatherMode},
        time_window::Interval,
    };

    fn band() -> MovingFront {
        MovingFront {
            region_m: None,
            width_mm: 0.6,
            margin_mm: 2.4,
            rh_pp_per_mm: 1e4,
            water_per_mm: 1e4,
            every_steps: 1,
            max_cells: 1000,
        }
    }

    #[test]
    fn exact_restriction_film_and_isothermal_prolongation_all_axes() -> Result<()> {
        for dim in [2, 3] {
            for axis in 0..dim {
                let (mut p, _) = specimen()?;
                p.is_3d = dim == 3;
                p.axes = [
                    vec![-0.22, -0.05, 0.2],
                    vec![0., 0.005, 0.03],
                    if dim == 2 {
                        vec![0., 1.]
                    } else {
                        vec![0., 0.03, 0.19]
                    },
                ];
                p.axes[axis] = vec![0., 0.01, 0.027, 0.04];
                p.cells = vec![Some(0); p.shape().into_iter().product()];
                p.refinement_axes = std::array::from_fn(|i| i == axis);
                p.moving_front = Some(band());
                let b = (axis + 1) % dim;
                p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
                for j in [2 * axis, 2 * b] {
                    p.boundaries[j] = Boundary::new(Kind::Outdoor);
                    p.boundaries[j].film_capacity = 0.1;
                }
                p.overrides.insert(2 * b, p.boundaries[2 * b].clone());
                let mut d = Domain::new(&p, false)?;
                let mut y = d.initial(19., 50.);
                let a = d.initial_water(0, 19., 0.44);
                let slope = (d.initial_water(0, 19., 0.8) - a) / 0.04;
                assert!(slope > 0.);
                for (i, u) in d.leaves.iter().enumerate() {
                    y[2 * i] = a + slope * center(*u, axis);
                    y[2 * i + 1] = d.state_energy(i, 19., y[2 * i]);
                }
                for f in &d.faces {
                    d.films[f.index].set(film::Film {
                        mass: 0.012 + 0.001 * f.i as f64,
                        t: 17. + f.i as f64,
                    });
                }
                let film0 = d.film_inventory();
                let before = y.clone();
                let n = d.cells.len();
                let id = column(&p, axis);
                let mut diff = 0.;
                for onset in [Some(0.018), Some(0.006), Some(0.034), None] {
                    let mut r = Bands::new(axis);
                    if let Some(loc) = onset {
                        r.add(id(0), loc, 0.003);
                    }
                    let m = r.mesh(&p, band())?;
                    let s = d.movement.take().unwrap();
                    let fields = d.fields(&y);
                    d.change_mesh(&p, &mut y, &fields, m, s)?;
                    for (i, u) in d.leaves.iter().enumerate() {
                        assert!((d.temperature(i, &y[2 * i..]) - 19.).abs() < 1e-10);
                        if onset == Some(0.018) && u.lo[axis] >= 0.01 && u.hi[axis] <= 0.027 {
                            assert!((a + slope * center(*u, axis) - y[2 * i]).abs() < 1e-10);
                        }
                    }
                    let f = d.film_inventory();
                    assert!((f[0] - film0[0]).abs() < 1e-11 && (f[1] - film0[1]).abs() < 1e-8);
                    if onset == Some(0.018) {
                        // Give tangential film patches different temperatures
                        // before merging and preserve their weighted energy.
                        let sides: Vec<_> = d
                            .faces
                            .iter()
                            .filter(|s| s.axis == b && s.area > 0. && d.cells[s.i].id == 0)
                            .collect();
                        if sides.len() > 1 {
                            let u = sides[0];
                            let v = sides[1];
                            let mut w = d.films[u.index].get();
                            w.t += 1.;
                            d.films[u.index].set(w);
                            let mut w = d.films[v.index].get();
                            w.t -= u.area / v.area;
                            d.films[v.index].set(w);
                            diff += 1.;
                        }
                    }
                }
                assert_eq!(y.len(), n * 2);
                for (u, v) in y.iter().zip(&before) {
                    assert!((u - v).abs() < 2e-10);
                }
                let s = d.movement.unwrap();
                assert!(s.max_cells > n && s.merges == s.refines && diff > 0.);
            }
        }
        Ok(())
    }

    fn pulse(three: bool) -> Result<(Project, Weather)> {
        let (mut p, mut w) = specimen()?;
        p.is_3d = three;
        p.axes = [
            vec![0., 0.008, 0.015, 0.027],
            vec![0., 0.018, 0.055],
            if three {
                vec![0., 0.012, 0.035]
            } else {
                vec![0., 1.]
            },
        ];
        p.cells = vec![Some(0); p.shape().into_iter().product()];
        p.refinement_axes = [true, false, false];
        p.moving_front = Some(band());
        p.component_balance = true;
        p.boundaries[0].retained = 0.9;
        p.initial_t = 20.;
        p.initial_rh = 50.;
        p.output_hours = 1;
        p.probes = vec![Probe {
            name: "Kopf".into(),
            material: Some(0),
            cylinder_axis: None,
            xyz: [0.008, 0.012, 0.01],
            size: [0.015, 0.012, 0.01],
        }];
        p.flux_probes = vec![FluxProbe {
            name: "Fassade".into(),
            axis: 0,
            under_coating: false,
            lo: [0.; 3],
            hi: [0., 0.055, *p.axes[2].last().unwrap()],
        }];
        p.climate.mode = WeatherMode::Csv;
        p.climate.csv_range = Some(Interval {
            from: "2018-01-01 00:00".into(),
            until: "2018-01-01 07:00".into(),
            warmup_hours: 0,
        });
        w.hours[0].wdr_mm = Some(0.);
        Ok((p, w))
    }
    #[test]
    fn pulse_keeps_budgets_reversible_mesh_and_actual_snapshot_layouts() -> Result<()> {
        for three in [false, true] {
            let (mut p, w) = pulse(three)?;
            p.sdirk2 = three;
            let out = run(p.clone(), w.clone(), &|_, _| Ok(()))?;
            out.audit_saved()?;
            let s = out.movement.as_ref().unwrap();
            assert!(s.changes >= 4 && s.merges == s.refines && s.max_cells > s.current_cells);
            assert!(s.sum_abs_mass_transfer_kg < 1e-11 && s.sum_abs_heat_transfer_j < 1e-5);
            assert_ne!(
                out.frames[1].moving_leaves.len(),
                out.frames[2].moving_leaves.len()
            );
            assert!(
                out.frames
                    .iter()
                    .all(|f| f.moving_leaves.len() == f.local.len())
            );
            for x in &out.readings {
                let area = out.outdoor_area_m2;
                let start = &out.readings[0];
                assert!(
                    ((x.water_kg - start.water_kg) / area - x.flux_integrals[0][0]).abs() < 2e-6
                );
                assert!(
                    ((x.enthalpy_j - start.enthalpy_j) / area - x.flux_integrals[0][1]).abs() < 2.
                );
                assert!(x.components.is_some());
                assert!(x.mass_defect_kg.abs() < 2e-6 * area && x.heat_defect_j.abs() < 2. * area);
            }
            p.climate.csv_range = Some(Interval {
                from: "2018-01-01 02:00".into(),
                until: "2018-01-01 07:00".into(),
                warmup_hours: 2,
            });
            let cut = run(p, w, &|_, _| Ok(()))?;
            cut.audit_saved()?;
            for (a, b) in out.readings[2..].iter().zip(&cut.readings) {
                assert_eq!(a.values, b.values);
                assert_eq!(a.enthalpy_j, b.enthalpy_j);
                for j in 0..2 {
                    assert!(
                        (a.flux_integrals[0][j]
                            - out.readings[2].flux_integrals[0][j]
                            - b.flux_integrals[0][j])
                            .abs()
                            < 1e-6
                    );
                }
            }
            let mut u: Outcome = serde_json::from_slice(&serde_json::to_vec(&out)?)?;
            u.audit_saved()?;
            u.frames[2].moving_leaves[0].hi[0] += 0.00001;
            assert!(u.check_observations().is_err());
        }
        Ok(())
    }

    #[test]
    fn storage_jump_marks_the_same_physical_column_only() -> Result<()> {
        let (mut p, _) = pulse(true)?;
        p.moving_front.as_mut().unwrap().water_per_mm = 0.2;
        let mut d = Domain::new(&p, false)?;
        let mut y = d.initial(15., 50.);
        y[0] = d.initial_water(0, 15., 0.998);
        y[1] = d.state_energy(0, 15., y[0]);
        let l = d.loads(None, 0., 0.);
        d.adapt_front(&p, &mut y, &l, true)?;
        let n = |r| d.leaves.iter().filter(|x| x.root == r).count();
        assert!(n(0) >= 8 && n(1) >= 8 && n(3) < n(0) && n(9) < n(3));
        assert!(d.leaves.iter().all(|v| v.width(0) > 0.));
        Ok(())
    }

    #[test]
    fn bounded_strip_does_not_replace_permanent_zones_or_block_balancing() -> Result<()> {
        for three in [false, true] {
            let (mut p, w) = pulse(three)?;
            let limits = [[0., 0., 0.], [0.008, 0.018, 0.012]];
            p.moving_front.as_mut().unwrap().region_m = Some(limits);
            let mut bands = Bands::new(0);
            let id = column(&p, 0);
            for j in 0..p.cells.len() {
                bands.add(id(j), 0.01, 2.0)
            }
            let mesh = bands.mesh(&p, p.moving_front.unwrap())?;
            let deepest = |r| {
                mesh.leaves
                    .iter()
                    .filter(|v| v.root == r)
                    .map(|v| v.level)
                    .max()
                    .unwrap()
            };
            assert_eq!(deepest(0), 4);
            // The common face is balanced, with no superfluous full-depth marking.
            assert_eq!(deepest(1), 3);
            assert_eq!(deepest(3), 3);
            if three {
                assert_eq!(deepest(6), 3);
                assert_eq!(deepest(9), 2);
            }
            for (i, row) in mesh.neighbors.iter().enumerate() {
                for &j in row.iter().flatten() {
                    assert!(mesh.leaves[i].level.abs_diff(mesh.leaves[j].level) <= 1);
                }
            }
            p.zones.push(crate::tree::Zone {
                lo: [0.015, 0.018, 0.],
                hi: [0.027, 0.055, 1.],
                depth: 3,
            });
            let out = run(p.clone(), w, &|_, _| Ok(()))?;
            out.audit_saved()?;
            assert!(out.frames.iter().all(|f| {
                f.moving_leaves
                    .iter()
                    .filter(|x| x.root == 5)
                    .all(|x| x.level >= 3)
            }));
            assert!(out.movement.as_ref().unwrap().changes > 0);
            for region in [
                [[2.; 3], [3.; 3]],
                [[0.; 3], [0.; 3]],
                [[0.; 3], [f64::NAN; 3]],
            ] {
                p.moving_front.as_mut().unwrap().region_m = Some(region);
                assert!(p.validate().is_err());
            }
            p.cells[0] = None;
            p.moving_front.as_mut().unwrap().region_m = Some(limits);
            assert!(p.moving_front.unwrap().check(&p).is_err());
        }
        Ok(())
    }

    #[test]
    fn thick_root_can_reach_submillimetre_width_while_recording_actual_support() -> Result<()> {
        let (mut p, _) = pulse(true)?;
        p.axes[0][3] = 0.265;
        let mut b = Bands::new(0);
        b.add(0, 0.123, 0.002);
        let mut q = p.moving_front.unwrap();
        q.width_mm = 0.1;
        let mesh = b.mesh(&p, q)?;
        assert!(
            mesh.leaves
                .iter()
                .any(|v| v.level == 12 && v.lo[0] <= 0.123 && v.hi[0] > 0.123)
        );
        assert!(mesh.leaves.len() < 1000);
        q.width_mm = 0.05;
        let mut b = Bands::new(0);
        b.add(0, 0.123, 0.002);
        assert!(b.mesh(&p, q).is_err());
        let (p, w2) = pulse(true)?;
        let mut out = run(p, w2, &|_, _| Ok(()))?;
        let s = out.movement.as_ref().unwrap();
        assert_eq!(s.readouts.len(), out.readings.len());
        for (f, l) in out.frames.iter().zip(&s.readouts) {
            assert_eq!(f.moving_leaves.len(), l.cells);
            let q = &out.project.probes[0];
            let cells: Vec<_> = f
                .moving_leaves
                .iter()
                .filter_map(|v| q.hit(v.lo, v.hi).map(|h| (v, h.measure)))
                .collect();
            assert_eq!(cells.len(), l.probes[0].cells);
            let expected = cells
                .iter()
                .map(|(v, h)| h * (1.0 - h / v.volume()))
                .sum::<f64>()
                / q.size.iter().product::<f64>();
            assert!(
                (expected - l.probes[0].support.outside_volume_fraction.unwrap()).abs() < 1e-12
            );
        }
        let mut buf = vec![];
        out.write_front(&mut buf)?;
        let mut csv = csv::Reader::from_reader(&buf[..]);
        let rows: Vec<_> = csv.records().collect::<std::result::Result<_, _>>()?;
        assert_eq!(rows.len(), s.readouts.len());
        assert_eq!(&rows[0][3], "Kopf");
        out.movement.as_mut().unwrap().readouts[0].cells += 1;
        assert!(out.check_observations().is_err());
        Ok(())
    }

    #[test]
    fn strict_cap_and_nonconservative_states_are_rejected() -> Result<()> {
        let (mut p, w) = pulse(false)?;
        p.moving_front.as_mut().unwrap().max_cells = p.cells.len();
        assert!(run(p.clone(), w, &|_, _| Ok(())).is_err());
        p.mixed_pressure = true;
        assert!(p.validate().is_err());
        p.mixed_pressure = false;
        p.refinement_axes = [true, true, false];
        assert!(p.validate().is_err());
        p.refinement_axes = [true, false, false];
        p.moving_front.as_mut().unwrap().water_per_mm = f64::NAN;
        assert!(p.validate().is_err());
        Ok(())
    }
}
