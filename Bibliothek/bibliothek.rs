use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub name: String,
    pub role: String,
    pub lambda: f64,
    pub rho: f64,
    pub cp: f64,
    pub mu: f64,
    pub source: String,
    pub alpha: Option<[f64; 7]>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wall {
    pub id: String,
    pub name: String,
    pub revision: u32,
    pub source: String,
    pub layers: [String; 4],
    pub mm: [f32; 4],
    pub r_db: Option<[f64; 7]>,
    pub r_source: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub schema: String,
    pub hz: [i32; 7],
    pub materials: BTreeMap<String, Material>,
    pub walls: Vec<Wall>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub wall: Wall,
    pub materials: [Material; 4],
}
pub const HZ: [i32; 7] = [63, 125, 250, 500, 1000, 2000, 4000];
fn label(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 500 && !s.chars().any(char::is_control)
}
impl Entry {
    pub fn check(&self) -> Result<(), String> {
        let w = &self.wall;
        if !label(&w.id)
            || !label(&w.name)
            || !label(&w.source)
            || w.revision == 0
            || w.r_db.is_some() != w.r_source.is_some()
            || w.r_source.as_ref().is_some_and(|s| !label(s))
            || w.r_db
                .is_some_and(|a| a.iter().any(|v| !(-20.0..=150.).contains(v)))
        {
            return Err("Bauteil oder Schalldämmung / Elemento o isolamento acustico".into());
        }
        for (i, m) in self.materials.iter().enumerate() {
            let allowed = match i {
                0 => m.role == "EXTERIOR_RENDER",
                1 => matches!(m.role.as_str(), "MINERAL_WOOL" | "WOOD_FIBRE"),
                2 => matches!(m.role.as_str(), "MASONRY" | "REINFORCED_CONCRETE" | "CLT"),
                _ => m.role == "INTERIOR_PLASTER",
            };
            let (lo, hi) = [(5., 35.), (40., 260.), (100., 320.), (5., 35.)][i];
            if !allowed
                || !(lo..=hi).contains(&w.mm[i])
                || !label(&w.layers[i])
                || !label(&m.name)
                || !label(&m.source)
                || !(0.0001..=500.).contains(&m.lambda)
                || !(0.1..=50000.).contains(&m.rho)
                || !(0.1..=100000.).contains(&m.cp)
                || !(0.01..=10000000.).contains(&m.mu)
                || m.alpha
                    .is_some_and(|a| a.iter().any(|v| !(0.0..=1.).contains(v)))
            {
                return Err(format!("{} · Schicht / Strato {}", w.id, i + 1));
            }
        }
        Ok(())
    }
    pub fn title(&self) -> String {
        format!(
            "{} · v{} · {} mm",
            self.wall.id,
            self.wall.revision,
            self.wall.mm.iter().sum::<f32>()
        )
    }
}
impl Library {
    pub fn parse(bytes: &[u8]) -> Result<Vec<Entry>, String> {
        let lib: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if lib.schema != "KIONOV.library/1" || lib.hz != HZ || !(1..=500).contains(&lib.walls.len())
        {
            return Err("Bibliothek / Libreria · Version, Hz".into());
        }
        let mut ids = BTreeSet::new();
        lib.walls
            .into_iter()
            .map(|wall| {
                if !ids.insert(wall.id.clone()) {
                    return Err(format!("ID doppelt / duplicato {}", wall.id));
                }
                let mut v = vec![];
                for id in &wall.layers {
                    v.push(
                        lib.materials
                            .get(id)
                            .ok_or_else(|| format!("Material / Materiale {id}"))?
                            .clone(),
                    )
                }
                let e = Entry {
                    wall,
                    materials: v.try_into().unwrap(),
                };
                e.check()?;
                Ok(e)
            })
            .collect()
    }
    pub fn examples() -> Vec<Entry> {
        Self::parse(include_bytes!("Beispiele.json")).expect("KIONOV.library")
    }
    pub fn load(p: &std::path::Path) -> Result<Vec<Entry>, String> {
        use std::io::Read;
        let mut data = vec![];
        std::fs::File::open(p)
            .and_then(|f| f.take(2097153).read_to_end(&mut data))
            .map_err(|e| e.to_string())?;
        if data.len() > 2097152 {
            return Err("Max. 2 MiB".into());
        }
        Self::parse(&data)
    }
}

#[path = "bauteile.rs"]
pub mod components;
#[path = "auswahl.rs"]
pub mod picker;

#[path = "anschluesse.rs"]
pub mod joints;
