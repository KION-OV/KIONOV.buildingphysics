use crate::material::{Material, library};
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn all_directions()->[bool;3]{[true;3]}
fn default_directions(a:&[bool;3])->bool{*a==[true;3]}

pub const MAX_CELLS: usize = 120_000;
pub const FACE_LABELS: [&str; 6] = [
    "X− · links",
    "X+ · rechts",
    "Y− · unten",
    "Y+ · oben",
    "Z− · vorne",
    "Z+ · hinten",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Sealed,
    Indoor,
    Outdoor,
    Fixed,
}
impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Sealed => "Geschlossen",
            Self::Indoor => "Innen",
            Self::Outdoor => "Außen",
            Self::Fixed => "Festwert",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolarModel {
    #[default]
    Legacy,
    Isotropic,
    HayDavies,
    PerezDriesse,
}
/// Meaning of air temperature and relative humidity in an hour-end file.
/// Rain and radiation keep their interval interpretation in every mode.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
pub enum AirTiming {
    #[default]
    End,
    Mean,
    LimitedMean,
}
fn default_albedo() -> f64 { 0.2 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Boundary {
    pub kind: Kind,
    pub t: f64,
    pub rh: f64,
    pub h: f64,
    pub beta: f64,
    #[serde(default)]
    pub coating_sd_m: f64,
    pub azimuth: f64,
    pub tilt: f64,
    pub exposure: f64,
    pub deposition: f64,
    pub retained: f64,
    pub absorptivity: f64,
    #[serde(default)]
    pub solar: SolarModel,
    #[serde(default="default_albedo")]
    pub albedo: f64,
    #[serde(default)]
    pub emissivity: f64,
    #[serde(default)]
    pub radiant_offset: f64,
    pub weather: bool,
    #[serde(default)]
    pub film_capacity: f64,
    /// Imposed water head in mm above a saturated fixed face. No film mass.
    #[serde(default)]
    pub head_mm:f64,
    #[serde(default)]
    pub wind_h: f64,
    /// Use the rain-intensity dependent drop diameter and terminal velocity.
    #[serde(default)]
    pub intensity_drf: bool,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub rain_panel: Option<crate::weather::panel::Panel>,
    #[serde(default,skip_serializing_if="String::is_empty")]
    pub profile_csv: String,
    #[serde(default)]
    pub profile_timing: AirTiming,
    /// Linear interpolation of preprojected heat gains between hour-end
    /// nodes. h already includes radiative exchange in this mode.
    #[serde(default,skip_serializing_if="std::ops::Not::not")]
    pub equivalent_end: bool,
    #[serde(default,skip_serializing_if="String::is_empty")]
    pub rain_distribution_csv:String,
}
impl Boundary {
    pub fn new(kind: Kind) -> Self {
        let outside = kind == Kind::Outdoor;
        Self {
            kind,
            t: 20.,
            rh: 50.,
            h: if outside { 25. } else { 7.7 },
            beta: if outside { 7.5e-8 } else { 2.5e-8 },
            coating_sd_m:0.,
            azimuth: 270.,
            tilt: 90.,
            exposure: 1.,
            deposition: 0.5,
            retained: 0.7,
            absorptivity: 0.6,
            solar: SolarModel::Legacy,
            albedo: default_albedo(),
            emissivity: 0.,
            radiant_offset: 0.,
            weather: outside,
            film_capacity: 0.,
            head_mm:0.,
            wind_h:0.,
            intensity_drf:false,
            rain_panel:None,
            profile_csv:String::new(),
            profile_timing:AirTiming::End,
            equivalent_end:false,
            rain_distribution_csv:String::new(),
        }
    }
    fn validate(&self) -> Result<()> {
        ensure!(self.rain_distribution_csv.is_empty() || (self.kind==Kind::Outdoor &&
              (self.weather || !self.profile_csv.is_empty())),
              "Regenverteilung benötigt ein aktives Stundenklima am Außenrand.");
        ensure!(
            (-90. ..=90.).contains(&self.t)
                && (0.01..=100.).contains(&self.rh)
                && (0.01..=1000.).contains(&self.h)
                && ((1e-14..=1e-3).contains(&self.beta) || (self.kind==Kind::Indoor && self.beta==0.))
                && (0. ..=360.).contains(&self.azimuth)
                && (0. ..=180.).contains(&self.tilt)
                && (0. ..=10.).contains(&self.exposure)
                && (0. ..=10.).contains(&self.deposition)
                && (0. ..=1.).contains(&self.retained)
                && (0. ..=1.).contains(&self.absorptivity)
                && (0. ..=1.).contains(&self.albedo)
                && (0. ..=1.).contains(&self.emissivity)
                && (0. ..=10.).contains(&self.film_capacity)
                && (self.film_capacity==0. || self.kind==Kind::Outdoor)
                && (0. ..=50.).contains(&self.wind_h)
                && (-80. ..=80.).contains(&self.radiant_offset),
            "Ungültige Randparameter."
        );
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LayerStart {
    pub t: f64,
    pub rh: f64,
    pub kg_m2: Option<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<LayerStart>,
    pub name: String,
    pub material: usize,
    pub mm: f64,
    pub cells: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeatherMode {
    Constant,
    Era5,
    Csv,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Climate {
    pub mode: WeatherMode,
    #[serde(default)]
    pub air_timing: AirTiming,
    pub lat: f64,
    pub lon: f64,
    pub first: String,
    pub last: String,
    pub csv: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csv_text: Option<String>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub csv_range:Option<crate::time_window::Interval>,
    pub constant_t: f64,
    pub constant_rh: f64,
    pub hours: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VariableFoil {
    /// pair[0] is the side with weight first_weight, independent of mesh order.
    pub pair: [usize; 2],
    pub first_weight: f64,
    /// Relative humidity fraction and equivalent air thickness in metres.
    pub sd: Vec<[f64; 2]>,
}

impl VariableFoil {
    pub fn resistance(&self, first: f64, second: f64) -> f64 {
        let rh = (self.first_weight * first + (1. - self.first_weight) * second).clamp(0., 1.);
        let i = self.sd.partition_point(|p| p[0] < rh).max(1);
        let [x, y] = self.sd[i - 1];
        let [u, v] = self.sd[i];
        (y + (rh - x) / (u - x) * (v - y)) / crate::material::DELTA_AIR
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Contact {
    pub pair: [usize; 2],
    pub thermal: f64,
    pub vapor: f64,
    pub liquid: f64,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Physics {
    pub faces: bool,
    pub thermal: bool,
    pub kelvin: bool,
}
impl Physics {
    pub fn coupled() -> Self {
        Self {
            faces: true,
            thermal: true,
            kelvin: true,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Probe {
    /// A right circular cylinder. "size" is the axial length and two
    /// matching diameters. None retains the rectangular/point behaviour.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub cylinder_axis:Option<usize>,
    pub name:String,
    pub xyz:[f64;3],
    #[serde(default)]
    pub size:[f64;3],
    #[serde(default)]
    pub material:Option<usize>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct FluxProbe {
    #[serde(default)]
    pub under_coating:bool,
    pub name:String,
    pub axis:usize,
    pub lo:[f64;3],
    pub hi:[f64;3],
}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct InitialRegion {
    pub lo:[f64;3],
    pub hi:[f64;3],
    #[serde(default)]
    pub material:Option<usize>,
    pub t:f64,
    pub rh:f64,
}
/// Supplemental step limit under driving rain, followed by a fixed
/// redistribution interval. Threshold refers to incident wall rain.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RainTime {
    pub minutes:f64,
    pub threshold_mm:f64,
    pub after_hours:usize,
}
impl Default for RainTime {
    fn default()->Self {Self{minutes:1.,threshold_mm:0.1,after_hours:2}}
}
/// Absolute local tolerances for backward-Euler step doubling. The water and
/// film limits also include the same dimensionless relative allowance.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TimeControl {
    pub temperature_k: f64,
    pub humidity_pp: f64,
    pub water_kg_m3: f64,
    pub film_kg_m2: f64,
    pub water_relative: f64,
}
impl Default for TimeControl {
    fn default() -> Self {
        Self {
            temperature_k: 0.01,
            humidity_pp: 0.05,
            water_kg_m3: 0.005,
            film_kg_m2: 0.0001,
            water_relative: 0.001,
        }
    }
}
/// Hydraulic connection of one air control volume to one of the six
/// climate reservoirs. Positions are in metres in project coordinates.
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirPort {
    pub name:String,
    pub xyz:[f64;3],
    pub boundary:usize,
    pub pressure_pa:f64,
    pub reference_y:f64,
    pub area_mm2:f64,
    pub gap_mm:f64,
    pub length_mm:f64,
    pub zeta:f64,
}
impl AirPort {
    pub fn slit(name:String,xyz:[f64;3],boundary:usize)->Self{
        Self{name,xyz,boundary,pressure_pa:0.,reference_y:0.,area_mm2:100.,gap_mm:1.,length_mm:100.,zeta:1.5}
    }
}
/// Refine a band along the sole selected axis and merge dyadic siblings
/// away from it. The thresholds are gradients across like materials.
#[derive(Clone,Copy,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovingFront {
    /// Optional physical marking box, in metres. Balancing and permanent
    /// refinement are intentionally not clipped by this box.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub region_m:Option<[[f64;3];2]>,
    pub width_mm:f64,
    pub margin_mm:f64,
    pub rh_pp_per_mm:f64,
    pub water_per_mm:f64,
    pub every_steps:usize,
    pub max_cells:usize,
}
impl Default for MovingFront {
    fn default()->Self {
        Self {region_m:None,width_mm:0.25,margin_mm:8.,rh_pp_per_mm:0.5,water_per_mm:1.5,every_steps:2,max_cells:60_000}
    }
}
impl MovingFront {
    pub fn check(&self,p:&Project)->Result<()> {
        ensure!(p.split_dimensions()==1,"Für die wandernde Front genau eine Teilungsrichtung wählen.");
        if let Some([lo,hi])=self.region_m {
            let dim=if p.is_3d{3}else{2};
            ensure!(lo.iter().chain(&hi).all(|x|x.is_finite()) &&
                (0..dim).all(|a|hi[a]>lo[a]+1e-12),"Der Bereich der Frontverfolgung muss auf jeder aktiven Achse eine positive Länge haben.");
            let shape=p.shape();
            ensure!(!shape.contains(&0) && p.cells.iter().enumerate().any(|(i,m)|{
                if m.is_none(){return false}
                let pos=coordinates(shape,i);
                (0..dim).all(|a|pos[a]<shape[a] && p.axes[a][pos[a]+1]>lo[a]+1e-12 && p.axes[a][pos[a]]<hi[a]-1e-12)
            }),"Der Bereich der Frontverfolgung schneidet keine aktive Zelle.");
        }
        ensure!((0.01..=100.).contains(&self.width_mm) &&
            (0.0..=1000.).contains(&self.margin_mm) &&
            (0.00001..=1e5).contains(&self.rh_pp_per_mm) &&
            (0.00001..=1e6).contains(&self.water_per_mm) &&
            (1..=10_000).contains(&self.every_steps) &&
            (1..=MAX_CELLS).contains(&self.max_cells),
            "Ungültige Weite, Vorhaltezone, Steigung oder Zellgrenze der Frontverfolgung.");
        ensure!(p.physics.faces && !p.circulation && !p.mixed_pressure && !p.pore_ice && !p.gap_radiation,
            "Die Frontverfolgung benötigt gekoppelte Flächen ohne Luftspaltströmung, positiven Wasserdruck oder Poreneis.");
        Ok(())
    }
}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Project {
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub moving_front:Option<MovingFront>,
    /// Project water and enthalpy to a common directional face support.
    #[serde(default)]
    pub storage_trace:bool,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub air_ports:Vec<AirPort>,
    /// Resolve gas motion in cavities, with optional sub-grid pressure ports.
    #[serde(default)]
    pub circulation:bool,
    /// Include convective inertia in the quasi-steady gas momentum equation.
    #[serde(default)]
    pub momentum:bool,
    /// Update air velocity, moisture and energy within the same linear system.
    #[serde(default)]
    pub coupled_air:bool,
    /// Explicit paired solid surface radiation through transparent gaps.
    #[serde(default)]
    pub gap_radiation:bool,
    /// Optional maximum relative forcing term for coupled GMRES. 0 keeps 1e-8.
    #[serde(default)]
    pub air_inner_max:f64,
    /// Use the projected part of the last Newton direction as a trial
    /// start for the full, nonlinear flow calculation.
    #[serde(default)]
    pub air_predictor:bool,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub probes:Vec<Probe>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub flux_probes:Vec<FluxProbe>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub regions:Vec<InitialRegion>,
    /// Liquid/ice equilibrium in the material. No surface snow reservoir.
    #[serde(default)]
    pub pore_ice:bool,
    /// Reuse a previous tangent only when its fully nonlinear residual contracts.
    #[serde(default)]
    pub reuse_tangent:bool,
    #[serde(default)]
    pub hydraulic_newton:bool,
    /// Weighted column compensation of discarded block updates in ILU(0).
    #[serde(default)]
    pub ilu_compensation:f64,
    /// Steady liquid subproblem on vertical faces. Explicit opt-in so
    /// published calculations can be reproduced without this closure.
    #[serde(default)]
    pub darcy_vertical:bool,
    /// Signed liquid pressure at full saturation, no artificial storage.
    #[serde(default)]
    pub mixed_pressure:bool,
    /// Two-stage L-stable temporal integration of conserved water and enthalpy.
    #[serde(default)]
    pub sdirk2:bool,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub time_control:Option<TimeControl>,
    /// Independently reconstruct hourly heat storage and external exchanges.
    #[serde(default)]
    pub component_balance:bool,
    #[serde(default)]
    pub physics: Physics,
    #[serde(default)]
    pub zones: Vec<crate::tree::Zone>,
    /// Global mask, applied only inside local zones and their 2:1 buffer.
    #[serde(default="all_directions",skip_serializing_if="default_directions")]
    pub refinement_axes:[bool;3],
    #[serde(default)]
    pub contacts: Vec<Contact>,
    #[serde(default, skip_serializing_if="Vec::is_empty")]
    pub variable_foils: Vec<VariableFoil>,
    /// Comparison mode for dry exchange laws specified at the boundary cell centre.
    #[serde(default, skip_serializing_if="std::ops::Not::not")]
    pub cell_exchange: bool,
    pub version: u32,
    pub name: String,
    pub is_3d: bool,
    pub axes: [Vec<f64>; 3],
    pub cells: Vec<Option<usize>>,
    pub materials: Vec<Material>,
    pub layers: Vec<Layer>,
    pub boundaries: [Boundary; 6],
    pub overrides: BTreeMap<usize, Boundary>,
    pub initial_t: f64,
    pub initial_rh: f64,
    pub gravity: bool,
    pub climate: Climate,
    pub step_minutes: f64,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub rain_time: Option<RainTime>,
    pub output_hours: usize,
    #[serde(default)]
    pub provenance: Vec<String>,
}

pub fn uniform(length: f64, n: usize) -> Vec<f64> {
    (0..=n).map(|i| length * i as f64 / n as f64).collect()
}
pub fn cell_index(shape: [usize; 3], p: [usize; 3]) -> usize {
    p[0] + shape[0] * (p[1] + shape[1] * p[2])
}
pub fn coordinates(shape: [usize; 3], i: usize) -> [usize; 3] {
    [
        i % shape[0],
        i / shape[0] % shape[1],
        i / shape[0] / shape[1],
    ]
}

impl Project {
    pub fn demo() -> Result<Self> {
        let mut p = Self {
            air_ports:vec![],probes:vec![],flux_probes:vec![],regions:vec![],pore_ice:false,reuse_tangent:false,hydraulic_newton:false,ilu_compensation:0.,darcy_vertical:false,mixed_pressure:false,sdirk2:false,time_control:None,component_balance:false,circulation:false,momentum:false,coupled_air:false,gap_radiation:false,air_inner_max:0.,air_predictor:false,
            zones: vec![],
            moving_front:None,
            storage_trace:false,
            refinement_axes:all_directions(),
            contacts: vec![],
            variable_foils: vec![],
            cell_exchange: false,
            version: 2,
            name: "Ziegelwand · unterbrochene Innendämmung".into(),
            is_3d: true,
            axes: [vec![0., 1.], uniform(0.6, 6), uniform(0.48, 4)],
            cells: vec![],
            materials: library()?,
            layers: vec![
                Layer {
                    start: None,
                    name: "Ziegel".into(),
                    material: 0,
                    mm: 300.,
                    cells: 9,
                },
                Layer {
                    start: None,
                    name: "Innendämmung".into(),
                    material: 1,
                    mm: 60.,
                    cells: 3,
                },
            ],
            boundaries: std::array::from_fn(|i| {
                Boundary::new(match i {
                    0 => Kind::Outdoor,
                    1 => Kind::Indoor,
                    _ => Kind::Sealed,
                })
            }),
            overrides: BTreeMap::new(),
            initial_t: 18.,
            initial_rh: 70.,
            gravity: false,
            physics: Physics::coupled(),
            climate: Climate {
                mode: WeatherMode::Era5,
                air_timing:AirTiming::End,
                lat: 46.5,
                lon: 11.35,
                first: "2021-01-01".into(),
                last: "2021-01-07".into(),
                csv: String::new(),
                csv_text: None,
                csv_range: None,
                constant_t: 5.,
                constant_rh: 85.,
                hours: 72,
            },
            step_minutes: 60.,
            rain_time:None,
            output_hours: 3,
            provenance: vec![],
        };
        p.rebuild_layers(0.6, 6, 0.48, 4)?;
        let shape = p.shape();
        for y in 2..4 {
            for x in 9..shape[0] {
                p.cells[cell_index(shape, [x, y, 1])] = Some(0);
            }
        }
        Ok(p)
    }
    pub fn split_dimensions(&self)->usize{
        self.refinement_axes[..if self.is_3d {3} else {2}].iter().filter(|v|**v).count()
    }
    pub fn shape(&self) -> [usize; 3] {
        std::array::from_fn(|i| self.axes[i].len().saturating_sub(1))
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.version == if self.variable_foils.is_empty() && !self.cell_exchange { 2 } else { 3 },
            "Diese Projektversion wird nicht unterstützt."
        );
        for a in &self.axes {
            ensure!(
                a.len() >= 2
                    && a.iter().all(|v| v.is_finite())
                    && a.windows(2).all(|p| p[1] - p[0] >= 0.000009999)
                    && a.last().unwrap() - a[0] <= 100.,
                "Netzknoten müssen aufsteigen (mindestens 0,01 mm pro Zelle, maximal 100 m je Achse)."
            );
        }
        if let Some(q)=self.climate.window(){q.including_warmup()?;}
        if let Some(q)=self.moving_front{q.check(self)?;}
        ensure!(!self.storage_trace||(self.split_dimensions()==1 && self.physics.faces
            && !self.mixed_pressure && !self.pore_ice && !self.circulation && !self.gap_radiation),
            "Die gemeinsame Auswertung am Netzsprung braucht genau eine Teilungsrichtung und gekoppelte Flächen ohne Porendruck, Eis oder Luftspalte.");
        for sensor in &self.probes{sensor.check_shape()?;}
        ensure!((0.0..=1.0).contains(&self.ilu_compensation),"Die ILU-Kompensation muss zwischen 0 und 1 liegen.");
        ensure!((0.0..=0.05).contains(&self.air_inner_max) && (self.air_inner_max==0. || self.coupled_air),
           "Die variable innere Lösetoleranz ist nur mit gekoppelter Luftströmung und bis 0,05 verfügbar.");
        ensure!(!self.air_predictor || self.coupled_air,
            "Die Luftstromvorhersage setzt die gekoppelte Luftiteration voraus.");
        ensure!(!self.coupled_air||self.circulation,"Die gekoppelte Luftiteration erfordert die Luftströmung");
        ensure!(!self.momentum||self.circulation,"Impulstransport erfordert die Luftströmung");
        ensure!(!self.sdirk2 || (self.time_control.is_none() && self.physics.faces && !self.circulation && !self.pore_ice),
            "SDIRK2 braucht gekoppelte Flächen ohne lokale Zeitfehlersteuerung, Luftströmung oder Poreneis.");
        ensure!(!self.mixed_pressure || (self.physics.faces && !self.pore_ice && !self.circulation),
            "Flüssigwasserdruck erfordert gekoppelte Flächen ohne Poreneis und Luftströmung");
        ensure!(!self.darcy_vertical||(self.gravity&&self.physics.faces),
            "Vertikaler Darcy-Fluss erfordert Schwerkraft und gekoppelte Flächen.");
        if !self.air_ports.is_empty(){
            ensure!(self.circulation&&self.gravity&&self.physics.faces,"Luftanschlüsse erfordern Luftströmung, Schwerkraft und gekoppelte Flächen");
            ensure!((2..=128).contains(&self.air_ports.len()),"Mindestens zwei und höchstens 128 Luftanschlüsse erforderlich");
            let mut names=std::collections::BTreeSet::new();
            for a in &self.air_ports {
                ensure!(!a.name.trim().is_empty()&&names.insert(a.name.trim())&&a.xyz.iter().all(|v|v.is_finite())
                    && (-500.0..=500.0).contains(&a.pressure_pa)&&a.reference_y.is_finite()
                    && (a.xyz[1]-a.reference_y).abs()<=100.&&(0.001..=1e6).contains(&a.area_mm2)
                    && (0.01..=100.).contains(&a.gap_mm)&&(0.01..=10000.).contains(&a.length_mm)
                    && (0.0..=1e4).contains(&a.zeta),"Ungültiger Luftanschluss oder doppelter Name · {}",a.name);
                ensure!(a.boundary<6&&matches!(self.boundaries[a.boundary].kind,Kind::Indoor|Kind::Outdoor),
                    "Luftanschluss {} benötigt eine Innen- oder Außenrandbedingung",a.name);
            }
        }
        ensure!(self.split_dimensions()>0,"Mindestens eine aktive Achse für lokale Verfeinerung wählen.");
        let ns = self.shape();
        let size = ns[0]
            .checked_mul(ns[1])
            .and_then(|n| n.checked_mul(ns[2]))
            .unwrap_or(usize::MAX);
        ensure!(
            size <= MAX_CELLS && self.cells.len() == size,
            "Zellzahl und Netzknoten passen nicht zusammen oder Netz zu groß."
        );
        ensure!(
            self.is_3d || ns[2] == 1,
            "Ein 2D-Netz hat eine Einheitsdicke."
        );
        ensure!(
            self.cells.iter().any(Option::is_some)
                && self
                    .cells
                    .iter()
                    .flatten()
                    .all(|&id| id < self.materials.len()),
            "Aktive Zellen oder gültige Materialzuweisungen fehlen."
        );
        ensure!(
            (-65. ..=85.).contains(&self.initial_t)
                && (0.01..=100.).contains(&self.initial_rh)
                && (0.01..=60.).contains(&self.step_minutes)
                && self.output_hours > 0,
            "Ungültige Anfangs- oder Zeitschrittwerte."
        );
        if let Some(q)=self.rain_time{
            ensure!((0.01..=60.).contains(&q.minutes)&&(0. ..=1000.).contains(&q.threshold_mm)&&q.after_hours<=8760,
                "Ungültige Zeitsteuerung bei Schlagregen");
        }
        if let Some(q)=self.time_control {
            ensure!([q.temperature_k,q.humidity_pp,q.water_kg_m3,q.film_kg_m2]
                .into_iter().all(|v|v>0. && v.is_finite())
                && (0.0..=1.0).contains(&q.water_relative),
                "Zeitschrittkontrolle benötigt positive absolute Grenzen und einen relativen Anteil von 0 bis 1.");
        }
        let mut pairs = std::collections::BTreeSet::new();
        for c in &self.contacts {
            let [a, b] = c.pair;
            ensure!(
                a != b
                    && a < self.materials.len()
                    && b < self.materials.len()
                    && pairs.insert((a.min(b), a.max(b)))
                    && [c.thermal, c.vapor, c.liquid]
                        .iter()
                        .all(|v| v.is_finite() && *v >= 0.),
                "Kontaktpaar doppelt oder ungültig"
            );
        }
        for foil in &self.variable_foils {
            let [a, b] = foil.pair;
            ensure!(a != b && a < self.materials.len() && b < self.materials.len()
                && pairs.insert((a.min(b), a.max(b)))
                && (0.0..=1.0).contains(&foil.first_weight)
                && foil.sd.first().is_some_and(|p| p[0] == 0.)
                && foil.sd.last().is_some_and(|p| p[0] == 1.)
                && foil.sd.windows(2).all(|p| p[0][0] < p[1][0])
                && foil.sd.iter().all(|p| p[1].is_finite() && p[1] > 0.),
                "Ungültige oder doppelte variable Dampfbremse");
        }
        for m in &self.materials {
            m.validate()?;
        }
        for b in self.boundaries.iter().chain(self.overrides.values()) {
            b.validate()?;
            if self.cell_exchange && b.kind != Kind::Sealed {
                ensure!(self.physics.faces && self.physics.thermal
                    && matches!(b.kind, Kind::Outdoor | Kind::Indoor)
                    && b.wind_h == 0. && b.film_capacity == 0. && b.coating_sd_m == 0.
                    && b.emissivity == 0. && b.rain_panel.is_none()
                    && (b.kind == Kind::Indoor || b.retained == 0.),
                    "Zellrandvergleich benötigt trockene Übergänge ohne Film oder separate Abstrahlung.");
            }
            if b.equivalent_end {
                let clock = if b.profile_csv.is_empty() { self.climate.air_timing } else { b.profile_timing };
                ensure!(b.kind==Kind::Outdoor && (b.weather || !b.profile_csv.is_empty())
                    && b.h>0. && b.wind_h==0. && b.radiant_offset==0. && clock==AirTiming::End
                    && self.physics.faces && self.physics.thermal,
                    "Äquivalente Strahlung erfordert Außenklima mit Stundenendwerten, konstantem Gesamtübergang und gekoppelter Oberflächenbilanz.");
            }
            if let Some(q)=b.rain_panel{
                q.validate()?;
                ensure!(b.kind==Kind::Outdoor && (b.tilt-90.).abs()<1e-8 && (b.weather||!b.profile_csv.is_empty()),
                    "Das Regenmodell der Fassade setzt einen senkrechten Außenrand mit Wetterreihe voraus.");
            }
            ensure!(b.head_mm==0. || ((0.0..=10000.).contains(&b.head_mm)&&b.kind==Kind::Fixed&&b.rh==100.&& !b.weather&&b.profile_csv.is_empty()&&self.mixed_pressure),
              "Eine Wassersäule erfordert einen konstanten Festwert bei 100 % relativer Feuchte und aktivierten Flüssigwasserdruck. Zulässig sind 0 bis 10.000 mm.");
            ensure!(b.coating_sd_m==0. || (b.kind==Kind::Indoor && b.beta>0. && self.physics.faces &&
                (1e-7..=1e6).contains(&b.coating_sd_m)), "Die sd-Beschichtung benötigt einen gekoppelten Innenrand mit β > 0 und einem sd-Wert von 0,0000001 bis 1.000.000 m.");
        }
        for id in self.overrides.keys() {
            ensure!(
                *id / 6 < size
                    && self.cells[*id / 6].is_some()
                    && self.free(*id / 6, *id % 6)
                    && (self.is_3d || *id % 6 < 4),
                "Randbedingung auf ungültiger oder innerer Fläche."
            );
        }
        Ok(())
    }
    pub fn adjacent(&self, i: usize, face: usize) -> Option<usize> {
        let axis = face / 2;
        let shape = self.shape();
        let mut p = coordinates(shape, i);
        if face % 2 == 0 {
            p[axis] = p[axis].checked_sub(1)?;
        } else {
            p[axis] += 1;
            if p[axis] >= shape[axis] {
                return None;
            }
        }
        Some(cell_index(shape, p))
    }
    pub fn free(&self, i: usize, face: usize) -> bool {
        self.adjacent(i, face)
            .is_none_or(|j| self.cells[j].is_none())
    }
    pub fn cleanup_faces(&mut self) {
        let keys: Vec<_> = self
            .overrides
            .keys()
            .copied()
            .filter(|id| {
                let i = *id / 6;
                i >= self.cells.len() || self.cells[i].is_none() || !self.free(i, *id % 6)
            })
            .collect();
        for key in keys {
            self.overrides.remove(&key);
        }
    }
    // Split existing cells without moving interfaces or changing void masks.
    pub fn refined(&self, a: usize, edge_mm: f64, max_mm: f64) -> Result<Self> {
        self.adapt(a, edge_mm, max_mm, false, None, 5., 2.)
    }
    pub fn adapt(
        &self,
        a: usize,
        edge_mm: f64,
        max_mm: f64,
        interfaces: bool,
        frames: Option<&[crate::solver::Frame]>,
        rh_jump: f64,
        t_jump: f64,
    ) -> Result<Self> {
        ensure!(
            a < if self.is_3d { 3 } else { 2 }
                && edge_mm >= 0.01
                && max_mm >= edge_mm
                && max_mm.is_finite(),
            "Ungültige Zellbreiten"
        );
        let focus = self.focus_planes(a, interfaces, frames, rh_jump, t_jump);
        self.split_planes(a, edge_mm, max_mm, &focus, frames.is_some())
    }
    pub fn all_axes(
        &self,
        edge: f64,
        max: f64,
        interfaces: bool,
        frames: Option<&[crate::solver::Frame]>,
        rh: f64,
        t: f64,
    ) -> Result<Self> {
        ensure!(
            edge >= 0.01 && max >= edge && max.is_finite(),
            "Ungültige Zellbreiten"
        );
        let mut next = self.clone();
        for a in 0..if self.is_3d { 3 } else { 2 } {
            let focus = self.focus_planes(a, interfaces, frames, rh, t);
            next = next.split_planes(a, edge, max, &focus, frames.is_some())?;
        }
        Ok(next)
    }
    fn focus_planes(
        &self,
        a: usize,
        interfaces: bool,
        frames: Option<&[crate::solver::Frame]>,
        rh_jump: f64,
        t_jump: f64,
    ) -> Vec<bool> {
        let old = self.shape();
        let mut focus = vec![false; old[a] + 1];
        focus[0] = true;
        focus[old[a]] = true;
        if interfaces {
            for i in 0..self.cells.len() {
                let Some(j) = self.adjacent(i, 2 * a + 1) else {
                    continue;
                };
                let k = coordinates(old, i)[a] + 1;
                if focus[k] {
                    continue;
                }
                focus[k] = self.cells[i] != self.cells[j]
                    || frames.is_some_and(|s| {
                        s.iter().any(|f| match (f.fields[i], f.fields[j]) {
                            (Some(x), Some(y)) => {
                                (x.rh - y.rh).abs() >= rh_jump || (x.t - y.t).abs() >= t_jump
                            }
                            _ => false,
                        })
                    });
            }
        }
        focus
    }
    fn split_planes(
        &self,
        a: usize,
        edge_mm: f64,
        max_mm: f64,
        focus: &[bool],
        field_used: bool,
    ) -> Result<Self> {
        let old = self.shape();
        let limit = MAX_CELLS / (self.cells.len() / old[a]);
        let mut axis = vec![self.axes[a][0]];
        let mut parents = Vec::new();
        for (i, pair) in self.axes[a].windows(2).enumerate() {
            let (mut l, mut r) = (pair[0], pair[1]);
            let mut end = Vec::new();
            let mut step = edge_mm * 0.001;
            while step < max_mm * 0.001
                && r - l > step * if focus[i] && focus[i + 1] { 3. } else { 1.8 }
                && (focus[i] || focus[i + 1])
            {
                if focus[i] {
                    l += step;
                    axis.push(l);
                }
                if focus[i + 1] {
                    end.push(r);
                    r -= step;
                }
                step *= 1.6;
            }
            let n = (((r - l) * 1000. / max_mm - 1e-10).ceil() as usize).max(1);
            ensure!(
                axis.len() + n + end.len() <= limit + 1,
                "Mehr als 120.000 Zellen. Ausschnitt verkleinern oder größere Zellweite wählen."
            );
            for j in 1..n {
                axis.push(l + (r - l) * j as f64 / n as f64);
            }
            axis.push(r);
            axis.extend(end.into_iter().rev());
            parents.resize(axis.len() - 1, i);
        }
        let note=format!("Netz {} · {} → {} Zellen, Ziel am Rand {} mm, maximal {} mm, {} markierte Ebenen, Feldanalyse {}",["X","Y","Z"][a],old[a],axis.len()-1,edge_mm,max_mm,focus.iter().filter(|v|**v).count(),field_used);
        self.apply_subdivision(a,axis,parents,note)
    }
    fn apply_subdivision(&self,a:usize,axis:Vec<f64>,parents:Vec<usize>,note:String)->Result<Self> {
        let old=self.shape();
        ensure!(parents.len()<=MAX_CELLS/(self.cells.len()/old[a]),"Raster mit neuer Achse größer als 120.000 Zellen.");
        let mut q = self.clone();
        q.axes[a] = axis;
        let new = q.shape();
        q.overrides.clear();
        q.cells.clear();
        for i in 0..new.iter().product() {
            let mut pos = coordinates(new, i);
            let j = pos[a];
            pos[a] = parents[j];
            let k = cell_index(old, pos);
            q.cells.push(self.cells[k]);
            for face in 0..6 {
                if face / 2 == a
                    && (if face % 2 == 0 {
                        j > 0 && parents[j - 1] == parents[j]
                    } else {
                        parents.get(j + 1) == Some(&parents[j])
                    })
                {
                    continue;
                }
                if let Some(b) = self.overrides.get(&(6 * k + face)) {
                    q.overrides.insert(6 * i + face, b.clone());
                }
            }
        }
        if a == 0 && q.layers.iter().map(|l| l.cells).sum::<usize>() == old[0] {
            let mut start = 0;
            for l in &mut q.layers {
                let end = start + l.cells;
                l.cells =
                    parents.partition_point(|&i| i < end) - parents.partition_point(|&i| i < start);
                start = end;
            }
        }
        q.provenance.push(note);
        q.validate()?;
        Ok(q)
    }
    /// Add the actual gauge footprints to the mesh without moving existing
    /// cell boundaries, interfaces, material masks or exposure assignments.
    /// Selected axes are independent of the number of grid dimensions.
    pub fn align_gauges(&self)->Result<Self> {
        self.validate()?;
        ensure!(self.probes.len()<=256 && self.flux_probes.len()<=256,"Zu viele Messstellen");
        let mut p=self.clone();
        for axis in 0..if self.is_3d {3} else {2} {
            if !self.refinement_axes[axis] {continue;}
            let mut list=Vec::new();
            for g in &self.probes {
                let half=0.5*g.size[axis];
                if half>0. {
                    list.extend([g.xyz[axis]-half,g.xyz[axis]+half]);
                }
            }
            for g in &self.flux_probes {list.extend([g.lo[axis],g.hi[axis]]);}
            ensure!(list.iter().all(|v|v.is_finite()),"Ungültige Koordinaten der Messstelle.");
            list.sort_by(f64::total_cmp);
            let old=&p.axes[axis];
            let mut knots=vec![old[0]];
            let mut parents=vec![];
            for (i,pair) in old.windows(2).enumerate() {
                for &x in &list {
                    if x>*knots.last().unwrap()+1e-10 && x<pair[1]-1e-10 {
                        knots.push(x);
                        parents.push(i);
                    }
                }
                knots.push(pair[1]);
                parents.push(i);
                ensure!(parents.len()<=MAX_CELLS,"Messvolumina erzeugen zu viele Zellen.");
            }
            if knots.len()==old.len(){continue;}
            ensure!(knots.windows(2).all(|x|x[1]-x[0]>=0.000009999),
                "Abstand zwischen Messvolumen und Netz unter 0,01 mm. Bitte Lage oder Messgröße prüfen.");
            let msg=format!("{} · {} Netzebenen an Messflächen und Messvolumina ergänzt.",
                ["X","Y","Z"][axis],knots.len()-old.len());
            p=p.apply_subdivision(axis,knots,parents,msg)?;
        }
        crate::tree::Mesh::build(&p)?;
        Ok(p)
    }

    pub fn rebuild_layers(&mut self, height: f64, ny: usize, length: f64, nz: usize) -> Result<()> {
        ensure!(
            !self.layers.is_empty()
                && (0.0001..=100.).contains(&height)
                && (0.0001..=100.).contains(&length)
                && ny > 0
                && nz > 0,
            "Ungültiger Aufbau oder Abmessungen."
        );
        let nz = if self.is_3d { nz } else { 1 };
        let mut axis = vec![0.];
        let mut row = vec![];
        for layer in &self.layers {
            ensure!(
                layer.cells > 0
                    && layer.cells <= MAX_CELLS
                    && layer.material < self.materials.len()
                    && layer.mm.is_finite()
                    && layer.mm >= 0.01 * layer.cells as f64,
                "Ungültige Schicht {}",
                layer.name
            );
            let start = *axis.last().unwrap();
            for cell in 1..=layer.cells {
                axis.push(start + layer.mm / 1000. * cell as f64 / layer.cells as f64);
                row.push(Some(layer.material));
            }
        }
        let count = row
            .len()
            .checked_mul(ny)
            .and_then(|n| n.checked_mul(nz))
            .unwrap_or(usize::MAX);
        if count > MAX_CELLS || *axis.last().unwrap() > 100. {
            bail!("Das Schichtnetz überschreitet das Netzlimit.");
        }
        self.axes = [
            axis,
            uniform(height, ny),
            uniform(if self.is_3d { length } else { 1. }, nz),
        ];
        self.zones.clear();
        self.cells = row.repeat(ny * nz);
        self.overrides.clear();
        Ok(())
    }
    pub fn read(path: &std::path::Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        let json: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
        let mut p = if matches!(json["version"].as_u64(), Some(2 | 3)) {
            serde_json::from_value(json)?
        } else {
            migrate_2d(&json)?
        };
        p.resolve_profiles(path)?;
        p.validate()?;
        Ok(p)
    }
    pub fn resolve_profiles(&mut self,path:&std::path::Path)->Result<()> {
        let root=std::fs::canonicalize(path)?;
        let base=root.parent().ok_or_else(||anyhow::anyhow!("Verzeichnis fehlt"))?;
        let absolute=|s:&mut String|{
            let f=std::path::Path::new(s);
            if !f.as_os_str().is_empty() && f.is_relative(){
                let joined=base.join(f);
                // Windows verbatim absolute paths must not retain literal '..' segments.
                *s=std::fs::canonicalize(&joined).unwrap_or(joined).display().to_string();
            }
        };
        for b in self.boundaries.iter_mut().chain(self.overrides.values_mut()) {
            absolute(&mut b.profile_csv);
            absolute(&mut b.rain_distribution_csv);
        }
        if self.climate.mode==WeatherMode::Csv && self.climate.csv_text.is_none(){
            absolute(&mut self.climate.csv);
        }
        Ok(())
    }
    pub fn save(&self, path: &std::path::Path) -> Result<()> {
        std::fs::write(path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}

fn migrate_2d(saved: &serde_json::Value) -> Result<Project> {
    use serde_json::Value;
    let v = saved.get("project").unwrap_or(saved);
    ensure!(
        v.get("cells").is_some() && v.get("x").is_some() && v.get("y").is_some(),
        "Unbekanntes Projektformat."
    );
    let mut p = Project::demo()?;
    p.name = v["name"]
        .as_str()
        .unwrap_or("Import aus Hygro2D")
        .to_owned();
    p.is_3d = false;
    let x: Vec<f64> = serde_json::from_value(v["x"].clone())?;
    let old_y: Vec<f64> = serde_json::from_value(v["y"].clone())?;
    let y_end = *old_y
        .last()
        .ok_or_else(|| anyhow::anyhow!("Leere Y-Achse"))?;
    let y = old_y.iter().rev().map(|pos| y_end - pos).collect();
    p.axes = [x, y, vec![0., 1.]];
    let mut name_to_id = BTreeMap::from([
        ("brick".to_owned(), 0),
        ("calcium".to_owned(), 1),
        ("plaster".to_owned(), 2),
    ]);
    if let Some(extra) = v["materials"].as_object() {
        for (key, value) in extra {
            let m: Material = serde_json::from_value(value.clone())?;
            if let Some(&i) = name_to_id.get(key) {
                p.materials[i] = m;
            } else {
                name_to_id.insert(key.to_owned(), p.materials.len());
                p.materials.push(m);
            }
        }
    }
    let old_cells: Vec<Vec<Option<String>>> = serde_json::from_value(v["cells"].clone())?;
    let nx = p.shape()[0];
    let ny = p.shape()[1];
    ensure!(
        old_cells.len() == ny && old_cells.iter().all(|row| row.len() == nx),
        "Altes Zellraster passt nicht zur Geometrie."
    );
    p.cells = old_cells
        .iter()
        .rev()
        .flatten()
        .map(|key| {
            key.as_ref()
                .map(|k| {
                    name_to_id
                        .get(k)
                        .copied()
                        .ok_or_else(|| anyhow::anyhow!("Unbekanntes Material {k}"))
                })
                .transpose()
        })
        .collect::<Result<_>>()?;
    let value = |k: &str, default: f64| v[k].as_f64().unwrap_or(default);
    let convert = |kind: &str| -> Result<Boundary> {
        let kind = match kind {
            "inside" => Kind::Indoor,
            "outside" => Kind::Outdoor,
            "sealed" => Kind::Sealed,
            _ => bail!("Unbekannter Hygro2D-Rand {kind}"),
        };
        let mut b = Boundary::new(kind);
        if kind == Kind::Outdoor {
            b.h = value("outside_h", b.h);
            b.beta = value("outside_beta", b.beta);
            b.azimuth = value("azimuth", b.azimuth);
            b.exposure = value("exposure", b.exposure);
            b.deposition = value("deposition", b.deposition);
            b.retained = value("retained", b.retained);
            b.absorptivity = value("absorptivity", b.absorptivity);
        } else if kind == Kind::Indoor {
            b.t = value("inside_t", b.t);
            b.rh = value("inside_rh", b.rh);
            b.h = value("inside_h", b.h);
            b.beta = value("inside_beta", b.beta);
        }
        Ok(b)
    };
    let side = ["left", "right", "bottom", "top"];
    for (i, key) in side.into_iter().enumerate() {
        p.boundaries[i] = convert(v["sides"][key].as_str().unwrap_or("sealed"))?;
    }
    p.overrides.clear();
    if let Some(ranges) = v["face_overrides"].as_object() {
        for (key, value) in ranges {
            let parts = key.split(',').collect::<Vec<_>>();
            ensure!(parts.len() == 3, "Ungültige alte Randzuweisung.");
            let row = parts[0].parse::<usize>()?;
            let col = parts[1].parse::<usize>()?;
            let face = side
                .iter()
                .position(|k| *k == parts[2])
                .ok_or_else(|| anyhow::anyhow!("Unbekannte alte Fläche"))?;
            ensure!(
                row < ny && col < nx,
                "Alte Randzuweisung außerhalb des Rasters."
            );
            let i = (ny - 1 - row) * nx + col;
            p.overrides
                .insert(i * 6 + face, convert(value.as_str().unwrap_or("sealed"))?);
        }
    }
    p.initial_t = value("initial_t", p.initial_t);
    p.initial_rh = value("initial_rh", p.initial_rh);
    p.gravity = v["gravity"].as_bool().unwrap_or(false);
    p.layers.clear();
    p.climate.lat = value("lat", p.climate.lat);
    p.climate.lon = value("lon", p.climate.lon);
    if let Some(date) = v["start"].as_str() {
        p.climate.first = date.to_owned();
    }
    if let Some(date) = v["end"].as_str() {
        p.climate.last = date.to_owned();
    }
    if saved["weather"]["mode"].as_str() == Some("csv") {
        p.climate.mode = WeatherMode::Csv;
        p.climate.csv = saved["weather"]["name"]
            .as_str()
            .unwrap_or("Hygro2D.csv")
            .to_owned();
        p.climate.csv_text = saved["weather"]["text"].as_str().map(str::to_owned);
    }
    p.provenance.push(format!(
        "Aus Hygro2D migriert · {}",
        v.get("name").and_then(Value::as_str).unwrap_or_default()
    ));
    Ok(p)
}
