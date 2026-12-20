//! Cumulative water and enthalpy flux through a rectangular physical plane.
//! Integrate the accepted finite-volume flux itself (including upwind and
//! latent terms), not a gradient estimated afterwards from exported fields.
use super::*;
use crate::{project::FluxProbe, tree::Leaf};
use std::cell::Cell as Slot;
use std::collections::BTreeSet;

struct Term {
    exterior: bool,
    index: usize,
    weight: f64,
}
pub(super) struct Meter {
    under_coating: bool,
    terms: Vec<Term>,
    endpoint: Slot<Option<[f64; 2]>>,
    accepted: Slot<[f64; 2]>,
    pending: Slot<[f64; 2]>,
}

impl Meter {
    pub(super) fn continue_from(&self,previous:&Self) {
        self.accepted.set(previous.accepted.get());
        self.endpoint.set(previous.endpoint.get());
        self.pending.set(previous.pending.get());
    }
    pub(super) fn restart(&self){
        // Flux totals start from zero, the last actual interface state remains.
        self.accepted.take();
        self.pending.take();
    }
    pub(super) fn build(
        p: &Project,
        leaves: &[Leaf],
        edges: &[Link],
        faces: &[Surface],
    ) -> Result<Vec<Meter>> {
        ensure!(p.flux_probes.len() <= 256, "Maximal 256 Flussmessflächen");
        let mut names = BTreeSet::new();
        p.flux_probes.iter().map(|g| {
            ensure!(!g.name.trim().is_empty() && names.insert(g.name.trim())
                && g.axis<(if p.is_3d {3}else{2}) && g.lo.iter().chain(&g.hi).all(|x|x.is_finite())
                && (0..3).all(|i|if i==g.axis { g.lo[i]==g.hi[i] } else {g.lo[i]<g.hi[i]}),
                "Ungültige oder doppelte Flussmessfläche {}",g.name);
            let area: f64=(0..3).filter(|i|*i!=g.axis).map(|i|g.hi[i]-g.lo[i]).product();
            ensure!(area.is_finite() && area>0.,"Zu kleine Messfläche {}",g.name);
            let mut covered=0.;
            let mut terms=Vec::new();
            let mut add=|exterior,index,lo,hi,x:f64,full:f64,sign:f64| {
                if (x-g.lo[g.axis]).abs()>1e-10{return;}
                let a=overlap(g,lo,hi);
                if a>0. {
                    covered+=a;
                    terms.push(Term{exterior,index,weight:sign*a/(full*area)});
                }
            };
            for (i,e) in edges.iter().enumerate().filter(|(_,e)|e.axis==g.axis) {
                // In the nonconforming case side a always denotes the finer leaf.
                let a=leaves[e.a];let b=leaves[e.b];
                let pos=a.lo[g.axis]<b.lo[g.axis];
                add(false,i,a.lo,a.hi,if pos{a.hi[g.axis]}else{a.lo[g.axis]},e.area,if pos {1.}else{-1.});
            }
            for (i,f) in faces.iter().enumerate().filter(|(_,f)|f.axis==g.axis) {
                let v=leaves[f.i];
                // Boundary values are signed from the environment into the cell.
                add(true,i,v.lo,v.hi,if f.upper{v.hi[g.axis]}else{v.lo[g.axis]},f.area,if f.upper{-1.}else{1.});
            }
            ensure!(!terms.is_empty() && (covered-area).abs()<=1e-8*area,
                "{} liegt nicht vollständig auf Zellflächen mit definiertem Fluss ({:.3} von {:.3} cm²). Lage oder Netz ändern.",g.name,covered*1e4,area*1e4);
            Ok(Meter{terms,under_coating:g.under_coating,endpoint:Slot::new(None),accepted:Slot::new([0.;2]),pending:Slot::new([0.;2])})
        }).collect()
    }
    fn integrate(&self, phase: &Sample, value: [f64; 2]) {
        if phase.first() {
            // Trial half-step. On rejection it is overwritten by the next trial.
            self.pending.set(value);
            return;
        }
        let last = self.accepted.get();
        let other = if matches!(phase, Sample::Second) {
            self.pending.take()
        } else {
            [0.; 2]
        };
        self.accepted
            .set(std::array::from_fn(|i| last[i] + other[i] + value[i]));
    }
}
fn overlap(g: &FluxProbe, lo: [f64; 3], hi: [f64; 3]) -> f64 {
    (0..3)
        .filter(|i| *i != g.axis)
        .map(|i| (hi[i].min(g.hi[i]) - lo[i].max(g.lo[i])).max(0.))
        .product()
}
impl Domain {
    pub(super) fn flux_values(&self) -> Vec<[f64; 2]> {
        self.flux_meters.iter().map(|m| m.accepted.get()).collect()
    }
    pub(super) fn face_states(&self) -> Vec<Option<[f64; 2]>> {
        self.flux_meters.iter().map(|m| m.endpoint.get()).collect()
    }
    pub(super) fn integrate_planes(&self, state: &[f64], loads: &[Load], dt: f64, phase: &Sample) {
        if self.flux_meters.is_empty() {
            return;
        }
        let old = self.trial_dt.replace(dt);
        let weight = phase.weight(dt);
        let field = self.locals(state);
        let moving = self.cavity.as_ref().map(|c| c.metered(self, &field, loads));
        for m in &self.flux_meters {
            let mut sum = [0.; 2];
            // End value of the last accepted substep with its actual applied
            // load. A uniform material plane has no constitutive surface
            // state. Do not silently substitute a neighboring cell there.
            let mut plane = [0.; 2];
            let mut resolved = self.physics.faces && !phase.first();
            for t in &m.terms {
                let [j, h] = if t.exterior {
                    let s = &self.faces[t.index];
                    if resolved {
                        let node = self.outer(s, field[s.i], loads[s.bc]);
                        plane[0] += node.t * t.weight.abs() * s.area;
                        let phi = if m.under_coating {
                            node.material_rh
                        } else {
                            node.rh
                        };
                        plane[1] += 100. * phi * t.weight.abs() * s.area;
                    }
                    let [j, h, _] = self.boundary_flux(s, field[s.i], loads);
                    [j, h]
                } else {
                    let e = &self.edges[t.index];
                    let (a, b) = self.face_pair(t.index, &field, None);
                    let paired=self.radiating_surface(t.index,&field);
                    if resolved {
                        let i = self.cells[e.a].material;
                        let j = self.cells[e.b].material;
                        resolved = i != j
                            && e.contact == [0.; 3]
                            && !(self.materials[i].spec.air_gap.is_some()
                                && self.materials[j].spec.air_gap.is_some());
                        if resolved {
                            let node = paired.map_or_else(||self.junction(e,a,b),|f|f.node);
                            plane[0] += node.t * t.weight.abs() * e.area;
                            plane[1] += 100. * node.rh * t.weight.abs() * e.area;
                        }
                    }
                    let mut flux=if let Some(f)=paired{
                        [e.area*f.node.mass,e.area*f.total/MEGA]
                    }else{
                        let mut v=self.flux(e,a,b);
                        if self.gap.is_some(){v[1]+=self.through_gas_w(t.index,&field)/MEGA;}
                        v
                    };
                    if let Some(x) = &moving {
                        for k in 0..2 {
                            flux[k] += x[t.index][k];
                        }
                    }
                    flux
                };
                sum[0] += j * t.weight * weight;
                sum[1] += h * t.weight * weight * MEGA;
            }
            m.integrate(phase, sum);
            if !phase.first() {
                m.endpoint.set(resolved.then_some(plane));
            }
        }
        self.trial_dt.set(old);
    }
}

impl Outcome {
    #[cfg(feature = "desktop")]
    pub fn flux_csv(&self, path: &std::path::Path) -> Result<()> {
        self.check_observations()?;
        let mut w = csv::Writer::from_path(path)?;
        w.write_record([
            "end_utc",
            "plane",
            "normal",
            "mass_kg_m2_s",
            "heat_W_m2",
            "mass_kg_m2",
            "heat_J_m2",
            "face_end_C",
            "face_end_RH_pct",
            "under_coating",
        ])?;
        for pair in self.readings.windows(2) {
            for (i, p) in self.project.flux_probes.iter().enumerate() {
                let a = pair[0].flux_integrals[i];
                let b = pair[1].flux_integrals[i];
                let mut name = p.name.clone();
                if name.trim_start().starts_with(['=', '+', '-', '@']) {
                    name.insert(0, '\'');
                }
                w.serialize((
                    pair[1].end.to_rfc3339(),
                    name,
                    ["X", "Y", "Z"][p.axis],
                    (b[0] - a[0]) / 3600.,
                    (b[1] - a[1]) / 3600.,
                    b[0],
                    b[1],
                    pair[1].face_states.get(i).copied().flatten().map(|v| v[0]),
                    pair[1].face_states.get(i).copied().flatten().map(|v| v[1]),
                    p.under_coating,
                ))?;
            }
        }
        w.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn slab() -> Result<Project> {
        let mut p = Project::demo()?;
        p.is_3d = false;
        p.gravity = false;
        p.layers.clear();
        p.contacts.clear();
        p.cells = vec![Some(0); 4];
        p.axes = [vec![0., 0.05, 0.1], vec![0., 0.4, 1.], vec![0., 1.]];
        p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
        p.boundaries[0] = Boundary::new(Kind::Indoor);
        p.boundaries[1] = Boundary::new(Kind::Indoor);
        p.flux_probes = [0., 0.05, 0.1]
            .into_iter()
            .map(|x| FluxProbe {
                name: format!("x{x}"),
                under_coating: false,
                axis: 0,
                lo: [x, 0., 0.],
                hi: [x, 1., 1.],
            })
            .collect();
        Ok(p)
    }
    #[test]
    fn flux_is_conservative_per_half_and_on_hanging_subfaces() -> Result<()> {
        for side in [0., 0.05] {
            let mut p = slab()?;
            p.zones = vec![crate::tree::Zone {
                lo: [side, 0., 0.],
                hi: [side + 0.05, 1., 1.],
                depth: 1,
            }];
            let d = Domain::new(&p, false)?;
            assert!(d.leaves.len() > 4);
            let mut state = d.initial(16., 65.);
            let mut l = d.loads(None, 0., 0.);
            l[0].t = 25.;
            l[0].rh = 0.72;
            l[1].t = 8.;
            l[1].rh = 0.38;
            let stored = |s: &[f64], left: bool| {
                let mut m = [0.; 2];
                for (i, c) in d.cells.iter().enumerate() {
                    if (d.leaves[i].hi[0] <= 0.0500000001) == left {
                        m[0] += s[i * 2] * c.volume;
                        m[1] += s[i * 2 + 1] * c.volume * MEGA;
                    }
                }
                m
            };
            let start = [stored(&state, true), stored(&state, false)];
            d.advance(&mut state, &l, 900., &mut Balance::default())?;
            let q = d.flux_values();
            assert!(q[0][1] > 0. && q[2][1] > 0. && q[0][0] > 0.);
            for j in 0..2 {
                let end = stored(&state, j == 0);
                for i in 0..2 {
                    assert!(
                        (end[i] - start[j][i] - (q[j][i] - q[j + 1][i])).abs() < [1e-8, 0.02][i]
                    );
                }
            }
        }
        Ok(())
    }
    #[test]
    fn surface_means_respect_area_and_ignore_unaccepted_trials() -> Result<()> {
        let mut p = slab()?;
        p.boundaries[0].kind = Kind::Fixed;
        p.boundaries[0].t = 5.;
        p.boundaries[0].rh = 42.;
        let mut other = p.boundaries[0].clone();
        other.t = 25.;
        other.rh = 72.;
        p.overrides.insert(2 * 6, other);
        let d = Domain::new(&p, false)?;
        let state = d.initial(20., 50.);
        let loads = d.loads(None, 0., 0.);
        d.integrate_planes(&state, &loads, 7., &Sample::First);
        assert_eq!(d.face_states(), vec![None; 3]);
        d.integrate_planes(&state, &loads, 7., &Sample::Second);
        let a = d.face_states();
        let [t, rh] = a[0].unwrap();
        assert!((t - 17.).abs() < 1e-10 && (rh - 60.).abs() < 1e-10, "{a:?}");
        assert!(a[1].is_none() && a[2].is_some());
        Ok(())
    }
    #[test]
    fn two_probes_distinguish_the_humidity_across_the_coating() -> Result<()> {
        let mut p = slab()?;
        p.boundaries[0].coating_sd_m = 0.1;
        p.boundaries[0].rh = 85.;
        let mut inner = p.flux_probes[0].clone();
        inner.name = "Unter der Farbe".into();
        inner.under_coating = true;
        p.flux_probes.push(inner);
        let d = Domain::new(&p, false)?;
        let state = d.initial(20., 50.);
        d.integrate_planes(&state, &d.loads(None, 0., 0.), 60., &Sample::Single);
        let a = d.face_states();
        let outer = a[0].unwrap();
        let material = a[3].unwrap();
        assert_eq!(outer[0], material[0]);
        assert!(outer[1] > material[1] + 0.01);
        assert_eq!(d.flux_values()[0], d.flux_values()[3]);
        Ok(())
    }
    #[test]
    fn plane_must_match_mesh_and_trial_rejection_cannot_add_mass() -> Result<()> {
        let mut p = slab()?;
        let d = Domain::new(&p, false)?;
        let m = &d.flux_meters[0];
        m.integrate(&Sample::First, [999., 999.]);
        assert_eq!(m.accepted.get(), [0.; 2]);
        m.integrate(&Sample::First, [2., 3.]);
        m.integrate(&Sample::Second, [1., 4.]);
        assert_eq!(m.accepted.get(), [3., 7.]);
        p.flux_probes[1].lo[0] = 0.051;
        p.flux_probes[1].hi[0] = 0.051;
        assert!(Domain::new(&p, false).is_err());
        Ok(())
    }
}
