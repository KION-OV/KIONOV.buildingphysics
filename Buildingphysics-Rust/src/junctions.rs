//! Line inventory is rebuilt from the case. Never consume a cached Plan result.
use crate::{
    library::joints::{Graph, Kind, Line},
    model::*,
    store::fingerprint,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct Rule {
    pub psi: f64,
    pub source: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Schedule {
    pub active: bool,
    pub values: BTreeMap<String, Rule>,
}
impl Schedule {
    pub fn empty(&self) -> bool {
        !self.active && self.values.is_empty()
    }
    pub fn check(&self) -> Result<()> {
        ensure!(
            self.values.len() <= 20000
                && self.values.iter().all(|(k, r)| k.len() == 64
                    && k.bytes().all(|b| b.is_ascii_hexdigit())
                    && r.source.len() <= 1000
                    && !r.source.chars().any(char::is_control)
                    && !r.source.trim().is_empty()
                    && (-5.0..=100.).contains(&r.psi)),
            "ψ · Quelle prüfen / verifica fonte"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Inventory {
    pub graph: Graph,
    pub keys: Vec<String>,
    pub open: usize,
    pub known_h: f64,
    pub air: Vec<f64>,
    pub soil: Vec<f64>,
}
/// Vertical cut through the middle of a roof edge, perpendicular to the wall.
/// x is measured inward from the wall axis. A gable projects to a horizontal
/// line in this plane but the apparent thickness still increases by 1/cos.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RoofCut {
    pub pitch: f64,
    pub depth: f64,
    offset: f64,
    rate: f64,
}
impl RoofCut {
    pub fn level(self, x: f64) -> f64 {
        self.pitch.to_radians().tan() * (self.offset.abs() - (self.offset + x * self.rate).abs())
    }
    pub fn ridge(self) -> Option<f64> {
        (self.rate.abs() > 1e-8).then(|| -self.offset / self.rate)
    }
    pub fn gradient(self) -> f64 {
        -self.pitch.to_radians().tan() * self.rate * self.offset.signum()
    }
}
impl Inventory {
    pub fn complete(&self) -> bool {
        self.open == 0 && !self.graph.lines.is_empty() && self.graph.issues.is_empty()
    }
}
impl Case {
    pub(crate) fn roof_cut(&self, l: &Line) -> Option<RoofCut> {
        if l.kind != Kind::Roof {
            return None;
        }
        let body = self.model.shell.roof(l.floor)?;
        let wall = l.parts.first()?.strip_prefix("W-")?.parse::<u32>().ok()?;
        let f = self
            .model
            .faces
            .iter()
            .find(|f| f.wall == wall && l.zones.first() == Some(&f.from))?;
        let inward = -f.outward.v().try_normalize()?;
        let n = glam::DVec2::from_array(body.normal);
        let mid = glam::DVec2::new(l.a[0] + l.b[0], l.a[1] + l.b[1]) * 0.5;
        let offset = mid.dot(n) - body.ridge;
        if !offset.is_finite() || (n.length() - 1.).abs() > 1e-6 || body.pitch.abs() >= 89. {
            return None;
        }
        Some(RoofCut {
            pitch: body.pitch,
            depth: body.depth,
            offset,
            rate: n.dot(inward),
        })
    }
    pub fn buried(&self, l: &Line) -> bool {
        l.kind == Kind::Ground
            || l.parts.iter().any(|k| {
                k.strip_prefix("W-")
                    .and_then(|s| s.parse::<u32>().ok())
                    .is_some_and(|id| self.model.shell.boundary.buried.contains(&id))
            })
    }
    pub fn junctions(&self) -> Inventory {
        self.junctions_for(self.kh_static.as_ref())
    }
    pub(crate) fn junctions_for(&self, cfg: Option<&crate::klimahaus::static137::Settings>) -> Inventory {
        let cladding = crate::klimahaus::static137::cladding::Placements::new(self, cfg);
        let mut graph = crate::joint_geometry!(&self.model, |o: &Opening| o.window())
            .scan(&self.model.shell, &self.parts);
        if self.model.stale || !self.model.gaps.is_empty() {
            graph.issues.push("Plan prüfen / Verificare pianta".into());
        }
        let mut keys = Vec::new();
        let mut known_h = 0.;
        let mut open = 0;
        let mut air = vec![0.; self.model.zones.len()];
        let mut soil = air.clone();
        let base = fingerprint(&(
            &self.fabric.layers,
            &self.fabric.strip,
            &self.fabric.extra_strips,
            self.fabric.rsi,
            self.fabric.rse,
            self.fabric.uw,
            self.fabric.door_u,
            self.fabric.roof_u,
            self.fabric.floor_u,
        ));
        let mut profiles = BTreeMap::new();
        for l in &graph.lines {
            let parts = l
                .parts
                .iter()
                .map(|k| {
                    let id = profiles.entry(k.as_str()).or_insert_with(|| {
                        let base_part = self.parts.get(k).map(fingerprint).unwrap_or_else(|| {
                            if k.starts_with("P-") {
                                fingerprint(&(k, &self.model.shell.bodies))
                            } else {
                                base.clone()
                            }
                        });
                        if let Some(selected) = cladding.get(k) {
                            fingerprint(&("junction/ventilation/1", &base_part, selected.signature()))
                        } else {
                            base_part
                        }
                    });
                    (k.as_bytes()[0], id.clone())
                })
                .collect::<Vec<_>>();
            let heated = l
                .zones
                .iter()
                .map(|&i| {
                    !self
                        .model
                        .shell
                        .boundary
                        .unheated
                        .contains(&self.model.zones[i].id)
                })
                .collect::<Vec<_>>();
            let soil_contact = self.buried(l);
            let slope = if l.kind == Kind::Roof {
                self.model.shell.roof(l.floor).map(|r| r.pitch)
            } else {
                None
            };
            let mut key = fingerprint(&(
                "junction/1",
                l.kind,
                &parts,
                l.angle.map(|a| (a * 1e4).round() as i32),
                soil_contact,
                heated,
                slope,
            ));
            // A single value for both the verge and the eaves is unsafe.
            // Preserve keys for every detail unaffected by the new distinction.
            if let Some(cut) = self.roof_cut(l).filter(|q| q.pitch.abs() > 1e-6) {
                let rise = (cut.gradient() * 1e6).round() as i64;
                let close = cut
                    .ridge()
                    .filter(|x| x.abs() < 3.)
                    .map(|x| (x * 1e5).round() as i64);
                key = fingerprint(&("roof-edge/2", &key, rise, close));
            }
            if let Some(value) = self.bridges.values.get(&key) {
                let h = l.metres * value.psi;
                known_h += h;
                let dst = if soil_contact { &mut soil } else { &mut air };
                for &i in &l.zones {
                    dst[i] += h / l.zones.len() as f64;
                }
            } else {
                open += 1;
            }
            keys.push(key);
        }
        Inventory {
            graph,
            keys,
            known_h,
            open,
            air,
            soil,
        }
    }
    pub fn checked_lines(&self) -> Result<Option<Inventory>> {
        if !self.bridges.active {
            return Ok(None);
        }
        self.bridges.check()?;
        let i = self.junctions();
        ensure!(
            i.complete(),
            "Anschlüsse prüfen / Verificare nodi · ψ {} · Geometrie / geometria {}",
            i.open,
            i.graph.issues.len()
        );
        Ok(Some(i))
    }
    pub fn bridge_h(&self) -> Result<f64> {
        Ok(self
            .checked_lines()?
            .map_or_else(|| self.fabric.psi * self.edge_length(), |i| i.known_h)
            + self.fabric.chi)
    }
}
impl Model {
    pub fn check_shell(&self) -> Result<()> {
        let s = &self.shell;
        if s.empty() {
            return Ok(());
        }
        let ring =
            |v: &Vec<[f64; 2]>| v.len() <= 20000 && v.iter().flatten().all(|x| x.abs() < 1e7);
        let mut ids = std::collections::BTreeSet::new();
        ensure!(
            s.levels.len() <= 10000
                && s.ground < s.levels.len()
                && s.levels.iter().all(|v| !v.id.is_empty()
                    && ids.insert(&v.id)
                    && v.z.abs() < 1e5
                    && v.clear > 0.
                    && v.clear <= 500.
                    && (0.0..=50.).contains(&v.slab)
                    && ring(&v.outline))
                && self.zones.iter().all(|z| s
                    .levels
                    .get(z.floor)
                    .is_some_and(|l| (z.z - l.z).abs() < 1e-5)),
            "Geschosse / Piani"
        );
        ensure!(
            s.bodies.len() <= 4096
                && s.bodies
                    .iter()
                    .all(|b| matches!(b.kind.as_str(), "roof" | "slab" | "basement")
                        && ids.insert(&b.id)
                        && b.floor.is_none_or(|i| i < s.levels.len())
                        && b.z.abs() <= 1e5
                        && b.depth > 0.
                        && b.depth < 100.
                        && b.ring.len() >= 3
                        && ring(&b.ring)
                        && b.holes.iter().all(|h| h.len() >= 3 && ring(h))
                        && b.pitch.abs() < 89.
                        && b.ridge.abs() < 1e8
                        && (b.normal[0].hypot(b.normal[1]) - 1.).abs() < 1e-6
                        && b.area >= 0.)
                && s.voids.iter().all(|(i, holes)| *i < s.levels.len()
                    && holes.iter().all(|v| v.len() >= 3 && ring(v))),
            "Volumen / Volumi"
        );
        if self.gaps.is_empty() {
            ensure!(
                s.boundary.insulated_roof.is_none()
                    || s.roof(s.levels.len() - 1)
                        .is_some_and(|v| v.holes.is_empty()),
                "Dach / Tetto"
            );
            ensure!(
                s.boundary
                    .unheated
                    .iter()
                    .all(|id| self.zones.iter().any(|z| &z.id == id))
                    && s.boundary
                        .buried
                        .iter()
                        .all(|id| self.faces.iter().any(|f| f.wall == *id && f.to.is_none())),
                "Randbedingungen / Condizioni al contorno"
            );
        }
        Ok(())
    }
}
