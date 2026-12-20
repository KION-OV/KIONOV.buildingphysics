//! Thermal shell. Draw only the wall portions that separate a heated
//! space from its surroundings. Rows keep both the drawing ID and the
//! identifier used by the static input, including a possible buffer room.
use super::*;
use serde::Deserialize;

mod layout;
pub(crate) use layout::{Page, pages};

pub(crate) struct Facet {
    first: usize,
    count: usize,
    pub key: String,
    pub construction: String,
    pub shapes: Vec<Shape>,
}

impl Facet {
    pub(in crate::klimahaus) fn new(
        m: &Model,
        idx: usize,
        room: usize,
        ext: Option<&geometry::Exterior>,
        settings: &static137::Settings,
        first: usize,
    ) -> Self {
        let f = &m.faces[idx];
        let key = crate::library::components::wall(f.wall, f.outside());
        let other =
            f.to.map(|to| if room == f.from { to } else { f.from })
                .filter(|&j| settings.adjacent.contains_key(&m.zones[j].id));
        let construction = key;
        let key = static137::adjacent::label(&construction, other);
        Self {
            first,
            count: 1 + f.openings.len(),
            key,
            construction,
            shapes: views::elevations(m, ext, idx, room),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Wall,
    Window,
    Door,
    Deck,
    Shaft,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Row {
    pub id: String,
    pub floor: usize,
    pub zone: String,
    pub boundary: String,
    pub source: String,
    pub kind: Kind,
    pub key: String,
    pub host: Option<String>,
    /// Gross area of a wall portion, or the area of an individual
    /// opening, roof panel, floor, ceiling or stairwell.
    pub gross_m2: f64,
    pub openings_m2: f64,
    /// Contribution to the sum of heat transferring surfaces.
    pub area_m2: f64,
    /// Independent area of the vertical projection. Deck areas are
    /// scheduled separately; horizontal projection is not a roof area.
    pub drawn_m2: Option<f64>,
    pub width_m: Option<f64>,
    pub height_m: Option<f64>,
    pub azimuth: Option<f64>,
    pub tilt_deg: f64,
}
impl Row {
    pub fn vertical(&self) -> bool {
        matches!(self.kind, Kind::Wall | Kind::Door | Kind::Window)
    }
    pub fn checked(&self) -> bool {
        !self.vertical() || self.drawn_m2.is_some_and(|x| close(x, self.gross_m2))
    }
}
pub(crate) fn close(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-6 + 1e-8 * a.abs().max(b.abs())
}

fn projected(s: &Shape) -> Option<f64> {
    if !s.closed || s.points.len() < 3 {
        return None;
    }
    let origin = s.points[0].v();
    let area = s.points[1..]
        .windows(2)
        .map(|pair| (pair[0].v() - origin).perp_dot(pair[1].v() - origin))
        .sum::<f64>()
        .abs()
        * 0.5;
    (area.is_finite() && area > 1e-10).then_some(area)
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Summary {
    pub floor: usize,
    pub wall_m2: f64,
    pub openings_m2: f64,
    pub opaque_m2: f64,
    pub horizontal_m2: f64,
    pub envelope_m2: f64,
    pub model_m2: f64,
    pub equal: bool,
    pub projections_equal: bool,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Schedule {
    pub schema: String,
    pub model: String,
    pub case: String,
    pub project: String,
    pub rows: Vec<Row>,
    pub floors: Vec<Summary>,
    pub envelope_m2: f64,
    pub model_m2: f64,
    pub equal: bool,
}
impl Schedule {
    pub fn derive(inv: &Inventory) -> Result<Self> {
        let mut rows = Vec::with_capacity(inv.surfaces.len());
        // Wall portions and their openings are registered together before
        // any floor areas are processed. A missing projection never shifts
        // the next opening to a different wall.
        for f in &inv.facets {
            ensure!(
                f.first == rows.len(),
                "Zuordnung / Associazione · {}",
                f.key
            );
            let block = inv
                .surfaces
                .get(f.first..f.first + f.count)
                .context("Wandabschnitt / Sezione parete")?;
            let openings = block[1..].iter().fold(0., |a, r| a + r.area_m2);
            for (i, s) in block.iter().enumerate() {
                let kind = if i == 0 {
                    Kind::Wall
                } else if s.id.starts_with("F-") {
                    Kind::Window
                } else {
                    Kind::Door
                };
                let cut = if i == 0 { openings } else { 0. };
                let shape = f
                    .shapes
                    .get(i)
                    .filter(|q| q.label == s.id && q.floor == s.floor && q.key == s.source);
                rows.push(Row::from_surface(
                    s,
                    kind,
                    if i == 0 { f.key.clone() } else { s.id.clone() },
                    (i > 0).then(|| f.key.clone()),
                    cut,
                    shape,
                ));
            }
        }
        for s in &inv.surfaces[rows.len()..] {
            let kind = if s.source.starts_with("A5/") {
                Kind::Shaft
            } else {
                Kind::Deck
            };
            rows.push(Row::from_surface(s, kind, s.id.clone(), None, 0., None));
        }
        let mut floors = vec![];
        for (&floor, q) in &inv.floors {
            let mut wall = 0.;
            let mut horizontal = 0.;
            let mut openings = 0.;
            let mut cut = 0.;
            let mut opaque = 0.;
            let mut projections_equal = true;
            for row in rows.iter().filter(|r| r.floor == floor) {
                projections_equal &= row.checked();
                match row.kind {
                    Kind::Wall => {
                        wall += row.gross_m2;
                        opaque += row.area_m2;
                        cut += row.openings_m2
                    }
                    Kind::Window | Kind::Door => openings += row.area_m2,
                    Kind::Deck | Kind::Shaft => horizontal += row.area_m2,
                }
            }
            let envelope_m2 = wall + horizontal;
            let equal = close(wall, q.wall_m2)
                && close(wall, opaque + openings)
                && close(opaque, q.opaque_m2)
                && close(openings, cut)
                && close(openings, q.windows_m2 + q.doors_m2)
                && close(horizontal, q.horizontal_m2)
                && close(envelope_m2, q.surface());
            floors.push(Summary {
                floor,
                wall_m2: wall,
                openings_m2: openings,
                opaque_m2: opaque,
                horizontal_m2: horizontal,
                envelope_m2,
                model_m2: q.surface(),
                equal,
                projections_equal,
            });
        }
        let envelope_m2 = floors.iter().map(|q| q.envelope_m2).sum();
        let model_m2 = inv.totals.surface();
        let equal = floors.iter().all(|q| q.equal) && close(envelope_m2, model_m2);
        Ok(Self {
            schema: "kionov.klimahaus.envelope/1".into(),
            project: inv.project.clone(),
            case: inv.case.clone(),
            model: inv.fingerprint.clone(),
            rows,
            floors,
            envelope_m2,
            model_m2,
            equal,
        })
    }
    pub fn export(&self, dir: &Path, sheets: &[Page]) -> Result<()> {
        let dir = dir.join("Flaechenplaene");
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(dir.join("Huellflaechen.csv"))?;
        for row in &self.rows {
            csv.serialize(row)?
        }
        csv.flush()?;
        fs::write(
            dir.join("Huellflaechen.json"),
            serde_json::to_vec_pretty(self)?,
        )?;
        fs::write(
            dir.join("Wandansichten.json"),
            serde_json::to_vec_pretty(sheets)?,
        )?;
        for p in sheets {
            p.drawing(&dir)?
        }
        Ok(())
    }
}
impl Row {
    fn from_surface(
        s: &Surface,
        kind: Kind,
        key: String,
        host: Option<String>,
        openings_m2: f64,
        shape: Option<&Shape>,
    ) -> Self {
        let opening = shape.filter(|q| host.is_some() && q.points.len() == 4);
        Self {
            id: s.id.clone(),
            floor: s.floor,
            zone: s.zone.clone(),
            boundary: s.boundary.to_owned(),
            source: s.source.clone(),
            kind,
            key,
            host,
            gross_m2: s.area_m2 + openings_m2,
            openings_m2,
            area_m2: s.area_m2,
            drawn_m2: shape.and_then(projected),
            width_m: opening.map(|q| (q.points[1].x - q.points[0].x).abs()),
            height_m: opening.map(|q| (q.points[2].y - q.points[1].y).abs()),
            azimuth: s.azimuth,
            tilt_deg: s.tilt_deg,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn translation_does_not_change_wall_area() {
        let mut s = Shape {
            floor: 0,
            layer: "KH-WALL",
            closed: true,
            anchor: Pt { x: 0., y: 0. },
            label: "W-7".into(),
            key: "test".into(),
            points: vec![],
        };
        for (x, y) in [(0., 0.), (6., 0.), (6., 2.), (3., 4.), (0., 2.)] {
            s.points.push(Pt {
                x: x + 1e8,
                y: y - 2e8,
            });
        }
        assert!(close(projected(&s).unwrap(), 18.));
        s.points.reverse();
        assert!(close(projected(&s).unwrap(), 18.));
        s.closed = false;
        assert!(projected(&s).is_none());
    }
}
