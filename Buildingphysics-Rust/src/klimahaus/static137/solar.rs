//! Roof-mounted solar systems and the corresponding energy balance.
//! The monthly balance can also be evaluated for manual projects. Roof
//! placement needs an exterior model and a declared building footprint.
use super::*;
use crate::{
    klimahaus::{Inventory as Envelope, geometry::atria::polygon},
    model::Pt,
};
use glam::DVec2;
use review::Outcome;
mod balance;
mod export;
pub mod parking;
mod placement;
pub use placement::Extension;
mod projection;
pub mod pvgis;
#[cfg(test)]
mod tests;
pub use balance::{Balance, Limit, Month, ORDER, read};
pub(super) use export::write;
pub(in crate::klimahaus) use placement::derive;
pub use placement::{arrange, geometry};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Pv,
    Thermal,
}
impl Kind {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Pv => l.t("Photovoltaik", "Fotovoltaico"),
            Self::Thermal => l.t("Solarthermie", "Solare termico"),
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::Pv => "PV",
            Self::Thermal => "ST",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Array {
    pub kind: Kind,
    pub columns: u16,
    pub rows: u16,
    pub width: f64,
    pub length: f64,
    pub gap_x: f64,
    pub gap_y: f64,
    pub net_m2: f64,
    pub peak_w: Option<f64>,
    pub azimuth: f64,
    pub tilt: f64,
    pub center: Option<Pt>,
    pub flush: Option<bool>,
    pub parapet: Option<bool>,
    pub parapet_m: Option<f64>,
    pub middle_m: Option<f64>,
    pub highest_m: Option<f64>,
}
impl Default for Array {
    fn default() -> Self {
        Self {
            kind: Kind::Pv,
            columns: 1,
            rows: 1,
            width: 1.,
            length: 2.,
            gap_x: 0.,
            gap_y: 0.,
            net_m2: 2.,
            peak_w: Some(400.),
            azimuth: 0.,
            tilt: 25.,
            center: None,
            flush: None,
            parapet: None,
            parapet_m: None,
            middle_m: None,
            highest_m: None,
        }
    }
}
impl Array {
    pub fn count(&self) -> usize {
        self.columns as usize * self.rows as usize
    }
    pub fn surface(&self) -> f64 {
        self.count() as f64 * self.net_m2
    }
    pub fn kw(&self) -> Option<f64> {
        self.peak_w.map(|p| p * self.count() as f64 / 1000.)
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            self.rows > 0 && self.columns > 0 && self.count() <= 1200,
            "{} · Anzahl / Quantità · 1–1200",
            self.kind.code()
        );
        ensure!(
            [self.width, self.length]
                .iter()
                .all(|v| (0.03..=25.).contains(v))
                && self.net_m2 > 0.
                && self.net_m2 <= self.width * self.length + 1e-8,
            "{} · Nettofläche je Modul / Area netta per modulo",
            self.kind.code()
        );
        ensure!(
            [self.gap_x, self.gap_y]
                .iter()
                .all(|v| (0.0..=30.).contains(v))
                && (-180.0..=180.).contains(&self.azimuth)
                && (0.0..=89.).contains(&self.tilt),
            "{} · Winkel oder Abstand / Angolo o distanza",
            self.kind.code()
        );
        ensure!(
            self.center
                .is_none_or(|p| p.x.abs() <= 1e7 && p.y.abs() <= 1e7),
            "{} · Mittelpunkt / Centro",
            self.kind.code()
        );
        ensure!(
            match self.kind {
                Kind::Pv => self
                    .peak_w
                    .is_some_and(|p| p > 0. && p <= 1000. * self.net_m2),
                Kind::Thermal => self.peak_w.is_none(),
            },
            "{} · Spitzenleistung / Potenza di picco",
            self.kind.code()
        );
        ensure!(
            [self.parapet_m, self.middle_m, self.highest_m]
                .into_iter()
                .flatten()
                .all(|v| (0.0..=100.).contains(&v))
                && self
                    .middle_m
                    .zip(self.highest_m)
                    .is_none_or(|(a, b)| a <= b),
            "{} · Höhen / Altezze",
            self.kind.code()
        );
        Ok(())
    }
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub projected: bool,
    pub confirmed: bool,
    pub flat: Option<bool>,
    pub setback: f64,
    pub arrays: Vec<Array>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pvgis: Option<pvgis::Source>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parking: Option<parking::Survey>,
    pub reference: String,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        if let Some(q) = &self.parking {
            q.validate()?;
        }
        if let Some(q) = &self.pvgis {
            q.validate()?;
        }
        ensure!(
            self.reference.chars().count() <= 500 && !self.reference.chars().any(char::is_control),
            "Solar · Quelle / Fonte"
        );
        ensure!(
            (0.0..=50.).contains(&self.setback),
            "Solar · Randabstand / Distanza dal bordo"
        );
        ensure!(
            self.arrays.len() <= 40 && self.arrays.iter().map(Array::count).sum::<usize>() <= 1200,
            "Solar · 40 Felder, 1200 Module / 40 campi, 1200 moduli"
        );
        for a in &self.arrays {
            a.validate()?;
        }
        for kind in [Kind::Pv, Kind::Thermal] {
            let mut group = self.arrays.iter().filter(|x| x.kind == kind);
            if let Some(first) = group.next() {
                for x in group {
                    ensure!(
                        (first.tilt - x.tilt).abs() < 1e-8
                            && delta(first.azimuth, x.azimuth) < 1e-8,
                        "{} · 1.3.7 · Eine Ausrichtung und Neigung je System / Un orientamento e un’inclinazione per sistema",
                        kind.code()
                    );
                    if kind == Kind::Thermal {
                        ensure!(
                            (first.net_m2 - x.net_m2).abs() < 1e-8,
                            "ST · Gleiche Nettofläche je Kollektor / Area netta uguale per collettore"
                        );
                    }
                }
            }
        }
        Ok(())
    }
    pub fn inputs(&self, area: Option<f64>) -> Result<Vec<(&'static str, Input)>> {
        self.validate()?;
        let mut out = vec![];
        if self.projected {
            out.push((
                "J40",
                Input::Number(
                    area.filter(|a| *a > 0.)
                        .context("PV · Projektion / Proiezione")?,
                ),
            ));
        }
        for kind in [Kind::Pv, Kind::Thermal] {
            let group: Vec<_> = self.arrays.iter().filter(|x| x.kind == kind).collect();
            let Some(first) = group.first() else { continue };
            if kind == Kind::Pv {
                let kw: f64 = group.iter().filter_map(|x| x.kw()).sum();
                let area: f64 = group.iter().map(|x| x.surface()).sum();
                out.extend([
                    ("L35", true.into()),
                    ("G40", area.into()),
                    ("G41", (kw * 100. / area).into()),
                    ("G42", kw.into()),
                    ("G43", first.azimuth.into()),
                    ("G44", first.tilt.into()),
                ]);
            } else {
                let count: usize = group.iter().map(|x| x.count()).sum();
                out.extend([
                    ("L6", true.into()),
                    ("G7", first.net_m2.into()),
                    ("G8", count.into()),
                    ("G9", first.azimuth.into()),
                    ("G10", first.tilt.into()),
                ]);
            }
        }
        Ok(out)
    }
}
pub(super) fn feed(plan: &mut Plan, q: &Survey) -> Result<()> {
    for (addr, v) in q.inputs(plan.solar.as_ref().and_then(|s| s.footprint))? {
        let key = format!("{SOLAR}!{addr}");
        if plan.origins.get(&key).is_some_and(|s| s == "user") {
            ensure!(
                plan.fields[&key].value().same(&v.value(), 1e-8, 1e-10),
                "Solar · Abweichende Eingabe / Valore diverso · {addr}"
            );
        }
        plan.add(SOLAR, addr, v, "solar");
    }
    Ok(())
}
fn delta(a: f64, b: f64) -> f64 {
    ((a - b + 180.).rem_euclid(360.) - 180.).abs()
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ridge {
    pub normal: [f64; 2],
    pub ridge: f64,
    pub tilt: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Roof {
    pub floor: usize,
    pub rings: Vec<Vec<Pt>>,
    pub ridges: Vec<Ridge>,
    pub dormers: Vec<Vec<Pt>>,
    pub north: Option<f64>,
    pub footprint: Option<f64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub id: String,
    pub index: usize,
    pub kind: Kind,
    pub center: Pt,
    pub plan_deg: f64,
    pub module: Array,
    pub points: Vec<Pt>,
    pub projected_m2: f64,
    pub surface: f64,
    pub count: usize,
    pub kw: Option<f64>,
    pub installation: Outcome,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub roof: Roof,
    pub footprint: Option<f64>,
    pub fields: Vec<Field>,
}
