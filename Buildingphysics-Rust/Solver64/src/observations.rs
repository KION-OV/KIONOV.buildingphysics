//! Physical measurement volumes are independent of snapshot stride and mesh IDs.
use super::*;
use crate::project::{InitialRegion, Probe};
use anyhow::Context;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

type RainCache = Option<std::cell::Cell<Option<(usize,f64)>>>;
type Track=Option<(Arc<Weather>,usize)>;
pub(super) struct Profiles{
    tracks:Vec<Track>, rain:Vec<RainCache>, schedule:rain_distribution::Distribution, first:usize,
}
impl Profiles {
    pub(super) fn distribution(&self)->&rain_distribution::Distribution{&self.schedule}
    #[cfg(test)]
    pub(super) fn open(d: &Domain, w: &Weather) -> Result<Self> {
        Self::open_for(d,w,None)
    }
    pub(super) fn open_for(d:&Domain,w:&Weather,window:Option<&crate::time_window::Interval>)->Result<Self> {
        let first=if let Some(s)=window {s.span(w)?.start}else{0};
        let mut loaded=BTreeMap::new();
        let mut tracks=vec![];
        for bc in &d.conditions {
            let path=&bc.profile_csv;
            if path.is_empty() || bc.kind == Kind::Sealed {
                tracks.push(None);
                continue;
            }
            if !loaded.contains_key(path){
                let track=Weather::from_csv(path,w.lat,w.lon)
                    .with_context(||format!("Flächenklima {path}"))?;
                let start=if let Some(s)=window{
                    s.span(&track).with_context(||format!("Flächenklima {path}"))?.start
                }else{
                    ensure!(
                        track.hours.len() >= w.hours.len()
                            && track.hours.first().map(|x| x.end) == w.hours.first().map(|x| x.end),
                        "Flächenklima {path} stimmt zeitlich nicht mit der Wetterreihe überein."
                    );
                    0
                };
                loaded.insert(path.clone(),(Arc::new(track),start));
            }
            tracks.push(Some(loaded[path].clone()));
        }
        let rain=d.conditions.iter().map(|b|b.rain_panel.map(|_|std::cell::Cell::new(None))).collect();
        Ok(Self{tracks,rain,schedule:rain_distribution::Distribution::open(d)?,first})
    }
    pub(super) fn at(&self, d: &Domain, w: &Weather, index: usize, fraction: f64) -> Vec<Load> {
        self.tracks
            .iter()
            .zip(&d.conditions)
            .zip(&self.rain)
            .map(|((profile, b),cache)| {
                let (track,pos,clock)=match profile{
                    Some((p,start))=>(p.as_ref(),index-self.first+start,b.profile_timing),
                    None=>(w,index,d.air_timing)
                };
                let mut h=air_clock::sample(track,pos,fraction,clock);
                if let Some(slot)=cache && h.wdr_mm.is_none() {
                    let rain=if let Some((i,amount))=slot.get() && i==index {
                        amount
                    } else {
                        let amount=weather::facade_rain(b,h.wind_ms,h.wind_from_deg,h.rain_mm,3600.);
                        slot.set(Some((index,amount)));
                        amount
                    };
                    h.wdr_mm=Some(rain);
                }
                let mut load = weather::load(b, Some(h), w.lat, w.lon);
                if b.equivalent_end {
                    // Compute solar position and sky correction at each source
                    // record before interpolation. Keep vapour tied to real air
                    // and rain to its original accumulation interval.
                    let node = |i| weather::load(b, Some(track.hours[i]), w.lat, w.lon);
                    let a = node(pos.saturating_sub(1));
                    let z = node(pos);
                    load.radiation = a.radiation + fraction * (z.radiation - a.radiation);
                    load.absorbed_solar = a.absorbed_solar + fraction * (z.absorbed_solar - a.absorbed_solar);
                    // The specified total h already includes surface emission.
                    load.measured_lw = true;
                }
                load
            })
            .collect()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reading {
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub liquid_pressure:Option<saturated::Pressure>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub pressure_interval:Option<saturated::Interval>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub circulation: Option<circulation::Summary>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub air_flows: Vec<circulation::PortFlow>,
    pub end: DateTime<Utc>,
    /// Project order, [°C, RH percent, total water kg/m³].
    pub values: Vec<[f64; 3]>,
    /// Cumulative kg/m² and J/m² along each probe's positive normal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flux_integrals: Vec<[f64; 2]>,
    /// Area mean of an actual material/ambient or continuous interface
    /// node at the end of the last committed load, in °C and % RH.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub face_states: Vec<Option<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components: Option<Box<energy_ledger::Snapshot>>,
    pub water_kg: f64,
    #[serde(default)]
    pub ice_kg: f64,
    #[serde(default)]
    pub enthalpy_j: f64,
    pub film_kg: f64,
    pub incident_kg: f64,
    #[serde(default)]
    pub absorption_kg: f64,
    #[serde(default)]
    pub liquid_out_kg: f64,
    #[serde(default)]
    pub vapor_in_kg: f64,
    #[serde(default)]
    pub vapor_out_kg: f64,
    #[serde(default)]
    pub heat_in_j: f64,
    #[serde(default)]
    pub fixed_exchange_kg: f64,
    #[serde(default)]
    pub film_energy_j: f64,
    pub runoff_kg: f64,
    pub vapor_net_kg: f64,
    pub mass_defect_kg: f64,
    pub heat_defect_j: f64,
}
pub(super) struct Gauges(pub(super) Vec<Vec<(usize, f64)>>);
impl Outcome {
    pub fn check_observations(&self) -> Result<()> {
        self.check_moving_mesh()?;
        let n=self.project.climate.window().map_or(0,|v|v.warmup_hours);
        ensure!(self.warmup.is_some()==(n>0),"Vorlauf und Projekt stimmen nicht überein.");
        if let Some(w)=&self.warmup{
            let times=self.project.climate.window().unwrap().dates()?;
            ensure!(w.hours==n && w.until==times.0 && w.until-w.from==Duration::try_hours(i64::try_from(n)?).context("Ungültiger Vorlauf")? &&
                self.frames.first().is_some_and(|f| f.time==w.until && f.water_kg==w.final_water_kg) &&
                self.readings.first().is_none_or(|a| a.film_kg==w.final_film_kg && a.film_energy_j==w.final_film_j &&
                    a.water_kg==w.final_water_kg && a.enthalpy_j==w.final_enthalpy_j),
                "Anfangszustand passt nicht zum Vorlauf.");
        }
        if self.readings.is_empty() {
            ensure!(
                self.project.probes.is_empty()
                    && self.project.flux_probes.is_empty()
                    && !self.project.component_balance
                    && !self.project.circulation && !self.project.mixed_pressure,
                "Zeitreihe der Messstellen fehlt."
            );
            return Ok(());
        }
        ensure!(
            self.weather_hours.checked_add(1) == Some(self.readings.len())
                && self.project.flux_probes.iter().all(|f| f.axis < 3)
                && self.frames.first().map(|x| x.time) == self.readings.first().map(|x| x.end)
                && self.frames.last().map(|x| x.time) == self.readings.last().map(|x| x.end)
                && self.readings.iter().all(|r| r.components.is_some()
                    == self.project.component_balance
                    && r.values.len() == self.project.probes.len()
                    && r.flux_integrals.len() == self.project.flux_probes.len()
                    && saturated::valid(&self.project,r)
                    && r.circulation.is_some() == self.project.circulation
                    && r.air_flows.len() == self.project.air_ports.len()
                    && r.air_flows
                        .iter()
                        .zip(&self.project.air_ports)
                        .all(|(q, p)| q.boundary == p.boundary
                            && q.boundary < 6
                            && [
                                q.inlet_m3_s,
                                q.vapor_in_kg_s,
                                q.dry_air_heat_w,
                                q.vapor_heat_w,
                                q.upstream_t_c,
                                q.pressure_loss_pa
                            ]
                            .iter()
                            .all(|x| x.is_finite()))
                    && (r.face_states.is_empty() || r.face_states.len() == r.flux_integrals.len())
                    && r.face_states
                        .iter()
                        .flatten()
                        .flatten()
                        .all(|v| v.is_finite())
                    && r.flux_integrals.iter().flatten().all(|v| v.is_finite())
                    && r.values.iter().flatten().all(|v| v.is_finite()))
                && self
                    .readings
                    .windows(2)
                    .all(|p| p[1].end - p[0].end == Duration::hours(1)),
            "Zeitachse, Anzahl oder Werte der Messstellen widersprechen dem Projekt."
        );
        Ok(())
    }
    pub fn air_csv(&self, path: &std::path::Path) -> Result<()> {
        ensure!(!self.project.air_ports.is_empty(), "Keine Luftanschlüsse");
        let mut out = csv::Writer::from_path(path)?;
        out.write_record([
            "utc",
            "port",
            "boundary_index",
            "instant_inlet_m3_s",
            "vapor_in_kg_s",
            "dry_air_heat_in_W",
            "vapor_heat_in_W",
            "T_upstream_C",
            "pressure_drop_in_Pa",
        ])?;
        for r in &self.readings {
            ensure!(
                r.air_flows.len() == self.project.air_ports.len(),
                "Fehlende Luftströme"
            );
            for (a, q) in self.project.air_ports.iter().zip(&r.air_flows) {
                let mut name = a.name.clone();
                if name.trim_start().starts_with(['=', '+', '-', '@']) {
                    name.insert(0, '\'');
                }
                out.serialize((
                    r.end.to_rfc3339(),
                    name,
                    q.boundary,
                    q.inlet_m3_s,
                    q.vapor_in_kg_s,
                    q.dry_air_heat_w,
                    q.vapor_heat_w,
                    q.upstream_t_c,
                    q.pressure_loss_pa,
                ))?;
            }
        }
        out.flush()?;
        Ok(())
    }
    pub fn gauge_csv(&self, path: &std::path::Path) -> Result<()> {
        let mut writer = csv::Writer::from_path(path)?;
        let cylinder=self.project.probes.iter().any(|q|q.cylinder_axis.is_some());
        let mut columns=vec!["utc", "probe", "T_C", "RH_pct", "water_kg_m3"];
        if cylinder{columns.push("water_dry_mass_pct");}
        writer.write_record(columns)?;
        for r in &self.readings {
            ensure!(
                r.values.len() == self.project.probes.len(),
                "Ungültige Messreihe"
            );
            let t = r.end.to_rfc3339();
            for (p, y) in self.project.probes.iter().zip(&r.values) {
                let mut name = p.name.clone();
                if name.trim_start().starts_with(['=', '+', '-', '@']) {
                    name.insert(0, '\'');
                }
                if cylinder{
                    writer.serialize((&t,name,y[0],y[1],y[2],p.moisture_dry_pct(&self.project,y[2])))?;
                }else{writer.serialize((&t, name, y[0], y[1], y[2]))?;}
            }
        }
        writer.flush()?;
        Ok(())
    }
}
impl Domain {
    pub(super) fn spatial_start(&self, regions: &[InitialRegion], state: &mut [f64]) -> Result<()> {
        if regions.is_empty() {
            return Ok(());
        }
        let mut seen = vec![false; self.cells.len()];
        for z in regions {
            let mut used = false;
            ensure!(
                (-65. ..=85.).contains(&z.t)
                    && (0.01..=100.).contains(&z.rh)
                    && (0..3)
                        .all(|a| z.lo[a].is_finite() && z.hi[a].is_finite() && z.lo[a] < z.hi[a]),
                "Lokaler Startwert oder Bereich ungültig"
            );
            for (i, l) in self.leaves.iter().enumerate() {
                if z.material.is_some_and(|id| self.cells[i].material != id) {
                    continue;
                }
                if !(0..3).all(|a| (z.lo[a]..z.hi[a]).contains(&((l.lo[a] + l.hi[a]) * 0.5))) {
                    continue;
                }
                ensure!(
                    !seen[i],
                    "Lokale Anfangszustände überlappen sich in Zelle {i}"
                );
                seen[i] = true;
                used = true;
                let w = self.initial_water(i, z.t, z.rh * 0.01);
                state[2 * i] = w;
                state[2 * i + 1] = self.state_energy(i, z.t, w);
            }
            ensure!(used, "Lokaler Anfangszustand umfasst keine passende Zelle.");
        }
        self.reset_history(state);
        Ok(())
    }
    pub(super) fn observe(&self, state: &[f64], i: usize) -> [f64; 3] {
        let y = &state[2 * i..2 * i + 2];
        let m = &self.materials[self.cells[i].material];
        let t = self.temperature(i, y);
        let mut w = self.partition(i, y[0], 0.).0.clamp(m.dry, m.wet);
        if self.freezing {
            w = self.unfrozen(i, t, w);
        }
        let rh = 100. * (-self.physical_suction(i, t, w) / self.kelvin(t)).exp();
        [t, rh, self.water(i,y[0])]
    }
}
impl Gauges {
    pub(super) fn prepare(d: &Domain, probes: &[Probe]) -> Result<Self> {
        Self::from_cells(probes,&d.leaves,|i|d.cells[i].material)
    }
    pub(super) fn from_cells(probes:&[Probe],leaves:&[crate::tree::Leaf],material:impl Fn(usize)->usize)->Result<Self>{
        ensure!(probes.len() <= 256, "Maximal 256 Messvolumina");
        let mut names = BTreeSet::new();
        let mut all = vec![];
        for p in probes {
            p.check_shape()?;
            ensure!(
                !p.name.trim().is_empty()
                    && names.insert(p.name.trim())
                    && p.xyz.iter().all(|v| v.is_finite())
                    && p.size.iter().all(|v| v.is_finite() && *v >= 0.),
                "Doppelte oder ungültige Messstelle {}",
                p.name
            );
            let mut weights = vec![];
            let mut total = 0.;
            for (i, l) in leaves.iter().enumerate() {
                if p.material.is_some_and(|m| m != material(i)) {
                    continue;
                }
                if let Some(hit)=p.hit(l.lo,l.hi) {
                    total+=hit.measure;
                    weights.push((i,hit.measure));
                }
            }
            if p.cylinder_axis.is_some(){
                let fraction=total/p.full_measure();
                ensure!((fraction-1.).abs()<1.0e-7,"Bohrkern {} liegt nur zu {:.4} % im gewählten Material und Bauteil",p.name,fraction*100.);
            }
            ensure!(total > 0., "Messstelle {} ohne passendes Material", p.name);
            for w in &mut weights {
                w.1 /= total;
            }
            all.push(weights);
        }
        Ok(Self(all))
    }
    pub(super) fn record(
        &self,
        d: &Domain,
        state: &[f64],
        start: [f64; 2],
        b: &Balance,
        time: DateTime<Utc>,
        port_loads: &[Load],
        out: &mut Vec<Reading>,
    ) -> Result<()> {
        if self.0.is_empty()
            && d.flux_meters.is_empty()
            && d.energy_ledger.is_none()
            && d.cavity.is_none() && !d.mixed_pressure
        {
            return Ok(());
        }
        let values = self
            .0
            .iter()
            .map(|weights| {
                let mut sum = [0.; 3];
                for &(i, weight) in weights {
                    for (s, x) in sum.iter_mut().zip(d.observe(state, i)) {
                        *s += x * weight;
                    }
                }
                sum
            })
            .collect();
        let total = d.totals(state);
        let ice_kg = if d.freezing {
            d.cells
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let w = state[2 * i];
                    let t = d.temperature(i, &state[2 * i..2 * i + 2]);
                    c.volume * (w - d.unfrozen(i, t, w))
                })
                .sum()
        } else {
            0.
        };
        let (circulation, air_flows) = if let Some(cavity) = &d.cavity {
            let field = d.locals(state);
            let summary = cavity.summary_at(d, &field, port_loads);
            ensure!(
                summary.work_error_w.is_finite() && summary.dissipation_w.is_finite(),
                "Luftströmung am Zeitstempel {time} nicht konvergiert"
            );
            (Some(summary), cavity.air_flows(&field, port_loads))
        } else {
            (None, vec![])
        };
        let film=d.film_inventory();
        out.push(Reading {
            circulation,
            air_flows,
            components: d.heat_inventory(state),
            liquid_pressure:d.pressure_record(state),
            pressure_interval:d.mixed_pressure.then_some(b.interval),
            flux_integrals: d.flux_values(),
            face_states: d.face_states(),
            end: time,
            values,
            ice_kg,
            enthalpy_j: total[1] * MEGA,
            water_kg: total[0],
            film_kg: film[0],
            incident_kg: b.rain_incident,
            runoff_kg: b.runoff,
            vapor_net_kg: b.vapor_in - b.vapor_out,
            absorption_kg: b.rain_in,
            liquid_out_kg: b.condensate_out,
            vapor_in_kg: b.vapor_in,
            vapor_out_kg: b.vapor_out,
            fixed_exchange_kg: b.fixed_exchange_kg,
            heat_in_j: b.heat_mj * MEGA,
            film_energy_j: film[1],
            mass_defect_kg: total[0] - start[0] - b.mass,
            heat_defect_j: (total[1] - start[1] - b.heat_mj) * MEGA,
        });
        Ok(())
    }
}
/// Report both the intended support and the discretization's effective
/// support. A zero centroid error alone does not imply a well resolved gauge.
pub fn input_audit(p:&Project,w:&Weather)->Result<serde_json::Value>{
    let span=p.climate.span(w)?;
    let d=Domain::new(p,false)?;
    let state=d.from_layers(p)?;
    let g=Gauges::prepare(&d,&p.probes)?;
    let inputs=p.climate.inputs()?;
    let profiles=Profiles::open_for(&d,w,inputs.as_ref())?;
    let n=p.climate.window().map_or(0,|v|v.warmup_hours);
    let t0=w.hours[span.start].end-Duration::hours(1);
    let t1=w.hours[span.end-1].end;
    let loads=profiles.at(&d,w,span.start,0.);
    g.record(&d,&state,d.totals(&state),&Balance::default(),t0,&loads,&mut Vec::new())?;
    let last=profiles.at(&d,w,span.end-1,1.);
    ensure!(loads.iter().chain(&last).all(|x|x.t.is_finite()&&x.rh.is_finite()
        && x.incident.is_finite()&&x.radiation.is_finite()),"Randwerte im Zeitfenster ungültig");
    let rows=&w.hours[span.clone()];
    let mut audit=describe_mesh(p,&d,&g)?;
    audit["weather"]=serde_json::json!({"warmup_hours":n,"initial_utc":w.hours[span.start-n].end-Duration::hours(1),"from":t0,"until":t1,"hours":rows.len(),
        "source_hours":w.hours.len(),"direct_rain_hours":rows.iter().filter(|h|h.wdr_mm.is_some()).count(),
        "horizontal_mm":rows.iter().map(|h|h.rain_mm).sum::<f64>(),
        "profiles":profiles.tracks.iter().filter_map(|x|x.as_ref().map(|z|&z.0.source)).collect::<BTreeSet<_>>().len()});
    Ok(audit)
}
pub fn mesh_audit(p:&Project)->Result<serde_json::Value>{
    let d=Domain::new(p,false)?;
    let g=Gauges::prepare(&d,&p.probes)?;
    describe_mesh(p,&d,&g)
}
fn describe_mesh(p:&Project,d:&Domain,g:&Gauges)->Result<serde_json::Value>{
    use serde_json::json;
    let mut list = Vec::new();
    let dim = if p.is_3d { 3 } else { 2 };
    let mut levels = [0_usize; 9];
    let mut widths = [f64::INFINITY; 3];
    let mut active = 0.;
    for l in &d.leaves {
        active += l.volume();
        levels[l.level as usize] += 1;
        for (i, width) in widths.iter_mut().enumerate() {
            *width = width.min(1000. * l.width(i));
        }
    }
    for (q, weights) in p.probes.iter().zip(&g.0) {
        let mut centroid = [0.; 3];
        let mut overlap = [0.; 3];
        let mut volume = 0.;
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let mut max_width = [0.0_f64; 3];
        for &(j, w) in weights {
            let l = d.leaves[j];
            let hit=q.hit(l.lo,l.hi).expect("a prepared gauge has positive overlap");
            let measure=hit.measure/q.full_measure();
            for k in 0..3 {
                centroid[k] += (l.hi[k] + l.lo[k]) * 0.5 * w;
                lo[k] = lo[k].min(l.lo[k]);
                hi[k] = hi[k].max(l.hi[k]);
                max_width[k] = max_width[k].max(l.width(k) * 1000.);
                overlap[k] += w * hit.centre[k];
            }
            volume += measure;
        }
        let offset: [f64; 3] = std::array::from_fn(|k| (centroid[k] - q.xyz[k]) * 1000.);
        let spread: [f64; 3] = std::array::from_fn(|k| 1000. * (hi[k] - lo[k]));
        let width_resolved =
            (0..dim).all(|k| q.size[k] > 0. && spread[k] <= q.size[k] * 1000. + 1e-7);
        list.push(json!({"name":q.name,"size_mm":q.size.map(|v|1000.*v),
            "resolution":super::mesh_resolution::resolution(d,q,weights),
            "cells":weights.len(),"effective_width_mm":spread,"maximum_cell_mm":max_width,
            "covered_fraction":volume,"centroid_error_mm":offset,
            "overlap_centroid_mm":overlap.map(|v|1000.*v),
            "cylinder_axis":q.cylinder_axis,"bounding_box_aligned":width_resolved,
            "volume_m3":q.size.iter().all(|v|*v>0.).then(||q.full_measure()*volume),
            "volume_aligned":q.cylinder_axis.is_none() && width_resolved && (volume-1.).abs()<1e-7}));
    }
    Ok(
        json!({"dimension":dim,"base_cells":p.cells.iter().flatten().count(),
        "active_cells":d.cells.len(),"levels":levels,"split_axes":p.refinement_axes,"material_volume_m3":active,
        "outdoor_area_m2":d.outdoor_area,"min_cell_mm":widths,"probes":list,
        "flux_probes":p.flux_probes,"nonconforming_subfaces":d.patches.iter().flatten().count()}),
    )
}

#[test]
fn sensor_alignment_keeps_materials_and_boundary_area() -> Result<()> {
    let mut p = Project::demo()?;
    p.layers.clear();
    p.is_3d = true;
    p.axes = [
        vec![0., 0.030, 0.054, 0.085, 0.10],
        vec![0., 1.],
        vec![0., 1.],
    ];
    p.cells = vec![Some(0), Some(0), Some(0), Some(1)];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.overrides.insert(0, Boundary::new(Kind::Outdoor));
    p.probes = vec![Probe {
        cylinder_axis:None,
        name: "P1".into(),
        material: Some(0),
        xyz: [0.054, 0.5, 0.5],
        size: [0.015, 0.01, 0.01],
    }];
    let old = mesh_audit(&p)?;
    let q = p.align_gauges()?;
    let new = mesh_audit(&q)?;
    assert_eq!(old["probes"][0]["volume_aligned"], false);
    assert_eq!(new["probes"][0]["volume_aligned"], true);
    assert_eq!(q.shape(), [6, 3, 3]);
    assert_eq!(q.align_gauges()?.axes, q.axes);
    assert_eq!(q.overrides.len(), 9);
    assert_eq!(q.cells.iter().filter(|v| **v == Some(1)).count(), 9);
    assert!((new["outdoor_area_m2"].as_f64().unwrap() - 1.).abs() < 1e-12);
    Ok(())
}

#[test]
fn gauge_volume_and_material_indices() -> Result<()> {
    let mut p = Project::demo()?;
    p.is_3d = false;
    p.layers.clear();
    p.axes = [vec![0., 0.1, 0.3], vec![0., 1.], vec![0., 1.]];
    p.cells = vec![Some(0), Some(1)];
    p.regions = vec![InitialRegion {
        lo: [0.; 3],
        hi: [0.3, 1., 1.],
        material: Some(1),
        t: 30.,
        rh: 60.,
    }];
    p.initial_t = 15.;
    let d = Domain::new(&p, false)?;
    let y = d.from_layers(&p)?;
    let mut g = Probe {
        cylinder_axis:None,
        name: "A".into(),
        xyz: [0.15, 0.5, 0.5],
        size: [0.3, 0., 0.],
        material: None,
    };
    let gauges = Gauges::prepare(&d, &[g.clone()])?;
    let t: f64 = gauges.0[0]
        .iter()
        .map(|&(i, w)| d.observe(&y, i)[0] * w)
        .sum();
    assert!((t - 25.).abs() < 1e-8);
    g.material = Some(2);
    assert!(Gauges::prepare(&d, &[g]).is_err());
    Ok(())
}

#[test]
fn pore_ice_has_enthalpy_and_no_source_in_a_sealed_cell() -> Result<()> {
    let mut p = Project::demo()?;
    p.is_3d = false;
    p.gravity = false;
    p.layers.clear();
    p.materials.truncate(1);
    p.axes = [vec![0., 0.1], vec![0., 1.], vec![0., 1.]];
    p.cells = vec![Some(0)];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.pore_ice = true;
    p.probes = vec![Probe {
        cylinder_axis:None,
        name: "A".into(),
        xyz: [0.05, 0.5, 0.5],
        size: [0.; 3],
        material: None,
    }];
    let d = Domain::new(&p, false)?;
    let m = &d.materials[0];
    let w = 0.98 * m.wet;
    let t = -7.;
    let heat = d.state_energy(0, t, w);
    let mut state = vec![w, heat];
    let initial = d.totals(&state);
    let gauges = Gauges::prepare(&d, &p.probes)?;
    let mut trace = vec![];
    let mut flux = Balance::default();
    d.advance(&mut state, &d.loads(None, 0., 0.), 3600., &mut flux)?;
    gauges.record(
        &d,
        &state,
        initial,
        &flux,
        DateTime::UNIX_EPOCH,
        &[],
        &mut trace,
    )?;
    let row = &trace[0];
    let ice = w - d.unfrozen(0, t, w);
    assert!(ice > 0. && ice < w && (row.ice_kg - 0.1 * ice).abs() < 1e-8);
    assert!((row.values[0][0] - t).abs() < 1e-9);
    assert!(row.mass_defect_kg.abs() < 1e-10 && row.heat_defect_j.abs() < 1e-6);
    let sensible = (m.spec.density * m.spec.heat_capacity + 4180. * w) * t;
    assert!(row.enthalpy_j < 0.1 * sensible && row.water_kg > row.ice_kg);
    p.physics.kelvin = false;
    assert!(Domain::new(&p, false).is_err());
    Ok(())
}

#[test]
fn cached_tangent_is_checked_across_a_rain_switch_and_step_change() -> Result<()> {
    let mut p = Project::demo()?;
    p.is_3d = false;
    p.gravity = false;
    p.layers.clear();
    p.materials.truncate(1);
    p.axes = [
        crate::project::uniform(0.1, 24),
        crate::project::uniform(0.2, 4),
        vec![0., 1.],
    ];
    p.cells = vec![Some(0); 96];
    p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
    p.boundaries[0] = Boundary::new(Kind::Outdoor);
    p.boundaries[0].film_capacity = 0.06;
    p.boundaries[1] = Boundary::new(Kind::Indoor);
    let a = Domain::new(&p, false)?;
    p.reuse_tangent = true;
    let b = Domain::new(&p, false)?;
    let (mut va, mut vb) = (a.initial(18., 65.), b.initial(18., 65.));
    let mut fa = Balance::default();
    let mut fb = Balance::default();
    let mut cached = false;
    let mut loads = a.loads(None, 0., 0.);
    for i in 0..15 {
        loads[0].t = if i < 8 { 10. } else { 22. };
        loads[0].incident = if (4..8).contains(&i) { 0.0002 } else { 0. };
        loads[0].available = 0.7 * loads[0].incident;
        let dt = if i < 9 { 600. } else { 300. };
        a.advance(&mut va, &loads, dt, &mut fa)?;
        b.advance(&mut vb, &loads, dt, &mut fb)?;
        cached |= b.previous_tangent.as_ref().unwrap().borrow().is_some();
        for (x, y) in a.fields(&va).into_iter().zip(b.fields(&vb)) {
            assert!((x.1.t - y.1.t).abs() < 1e-5 && (x.1.rh - y.1.rh).abs() < 1e-4);
        }
    }
    assert!(cached && (fa.mass - fb.mass).abs() < 1e-7 && (fa.heat_mj - fb.heat_mj).abs() < 1e-6);
    Ok(())
}
