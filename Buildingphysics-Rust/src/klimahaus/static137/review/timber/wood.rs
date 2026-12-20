//! Model-based worksheet proposal for the separate Agency CO₂-Tool Wood.
//! Material names and model densities never select an eligible product.
use super::*;
use crate::{klimahaus::assemblies, library::components::Kind as Element};

mod book;
mod output;
pub use book::{Catalog, PRODUCT, URL, install, local_path, open};
pub use output::write;
pub const CAPACITY: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Treatment {
    /// One-based selections from the pinned edition. Zero remains undecided.
    pub component: u8,
    pub layer: u8,
    pub material: u8,
    pub checked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub digest: String,
    /// None means explicitly omitted. No decision at all means unreviewed.
    pub treatment: Option<Treatment>,
}

pub type Choices = BTreeMap<String, Decision>;

pub fn validate(map: &Choices) -> Result<()> {
    ensure!(
        map.len() <= 25000
            && map.iter().all(|(k, d)| {
                !k.trim().is_empty()
                    && k.len() <= 512
                    && !k.chars().any(char::is_control)
                    && hex(&d.digest)
                    && d.treatment.as_ref().is_none_or(|m| {
                        m.component <= 7
                            && m.layer <= 6
                            && m.material <= 22
                            && (!m.checked || (m.component > 0 && m.layer > 0 && m.material > 0))
                    })
            }),
        "CO₂-Tool Wood · Zuordnung / Associazione"
    );
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    pub key: String,
    pub digest: String,
    pub product: String,
    pub kind: Element,
    pub floor: usize,
    pub layer: usize,
    pub path: usize,
    pub material: String,
    pub name: String,
    pub positions: usize,
    pub area_m2: f64,
    pub fraction: f64,
    pub thickness_m: f64,
    pub model_kg: f64,
}
impl Line {
    pub fn treated_m2(&self) -> f64 {
        self.area_m2 * self.fraction
    }
    pub fn volume_m3(&self) -> f64 {
        self.treated_m2() * self.thickness_m
    }
    pub fn component(&self) -> u8 {
        match self.kind {
            Element::Wall => 1,
            Element::Slab | Element::Floor => 2,
            Element::Partition => 3,
            _ => 0,
        }
    }
    pub fn component_allowed(&self, option: u8) -> bool {
        match self.kind {
            Element::Roof => matches!(option, 4 | 5),
            _ => option != 0 && option == self.component(),
        }
    }
    pub fn start(&self) -> Treatment {
        Treatment {
            component: self.component(),
            ..Default::default()
        }
    }
    /// Reject combinations explicitly outside Annex 11. Actual use, source,
    /// structural necessity and certification still require project evidence.
    pub fn compatible(&self, m: &Treatment) -> bool {
        if !self.component_allowed(m.component)
            || !(1..=22).contains(&m.material)
            || !self.volume_m3().is_finite()
            || self.volume_m3() <= 0.
        {
            return false;
        }
        let insulation = matches!(m.material, 16..=22);
        match m.layer {
            1 | 2 => !insulation,
            3 => !insulation && matches!(self.kind, Element::Wall | Element::Partition),
            4 => !insulation && self.kind == Element::Wall,
            5 | 6 => {
                insulation
                    && matches!(
                        self.kind,
                        Element::Wall | Element::Floor | Element::Roof | Element::Slab
                    )
            }
            _ => false,
        }
    }
    pub fn decide(&self, treatment: Option<Treatment>) -> Decision {
        Decision {
            digest: self.digest.clone(),
            treatment,
        }
    }
    pub fn status(&self, choices: &Choices) -> State {
        match choices.get(&self.key) {
            None => State::Open,
            Some(d) if self.digest != d.digest => State::Stale,
            Some(Decision {
                treatment: None, ..
            }) => State::Omitted,
            Some(Decision {
                treatment: Some(m), ..
            }) if m.checked && self.compatible(m) => State::Selected,
            Some(_) => State::Incomplete,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Open,
    Stale,
    Incomplete,
    Omitted,
    Selected,
}
impl State {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Open => l.t("Offen", "Aperto"),
            Self::Stale => l.t("Geändert", "Modificato"),
            Self::Incomplete => l.t("Zu prüfen", "Da verificare"),
            Self::Omitted => l.t("Ausgenommen", "Escluso"),
            Self::Selected => l.t("Angesetzt", "Incluso"),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Schedule {
    pub lines: Vec<Line>,
    pub unassigned: Vec<String>,
}

impl Schedule {
    pub fn gather(p: &Project, c: &Case, floors: &[Floor]) -> Self {
        let source = assemblies::Schedule::collect(c);
        let mut list = Self {
            unassigned: source.unassigned.into_iter().map(|q| q.key).collect(),
            ..Default::default()
        };
        for obj in source.components {
            let mut levels = BTreeMap::<usize, Vec<_>>::new();
            for pos in &obj.positions {
                levels
                    .entry(pos.floor)
                    .or_default()
                    .push((&pos.key, pos.area_m2));
            }
            let product_hash = store::fingerprint(&c.parts.products[&obj.product]);
            for (floor, mut positions) in levels {
                positions.sort_by_key(|(k, _)| *k);
                let area_m2 = positions.iter().map(|(_, a)| *a).sum::<f64>();
                let floor_hash = floors
                    .iter()
                    .find(|f| f.floor == floor)
                    .map(|f| &f.geometry);
                let digest = store::fingerprint(&(
                    book::HASH,
                    &p.uid,
                    &c.name,
                    &obj.product,
                    &product_hash,
                    floor,
                    floor_hash,
                    &positions,
                ));
                for course in &obj.courses {
                    for (i, piece) in course.paths.iter().enumerate() {
                        let layer = course.number;
                        let path = i + 1;
                        let thickness_m = course.mm / 1000.;
                        let fraction = piece.fraction;
                        let key = format!("{}/{floor}/{layer}/{path}", obj.product);
                        let model_kg = area_m2 * fraction * thickness_m * piece.density_kg_m3;
                        let line_hash = store::fingerprint(&(&digest, &key, &piece.material));
                        list.lines.push(Line {
                            key,
                            digest: line_hash,
                            product: obj.product.clone(),
                            kind: obj.kind,
                            floor,
                            layer,
                            path,
                            material: piece.material.clone(),
                            name: piece.name.clone(),
                            positions: positions.len(),
                            area_m2,
                            fraction,
                            thickness_m,
                            model_kg,
                        });
                    }
                }
            }
        }
        list
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Term {
    pub de: String,
    pub it: String,
}
impl Term {
    pub fn label(&self, l: Lang) -> &str {
        l.t(&self.de, &self.it)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub line: Line,
    pub state: State,
    pub treatment: Option<Treatment>,
    /// An actual row number only after the entire proposal has recalculated.
    pub row: Option<usize>,
    pub fields: Option<[Term; 3]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Material {
    pub option: u8,
    pub label: Term,
    pub row: usize,
    pub volume_m3: f64,
    pub model_kg: f64,
    pub kg: f64,
    pub dry_kg: f64,
    pub co2_kg: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Totals {
    pub source: String,
    pub materials: Vec<Material>,
    pub model_kg: f64,
    pub kg: f64,
    pub dry_kg: f64,
    pub co2_t: f64,
    pub co2_t_m2: f64,
    pub kg_m2: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pending,
    Limit,
    Area,
    File,
    Invalid,
    Partial,
    Calculated,
}
impl Status {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Pending => l.t("Keine Schicht angesetzt", "Nessuno strato incluso"),
            Self::Limit => l.t("Mehr als 200 Eingabezeilen", "Oltre 200 righe di input"),
            Self::Area => l.t("Bezugsfläche fehlt", "Manca la superficie di riferimento"),
            Self::File => l.t(
                "Originaldatei fehlt oder wurde geändert",
                "File originale mancante o modificato",
            ),
            Self::Invalid => l.t("Rechenwerte prüfen", "Verificare i risultati"),
            Self::Partial => l.t("Teilmenge aus dem Modell", "Quantità parziale del modello"),
            Self::Calculated => l.t(
                "Modellpositionen berechnet",
                "Posizioni di modello calcolate",
            ),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Proposal {
    pub entries: Vec<Entry>,
    pub unassigned: Vec<String>,
    pub unknown: Vec<String>,
    pub selected: usize,
    pub omitted: usize,
    pub open: usize,
    pub area_m2: Option<f64>,
    pub area_from_model: bool,
    pub confirmed_area: bool,
    pub entered_kg: Option<f64>,
    pub delta_kg: Option<f64>,
    pub status: Status,
    pub totals: Option<Totals>,
}
impl Proposal {
    fn new(schedule: Schedule, area: &Summary, audit: &Audit) -> Self {
        let choices = &audit.wood;
        let mut selected = 0;
        let mut omitted = 0;
        let mut orphan: BTreeSet<_> = choices.keys().cloned().collect();
        let mut entries = Vec::with_capacity(schedule.lines.len());
        for line in schedule.lines {
            orphan.remove(&line.key);
            let state = line.status(choices);
            selected += usize::from(state == State::Selected);
            omitted += usize::from(state == State::Omitted);
            let treatment = choices.get(&line.key).and_then(|d| d.treatment.clone());
            entries.push(Entry {
                line,
                state,
                treatment,
                row: None,
                fields: None,
            });
        }
        let open = entries.len() - selected - omitted + orphan.len() + schedule.unassigned.len();
        let area_m2 = area
            .entered_m2
            .or(area.above_m2)
            .filter(|x| x.is_finite() && *x > 0.);
        let status = if selected > CAPACITY {
            Status::Limit
        } else if selected == 0 {
            Status::Pending
        } else if area_m2.is_none() {
            Status::Area
        } else {
            Status::File
        };
        Self {
            entries,
            unassigned: schedule.unassigned,
            unknown: orphan.into_iter().collect(),
            selected,
            omitted,
            open,
            area_m2,
            area_from_model: area.entered_m2.is_none(),
            confirmed_area: area.comparable()
                && area.difference_m2.is_some_and(|x| x.abs() <= 0.005 + 1e-9),
            entered_kg: audit.value("wood_kg"),
            delta_kg: None,
            status,
            totals: None,
        }
    }

    fn evaluate(&mut self, book: &book::Tool) -> Result<()> {
        if self.status != Status::File {
            return Ok(());
        }
        self.status = Status::Invalid;
        let area = self.area_m2.context("E11")?;
        let items: Vec<_> = self
            .entries
            .iter()
            .filter(|v| v.state == State::Selected)
            .map(|v| (&v.line, v.treatment.as_ref().unwrap()))
            .collect();
        let totals = book.evaluate(&items, area, Lang::De)?;
        let fields = items
            .iter()
            .map(|(_, m)| book.catalog.fields(m))
            .collect::<Result<Vec<_>>>()?;
        for (i, (entry, names)) in self
            .entries
            .iter_mut()
            .filter(|v| v.state == State::Selected)
            .zip(fields)
            .enumerate()
        {
            entry.row = Some(i + 4);
            entry.fields = Some(names);
        }
        self.delta_kg = self.entered_kg.map(|x| x - totals.kg);
        self.totals = Some(totals);
        self.status = if self.open > 0 || !self.confirmed_area {
            Status::Partial
        } else {
            Status::Calculated
        };
        Ok(())
    }
    pub fn from_case(
        p: &Project,
        c: &Case,
        floors: &[Floor],
        area: &Summary,
        audit: &Audit,
    ) -> Self {
        let mut proposal = Self::new(Schedule::gather(p, c, floors), area, audit);
        if proposal.status == Status::File
            && let Ok(tool) = open()
        {
            // The optional tool must not invalidate an independent ProCasaClima
            // calculation. A failed worksheet never retains rows or quantities.
            let _ = proposal.evaluate(&tool);
        }
        proposal
    }
}

#[cfg(test)]
mod tests;
