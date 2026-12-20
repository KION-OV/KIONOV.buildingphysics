//! Auxiliary drawings and paste ranges for the Agency's optional 2026 tools.
//! These are derived from the same floor, volume and envelope checks as the
//! application drawings. No sample workbook, DWG or VBA code is distributed.
use super::*;
use static137::{Settings, boundary::Boundary};
use takeoff::{
    Sheets,
    envelope::{Kind, Row, close},
};

pub(crate) mod air;
mod draw;
mod dxf;
mod files;
pub(crate) mod illumination;
mod labels;
mod model;
mod radon;
#[cfg(test)]
mod workbook;
pub(crate) use draw::Page;
#[cfg(test)]
pub(crate) use workbook::ventilated;

pub const CODE: &str = "KH-31-";

#[derive(Serialize)]
pub(crate) struct Layer {
    pub number: u8,
    pub dxf: String,
    pub menu: String,
    pub material: Option<String>,
    pub code: Option<u8>,
    pub description: Option<&'static str>,
}

#[derive(Serialize)]
pub(crate) struct Level {
    pub floor: usize,
    pub row: usize,
    pub name: Option<String>,
    pub exterior: bool,
    pub confirmed: bool,
    pub gross_m2: f64,
    pub contour_m2: Option<f64>,
    pub deductions_m2: f64,
    pub net_m2: f64,
    pub drawn_net_m2: f64,
    pub drawn_gross_m2: f64,
    pub volume_m3: f64,
    pub equivalent_height_m: Option<f64>,
    pub weighted: bool,
    pub checked: bool,
}

#[derive(Serialize)]
pub(crate) struct Element {
    pub id: String,
    pub floor: usize,
    pub row: usize,
    pub vertical: bool,
    pub surface: String,
    pub source: String,
    pub key: String,
    pub material: Option<String>,
    pub code: Option<u8>,
    pub category: Option<&'static str>,
    pub layer: Option<u8>,
    pub azimuth: Option<f64>,
    pub gross_m2: f64,
    pub openings_m2: f64,
    pub downward: bool,
    pub slope_deg: f64,
    pub projected_m2: Option<f64>,
    /// Separate interior reference on KH-CHECK, never a void in a roof.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stair_check: Option<StairCheck>,
    pub checked: bool,
    pub drawn: bool,
}
#[derive(Serialize)]
pub(crate) struct StairCheck {
    pub room: usize,
    pub cut: String,
    pub cut_m2: f64,
    pub reference_m2: f64,
}

impl Element {
    pub fn assigned(&self) -> bool {
        self.layer.is_some() && self.category.is_some() && self.checked
    }
}
#[derive(Serialize)]
pub(crate) struct Aperture {
    pub id: String,
    pub floor: usize,
    pub wall: String,
    pub source: String,
    pub door: bool,
    pub area_m2: f64,
    pub drawn: bool,
}

#[derive(Serialize)]
pub(crate) struct Aid {
    pub schema: &'static str,
    pub source_id: &'static str,
    pub source_sha256: &'static str,
    pub language: Lang,
    pub project: String,
    pub variant: String,
    pub model: String,
    pub example: bool,
    pub north_deg: Option<f64>,
    pub north_assumed: bool,
    pub envelope_m2: f64,
    pub layers: Vec<Layer>,
    pub levels: Vec<Level>,
    pub vertical: Vec<Element>,
    pub horizontal: Vec<Element>,
    pub apertures: Vec<Aperture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radon: Option<static137::review::radon::kit::Sheet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daylight: Option<illumination::Daylight>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ventilation: Option<air::Ventilation>,
    pub warnings: Vec<String>,
    #[serde(skip)]
    pub pages: Vec<Page>,
}

fn nature_input(cfg: &Settings) -> bool {
    use static137::review::{Bonus, Target};
    let plan = &cfg.audit;
    plan.target == Target::Nature
        || plan.legal.bonus == Bonus::Nature
        || (plan.target == Target::Automatic
            && cfg
                .fields
                .get(&format!("{}!J8", static137::OBJECT))
                .and_then(static137::Input::number)
                == Some(6.))
}

fn source_pin(l: Lang) -> &'static str {
    l.t(
        "d3423ff3f953439b113b000b3369adcea3209ada85f07b71ff50aa5da4f0282d",
        "abc18203562a7cb58ef3e6dbdd8cf6c22069a2f1074de58dfe03a10bbb5aad71",
    )
}

impl Aid {
    pub fn derive(
        p: &Project,
        c: &Case,
        cfg: &Settings,
        inv: &Inventory,
        q: &Sheets,
        l: Lang,
    ) -> Self {
        let mut aid = Self {
            schema: "kionov.klimahaus.planning-aid/1",
            source_id: l.t("1223", "1225"),
            source_sha256: source_pin(l),
            language: l,
            project: inv.project.clone(),
            variant: inv.case.clone(),
            model: inv.fingerprint.clone(),
            example: cfg.example || p.sample,
            north_deg: inv.north_deg,
            north_assumed: inv.north_assumed,
            envelope_m2: q.shell.envelope_m2,
            layers: (1..=30)
                .map(|number| Layer {
                    number,
                    dxf: labels::layer(number, l),
                    menu: labels::menu(number, l),
                    material: None,
                    code: None,
                    description: None,
                })
                .collect(),
            levels: vec![],
            vertical: vec![],
            horizontal: vec![],
            apertures: vec![],
            radon: radon::take(p, c, cfg, l),
            daylight: None,
            ventilation: None,
            warnings: vec![],
            pages: vec![],
        };
        let thermal = static137::adjacent::thermal(c, cfg);
        aid.collect(thermal.as_ref(), cfg, inv, q);
        aid.daylight = illumination::Daylight::take(thermal.as_ref(), cfg, l);
        if let Some(light) = &aid.daylight {
            aid.warnings.extend(
                light
                    .warnings
                    .iter()
                    .map(|message| format!("{} · {message}", l.t("Tageslicht", "Luce naturale"))),
            );
        }
        aid.ventilation = air::Ventilation::take(thermal.as_ref(), cfg, l);
        if let Some(air) = &aid.ventilation {
            aid.warnings.extend(
                air.warnings
                    .iter()
                    .map(|message| format!("{} · {message}", l.t("Lüftung", "Ventilazione"))),
            );
        }
        if nature_input(cfg) && aid.radon.is_none() {
            aid.warnings.push(
                l.t(
                    "Radon · Gemeinde in Südtirol zuordnen.",
                    "Radon · Assegnare un comune in Alto Adige.",
                )
                .into(),
            );
        }
        aid
    }
    pub fn ready_levels(&self) -> bool {
        (1..=17).contains(&self.levels.len())
            && self.levels.iter().all(|v| v.checked && v.name.is_some())
    }
    pub fn ready_vertical(&self) -> bool {
        (1..=299).contains(&self.vertical.len())
            && self
                .vertical
                .iter()
                .all(|e| e.assigned() && self.level(e.floor).is_some_and(|v| v.name.is_some()))
    }
    pub fn ready_horizontal(&self) -> bool {
        (1..=299).contains(&self.horizontal.len())
            && self
                .horizontal
                .iter()
                .all(|e| e.assigned() && e.projected_m2.is_some())
    }
    pub fn level(&self, floor: usize) -> Option<&Level> {
        self.levels.iter().find(|f| f.floor == floor)
    }
    pub fn layer(&self, number: u8) -> &Layer {
        &self.layers[usize::from(number) - 1]
    }
}

/// Standalone export from the model. The same files are written alongside
/// the PDF and CAD sheets when exporting all drawings.
pub fn export(s: &Study, dir: &Path, l: Lang) -> Result<()> {
    s.linked_ok()?;
    new_directory(dir, |tmp| {
        for (i, c) in s.project.cases.iter().enumerate() {
            let cfg = Settings::for_case(&s.project, c);
            let inv = derive_with(&s.project, c, &cfg)?;
            let q = Sheets::new(&inv, cfg.surfaces_confirmed)?;
            Aid::derive(&s.project, c, &cfg, &inv, &q, l)
                .write(&tmp.join(format!("V{:02}", i + 1)))?;
        }
        Ok(())
    })
}
