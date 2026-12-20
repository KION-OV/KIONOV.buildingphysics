//! Independent spatial and temporal refinement at fixed physical gauges.
//! The clocks include warm-up, nonlinear step cuts, two-half-step acceptance
//! and method fallbacks. Equal nominal settings alone do not prove equal time grids.
use super::*;
use crate::{
    project::Probe,
    tree::{Mesh, Zone},
};
use anyhow::Context;
use std::{collections::BTreeMap, path::Path};
const DT_K: f64 = 0.1;
const DRH_PP: f64 = 0.5;
const UPTAKE: f64 = 0.01;
const DRY: f64 = 0.001;
const MASS: f64 = 1e-5;
const HEAT: f64 = 2.0;
const RAIN_TOL: f64 = 1e-6;

/// The four inner cases allow a mixed space/time difference to be computed.
/// An additional base run is kept to show the error of the actual user input.
const SETS: [(u8, u8); 7] = [(0, 0), (0, 2), (1, 1), (1, 2), (2, 0), (2, 1), (2, 2)];

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub(super) enum Method {
    Euler,
    Halves,
    Sdirk2,
}
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
struct Block {
    method: Method,
    dt_s: f64,
    steps: u64,
}
#[path = "sync_clock.rs"]
mod sync_clock;
#[derive(Default, Serialize, Debug)]
#[serde(transparent)]
pub(super) struct Clock(Vec<Block>, #[serde(skip)] Option<sync_clock::Control>);
impl PartialEq for Clock {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl Clock {
    fn accepted(&mut self, method: Method, dt_s: f64, steps: u64) {
        if let Some(b) = self.0.last_mut()
            && b.method == method
            && b.dt_s == dt_s
        {
            b.steps += steps;
        } else {
            self.0.push(Block {
                method,
                dt_s,
                steps,
            });
        }
    }
    fn halved(&self, b: &Self) -> bool {
        self.0.len() == b.0.len()
            && self.0.iter().zip(&b.0).all(|(l, r)| {
                l.method == r.method
                    && l.steps * 2 == r.steps
                    && (l.dt_s - 2. * r.dt_s).abs() <= 1e-11 * l.dt_s
            })
    }
    fn assess(&self, n: usize, h: usize) -> Result<()> {
        ensure!(
            !self.0.is_empty()
                && self
                    .0
                    .iter()
                    .all(|e| e.dt_s.is_finite() && e.dt_s > 0. && e.steps > 0)
                && self.0.iter().map(|b| b.steps).sum::<u64>() == n as u64,
            "Schrittzahl widerspricht dem Zeitprotokoll"
        );
        let (mut t, mut compensation) = (0., 0.);
        for b in &self.0 {
            let y = b.dt_s * b.steps as f64 - compensation;
            let sum = t + y;
            compensation = (sum - t) - y;
            t = sum;
        }
        ensure!(
            (t - h as f64 * 3600.).abs() <= 1e-6 * (1. + h as f64),
            "Zeitprotokoll deckt den Zeitraum nicht ab"
        );
        Ok(())
    }
}
impl Domain {
    #[inline]
    pub(super) fn logged_step(&self, method: Method, seconds: f64, count: u64) {
        if let Some(cell) = &self.study_clock {
            cell.borrow_mut().accepted(method, seconds, count);
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub(crate) enum Scope {
    Whole,
    Zones,
    Front,
    Strip { index: usize, margin_mm: f64 },
}
impl Scope {
    pub(crate) fn parse(text: &str) -> Result<Self> {
        match text {
            "whole" => Ok(Self::Whole),
            "zones" => Ok(Self::Zones),
            "front" => Ok(Self::Front),
            _ => {
                let parts: Vec<_> = text.split(':').collect();
                ensure!(
                    parts.len() == 3 && parts[0] == "strip",
                    "Bereich als whole, zones, front oder strip:INDEX:RAND_MM angeben"
                );
                Ok(Self::Strip {
                    index: parts[1].parse()?,
                    margin_mm: parts[2].parse()?,
                })
            }
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub(crate) struct Request {
    pub hours: usize,
    pub scope: Scope,
}
#[derive(Debug, Serialize)]
pub(crate) struct Plan {
    pub cells: [usize; 3],
    pub dt_s: [f64; 3],
    pub rain_s: [Option<f64>; 3],
    pub target_mm: [Option<f64>; 3],
    pub axes: String,
    pub warmup: usize,
    pub minimum_cell_steps: u64,
    pub strip_m: Option<[[f64; 3]; 2]>,
}
fn clock_minutes(max_minutes: f64, level: u8) -> Result<f64> {
    if level == 0 {
        return Ok(max_minutes);
    }
    let n = (60. / max_minutes).ceil() * (1usize << level) as f64;
    ensure!(
        n <= 6000.,
        "Zweimaliges Halbieren unterschreitet die kleinste Schrittweite von 0,6 s."
    );
    let mut m = 60. / n;
    if (60. / m).ceil() > n {
        m = m.next_up();
    }
    ensure!((60. / m).ceil() == n, "Zeitstufe nicht darstellbar");
    Ok(m)
}
fn strip(p: &Project, probe: &Probe, margin_mm: f64) -> Result<[[f64; 3]; 2]> {
    ensure!(
        p.split_dimensions() == 1,
        "Für einen Streifen eine einzige Teilungsrichtung wählen."
    );
    ensure!(
        margin_mm.is_finite() && margin_mm >= 0.,
        "Der seitliche Abstand muss mindestens null sein."
    );
    let mut b = [[0.; 3]; 2];
    for a in 0..3 {
        let low = p.axes[a][0];
        let high = *p.axes[a].last().unwrap();
        let full = p.refinement_axes[a] || (a == 2 && !p.is_3d);
        let half = 0.5 * probe.size[a] + 0.001 * margin_mm;
        b[0][a] = if full {
            low
        } else {
            low.max(probe.xyz[a] - half)
        };
        b[1][a] = if full {
            high
        } else {
            high.min(probe.xyz[a] + half)
        };
        ensure!(
            b[0][a] < b[1][a],
            "Für eine Punktmessung einen positiven Abstand festlegen."
        );
    }
    Ok(b)
}
fn study_strip(p: &Project, scope: Scope) -> Result<Option<[[f64; 3]; 2]>> {
    if let Scope::Strip { index, margin_mm } = scope {
        Ok(Some(strip(
            p,
            p.probes.get(index).context("Messstelle nicht im Projekt")?,
            margin_mm,
        )?))
    } else {
        Ok(None)
    }
}
fn refine(p: &Project, scope: Scope, n: u8, time: u8) -> Result<Project> {
    let mut model = p.clone();
    model.step_minutes = clock_minutes(model.step_minutes, time)?;
    if let Some(r) = &mut model.rain_time {
        r.minutes = clock_minutes(r.minutes, time)?;
    }
    if n == 0 {
        return Ok(model);
    }
    match scope {
        Scope::Front => {
            let q = model
                .moving_front
                .as_mut()
                .context("Die Verfolgung der Feuchtefront einschalten.")?;
            q.width_mm /= (1usize << n) as f64;
        }
        Scope::Whole | Scope::Zones => {
            if scope == Scope::Whole {
                model.zones.push(Zone {
                    lo: std::array::from_fn(|a| p.axes[a][0]),
                    hi: std::array::from_fn(|a| *p.axes[a].last().unwrap()),
                    depth: n,
                });
            } else {
                ensure!(!p.zones.is_empty(), "Vorab einen lokalen Bereich anlegen.");
            }
            for z in model.zones.iter_mut().take(p.zones.len()) {
                z.depth += n;
            }
        }
        Scope::Strip { .. } => {
            let [lo, hi] = study_strip(p, scope)?.unwrap();
            model.zones.push(Zone { lo, hi, depth: n });
            for old in &p.zones {
                let lo = std::array::from_fn(|a| lo[a].max(old.lo[a]));
                let hi = std::array::from_fn(|a| hi[a].min(old.hi[a]));
                if (0..if p.is_3d { 3 } else { 2 }).all(|a| lo[a] + 1e-12 < hi[a]) {
                    model.zones.push(Zone {
                        lo,
                        hi,
                        depth: old.depth + n,
                    });
                }
            }
        }
    }
    Ok(model)
}
pub(crate) fn preview(p: &Project, req: Request) -> Result<Plan> {
    p.validate()?;
    ensure!(
        !p.probes.is_empty(),
        "Mindestens eine physische Messstelle im Aufbau anlegen."
    );
    ensure!(req.hours > 0, "Mindestens eine Stunde prüfen.");
    ensure!(
        p.moving_front.is_some() == (req.scope == Scope::Front),
        "Bei wandernder Front den Bereich „Front“ wählen. Für die statischen Varianten die Verfolgung ausschalten."
    );
    let warmup = p.climate.window().map_or(0, |x| x.warmup_hours);
    let mut plan = Plan {
        cells: [0; 3],
        dt_s: [0.; 3],
        rain_s: [None; 3],
        target_mm: [None; 3],
        warmup,
        axes: "XYZ"
            .chars()
            .take(if p.is_3d { 3 } else { 2 })
            .enumerate()
            .filter_map(|(i, c)| p.refinement_axes[i].then_some(c))
            .collect(),
        minimum_cell_steps: 0,
        strip_m: study_strip(p, req.scope)?,
    };
    for k in 0..3 {
        let q = refine(p, req.scope, k as u8, k as u8)?;
        q.validate()
            .with_context(|| format!("Modell auf Stufe {k}"))?;
        let mesh = Mesh::build(&q).with_context(|| format!("Netz auf Stufe {k}"))?;
        plan.cells[k] = mesh.leaves.len();
        if k > 0 && req.scope != Scope::Front {
            ensure!(
                plan.cells[k] > plan.cells[k - 1],
                "Netzstufe {k} erzeugt keine zusätzlichen Zellen. Bereich und Material prüfen."
            );
        }
        plan.dt_s[k] = 3600. / (60. / q.step_minutes).ceil();
        plan.rain_s[k] = q
            .rain_time
            .map(|r| plan.dt_s[k].min(3600. / (60. / r.minutes).ceil()));
        plan.target_mm[k] = q.moving_front.map(|s| s.width_mm);
    }
    for (s, t) in SETS {
        let hours = req.hours.saturating_add(warmup) as u64;
        let base = (3600. / plan.dt_s[t as usize]).round() as u64;
        plan.minimum_cell_steps = plan.minimum_cell_steps.saturating_add(
            hours
                .saturating_mul(base)
                .saturating_mul(plan.cells[s as usize] as u64),
        );
    }
    Ok(plan)
}
#[derive(Default, Debug, Serialize)]
pub(crate) struct Ledger {
    pub window_hours: usize,
    pub windows: usize,
    pub material_kg_m2: f64,
    pub film_kg_m2: f64,
    pub total_kg_m2: f64,
    pub independent_kg_m2: f64,
    pub material_j_m2: f64,
    pub total_j_m2: f64,
    pub warmup_kg_m2: f64,
    pub warmup_j_m2: f64,
    pub mass_peak_kg_m2: f64,
    pub heat_peak_j_m2: f64,
    pub passed: bool,
}
fn ledger(o: &Outcome, area: f64) -> Result<Ledger> {
    ensure!(
        o.weather_hours > 0 && o.readings.len() == o.weather_hours + 1,
        "Unvollständige Stundenausgabe."
    );
    let mut res = Ledger {
        window_hours: o.weather_hours.min(24),
        ..Default::default()
    };
    let first = &o.readings[0];
    let extended = o.project.component_balance;
    let combined = |r: &observations::Reading| -> Result<[f64; 2]> {
        let x = r
            .components
            .as_deref()
            .context("Bilanzkomponenten fehlen")?;
        let e = x.cumulative.total();
        Ok([
            r.water_kg + x.stored.film_kg - e.mass(),
            x.stored.material() + x.stored.film_j - e.energy(),
        ])
    };
    let mut history = [[0.; 6]; 24];
    for (i, t) in o.readings.iter().enumerate() {
        ensure!(
            t.end - first.end == Duration::hours(i as i64)
                && t.values.len() == o.project.probes.len()
                && t.values.iter().flatten().all(|v| v.is_finite()),
            "Ungültige Stundenreihe bei {}",
            t.end
        );
        let water = t.water_kg - first.water_kg;
        let vapor = t.vapor_in_kg - t.vapor_out_kg;
        let liquid = t.absorption_kg - t.liquid_out_kg;
        let film = t.film_kg - first.film_kg;
        let solid = water - vapor - liquid - t.fixed_exchange_kg;
        let surface = film + t.runoff_kg + liquid - t.incident_kg;
        let total = water + film + t.runoff_kg - vapor - t.incident_kg - t.fixed_exchange_kg;
        let heat = t.enthalpy_j - first.enthalpy_j - t.heat_in_j;
        let separate = if extended {
            combined(t)?
        } else {
            [total, heat]
        };
        let err = [solid, surface, total, separate[0], heat, separate[1]];
        ensure!(
            err.iter().all(|x| x.is_finite())
                && (solid - t.mass_defect_kg).abs() <= 1e-7 * area
                && (heat - t.heat_defect_j).abs() <= 1e-4 * area
                && (t.vapor_net_kg - vapor).abs() <= 1e-8 * area,
            "Bilanz und Speicher bei {} widersprechen sich.",
            t.end
        );
        ensure!(
            t.film_kg >= -1e-8 * area
                && t.ice_kg >= -1e-8 * area
                && t.ice_kg <= t.water_kg + 1e-8 * area,
            "Unphysikalisches Inventar bei {}",
            t.end
        );
        if i > 0 {
            let prev = &o.readings[i - 1];
            ensure!(
                [
                    t.runoff_kg - prev.runoff_kg,
                    t.absorption_kg - prev.absorption_kg,
                    t.liquid_out_kg - prev.liquid_out_kg,
                    t.incident_kg - prev.incident_kg,
                    t.vapor_in_kg - prev.vapor_in_kg,
                    t.vapor_out_kg - prev.vapor_out_kg
                ]
                .into_iter()
                .all(|v| v.is_finite() && v >= -1e-8 * area),
                "Rückläufiger Summenzähler bei {}",
                t.end
            );
        }
        let idx = i % res.window_hours;
        if i >= res.window_hours {
            res.windows += 1;
            for (k, v) in [
                &mut res.material_kg_m2,
                &mut res.film_kg_m2,
                &mut res.total_kg_m2,
                &mut res.independent_kg_m2,
                &mut res.material_j_m2,
                &mut res.total_j_m2,
            ]
            .into_iter()
            .enumerate()
            {
                *v = (*v).max((err[k] - history[idx][k]).abs() / area);
            }
        }
        history[idx] = err;
    }
    if let Some(w) = &o.warmup {
        res.warmup_kg_m2 = w
            .max_24h_mass_error_kg
            .unwrap_or(w.mass_error_kg.abs() + w.film_error_kg.abs())
            / area;
        res.warmup_j_m2 = w.max_24h_energy_error_j.unwrap_or(w.energy_error_j.abs()) / area;
    }
    res.mass_peak_kg_m2 = res
        .material_kg_m2
        .max(res.film_kg_m2)
        .max(res.total_kg_m2)
        .max(res.independent_kg_m2)
        .max(res.warmup_kg_m2);
    res.heat_peak_j_m2 = res.material_j_m2.max(res.total_j_m2).max(res.warmup_j_m2);
    res.passed = res.mass_peak_kg_m2 <= MASS && res.heat_peak_j_m2 <= HEAT;
    Ok(res)
}

#[derive(Debug, Serialize)]
pub(crate) struct Run {
    pub id: String,
    pub space: u8,
    pub time: u8,
    pub cells: usize,
    pub max_cells: usize,
    pub changed_mesh: u64,
    pub steps: usize,
    pub antecedent: usize,
    pub min_dt_s: f64,
    pub max_dt_s: f64,
    pub iterations: IterationStats,
    pub seconds: f64,
    pub area_m2: f64,
    pub real_outdoor: bool,
    pub incident_kg_m2: f64,
    pub uptake_kg_m2: f64,
    pub ledger: Ledger,
    pub curve_overshoot_kg_m3: f64,
    pub separate_ledger: bool,
    pub initial_mass_kg_m2: f64,
    pub initial_heat_j_m2: f64,
    pub start: DateTime<Utc>,
    pub until: DateTime<Utc>,
    pub reported_hours: usize,
    clock: Clock,
    #[serde(skip)]
    values: Vec<Vec<[f64; 3]>>,
    #[serde(skip)]
    rain: Vec<f64>,
}
fn unpack(mut o: Outcome, c: Clock, space: u8, time: u8, plan: &Plan, seconds: f64) -> Result<Run> {
    let real_outdoor = o.outdoor_area_m2 > 0.;
    let area = if real_outdoor {
        o.outdoor_area_m2
    } else {
        (1..3)
            .map(|a| o.project.axes[a].last().unwrap() - o.project.axes[a][0])
            .product()
    };
    ensure!(area > 0. && area.is_finite(), "Ungültige Bezugsfläche");
    let antecedent = o.warmup.as_ref().map_or(0, |x| x.accepted_steps);
    c.assess(o.accepted_steps + antecedent, o.weather_hours + plan.warmup)?;
    let ledger = ledger(&o, area)?;
    let start = o.readings[0].end;
    let cells = plan.cells[space as usize];
    let min_dt_s = c.0.iter().map(|b| b.dt_s).fold(f64::INFINITY, f64::min);
    let max_dt_s = c.0.iter().map(|b| b.dt_s).fold(0., f64::max);
    let last = o.readings.last().unwrap();
    let mut rain: Vec<f64> = o
        .readings
        .windows(2)
        .map(|p| (p[1].incident_kg - p[0].incident_kg) / area)
        .collect();
    rain.push(o.warmup.as_ref().map_or(0., |w| w.balance.rain_incident) / area);
    let values = o
        .readings
        .iter()
        .skip(1)
        .map(|r| r.values.clone())
        .collect();
    let result = Run {
        initial_mass_kg_m2: o
            .warmup
            .as_ref()
            .map_or(o.readings[0].water_kg, |w| w.initial_water_kg)
            / area,
        initial_heat_j_m2: o
            .warmup
            .as_ref()
            .map_or(o.readings[0].enthalpy_j, |w| w.initial_enthalpy_j)
            / area,
        id: format!("S{space}T{time}"),
        space,
        time,
        cells,
        max_cells: o.movement.as_ref().map_or(cells, |m| m.max_cells),
        changed_mesh: o.movement.as_ref().map_or(0, |m| m.changes),
        steps: o.accepted_steps,
        antecedent,
        min_dt_s,
        max_dt_s,
        iterations: o.iterations,
        seconds,
        area_m2: area,
        real_outdoor,
        start,
        until: last.end,
        incident_kg_m2: last.incident_kg / area,
        uptake_kg_m2: last.absorption_kg / area,
        separate_ledger: o.project.component_balance,
        ledger,
        clock: c,
        values,
        rain,
        reported_hours: o.weather_hours,
        curve_overshoot_kg_m3: o
            .curve_overshoot_kg_m3
            .max(o.warmup.take().map_or(0., |w| w.curve_overshoot_kg_m3)),
    };
    Ok(result)
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(crate) struct Peak {
    pub abs: f64,
    pub hour: usize,
    pub coarse: f64,
    pub fine: f64,
    pub rms: f64,
}
impl Peak {
    fn insert(&mut self, coarse: f64, fine: f64, hour: usize) {
        let e = (coarse - fine).abs();
        self.rms += e * e;
        if self.hour == 0 || e > self.abs {
            self.abs = e;
            self.coarse = coarse;
            self.fine = fine;
            self.hour = hour;
        }
    }
}
#[derive(Debug, Serialize)]
pub(crate) struct Pair {
    pub from: String,
    pub to: String,
    pub shared_clock: bool,
    pub clock_halved: bool,
    pub same_load: bool,
    pub same_inventory: bool,
    pub largest_load_discrepancy_kg_m2: f64,
    pub by_probe: Vec<[Peak; 3]>,
    pub worst: [usize; 3],
    pub uptake_abs_kg_m2: f64,
    pub uptake_relative: Option<f64>,
    pub uptake_ok: bool,
    pub within_limits: bool,
    pub comparable: bool,
    pub passed: bool,
}
impl Pair {
    pub fn peak(&self, col: usize) -> Peak {
        self.by_probe[self.worst[col]][col]
    }
}
fn uptake_test(a: f64, b: f64) -> (f64, Option<f64>, bool) {
    let u = (a - b).abs();
    let rel = if b > 0. { Some(u / b) } else { None };
    (
        u,
        rel,
        if a.max(b) <= DRY {
            u <= MASS
        } else {
            rel.is_some_and(|v| v <= UPTAKE)
        },
    )
}
fn pair(a: &Run, b: &Run) -> Result<Pair> {
    ensure!(
        a.start == b.start
            && a.until == b.until
            && a.values.len() == b.values.len()
            && a.real_outdoor == b.real_outdoor
            && (a.area_m2 - b.area_m2).abs() <= 1e-9 * a.area_m2,
        "Vergleichszeit oder Bezugsfläche verändert"
    );
    let shared_clock = a.clock == b.clock;
    let clock_halved = a.clock.halved(&b.clock);
    let load = a
        .rain
        .iter()
        .zip(&b.rain)
        .map(|(x, y)| (x - y).abs())
        .fold(0., f64::max)
        .max((a.incident_kg_m2 - b.incident_kg_m2).abs());
    let same_load = load <= RAIN_TOL;
    let mut by_probe = vec![[Peak::default(); 3]; a.values[0].len()];
    for (h, (va, vb)) in a.values.iter().zip(&b.values).enumerate() {
        for (i, (x, y)) in va.iter().zip(vb).enumerate() {
            for k in 0..3 {
                by_probe[i][k].insert(x[k], y[k], h + 1);
            }
        }
    }
    let mut worst = [0usize; 3];
    let mut high = [-1.; 3];
    for (i, peaks) in by_probe.iter_mut().enumerate() {
        for (k, pk) in peaks.iter_mut().enumerate() {
            pk.rms = (pk.rms / a.values.len() as f64).sqrt();
            ensure!(pk.rms.is_finite(), "Nichtendliche Differenzen");
            if pk.abs > high[k] {
                high[k] = pk.abs;
                worst[k] = i;
            }
        }
    }
    let (uptake_abs_kg_m2, uptake_relative, uptake_ok) =
        uptake_test(a.uptake_kg_m2, b.uptake_kg_m2);
    let within_limits =
        by_probe[worst[0]][0].abs <= DT_K && by_probe[worst[1]][1].abs <= DRH_PP && uptake_ok;
    let same_inventory = (a.initial_mass_kg_m2 - b.initial_mass_kg_m2).abs() <= MASS
        && (a.initial_heat_j_m2 - b.initial_heat_j_m2).abs() <= HEAT;
    let comparable = same_load
        && same_inventory
        && if a.space == b.space {
            clock_halved
        } else if a.time == b.time {
            shared_clock
        } else {
            true
        };
    let passed = within_limits && comparable && a.ledger.passed && b.ledger.passed;
    Ok(Pair {
        from: a.id.clone(),
        to: b.id.clone(),
        shared_clock,
        clock_halved,
        same_load,
        same_inventory,
        by_probe,
        worst,
        largest_load_discrepancy_kg_m2: load,
        uptake_abs_kg_m2,
        uptake_relative,
        uptake_ok,
        within_limits,
        comparable,
        passed,
    })
}
#[derive(Debug, Serialize)]
pub(crate) struct Trend {
    pub probe: usize,
    pub hour: usize,
    pub triplet: [f64; 3],
    pub monotone: bool,
    pub apparent_order: Option<f64>,
    pub richardson_shift: Option<f64>,
    pub scaled_abs: Option<f64>,
}
fn trend(values: [f64; 3], id: usize, h: usize, permitted: bool) -> Trend {
    let [a, b, c] = values;
    let r = a - b;
    let s = b - c;
    let monotone = r.signum() == s.signum() && r.abs() > s.abs() && s.abs() > 0.;
    let clear = s.abs() > 64. * f64::EPSILON * a.abs().max(b.abs()).max(c.abs()).max(1.);
    let apparent_order = (monotone && clear && permitted)
        .then(|| (r / s).log2())
        .filter(|p| p.is_finite() && *p > 0.);
    let shift = apparent_order
        .map(|_| -s / (r / s - 1.))
        .filter(|q| q.is_finite());
    Trend {
        probe: id,
        hour: h,
        triplet: values,
        monotone,
        apparent_order,
        richardson_shift: shift,
        scaled_abs: shift.map(|q| 1.25 * q.abs()),
    }
}
#[derive(Debug, Serialize)]
pub(crate) struct Series {
    pub coarse: Pair,
    pub fine: Pair,
    pub trend: [Trend; 3],
    pub reduced: [bool; 3],
    pub isolated: bool,
}
fn series(a: &Run, b: &Run, c: &Run, isolated: bool, uniform: bool) -> Result<Series> {
    let coarse = pair(a, b)?;
    let fine = pair(b, c)?;
    let reduced = std::array::from_fn(|k| fine.peak(k).abs <= coarse.peak(k).abs);
    let isolated = isolated && coarse.comparable && fine.comparable;
    let trend = std::array::from_fn(|k| {
        let i = fine.worst[k];
        let h = fine.peak(k).hour;
        let f = [a, b, c].map(|r| r.values[h - 1][i][k]);
        trend(f, i, h, isolated && uniform)
    });
    Ok(Series {
        coarse,
        fine,
        trend,
        reduced,
        isolated,
    })
}
#[derive(Debug, Default, Clone, Copy, Serialize)]
pub(crate) struct Mixed {
    pub peak: f64,
    pub probe: usize,
    pub hour: usize,
}
fn interaction(a: &Run, b: &Run, c: &Run, d: &Run) -> [Mixed; 3] {
    let mut m = [Mixed::default(); 3];
    for h in 0..a.values.len() {
        for i in 0..a.values[h].len() {
            for k in 0..3 {
                let x = (a.values[h][i][k] - b.values[h][i][k])
                    - (c.values[h][i][k] - d.values[h][i][k]);
                if m[k].hour == 0 || x.abs() > m[k].peak {
                    m[k] = Mixed {
                        peak: x.abs(),
                        probe: i,
                        hour: h + 1,
                    };
                }
            }
        }
    }
    m
}
#[derive(Debug, Serialize)]
pub(crate) struct Study {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alignment: Option<sync_clock::Audit>,
    pub request: Request,
    pub plan: Plan,
    pub project: Project,
    pub cases: Vec<Run>,
    pub space: Series,
    pub time: Series,
    pub actual: Pair,
    pub mixed: [Mixed; 3],
    pub ledger_ok: bool,
    pub levels_exercised: bool,
    pub inputs_comparable: bool,
    pub final_pairs_in_limits: bool,
    pub isolated_test_passed: bool,
    pub baseline_in_limits: bool,
    pub diagnostic: Vec<String>,
    pub limits: serde_json::Value,
}
impl Study {
    pub(crate) fn report_csv(&self, path: &Path) -> Result<()> {
        let file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)?;
        let mut csv = csv::Writer::from_writer(file);
        csv.write_record([
            "series",
            "from",
            "to",
            "probe_index",
            "name",
            "quantity",
            "unit",
            "end_utc",
            "hour",
            "coarse",
            "fine",
            "fine_minus_coarse",
            "max_abs",
            "rms",
            "comparable",
            "within_pair_limits",
            "isolated_series",
        ])?;
        for (name, p, isolated) in [
            ("space", &self.space.coarse, Some(self.space.isolated)),
            ("space", &self.space.fine, Some(self.space.isolated)),
            ("time", &self.time.coarse, Some(self.time.isolated)),
            ("time", &self.time.fine, Some(self.time.isolated)),
            ("original", &self.actual, None),
        ] {
            for (i, peaks) in p.by_probe.iter().enumerate() {
                for (k, v) in peaks.iter().enumerate() {
                    let time = self.cases[0].start + Duration::hours(v.hour as i64);
                    let label = &self.project.probes[i].name;
                    let safe = if label.trim_start().starts_with(['=', '+', '-', '@']) {
                        format!("'{label}")
                    } else {
                        label.clone()
                    };
                    csv.write_record([
                        name.to_string(),
                        p.from.clone(),
                        p.to.clone(),
                        i.to_string(),
                        safe,
                        ["temperature", "relative_humidity", "water"][k].into(),
                        ["degC", "pct", "kg_m3"][k].into(),
                        time.to_rfc3339(),
                        v.hour.to_string(),
                        v.coarse.to_string(),
                        v.fine.to_string(),
                        (v.fine - v.coarse).to_string(),
                        v.abs.to_string(),
                        v.rms.to_string(),
                        p.comparable.to_string(),
                        p.within_limits.to_string(),
                        isolated.map(|v| v.to_string()).unwrap_or_default(),
                    ])?;
                }
            }
        }
        csv.flush()?;
        Ok(())
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
        {
            return self.report_csv(path);
        }
        use std::io::Write;
        let f = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)?;
        let mut out = std::io::BufWriter::new(f);
        serde_json::to_writer_pretty(&mut out, &self)?;
        out.flush()?;
        Ok(())
    }
}

fn problems(p: &Project, req: Request) -> Vec<String> {
    let mut v = vec![];
    if req.scope == Scope::Front {
        v.push("Das bewegliche Netz hängt vom Zeitverlauf ab. Die Prüfung misst die gemeinsame Empfindlichkeit.".into());
    }
    for (f, b) in p
        .boundaries
        .iter()
        .enumerate()
        .chain(p.overrides.iter().map(|(i, b)| (*i % 6, b)))
    {
        if b.rain_panel.is_some_and(|q| q.per_face)
            && (0..if p.is_3d { 3 } else { 2 }).any(|k| k != f / 2 && p.refinement_axes[k])
        {
            v.push("Bei Teilung entlang der Fassade kann sich die räumliche Verteilung des Schlagregens ändern.".into());
            break;
        }
    }
    if !p.regions.is_empty() {
        // A region selected by cell centre must not silently change when a
        // parent is split. Compare exact labels on every coarse/fine overlap.
        if !region_stable(p, req.scope).unwrap_or(false) {
            v.push("Lokale Anfangswerte erfassen je nach Netz unterschiedliche Bereiche.".into());
        }
    }
    if !p.air_ports.is_empty() {
        v.push("Luftanschlüsse verteilen ihren Zustrom auf die jeweils getroffene Zelle. Ihre wirksame Fläche kann sich ändern.".into());
    }
    v
}
fn region_stable(p: &Project, scope: Scope) -> Result<bool> {
    let mut last: Vec<crate::tree::Leaf> = vec![];
    for level in 0..3 {
        let mesh = Mesh::build(&refine(p, scope, level, 0)?)?;
        let label = |cell: &crate::tree::Leaf| {
            p.regions.iter().position(|q| {
                q.material.is_none_or(|m| p.cells[cell.root] == Some(m))
                    && (0..3)
                        .all(|a| (q.lo[a]..q.hi[a]).contains(&(0.5 * (cell.lo[a] + cell.hi[a]))))
            })
        };
        if !last.is_empty() {
            let mut j = 0;
            for x in &mesh.leaves {
                while j < last.len()
                    && !(last[j].root == x.root
                        && (0..3).all(|a| x.lo[a] >= last[j].lo[a] && x.hi[a] <= last[j].hi[a]))
                {
                    j += 1;
                }
                if j == last.len() || label(x) != label(&last[j]) {
                    return Ok(false);
                }
            }
        }
        last = mesh.leaves;
    }
    Ok(true)
}
fn profile_inputs(p: &Project) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut map = BTreeMap::new();
    for b in p.boundaries.iter().chain(p.overrides.values()) {
        for path in [&b.profile_csv, &b.rain_distribution_csv] {
            if !path.is_empty() && b.kind != Kind::Sealed && !map.contains_key(path) {
                map.insert(
                    path.clone(),
                    std::fs::read(path).with_context(|| format!("Eingabedatei {path}"))?,
                );
            }
        }
    }
    Ok(map)
}
pub(crate) fn analyze(
    input: Project,
    req: Request,
    progress: &dyn Fn(String, f32) -> Result<()>,
) -> Result<Study> {
    analyze_mode(input, req, false, progress)
}
pub(crate) fn aligned(
    input: Project,
    req: Request,
    progress: &dyn Fn(String, f32) -> Result<()>,
) -> Result<Study> {
    ensure!(
        input.moving_front.is_none() && input.time_control.is_none(),
        "Für das gemeinsame Zeitraster ein festes Netz ohne automatische Schrittweitenregelung wählen. Die Regensteuerung darf aktiv bleiben."
    );
    analyze_mode(input, req, true, progress)
}
fn analyze_mode(
    input: Project,
    req: Request,
    coordinate: bool,
    progress: &dyn Fn(String, f32) -> Result<()>,
) -> Result<Study> {
    let plan = preview(&input, req)?;
    let mut p = input.clone();
    let mut weather = Weather::load(&p.climate, &|s, q| progress(s, 0.02 * q))?;
    p.climate.limit_hours(&mut weather, req.hours)?;
    p.output_hours = req.hours;
    p.component_balance = p.physics.faces;
    let inputs = profile_inputs(&p)?;
    let mut diagnostic = problems(&p, req);
    let inputs_comparable = diagnostic.is_empty();
    let mut coordinator = coordinate.then(sync_clock::Coordinator::default);
    let mut runs = Vec::new();
    let mut round = 0;
    loop {
        let first = usize::from(round > 0);
        runs.truncate(first);
        let total = 7 - first;
        for (index, (s, t)) in SETS.into_iter().enumerate().skip(first) {
            let model = refine(&p, req.scope, s, t)?;
            let update = |msg: String, q: f32| {
                let count = index + 1 - first;
                let prefix = if round == 0 {
                    String::new()
                } else {
                    format!("Gemeinsames Raster {round} · ")
                };
                progress(
                    format!("{prefix}{count} / {total} · S{s}T{t} · {msg}"),
                    0.02 + 0.98 * ((count - 1) as f32 + q.clamp(0., 1.)) / total as f32,
                )
            };
            update(format!("{} Startzellen", plan.cells[s as usize]), 0.)?;
            let mut clock = if index == 0 {
                Clock::default()
            } else {
                coordinator.as_ref().map(|q| q.clock(t)).unwrap_or_default()
            };
            let start = std::time::Instant::now();
            let (o, _) = run_measured(model, &weather, &update, None, Some(&mut clock))
                .with_context(|| format!("Rechnung S{s}T{t}"))?;
            if let Some(q) = &mut coordinator {
                q.collect(&mut clock)
            }
            for (path, bytes) in &inputs {
                ensure!(
                    std::fs::read(path)?.as_slice() == bytes,
                    "Geänderte Eingabedatei {path}"
                );
            }
            update("Bilanz und Messstellen prüfen".into(), 1.)?;
            runs.push(unpack(
                o,
                clock,
                s,
                t,
                &plan,
                start.elapsed().as_secs_f64(),
            )?);
        }
        let Some(q) = &mut coordinator else {
            break;
        };
        if !q.repeat(&runs)? {
            break;
        }
        round += 1;
    }
    let alignment = coordinator.map(|q| q.audit);
    if alignment.as_ref().is_some_and(|x| !x.synchronized) {
        diagnostic.push("Die tatsächlichen Zeitfolgen ließen sich nicht vollständig synchronisieren. Die letzte Runde ist nur diagnostisch.".into());
    }
    let ledger_ok = runs.iter().all(|r| r.ledger.passed);
    let levels_exercised = req.scope != Scope::Front
        || [1, 3, 6]
            .windows(2)
            .all(|ix| runs[ix[0]].max_cells < runs[ix[1]].max_cells);
    let space = series(
        &runs[1],
        &runs[3],
        &runs[6],
        inputs_comparable,
        req.scope == Scope::Whole,
    )?;
    let time = series(
        &runs[4],
        &runs[5],
        &runs[6],
        req.scope != Scope::Front,
        true,
    )?;
    let actual = pair(&runs[0], &runs[6])?;
    let mixed = interaction(&runs[2], &runs[3], &runs[5], &runs[6]);
    let final_pairs_in_limits = space.fine.within_limits && time.fine.within_limits;
    if !levels_exercised {
        diagnostic.push("Die Front hat nicht alle drei Auflösungen erkennbar beansprucht.".into());
    }
    if !space.coarse.shared_clock || !space.fine.shared_clock {
        diagnostic.push("Zeitfolgen der drei Netze weichen voneinander ab. Der Ortsfehler ist mit dem Zeitfehler vermischt.".into());
    }
    if !time.coarse.clock_halved || !time.fine.clock_halved {
        diagnostic.push("Die angenommenen Zeitschritte wurden nicht an jeder Stelle halbiert. Regenintervalle, Zeitschrittregelung und Rückfälle prüfen.".into());
    }
    if [
        &space.coarse,
        &space.fine,
        &time.coarse,
        &time.fine,
        &actual,
    ]
    .iter()
    .any(|q| !q.same_load)
    {
        diagnostic.push(
            "Die flächenbezogene Regenlast stimmt zwischen den Rechnungen nicht überein.".into(),
        );
    }
    if [
        &space.coarse,
        &space.fine,
        &time.coarse,
        &time.fine,
        &actual,
    ]
    .iter()
    .any(|q| !q.same_inventory)
    {
        diagnostic.push("Der Wasser- oder Wärmeinhalt vor dem Vorlauf hängt vom Netz ab.".into());
    }
    if !ledger_ok {
        diagnostic.push("Mindestens eine Bilanz überschreitet die internen Grenzen.".into());
    }
    if !runs[0].real_outdoor {
        diagnostic.push("Keine Außenfläche. Bilanzbezug ist Höhe mal Breite des umschließenden Bereichs in Y und Z.".into());
    }
    if !runs[0].separate_ledger {
        diagnostic.push(
            "Ohne gekoppelte Flächen steht nur die einfache Wärmebilanz zur Verfügung.".into(),
        );
    }
    if req.hours < 24 {
        diagnostic.push(
            "Kürzer als ein Tag. Die Bilanz bezieht sich auf den gesamten Ausschnitt.".into(),
        );
    }
    if !space.reduced[..2].iter().all(|a| *a) || !time.reduced[..2].iter().all(|a| *a) {
        diagnostic.push("Mindestens ein Spitzenunterschied bei Temperatur oder Feuchte wächst trotz Verfeinerung.".into());
    }
    let isolated_test_passed = final_pairs_in_limits
        && ledger_ok
        && alignment.as_ref().is_none_or(|a| a.synchronized)
        && space.isolated
        && time.isolated
        && levels_exercised
        && req.hours >= 24
        && runs[0].separate_ledger;
    let baseline_in_limits = actual.within_limits && actual.comparable && ledger_ok;
    Ok(Study {
        alignment,
        request: req,
        plan,
        project: input,
        cases: runs,
        space,
        time,
        actual,
        mixed,
        diagnostic,
        ledger_ok,
        levels_exercised,
        inputs_comparable,
        baseline_in_limits,
        final_pairs_in_limits,
        isolated_test_passed,
        limits: serde_json::json!({"temperature_K":DT_K,"RH_pp":DRH_PP,"uptake_relative":UPTAKE,
             "negligible_kg_m2":DRY,"mass_kg_m2":MASS,"energy_J_m2":HEAT,"rain_kg_m2":RAIN_TOL}),
    })
}

impl Study {
    pub(crate) fn series_csv(&self, path: &Path) -> Result<()> {
        let file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)?;
        let mut csv = csv::Writer::from_writer(file);
        csv.write_record([
            "end_utc",
            "hour",
            "probe_index",
            "name",
            "case",
            "T_degC",
            "rh_pct",
            "water_kg_m3",
            "diff_T_to_S2T2_K",
            "diff_rh_to_S2T2_pp",
            "diff_water_to_S2T2_kg_m3",
        ])?;
        for h in 0..self.request.hours {
            let time = self.cases[0].start + Duration::hours(1 + h as i64);
            for (i, p) in self.project.probes.iter().enumerate() {
                let label = &p.name;
                let safe = if label.trim_start().starts_with(['=', '+', '-', '@']) {
                    format!("'{label}")
                } else {
                    label.clone()
                };
                let [t, r, w] = self.cases[6].values[h][i];
                for v in &self.cases {
                    let [a, b, c] = v.values[h][i];
                    csv.serialize((time, h + 1, i, &safe, &v.id, a, b, c, a - t, b - r, c - w))?;
                }
            }
        }
        csv.flush()?;
        Ok(())
    }
}
#[cfg(feature = "desktop")]
impl Run {
    pub(crate) fn value(&self, probe: usize, quantity: usize, index: usize) -> f64 {
        self.values[index][probe][quantity]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{InitialRegion, MovingFront, RainTime, WeatherMode};
    fn slab() -> Result<Project> {
        let mut p = Project::demo()?;
        p.layers.clear();
        p.is_3d = false;
        p.climate.mode = WeatherMode::Constant;
        p.climate.hours = 48;
        p.axes = [vec![0., 0.015, 0.050], vec![0., 0.2, 0.5], vec![0., 1.]];
        p.cells = vec![Some(0); 4];
        p.materials.truncate(1);
        p.refinement_axes = [true, false, false];
        p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
        p.probes = vec![Probe {
            name: "Mitte".into(),
            size: [0.015, 0.2, 1.],
            xyz: [0.0075, 0.1, 0.5],
            material: Some(0),
            cylinder_axis: None,
        }];
        Ok(p)
    }
    const ALL: Request = Request {
        hours: 25,
        scope: Scope::Whole,
    };
    #[test]
    fn equal_counts_do_not_imply_equal_clocks_and_order_is_signed() {
        let mut a = Clock::default();
        a.accepted(Method::Euler, 1800., 1);
        a.accepted(Method::Euler, 1800., 1);
        let mut b = Clock::default();
        b.accepted(Method::Euler, 900., 3);
        b.accepted(Method::Sdirk2, 900., 1);
        assert!(!a.halved(&b));
        assert!(a.assess(2, 1).is_ok() && b.assess(4, 1).is_ok());
        let mut c = Clock::default();
        c.accepted(Method::Euler, 900., 4);
        assert!(a.halved(&c));
        assert_ne!(b, c);
        let q = trend([36., 24., 21.], 0, 1, true);
        assert_eq!(q.apparent_order, Some(2.));
        assert_eq!(q.richardson_shift, Some(-1.));
        assert_eq!(q.scaled_abs, Some(1.25));
        for v in [[0., 1., 0.9], [1., 1., 1.], [1., 2., 3.], [2., 2.1, 3.]] {
            assert!(trend(v, 0, 1, true).apparent_order.is_none());
        }
        assert!(trend([36., 24., 21.], 0, 1, false).apparent_order.is_none());
        assert!(uptake_test(0., 0.).2 && !uptake_test(0.001, 0.).2 && !uptake_test(1., 0.).2);
        assert!(uptake_test(1.009, 1.).2 && !uptake_test(1.011, 1.).2);
        assert_eq!(clock_minutes(40., 2).unwrap(), 7.5);
        for n in 1..=1500 {
            assert_eq!(
                (60. / clock_minutes((60. / n as f64).next_up(), 2).unwrap()).ceil(),
                (4 * n) as f64
            );
        }
    }
    #[test]
    fn preflight_preserves_geometry_and_refuses_ambiguous_studies() -> Result<()> {
        let mut p = slab()?;
        let q = Scope::parse("strip:0:2.5")?;
        assert_eq!(preview(&p, ALL)?.cells, [4, 8, 16]);
        assert_eq!(preview(&p, Request { scope: q, ..ALL })?.cells, [4, 8, 16]);
        let tight = Scope::parse("strip:0:0")?;
        assert_eq!(
            preview(
                &p,
                Request {
                    scope: tight,
                    ..ALL
                }
            )?
            .cells,
            [4, 6, 12]
        );
        assert!(
            preview(
                &p,
                Request {
                    scope: Scope::Zones,
                    ..ALL
                }
            )
            .is_err()
        );
        let mut v = refine(&p, q, 1, 1)?;
        assert_eq!(v.zones.len(), 1);
        assert_eq!(v.cells, p.cells);
        assert_eq!(v.axes, p.axes);
        v.zones[0].depth = 7;
        assert!(
            preview(
                &v,
                Request {
                    scope: Scope::Zones,
                    ..ALL
                }
            )
            .is_err()
        );
        p.step_minutes = 0.03;
        assert!(preview(&p, ALL).is_err());
        p.step_minutes = 60.;
        p.regions.push(InitialRegion {
            lo: [0.; 3],
            hi: [0.015, 1., 1.],
            material: None,
            t: 20.,
            rh: 60.,
        });
        assert!(region_stable(&p, Scope::Whole)?);
        p.regions[0].hi[0] = 0.011;
        assert!(!region_stable(&p, Scope::Whole)?);
        p.probes.clear();
        assert!(preview(&p, ALL).is_err());
        Ok(())
    }
    #[test]
    fn sealed_equilibrium_study_uses_seven_runs_and_rolling_windows() -> Result<()> {
        for choice in 0..3 {
            let mut p = slab()?;
            if choice == 1 {
                p.sdirk2 = true;
            }
            if choice == 2 {
                p.time_control = Some(Default::default());
            }
            let s = analyze(p, ALL, &|_, _| Ok(()))?;
            assert_eq!(s.cases.len(), 7);
            assert!(
                s.cases
                    .iter()
                    .all(|x| x.ledger.windows == 2 && x.ledger.passed)
            );
            assert!(s.time.fine.clock_halved && s.space.fine.shared_clock);
            assert!(
                s.isolated_test_passed && s.baseline_in_limits,
                "{:?}",
                s.diagnostic
            );
            assert!(s.actual.peak(0).abs < 1e-10);
            assert!(serde_json::to_string(&s)?.contains("S2T2"));
        }
        Ok(())
    }
    #[test]
    fn short_rain_segments_are_halved_together_without_touching_original_or_warmup() -> Result<()> {
        let mut p = slab()?;
        p.boundaries[0] = Boundary::new(Kind::Outdoor);
        p.boundaries[0].weather = true;
        p.boundaries[0].film_capacity = 0.1;
        p.climate.mode = WeatherMode::Csv;
        p.step_minutes = 30.;
        let mut csv =
            String::from("time_utc,temperature_c,rh_pct,rain_mm,wind_ms,wind_from_deg,wdr_mm\n");
        for i in 1..=6 {
            csv += &format!(
                "2018-03-04T{i:02}:00:00Z,15,70,0.05,2,225,{}\n",
                if i == 2 || i == 4 { 0.002 } else { 0. }
            );
        }
        p.climate.csv_text = Some(csv);
        p.climate.csv_range = Some(crate::time_window::Interval {
            from: "2018-03-04 02:00".into(),
            until: "2018-03-04 06:00".into(),
            warmup_hours: 2,
        });
        let file = std::env::temp_dir().join(format!(
            "hygro-sync-{}-{}.csv",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let mut text = String::from("hour_end_utc,from_s,to_s,fraction\n");
        for k in [2, 4] {
            for s in ["0,199,0.1", "199,271,0.12", "271,3600,0.78"] {
                text += &format!("2018-03-04T{k:02}:00:00Z,{s}\n");
            }
        }
        use std::io::Write;
        std::fs::File::create_new(&file)?.write_all(text.as_bytes())?;
        p.boundaries[0].rain_distribution_csv = file.to_string_lossy().to_string();
        let req = Request { hours: 4, ..ALL };
        let native = analyze(p.clone(), req, &|_, _| Ok(()));
        let advanced = aligned(p, req, &|_, _| Ok(()));
        std::fs::remove_file(file)?;
        let native = native?;
        let advanced = advanced?;
        let a = advanced.alignment.as_ref().unwrap();
        assert!(
            a.synchronized && a.rounds.len() >= 2 && a.original.is_some() && advanced.ledger_ok
        );
        assert!(native.alignment.is_none() && !native.time.isolated && advanced.time.isolated);
        assert_eq!(native.cases[0].clock, advanced.cases[0].clock);
        assert_eq!(native.cases[0].values, advanced.cases[0].values);
        let original = a.original.as_ref().unwrap();
        for (i, r) in native.cases.iter().enumerate() {
            assert_eq!(
                serde_json::to_value(&r.clock)?,
                original["cases"][i]["clock"]
            );
            assert!(
                (r.incident_kg_m2 - 0.002).abs() < 1e-10
                    && (advanced.cases[i].incident_kg_m2 - r.incident_kg_m2).abs() < 1e-10
            );
        }
        let cases = &advanced.cases;
        assert_eq!(cases[5].antecedent, 2 * cases[4].antecedent);
        assert_eq!(cases[6].steps, 2 * cases[5].steps);
        assert_eq!(cases[1].clock, cases[3].clock);
        assert_eq!(cases[3].clock, cases[6].clock);
        assert!(!advanced.isolated_test_passed); // <24 hours
        Ok(())
    }
    #[test]
    fn common_clock_has_no_cost_on_an_already_matched_history() -> Result<()> {
        for sd in [false, true] {
            let mut p = slab()?;
            p.sdirk2 = sd;
            let info = aligned(p, ALL, &|_, _| Ok(()))?;
            let a = info.alignment.as_ref().unwrap();
            assert!(
                a.synchronized
                    && info.isolated_test_passed
                    && a.rounds.len() == 1
                    && a.original.is_none()
            );
        }
        let mut p = slab()?;
        p.time_control = Some(crate::project::TimeControl::default());
        assert!(aligned(p, ALL, &|_, _| Ok(())).is_err());
        Ok(())
    }
    #[test]
    fn rain_and_history_keep_the_same_integrals_and_catch_defects() -> Result<()> {
        let mut p = slab()?;
        p.boundaries[0] = Boundary::new(Kind::Outdoor);
        p.boundaries[0].film_capacity = 0.04;
        p.boundaries[0].weather = true;
        p.climate.mode = WeatherMode::Csv;
        let mut csv =
            String::from("time_utc,temperature_c,rh_pct,rain_mm,wind_ms,wind_from_deg,wdr_mm\n");
        for i in 1..=8 {
            csv += &format!(
                "2018-03-04T{i:02}:00:00Z,15,70,0.05,2,225,{}\n",
                if i == 2 || i == 4 { 0.02 } else { 0. }
            );
        }
        p.climate.csv_text = Some(csv);
        p.climate.csv_range = Some(crate::time_window::Interval {
            from: "2018-03-04 02:00".into(),
            until: "2018-03-04 07:00".into(),
            warmup_hours: 2,
        });
        p.rain_time = Some(RainTime {
            minutes: 15.,
            after_hours: 1,
            threshold_mm: 0.001,
        });
        let req = Request { hours: 4, ..ALL };
        let s = analyze(p.clone(), req, &|_, _| Ok(()))?;
        assert!(s.ledger_ok && !s.isolated_test_passed);
        assert!(
            s.cases
                .iter()
                .all(|x| x.antecedent >= 5 && (x.incident_kg_m2 - 0.02).abs() < 1e-9)
        );
        let weather = Weather::load(&p.climate, &|_, _| Ok(()))?;
        p.component_balance = true;
        let mut o = run(p, weather, &|_, _| Ok(()))?;
        assert!(ledger(&o, 0.5)?.passed);
        let n = o.readings.len() - 1;
        o.readings[n]
            .components
            .as_mut()
            .unwrap()
            .cumulative
            .inside
            .convection_j += 2.;
        assert!(!ledger(&o, 0.5)?.passed);
        o.readings[1].water_kg += 0.01;
        assert!(ledger(&o, 0.5).is_err());
        Ok(())
    }
    #[test]
    fn moving_study_preserves_clock_across_rebuilds_and_never_promises_isolation() -> Result<()> {
        let mut p = slab()?;
        p.initial_rh = 99.99;
        p.boundaries[0] = Boundary {
            t: p.initial_t,
            rh: 100.,
            weather: false,
            ..Boundary::new(Kind::Fixed)
        };
        p.moving_front = Some(MovingFront {
            region_m: None,
            width_mm: 8.,
            margin_mm: 10.,
            rh_pp_per_mm: 1.,
            water_per_mm: 1.,
            every_steps: 2,
            max_cells: 1000,
        });
        let study = analyze(
            p,
            Request {
                hours: 1,
                scope: Scope::Front,
            },
            &|_, _| Ok(()),
        )?;
        assert!(
            study
                .cases
                .iter()
                .all(|v| v.max_cells > v.cells && v.changed_mesh > 0)
        );
        assert!(!study.isolated_test_passed && !study.space.isolated);
        Ok(())
    }
}
