#[path="newton_trace.rs"]
mod newton_trace;
#[path="saved_result.rs"]
mod saved_result;
#[path="convergence.rs"]
pub(crate) mod convergence;
#[path="moving_front.rs"]
mod moving_front;
#[path="trace_check.rs"]
mod trace_check;
pub(crate) use trace_check::audit as verify_trace;
#[path="front_log.rs"]
mod front_log;
#[path="warmup.rs"]
mod warmup;
pub use warmup::Warmup;
#[path="hydraulic_newton.rs"]
mod hydraulic_newton;
#[path="saturated.rs"]
mod saturated;
#[path="sdirk.rs"]
mod sdirk;
pub(crate) use coupling_audit::{verify_time,multi_time,trace_space};
#[path="pressure_audit.rs"]
mod pressure_audit;
pub(crate) use pressure_audit::audit as verify_pressure;
#[cfg(test)]
#[path="darcy_series.rs"]
mod darcy_series;
#[path="gardner.rs"]
mod gardner;
pub(crate) use gardner::audit as gardner_audit;
#[path="energy_ledger.rs"]
mod energy_ledger;
#[path="coating.rs"]
mod coating;
#[path="air_clock.rs"]
mod air_clock;
pub(crate) use air_clock::check as air_clock_check;
#[path="rain_distribution.rs"]
mod rain_distribution;
#[path="rain_clock.rs"]
mod rain_clock;
#[path="time_control.rs"]
mod time_control;
#[path="gas.rs"]
mod gas;
#[path="gap_exchange.rs"]
mod gap_exchange;
#[path="forcing.rs"]
mod forcing;
#[path="circulation.rs"]
mod circulation;
pub use circulation::{audit as circulation_audit,reference as cavity_reference};
#[path="uptake.rs"]
mod uptake;
pub use uptake::audit as uptake_audit;
#[path="front_profile.rs"]
mod front_profile;
pub use front_profile::profile as front_check;
#[path="laboratory.rs"]
mod laboratory;
pub use laboratory::measure as time_series_lab;
#[path="coupling_audit.rs"]
mod coupling_audit;
pub use coupling_audit::audit as coupling_audit;
#[path="manufactured.rs"]
mod manufactured;
pub use manufactured::audit as manufactured_audit;
#[path="flux_meter.rs"]
mod flux_meter;
#[path="observations.rs"]
mod observations;
pub use observations::{mesh_audit,input_audit};
#[path="mesh_resolution.rs"]
mod mesh_resolution;
pub use mesh_resolution::mesh_cells_csv;
#[path="film.rs"]
mod film;
pub use film::audit as film_audit;
#[path = "transport_mesh.rs"]
mod transport_mesh;
#[path = "subface.rs"]
mod subface;
pub use subface::subface_audit;
use transport_mesh::Sample;
pub use transport_mesh::{run_adaptive, transport_audit};
#[path = "climate_lab.rs"]
mod climate_lab;
pub use climate_lab::{Experiment, climate_audit, climate_run, experiment};
#[path = "lock_audit.rs"]
mod lock_audit;
pub use lock_audit::lock_audit;
#[path = "dual.rs"]
mod dual;
pub use dual::dual_audit;
#[path = "thermal_audit.rs"]
mod thermal_audit;
pub use thermal_audit::thermal_audit;
#[path = "retention.rs"]
mod retention;
pub use retention::{retention_audit, wet_cycle};
#[path = "solver_audit.rs"]
mod audit;
pub use audit::{kinetic_audit, solver_audit};
#[path = "exchange.rs"]
mod exchange;
#[path = "structure.rs"]
mod structure;
pub(crate) use structure::Variant;
#[path = "rpm_audit.rs"]
mod rpm_audit;
use crate::{
    linear::Matrix,
    material::{KELVIN, Properties, saturation},
    project::{Boundary, Kind, Project},
    weather::{self, Hour, Load, Weather},
};
use anyhow::{Result, bail, ensure};
use chrono::{DateTime, Duration, Utc};
pub use exchange::exchange_audit;
pub use rpm_audit::{binding_audit, rpm_audit};
use serde::{Deserialize, Serialize};

const CW: f64 = 4180.;
const CV: f64 = 1850.;
const LATENT: f64 = 2_500_800.;
const MEGA: f64 = 1e6;

#[derive(Clone, Copy)]
struct Cell {
    id: usize,
    material: usize,
    volume: f64,
    capacity: f64,
    scale: f64,
    hygroscopic_limit: f64,
}
#[derive(Clone, Copy)]
struct Link {
    axis: usize,
    a: usize,
    b: usize,
    area: f64,
    da: f64,
    db: f64,
    dz: f64,
    foil: Option<usize>,
    contact: [f64; 3],
}
impl Link {
    fn moisture_continuous(&self) -> bool {
        self.contact[1] == 0. && self.contact[2] == 0.
    }
}
#[derive(Clone, Copy)]
struct Surface {
    upper:bool,
    index:usize,
    axis: usize,
    i: usize,
    area: f64,
    dx: f64,
    dz: f64,
    bc: usize,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Field {
    pub t: f64,
    pub rh: f64,
    pub water: f64,
    #[serde(default)]
    pub bound: f64,
}
#[derive(Clone, Copy)]
struct Local {
    // Primary conserved pair. A restricted face must reconstruct a fresh
    // thermodynamic state before evaluating the constitutive laws.
    conserved:[f64;2],
    t: f64,
    pressure: f64,
    suction: f64,
    k: f64,
    vapor: f64,
    potential: f64,
    lambda: f64,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Balance {
    // kg and MJ, signed from left to right, intact KU specimen only.
    #[serde(skip)]
    pub planes: [[f64; 2]; 4],
    // Gross film integrals per side, all water flows as positive magnitudes.
    // Energy components are signed into the specimen. Only accepted steps.
    #[serde(skip)]
    pub film: [[f64; 10]; 2],
    pub mass: f64,
    pub heat_mj: f64,
    pub rain_in: f64,
    #[serde(default)]
    pub condensate_out: f64,
    pub rain_incident: f64,
    #[serde(default)]
    pub film_change: f64,
    #[serde(default)]
    pub film_energy_mj: f64,
    #[serde(default)]
    pub runoff:f64,
    #[serde(default)]
    pub vapor_in:f64,
    #[serde(default)]
    pub vapor_out:f64,
    /// Signed exchange with imposed T/RH reservoirs (liquid plus vapour).
    #[serde(default)]
    pub fixed_exchange_kg:f64,
    #[serde(default)]
    pub air_in_m3:f64,
    #[serde(default)]
    pub air_out_m3:f64,
    #[serde(default)]
    pub advected_vapor_kg:f64,
    #[serde(default)]
    pub advected_heat_j:f64,
    #[serde(default)]
    pub peak_liquid_pressure_pa:f64,
    #[serde(default)]
    pub max_pressurized_m3:f64,
    /// Integral over volume and accepted time with p_liquid > 0.
    #[serde(default)]
    pub pressurized_m3_s:f64,
    #[serde(skip)]
    trial_pressure:Option<saturated::Pressure>,
    #[serde(skip)]
    interval:saturated::Interval,
}
impl Balance {
    fn accumulate(&mut self, other: Self, dt: f64) {
        for (total, rate) in self.planes.iter_mut().zip(other.planes) {
            for j in 0..2 {
                total[j] += dt * rate[j];
            }
        }
        self.mass += other.mass * dt;
        self.heat_mj += other.heat_mj * dt;
        self.rain_in += other.rain_in * dt;
        self.condensate_out += other.condensate_out * dt;
        self.rain_incident += other.rain_incident * dt;
        self.film_change+=other.film_change*dt;
        self.film_energy_mj+=other.film_energy_mj*dt;
        self.runoff+=other.runoff*dt;
        self.vapor_in+=other.vapor_in*dt;
        self.vapor_out+=other.vapor_out*dt;
        self.fixed_exchange_kg+=other.fixed_exchange_kg*dt;
        self.air_in_m3+=other.air_in_m3*dt;
        self.air_out_m3+=other.air_out_m3*dt;
        self.advected_vapor_kg+=other.advected_vapor_kg*dt;
        self.advected_heat_j+=other.advected_heat_j*dt;
        self.peak_liquid_pressure_pa=self.peak_liquid_pressure_pa.max(other.peak_liquid_pressure_pa);
        self.max_pressurized_m3=self.max_pressurized_m3.max(other.max_pressurized_m3);
        self.pressurized_m3_s+=other.pressurized_m3_s*dt;
        if let Some(p)=other.trial_pressure {self.interval.include(p,dt);}
    }
}

/// Counts include full- and half-step trial solves. A converged nonlinear
/// solve may still be rejected by the separate time error controller.
#[derive(Clone,Copy,Debug,Default,Serialize,Deserialize)]
#[serde(default)]
pub struct IterationStats {
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub controller:Option<time_control::Statistics>,
    pub attempts: u64,
    pub nonlinear_failures: u64,
    pub iterations: u64,
    pub matrix_builds: u64,
    pub reused_steps: u64,
    pub fallback_to_newton: u64,
    pub converged_min_dt_s: Option<f64>,
    pub max_iterations: usize,
    pub worst_converged_residual: f64,
    pub nonfinite_fluxes: u64,
    pub bounds_rejections: u64,
    pub linear_failures: u64,
    pub transport_linear:crate::linear::LinearChecks,
    pub line_search_failures: u64,
    pub iteration_limit: u64,
    pub air_corrections:u64,
    pub air_krylov_cycles:u64,
    pub air_krylov_products:u64,
    pub air_max_residual_over_tolerance:f64,
    pub air_relaxed:u64,
    pub air_strict_retries:u64,
    pub air_largest_forcing:f64,
    pub air_linear_fallbacks:u64,
    pub air_search_fallbacks:u64,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub momentum_work:Option<circulation::MomentumWork>,
    pub hydraulic_trials:u64,
    pub hydraulic_updates:u64,
    pub rain_triggered_hours:u64,
    pub rain_limited_hours:u64,
    pub rain_profiled_hours:u64,
    pub rain_breakpoints:u64,
    pub sdirk_steps:u64,
    pub sdirk_additional_iterations:u64,
    pub sdirk_fallback_film:u64,
    pub sdirk_fallback_bounds:u64,
    pub sdirk_fallback_nonlinear:u64,
}

pub struct Domain {
    cell_exchange: bool,
    foils: Vec<crate::project::VariableFoil>,
    movement:Option<moving_front::Stats>,
    cavity:Option<circulation::Network>,
    gap:Option<gap_exchange::Plan>,
    coupled_air:bool,
    air_inner_max:f64,
    air_predictor:bool,
    refinement_axes:[bool;3],
    flux_meters: Vec<flux_meter::Meter>,
    energy_ledger:Option<energy_ledger::Recorder>,
    iterations: std::cell::Cell<IterationStats>,
    trace_newton: bool,
    trace_local:bool,
    hydraulic_scale:Vec<f64>,
    monitor: Option<std::cell::RefCell<transport_mesh::Monitor>>,
    study_clock:Option<std::cell::RefCell<convergence::Clock>>,
    pub leaves: Vec<crate::tree::Leaf>,
    rpm: Vec<std::cell::Cell<crate::rpm::State>>,
    history: Vec<std::cell::Cell<[f64; 2]>>,
    cells: Vec<Cell>,
    edges: Vec<Link>,
    patches: Vec<Option<Box<subface::Patch>>>,
    films: Vec<std::cell::Cell<film::Film>>,
    faces: Vec<Surface>,
    conditions: Vec<Boundary>,
    air_timing: crate::project::AirTiming,
    materials: Vec<Properties>,
    matrix: Matrix,
    previous_tangent:Option<std::cell::RefCell<Option<(f64,usize,crate::linear::Factor)>>>,

    delayed: Vec<std::cell::Cell<f64>>,
    trial_dt: std::cell::Cell<f64>,
    kinetics: Vec<std::cell::Cell<retention::Memory>>,
    gravity: bool,
    darcy_vertical:bool,
    mixed_pressure:bool,
    physics: crate::project::Physics,
    air: Option<climate_lab::Air>,
    freezing: bool,
    fine_wet_jacobian: bool,
    track_planes: bool,
    pub(crate) metered: bool,
    pub(crate) variant: Variant,
    exact_diffusion: Option<f64>,
    pub outdoor_area: f64,
}

impl Domain {
    pub fn new(project: &Project, reference: bool) -> Result<Self> {
        project.validate()?;
        if project
            .materials
            .iter()
            .any(|m| m.rpm.as_ref().is_some_and(|r| r.binding.is_some()))
        {
            ensure!(
                project.physics.kelvin
                    && project.physics.thermal
                    && project.physics.faces
                    && !reference,
                "Bindungswärme benötigt Kelvin-Beziehung, gekoppelte Flächen und thermischen Transport."
            );
        }

        let materials = project
            .materials
            .iter()
            .map(|m| {
                let mut prop=Properties::new(m.clone(),reference)?;
                // Suppress equivalent radiative conductivity in the working
                // copy. Gap pairs retain both original surface emissivities.
                if project.gap_radiation && let Some(g)=&mut prop.spec.air_gap{
                    g.emissivities=[0.,0.];
                }
                // The reduced legacy surface law inverts the old table.
                if !project.physics.faces {prop.tabulated_potential();}
                Ok(prop)
            })
            .collect::<Result<Vec<_>>>()?;
        let mesh = crate::tree::Mesh::build(project)?;
        let mut d=Self::assemble(project,materials,mesh,None,reference)?;
        if project.storage_trace {
            ensure!(!reference && d.cells.iter().all(|c|{
                let m=&d.materials[c.material];
                !m.multiple() && !m.spec.has_pools() && m.spec.slow_fraction==0.
                    && m.spec.air_gap.is_none() && m.rpm.is_none() && m.spec.adsorption.is_empty()
            }),"Die gemeinsame Auswertung am Netzsprung braucht eindeutige Speicherbeziehungen ohne Gedächtnis, Luftspalte oder kinetische Speicher.");
        }
        if let Some(band)=project.moving_front {
            ensure!(!reference,"Die Referenzverfahren benötigen ein festes Netz.");
            d.movement=Some(moving_front::Stats::start(&d,project,band)?);
        }
        Ok(d)
    }
    fn assemble(project:&Project,materials:Vec<Properties>,mesh:crate::tree::Mesh,old:Option<&Self>,reference:bool)->Result<Self>{
        let mut cells = Vec::with_capacity(mesh.leaves.len());
        for v in &mesh.leaves {
            let material = project.cells[v.root].unwrap();
            let m = &materials[material].spec;
            cells.push(Cell {
                id: v.root,
                material,
                volume: v.volume(),
                scale: (0..3).map(|a| v.width(a) / 0.001).fold(1., f64::min),
                capacity: m.density * m.heat_capacity,
                hygroscopic_limit: materials[material].storage(-KELVIN * 0.97_f64.ln()),
            });
        }
        let mut edges = Vec::new();
        let mut faces = Vec::new();
        let mut outdoor_area = 0.;
        let mut conditions = old.map_or_else(||project.boundaries.to_vec(),|o|o.conditions.clone());
        // Retain original weather, timing and rain indices across remeshing.
        let bindings=old.map(|d|d.face_bindings());
        let mut cols = (0..cells.len() * 2)
            .map(|i| vec![i / 2 * 2, i / 2 * 2 + 1])
            .collect::<Vec<_>>();
        let mut coverage = vec![[0_f64; 6]; cells.len()];
        for (i, cell) in cells.iter().enumerate() {
            let leaf = mesh.leaves[i];
            for f in 0..if project.is_3d { 6 } else { 4 } {
                let axis = f / 2;
                let da = leaf.width(axis) / 2.;
                let area = cell.volume / (2. * da);
                if let Some(j) = mesh.neighbors[i][f] {
                    let other = mesh.leaves[j];
                    if leaf.level > other.level || (leaf.level == other.level && f % 2 == 1) {
                        coverage[i][f] += area;
                        coverage[j][f ^ 1] += area;
                        let db = other.width(axis) / 2.;
                        let foil = project.variable_foils.iter().position(|v|
                            v.pair == [cell.material, cells[j].material] ||
                            v.pair == [cells[j].material, cell.material]);
                        edges.push(Link {
                            foil,
                            axis,
                            contact: if foil.is_some() {
                                [0., 0., 1e30]
                            } else if cell.material == cells[j].material {
                                [0.; 3]
                            } else {
                                project
                                    .contacts
                                    .iter()
                                    .find(|c| {
                                        c.pair == [cell.material, cells[j].material]
                                            || c.pair == [cells[j].material, cell.material]
                                    })
                                    .map_or([0.; 3], |c| [c.thermal, c.vapor, c.liquid])
                            },
                            a: i,
                            b: j,
                            area,
                            da,
                            db,
                            dz: if axis == 1 {
                                if f % 2 == 1 { da + db } else { -da - db }
                            } else {
                                0.
                            },
                        });
                        for (a, b) in [(i, j), (j, i)] {
                            for row in &mut cols[2 * a..2 * a + 2] {
                                row.extend([2 * b, 2 * b + 1]);
                            }
                        }
                    }
                    continue;
                }
                coverage[i][f] += area;
                ensure!(
                    if f % 2 == 0 {
                        leaf.lo[axis]
                            == project.axes[axis]
                                [crate::project::coordinates(project.shape(), cell.id)[axis]]
                    } else {
                        leaf.hi[axis]
                            == project.axes[axis]
                                [crate::project::coordinates(project.shape(), cell.id)[axis] + 1]
                    },
                    "Offene innere Zellfläche"
                );
                let neighbor = project.adjacent(cell.id, f);
                let boundary = if let Some(original)=&bindings {
                    original.get(&(cell.id*6+f)).copied()
                } else if let Some(b) = project.overrides.get(&(cell.id * 6 + f)) {
                    conditions.push(b.clone());
                    Some(conditions.len() - 1)
                } else if neighbor.is_none() {
                    Some(f)
                } else {
                    None
                };
                if let Some(bc) = boundary.filter(|&b| conditions[b].kind != Kind::Sealed) {
                    let bc=if let Some(panel)=conditions[bc].rain_panel.filter(|p|p.per_face && old.is_none()) {
                        let mut local=conditions[bc].clone();
                        local.rain_panel=Some(panel.at_face(&project.axes,leaf,axis,project.is_3d)?);
                        if bc>=6 {conditions[bc]=local;bc}else{conditions.push(local);conditions.len()-1}
                    }else{bc};
                    if conditions[bc].kind == Kind::Outdoor {
                        outdoor_area += area;
                    }
                    faces.push(Surface {
                        upper:f%2==1,
                        index:faces.len(),
                        axis,
                        i,
                        area,
                        dx: da,
                        dz: if axis == 1 {
                            if f % 2 == 0 { -da } else { da }
                        } else {
                            0.
                        },
                        bc,
                    });
                }
            }
        }
        for (i, v) in mesh.leaves.iter().enumerate() {
            for f in 0..if project.is_3d { 6 } else { 4 } {
                let area = v.volume() / v.width(f / 2);
                ensure!(
                    (coverage[i][f] - area).abs() < area * 1e-8,
                    "Ungedeckte Teilfläche an Zelle {i}"
                );
            }
        }
        let patches=subface::build(&mesh,&edges,&cells,&mut cols,if project.is_3d {3} else {2},project.storage_trace)?;
        let history = if materials.iter().any(|m| !m.spec.adsorption.is_empty()) {
            vec![std::cell::Cell::new([0.; 2]); cells.len()]
        } else {
            vec![]
        };
        let branch = cells.iter().any(|c| {
            materials[c.material].rpm.is_some() || materials[c.material].multiple()
        });
        if branch || materials.iter().any(|m| m.spec.liquid_axes != [1.;3] ||
            m.spec.thermal_axes != [1.;3] || m.spec.vapor_axes != [1.;3]) {
            ensure!(
                project.physics.faces,
                "Richtungs- und prozessabhängige Kennwerte erfordern die gekoppelte Flächenbilanz."
            );
        }
        ensure!(project.circulation || !project.coupled_air,"Die gekoppelte Luftiteration benötigt eine aktive Luftströmung.");
        ensure!(project.circulation || !project.momentum, "Die Impulsbilanz benötigt eine aktive Luftströmung.");
        if cells.iter().any(|c|materials[c.material].spec.air_gap.is_some()) {
            ensure!(project.physics.faces && project.physics.kelvin && project.physics.thermal && !project.pore_ice,
                "Ruhende Luft benötigt die gekoppelte Flächenbilanz und temperaturabhängige Transportfunktionen ohne Poreneis.");
            for cell in &cells {
                if let Some(gap)=materials[cell.material].spec.air_gap {
                    ensure!(project.is_3d || gap.normal!=2,"Die Normale eines 2D-Luftspalts muss in der Schnittebene liegen.");
                }
            }
            ensure!(!faces.iter().any(|f| materials[cells[f.i].material].spec.air_gap.is_some()
                   && (conditions[f.bc].film_capacity>0. || conditions[f.bc].kind==Kind::Outdoor)),
                  "Der geschlossene Luftspalt darf nicht direkt beregnet oder mit einem Außenfilm belegt werden.");
        }
        if project.sdirk2 {
            ensure!(project.physics.faces && !reference && project.time_control.is_none() &&
                    !project.pore_ice && !project.circulation && !branch && history.is_empty() &&
                    cells.iter().all(|c|{
                        let m=&materials[c.material];
                        !m.spec.has_pools() && m.spec.air_gap.is_none()
                    }),"SDIRK2 erfordert eindeutige Speicherkennlinien ohne Hysterese, verzögerte Bindung, Luftspalt, Poreneis oder Zeitfehlersteuerung.");
        }
        if project.mixed_pressure {
            ensure!(project.physics.faces && !project.pore_ice && !reference &&
                cells.iter().all(|c|{
                    let m=&materials[c.material];
                    m.exact_primitive() && !m.spec.has_pools() && m.suction(m.wet)==0. &&
                        m.liquid(m.wet)>0.
                }), "Flüssigwasserdruck setzt gekoppelte Flächen und eindeutige Retentionskurven bis 0 Pa ohne Hysterese, Poreneis, Luftspalt oder Zusatzspeicher voraus.");
        }
        if project.pore_ice {
            ensure!(project.physics.faces && project.physics.kelvin && project.physics.thermal,
                "Poreneis benötigt gekoppelte Flächen und temperaturabhängige Transportfunktionen.");
            ensure!(!branch && history.is_empty() && !materials.iter().any(|m| m.spec.has_pools()),
                "Das Poreneismodell ist für einfache Retentionskurven ohne Hysterese oder Zusatzspeicher definiert.");
        }
        let gap=gap_exchange::plan(project,&mesh.leaves,&cells,&edges,&patches,&mut cols)?;
        let mut matrix=Matrix::new(cols);
        if project.ilu_compensation!=0. {
            matrix=matrix.weighted(cells.iter().map(|c|c.volume).collect(),project.ilu_compensation)
                .ok_or_else(||anyhow::anyhow!("Ungültige Zellvolumina oder ILU-Kompensation."))?;
        }
        Ok(Self {
            cell_exchange: project.cell_exchange,
            foils: project.variable_foils.clone(),
            movement:None,
            hydraulic_scale:if project.hydraulic_newton {
                ensure!(project.physics.faces && !project.pore_ice,
                    "Hydraulische Schrittsteuerung benötigt gekoppelte Flächen ohne Poreneis.");
                ensure!(cells.iter().any(|c|materials[c.material].exact_primitive()),
                    "Für die hydraulische Schrittsteuerung fehlt ein Material mit eindeutiger Retentionskurve.");
                cells.iter().zip(&mesh.leaves).map(|(c,v)|{
                    let m=&materials[c.material].spec;
                    (0..if project.is_3d {3} else {2}).map(|k|m.liquid_axes[k]/v.width(k).powi(2)).sum()
                }).collect()
            }else{vec![]},
            gap,
            coupled_air:project.coupled_air,
            air_inner_max:project.air_inner_max,
            air_predictor:project.air_predictor,
            cavity:if project.circulation {
                Some(circulation::Network::build(project,&mesh.leaves,&cells,&materials,&edges)?)
            }else{None},
            energy_ledger:if project.component_balance{
                ensure!(project.physics.faces,"Die detaillierte Wärmebilanz erfordert gekoppelte Flächen.");
                Some(energy_ledger::Recorder::default())
            }else{None},
            refinement_axes:project.refinement_axes,
            flux_meters: flux_meter::Meter::build(project,&mesh.leaves,&edges,&faces)?,
            previous_tangent: project.reuse_tangent.then(||std::cell::RefCell::new(None)),
            kinetics: if branch {
                vec![std::cell::Cell::new(retention::Memory::default()); cells.len()]
            } else {
                vec![]
            },
            leaves: mesh.leaves,
            history,
            rpm: if cells.iter().any(|c| materials[c.material].rpm.is_some()) {
                vec![std::cell::Cell::new(crate::rpm::State::default()); cells.len()]
            } else {
                vec![]
            },
            delayed: if cells.iter().any(|c| {
                materials[c.material].spec.slow_fraction > 0.
                    || materials[c.material].spec.has_pools()
            }) {
                vec![std::cell::Cell::new(0.); cells.len()]
            } else {
                vec![]
            },
            iterations: std::cell::Cell::new(IterationStats::default()),
            trace_newton:std::env::var_os("HYGRO3D_TRACE_NEWTON").is_some(),
            trace_local:std::env::var("HYGRO3D_TRACE_NEWTON").as_deref()==Ok("local"),
            monitor: None,
            study_clock:None,
            trial_dt: std::cell::Cell::new(0.),
            cells,
            edges,
            patches,
            films:if conditions.iter().any(|b|b.film_capacity>0.) {
                ensure!(project.physics.faces,"Oberflächenspeicher benötigt die gekoppelte Flächenbilanz.");
                vec![std::cell::Cell::new(film::Film::default());faces.len()]
            }else{vec![]},
            faces,
            conditions,
            air_timing:project.climate.air_timing,
            materials,
            matrix,

            gravity: project.gravity,
            darcy_vertical:project.darcy_vertical,
            mixed_pressure:project.mixed_pressure,
            physics: project.physics,
            outdoor_area,
            air: None,
            freezing: project.pore_ice,
            fine_wet_jacobian: false,
            track_planes: false,
            metered: false,
            variant: Variant::Base,
            exact_diffusion: None,
        })
    }
    pub(crate) fn track_chamber_planes(&mut self, n: usize) -> Result<()> {
        ensure!(
            self.cells.len() == 3 * n
                && self
                    .cells
                    .iter()
                    .enumerate()
                    .all(|(i, c)| c.material == i / n)
                && self.edges.len() == 3 * n - 1
                && self
                    .edges
                    .iter()
                    .all(|e| e.axis == 0 && e.b == e.a + 1 && (e.area - 1.).abs() < 1e-10)
                && self.faces.len() == 2
                && self
                    .faces
                    .iter()
                    .all(|s| (s.bc == 0 && s.i == 0) || (s.bc == 1 && s.i == 3 * n - 1)),
            "Vier Bilanzflächen erfordern drei intakte Schichten von je 1 m²"
        );
        self.track_planes = true;
        Ok(())
    }
    /// For very steep near-saturation retention tables. Changes only the
    /// finite-difference probe, never the storage, accepted residual or flux.
    pub(crate) fn solve_statistics(&self)->IterationStats{
        let mut stats=self.iterations.get();
        stats.momentum_work=self.cavity.as_ref().and_then(|c|c.momentum_stats(false));
        stats
    }
    fn reset_statistics(&self)->IterationStats{
        let mut stats=self.iterations.take();
        stats.momentum_work=self.cavity.as_ref().and_then(|c|c.momentum_stats(true));
        stats
    }
    pub fn resolve_saturation(&mut self, enable: bool) {
        self.fine_wet_jacobian = enable;
    }
    pub fn set_exact_diffusion(&mut self, coefficient: f64) {
        self.exact_diffusion = Some(coefficient);
    }
    pub fn initial(&self, t: f64, rh: f64) -> Vec<f64> {
        self.cells
            .iter()
            .enumerate()
            .flat_map(|(i, cell)| {
                if !self.history.is_empty() {
                    self.history[i].set([
                        self.materials[cell.material].storage(-self.kelvin(t) * (rh / 100.).ln()),
                        0.,
                    ]);
                }
                let w = self.initial_water(i, t, rh / 100.);
                if !self.delayed.is_empty() {
                    self.delayed[i].set(self.equilibrium_bound(i, w));
                }
                if let Some(h) = self.kinetics.get(i) {
                    h.set(retention::Memory::initial(w));
                }
                [w, self.state_energy(i, t, w)]
            })
            .collect()
    }
    pub fn from_layers(&self, p: &Project) -> Result<Vec<f64>> {
        let mut state = self.initial(p.initial_t, p.initial_rh);
        if p.layers.iter().any(|l| l.start.is_some()) {
            let nx = p.shape()[0];
            let mut columns = Vec::new();
            for l in &p.layers {
                ensure!(
                    l.cells > 0
                        && l.cells <= nx - columns.len()
                        && l.material < p.materials.len()
                        && (p.axes[0][columns.len() + l.cells]
                            - p.axes[0][columns.len()]
                            - 0.001 * l.mm)
                            .abs()
                            < 1e-10,
                    "Schichten und Netz passen nicht zusammen. Schichtnetz neu erzeugen."
                );
                if let Some(s) = &l.start {
                    ensure!(
                        (-65. ..=85.).contains(&s.t)
                            && s.kg_m2
                                .map_or((0.01..=100.).contains(&s.rh), |m| m.is_finite()
                                    && m >= 0.),
                        "Anfangszustand der Schicht {} ungültig",
                        l.name
                    );
                }
                columns.extend(std::iter::repeat_n(l, l.cells));
            }
            ensure!(columns.len() == nx, "Schichtnetz neu erzeugen.");
            for (i, c) in self.cells.iter().enumerate() {
                let layer = columns[c.id % nx];
                let Some(s) = &layer.start else {
                    continue;
                };
                // Material replacements and openings in the layer retain global defaults.
                if layer.material != c.material {
                    continue;
                }
                let m = &self.materials[c.material];
                let w = if let Some(mass) = s.kg_m2 {
                    let v = mass / (0.001 * layer.mm);
                    ensure!(
                        (m.dry..=m.wet).contains(&v),
                        "{}: {:.4} kg/m³ liegt außerhalb der Kennlinie.",
                        layer.name,
                        v
                    );
                    if let Some(r) = &m.rpm {
                        self.rpm[i].set(r.reset_mass(v));
                    }
                    v
                } else {
                    self.initial_water(i, s.t, s.rh / 100.)
                };
                state[2 * i] = w;
                state[2 * i + 1] = self.state_energy(i, s.t, w);
            }
            self.reset_history(&state);
        }
        self.spatial_start(&p.regions,&mut state)?;
        ensure!(
            self.isostere_valid(&state),
            "Temperatur außerhalb der Isostere (−65 bis 40 °C)"
        );
        Ok(state)
    }
    pub fn initial_water(&self, i: usize, t: f64, rh: f64) -> f64 {
        let m = &self.materials[self.cells[i].material];
        if m.spec.air_gap.is_some(){return rh*crate::material::vapor_capacity(t);}
        let s = -self.kelvin(t) * rh.ln();
        if let Some(c) = &m.rpm {
            let mem = c.start_at(s, t);
            self.rpm[i].set(mem);
            mem.w
        } else {
            m.storage(s)
        }
    }
    pub fn water_inventory(&self, state: &[f64], area: f64) -> serde_json::Value {
        let mut result = Vec::new();
        for (mat, m) in self.materials.iter().enumerate() {
            let mut water = 0.;
            let mut volume = 0.;
            let mut turns = 0;
            let mut max_turns = 0;
            for (i, c) in self.cells.iter().enumerate() {
                if c.material != mat {
                    continue;
                }
                volume += c.volume;
                water += self.water(i,state[2 * i]) * c.volume;
                if let Some(v) = self.rpm.get(i) {
                    turns += v.get().turns;
                    max_turns = max_turns.max(v.get().turns);
                }
            }
            if volume > 0. {
                result.push(serde_json::json!({"layer":mat,"name":m.spec.name,"kg_m2":water/area,"kg_m3":water/volume,"turns":turns,"max_turns":max_turns}));
            }
        }
        serde_json::Value::Array(result)
    }
    pub fn state_energy(&self, i: usize, t: f64, w: f64) -> f64 {
        if self.materials[self.cells[i].material].spec.air_gap.is_some() {
            return gas::energy(self.cells[i].capacity,w,t);
        }
        let e = ((self.cells[i].capacity + CW * w) * t - self.heat_of_binding(i, w)) / MEGA;
        if self.freezing {
            e + self.fusion_energy(i, t, w)
        } else {
            e
        }
    }
    fn heat_of_binding(&self, i: usize, w: f64) -> f64 {
        self.materials[self.cells[i].material]
            .rpm
            .as_ref()
            .map_or(0., |c| c.heat(w))
    }
    fn temperature(&self, i: usize, y: &[f64]) -> f64 {
        if self.materials[self.cells[i].material].spec.air_gap.is_some() {
            return gas::temperature(self.cells[i].capacity,y[0],y[1]);
        }
        let w = self.water(i,y[0]);
        let sensible =
            (y[1] * MEGA + self.heat_of_binding(i, w)) / self.state_capacity(i, w.max(0.));
        if self.freezing && sensible < 0. && y[0] > 0. {
            self.invert_fusion(i, y, sensible)
        } else {
            sensible
        }
    }
    fn isostere_valid(&self, state: &[f64]) -> bool {
        self.cells.iter().enumerate().all(|(i, c)| {
            self.materials[c.material]
                .rpm
                .as_ref()
                .is_none_or(|r| r.binding.is_none())
                || (-65. ..=40.).contains(&self.temperature(i, &state[2 * i..]))
        })
    }
    fn physical_suction(&self, i: usize, t: f64, w: f64) -> f64 {
        let m = &self.materials[self.cells[i].material];
        if m.spec.air_gap.is_some() {
            return -self.kelvin(t)*(w/crate::material::vapor_capacity(t)).clamp(1e-30,1.).ln();
        }
        let s = self.suction_at(i, m, w);
        m.rpm.as_ref().map_or(s, |r| r.physical(s, t, w))
    }
    pub fn state_capacity(&self, i: usize, w: f64) -> f64 {
        self.cells[i].capacity + CW * w
    }
    pub fn reset_history(&self, state: &[f64]) {
        for (i, h) in self.rpm.iter().enumerate() {
            if let Some(curve) = &self.materials[self.cells[i].material].rpm {
                if h.get().w != state[2 * i] {
                    h.set(curve.reset_mass(state[2 * i]));
                }
            }
        }
        for (i, h) in self.kinetics.iter().enumerate() {
            h.set(retention::Memory::initial(state[2 * i]));
        }
        for (i, q) in self.delayed.iter().enumerate() {
            q.set(self.equilibrium_bound(i, state[2 * i]));
        }
        for (h, v) in self.history.iter().zip(state.chunks_exact(2)) {
            h.set([v[0], 0.]);
        }
    }
    // Independent initial data w and RH may refer to a scanning state.
    // Infer only the locked fraction, without changing total mass or energy.
    pub fn condition_locks(&self, state: &[f64], rh: f64) -> Result<()> {
        for (i, c) in self.cells.iter().enumerate() {
            let m = &self.materials[c.material];
            if let Some(l) = &m.spec.pore_lock {
                let w = state[2 * i];
                let t = state[2 * i + 1] * MEGA / self.state_capacity(i, w);
                let u = m.storage(-self.kelvin(t) * rh.ln());
                let b = w - u + l.filled(u);
                let (v, q) = l.partition(w, b, 0.);
                ensure!(
                    b >= 0. && b <= w && (v - u).abs() < 1e-8 && (q - b).abs() < 1e-8,
                    "Anfangsmasse und relative Feuchte liegen außerhalb der Speicherhülle."
                );
                self.delayed[i].set(b);
                self.kinetics[i].set(retention::Memory::initial(u));
            }
        }
        Ok(())
    }
    // Transfer only histories that exist on both sides. A stand-alone
    // mineral-wool sample has no kinetic variables or delayed pools.
    pub fn copy_layer_history(
        &self,
        start: usize,
        src: &Self,
        from: usize,
        count: usize,
    ) -> Result<()> {
        ensure!(
            start + count <= self.cells.len() && from + count <= src.cells.len(),
            "Ungültige Schichtgrenzen"
        );
        for j in 0..count {
            let (a, b) = (start + j, from + j);
            let m = &self.materials[self.cells[a].material].spec;
            ensure!(
                m.name == src.materials[src.cells[b].material].spec.name,
                "Materialtausch bei Entnahme"
            );
            ensure!(
                m.rpm == src.materials[src.cells[b].material].spec.rpm,
                "Abweichende Speicherhülle beim Schichttransfer"
            );
            if let (Some(x), Some(y)) = (self.rpm.get(a), src.rpm.get(b)) {
                x.set(y.get());
            }
            if let (Some(x), Some(y)) = (self.history.get(a), src.history.get(b)) {
                x.set(y.get());
            }
            if let (Some(x), Some(y)) = (self.delayed.get(a), src.delayed.get(b)) {
                x.set(y.get());
            }
            if let (Some(x), Some(y)) = (self.kinetics.get(a), src.kinetics.get(b)) {
                x.set(y.get());
            }
        }
        Ok(())
    }
    pub fn transfer_history(&self, other: &Self) {
        for (dst, src) in self.rpm.iter().zip(&other.rpm) {
            dst.set(src.get());
        }
        for (a, b) in self.kinetics.iter().zip(&other.kinetics) {
            a.set(b.get());
        }
        for (q, v) in self.delayed.iter().zip(&other.delayed) {
            q.set(v.get());
        }
        for (h, v) in self.history.iter().zip(&other.history) {
            h.set(v.get());
        }
    }
    // Eliminate the slow compartment locally by backward Euler. Total water
    // remains the unknown. q* = f min(u,w97), w = u - q* + q, tau q_dot = q* - q.
    // Trial calls are read-only, only an accepted step commits the new q.
    fn partition(&self, i: usize, total: f64, dt: f64) -> (f64, f64) {
        if self.delayed.is_empty() {
            return (total, 0.);
        }
        let c = &self.cells[i];
        let m = &self.materials[c.material].spec;
        if let Some(l) = &m.pore_lock {
            return l.partition(total, self.delayed[i].get(), dt);
        }
        if let Some(d) = m.dual {
            return self.pore_partition(i, d, total, dt);
        }
        let f = m.slow_fraction;
        if f == 0. {
            return (total, 0.);
        }
        let old = self.delayed[i].get();
        let r = 1. / (1. + dt / (3600. * m.relaxation_h));
        let limit = c.hygroscopic_limit;
        let u = ((total - r * old) / (1. - r * f)).min(limit);
        let qstar = f * u;
        let q = r * old + (1. - r) * qstar;
        (total + qstar - q, q)
    }
    fn suction_at(&self, i: usize, m: &Properties, w: f64) -> f64 {
        let equilibrium = if let Some(curve) = &m.rpm {
            curve.suction(w, self.rpm[i].get())
        } else if m.spec.adsorption.is_empty() {
            m.suction(w)
        } else {
            m.scanning_pressure(w, self.history[i].get())
        };
        if let Some(h) = self.kinetics.get(i) {
            let old = h.get();
            let dt = self.trial_dt.get();
            let change = if dt > 0. {
                m.rate_pressure(w, old.w, dt)
            } else {
                old.pressure
            };
            // Extrapolating hygroscopic adsorption to saturation can make
            // suction negative. Preserve the measured linear law up to 90 %
            // of equilibrium suction, then approach zero with continuous slope.
            let p = equilibrium + change;
            let limit = 0.1 * equilibrium;
            if p < limit && limit > 0. {
                limit * limit / (2. * limit - p)
            } else {
                p.max(0.)
            }
        } else {
            equilibrium
        }
    }
    fn locals(&self, state: &[f64]) -> Vec<Local> {
        self.cells.iter().zip(state.chunks_exact(2)).enumerate()
            .map(|(i,(_,y))|self.local_state(i,y)).collect()
    }
    #[inline]
    fn local_state(&self,i:usize,y:&[f64])->Local {
        let cell=&self.cells[i];
        let m = &self.materials[cell.material];
        let t = self.temperature(i, y);
        let w = self
            .partition(i, y[0], self.trial_dt.get())
            .0
            .clamp(m.dry, m.wet);
        let w = if self.freezing {
            self.unfrozen(i, t, w)
        } else {
            w
        };
        let suction = self.signed_suction(i,y[0], t, w);
        let vapor_suction=if suction<0.{0.}else{suction};
        let pressure = (-vapor_suction / self.kelvin(t)).exp() * saturation(t);
        // Keep the published transport functions at the same capillary
        // pressure. Do not silently reinterpret delta(w) on another branch.
        let w_transport = if m.rpm.is_some() {
            m.storage(suction)
        } else {
            w
        };
        let (kv, kl) = self.transport(t);
        Local {
            conserved:[y[0],y[1]],
            t,
            pressure,
            suction,
            k: kl
                * if let Some(h) = self.kinetics.get(i) {
                    let z = h.get();
                    m.branch_k(w_transport, z.feed, z.drying)
                } else {
                    m.liquid(w)
                },
            vapor: kv
                * m.vapor(if m.spec.rpm.as_ref().is_some_and(|s| s.vapor_by_water) {
                    w
                } else {
                    w_transport
                }),
            potential: self
                .exact_diffusion
                .map_or_else(|| m.potential(suction), |d| d * (m.wet - w)),
            lambda: m
                .spec
                .lambda_at(t, y[0].clamp(m.dry, m.wet), pressure / saturation(t)),
        }
    }
    pub fn fields(&self, state: &[f64]) -> Vec<(usize, Field)> {
        self.cells
            .iter()
            .zip(state.chunks_exact(2))
            .enumerate()
            .map(|(i, (cell, y))| {
                let m = &self.materials[cell.material];
                let w = self.partition(i, y[0], 0.).0.clamp(m.dry, m.wet);
                let t = self.temperature(i, y);
                let p = self.physical_suction(
                    i,
                    t,
                    if self.freezing {
                        self.unfrozen(i, t, w)
                    } else {
                        w
                    },
                );
                (
                    cell.id,
                    Field {
                        t: self.temperature(i, y),
                        rh: 100. * (-p / self.kelvin(self.temperature(i, y))).exp(),
                        water: self.water(i,y[0]),
                        bound: if m.spec.has_pools() {
                            self.delayed[i].get()
                        } else {
                            0.
                        },
                    },
                )
            })
            .collect()
    }
    // Observation planes of the 1-D laboratory assemblies, numbered from the left.
    pub fn perfect_contact_sensor(&self, state: &[f64], j: usize) -> (f64, f64) {
        let f = self.locals(state);
        let e = self.edges.iter().find(|e| e.b == j).unwrap();
        let node = self.junction(e, f[e.a], f[e.b]);
        (node.t, 100. * node.rh)
    }
    fn vapor_resistance(&self, e: &Link, a: Local, b: Local) -> f64 {
        let Some(index) = e.foil else { return e.contact[1] };
        let foil = &self.foils[index];
        let ra = a.pressure / crate::material::saturation(a.t);
        let rb = b.pressure / crate::material::saturation(b.t);
        if self.cells[e.a].material == foil.pair[0] {
            foil.resistance(ra, rb)
        } else {
            foil.resistance(rb, ra)
        }
    }
    pub fn foil_pressures(&self, state: &[f64], j: usize) -> [f64; 2] {
        let f = self.locals(state);
        let e = self.edges.iter().find(|e| e.b == j).unwrap();
        let (a, b) = (f[e.a], f[e.b]);
        let (za, zb) = (e.da / a.vapor.max(1e-60), e.db / b.vapor.max(1e-60));
        let g = (a.pressure - b.pressure) / (za + zb + self.vapor_resistance(e, a, b));
        [a.pressure - g * za, b.pressure + g * zb]
    }
    pub fn totals(&self, state: &[f64]) -> [f64; 2] {
        self.cells
            .iter()
            .zip(state.chunks_exact(2))
            .enumerate()
            .fold([0., 0.], |a, (i,(c, y))| {
                [a[0] + c.volume * self.water(i,y[0]), a[1] + c.volume * y[1]]
            })
    }
    pub fn bounds(&self, state: &[f64]) -> f64 {
        self.cells
            .iter()
            .zip(state.chunks_exact(2))
            .enumerate()
            .fold(0., |old, (i, (cell, y))| {
                let m = &self.materials[cell.material];
                let w = self.water(i,y[0]);
                let u = self.partition(i, w, self.trial_dt.get()).0;
                old.max(w - m.wet)
                    .max(m.dry - w)
                    .max(u - m.wet)
                    .max(m.dry - u)
            })
    }
    pub fn loads(&self, h: Option<Hour>, lat: f64, lon: f64) -> Vec<Load> {
        self.conditions
            .iter()
            .map(|b| weather::load(b, h, lat, lon))
            .collect()
    }

    #[inline]
    fn flux(&self, e: &Link, a: Local, b: Local) -> [f64; 2] {
        let mut v = self.transport_flux(e, a, b);
        if let Some(air) = self.air {
            let donor = if air.forward() { a } else { b };
            let [g, h] = air.flux(donor.t, donor.pressure);
            v[0] += e.area * g;
            v[1] += e.area * h;
        }
        v
    }
    fn transport_flux(&self, e: &Link, mut a: Local, mut b: Local) -> [f64; 2] {
        let cond =
            |p: f64, q: f64, r: f64| e.area / (e.da / p.max(1e-60) + e.db / q.max(1e-60) + r);
        let same = self.cells[e.a].material == self.cells[e.b].material;
        // A purely thermal gap cannot suppress liquid/vapour conversion.
        // Explicit phase barriers retain their own transport resistances.
        let gas_a=self.materials[self.cells[e.a].material].spec.air_gap.is_some();
        let gas_b=self.materials[self.cells[e.b].material].spec.air_gap.is_some();
        if self.physics.faces && !same && e.moisture_continuous() && !(gas_a && gas_b) {
            let node = self.junction(e, a, b);
            return [e.area * node.mass, e.area * node.heat / MEGA];
        }
        for (i,f) in [(e.a,&mut a),(e.b,&mut b)]{
            let m=&self.materials[self.cells[i].material].spec;
            f.lambda=m.normal_lambda(f.t,f.lambda,e.axis);
            f.vapor*=m.vapor_axes[e.axis];
        }
        let ds = b.suction - a.suction;
        let gravity = if self.gravity { 9810. * e.dz } else { 0. };
        let m = &self.materials[self.cells[e.a].material];
        let axis_a = m.spec.liquid_axes[e.axis];
        let axis_b = self.materials[self.cells[e.b].material].spec.liquid_axes[e.axis];
        let liquid =
            if gas_a || gas_b {0.} else if same && !m.multiple() && (m.spec.adsorption.is_empty() || !self.physics.faces) {
                let dp = b.potential - a.potential;
                let rate = if self.exact_diffusion.is_some() {
                    dp
                } else if m.exact_primitive() {
                    let rate=if gravity==0. {
                        m.potential_jump(a.suction,b.suction,a.potential,b.potential)
                    }else if self.darcy_vertical {
                        m.vertical_transfer(a.suction,b.suction,gravity).0
                    }else{
                        m.hydraulic_mean(a.suction,b.suction)*(ds-gravity)
                    };
                    self.transport(0.5*(a.t+b.t)).1*rate
                } else if gravity!=0. {
                    let k=m.hydraulic_mean(a.suction,b.suction);
                    self.transport(0.5*(a.t+b.t)).1*k*(ds-gravity)
                } else if ds.abs() > 1e-10 * a.suction.abs().max(1.) {
                    self.transport(0.5 * (a.t + b.t)).1 * dp / ds * (ds - gravity)
                } else {
                    0.5 * (a.k + b.k) * (ds - gravity)
                };
                axis_a * e.area * rate / (e.da + e.db)
            } else {
                cond(a.k * axis_a, b.k * axis_b, e.contact[2]) * (ds - gravity)
            };
        if self.variant != Variant::Base && same && e.moisture_continuous() {
            return self.modified_bulk(
                e,
                &m.spec.name,
                a,
                b,
                cond(a.vapor, b.vapor, 0.),
                liquid,
                cond(a.lambda, b.lambda, e.contact[0]) * (a.t - b.t),
            );
        }
        let vapor = cond(a.vapor, b.vapor, self.vapor_resistance(e, a, b)) * (a.pressure - b.pressure);
        let heat = cond(a.lambda, b.lambda, e.contact[0]) * (a.t - b.t)
            + liquid * CW * upwind(liquid, a.t, b.t)
            + vapor * (LATENT + CV * upwind(vapor, a.t, b.t));

        [liquid + vapor, heat / MEGA]
    }
    #[inline]
    fn boundary_flux(&self, s: &Surface, f: Local, loads: &[Load]) -> [f64; 3] {
        let mut v = self.external_transfer(s, f, loads);
        if let Some(air) = self.air {
            let bc = loads[s.bc];
            let left = s.bc == 0;
            let [g, h] = if left == air.forward() {
                air.flux(bc.t, bc.rh * saturation(bc.t))
            } else {
                air.flux(f.t, f.pressure)
            };
            let area = if left { s.area } else { -s.area };
            v[0] += area * g;
            v[1] += area * h;
        }
        v
    }
    fn external_transfer(&self, s: &Surface, f: Local, loads: &[Load]) -> [f64; 3] {
        let l = loads[s.bc];
        let b = &self.conditions[s.bc];

        let m = &self.materials[self.cells[s.i].material];
        if self.physics.faces || b.emissivity > 0. || b.wind_h > 0. || b.film_capacity > 0. {
            let node = self.outer(s, f, l);
            return [
                s.area * node.mass,
                s.area * node.heat / MEGA,
                s.area * node.rain,
            ];
        }
        let air = l.rh * saturation(l.t);
        let (h, vapor, liquid, absorbed, radiation) = if b.kind == Kind::Fixed {
            (
                f.lambda / s.dx,
                f.vapor / s.dx * (air - f.pressure),
                self.transport(f.t).1
                    * (f.potential - m.potential(-self.kelvin(l.t) * l.rh.max(1e-8).ln()))
                    / s.dx,
                0.,
                0.,
            )
        } else {
            let ratio = 1. / (1. + b.h * s.dx / f.lambda);
            let ts = f.t + ratio * (b.h * (l.t - f.t) + l.radiation) * s.dx / f.lambda;
            let ps = saturation(ts);
            // Balance room/ambient vapour and retained rain against both
            // vapour and capillary flow across the outer half-cell.
            let c = ps * (f.vapor + s.dx * b.beta);
            let rhs = f.potential - f.vapor * f.pressure - s.dx * (l.available + b.beta * air);
            let rh = m.face_rh(c, rhs);
            let vapor = b.beta * (air - rh * ps);
            let rain = if rhs < -c {
                ((f.potential + f.vapor * (ps - f.pressure)) / s.dx - vapor).clamp(0., l.available)
            } else {
                l.available
            };
            (ratio * b.h, vapor, rain, rain, ratio * l.radiation)
        };
        let heat = h * (l.t - f.t)
            + radiation
            + liquid * CW * upwind(liquid, l.t, f.t)
            + vapor * (LATENT + CV * upwind(vapor, l.t, f.t));

        [
            s.area * (liquid + vapor),
            s.area * heat / MEGA,
            s.area * absorbed,
        ]
    }
    pub(crate) fn rates(&self, state: &[f64], loads: &[Load]) -> (Vec<f64>, Balance) {
        let fields = self.locals(state);
        let mut rates = vec![0.; state.len()];
        let mut balance = Balance::default();
        if let Some(g)=&self.gap {g.transfer(self,&fields,&mut rates);}
        for (n,e) in self.edges.iter().enumerate() {
            let partial;
            let e=if let Some(g)=&self.gap{
                let u=g.remaining(n);
                if u==0.{continue;}
                partial=Link{area:e.area*u,..*e};
                &partial
            }else{e};
            let (a,b)=self.face_pair(n,&fields,None);
            let v = self.flux(e, a,b);
            if self.track_planes && self.cells[e.a].material != self.cells[e.b].material {
                balance.planes[self.cells[e.b].material] = v;
            }
            for k in 0..2 {
                rates[2 * e.a + k] -= v[k];
                rates[2 * e.b + k] += v[k];
            }
        }
        if let Some(cavity)=&self.cavity {
            cavity.transfer(&fields,loads,&mut rates,&mut balance);
        }
        for s in &self.faces {
            let [mass, heat, rain] = self.boundary_flux(s, fields[s.i], loads);
            if self.track_planes {
                if s.bc == 0 {
                    balance.planes[0] = [mass, heat];
                } else {
                    balance.planes[3] = [-mass, -heat];
                }
            }
            rates[2 * s.i] += mass;
            rates[2 * s.i + 1] += heat;
            balance.mass += mass;
            balance.heat_mj += heat;
            balance.rain_in += rain.max(0.);
            balance.condensate_out += (-rain).max(0.);
            balance.rain_incident += s.area * loads[s.bc].incident;
            balance.runoff+=s.area*loads[s.bc].incident-rain;
            if self.conditions[s.bc].kind!=Kind::Fixed {
                balance.vapor_in+=(mass-rain).max(0.);
                balance.vapor_out+=(rain-mass).max(0.);
            } else {
                balance.fixed_exchange_kg+=mass;
            }
        }
        for (cell, v) in self.cells.iter().zip(rates.chunks_exact_mut(2)) {
            v[0] /= cell.volume;
            v[1] /= cell.volume;
        }
        (rates, balance)
    }
    fn jacobian(&self, guess: &[f64], loads: &[Load], dt: f64) -> crate::linear::Rows {
        self.jacobian_direction(guess, loads, dt, &[]).0
    }
    fn jacobian_direction(
        &self,
        guess: &[f64],
        loads: &[Load],
        dt: f64,
        backward: &[bool],
    ) -> (crate::linear::Rows, Option<circulation::Response>) {
        // Assemble the two Jacobian columns of each cell from its own faces.
        // Each edge derivative enters both residuals with opposite signs.
        let mut values = self.matrix.values();
        let base = self.locals(guess);
        // Do not difference across the wetting/drying kink. Near reversal
        // the two material derivatives can differ by four orders of magnitude.
        let eps = |j: usize| {
            let relative = if self.fine_wet_jacobian
                && j % 2 == 0
                && guess[j] > 0.99 * self.materials[self.cells[j / 2].material].wet
            {
                2e-11
            } else {
                2e-8
            };
            let h = relative * guess[j].abs().max(1.);
            if (self.mixed_pressure || !self.hydraulic_scale.is_empty()) && j%2==0 {
                let m=&self.materials[self.cells[j/2].material];
                if self.mixed_pressure {
                    return m.retention_increment(guess[j],h);
                }
                // At saturation the forward column sees only clamped
                // values. Use the actual interior side of the table.
                if m.exact_primitive() && guess[j]<=m.wet && guess[j]+h>=m.wet {return -h;}
            }
            if j % 2 == 0
                && !self.kinetics.is_empty()
                && (guess[j] < self.kinetics[j / 2].get().w || backward.get(j / 2) == Some(&true))
            {
                -h
            } else {
                h
            }
        };
        let perturbed: [Vec<Local>; 2] = std::array::from_fn(|k| {
            let mut v = guess.to_vec();
            for j in (k..v.len()).step_by(2) {
                v[j] += eps(j);
            }
            self.locals(&v)
        });
        let diag = |i: usize| self.matrix.cols[2 * i].binary_search(&(2 * i)).unwrap();
        for i in 0..base.len() {
            let d = diag(i);
            values[2 * i][d] = self.storage_slope(i,guess[2*i]);
            values[2 * i + 1][d + 1] = 1.;
        }
        if let Some(g)=&self.gap {g.linearize(self,&base,&perturbed,&mut values,dt,eps);}
        for (n,e) in self.edges.iter().enumerate() {
            let partial;
            let e=if let Some(g)=&self.gap{
                let u=g.remaining(n);
                if u==0.{continue;}
                partial=Link{area:e.area*u,..*e};
                &partial
            }else{e};
            let (i, j) = (e.a, e.b);
            if let Some(patch)=&self.patches[n] {
                let (a,b)=self.face_pair(n,&base,None);
                let v=self.flux(e,a,b);
                for &l in &patch.stencil {
                    let ii=self.matrix.cols[2*i].binary_search(&(2*l)).unwrap();
                    let jj=self.matrix.cols[2*j].binary_search(&(2*l)).unwrap();
                    for k in 0..2 {
                        let (a,b)=self.face_pair(n,&base,Some((l,perturbed[k][l])));
                        let w=self.flux(e,a,b);
                        for r in 0..2 {
                            let g=(w[r]-v[r])*dt/eps(2*l+k);
                            values[2*i+r][ii+k]+=g/self.cells[i].volume;
                            values[2*j+r][jj+k]-=g/self.cells[j].volume;
                        }
                    }
                }
                continue;
            }
            let v = self.flux(e, base[i], base[j]);
            let ii = diag(i);
            let jj = diag(j);
            let ij = self.matrix.cols[2 * i].binary_search(&(2 * j)).unwrap();
            let ji = self.matrix.cols[2 * j].binary_search(&(2 * i)).unwrap();
            for k in 0..2 {
                let left = self.flux(e, perturbed[k][i], base[j]);
                let right = self.flux(e, base[i], perturbed[k][j]);
                for r in 0..2 {
                    let dl = (left[r] - v[r]) * dt / eps(2 * i + k);
                    let dr = (right[r] - v[r]) * dt / eps(2 * j + k);
                    values[2 * i + r][ii + k] += dl / self.cells[i].volume;
                    values[2 * i + r][ij + k] += dr / self.cells[i].volume;
                    values[2 * j + r][ji + k] -= dl / self.cells[j].volume;
                    values[2 * j + r][jj + k] -= dr / self.cells[j].volume;
                }
            }
        }
        let air=self.cavity.as_ref().and_then(|cavity|
            cavity.linearize(self,&base,loads,&perturbed,&mut values,dt,eps));
        for s in &self.faces {
            let i = s.i;
            let d = diag(i);
            let v = self.boundary_flux(s, base[i], loads);
            for k in 0..2 {
                let u = self.boundary_flux(s, perturbed[k][i], loads);
                for r in 0..2 {
                    values[2 * i + r][d + k] -=
                        (u[r] - v[r]) * dt / (eps(2 * i + k) * self.cells[i].volume);
                }
            }
        }
        (values,air)
    }
    fn newton_direction(&self,guess:&[f64],loads:&[Load],dt:f64,backward:&[bool],
            right:&[f64],stats:&mut IterationStats,couple:&mut bool,eta:f64)->Option<Vec<f64>>{
        stats.matrix_builds+=1;
        let (a,air)=self.jacobian_direction(guess,loads,dt,backward);
        if self.trace_newton {self.trace_matrix(&a,guess);}
        if *couple && let (Some(c),Some(r))=(&self.cavity,air){
            let mut tolerance=eta;
            loop{
                let mut work=crate::linear::KrylovWork::default();
                let step=c.coupled_direction(self,&r,&a,right,&mut work,tolerance);
                stats.air_krylov_cycles+=work.cycles;
                stats.air_krylov_products+=work.products;
                stats.air_max_residual_over_tolerance=stats.air_max_residual_over_tolerance.max(work.worst_ratio);
                if let Some(x)=step{
                    stats.air_corrections+=1;
                    if tolerance>forcing::TIGHT{stats.air_relaxed+=1;}
                    stats.air_largest_forcing=stats.air_largest_forcing.max(tolerance);
                    return Some(x);
                }
                if tolerance==forcing::TIGHT {break;}
                tolerance=forcing::TIGHT;
                stats.air_strict_retries+=1;
            }
            // Only the search direction may fall back. The nonlinear
            // equations are always solved with the full velocity response.
            stats.air_linear_fallbacks+=1;
            *couple=false;
        }
        let x=self.matrix.audited(&a,right,&mut stats.transport_linear);
        if x.is_none(){
            stats.linear_failures+=1;
            if self.trace_newton {eprintln!("Lineare Lösung fehlgeschlagen");}
        }
        x
    }
    pub fn step(&self, state: &[f64], loads: &[Load], dt: f64) -> Option<(Vec<f64>, Balance)> {
        self.step_with_accuracy(state,loads,dt,false)
    }
    fn step_with_accuracy(&self,state:&[f64],loads:&[Load],dt:f64,second:bool)->Option<(Vec<f64>,Balance)>{
        self.set_source(state,loads);
        self.trial_dt.set(dt);
        let mut stats=self.iterations.get();
        stats.attempts+=1;
        let before=stats.iterations;
        let result = self.implicit(state, loads, dt,&mut stats,second);
        if result.is_none(){stats.nonlinear_failures+=1;}else{
            stats.converged_min_dt_s=Some(stats.converged_min_dt_s.map_or(dt,|x|x.min(dt)));
        }
        let count=(stats.iterations-before) as usize;
        stats.max_iterations=stats.max_iterations.max(count);
        if self.trace_newton {
            if let Some(w)=self.cavity.as_ref().and_then(|c|c.momentum_stats(false)){
                eprintln!("Arbeit außen={} innen={} gekoppelt={} Rückfälle={} Suche={} Vorhersagen={} direkt={} Druckfehler={}",
                    stats.air_krylov_products,w.products,stats.air_corrections,
                    stats.air_linear_fallbacks,stats.air_search_fallbacks,w.predictions,w.immediate,w.failures);
            }
            eprintln!("Newton dt={dt:.6} n={count} ok={}",result.is_some());
        }
        self.iterations.set(stats);
        self.trial_dt.set(0.);
        result
    }
    fn implicit(&self, state: &[f64], loads: &[Load], dt: f64,stats:&mut IterationStats,second:bool) -> Option<(Vec<f64>, Balance)> {
        let mut guess = state.to_vec();
        let eval = |guess: &[f64]| {
            let (dx, balance) = self.rates(guess, loads);
            let mut residual = guess
                .iter()
                .zip(state)
                .zip(&dx)
                .map(|((y, old), rate)| y - old - dt * rate)
                .collect::<Vec<_>>();
            if self.mixed_pressure {self.adjust_storage(guess,state,&dx,&mut residual,dt);}
            (residual, balance)
        };
        // Scale by cell thickness for thin layers. The tolerance on conserved
        // mass per face area stays bounded as the volume shrinks.
        let norm = |r: &[f64]| {
            r.chunks_exact(2)
                .zip(&self.cells)
                .map(|(v, c)| v[0].abs().max(v[1].abs()) * c.scale)
                .fold(0., f64::max)
        };
        // A modified Newton step is eligible for a sizeable single-valued
        // problem. Carrying a tangent across equal timesteps is optional.
        // A stale direction triggers a fresh Jacobian. Every trial re-evaluates
        // all material/film equations and the same final nonlinear residual.
        let reusable=!self.coupled_air && self.cells.len()>=96 && self.kinetics.is_empty() &&
            self.history.is_empty() && self.delayed.is_empty() && !self.freezing &&
            self.physics.faces && (!self.films.is_empty() || (self.previous_tangent.is_some() && self.cavity.is_none()));
        let mut evaluated=None;
        let mut carried=0;
        let mut factored=None;
        if reusable && let Some(cache)=&self.previous_tangent
            && let Some((old_dt,steps,old))=cache.take()
            && dt==old_dt && steps<5 {
            factored=Some(old);
            carried=steps;
            stats.reused_steps+=1;
        }
        let mut age=0;
        let mut coupled=self.coupled_air;
        let mut strict_retry=false;
        let mut previous=None;
        for _ in 0..if self.kinetics.is_empty() && !reusable { 22 } else { 40 } {
            stats.iterations+=1;
            let (residual, mut balance) = evaluated.take().unwrap_or_else(||eval(&guess));
            if residual.iter().any(|v| !v.is_finite()) {
                stats.nonfinite_fluxes+=1;
                if self.trace_newton {eprintln!("Ungültiger Fluss an Zeile {:?}",residual.iter().position(|v|!v.is_finite()));}
                return None;
            }
            let error = norm(&residual);
            if self.trace_local {self.local_trace("start",&guess,&residual,0.,&[]);}
            if self.trace_newton && (stats.attempts<=80 || dt<1.) {
                let j=residual.iter().enumerate().max_by(|(i,a),(j,b)|
                   (a.abs()*self.cells[i/2].scale).total_cmp(&(b.abs()*self.cells[j/2].scale)))
                   .map(|v|v.0).unwrap();
                eprintln!("  {error:.5e} i={} mat={} dof={} w={:.6} t={:.4} cache={}",
                  j/2,self.cells[j/2].material,j%2,guess[j-j%2],self.temperature(j/2,&guess[j-j%2..j-j%2+2]),factored.is_some());
            }
            // The first-stage residual is amplified by (1-gamma)/gamma.
            // Retain the local limit even on very small surface cells and
            // also bound the volume mean of absolute storage defects. A
            // signed sum could hide equal and opposite local errors.
            let refine=second && error<2e-8 && {
                let (defect,volume)=residual.chunks_exact(2).zip(&self.cells)
                    .fold((0.,0.),|(d,v),(r,c)|
                        (d+c.volume*r[0].abs().max(r[1].abs()),v+c.volume));
                defect>1e-10*volume
            };
            if refine {stats.sdirk_additional_iterations+=1;}
            // A per-step tolerance alone can accept a motionless column
            // with a persistent water influx after repeated step cuts.
            if error < 2e-8 && !refine && self.pressure_budget_ok(&residual,dt) {
                if !self.isostere_valid(&guess) {
                    stats.bounds_rejections+=1;
                    return None;
                }
                if (self.physics.faces || !self.delayed.is_empty()) && self.bounds(&guess) > 1e-6 {
                    stats.bounds_rejections+=1;
                    if self.trace_newton {eprintln!("Speichergrenze um {:.6e} kg/m³ überschritten",self.bounds(&guess));}
                    return None;
                }
                if let (Some(cache),Some(j))=(&self.previous_tangent,factored) {
                    cache.replace(Some((dt,carried+1,j)));
                }
                if let Some(p)=self.pressure_record(&guess){
                    balance.trial_pressure=Some(p);
                    balance.peak_liquid_pressure_pa=p.max_pa;
                    balance.max_pressurized_m3=p.pressurized_m3;
                    balance.pressurized_m3_s=p.pressurized_m3;
                }
                stats.worst_converged_residual=stats.worst_converged_residual.max(error);
                return Some((guess, balance));
            }
            let right = residual.into_iter().map(|r| -r).collect::<Vec<_>>();
            let eta=if coupled && !strict_retry{forcing::forcing(self.air_inner_max,error,previous)}else{forcing::TIGHT};
            let reused=factored.is_some();
            let mut correction=if reusable{
                if factored.is_none(){
                    stats.matrix_builds+=1;
                    let a=self.jacobian(&guess,loads,dt);
                    if self.trace_newton {self.trace_matrix(&a,&guess);}
                    let Some(f)=self.matrix.factor(a)else{
                        stats.linear_failures+=1;
                        if self.trace_newton {eprintln!("Faktorisierung fehlgeschlagen");}
                        return None;
                    };
                    factored=Some(f);
                    carried=0;
                    age=0;
                }
                match self.matrix.reused(factored.as_ref()?,&right,&mut stats.transport_linear){
                    Some(x)=>x,
                    None if reused=>{stats.fallback_to_newton+=1;factored=None;continue;}
                    None=>{stats.linear_failures+=1;if self.trace_newton{eprintln!("Blocklösung fehlgeschlagen");}return None;},
                }
            }else{
                self.newton_direction(&guess,loads,dt,&[],&right,stats,&mut coupled,eta)?
            };
            if !self.kinetics.is_empty()
                && self.kinetics.iter().enumerate().any(|(i, h)| {
                    guess[2 * i] == h.get().w
                        && (self.materials[self.cells[i].material].rpm.is_some()
                            || !self.materials[self.cells[i].material]
                                .spec
                                .adsorption_tau
                                .is_empty())
                })
            {
                // Pick the one-sided derivative consistent with the Newton direction.
                let mut backward = vec![false; self.cells.len()];
                for _ in 0..12 {
                    let mut changed = false;
                    for (i, c) in self.cells.iter().enumerate() {
                        let m = &self.materials[c.material].spec;
                        if m.rpm.is_none() && m.adsorption_tau.is_empty() && m.dynamic_tau.is_none()
                        {
                            continue;
                        }
                        let dry = guess[2 * i] == state[2 * i] && correction[2 * i] < 0.;
                        changed |= backward[i] != dry;
                        backward[i] = dry;
                    }
                    if !changed {
                        break;
                    }
                    correction=self.newton_direction(&guess,loads,dt,&backward,&right,stats,&mut coupled,eta)?;
                }
            }
            // The projected Newton increment is a starting guess only.
            // Every line search re-solves the complete momentum equations.
            let predictor=if self.air_predictor && correction.len()>guess.len(){
                let next=self.cavity.as_ref()?.prediction(&correction[guess.len()..]);
                correction.truncate(guess.len());
                next
            } else {None};
            let mut factor = 1.;
            let mut accepted = false;
            for _ in 0..if self.kinetics.is_empty() { 10 } else { 28 } {
                let mut next = guess
                    .iter()
                    .zip(&correction)
                    .map(|(v, d)| v + factor * d)
                    .collect::<Vec<_>>();
                if let Some(pred)=&predictor{pred.stage(factor);}
                let (mut residual, mut ledger) = eval(&next);
                let mut after=norm(&residual);
                if self.trace_local {self.local_trace(if reused{"chord"}else{"linear"},&next,&residual,factor,&right);}
                if !reused && !self.hydraulic_scale.is_empty()
                    && (after>0.6*error || !residual.iter().all(|v|v.is_finite()))
                    && let Some(candidate)=self.curved_proposal(&guess,&next,dt) {
                    stats.hydraulic_trials+=1;
                    let (r,b)=eval(&candidate);
                    let e=norm(&r);
                    if self.trace_local {self.local_trace("hydraulic",&candidate,&r,factor,&right);}
                    if e<error && (e<after || !residual.iter().all(|v|v.is_finite())) && r.iter().all(|v|v.is_finite()) {
                        stats.hydraulic_updates+=1;
                        if self.trace_newton {eprintln!("Hydraulischer Suchschritt {error:.4e} -> {e:.4e}");}
                        next=candidate;
                        residual=r;
                        ledger=b;
                        after=e;
                    }
                }
                if residual.iter().all(|v| v.is_finite()) && after < error {
                    if reused && after>0.6*error {break;}
                    age+=1;
                    if factor<1. || after>error*0.06 || age>=3 && (after>=2e-8 || self.previous_tangent.is_none()) {factored=None;}
                    evaluated=Some((residual,ledger));
                    guess = next;
                    accepted = true;
                    break;
                }
                if reused {break;}
                factor *= 0.5;
            }
            if !accepted && coupled && eta>forcing::TIGHT {
                // Retry from the same state and Jacobian point before
                // considering a direction with lagged velocity.
                stats.air_strict_retries+=1;
                strict_retry=true;
                continue;
            }
            if !accepted && coupled {stats.air_search_fallbacks+=1;coupled=false;continue;}
            if accepted {previous=Some(error);strict_retry=false;}
            coupled=self.coupled_air;
            if !accepted && reused {stats.fallback_to_newton+=1;factored=None;continue;}
            if !accepted {
                stats.line_search_failures+=1;
                if self.trace_newton {eprintln!("Keine Abnahme bei Dämpfung bis {:.3e}",factor*2.);}
                return None;
            }
        }
        stats.iteration_limit+=1;
        None
    }
    fn trace_matrix(&self,a:&crate::linear::Rows,y:&[f64]) {
        for i in 0..y.len(){
            if let Some(k)=a[i].iter().position(|v|!v.is_finite()){
                let j=self.matrix.cols[i][k];
                eprintln!("Jacobi ungültig Zeile {i} Spalte {j} Zelle {} w={:.12} t={:.9}",i/2,y[i-i%2],self.temperature(i/2,&y[i-i%2..i-i%2+2]));
                break;
            }
        }
    }
    fn commit_history(&self, next: &[f64], dt: f64) {
        // A single evaluation against the old state for all three histories.
        for (i, c) in self.cells.iter().enumerate() {
            let m = &self.materials[c.material];
            let (u, q) = self.partition(i, next[2 * i], dt);
            let u = u.clamp(m.dry, m.wet);
            if let Some(curve) = &m.rpm {
                let h = &self.rpm[i];
                h.set(curve.commit(u, h.get()));
            }
            if !m.spec.adsorption.is_empty() {
                let h = &self.history[i];
                h.set(m.scan(u, h.get()));
            }
            if let Some(h) = self.kinetics.get(i) {
                h.set(h.get().updated(m, u, dt));
            }
            if let Some(v) = self.delayed.get(i) {
                v.set(q);
            }
        }
    }
    // Existing kinetic runs use their established, fixed-load step-doubling
    // limits. A project may instead request time-resolved climate sampling.
    pub fn controlled(
        &self, state:&mut Vec<f64>, loads:&[Load], duration:f64, budget:&mut Balance,
    )->Result<usize>{
        if self.kinetics.is_empty(){return self.advance(state,loads,duration,budget);}
        let mut next=duration;
        self.pairs(state,budget,time_control::Window{
            duration,maximum:duration,next:&mut next,limits:None,
        },|_| std::borrow::Cow::Borrowed(loads))
    }
    // Gross exchange is integrated BEFORE summing substeps with opposing signs.
    // Reconstruct from the converged final state, before committing hysteresis.
    // This laboratory mode has unit area, no rain, through-flow or shortwave input.
    fn meter_surfaces(
        &self,
        state: &[f64],
        loads: &[Load],
        dt: f64,
        budget: &mut Balance,
        planes: [[f64; 2]; 4],
    ) -> Result<()> {
        ensure!(
            self.track_planes && self.air.is_none(),
            "Kammermessung erfordert die drei Laborschichten"
        );
        let fields = self.locals(state);
        for side in &self.faces {
            let i = side.bc;
            let load = loads[i];
            let bc = &self.conditions[i];
            let node = self.outer(side, fields[side.i], load);
            let pv = load.rh * saturation(load.t);
            let ps = node.rh * saturation(node.t);
            let vapor = bc.beta * (pv - ps);
            let drain = -node.rain;
            let h = bc.h * (load.t - node.t);
            let rad = bc.emissivity
                * 5.670374419e-8
                * ((load.t + 273.15 + bc.radiant_offset).powi(4) - (node.t + 273.15).powi(4));
            let adv = vapor * (LATENT + CV * upwind(vapor, load.t, node.t)) - drain * CW * node.t;
            let scale = if i == 0 { 1. } else { -1. };
            let plane = planes[3 * i];
            ensure!(
                drain >= 0.
                    && (vapor - drain - scale * plane[0]).abs() < 1e-14
                    && (h + rad + adv - scale * plane[1] * MEGA).abs() < 1e-7,
                "Kammerbilanz auf Seite {i} verletzt"
            );
            let values = [
                vapor.max(0.),
                (-vapor).max(0.),
                drain,
                h,
                rad,
                adv,
                1.,
                pv,
                ps,
                node.t,
            ];
            for (dest, v) in budget.film[i].iter_mut().zip(values) {
                *dest += dt * v;
            }
        }
        Ok(())
    }
    pub fn advance(
        &self,
        state: &mut Vec<f64>,
        loads: &[Load],
        duration: f64,
        budget: &mut Balance,
    ) -> Result<usize> {
        self.advance_at(state,duration,budget,|_|std::borrow::Cow::Borrowed(loads))
    }
    fn advance_at<'a>(
        &self, state:&mut Vec<f64>, duration:f64, budget:&mut Balance,
        at:impl Fn(f64)->std::borrow::Cow<'a,[Load]>,
    )->Result<usize>{
        let mut rest = duration;
        let mut dt = rest;
        let mut steps = 0;
        while rest > 1e-7 {
            dt = dt.min(rest);
            // After a nonlinear rejection the new trial has a different
            // midpoint. Never keep the original duration's midpoint load.
            let sampled=at((duration-rest)+0.5*dt);
            let loads=sampled.as_ref();
            if let Some((next, mut rates)) = self.step(state, loads, dt) {
                if self.metered {
                    self.meter_surfaces(&next, loads, dt, budget, rates.planes)?;
                }
                self.monitor_step(&next, loads, dt, Sample::Single);
                self.accept_film(&self.film_trial(&next,loads,dt),dt,&mut rates);
                self.commit_history(&next, dt);
                *state = next;
                budget.accumulate(rates, dt);
                self.logged_step(convergence::Method::Euler,dt,1);
                rest -= dt;
                steps += 1;
                dt *= 1.8;
            } else {
                dt /= 2.;
                if dt < 0.001 {
                    bail!(
                        "Impliziter Zeitschritt konvergiert nicht (Rest {rest:.3} s). Netz, Materialkurven und Randwerte prüfen."
                    );
                }
            }
        }
        Ok(steps)
    }
}

fn upwind(flux: f64, origin: f64, target: f64) -> f64 {
    if flux >= 0. { origin } else { target }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Frame {
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub moving_leaves:Vec<crate::tree::Leaf>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub local: Vec<Field>,
    pub time: DateTime<Utc>,
    pub fields: Vec<Option<Field>>,
    pub water_kg: f64,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Outcome {
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub movement:Option<moving_front::Stats>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub radiation_coverage:Option<gap_exchange::Coverage>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub warmup:Option<Warmup>,
    #[serde(default)]
    pub iterations: IterationStats,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub readings:Vec<observations::Reading>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adaptation: Vec<transport_mesh::Pass>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leaves: Vec<crate::tree::Leaf>,
    pub project: Project,
    pub weather_source: String,
    pub frames: Vec<Frame>,
    pub water_balance_kg: f64,
    pub heat_balance_j: f64,
    pub boundary_totals: Balance,
    pub curve_overshoot_kg_m3: f64,
    pub outdoor_area_m2: f64,
    pub accepted_steps: usize,
    pub weather_hours: usize,
}
impl Outcome {
    pub fn point_csv(&self, path: &std::path::Path, idx: usize) -> Result<()> {
        ensure!(
            self.project.cells.get(idx).is_some_and(Option::is_some),
            "Aktive Messzelle wählen."
        );
        let mut csv = csv::Writer::from_path(path)?;
        let dual = self.project.materials[self.project.cells[idx].unwrap()].has_pools();
        let show = self
            .project
            .cells
            .iter()
            .flatten()
            .any(|&i| self.project.materials[i].has_pools());
        let mut cols = vec!["time_utc", "temperature_c", "rh_pct", "water_kg_m3"];
        if show {
            cols.extend(["mobile_kg_m3", "bound_kg_m3"]);
        }
        csv.write_record(cols)?;
        for frame in &self.frames {
            if let Some(field) = frame.fields[idx] {
                if show {
                    csv.serialize((
                        frame.time,
                        field.t,
                        field.rh,
                        field.water,
                        dual.then_some(field.water - field.bound),
                        dual.then_some(field.bound),
                    ))?;
                } else {
                    csv.serialize((frame.time, field.t, field.rh, field.water))?;
                }
            }
        }
        csv.flush()?;
        Ok(())
    }
}

pub fn run(
    project: Project,
    weather: Weather,
    progress: &dyn Fn(String, f32) -> Result<()>,
) -> Result<Outcome> {
    Ok(run_pass(project, &weather, progress, None)?.0)
}
fn run_pass(
    project: Project,
    weather: &Weather,
    progress: &dyn Fn(String, f32) -> Result<()>,
    limit: Option<usize>,
) -> Result<(Outcome, Option<transport_mesh::Monitor>)> {
    run_measured(project,weather,progress,limit,None)
}
fn run_measured(
    project: Project,
    weather: &Weather,
    progress: &dyn Fn(String, f32) -> Result<()>,
    limit: Option<usize>,
    schedule:Option<&mut convergence::Clock>,
) -> Result<(Outcome, Option<transport_mesh::Monitor>)> {
    ensure!(!weather.hours.is_empty(), "Wetterreihe ist leer");
    let mut domain = Domain::new(&project, false)?;
    let mut schedule=schedule;
    domain.study_clock=schedule.as_deref_mut().map(|s|std::cell::RefCell::new(std::mem::take(s)));
    if let Some(cap) = limit {
        ensure!(domain.movement.is_none(),"Frontverfolgung und wiederholte Gesamtverfeinerung getrennt ausführen.");
        ensure!(
            domain.cells.len() <= cap,
            "Startnetz hat {} Zellen, Obergrenze ist {cap}.",
            domain.cells.len()
        );
        domain.monitor = Some(std::cell::RefCell::new(transport_mesh::Monitor::new(
            &domain,
        )));
    }
    let mut state = domain.from_layers(&project)?;
    let span=project.climate.span(weather)?;
    let n=span.len();
    let first=weather.hours[span.start].end-Duration::hours(1);
    let weather_source=if project.climate.window().is_some(){
        format!("{} · {} bis {} UTC",weather.source,crate::time_window::label(first),crate::time_window::label(weather.hours[span.end-1].end))
    }else{weather.source.clone()};
    let fixed_layout=project.moving_front.is_none();
    let stride = project.output_hours.max(
        n.div_ceil(
            (1_000_000
                / (project.cells.len()
                    + if let Some(q)=project.moving_front {
                        q.max_cells
                    } else if project.zones.is_empty() {
                        0
                    } else {
                        domain.cells.len()
                    }))
            .clamp(10, 1000),
        ),
    );
    let mut rain_clock=rain_clock::RainClock::new(&project,&domain);
    let mut budget = Balance::default();
    let mut overshoot = 0_f64;
    let mut time_hint = 3600./(60./project.step_minutes).ceil();
    let mut steps = 0;
    let mut frames = Vec::new();
    let snapshot = |domain:&Domain,state: &[f64], time| {
        let mut fields = vec![None; project.cells.len()];
        let mut local = Vec::new();
        for (j, (id, value)) in domain.fields(state).into_iter().enumerate() {
            if fixed_layout && project.zones.is_empty() {
                fields[id] = Some(value);
                continue;
            }
            local.push(value);
            let weight =
                2_f64.powi(-(domain.leaves[j].level as i32) * project.split_dimensions() as i32);
            let avg = fields[id].get_or_insert(Field {
                t: 0.,
                water: 0.,
                bound: 0.,
                rh: 0.,
            });
            avg.t += weight * value.t;
            avg.rh += weight * value.rh;
            avg.water += weight * value.water;
            avg.bound += weight * value.bound;
        }
        Frame {
            moving_leaves:if fixed_layout{vec![]}else{domain.leaves.clone()},
            local,
            time,
            fields,
            water_kg: domain.totals(state)[0],
        }
    };
    let mut gauges=observations::Gauges::prepare(&domain,&project.probes)?;
    let inputs=project.climate.inputs()?;
    let profiles=observations::Profiles::open_for(&domain,weather,inputs.as_ref())?;
    let warmup=domain.antecedent(&project,&profiles,weather,&span,&mut rain_clock,&mut state,&mut time_hint,progress)?;
    let previous=warmup.as_ref().map_or(0,|v|v.hours);
    if !fixed_layout && previous>0 {gauges=observations::Gauges::prepare(&domain,&project.probes)?;}
    let mut revision=domain.revision();
    let initial=domain.totals(&state);
    if previous>0 && let Some(y)=domain.pressure_record(&state){
        budget.interval.include(y,0.);
        budget.peak_liquid_pressure_pa=y.max_pa;
        budget.max_pressurized_m3=y.pressurized_m3;
    }
    let mut readings=Vec::new();
    let port_loads=|domain:&Domain,i:usize,f|if project.air_ports.is_empty(){vec![]}else{profiles.at(domain,weather,i,f)};
    let start_air=if previous>0{port_loads(&domain,span.start-1,1.)}else{port_loads(&domain,span.start,0.)};
    gauges.record(&domain,&state,initial,&budget,first,&start_air,&mut readings)?;
    // Retain every physical readout in short studies and all persisted snapshots
    // in long runs. Bound the diagnostic size independently of time stepping.
    let log_stride=n.saturating_mul(project.probes.len().max(1)).div_ceil(250_000).max(1);
    domain.log_resolution(&project.probes,&gauges,first);
    frames.push(snapshot(&domain,&state, first));
    for (k,i) in span.enumerate(){
        let hour=weather.hours[i];
        if k % ((n / 400).max(1)) == 0 {
            progress(
                format!("Simulation · Stunde {} / {n}", k + 1),
                (previous+k) as f32 / (previous+n) as f32,
            )?;
        }
        let substeps=rain_clock.count(&domain,&profiles,weather,i);
        budget.interval=Default::default();
        steps+=domain.integrate_hour(&project,&profiles,weather,i,substeps,&mut state,&mut budget,
            &mut time_hint,&mut overshoot).map_err(|e|anyhow::anyhow!("{}: {e}",hour.end))?;
        if revision!=domain.revision(){
            gauges=observations::Gauges::prepare(&domain,&project.probes)?;
            revision=domain.revision();
        }
        gauges.record(&domain,&state,initial,&budget,hour.end,&port_loads(&domain,i,1.),&mut readings)?;
        if (k+1)%log_stride==0 || (k+1)%stride==0 || k+1==n {
            domain.log_resolution(&project.probes,&gauges,hour.end);
        }
        if (k + 1) % stride == 0 || k + 1 == n {
            frames.push(snapshot(&domain,&state, hour.end));
        }
    }
    let final_ = domain.totals(&state);
    if let Some(trace)=schedule{*trace=domain.study_clock.take().unwrap().into_inner();}
    Ok((
        Outcome {
            iterations:domain.solve_statistics(),
            movement:domain.movement,
            radiation_coverage:domain.gap.as_ref().map(|g|g.coverage),
            warmup,
            readings,
            adaptation: vec![],
            leaves: if fixed_layout && project.zones.is_empty() {
                vec![]
            } else {
                domain.leaves
            },
            project,
            weather_source,
            frames,
            water_balance_kg: final_[0] - initial[0] - budget.mass,
            heat_balance_j: (final_[1] - initial[1] - budget.heat_mj) * MEGA,
            boundary_totals: budget,
            curve_overshoot_kg_m3: overshoot,
            outdoor_area_m2: domain.outdoor_area,
            accepted_steps: steps,
            weather_hours: n,
        },
        domain.monitor.map(|m| m.into_inner()),
    ))
}

impl Domain {
    pub(crate) fn steady_boundary_air(&self, id:usize)->f64 {
        self.conditions[id].t
    }

    /// Dry steady-state heat conduction on the same cells, links and film resistances.
    pub fn steady_dry(&self) -> Result<(Vec<f64>, Vec<(usize, f64, f64)>)> {
        ensure!(self.gap.is_none(),"Für explizite Spaltstrahlung die instationäre Rechnung verwenden.");
        let n = self.cells.len();
        let mut cols = (0..n).map(|i| vec![i]).collect::<Vec<_>>();
        for (e, patch) in self.edges.iter().zip(&self.patches) {
            cols[e.a].push(e.b);
            cols[e.b].push(e.a);
            if let Some(patch) = patch {
                cols[e.a].extend_from_slice(&patch.stencil);
                cols[e.b].extend_from_slice(&patch.stencil);
            }
        }
        let matrix = Matrix::new(cols);
        let mut values = matrix.values();
        let mut rhs = vec![0.; n];
        let lambda = |i: usize, axis: usize| {
            let material = &self.materials[self.cells[i].material].spec;
            material.normal_lambda(20.,material.lambda_dry,axis)
        };
        let mut put = |i: usize, j: usize, value: f64| {
            values[i][matrix.cols[i].binary_search(&j).unwrap()] += value;
        };
        for (e, patch) in self.edges.iter().zip(&self.patches) {
            let g = e.area / (e.da / lambda(e.a,e.axis) + e.db / lambda(e.b,e.axis) + e.contact[0]);
            // Same tangential traces as in the coupled equation. Each
            // subface contributes exactly once and with opposite row signs.
            let mut add = |col, coefficient| {
                put(e.a, col, g*coefficient);
                put(e.b, col, -g*coefficient);
            };
            add(e.a, 1.);
            add(e.b, -1.);
            if let Some(patch) = patch {
                for &j in &patch.fine[1..] {
                    let c = 1. / patch.fine.len() as f64;
                    add(j, c);
                    add(e.a, -c);
                }
                for &(j,c) in &patch.coarse {
                    add(j, -c);
                    add(e.b, c);
                }
            }
        }
        let thermal = |surface: &Surface| {
            let b = &self.conditions[surface.bc];
            let h = if b.kind == Kind::Fixed {
                f64::INFINITY
            } else {
                b.h
            };
            let hk = lambda(surface.i,surface.axis) / surface.dx;
            (h, hk, b.t)
        };
        for surface in &self.faces {
            let (h, hk, t) = thermal(surface);
            let conductance = surface.area / (1. / h + 1. / hk);
            put(surface.i, surface.i, conductance);
            rhs[surface.i] += conductance * t;
        }
        let solution = if self.patches.iter().all(Option::is_none) {
            matrix.solve_spd(&values,&rhs)
        }else{
            matrix.solve(&values,&rhs)
        }
            .ok_or_else(|| anyhow::anyhow!("Stationäre Wärmeleitung konvergiert nicht"))?;
        let faces = self
            .faces
            .iter()
            .map(|f| {
                let (h, hk, air) = thermal(f);
                let t = solution[f.i];
                let surface = (t - air) / (1. + h / hk) + air;
                let flux = f.area * (air - t) / (1. / h + 1. / hk);
                (f.bc, surface, flux)
            })
            .collect();
        Ok((solution, faces))
    }
}

#[path = "en_compare.rs"]
mod en_compare;

#[cfg(test)]
mod variable_foil_tests {
    use super::*;
    use crate::project::{Project, VariableFoil};

    #[test]
    fn variable_foil_interpolates_and_rejects_ambiguous_pairs() -> anyhow::Result<()> {
        let mut p = Project::demo()?;
        let foil = VariableFoil {
            pair: [0, 1],
            first_weight: 0.25,
            sd: vec![[0., 6.], [0.5, 2.], [1., 1.]],
        };
        let sd = |a, b| foil.resistance(a, b) * crate::material::DELTA_AIR;
        assert!((sd(1., 0.) - 4.).abs() < 1e-12);
        assert!((sd(0., 1.) - 1.5).abs() < 1e-12);
        assert!((sd(1.1, 1.1) - 1.).abs() < 1e-12);
        p.variable_foils.push(foil.clone());
        assert!(p.validate().is_err());
        p.version = 3;
        p.validate()?;
        p.variable_foils.push(VariableFoil { pair: [1, 0], ..foil });
        assert!(p.validate().is_err());
        p.variable_foils.pop();
        p.variable_foils[0].sd[1][0] = 0.;
        assert!(p.validate().is_err());
        Ok(())
    }

    #[test]
    fn variable_foil_cell_exchange_uses_dry_boundary_cell() -> anyhow::Result<()> {
        let mut p = Project::demo()?;
        p.version = 3;
        p.cell_exchange = true;
        assert!(p.validate().is_err());
        p.boundaries[0].retained = 0.;
        let d = Domain::new(&p, false)?;
        let s = d.faces.iter().find(|f| f.bc == 0).unwrap();
        let a = d.locals(&d.initial(20., 60.))[s.i];
        let l = Load {
            t: 10., rh: 0.8, incident: 0., available: 0., wind_ms: 0.,
            radiation: 42., absorbed_solar: 42., measured_lw: true,
        };
        let node = d.outer(s, a, l);
        let b = &p.boundaries[0];
        let mass = b.beta * (0.8 * saturation(10.) - a.pressure);
        assert!(mass < 0. && (node.mass - mass).abs() < 1e-16);
        let heat = b.h * (10. - a.t) + 42. + mass * (LATENT + CV * a.t);
        assert!((node.heat - heat).abs() < 1e-9);
        Ok(())
    }

    #[test]
    fn variable_foil_flux_matches_constant_sd_and_reverses() -> anyhow::Result<()> {
        let mut p = Project::demo()?;
        p.version = 3;
        p.variable_foils.push(VariableFoil {
            pair: [0, 1],
            first_weight: 0.3,
            sd: vec![[0., 5.], [1., 1.]],
        });
        let d = Domain::new(&p, false)?;
        let edge = *d.edges.iter().find(|e| e.foil.is_some()).unwrap();
        let a = d.locals(&d.initial(20., 80.))[edge.a];
        let b = d.locals(&d.initial(20., 40.))[edge.b];
        let q = d.flux(&edge, a, b);
        let rev = Link { a: edge.b, b: edge.a, da: edge.db, db: edge.da, dz: -edge.dz, ..edge };
        let qr = d.flux(&rev, b, a);
        assert!(q[0] > 0. && (q[0] + qr[0]).abs() < 1e-15);
        let rh = if d.cells[edge.a].material == 0 { 0.52 } else { 0.68 };
        let r = (5. - 4. * rh) / crate::material::DELTA_AIR;
        let fixed = Link { foil: None, contact: [0., r, 1e30], ..edge };
        assert!((d.flux(&fixed, a, b)[0] / q[0] - 1.).abs() < 1e-6);
        Ok(())
    }
}
