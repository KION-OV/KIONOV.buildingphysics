//! Overview of the submission drawings. A single vector model in millimetres
//! on A2 paper drives the PDF, CAD sheets and the in-app view. Local geometry
//! remains in metres until placement. The overview never changes a quantity.
use super::*;
use crate::klimahaus::assemblies;
use glam::DVec2;
use takeoff::{Floor, Sheets, envelope, volume};

mod cad;
mod components;
mod floors;
mod geometry;
mod layout;
mod paper;
mod phases;
mod timber;
use paper::{Box2, Sketch};
pub(crate) use paper::{HEIGHT, Ink, Page, WIDTH};

#[derive(Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Basis {
    Exterior,
    Axis,
    Interior,
    Partial,
    Unlocated,
}

#[derive(Serialize)]
pub(crate) struct Deck {
    pub floor: usize,
    pub id: String,
    pub key: String,
    pub source: String,
    pub basis: Basis,
    pub share: Option<f64>,
    pub projection_m2: Option<f64>,
    pub slope_deg: f64,
    pub model_m2: f64,
}

#[derive(Serialize)]
pub(crate) struct Set {
    pub schema: &'static str,
    pub model: String,
    pub project: String,
    pub name: String,
    pub variant: String,
    pub revision: String,
    pub exterior: bool,
    pub confirmed: bool,
    pub north_deg: Option<f64>,
    pub north_assumed: bool,
    pub area_m2: f64,
    pub volume_m3: f64,
    pub vertical_m2: f64,
    pub horizontal_m2: f64,
    pub envelope_m2: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timber: Option<static137::review::timber::Summary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub constructions: Option<assemblies::Schedule>,
    pub pages: Vec<Page>,
}

impl Set {
    pub fn new(
        inv: &Inventory,
        takeoff: &Sheets,
        title: &str,
        lang: Lang,
        cfg: &static137::Settings,
        c: &Case,
        sheets: &[nature::Sheet],
    ) -> Self {
        let q = &inv.totals;
        let mut set = Self {
            schema: "kionov.klimahaus.submission/1",
            model: inv.fingerprint.clone(),
            project: inv.project.clone(),
            name: if title.trim().is_empty() {
                inv.project.clone()
            } else {
                title.split_whitespace().collect::<Vec<_>>().join(" ")
            },
            variant: inv.case.clone(),
            revision: inv.revision.clone(),
            exterior: inv.exterior.is_some(),
            confirmed: !takeoff.floors.is_empty() && takeoff.floors.iter().all(|f| f.confirmed),
            north_deg: inv.north_deg,
            north_assumed: inv.north_assumed,
            area_m2: q.contour_m2,
            volume_m3: q.contour_m3,
            vertical_m2: q.wall_m2,
            horizontal_m2: q.horizontal_m2,
            envelope_m2: q.surface(),
            timber: static137::review::timber::active(cfg).then(|| {
                static137::review::timber::summary(
                    &static137::review::timber::levels(inv),
                    &cfg.audit,
                    cfg.surfaces_confirmed,
                )
            }),
            constructions: static137::review::timber::active(cfg)
                .then(|| assemblies::Schedule::collect(c)),
            pages: vec![],
        };
        set.pages = layout::pages(inv, takeoff, &set, lang, sheets);
        set
    }

    pub fn export(&self, dir: &Path, l: Lang) -> Result<()> {
        if self.pages.is_empty() {
            return Ok(());
        }
        let folder = dir.join("Einreichplan");
        fs::create_dir(&folder)?;
        for page in &self.pages {
            page.drawing(&folder)?;
        }
        if let Some(schedule) = &self.constructions {
            schedule.write(&folder, &self.pages)?;
        }
        fs::write(folder.join("Plan.json"), serde_json::to_vec_pretty(self)?)?;
        fs::write(
            dir.join("Einreichplan.pdf"),
            crate::pdf::submission::render(self, l)?,
        )?;
        Ok(())
    }
}
