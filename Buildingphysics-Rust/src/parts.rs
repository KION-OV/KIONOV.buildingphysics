//! Assignments live on the calculation case, not on mesh fragments. The
//! cross-section shown by the detail solvers is selected independently.
use crate::{library::components::*, model::*, store::fingerprint};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};
pub type Map = Bindings;
/// Remember the freely edited profile while individual assignments are active.
/// Other settings (temperature, openings, bridges) are never rolled back here.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WallDefault {
    layers: Vec<Layer>,
    strip: Option<Strip>,
    catalogue: Option<crate::library::Entry>,
    rsi: f64,
    rse: f64,
}
impl WallDefault {
    fn check(&self) -> Result<()> {
        if let Some(e) = &self.catalogue {
            e.check().map_err(anyhow::Error::msg)?;
        }
        Fabric {
            layers: self.layers.clone(),
            strip: self.strip.clone(),
            rsi: self.rsi,
            rse: self.rse,
            ..Fabric::default()
        }
        .validate()
    }
}

impl Model {
    pub fn inventory(&self) -> Inventory {
        crate::component_inventory!(self, |o: &Opening| o.window())
    }
    pub fn assignment_targets(&self) -> Inventory {
        let mut inv = self.inventory();
        if self.free_depth {
            for s in inv.0.values_mut().filter(|s| s.kind.wall()) {
                s.mm = None;
            }
        }
        inv
    }
    /// One row for a drawing element, even when it touches several rooms.
    /// The interior and exterior sections of an axis can use different types.
    pub fn wall_rows(&self) -> BTreeMap<(u32, bool), (f64, BTreeSet<usize>)> {
        let mut segments = std::collections::BTreeMap::new();
        let mut seen = std::collections::BTreeSet::new();
        for f in &self.faces {
            let id = (f.wall, f.outside());
            if let Some(other) = f.to {
                let key = (
                    f.wall,
                    f.from.min(other),
                    f.from.max(other),
                    f.a.x.min(f.b.x).to_bits(),
                    f.a.y.min(f.b.y).to_bits(),
                    f.a.x.max(f.b.x).to_bits(),
                    f.a.y.max(f.b.y).to_bits(),
                );
                if !seen.insert(key) {
                    continue;
                }
            }
            let (gross, rooms) = segments
                .entry(id)
                .or_insert((0., std::collections::BTreeSet::new()));
            *gross += f.gross;
            rooms.insert(f.from);
            if let Some(other) = f.to {
                rooms.insert(other);
            }
        }

        segments
    }
    pub fn deck_rows(&self) -> Vec<&Deck> {
        let mut seen = BTreeSet::new();
        self.horizontal
            .iter()
            .filter(|d| !d.junction && seen.insert(self.slab_key(d)))
            .collect()
    }
    pub fn slots(&self) -> Vec<Slot> {
        let mut rows = self.inventory().0.into_values().collect::<Vec<_>>();
        rows.sort_by_key(|s| {
            (
                s.kind,
                s.floor,
                s.key[2..].parse::<u32>().unwrap_or_default(),
            )
        });
        rows
    }
    pub fn deck_labels(&self) -> BTreeMap<String, String> {
        self.deck_rows()
            .into_iter()
            .enumerate()
            .map(|(i, d)| (self.slab_key(d), format!("D-{:02}", i + 1)))
            .collect()
    }
    pub fn slab_key(&self, d: &Deck) -> String {
        deck(
            &self.zones[d.from].id,
            d.to.map(|i| self.zones[i].id.as_str()),
            d.top,
        )
    }
}
impl Spec {
    /// Room-side absorption. First face means side A for partitions and
    /// upper surface for intermediate floors.
    pub fn absorption_sides(&self) -> [Option<[f64; 7]>; 2] {
        [
            self.surface(false).or(self.part.opening_alpha),
            if matches!(self.part.kind, Kind::Partition | Kind::Slab) {
                self.surface(true)
            } else {
                None
            },
        ]
    }
    pub fn profile(&self) -> (Vec<Layer>, Option<Strip>, Vec<Strip>) {
        let mut strips = vec![];
        let layers = self
            .part
            .layers
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let m = &self.materials[&l.material];
                if let Some(b) = &l.parallel {
                    let s = &self.materials[&b.material];
                    strips.push(Strip {
                        layer: i,
                        fraction: b.fraction,
                        conductivity: s.lambda,
                        density: s.rho,
                        capacity: s.cp,
                    });
                }
                Layer {
                    origin: Some(format!("{} · {}", l.material, m.source)),
                    name: m.name.clone(),
                    mm: l.mm,
                    conductivity: m.lambda,
                    density: m.rho,
                    capacity: m.cp,
                    mu: m.mu,
                    material: None,
                    finish: None,
                }
            })
            .collect();
        let mut iter = strips.into_iter();
        (layers, iter.next(), iter.collect())
    }
}
impl Case {
    pub fn wall_part(&self, f: &Face) -> Option<&Spec> {
        if self.parts.assignments.is_empty() {
            return None;
        }
        self.parts.get(&wall(f.wall, f.outside()))
    }
    pub fn door_u(&self, id: u32) -> f64 {
        self.parts
            .get(&door(id))
            .and_then(|s| s.part.ud)
            .unwrap_or(self.fabric.door_u)
    }
    pub fn assigned_walls(&self) -> bool {
        self.parts
            .products
            .values()
            .any(|e| e.part.kind == Kind::Wall)
    }
    pub fn selected_part(&self) -> Option<&Spec> {
        self.section.as_ref().and_then(|k| self.parts.get(k))
    }
    pub fn select_part(&mut self, key: &str) -> Result<()> {
        let product = self.parts.get(key).context("Bauteil / Elemento")?;
        ensure!(
            product.part.kind == Kind::Wall,
            "Außenwand / Parete esterna"
        );
        product.check().map_err(anyhow::Error::msg)?;
        let (layers, strip, extra) = product.profile();
        self.fabric.layers = layers;
        self.fabric.strip = strip;
        self.fabric.extra_strips = extra;
        self.fabric.rsi = product.part.rsi;
        self.fabric.rse = product.part.rse;
        self.catalogue = self.catalogue.take().filter(|v| Spec::old(v) == *product);
        self.section = Some(key.to_string());
        Ok(())
    }
    fn unbound_wall(&self) -> Option<WallDefault> {
        if self.section.is_some() {
            return self.wall_default.clone();
        }
        Some(WallDefault {
            layers: self.fabric.layers.clone(),
            strip: self.fabric.strip.clone(),
            rsi: self.fabric.rsi,
            rse: self.fabric.rse,
            catalogue: self.catalogue.clone(),
        })
    }

    pub fn set_parts(&mut self, parts: Bindings) -> Result<()> {
        self.apply_parts(parts, None)
    }

    fn apply_parts(&mut self, parts: Bindings, inherited: Option<WallDefault>) -> Result<()> {
        parts
            .check_geometry(&self.model.assignment_targets())
            .map_err(anyhow::Error::msg)?;
        if self.model.free_depth {
            let mut changed = false;
            for f in &mut self.model.faces {
                let key = wall(f.wall, f.outside());
                let depth = if let Some(spec) = parts.get(&key) {
                    spec.part.width() / 1000.
                } else if self.parts.get(&key).is_some() {
                    if f.outside() { 0.36 } else { 0.18 }
                } else {
                    continue;
                };
                changed |= (f.thickness - depth).abs() > 1e-10;
                f.thickness = depth;
            }
            if changed {
                self.model.fingerprint =
                    fingerprint(&(&self.model.zones, &self.model.faces, &self.model.horizontal));
            }
        }
        let key = self
            .section
            .as_ref()
            .filter(|k| parts.get(k).is_some_and(|s| s.part.kind == Kind::Wall))
            .cloned()
            .or_else(|| {
                parts
                    .assignments
                    .keys()
                    .find(|k| k.starts_with("W-"))
                    .cloned()
            });
        let lost = self.section.is_some() && key.is_none();
        if (key.is_some() || lost) && inherited.is_some() {
            self.wall_default = inherited;
        } else if self.section.is_none() && key.is_some() {
            self.wall_default = self.unbound_wall();
        }
        self.parts = parts;
        if let Some(k) = key {
            self.select_part(&k)?;
        } else if lost {
            // The former assigned product must not silently become the default for all walls.
            self.section = None;
            self.catalogue = None;
            self.fabric.extra_strips.clear();
            if let Some(base) = self.wall_default.take() {
                self.fabric.layers = base.layers;
                self.fabric.strip = base.strip;
                self.fabric.rsi = base.rsi;
                self.fabric.rse = base.rse;
                self.catalogue = base.catalogue;
            } else {
                let base = Fabric::default();
                self.fabric.layers = base.layers;
                self.fabric.strip = None;
                self.fabric.rsi = base.rsi;
                self.fabric.rse = base.rse;
            }
        }
        Ok(())
    }
    pub fn verify_parts(&self) -> Result<()> {
        if let Some(base) = &self.wall_default {
            ensure!(self.assigned_walls(), "Profil / Profilo");
            base.check()?;
        }
        if self.parts.is_empty() {
            ensure!(
                self.section.is_none() && self.fabric.extra_strips.is_empty(),
                "Profil / Profilo"
            );
            return Ok(());
        }
        let inv = self.model.inventory();
        self.parts
            .check_geometry(&inv)
            .map_err(anyhow::Error::msg)?;
        if let Some(s) = self.selected_part() {
            let (layers, strip, extra) = s.profile();
            ensure!(
                s.part.kind == Kind::Wall
                    && fingerprint(&(
                        &self.fabric.layers,
                        &self.fabric.strip,
                        &self.fabric.extra_strips
                    )) == fingerprint(&(&layers, &strip, &extra))
                    && self.fabric.rsi == s.part.rsi
                    && self.fabric.rse == s.part.rse,
                "Detail und Zuordnung prüfen / Verificare il dettaglio"
            );
        } else {
            ensure!(
                self.section.is_none()
                    && !self.assigned_walls()
                    && self.fabric.extra_strips.is_empty(),
                "Profil wählen / Scegli profilo"
            );
        }
        Ok(())
    }
    pub fn require_envelope(&self) -> Result<()> {
        self.verify_parts()?;
        if self.assigned_walls() {
            let inv = self.model.inventory();
            let missing = self.parts.missing_walls(&inv);
            ensure!(
                missing.is_empty(),
                "{} Außenwände ohne Aufbau / Pareti mancanti · {}",
                missing.len(),
                missing
                    .iter()
                    .take(6)
                    .map(|s| s.key.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        Ok(())
    }
    pub fn window_data(&self) -> Result<BTreeMap<u32, Pane>> {
        let mut panes = BTreeMap::new();
        if self
            .parts
            .products
            .values()
            .any(|s| s.part.kind == Kind::Window)
        {
            let inv = self.model.inventory();
            for slot in inv.0.values().filter(|s| s.kind == Kind::Window) {
                if let Some(p) = self.parts.get(&slot.key) {
                    let (width, height) = slot.size.context("Fenster / Finestra")?;
                    let pane = p
                        .part
                        .window
                        .as_ref()
                        .context("Fenster / Finestra")?
                        .pane(width, height)
                        .map_err(anyhow::Error::msg)?;
                    panes.insert(slot.key[2..].parse()?, pane);
                }
            }
        }
        Ok(panes)
    }
    /// Per-method dependencies. A change to a sound spectrum does not
    /// invalidate a heat balance, nor does a product label change the light.
    pub fn parts_stamp(&self, m: crate::study::Method) -> Option<String> {
        use crate::study::Method::*;
        if self.parts.is_empty() || matches!(m, Bridge | Hygro) {
            return None;
        }
        let mut keys = vec![];
        for (k, id) in &self.parts.assignments {
            let Some(s) = self.parts.products.get(id) else {
                continue;
            };
            let t = &s.part;
            let v = match m {
                Heat if matches!(t.kind, Kind::Slab | Kind::Partition) => continue,
                Heat if t.kind == Kind::Door
                    && !self
                        .model
                        .openings()
                        .any(|(f, o)| f.outside() && !o.window() && door(o.id) == *k) =>
                {
                    continue;
                }
                Heat | Energy => {
                    if let Some(w) = &t.window {
                        fingerprint(&(
                            w.ug,
                            w.uf,
                            w.frame_mm,
                            w.edge_psi,
                            w.declared_uw,
                            if m == Energy { Some(w.g) } else { None },
                        ))
                    } else {
                        fingerprint(&s.opaque_u())
                    }
                }
                Light => {
                    if let Some(w) = &t.window {
                        fingerprint(&(w.tau, w.frame_mm))
                    } else {
                        continue;
                    }
                }
                Sound => fingerprint(&(
                    t.r_db,
                    t.ln_db,
                    t.opening_alpha,
                    &t.acoustic_source,
                    s.surface(false),
                    s.surface(true),
                )),
                _ => continue,
            };
            keys.push((k, v));
        }
        (!keys.is_empty()).then(|| fingerprint(&keys))
    }
}
pub fn reconcile(old: &Case, current: &mut Case, new: &Case, reference: bool) -> Result<()> {
    if old.parts == new.parts && current.parts.is_empty() {
        return Ok(());
    }
    let mut next = Bindings::default();
    let keys: BTreeSet<_> = old
        .parts
        .assignments
        .keys()
        .chain(current.parts.assignments.keys())
        .chain(new.parts.assignments.keys())
        .collect();
    for key in keys {
        let (a, b, c) = (
            old.parts.get(key),
            current.parts.get(key),
            new.parts.get(key),
        );
        let chosen = if a == b {
            c
        } else if a == c || b == c {
            b
        } else {
            ensure!(
                !reference && c.is_some(),
                "Konflikt Bauteil / Conflitto elemento · {key}"
            );
            b
        };
        if let Some(spec) = chosen {
            next.set(key, spec).map_err(anyhow::Error::msg)?;
        }
    }
    // The fallback belongs to the plan as long as it still matches the
    // previous plan baseline. Preserve a variant's separately edited profile.
    // In particular, a legacy single-type plan changes both the mapped
    // assembly and the fallback used after detaching the last wall.
    let mut inherited = None;
    if old.section.is_some() || new.section.is_some() {
        let local = current.unbound_wall();
        if fingerprint(&local) == fingerprint(&old.unbound_wall()) {
            inherited = new.unbound_wall();
        }
        if current.catalogue == old.catalogue && (current.section.is_some() || inherited.is_some())
        {
            current.catalogue = new.catalogue.clone();
        }
    }
    current.apply_parts(next, inherited)
}
impl Project {
    /// Migrate legacy walls only after the checksum on disk has been verified.
    pub fn migrate_stacks(&mut self) -> Result<()> {
        // Earlier saved analytical models did not store the free_depth flag.
        if self.source.is_empty() && self.uid.starts_with("BP-") && !self.sample {
            for c in &mut self.cases {
                if c.model
                    .zones
                    .iter()
                    .all(|z| z.id == "room/1" || z.id == "component/1" || z.id.starts_with("zone/"))
                {
                    c.model.free_depth = true;
                }
            }
        }
        if self.catalog.is_empty() || self.cases.iter().any(|c| !c.parts.is_empty()) {
            return Ok(());
        }
        let mut parts = Bindings::default();
        for (id, e) in &self.catalog {
            parts
                .set(&wall(*id, true), &Spec::old(e))
                .map_err(anyhow::Error::msg)?;
        }
        let original = self.cases.first().context("Fall / Caso")?.wall_key();
        for c in &mut self.cases {
            if c.parts.is_empty() {
                // Retain a bespoke legacy variant as a deliberate standalone profile.
                if c.name != "A" && c.wall_key() != original {
                    continue;
                }
                c.set_parts(parts.clone())?;
            }
        }
        Ok(())
    }
}
