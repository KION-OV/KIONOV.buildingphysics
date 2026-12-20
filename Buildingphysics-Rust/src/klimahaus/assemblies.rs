//! Cross sections and quantities from assigned constructions. A product
//! code or material name never determines eligibility for the timber bonus.
use super::*;
use crate::library::components::{Kind, Spec};
#[derive(Serialize)]
pub(crate) struct Position {
    pub key: String,
    pub floor: usize,
    pub location: String,
    pub area_m2: f64,
}

#[derive(Serialize)]
pub(crate) struct Component {
    pub product: String,
    pub name: String,
    pub kind: Kind,
    pub positions: Vec<Position>,
    pub area_m2: f64,
    pub normal_mm: f64,
    pub courses: Vec<Course>,
}

#[derive(Serialize)]
pub(crate) struct Course {
    pub number: usize,
    pub mm: f64,
    pub paths: Vec<Constituent>,
}

#[derive(Serialize)]
pub(crate) struct Constituent {
    pub material: String,
    pub name: String,
    pub source: String,
    pub fraction: f64,
    pub density_kg_m3: f64,
    pub volume_m3: f64,
    pub model_kg: f64,
}

#[derive(Serialize)]
pub(crate) struct Schedule {
    pub components: Vec<Component>,
    pub unassigned: Vec<Position>,
}

impl Component {
    fn gather(product: String, spec: &Spec, positions: Vec<Position>) -> Self {
        let area_m2 = positions.iter().map(|pos| pos.area_m2).sum::<f64>();
        let courses = spec
            .part
            .layers
            .iter()
            .enumerate()
            .map(|(i, layer)| {
                let path = |material: &str, fraction: f64| {
                    let m = &spec.materials[material];
                    let volume_m3 = area_m2 * fraction * layer.mm / 1000.;
                    Constituent {
                        material: material.to_owned(),
                        name: m.name.clone(),
                        source: m.source.clone(),
                        fraction,
                        density_kg_m3: m.rho,
                        volume_m3,
                        model_kg: volume_m3 * m.rho,
                    }
                };
                let mut paths = Vec::new();
                if let Some(p) = &layer.parallel {
                    paths.push(path(&layer.material, 1. - p.fraction));
                    paths.push(path(&p.material, p.fraction));
                } else {
                    paths.push(path(&layer.material, 1.));
                }
                Course {
                    number: i + 1,
                    mm: layer.mm,
                    paths,
                }
            })
            .collect::<Vec<_>>();
        let normal_mm = courses.iter().map(|c| c.mm).sum();
        Self {
            product,
            name: spec.part.name.clone(),
            kind: spec.part.kind,
            area_m2,
            normal_mm,
            courses,
            positions,
        }
    }
    pub(crate) fn code(&self, number: usize, path: usize) -> String {
        format!("layer/{}/{number}/{}", self.product, path + 1)
    }
}

impl Schedule {
    /// Start with slots in the physical model. Thermal boundaries omit
    /// interior partitions and intermediate floors, and can cut an element
    /// at a heated-zone limit. Both sides of a slab share the same slot.
    pub(crate) fn collect(c: &Case) -> Self {
        let mut grouped: BTreeMap<String, Vec<Position>> = BTreeMap::new();
        let mut unassigned = vec![];
        for s in c.model.slots() {
            if matches!(s.kind, Kind::Window | Kind::Door) {
                continue;
            }
            let entry = Position {
                key: s.key.clone(),
                floor: s.floor,
                location: s.label,
                area_m2: s.area,
            };
            let assigned = c.parts.assignments.get(&s.key).filter(|id| {
                c.parts
                    .products
                    .get(*id)
                    .is_some_and(|spec| spec.part.kind == s.kind && spec.check().is_ok())
                    && s.area.is_finite()
                    && s.area >= 0.
            });
            if let Some(id) = assigned {
                grouped.entry(id.clone()).or_default().push(entry);
            } else {
                unassigned.push(entry);
            }
        }
        let mut components = grouped
            .into_iter()
            .map(|(id, positions)| {
                let spec = &c.parts.products[&id];
                Component::gather(id, spec, positions)
            })
            .collect::<Vec<_>>();
        components.sort_by_key(|v| v.kind);
        Self {
            components,
            unassigned,
        }
    }
}

// Preserve text cells in spreadsheets, even if a custom material name or a
// room label starts with a formula prefix. Exact strings remain in Plan.json.
pub(crate) fn text(s: &str) -> String {
    if s.trim_start().starts_with(['=', '+', '-', '@']) || s.starts_with(['\t', '\r', '\n']) {
        format!("'{s}")
    } else {
        s.to_owned()
    }
}
