//! Compare the actual CAD thickness, the assigned physical assembly and
//! the measurement used for the exterior envelope. Millimetres throughout.
//! The existing 2 mm coordination tolerance is an internal modelling check,
//! not a compliance limit. Never write these observations back to the model.
use super::*;
use crate::{klimahaus::geometry::Gauge, library::components::wall};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Wall,
    Slab,
    Roof,
    Overhang,
    Foundation,
    Partition,
}

impl Kind {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Wall => l.t("Außenwand", "Parete esterna"),
            Self::Slab => l.t("Zwischendecke", "Solaio intermedio"),
            Self::Roof => l.t("Dach", "Tetto"),
            Self::Overhang => l.t("Decke über Außenluft", "Solaio verso esterno"),
            Self::Foundation => l.t("Erdreich", "Terreno"),
            Self::Partition => l.t("Zu unbeheizt", "Verso non riscaldato"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Difference,
    Missing,
    Datum,
    Model,
    Assembly,
}

impl State {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Difference => l.t("Abweichung", "Scostamento"),
            Self::Missing => l.t("Aufbau fehlt", "Stratigrafia mancante"),
            Self::Datum => l.t("Bezug F", "Quota F"),
            Self::Model => l.t("Abgestimmt", "Coerente"),
            Self::Assembly => l.t("Aus Aufbau", "Da stratigrafia"),
        }
    }
    pub fn open(self) -> bool {
        matches!(self, Self::Missing | Self::Difference)
    }
}

/// A group shares one storey, product, installation and a single set of measurements.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub floor: usize,
    pub kind: Kind,
    pub product: String,
    pub elements: Vec<String>,
    pub base_mm: Option<f64>,
    pub added_mm: f64,
    pub full_mm: Option<f64>,
    pub model_mm: Option<f64>,
    pub used_mm: Option<f64>,
    pub manual: bool,
    pub pitch_deg: f64,
    pub vertical_mm: Option<f64>,
    pub model_delta_mm: Option<f64>,
    pub used_delta_mm: Option<f64>,
    pub state: State,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Summary {
    pub rows: Vec<Row>,
}

impl Summary {
    pub fn count(&self) -> usize {
        self.rows.iter().map(|r| r.elements.len()).sum()
    }
    pub fn open(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.state.open())
            .map(|r| r.elements.len())
            .sum()
    }
    /// A manual roof gauge applies to all exterior roof patches. A
    /// supplemental finish therefore needs one shared, explicit dimension.
    /// Without finishes the gauge can be cleared to use each assigned part.
    pub fn roof_change(&self) -> Option<RoofChange> {
        let roofs = self
            .rows
            .iter()
            .filter(|r| r.kind == Kind::Roof)
            .collect::<Vec<_>>();
        let first = roofs.first()?.full_mm?;
        if roofs
            .iter()
            .any(|r| !r.full_mm.is_some_and(|v| (0.1..=10_000.).contains(&v)))
        {
            return None;
        }
        if roofs.iter().all(|r| r.added_mm == 0.) {
            return roofs
                .iter()
                .any(|r| r.manual)
                .then_some(RoofChange::Assigned);
        }
        (roofs
            .iter()
            .all(|r| r.full_mm.is_some_and(|mm| (mm - first).abs() < 1e-8))
            && roofs
                .iter()
                .any(|r| r.used_delta_mm.is_some_and(|mm| mm.abs() > 1e-8)))
        .then_some(RoofChange::All(first))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoofChange {
    Assigned,
    All(f64),
}

impl RoofChange {
    pub fn apply(self, draft: &mut Settings) {
        let mut gauge = draft.exterior().unwrap_or_default();
        gauge.roof_depth_mm = match self {
            Self::Assigned => None,
            Self::All(mm) => Some(mm),
        };
        draft.gauge = Some(gauge);
        draft.surfaces_confirmed = false;
        draft.reference = None;
    }
}

pub const COORDINATION_MM: f64 = 2.;

fn delta(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    let v = a? - b?;
    Some(if v.abs() < 1e-8 { 0. } else { v })
}

#[derive(Clone, Copy, Debug, Default)]
struct Link {
    model: Option<f64>,
    manual: Option<f64>,
    pitch: f64,
}

fn entry(
    floor: usize,
    kind: Kind,
    product: &str,
    link: Link,
    base: Option<f64>,
    extra: f64,
) -> Row {
    let full = base.map(|v| v + extra);
    // Axis-based wall and floor dimensions come from the CAD model.
    // The foundation reference may intentionally be inside the assembly.
    let used = match kind {
        Kind::Wall | Kind::Slab => link.model.or(base),
        Kind::Partition if link.model.is_some() => link.model,
        _ => link.manual.or(base).or(link.model),
    };
    let vertical = match kind {
        Kind::Wall | Kind::Partition => None,
        _ => used
            .map(|v| v / link.pitch.to_radians().cos())
            .filter(|v| v.is_finite()),
    };
    let model_delta = delta(full, link.model);
    let used_delta = if kind == Kind::Foundation && link.manual.is_some() {
        None
    } else {
        delta(full, used)
    };
    let state = if full.is_none() {
        State::Missing
    } else if [model_delta, used_delta]
        .into_iter()
        .flatten()
        .any(|d| d.abs() > COORDINATION_MM + 1e-8)
    {
        State::Difference
    } else if kind == Kind::Foundation {
        State::Datum
    } else if link.model.is_some() || link.manual.is_some() {
        State::Model
    } else {
        State::Assembly
    };
    Row {
        floor,
        kind,
        product: product.into(),
        elements: vec![],
        base_mm: base,
        added_mm: extra,
        full_mm: full,
        model_mm: link.model,
        used_mm: used,
        manual: link.manual.is_some(),
        pitch_deg: link.pitch,
        vertical_mm: vertical,
        model_delta_mm: model_delta,
        used_delta_mm: used_delta,
        state,
    }
}

// Group at a millionth of a millimetre. This only removes noise between
// equivalent CAD heights and never rounds the underlying numbers for checks.
fn key(v: Option<f64>) -> Option<i64> {
    v.map(|d| (d * 1e6).round() as i64)
}

pub fn read(c: &Case, settings: &Settings) -> Option<Summary> {
    if settings.envelope_manual {
        return None;
    }
    let gauge = settings.exterior().or_else(|| {
        c.model
            .shell
            .boundary
            .insulated_roof
            .is_some()
            .then(Gauge::default)
    })?;
    let thermal = adjacent::thermal(c, settings);
    let c = thermal.as_ref();
    let m = &c.model;
    let heated = |i: usize| {
        m.zones
            .get(i)
            .is_some_and(|z| z.inside && !m.shell.boundary.unheated.contains(&z.id))
    };
    let mut groups = BTreeMap::new();
    let placed = cladding::Placements::new(c, Some(settings));
    let mut add = |floor: usize, kind: Kind, id: String, caption: String, link: Link| {
        let product = c
            .parts
            .assignments
            .get(&id)
            .map(String::as_str)
            .unwrap_or_default();
        let base = c.parts.get(&id).map(|p| p.part.width()).filter(|v| *v > 0.);
        let extra = placed
            .get(&id)
            .and_then(|p| p.choice)
            .map(|s| s.extra.iter().map(|v| v.mm).sum::<f64>())
            .unwrap_or_default();
        let group = (
            floor,
            kind,
            product.to_owned(),
            key(link.model),
            key(link.manual),
            key(Some(link.pitch)),
            key(Some(extra)),
        );
        let row = groups
            .entry(group)
            .or_insert_with(|| entry(floor, kind, product, link, base, extra));
        row.elements.push(caption);
    };
    let mut seen = BTreeSet::new();
    for f in &m.faces {
        let front = heated(f.from);
        if front == f.to.is_some_and(heated) {
            continue;
        }
        let Some(z) = m.zones.get(if front { f.from } else { f.to? }) else {
            continue;
        };
        let id = wall(f.wall, f.outside());
        if !seen.insert((z.floor, id.clone(), key(Some(f.thickness * 1000.)))) {
            continue;
        }
        add(
            z.floor,
            if f.outside() {
                Kind::Wall
            } else {
                Kind::Partition
            },
            id.clone(),
            id,
            Link {
                model: (!m.free_depth).then_some(f.thickness * 1000.),
                ..Default::default()
            },
        );
    }
    for (i, d) in m.deck_rows().into_iter().enumerate() {
        let front = heated(d.from);
        let back = d.to.is_some_and(heated);
        if !front && !back {
            continue;
        }
        let id = m.slab_key(d);
        let mut link = Link::default();
        let z = m.zones.get(if front { d.from } else { d.to? })?;
        let (floor, kind) = if let Some(other) = d.to {
            if front && back {
                let (lo, hi) = if d.top {
                    (d.from, other)
                } else {
                    (other, d.from)
                };
                let lo = m.zones.get(lo)?;
                let hi = m.zones.get(hi)?;
                if !m.free_depth {
                    link.model = Some((hi.z - lo.z - lo.height).max(0.) * 1000.);
                }
                (lo.floor, Kind::Slab)
            } else {
                (z.floor, Kind::Partition)
            }
        } else if d.top {
            link.manual = gauge.roof_depth_mm;
            if let Some(roof) = m.shell.roof(z.floor) {
                link.model = Some(roof.depth * 1000.);
                link.pitch = roof.pitch.abs();
            }
            (z.floor, Kind::Roof)
        } else if z.floor <= m.shell.ground {
            link.manual = gauge.floor_depth_mm;
            (z.floor, Kind::Foundation)
        } else {
            (z.floor, Kind::Overhang)
        };
        add(floor, kind, id, format!("D-{:02}", i + 1), link);
    }
    let mut rows = groups.into_values().collect::<Vec<_>>();
    rows.sort_by_key(|r| (r.state, r.floor, r.kind));
    (!rows.is_empty()).then_some(Summary { rows })
}

pub fn export(dir: &Path, s: Option<&Summary>, l: Lang) -> Result<()> {
    let Some(s) = s else { return Ok(()) };
    let mut w = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Planmasse.csv"))?;
    w.write_record([
        l.t("Geschoss", "Piano"),
        l.t("Element", "Elemento"),
        l.t("Lage", "Posizione"),
        l.t("Aufbau", "Stratigrafia"),
        l.t("Aufbau mm", "Strati mm"),
        l.t("Ergänzung mm", "Integrazione mm"),
        l.t("Gesamt mm", "Totale mm"),
        l.t("Modell mm", "Modello mm"),
        l.t("Bezug mm", "Riferimento mm"),
        l.t("Manuell", "Manuale"),
        l.t("Neigung °", "Pendenza °"),
        l.t("Lotrecht mm", "Verticale mm"),
        l.t("Gesamt − Modell mm", "Totale − modello mm"),
        l.t("Gesamt − Bezug mm", "Totale − riferimento mm"),
        l.t("Prüfung", "Verifica"),
    ])?;
    let value = |v: Option<f64>| v.map(|d| l.num(d, 6)).unwrap_or_default();
    for q in &s.rows {
        for id in &q.elements {
            w.write_record([
                q.floor.to_string().as_str(),
                id,
                q.kind.label(l),
                &q.product,
                &value(q.base_mm),
                &value(Some(q.added_mm)),
                &value(q.full_mm),
                &value(q.model_mm),
                &value(q.used_mm),
                if q.manual { "1" } else { "0" },
                &value((q.kind == Kind::Roof).then_some(q.pitch_deg)),
                &value(q.vertical_mm),
                &value(q.model_delta_mm),
                &value(q.used_delta_mm),
                q.state.label(l),
            ])?;
        }
    }
    w.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coordination_does_not_change_the_measured_reference() {
        let link = Link {
            model: Some(360.),
            manual: Some(486.),
            pitch: 35.,
        };
        let r = entry(1, Kind::Roof, "Roof", link, Some(486.), 22.);
        assert_eq!(r.full_mm, Some(508.));
        assert_eq!(r.model_delta_mm, Some(148.));
        assert_eq!(r.used_delta_mm, Some(22.));
        assert_eq!(r.state, State::Difference);
        assert!((r.vertical_mm.unwrap() - 486. / 35f64.to_radians().cos()).abs() < 1e-8);
        let foundation = entry(
            0,
            Kind::Foundation,
            "Slab",
            Link {
                manual: Some(145.),
                ..Default::default()
            },
            Some(422.),
            0.,
        );
        assert_eq!(foundation.state, State::Datum);
        assert!(foundation.used_delta_mm.is_none());
        assert_eq!(foundation.vertical_mm, Some(145.));
        let slab = |v| {
            entry(
                0,
                Kind::Slab,
                "Upper",
                Link {
                    model: Some(330.),
                    ..Default::default()
                },
                v,
                0.,
            )
        };
        assert_eq!(slab(Some(328.)).state, State::Model);
        assert_eq!(slab(Some(332.)).state, State::Model);
        assert_eq!(slab(Some(327.999)).state, State::Difference);
        assert_eq!(slab(None).state, State::Missing);
        assert_eq!(slab(Some(325.)).model_delta_mm, Some(-5.));
        assert_eq!(slab(Some(340.)).model_delta_mm, Some(10.));
    }

    #[test]
    fn one_manual_gauge_cannot_fit_different_roofs() {
        let roof = |base, extra| {
            entry(
                1,
                Kind::Roof,
                "Roof",
                Link {
                    model: Some(360.),
                    manual: Some(360.),
                    pitch: 35.,
                },
                Some(base),
                extra,
            )
        };
        let mut s = Summary {
            rows: vec![roof(486., 22.)],
        };
        let change = s.roof_change().unwrap();
        assert_eq!(change, RoofChange::All(508.));
        let mut cfg = Settings {
            surfaces_confirmed: true,
            ..Default::default()
        };
        change.apply(&mut cfg);
        assert_eq!(cfg.exterior().unwrap().roof_depth_mm, Some(508.));
        assert!(!cfg.surfaces_confirmed);
        s.rows.push(roof(330.2, 22.));
        assert_eq!(s.roof_change(), None);
        s.rows = vec![roof(486., 0.), roof(330.2, 0.)];
        assert_eq!(s.roof_change(), Some(RoofChange::Assigned));
        s.roof_change().unwrap().apply(&mut cfg);
        assert!(cfg.exterior().unwrap().roof_depth_mm.is_none());
        s.rows[0].full_mm = None;
        assert!(s.roof_change().is_none());
    }
}
