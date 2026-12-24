//! Spatial replay refinement. Keep only accepted extrema; no projections of
//! capillary history, kinetic pools, hysteresis or initial layer states.
use super::*;
use crate::{
    project::{MAX_CELLS, Physics, WeatherMode, uniform},
    tree::{Leaf, Mesh, Zone},
};
use serde_json::{Value, json};
use std::path::Path;

pub(super) enum Sample {
    First,
    /// The implicit storage interval and the quadrature weight differ
    /// on the first stage of the SDIRK2 method.
    StageOne(f64),
    Second,
    Single,
}
impl Sample {
    pub(super) fn first(&self) -> bool {
        matches!(self, Self::First | Self::StageOne(_))
    }
    pub(super) fn weight(&self, dt: f64) -> f64 {
        match self { Self::StageOne(w) => *w, _ => dt }
    }
}
#[derive(Clone, Copy, Default)]
struct Score([f64; 4]);
impl Score {
    fn join(&mut self, s: Score) {
        for (x, y) in self.0.iter_mut().zip(s.0) {
            *x = x.max(y);
        }
    }
    fn value(self) -> f64 {
        self.0.into_iter().fold(0., f64::max)
    }
}
pub(super) struct Monitor {
    leaves: Vec<Leaf>,
    peaks: Vec<Score>,
    trial: Vec<Score>,
    samples: usize,
}
impl Monitor {
    pub(super) fn new(domain: &Domain) -> Self {
        let n = domain.cells.len();
        Self {
            leaves: domain.leaves.clone(),
            peaks: vec![Score::default(); n],
            trial: vec![Score::default(); n],
            samples: 0,
        }
    }
}
impl Domain {
    pub(super) fn monitor_step(&self, state: &[f64], loads: &[Load], dt: f64, phase: Sample) {
        self.integrate_planes(state,loads,dt,&phase);
        self.record_exchange(state,loads,dt,&phase);
        let Some(monitor) = &self.monitor else { return };
        let mut m = monitor.borrow_mut();
        // Begin a fresh pair even when the previous second half failed.
        if !matches!(phase, Sample::Second) {
            m.trial.fill(Score::default());
        }
        let old = self.trial_dt.replace(dt);
        let field = self.locals(state);
        // All rates here are per m². The normal distance is ALWAYS that
        // of the receiving half-cell, including each hanging subface.
        let mut face = |i: usize, d: f64, j: f64, q: f64, dp: f64, rain: f64| {
            m.trial[i].join(Score([
                j.abs() * d / 5e-9, // 1 mg/(m² s) over 5 mm
                q.abs() * d / field[i].lambda / 0.5,
                dp.abs() / 100.,
                rain.abs() * d / 5e-9,
            ]));
        };
        for (n,e) in self.edges.iter().enumerate() {
            if !self.refinement_axes[e.axis]{continue;}
            let (a,b) = self.face_pair(n,&field,None);
            if self.physics.faces
                && self.cells[e.a].material != self.cells[e.b].material
                && e.moisture_continuous()
                && !(self.materials[self.cells[e.a].material].spec.air_gap.is_some()
                    && self.materials[self.cells[e.b].material].spec.air_gap.is_some())
            {
                let paired=self.radiating_surface(n,&field);
                let node=paired.map_or_else(||self.junction(e,a,b),|v|v.node);
                let pv = node.rh * saturation(node.t);
                let q=paired.map_or([node.heat;2],|f|if f.solid_first{[f.total,f.gas]}else{[f.gas,f.total]});
                face(e.a, e.da, node.mass, q[0], a.pressure - pv, 0.);
                face(e.b, e.db, node.mass, q[1], pv - b.pressure, 0.);
            } else {
                let [j, q] = self.flux(e, a, b);
                let ra = e.da / a.vapor.max(1e-60);
                let rb = e.db / b.vapor.max(1e-60);
                let v = (a.pressure - b.pressure) / (ra + rb + self.vapor_resistance(e, a, b));
                face(e.a, e.da, j / e.area, q * MEGA / e.area, ra * v, 0.);
                face(e.b, e.db, j / e.area, q * MEGA / e.area, rb * v, 0.);
            }
        }
        for s in &self.faces {
            if !self.refinement_axes[s.axis]{continue;}
            let f = field[s.i];
            let l = loads[s.bc];
            let bc = &self.conditions[s.bc];
            if self.physics.faces || bc.emissivity > 0. || bc.wind_h>0. || bc.film_capacity>0. {
                let n = self.outer(s, f, l);
                face(
                    s.i,
                    s.dx,
                    n.mass,
                    n.heat,
                    n.material_rh * saturation(n.t) - f.pressure,
                    n.rain,
                );
            } else {
                let [j, q, r] = self.boundary_flux(s, f, loads);
                let pv = if bc.kind == Kind::Fixed {
                    l.rh * saturation(l.t)
                } else {
                    let ts =
                        f.t + (bc.h * (l.t - f.t) + l.radiation) * s.dx / (f.lambda + bc.h * s.dx);
                    let ps = saturation(ts);
                    let rhs = f.potential
                        - f.vapor * f.pressure
                        - s.dx * (l.available + bc.beta * l.rh * saturation(l.t));
                    ps * self.materials[self.cells[s.i].material]
                        .face_rh(ps * (f.vapor + s.dx * bc.beta), rhs)
                };
                face(
                    s.i,
                    s.dx,
                    j / s.area,
                    q * MEGA / s.area,
                    pv - f.pressure,
                    r / s.area,
                );
            }
        }
        self.trial_dt.set(old);
        // Keep a first half-step or stage in scratch until the second
        // solve succeeds. A rejected pair must not refine the mesh.
        if !phase.first() {
            m.samples += if matches!(phase, Sample::Single) {
                1
            } else {
                2
            };
            let Monitor { peaks, trial, .. } = &mut *m;
            for (p, s) in peaks.iter_mut().zip(trial) {
                p.join(*s);
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pass {
    pub cells: usize,
    pub min_mm: f64,
    pub samples: usize,
    pub peak: f64,
    pub peak_components: [f64; 4],
    pub peak_root: usize,
    pub above: usize,
    pub marked: usize,
    pub max_cells: usize,
    pub water_balance_kg: f64,
    pub heat_balance_j: f64,
    pub end_water_kg: f64,
    pub status: String,
}
// Coalesce only exact, complete adjacent boxes, never bridge a void.
fn pack(mut z: Vec<Zone>, dim: usize) -> Vec<Zone> {
    for a in 0..dim {
        z.sort_unstable_by(|l, r| {
            let mut k = l.depth.cmp(&r.depth);
            for b in 0..3 {
                if a != b {
                    k = k
                        .then(l.lo[b].total_cmp(&r.lo[b]))
                        .then(l.hi[b].total_cmp(&r.hi[b]));
                }
            }
            k.then(l.lo[a].total_cmp(&r.lo[a]))
        });
        let mut out: Vec<Zone> = vec![];
        for item in z {
            if let Some(last) = out.last_mut()
                && last.depth == item.depth
                && last.hi[a] == item.lo[a]
                && (0..3).all(|b| b == a || (last.lo[b] == item.lo[b] && last.hi[b] == item.hi[b]))
            {
                last.hi[a] = item.hi[a];
            } else {
                out.push(item)
            }
        }
        z = out;
    }
    z
}
fn decide(m: &Monitor, o: &Outcome, cap: usize, last: bool) -> (Pass, Option<Project>) {
    let dim = if o.project.is_3d { 3 } else { 2 };
    let mut ids = (0..m.peaks.len())
        .filter(|&i| m.peaks[i].value() >= 1.)
        .collect::<Vec<_>>();
    let mut highest = Score::default();
    for &s in &m.peaks {
        highest.join(s);
    }
    let peak_idx = m
        .peaks
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.value().total_cmp(&b.1.value()))
        .unwrap()
        .0;
    let mut report = Pass {
        cells: m.leaves.len(),
        min_mm: 1000.
            * m.leaves
                .iter()
                .flat_map(|x| (0..dim).map(move |a| x.width(a)))
                .fold(f64::INFINITY, f64::min),
        samples: m.samples,
        peak: highest.value(),
        peak_components: highest.0,
        peak_root: m.leaves[peak_idx].root,
        above: ids.len(),
        marked: 0,
        max_cells: cap,
        water_balance_kg: o.water_balance_kg,
        heat_balance_j: o.heat_balance_j,
        end_water_kg: o.frames.last().unwrap().water_kg,
        status: String::new(),
    };
    ids.retain(|&i| {
        let v = m.leaves[i];
        v.level < 8 && (0..dim).all(|a| !o.project.refinement_axes[a] || v.width(a) >= 0.000019999)
    });
    let count = (cap - m.leaves.len()) / ((1 << o.project.split_dimensions()) - 1);
    let status = if report.above == 0 {
        "Alle Indikatoren unter 1"
    } else if ids.is_empty() {
        "Mindestweite oder Tiefengrenze"
    } else if count == 0 {
        "Zellgrenze erreicht"
    } else if o.project.zones.len() >= 256 {
        "256 Bereiche erreicht"
    } else if last {
        "Rundenlimit erreicht"
    } else {
        ""
    };
    if !status.is_empty() {
        report.status = status.into();
        return (report, None);
    }
    ids.sort_unstable_by(|&a, &b| {
        m.peaks[b]
            .value()
            .total_cmp(&m.peaks[a].value())
            .then(a.cmp(&b))
    });
    let goal = 0.70 * ids.iter().map(|&i| m.peaks[i].value().powi(2)).sum::<f64>();
    let mut sum = 0.;
    let mut wanted = 0usize;
    for &i in ids.iter().take(count) {
        wanted += 1;
        sum += m.peaks[i].value().powi(2);
        if sum >= goal {
            break;
        }
    }
    // Probe the COMPLETE balanced mesh. One mark can force additional
    // cells in neighbours. Existing user zones are kept byte-for-byte.
    let mut best = None;
    let mut high = wanted;
    let mut low = 0;
    while low < high {
        let n = if high == wanted {
            wanted
        } else {
            (low + high).div_ceil(2)
        };
        let extra = pack(
            ids[..n]
                .iter()
                .map(|&i| {
                    let v = m.leaves[i];
                    Zone {
                        lo: v.lo,
                        hi: v.hi,
                        depth: v.level + 1,
                    }
                })
                .collect(),
            dim,
        );
        if o.project.zones.len() + extra.len() <= 256 {
            let mut p = o.project.clone();
            p.zones.extend(extra);
            if let Ok(mesh) = Mesh::build(&p)
                && (m.leaves.len() + 1..=cap).contains(&mesh.leaves.len())
            {
                best = Some(p);
                low = n;
                continue;
            }
        }
        high = n - 1;
    }
    report.marked = low;
    report.status = if best.is_some() {
        "Lokal verfeinert"
    } else {
        "Zell-, Bereichs- oder Mindestweitengrenze beim Netzausgleich"
    }
    .into();
    (report, best)
}

pub fn run_adaptive(
    mut p: Project,
    w: Weather,
    rounds: usize,
    cap: usize,
    progress: &dyn Fn(String, f32) -> Result<()>,
) -> Result<Outcome> {
    ensure!(
        (1..=8).contains(&rounds) && (1..=MAX_CELLS).contains(&cap),
        "1–8 Runden und 1–120.000 Zellen wählen."
    );
    let mut passes = vec![];
    for k in 0..=rounds {
        let cb = |s: String, v: f32| {
            progress(
                format!("Netz {} von höchstens {} · {s}", k + 1, rounds + 1),
                (k as f32 + v) / (rounds + 1) as f32,
            )
        };
        cb("Aufbau".into(), 0.)?;
        let (mut out, monitor) = run_pass(p, &w, &cb, Some(cap))?;
        let m = monitor.unwrap();
        ensure!(
            m.samples == out.accepted_steps,
            "Anzahl der ausgewerteten Schritte weicht ab"
        );
        cb("Lokale Gradienten auswerten".into(), 1.)?;
        let (report, next) = decide(&m, &out, cap, k == rounds);
        passes.push(report);
        match next {
            Some(q) => p = q,
            None => {
                out.adaptation = passes;
                progress("Transportnetz abgeschlossen".into(), 1.)?;
                return Ok(out);
            }
        }
    }
    unreachable!()
}

fn pulse(three: bool) -> Result<Project> {
    let mut p = Project::demo()?;
    p.name = format!(
        "Schlagregen · {}D · lokales Prüffeld",
        if three { 3 } else { 2 }
    );
    p.layers.clear();
    p.contacts.clear();
    p.overrides.clear();
    p.zones.clear();
    p.provenance =
        vec!["Synthetischer Impuls auf einer westlichen Teilfläche, danach Austrocknung".into()];
    p.physics = Physics::coupled();
    p.gravity = false;
    p.is_3d = three;
    p.axes = [
        uniform(0.05, 5),
        uniform(0.03, 3),
        if three {
            uniform(0.03, 3)
        } else {
            vec![0., 1.]
        },
    ];
    p.cells = vec![Some(0); p.shape().iter().product()];
    p.materials = vec![serde_json::from_str(include_str!("../Kapillar/WF.json"))?];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.overrides
        .insert(6 * if three { 20 } else { 5 }, Boundary::new(Kind::Outdoor));
    p.initial_t = 20.;
    p.initial_rh = 50.;
    p.output_hours = 24;
    p.step_minutes = 10.;
    p.climate.mode = WeatherMode::Csv;
    p.climate.csv = "Impuls.csv".into();
    p.climate.csv_text=Some("time_utc,temperature_c,rh_pct,rain_mm,wind_ms,wind_from_deg,wdr_mm\n2026-01-01T01:00:00Z,8,90,1,5,270,0.5\n2026-01-01T02:00:00Z,16,60,0,1,270,0\n2026-01-01T03:00:00Z,22,45,0,1,270,0\n".into());
    p.validate()?;
    Ok(p)
}
fn error(a: &Outcome, b: &Outcome) -> [f64; 3] {
    let pairs = a
        .frames
        .last()
        .unwrap()
        .fields
        .iter()
        .flatten()
        .zip(b.frames.last().unwrap().fields.iter().flatten());
    let mut total = [0.; 3];
    let mut n = 0.;
    for (x, y) in pairs {
        n += 1.;
        for (sum, d) in total
            .iter_mut()
            .zip([x.t - y.t, x.rh - y.rh, x.water - y.water])
        {
            *sum += d * d;
        }
    }
    total.map(|v| (v / n).sqrt())
}

pub fn transport_audit(dir: Option<&Path>) -> Result<Value> {
    let cb = |_: String, _: f32| Ok(());
    let mut results = vec![];
    if let Some(d) = dir {
        std::fs::create_dir_all(d)?;
    }
    for three in [false, true] {
        let dim = if three { 3 } else { 2 };
        let p = pulse(three)?;
        let w = Weather::load(&p.climate, &cb)?;
        let n = p.cells.len();
        let base = run(p.clone(), w.clone(), &cb)?;
        let mut fine = p.clone();
        fine.zones.push(Zone {
            lo: [0.; 3],
            hi: [1.; 3],
            depth: 2,
        });
        let reference = run(fine, w.clone(), &cb)?;
        let out = run_adaptive(p.clone(), w.clone(), 2, 400, &cb)?;
        let replay = run(out.project.clone(), w.clone(), &cb)?;
        let mut dense = p.clone();
        dense.output_hours = 1;
        let frequent = run_adaptive(dense, w.clone(), 2, 400, &cb)?;
        let budget = run_adaptive(p.clone(), w.clone(), 2, n, &cb)?;
        let mut quiet = p.clone();
        quiet.overrides.clear();
        quiet
            .materials
            .push(serde_json::from_str(include_str!("../Kapillar/MW.json"))?);
        quiet.cells[0] = Some(1);
        let equilibrium = run_adaptive(quiet, w.clone(), 2, 400, &cb)?;
        let mut trial = Domain::new(&p, false)?;
        trial.monitor = Some(std::cell::RefCell::new(Monitor::new(&trial)));
        let init = trial.from_layers(&p)?;
        let loads = trial.loads(Some(w.hours[0]), w.lat, w.lon);
        trial.monitor_step(&init, &loads, 60., Sample::First);
        let rejection_safe = {
            let m = trial.monitor.as_ref().unwrap().borrow();
            m.samples == 0
                && m.peaks.iter().all(|s| s.value() == 0.)
                && m.trial.iter().any(|s| s.value() > 0.)
        };
        let plain = error(&base, &reference);
        let adaptive = error(&out, &reference);
        let local = out.leaves.iter().any(|l| l.level == 0)
            && out
                .leaves
                .iter()
                .any(|l| l.level == 2 && l.root == if three { 20 } else { 5 });
        let independent = out.leaves == frequent.leaves
            && error(&out, &frequent) == [0.; 3]
            && out.frames.len() == 2;
        let same = error(&out, &replay) == [0.; 3] && out.accepted_steps == replay.accepted_steps;
        let stable = equilibrium.adaptation.len() == 1
            && equilibrium.leaves.is_empty()
            && equilibrium.adaptation[0].above == 0;
        let limited = budget.adaptation.len() == 1
            && budget.adaptation[0].above > 0
            && budget.leaves.is_empty()
            && run_adaptive(p.clone(), w.clone(), 1, n - 1, &cb).is_err();
        let balanced = out.adaptation.iter().all(|r| {
            r.cells <= 400 && r.water_balance_kg.abs() < 2e-7 && r.heat_balance_j.abs() < 0.5
        });
        let passed = local
            && independent
            && same
            && stable
            && limited
            && balanced
            && rejection_safe
            && adaptive[2] < plain[2]
            && adaptive[0] < plain[0]
            && out.boundary_totals.rain_in > 0.;
        if let Some(d) = dir {
            p.save(&d.join(format!("regen-{dim}d.hygro.json")))?;
            serde_json::to_writer(
                std::fs::File::create(d.join(format!("regen-{dim}d.json")))?,
                &out,
            )?;
        }
        results.push(json!({"dimension":dim,"base":n,"uniform":reference.leaves.len(),"adaptive":out.leaves.len(),"passes":out.adaptation,
            "rmse_order":["K","RH_pp","kg_m3"],"rmse_base":plain,"rmse_adaptive":adaptive,
            "replay":same,"local":local,"equilibrium":stable,"output_stride_independent":independent,"trial_isolated":rejection_safe,
            "budget":limited,"balance":balanced,"passed":passed}));
    }
    Ok(json!({"passed":results.iter().all(|r|r["passed"]==true),
        "summary":format!("Lokaler Regenimpuls · {} Zellen in 2D und {} in 3D · doppelt verfeinerte Vergleichsnetze",results[0]["adaptive"],results[1]["adaptive"]),
        "cases":results}))
}
