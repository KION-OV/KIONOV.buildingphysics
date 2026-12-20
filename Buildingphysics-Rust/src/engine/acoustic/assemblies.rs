//! Octave data resolved at the actual room boundary. Transmission through
//! parallel areas is added in power, never as an arithmetic mean of dB.
use super::{Acoustics, Case, Hit, Room, Surface, alpha, db, ratio};
use crate::library::components::{door, window};
use std::collections::{BTreeMap, BTreeSet};

type Bands = [f64; 7];

pub(super) struct Surfaces {
    walls: Vec<Bands>,
    openings: BTreeMap<u32, Bands>,
    horizontal: [Bands; 2],
    pub absorption: Bands,
}
impl Surfaces {
    pub fn new(c: &Case, room: &Room, zone: usize, a: &Acoustics) -> Self {
        let mut walls = Vec::new();
        let mut openings = BTreeMap::new();
        let mut absorption = [0.; 7];
        for f in &room.sides {
            let first = f
                .other(zone)
                .is_some_and(|j| room.zone.id < c.model.zones[j].id);
            let wall = c
                .wall_part(f)
                .and_then(|s| s.surface(first))
                .unwrap_or(a.absorption);
            walls.push(wall);
            let mut opaque = f.gross;
            for o in &f.openings {
                let id = if o.window() { window(o.id) } else { door(o.id) };
                let pane = c
                    .parts
                    .get(&id)
                    .and_then(|s| s.part.opening_alpha)
                    .unwrap_or_else(|| {
                        if o.window() && f.outside() {
                            std::array::from_fn(|i| alpha(a, Surface::Glass, i))
                        } else {
                            wall
                        }
                    });
                openings.insert(o.id, pane);
                opaque -= o.area;
                for k in 0..7 {
                    absorption[k] += pane[k] * o.area;
                }
            }
            for k in 0..7 {
                absorption[k] += wall[k] * opaque;
            }
        }
        // There are contact areas but no overlap polygons in the Plan model.
        // Match area-weighted loss for both diffuse and specular calculations.
        let mut horizontal = [
            std::array::from_fn(|i| alpha(a, Surface::Floor, i)),
            std::array::from_fn(|i| alpha(a, Surface::Ceiling, i)),
        ];
        let mut seen = BTreeSet::new();
        let mut total = [0.; 2];
        let mut weighted = [[0.; 7]; 2];
        for d in c.model.horizontal.iter().filter(|d| !d.junction) {
            let top = if d.from == zone {
                d.top
            } else if d.to == Some(zone) {
                !d.top
            } else {
                continue;
            };
            let key = c.model.slab_key(d);
            if !seen.insert(key.clone()) {
                continue;
            }
            let ix = top as usize;
            let surface = c
                .parts
                .get(&key)
                .and_then(|s| s.surface(!top && d.to.is_some()))
                .unwrap_or(horizontal[ix]);
            total[ix] += d.area;
            for k in 0..7 {
                weighted[ix][k] += surface[k] * d.area;
            }
        }
        for j in 0..2 {
            let uncovered = (room.zone.area - total[j]).max(0.);
            let area = total[j] + uncovered;
            for k in 0..7 {
                horizontal[j][k] = (weighted[j][k] + uncovered * horizontal[j][k]) / area;
                absorption[k] += room.zone.area * horizontal[j][k];
            }
        }
        Self {
            walls,
            openings,
            horizontal,
            absorption,
        }
    }
    pub fn hit(&self, h: &Hit, i: usize) -> f64 {
        match h.kind {
            Surface::Wall | Surface::Glass => h
                .opening
                .and_then(|id| self.openings.get(&id))
                .unwrap_or_else(|| &self.walls[h.side.unwrap()])[i],
            Surface::Floor => self.horizontal[0][i],
            Surface::Ceiling => self.horizontal[1][i],
        }
    }
}

#[derive(Default)]
struct Parallel {
    area: f64,
    energy: Bands,
    missing: bool,
}
impl Parallel {
    fn add(&mut self, area: f64, spectrum: Option<Bands>) {
        if area <= 0. {
            return;
        }
        self.area += area;
        if let Some(r) = spectrum {
            for i in 0..7 {
                self.energy[i] += area * ratio(-r[i])
            }
        } else {
            self.missing = true;
        }
    }
    fn transmission(&self, i: usize) -> Option<f64> {
        (self.area > 0. && !self.missing).then(|| self.energy[i] / self.area)
    }
}
pub(super) struct Paths {
    facade: Parallel,
    windows: Parallel,
    partition: Parallel,
    pub adjacent: Option<usize>,
    pub above: Option<usize>,
    pub impact: Option<Bands>,
}
impl Paths {
    pub fn new(c: &Case, room: &Room, zone: usize, a: &Acoustics) -> Self {
        let mut facade = Parallel::default();
        let mut windows = Parallel::default();
        let mut adjacent = BTreeMap::<usize, Parallel>::new();
        let generic = a.present[1].then(|| a.partition.map(|v| v + a.lining_db));
        let glazing = a.present[0].then(|| a.glazing.map(|v| v + a.glass_db));
        let outside = match c.active_wall() {
            Some(e) => e.wall.r_db,
            None if c.detached_wall() => None,
            None => generic,
        };
        for f in &room.sides {
            let assigned = c.wall_part(f);
            if f.outside() {
                facade.add(f.opaque, assigned.map_or(outside, |s| s.part.r_db));
                for o in &f.openings {
                    if o.window() {
                        let r = c.parts.get(&window(o.id)).map_or(glazing, |s| s.part.r_db);
                        facade.add(o.area, r);
                        windows.add(o.area, r);
                    } else {
                        // A tested wall spectrum does not rate a door.
                        let fallback = if assigned.is_some() { None } else { outside };
                        facade.add(
                            o.area,
                            c.parts.get(&door(o.id)).map_or(fallback, |e| e.part.r_db),
                        );
                    }
                }
            } else if let Some(j) = f.other(zone) {
                let path = adjacent.entry(j).or_default();
                path.add(f.opaque, assigned.map_or(generic, |s| s.part.r_db));
                for o in &f.openings {
                    let id = if o.window() { window(o.id) } else { door(o.id) };
                    let fallback = if assigned.is_some() { None } else { generic };
                    path.add(o.area, c.parts.get(&id).map_or(fallback, |s| s.part.r_db));
                }
            }
        }
        let (adjacent, partition) = adjacent
            .into_iter()
            .max_by(|a, b| a.1.area.total_cmp(&b.1.area))
            .map_or((None, Parallel::default()), |(j, p)| (Some(j), p));
        // Ln describes a source on a specific floor. Do not combine independent
        // source rooms. Choose the largest shared contact, as for the wall.
        let contact = c
            .model
            .horizontal
            .iter()
            .filter(|d| !d.junction)
            .filter_map(|d| {
                if d.from == zone && d.top {
                    d.to.map(|j| (j, d))
                } else if d.to == Some(zone) && !d.top {
                    Some((d.from, d))
                } else {
                    None
                }
            })
            .max_by(|a, b| a.1.area.total_cmp(&b.1.area));
        let above = contact.map(|(j, _)| j);
        let impact = contact.and_then(|(_, d)| match c.parts.get(&c.model.slab_key(d)) {
            Some(s) => s.part.ln_db,
            None => a.present[2].then(|| a.impact.map(|v| v - a.flooring_db)),
        });
        Self {
            facade,
            windows,
            partition,
            adjacent,
            above,
            impact,
        }
    }
    pub fn external_area(&self) -> f64 {
        self.facade.area
    }
    pub fn glass_area(&self) -> f64 {
        self.windows.area
    }
    pub fn glass_r(&self, i: usize) -> Option<f64> {
        self.windows.transmission(i).map(|t| -db(t))
    }
    pub fn exterior(&self, i: usize) -> Option<f64> {
        self.facade.transmission(i)
    }
    pub fn direct(&self, i: usize) -> Option<f64> {
        self.partition.transmission(i)
    }
    pub fn contact_area(&self) -> f64 {
        self.partition.area
    }
}
