//! Independent sections through the heated envelope. The plan is rotated
//! into the direction of fall. Between two vertices (and on either side of
//! the ridge) both depth and outside height vary linearly.
use super::*;
use glam::DVec2;
mod decks;
mod drawing;
mod export;
mod interior;
mod projection;
pub(crate) use interior::{before_stair, inside_group, net_contour};
pub(crate) use projection::projections;
#[cfg(test)]
mod tests;

pub(crate) struct Cell {
    pub index: usize,
    pub key: String,
    pub floor: usize,
    pub base_m: f64,
    pub height_m: f64,
    pub net_m3: f64,
    pub net_ring: Option<Vec<Pt>>,
}

fn close(x: f64, expected: f64) -> bool {
    (x - expected).abs() <= 0.00005 + 1e-7 * expected.abs()
}

#[derive(Clone, Copy, Serialize, Debug)]
pub(crate) struct Profile {
    pub base_m: f64,
    pub top_m: f64,
    pub normal: [f64; 2],
    pub ridge_m: f64,
    pub pitch_deg: f64,
}
impl Profile {
    fn height(self, x: f64) -> f64 {
        self.top_m - self.base_m - self.pitch_deg.to_radians().tan() * (x - self.ridge_m).abs()
    }
    fn same(self, p: Self) -> bool {
        [
            self.base_m - p.base_m,
            self.top_m - p.top_m,
            self.normal[0] - p.normal[0],
            self.normal[1] - p.normal[1],
            self.ridge_m - p.ridge_m,
            self.pitch_deg - p.pitch_deg,
        ]
        .iter()
        .all(|d| d.abs() < 1e-8)
    }
}

#[derive(Serialize, Debug)]
pub(crate) struct Part {
    pub id: String,
    pub room: Option<usize>,
    pub strip: Strip,
    pub profile: Profile,
    pub height_m: [f64; 2],
    pub projection_m2: f64,
    pub volume_m3: f64,
}

fn cut(part: Strip, from: f64, to: f64) -> Strip {
    let edge =
        |v: [f64; 2]| [from, to].map(|x| v[0] + (v[1] - v[0]) * ((x - part.x0) / part.width()));
    Strip {
        x0: from,
        x1: to,
        bottom: edge(part.bottom),
        top: edge(part.top),
    }
}

fn section(rings: &[&[Pt]], p: Profile, room: Option<usize>, output: &mut Vec<Part>) -> Option<()> {
    let n = DVec2::from_array(p.normal);
    if !n.is_finite() || (n.length() - 1.).abs() > 1e-6 || p.pitch_deg.abs() >= 89. {
        return None;
    }
    let coords: Vec<_> = rings
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|q| Pt {
                    x: n.dot(q.v()),
                    y: n.perp_dot(q.v()),
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let strips = partition::split(&coords.iter().map(Vec::as_slice).collect::<Vec<_>>())?;
    for strip in strips {
        let mut cuts = vec![strip.x0];
        if p.pitch_deg != 0. && p.ridge_m > strip.x0 + 1e-9 && p.ridge_m < strip.x1 - 1e-9 {
            cuts.push(p.ridge_m);
        }
        cuts.push(strip.x1);
        for span in cuts.windows(2) {
            let s = cut(strip, span[0], span[1]);
            let (h0, h1) = (p.height(s.x0), p.height(s.x1));
            if h0.min(h1) <= 0. || !h0.is_finite() || !h1.is_finite() {
                return None;
            }
            let (d0, d1) = (s.height(0), s.height(1));
            // Prismoidal formula. Multiplying the mean depth by the mean
            // height is wrong when a trapezoid lies under a sloping roof.
            let v = s.width() / 6. * (d0 * h0 + (d0 + d1) * (h0 + h1) + d1 * h1);
            if !(v.is_finite() && v > 0.) || output.len() >= 16000 {
                return None;
            }
            output.push(Part {
                id: format!("V{:02}", output.len() + 1),
                room,
                strip: s,
                profile: p,
                height_m: [h0, h1],
                projection_m2: s.area(),
                volume_m3: v,
            });
        }
    }
    Some(())
}

struct Base<'a> {
    cell: &'a Cell,
    profile: Profile,
    footprint_m2: f64,
    rings: Vec<&'a [Pt]>,
    stepped: bool,
    enclosed: bool,
}

fn sources(inv: &Inventory, floor: usize) -> Option<Vec<Base<'_>>> {
    let axes: BTreeMap<_, _> = inv
        .shapes
        .iter()
        // Enclosed ancillary rooms keep their gross volume (A.7), even
        // though the visible plan identifies these rooms as KH-COLD.
        // Only cells of the heated contour can select a matching outline.
        .filter(|s| s.floor == floor && matches!(s.layer, "KH-ZONE" | "KH-COLD") && s.closed)
        .map(|s| (s.key.as_str(), s.points.as_slice()))
        .collect();
    let mut list = vec![];
    for cell in inv.cells.iter().filter(|z| z.floor == floor) {
        let i = cell.index;
        let outer = inv.exterior.as_ref();
        let prism = outer.and_then(|e| e.prisms.get(i));
        let axis = *axes.get(cell.key.as_str())?;
        let mut rings = vec![axis];
        let mut footprint_m2 = area(axis);
        if let Some(q) = prism {
            for edge in &q.edges {
                rings.push(edge.as_slice());
                footprint_m2 += area(edge);
            }
        }
        let [below, above] = prism.map_or([0.; 2], |q| q.allowance_m);
        let mut profile = Profile {
            base_m: cell.base_m - below,
            top_m: cell.base_m + cell.height_m + above,
            normal: [1., 0.],
            ridge_m: 0.,
            pitch_deg: 0.,
        };
        if let Some(outer) = outer
            && let Some(roof) = outer.roofs.values().find(|r| r.zone == i)
        {
            let slope = &roof.slope;
            profile.base_m = outer.levels[i][0];
            profile.top_m = slope.ridge_z + slope.top_shift_m;
            profile.normal = slope.normal;
            profile.ridge_m = slope.ridge;
            profile.pitch_deg = slope.pitch_deg;
        }
        list.push(Base {
            cell,
            profile,
            footprint_m2,
            rings,
            stepped: prism.is_some_and(|p| p.stepped),
            enclosed: inv
                .adjacent
                .iter()
                .any(|a| a.room == i + 1 && a.gross_m3 > 0.),
        });
    }
    (!list.is_empty()).then_some(list)
}

#[derive(Serialize)]
pub(crate) struct Air {
    pub room: usize,
    pub enclosed: bool,
    pub volume_m3: f64,
}

#[derive(Serialize)]
pub(crate) struct Gap {
    pub id: String,
    pub projection_m2: f64,
    pub gap_m: f64,
    pub addition_m3: f64,
}

#[derive(Serialize)]
pub(crate) struct Sheet {
    pub code: String,
    pub floor: usize,
    pub exterior: bool,
    pub confirmed: bool,
    pub stepped: bool,
    pub per_room: bool,
    pub parts: Vec<Part>,
    pub rooms: Vec<Air>,
    pub gaps: Vec<Gap>,
    pub projection_m2: Option<f64>,
    pub calculated_m3: Option<f64>,
    pub model_m3: f64,
    pub net_m3: f64,
    pub model_net_m3: f64,
    pub decks: Vec<decks::Panel>,
    pub horizontal_m2: Option<f64>,
    pub model_horizontal_m2: f64,
    pub volume_equal: bool,
    pub net_equal: bool,
    pub decks_equal: bool,
    pub equal: bool,
    pub scale: f64,
    pub shapes: Vec<Shape>,
}

fn parts(inv: &Inventory, floor: usize, base: &[Base<'_>], per_room: bool) -> Option<Vec<Part>> {
    let mut list = vec![];
    if per_room {
        for b in base {
            section(&b.rings, b.profile, Some(b.cell.index + 1), &mut list)?;
        }
    } else {
        let layer = if inv.exterior.is_some() {
            "KH-OUTER"
        } else {
            "KH-ZONE"
        };
        let bounds = inv
            .shapes
            .iter()
            .filter(|q| q.closed && q.floor == floor && q.layer == layer)
            .map(|q| q.points.as_slice())
            .collect::<Vec<_>>();
        section(&bounds, base.first()?.profile, None, &mut list)?;
    }
    (!list.is_empty()).then_some(list)
}

impl Sheet {
    pub fn title(&self, l: Lang) -> String {
        format!(
            "{} · {} {}",
            l.t("Volumen und Decken", "Volumi e solai"),
            l.t("Geschoss", "Piano"),
            self.floor
        )
    }
    pub fn status(&self, l: Lang) -> &'static str {
        if self.parts.is_empty() {
            l.t(
                "Volumenkontur von Hand prüfen.",
                "Verificare il contorno del volume manualmente.",
            )
        } else if !self.equal {
            l.t(
                "Abweichung bei Volumen oder Decken prüfen.",
                "Verificare le differenze di volume o superficie.",
            )
        } else if !self.exterior {
            l.t(
                "Modellkontur · Außenmaße fehlen.",
                "Contorno del modello · mancano le misure esterne.",
            )
        } else if self.stepped {
            l.t(
                "Versetzte Decken · anteilige Dicken prüfen.",
                "Solai sfalsati · verificare gli spessori ponderati.",
            )
        } else if !self.confirmed {
            l.t(
                "Außenmaße · Bezug prüfen.",
                "Misure esterne · verificare il riferimento.",
            )
        } else {
            l.t(
                "Volumen und Decken stimmen mit dem Modell überein.",
                "Volumi e solai coerenti con il modello.",
            )
        }
    }
    fn make(inv: &Inventory, f: &Floor, shell: &envelope::Schedule) -> Self {
        let floor = f.floor;
        let base = sources(inv, floor).unwrap_or_default();
        let per_room = base
            .first()
            .is_some_and(|b| base.iter().any(|q| !q.profile.same(b.profile)));
        let parts = parts(inv, floor, &base, per_room).unwrap_or_default();
        let rooms = base
            .iter()
            .map(|b| Air {
                room: b.cell.index + 1,
                enclosed: b.enclosed,
                volume_m3: b.cell.net_m3,
            })
            .collect::<Vec<_>>();
        let gaps = inv
            .openings
            .rows
            .iter()
            .filter(|o| o.floor.checked_sub(1) == Some(floor) && o.gap_m > 0. && o.lower.is_some())
            .map(|o| Gap {
                id: o.id.clone(),
                projection_m2: o.projection_m2,
                gap_m: o.gap_m,
                addition_m3: o.gap_m * o.projection_m2,
            })
            .collect::<Vec<_>>();
        let net_m3 = rooms
            .iter()
            .filter(|r| !r.enclosed)
            .map(|r| r.volume_m3)
            .sum::<f64>()
            + gaps.iter().map(|g| g.addition_m3).sum::<f64>();
        let projection_m2 =
            (!parts.is_empty()).then(|| parts.iter().map(|q| q.projection_m2).sum::<f64>());
        let calculated_m3 =
            (!parts.is_empty()).then(|| parts.iter().map(|q| q.volume_m3).sum::<f64>());
        let volume_equal = calculated_m3.is_some_and(|v| close(v, f.model_m3))
            && projection_m2.zip(f.projection_m2).is_some_and(|(v, a)| {
                close(v, a) && close(v, base.iter().map(|b| b.footprint_m2).sum())
            });
        let net_equal = !rooms.is_empty() && close(net_m3, f.net_m3);
        let decks = decks::derive(inv, floor, &base, shell);
        let horizontal_m2: Option<f64> = decks.iter().map(|d| d.calculated_m2).sum();
        let model_horizontal_m2 = inv.floors[&floor].horizontal_m2;
        let decks_equal = horizontal_m2.is_some_and(|a| close(a, model_horizontal_m2))
            && decks.iter().all(|d| d.equal)
            && decks::check_roof(inv, floor, &parts, &decks);
        let (scale, shapes) = drawing::make(f, &parts);
        Sheet {
            code: format!("KH-03-V{floor}"),
            floor,
            exterior: f.exterior,
            confirmed: f.confirmed,
            stepped: base.iter().any(|b| b.stepped),
            per_room,
            parts,
            rooms,
            gaps,
            projection_m2,
            calculated_m3,
            model_m3: f.model_m3,
            net_m3,
            model_net_m3: f.net_m3,
            decks,
            horizontal_m2,
            model_horizontal_m2,
            volume_equal,
            net_equal,
            decks_equal,
            equal: volume_equal && net_equal && decks_equal,
            scale,
            shapes,
        }
    }
    pub fn drawing(&self, dir: &Path) -> Result<()> {
        ensure!(!self.shapes.is_empty(), "{} · Kontur / Contorno", self.code);
        views::files(dir, &self.code, &self.shapes.iter().collect::<Vec<_>>())
    }
}
pub(crate) fn derive(inv: &Inventory, floors: &[Floor], shell: &envelope::Schedule) -> Vec<Sheet> {
    floors.iter().map(|f| Sheet::make(inv, f, shell)).collect()
}
pub(crate) use export::write;
