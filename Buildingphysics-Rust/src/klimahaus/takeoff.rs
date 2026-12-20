//! Quantity sheets for the application drawings. A projection is always
//! recomputed from polygons; reductions are never inferred from a residual.
use super::*;
pub(crate) mod envelope;
pub(crate) mod volume;
mod partition;

pub(crate) struct Sheets {
    pub floors: Vec<Floor>,
    pub volumes: Vec<volume::Sheet>,
    pub shell: envelope::Schedule,
    pub pages: Vec<envelope::Page>,
}
impl Sheets {
    pub fn new(inv: &Inventory, confirmed: bool) -> Result<Self> {
        let shell = envelope::Schedule::derive(inv)?;
        let pages = envelope::pages(inv, &shell);
        let floors = derive(inv, confirmed);
        let volumes = volume::derive(inv, &floors, &shell);
        Ok(Self {
            floors,
            volumes,
            shell,
            pages,
        })
    }
}
pub(crate) use partition::Strip;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Reason {
    Height,
    Atrium,
    Enclosed,
}
impl Reason {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Height => l.t("Dachhöhe", "Altezza sottotetto"),
            Self::Atrium => l.t("Luftraum", "Doppia altezza"),
            Self::Enclosed => l.t("Nebenraum", "Locale accessorio"),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct Reduction {
    pub id: String,
    pub reason: Reason,
    pub m2: f64,
}

#[derive(Serialize)]
pub(crate) struct Piece {
    pub id: String,
    pub strip: Strip,
    pub m2: f64,
}

#[derive(Serialize)]
pub(crate) struct Floor {
    pub code: String,
    pub floor: usize,
    pub exterior: bool,
    pub confirmed: bool,
    pub grid_complete: bool,
    pub pieces: Vec<Piece>,
    pub deductions: Vec<Reduction>,
    pub projection_m2: Option<f64>,
    pub calculated_m2: Option<f64>,
    pub model_m2: f64,
    pub model_m3: f64,
    pub net_m2: f64,
    pub net_m3: f64,
    pub equal: bool,
    pub scale: f64,
    pub shapes: Vec<Shape>,
}

impl Floor {
    pub fn title(&self, l: Lang) -> String {
        format!(
            "{} · {} {}",
            l.t("Flächenermittlung", "Calcolo superfici"),
            l.t("Geschoss", "Piano"),
            self.floor
        )
    }
    pub fn source(&self, l: Lang) -> &'static str {
        if !self.exterior {
            l.t(
                "Modellkontur · Außenmaße fehlen",
                "Contorno del modello · mancano le misure esterne",
            )
        } else if !self.confirmed {
            l.t(
                "Außenmaße · Bezug prüfen",
                "Misure esterne · verificare il riferimento",
            )
        } else {
            l.t(
                "Außenmaße · Bezug im Projekt bestätigt",
                "Misure esterne · riferimento confermato nel progetto",
            )
        }
    }
    pub fn status(&self, l: Lang) -> &'static str {
        if self.projection_m2.is_none() {
            l.t(
                "Kontur von Hand aufteilen.",
                "Scomporre il contorno manualmente.",
            )
        } else if !self.equal {
            l.t(
                "Abweichung zum Flächenansatz prüfen.",
                "Verificare la differenza con il calcolo delle superfici.",
            )
        } else if !self.grid_complete {
            l.t(
                "Summe stimmt. Kurze Abschnitte im Ausgangsplan prüfen.",
                "Somma coerente. Verificare i tratti brevi nel disegno originale.",
            )
        } else {
            l.t(
                "Summe stimmt mit dem Flächenansatz überein.",
                "Somma coerente con il calcolo delle superfici.",
            )
        }
    }
    pub fn make(inv: &Inventory, floor: usize, confirmed: bool) -> Self {
        let q = &inv.floors[&floor];
        let exterior = inv.exterior.is_some();
        let source = if exterior { "KH-OUTER" } else { "KH-ZONE" };
        let boundaries: Vec<_> = inv
            .shapes
            .iter()
            .filter(|s| s.floor == floor && s.closed && s.layer == source)
            .collect();
        let rings: Vec<_> = boundaries.iter().map(|s| s.points.as_slice()).collect();
        let mut deductions = vec![];
        if let Some(ext) = &inv.exterior {
            for roof in ext.roofs.values().filter(|r| r.floor == floor) {
                let m2 = roof.slope.footprint_m2 - roof.slope.clear_area_m2;
                if m2 > 1e-8 {
                    deductions.push(Reduction {
                        id: format!("R{}", roof.zone + 1),
                        reason: Reason::Height,
                        m2,
                    });
                }
            }
        }
        let mut overlays = vec![];
        for gap in inv
            .openings
            .rows
            .iter()
            .filter(|o| o.floor == floor && o.gross_deduction_m2 > 1e-8)
        {
            deductions.push(Reduction {
                id: gap.id.clone(),
                reason: Reason::Atrium,
                m2: gap.gross_deduction_m2,
            });
            if let Some(s) = inv
                .shapes
                .iter()
                .find(|s| s.layer == "KH-VOID" && s.label == gap.id && s.floor == floor)
            {
                overlays.push(s.clone());
            }
        }
        for room in inv
            .adjacent
            .iter()
            .filter(|z| z.floor == floor && z.excluded_gross_m2 > 1e-8)
        {
            let id = format!("R{}", room.room);
            if let Some(s) = inv
                .shapes
                .iter()
                .find(|s| s.layer == "KH-COLD" && s.key == room.id && s.floor == floor)
            {
                let mut s = s.clone();
                s.layer = "KH-ADJ";
                s.label = id.clone();
                overlays.push(s);
            }
            deductions.push(Reduction {
                id,
                reason: Reason::Enclosed,
                m2: room.excluded_gross_m2,
            });
        }
        let mut shapes = vec![];
        let mut pieces = vec![];
        let projection_m2 = partition::split(&rings).map(|parts| {
            for (i, strip) in parts.into_iter().enumerate() {
                let id = format!("A{:02}", i + 1);
                let m2 = strip.area();
                shapes.push(Shape {
                    floor,
                    layer: "KH-AREA",
                    points: strip.outline(),
                    closed: true,
                    anchor: strip.centre(),
                    label: id.clone(),
                    key: format!("area/{floor}/{id}"),
                });
                pieces.push(Piece { id, strip, m2 });
            }
            pieces.iter().map(|q| q.m2).sum::<f64>()
        });
        if pieces.is_empty() || exterior {
            for s in &boundaries {
                let mut outer = (*s).clone();
                outer.layer = "KH-OUTER";
                outer.label.clear();
                shapes.push(outer);
            }
        }
        let calculated_m2 = projection_m2.map(|x| x - deductions.iter().map(|q| q.m2).sum::<f64>());
        let equal =
            calculated_m2.is_some_and(|x| (x - q.contour_m2).abs() <= 0.001 + q.contour_m2 * 1e-6);
        let mut scale = 100.;
        let mut grid_complete = false;
        if !shapes.is_empty() {
            scale = annotations::sheet(&shapes.iter().collect::<Vec<_>>(), exterior).2;
            if !pieces.is_empty() {
                grid_complete = annotations::chain::outline(&mut shapes, floor, scale);
            }
        }
        shapes.extend(overlays);
        Self {
            code: format!("KH-03-{floor}"),
            floor,
            exterior,
            confirmed: confirmed && exterior,
            grid_complete,
            pieces,
            deductions,
            projection_m2,
            calculated_m2,
            model_m2: q.contour_m2,
            model_m3: q.contour_m3,
            net_m2: q.net_m2,
            net_m3: q.net_m3,
            equal,
            scale,
            shapes,
        }
    }
    pub fn drawing(&self, dir: &Path) -> Result<()> {
        ensure!(!self.shapes.is_empty(), "{} · Kontur / Contorno", self.code);
        views::files(dir, &self.code, &self.shapes.iter().collect::<Vec<_>>())
    }
}

pub(crate) fn derive(inv: &Inventory, confirmed: bool) -> Vec<Floor> {
    inv.floors
        .keys()
        .map(|&f| Floor::make(inv, f, confirmed))
        .collect()
}

pub(crate) fn export(dir: &Path, inv: &Inventory, floors: &[Floor]) -> Result<()> {
    let sub = dir.join("Flaechenplaene");
    fs::create_dir(&sub)?;
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(sub.join("Teilflaechen.csv"))?;
    csv.write_record([
        "sheet",
        "floor",
        "entry",
        "id",
        "x0_m",
        "x1_m",
        "width_m",
        "left_m",
        "right_m",
        "signed_m2",
    ])?;
    for sheet in floors {
        if !sheet.shapes.is_empty() {
            sheet.drawing(&sub)?;
        }
        for p in &sheet.pieces {
            let s = p.strip;
            csv.serialize((
                &sheet.code,
                sheet.floor,
                "part",
                &p.id,
                s.x0,
                s.x1,
                s.width(),
                s.height(0),
                s.height(1),
                p.m2,
            ))?;
        }
        for d in &sheet.deductions {
            csv.serialize((
                &sheet.code,
                sheet.floor,
                d.reason,
                &d.id,
                "",
                "",
                "",
                "",
                "",
                -d.m2,
            ))?;
        }
    }
    csv.flush()?;
    let sum = |get: fn(&Floor) -> f64| floors.iter().map(get).sum::<f64>();
    let total = &inv.totals;
    let equal = floors.iter().all(|q| q.equal)
        && (sum(|q| q.model_m2) - total.contour_m2).abs() < 1e-5
        && (sum(|q| q.model_m3) - total.contour_m3).abs() < 1e-5
        && (sum(|q| q.net_m2) - total.net_m2).abs() < 1e-5
        && (sum(|q| q.net_m3) - total.net_m3).abs() < 1e-5;
    let report = serde_json::json!({
        "schema":"kionov.klimahaus.takeoff/1","project":inv.project,"case":inv.case,
        "model":inv.fingerprint,"floors":floors,"equal":equal,
        "object_sheet":static137::OBJECT,
        "model_values":{"F9":total.contour_m2,"F10":total.net_m2,"F11":total.contour_m3,"F12":total.net_m3}
    });
    fs::write(
        sub.join("Flaechen.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    Ok(())
}
