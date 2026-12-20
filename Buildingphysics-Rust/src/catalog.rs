use crate::{library::Entry, model::*, store::fingerprint};
use anyhow::{Result, ensure};
use std::collections::BTreeMap;

impl Entry {
    pub fn stack(&self) -> Vec<Layer> {
        self.materials
            .iter()
            .enumerate()
            .map(|(i, m)| Layer {
                origin: Some(format!("{} · {}", self.wall.layers[i], m.source)),
                name: m.name.clone(),
                mm: self.wall.mm[i] as f64,
                conductivity: m.lambda,
                density: m.rho,
                capacity: m.cp,
                mu: m.mu,
                material: None,
                finish: None,
            })
            .collect()
    }
}
impl Case {
    pub fn set_wall(&mut self, entry: &Entry) -> Result<()> {
        entry.check().map_err(anyhow::Error::msg)?;
        self.parts
            .assignments
            .retain(|key, _| !key.starts_with("W-"));
        self.parts.prune();
        self.section = None;
        self.wall_default = None;
        self.fabric.layers = entry.stack();
        self.fabric.strip = None;
        self.fabric.extra_strips.clear();
        self.catalogue = Some(entry.clone());
        Ok(())
    }
    pub fn active_wall(&self) -> Option<&Entry> {
        self.catalogue.as_ref().filter(|e| {
            self.fabric.strip.is_none()
                && fingerprint(&self.fabric.layers) == fingerprint(&e.stack())
        })
    }
    pub fn detached_wall(&self) -> bool {
        self.section.is_none()
            && self.active_wall().is_none()
            && (self.catalogue.is_some() || self.fabric.layers.iter().any(|d| d.origin.is_some()))
    }
    pub fn wall_key(&self) -> String {
        fingerprint(&(
            &self.fabric.layers,
            &self.fabric.strip,
            &self.fabric.extra_strips,
            &self.catalogue,
        ))
    }
}
impl Project {
    pub fn read_catalog(&mut self, bytes: &[u8]) -> Result<()> {
        #[derive(serde::Deserialize)]
        struct Data {
            #[serde(default)]
            catalog: BTreeMap<u32, Entry>,
            #[serde(default)]
            parts: Option<crate::parts::Map>,
        }
        let Data { mut catalog, parts } = serde_json::from_slice(bytes)?;
        if let Some(items) = parts {
            ensure!(
                catalog.is_empty(),
                "Mehrdeutige Zuordnung / Doppia assegnazione"
            );
            for c in &mut self.cases {
                c.set_parts(items.clone())?;
            }
            return Ok(());
        }
        if catalog.is_empty() {
            return Ok(());
        }
        let model = &self.cases[0].model;
        catalog.retain(|id, _| model.faces.iter().any(|f| f.outside() && f.wall == *id));
        for (id, e) in &catalog {
            let width = e.wall.mm.iter().map(|mm| *mm as f64).sum::<f64>();
            ensure!(
                model
                    .faces
                    .iter()
                    .filter(|f| f.outside() && f.wall == *id)
                    .all(|f| (1000. * f.thickness - width).abs() < 0.1),
                "W-{id} · Schichtdicke / Spessore"
            );
            ensure!(
                catalog.values().all(|other| other.wall.id != e.wall.id
                    || other.wall.revision != e.wall.revision
                    || other == e),
                "{} · Versionskonflikt / Conflitto versione",
                e.title()
            );
            e.check().map_err(anyhow::Error::msg)?;
        }
        if let Some(first) = catalog.values().next() {
            if model
                .faces
                .iter()
                .filter(|f| f.outside())
                .all(|f| catalog.get(&f.wall) == Some(first))
            {
                for c in &mut self.cases {
                    c.set_wall(first)?;
                }
            }
        }
        self.catalog = catalog;
        self.migrate_stacks()
    }
    pub fn mixed(&self) -> bool {
        if let Some(c) = self.cases.first() {
            if c.assigned_walls() {
                return c
                    .parts
                    .products
                    .values()
                    .filter(|s| s.part.kind == crate::library::components::Kind::Wall)
                    .count()
                    > 1
                    || !c.parts.missing_walls(&c.model.inventory()).is_empty();
            }
        }
        let Some(first) = self.catalog.values().next() else {
            return false;
        };
        self.cases[0]
            .model
            .faces
            .iter()
            .filter(|f| f.outside())
            .any(|f| self.catalog.get(&f.wall) != Some(first))
    }
    pub fn check_wall(&self, c: &Case) -> Result<()> {
        c.require_envelope()
    }
}
