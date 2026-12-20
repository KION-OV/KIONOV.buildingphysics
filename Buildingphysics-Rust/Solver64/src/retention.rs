use super::*;
use serde_json::{Value, json};

#[derive(Default, Copy, Clone)]
pub(super) struct Memory {
    pub w: f64,
    pub pressure: f64,
    pub drying: bool,
    pub feed: bool,
}
impl Memory {
    pub(super) fn initial(w: f64) -> Self {
        Self {
            w,
            ..Self::default()
        }
    }
}
impl Domain {
    pub fn kinetic_stats(&self, peak: &mut [f64; 2], counts: &mut [usize; 3]) {
        for (i, h) in self.kinetics.iter().enumerate() {
            if !self.materials[self.cells[i].material].multiple() {
                continue;
            }
            let h = h.get();
            counts[if h.feed {
                0
            } else if h.drying {
                2
            } else {
                1
            }] += 1;
            peak[0] = peak[0].min(h.pressure);
            peak[1] = peak[1].max(h.pressure);
        }
    }
    // Freeze the active set during Newton. Only a net inflow path from
    // an actual liquid source may drive the absorption branch. No instantaneous
    // wetting of quiescent or hydraulically disconnected parts of the wall.
    pub(super) fn set_source(&self, state:&[f64], loads: &[Load]) {
        if self.kinetics.is_empty() {return;}
        let mut wet=vec![false;self.cells.len()];
        let mut queue=Vec::new();
        for (index,face) in self.faces.iter().enumerate() {
            let l=loads[face.bc];
            if (l.available>0. || self.film_stock(index)>0. ||
                (self.conditions[face.bc].kind==Kind::Fixed && l.rh>=1.)) && !wet[face.i] {
                wet[face.i]=true;
                queue.push(face.i);
            }
        }
        if !queue.is_empty() && self.materials.iter().any(|m|!m.spec.redistribution.is_empty() || !m.spec.drying.is_empty()) {
            let fields=self.locals(state);
            let mut paths=vec![Vec::<usize>::new();self.cells.len()];
            for (n,e) in self.edges.iter().enumerate() {
                if e.contact[2]>0. {continue;}
                let (a,b)=self.face_pair(n,&fields,None);
                let pressure=b.suction-a.suction-if self.gravity {9810.*e.dz} else {0.};
                if pressure.abs()<=1e-10*a.suction.abs().max(b.suction.abs()).max(1.) {continue;}
                let (from,to)=if pressure>0. {(e.a,e.b)} else {(e.b,e.a)};
                // Positive capillary flux, excluding vapour diffusion and dry barriers.
                if a.k.min(b.k)*pressure.abs()/(e.da+e.db)>1e-14 &&
                    !self.kinetics[to].get().drying { paths[from].push(to); }
            }
            while let Some(i)=queue.pop() {
                for &j in &paths[i] {if !wet[j] {wet[j]=true;queue.push(j);}}
            }
        }
        for (h,feed) in self.kinetics.iter().zip(wet) {h.set(Memory{feed,..h.get()});}
    }
}
impl Memory {
    pub(super) fn updated(self, m: &Properties, w: f64, dt: f64) -> Self {
        Self {
            w,
            pressure: m.rate_pressure(w, self.w, dt),
            drying: if (w - self.w).abs() <= 1e-10 {
                self.drying
            } else {
                w < self.w
            },
            feed: self.feed,
        }
    }
}
pub fn retention_audit() -> Result<Value> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = false;
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.boundaries[0] = Boundary::new(Kind::Outdoor);
    p.axes = [vec![0., 0.1, 0.2, 0.3, 0.4], vec![0., 1.], vec![0., 1.]];
    p.cells = vec![Some(0), Some(0), None, Some(0)];
    p.materials.truncate(1);
    let m = &mut p.materials[0];
    m.liquid = vec![[0., -13.], [1000., -13.]];
    m.redistribution = vec![[0., -14.], [1000., -14.]];
    m.drying = vec![[0., -15.], [1000., -15.]];
    m.dynamic_tau = Some([11.6, 0.021]);
    m.liquid_axes = [2., 1., 1.];
    m.vapor = Some(vec![[0., -55.], [1000., -55.]]);
    let d = Domain::new(&p, false)?;
    let mut y = d.initial(20., 65.);
    let mut load = d.loads(None, 0., 0.);
    load[0].available = 1e-5;
    d.set_source(&y,&load);
    let wet = d.locals(&y);
    let mut front=y.clone();
    front[0]*=1.2;
    front[1]=d.state_energy(0,20.,front[0]);
    d.set_source(&front,&load);
    let propagates=d.kinetics[1].get().feed;
    front[0]=0.8*y[0];
    front[1]=d.state_energy(0,20.,front[0]);
    d.set_source(&front,&load);
    let upstream_blocked=!d.kinetics[1].get().feed;
    load[0].available = 0.;
    d.set_source(&y,&load);
    let red = d.locals(&y);
    let old = y[0];
    y[0] *= 0.9;
    y[1] = d.state_energy(0, 20., y[0]);
    d.trial_dt.set(600.);
    let trial = d.locals(&y);
    d.trial_dt.set(0.);
    let untouched = d.kinetics[0].get().w == old;
    d.commit_history(&y, 600.);
    let dry = d.locals(&y);
    let saturation = (y[0] / d.materials[0].wet).clamp(0.01, 1.);
    let tau = 10f64.powf(11.6 * (1. / saturation - 1.).powf(0.021));
    let expected = tau * (old - y[0]) / (d.materials[0].wet * 600.);
    let excess = dry[0].suction - d.materials[0].suction(y[0]);
    let q = d.flux(&d.edges[0], dry[0], dry[1]);
    let exact = 2. * (dry[1].suction - dry[0].suction) / (0.05 / 1e-15 + 0.05 / 1e-14);
    let pass = untouched
        && (wet[0].k / 1e-13 - 1.).abs() < 1e-10
        && wet[1].k == red[0].k && propagates && upstream_blocked
        && wet[2].k == red[0].k
        && (red[0].k / 1e-14 - 1.).abs() < 1e-10
        && (dry[0].k / 1e-15 - 1.).abs() < 1e-10
        && (excess / expected - 1.).abs() < 1e-9
        && (q[0] / exact - 1.).abs() < 1e-9
        && trial[0].suction == dry[0].suction;
    Ok(
        json!({"passed":pass,"summary":format!("Drei Transportzweige · Druckzuschlag {:.2} Pa · Flussverhältnis {:.6}",excess,q[0]/exact),"expected_Pa":expected,"pressure_Pa":excess,"x_flux":q[0],"x_reference":exact,"wet_front_reached":propagates,"reverse_gradient_blocked":upstream_blocked,"disconnected_dry":wet[2].k==red[0].k}),
    )
}

// Independent code path through the transient solver. This is a conservative
// rain/drying cycle, not a measured absorption test or a fitted tolerance.
pub fn wet_cycle() -> Result<Value> {
    let mut p = Project::demo()?;
    p.is_3d = false;
    p.gravity = false;
    p.layers.clear();
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.boundaries[0] = Boundary::new(Kind::Outdoor);
    p.boundaries[0].beta = 3e-8;
    p.boundaries[0].h = 12.;
    p.axes = [crate::project::uniform(0.1, 20), vec![0., 1.], vec![0., 1.]];
    p.materials = vec![crate::validation::dynamic_materials()?.remove(0)];
    p.cells = vec![Some(0); 20];
    let d = Domain::new(&p, false)?;
    let mut state = d.initial(20., 50.);
    let start = d.totals(&state);
    let mut budget = Balance::default();
    let mut load = d.loads(None, 0., 0.);
    load[0] = Load {
        t: 20.,
        rh: 0.95,
        incident: 1e-4,
        available: 1e-4,
        radiation: 0.,
        measured_lw: false,wind_ms:0.,absorbed_solar:0.,
    };
    let mut active = [0usize; 3];
    let mut pressure = [0_f64; 2];
    for _ in 0..12 {
        d.advance(&mut state, &load, 300., &mut budget)?;
        d.kinetic_stats(&mut pressure, &mut active);
    }
    let wet = d.totals(&state);
    let rain = budget.rain_in;
    load[0].incident = 0.;
    load[0].available = 0.;
    load[0].rh = 0.3;
    for _ in 0..72 {
        d.advance(&mut state, &load, 300., &mut budget)?;
        d.kinetic_stats(&mut pressure, &mut active);
    }
    let end = d.totals(&state);
    let dm = end[0] - start[0] - budget.mass;
    let de = (end[1] - start[1] - budget.heat_mj) * 1e6;
    let ok = active.iter().all(|v| *v > 0)
        && rain > 0.
        && rain <= 0.360001
        && wet[0] > start[0]
        && end[0] < wet[0]
        && dm.abs() < 1e-6
        && de.abs() < 0.5
        && pressure[1] > 0.;
    Ok(
        json!({"passed":ok,"summary":format!("CS · 1 h Regen, 6 h Trocknung · Wasser {:.4} → {:.4} → {:.4} kg/m²",start[0],wet[0],end[0]),"water_kg_m2":[start[0],wet[0],end[0]],"rain_kg_m2":rain,"mass_residual":dm,"heat_residual_J_m2":de,"branches":active,"peak_raw_pressure_Pa":pressure}),
    )
}
