//! Horizontal rain exposure and surface assignments for Nature 2026 §3.
//! Coordinates use metres and the same transformation as the building model.
use super::*;
use crate::{
    klimahaus::{Inventory, geometry::atria::polygon},
    model::Pt,
};
use review::water::{self, SHEET};
mod export;
mod overlay;
pub(super) use export::write;
use overlay::Region;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plot {
    #[serde(default)]
    pub name: String,
    pub boundary: Vec<Pt>,
    /// None means that the user traced all roofs, including the building.
    #[serde(default)]
    pub auto_roof: Option<u32>,
    /// None requires explicit complete coverage of the in-scope parcel.
    #[serde(default)]
    pub remainder: Option<u32>,
    #[serde(default)]
    pub areas: Vec<Area>,
    /// Wkw rows 16–32. Rows 14 and 15 have fixed meanings.
    #[serde(default)]
    pub types: BTreeMap<u32, Spec>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    /// Row 0 only for explicitly excluded land, not a drainage class.
    pub row: u32,
    pub ring: Vec<Pt>,
    pub name: String,
    #[serde(default)]
    pub roof: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub kind: u8,
    pub route: u8,
}
impl Spec {
    pub fn fixed(row: u32) -> Option<Self> {
        match row {
            14 => Some(Self { kind: 14, route: 0 }),
            15 => Some(Self { kind: 13, route: 0 }),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    pub floor: usize,
    pub boundary: Vec<Pt>,
    pub area_m2: f64,
    pub excluded_m2: f64,
    pub reference_m2: f64,
    pub projection_m2: f64,
    pub roofs_m2: f64,
    pub sealed_m2: f64,
    pub allocated: BTreeMap<u32, f64>,
    pub parts: Vec<Part>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Part {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub row: u32,
    pub spec: Option<Spec>,
    pub geometry: Geometry,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Projection,
    Roof,
    Surface,
    Excluded,
    Remainder,
}
impl Role {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Projection => l.t("Gebäudeprojektion", "Proiezione edificio"),
            Self::Roof => l.t("Dach", "Copertura"),
            Self::Surface => l.t("Teilfläche", "Superficie"),
            Self::Excluded => l.t("Ausgegrenzt", "Esclusa"),
            Self::Remainder => l.t("Restfläche", "Superficie residua"),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Geometry {
    pub outer: Vec<Pt>,
    pub holes: Vec<Vec<Pt>>,
    pub center: Pt,
    pub area_m2: f64,
}

fn name(s: &str) -> Result<()> {
    ensure!(
        s.chars().count() <= 96 && !s.chars().any(char::is_control),
        "Bezeichnung / Denominazione"
    );
    Input::Text(s.to_owned()).check()
}
pub fn linked(key: &str) -> bool {
    let Some((sheet, addr)) = key.split_once('!') else {
        return false;
    };
    if sheet != SHEET {
        return false;
    }
    let Some((col, row)) = addr.split_at_checked(1) else {
        return false;
    };
    matches!(
        (col, row.parse::<u32>()),
        ("I", Ok(14..=32)) | ("B" | "G", Ok(16..=32))
    )
}

impl Plot {
    pub fn rows(&self) -> BTreeSet<u32> {
        self.auto_roof
            .into_iter()
            .chain(self.remainder)
            .chain(self.areas.iter().map(|q| q.row))
            .filter(|&r| r != 0)
            .collect()
    }
    pub fn spec(&self, row: u32) -> Option<Spec> {
        Spec::fixed(row).or_else(|| self.types.get(&row).copied())
    }
    pub fn validate(&self) -> Result<()> {
        name(&self.name)?;
        ensure!(
            polygon::simple(&self.boundary),
            "Grundstücksgrenze / Confine del lotto"
        );
        ensure!(
            self.auto_roof.is_none_or(|r| (16..=32).contains(&r))
                && self.remainder.is_none_or(|r| (14..=32).contains(&r)),
            "Grundstück · Zeilenzuordnung / Lotto · Assegnazione delle righe"
        );
        ensure!(
            self.areas.len() <= 256
                && self.areas.iter().map(|v| v.ring.len()).sum::<usize>() <= 4096,
            "Grundstück · Zu viele Stützpunkte / Lotto · Troppi vertici"
        );
        for (i, p) in self.areas.iter().enumerate() {
            name(&p.name)?;
            ensure!(
                polygon::simple(&p.ring)
                    && ((14..=32).contains(&p.row) || p.row == 0 && !p.name.trim().is_empty())
                    && (!p.roof || p.row >= 16),
                "Teilfläche / Superficie · {}",
                i + 1
            );
        }
        let rows = self.rows();
        for r in &rows {
            let spec = self
                .spec(*r)
                .with_context(|| format!("Befestigung fehlt / Manca pavimentazione · {r}"))?;
            ensure!(
                water::coefficient(spec.kind).is_some()
                    && (*r <= 15 || (1..=6).contains(&spec.route)),
                "Befestigung oder Ablauf / Superficie o deflusso · {r}"
            );
        }
        ensure!(
            self.types
                .keys()
                .all(|r| (16..=32).contains(r) && rows.contains(r)),
            "Nicht zugeordnete Beläge / Pavimentazioni non assegnate"
        );
        Ok(())
    }
    pub fn layout(&self, ground: usize, rings: &[Vec<Pt>]) -> Result<Layout> {
        self.validate()?;
        ensure!(
            !rings.is_empty() && rings.iter().map(Vec::len).sum::<usize>() <= 4096,
            "Gebäudeprojektion fehlt / Proiezione edificio mancante"
        );
        let boundary = Region::from_ring(&self.boundary)?;
        let building = Region::building(rings)?;
        let model_area = building.area();
        ensure!(
            model_area > 0. && !building.subtract(&boundary).occupied(),
            "Gebäude außerhalb des Grundstücks / Edificio fuori dal lotto"
        );
        let mut layout = Layout {
            name: self.name.clone(),
            floor: ground,
            boundary: self.boundary.clone(),
            area_m2: boundary.area(),
            excluded_m2: 0.,
            reference_m2: 0.,
            projection_m2: model_area,
            roofs_m2: 0.,
            sealed_m2: 0.,
            allocated: BTreeMap::new(),
            parts: Vec::new(),
        };
        let mut roofs = Region::default();
        let mut assigned = Region::default();
        let mut add = |area: &Region, row: u32, role: Role, label: &str| -> Result<()> {
            let spec = self.spec(row);
            for geometry in area.clone().parts()? {
                let id = format!("W{:02}", layout.parts.len() + 1);
                let a = geometry.area_m2;
                if let Some(s) = spec {
                    *layout.allocated.entry(row).or_default() += a;
                    layout.sealed_m2 += a * water::coefficient(s.kind).context("ψ")?;
                    if matches!(role, Role::Roof | Role::Projection) {
                        layout.roofs_m2 += a;
                    }
                } else {
                    layout.excluded_m2 += a;
                }
                layout.parts.push(Part {
                    id,
                    row,
                    role,
                    spec,
                    name: label.to_owned(),
                    geometry,
                });
            }
            Ok(())
        };
        if let Some(row) = self.auto_roof {
            add(&building, row, Role::Projection, "")?;
            roofs = building.clone();
            assigned = building.clone();
        }
        for (i, p) in self.areas.iter().enumerate() {
            let area = Region::from_ring(&p.ring)?;
            ensure!(
                !area.subtract(&boundary).occupied(),
                "Außerhalb des Grundstücks / Fuori dal lotto · {}",
                i + 1
            );
            ensure!(
                !area.intersects(&assigned),
                "Überlappende Teilflächen / Superfici sovrapposte · {}",
                i + 1
            );
            let role = if p.row == 0 {
                Role::Excluded
            } else if p.roof {
                roofs = roofs.union(&area);
                Role::Roof
            } else {
                Role::Surface
            };
            add(&area, p.row, role, &p.name)?;
            assigned = assigned.union(&area);
        }
        ensure!(
            !building.subtract(&roofs).occupied(),
            "Dachflächen decken das Gebäude nicht ab / Le coperture non coprono l’edificio"
        );
        let rest = boundary.subtract(&assigned);
        if rest.occupied() {
            let row = self.remainder.with_context(|| {
                format!("Nicht zugeordnet / Non assegnata · {:.4} m²", rest.area())
            })?;
            add(&rest, row, Role::Remainder, "")?;
        }
        layout.reference_m2 = layout.area_m2 - layout.excluded_m2;
        let sum = layout.allocated.values().sum::<f64>();
        ensure!(
            layout.reference_m2 > 0.
                && (layout.reference_m2 - sum).abs() <= 1e-8 * sum.max(1.)
                && layout.allocated.keys().copied().collect::<BTreeSet<_>>() == self.rows(),
            "Flächenbilanz oder leere Zuordnung / Bilancio delle superfici o assegnazione vuota"
        );
        Ok(layout)
    }
}

/// Use the union of all above-ground contours. An inner courtyard stays open
/// unless another storey actually covers it. Real eaves may be added as roof
/// extensions, or replaced by an explicit surveyed outline.
pub fn contours(inv: &Inventory, ground: usize) -> Result<Vec<Vec<Pt>>> {
    let ext = inv
        .exterior
        .as_ref()
        .context("Außenmaße fehlen / Dimensioni esterne mancanti")?;
    let rings = ext
        .bands
        .range(ground..)
        .flat_map(|(_, b)| b.outer.iter())
        .cloned()
        .collect::<Vec<_>>();
    ensure!(
        !rings.is_empty(),
        "Gebäudeumriss fehlt / Sagoma edificio mancante"
    );
    Ok(rings)
}
pub(in crate::klimahaus) fn derive(
    inv: &Inventory,
    ground: usize,
    settings: &Settings,
) -> Result<Option<Layout>> {
    let Some(plot) = settings.parcel.as_ref() else {
        return Ok(None);
    };
    ensure!(
        !settings.envelope_manual,
        "Grundstück · Modellhülle erforderlich / Lotto · Involucro del modello necessario"
    );
    ensure!(
        !settings.fields.keys().any(|k| linked(k)),
        "Grundstück und manuelle Flächeneingaben / Lotto e superfici manuali"
    );
    let rings = contours(inv, ground)?;
    let layout = plot.layout(ground, &rings)?;
    if let Some(area) = solar::geometry(inv, ground).and_then(|b| b.footprint) {
        ensure!(
            (layout.projection_m2 - area).abs() <= 1e-5 * area.max(1.),
            "Gebäudeprojektion prüfen / Verificare proiezione edificio"
        );
    }
    Ok(Some(layout))
}

pub fn select(plot: &Plot, t: &Template, layout: &Layout) -> Result<Fields> {
    let options = |id: &str| t.options(&Fields::new(), &format!("{SHEET}!{id}"));
    let types = options("B16")?;
    let routes = options("G16")?;
    ensure!(
        types.len() == 14 && routes.len() == 6,
        "Wkw · Auswahllisten / Elenchi"
    );
    let mut out = Fields::new();
    for (&row, &area) in &layout.allocated {
        out.insert(format!("I{row}"), area.into());
        if row > 15 {
            let spec = plot.spec(row).context("Wkw")?;
            for (col, code, list) in [('B', spec.kind, &types), ('G', spec.route, &routes)] {
                let (_, caption) = list
                    .iter()
                    .find(|(i, _)| *i == code as usize)
                    .with_context(|| format!("Wkw · {col}{row}"))?;
                out.insert(format!("{col}{row}"), Input::Text(caption.clone()));
            }
        }
    }
    Ok(out)
}

pub(super) fn feed(t: &Template, plan: &mut Plan, cfg: &Settings) -> Result<()> {
    let Some(plot) = &cfg.parcel else {
        return Ok(());
    };
    let layout = plan.parcel.as_ref().context("Grundstück / Lotto")?;
    for (addr, v) in select(plot, t, layout)? {
        t.input(&format!("{SHEET}!{addr}"))?;
        plan.add(SHEET, &addr, v, "model");
    }
    Ok(())
}
