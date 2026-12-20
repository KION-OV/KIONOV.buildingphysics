//! Anlage 8 A.6–A.8. A temperature reduction belongs to the space
//! across an interface, not to the construction product. Each override is
//! derived anew from stable zone identifiers after a model revision.
use super::*;
use crate::{
    klimahaus::Inventory,
    model::{Model, Zone},
};
use std::borrow::Cow;
mod readings;
pub use readings::{Link, Reading, write};
pub(super) use readings::{feed, read};
#[cfg(test)]
mod tests;

#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Sealed,
    Leaky,
    Vented,
    Open,
    Conventional,
    Plant,
    Heated,
    OtherUse,
    Individual,
    Occasional,
    Enclosed,
}
impl Kind {
    pub const ALL: [Self; 11] = [
        Self::Sealed,
        Self::Leaky,
        Self::Vented,
        Self::Open,
        Self::Conventional,
        Self::Plant,
        Self::Heated,
        Self::OtherUse,
        Self::Individual,
        Self::Occasional,
        Self::Enclosed,
    ];
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Sealed => l.t("Dicht, unbelüftet", "A tenuta, non aerato"),
            Self::Leaky => l.t("Undicht, unbelüftet", "Non a tenuta, non aerato"),
            Self::Vented => l.t("Belüftete Garage", "Autorimessa aerata"),
            Self::Open => l.t("Offenes Untergeschoss", "Piano interrato aperto"),
            Self::Conventional => l.t(
                "Heizraum mit Standardkessel",
                "Centrale con caldaia standard",
            ),
            Self::Plant => l.t(
                "Heizraum mit Wärmepumpe, Brennwert oder Fernwärme",
                "Centrale con pompa di calore, condensazione o teleriscaldamento",
            ),
            Self::Heated => l.t("Beheizt, gleiche Nutzung", "Riscaldato, stesso uso"),
            Self::OtherUse => l.t("Beheizt, andere Nutzung", "Riscaldato, altro uso"),
            Self::Individual => l.t(
                "Abweichende Heizzeit und Temperatur",
                "Periodo e temperatura diversi",
            ),
            Self::Occasional => l.t(
                "Zeitweise beheizt, außerhalb",
                "Riscaldato saltuariamente, esterno",
            ),
            Self::Enclosed => l.t(
                "Unbeheizt, innerhalb der Hülle",
                "Non riscaldato, interno all’involucro",
            ),
        }
    }
    pub fn section(self) -> &'static str {
        match self {
            Self::Occasional => "A.6",
            Self::Enclosed => "A.7",
            _ => "A.8",
        }
    }
    pub fn air(self) -> bool {
        matches!(self, Self::Vented | Self::Open)
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Choice {
    pub kind: Kind,
    pub temperature: Option<f64>,
    pub outside: Option<f64>,
    pub different_period: bool,
    pub intermittent: bool,
    pub independent: bool,
    pub renovation: bool,
    pub eligible: bool,
    pub reference: String,
}
impl Choice {
    pub fn factor(&self) -> Result<Option<f64>> {
        Ok(Some(match self.kind {
            Kind::Heated | Kind::Conventional => 0.,
            Kind::OtherUse => 0.2,
            Kind::Sealed | Kind::Plant | Kind::Occasional => 0.5,
            Kind::Leaky => 0.8,
            Kind::Vented | Kind::Open => 1.,
            Kind::Individual => {
                let t = self
                    .temperature
                    .context("Temperatur des Nebenraums / Temperatura del locale")?;
                let e = self
                    .outside
                    .context("Außentemperatur / Temperatura esterna")?;
                ensure!(
                    self.different_period,
                    "Abweichende Heizzeit bestätigen / Confermare il diverso periodo di riscaldamento"
                );
                ensure!(
                    t.is_finite() && e.is_finite() && e < 20. && t >= e && t < 20.,
                    "Temperaturbereich / Intervallo · Te ≤ Ti < 20 °C"
                );
                (20. - t) / (20. - e)
            }
            Kind::Enclosed => return Ok(None),
        }))
    }
    pub fn check(&self) -> Result<()> {
        self.factor()?;
        ensure!(
            self.reference.len() <= 1024 && !self.reference.chars().any(|c| c.is_control()),
            "Beleg / Riferimento"
        );
        match self.kind {
            Kind::Occasional => {
                ensure!(
                    self.intermittent,
                    "Nutzung und Aufenthalt bestätigen / Confermare uso e presenza saltuaria"
                );
                ensure!(
                    self.independent,
                    "Unabhängigen Heizkreis bestätigen / Confermare circuito di riscaldamento indipendente"
                );
            }
            Kind::Enclosed => ensure!(
                self.eligible,
                "Heizraum, Garage und Pflicht zur Dauerlüftung ausschließen / Escludere centrale termica, autorimessa e ventilazione permanente obbligatoria"
            ),
            _ => (),
        }
        Ok(())
    }
    pub fn renovation_allowed(&self, kind: usize) -> bool {
        self.kind != Kind::Occasional
            || matches!(kind, 3 | 4 | 8)
            || matches!(kind, 2 | 7) && self.renovation
    }
}
pub type Choices = BTreeMap<String, Choice>;
pub(in crate::klimahaus) fn label(key: &str, other: Option<usize>) -> String {
    other.map_or_else(|| key.to_string(), |i| format!("{key}-R{}", i + 1))
}
pub fn heated(m: &Model, i: usize) -> bool {
    let z = &m.zones[i];
    z.inside && !m.shell.boundary.unheated.contains(&z.id)
}
pub fn validate(c: &Case, cfg: &Settings) -> Result<()> {
    if cfg.adjacent.is_empty() {
        return Ok(());
    }
    ensure!(
        !cfg.envelope_manual,
        "Nebenräume benötigen die Modellhülle / Per i locali adiacenti usare l’involucro del modello"
    );
    ensure!(
        cfg.adjacent.len() <= c.model.zones.len(),
        "Raumanzahl / Numero di locali"
    );
    let mut left = 0;
    for z in &c.model.zones {
        if !cfg.adjacent.contains_key(&z.id)
            && z.inside
            && !c.model.shell.boundary.unheated.contains(&z.id)
        {
            left += 1;
        }
    }
    ensure!(
        left > 0,
        "Mindestens einen beheizten Raum behalten / Conservare almeno un locale riscaldato"
    );
    for (id, q) in &cfg.adjacent {
        let mut rooms = c
            .model
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| &z.id == id);
        let (i, _) = rooms
            .next()
            .context("Nebenraum fehlt / Locale adiacente mancante")?;
        ensure!(rooms.next().is_none(), "Raumkennung / ID locale");
        q.check()
            .with_context(|| format!("{} · R{}", q.kind.section(), i + 1))?;
        ensure!(
            !cfg.voids.iter().any(|o| o.lower == *id || o.upper == *id),
            "Luftraum an einem Nebenraum / Doppia altezza verso un locale adiacente · R{}",
            i + 1
        );
    }
    Ok(())
}
/// A.7 includes the enclosing surfaces and the gross volume. For room
/// usage, daylight and mechanical ventilation only heated space is used.
fn model<'a>(c: &'a Case, cfg: &Settings, include_enclosed: bool) -> Cow<'a, Case> {
    if cfg.adjacent.is_empty() {
        return Cow::Borrowed(c);
    }
    let mut copy = c.clone();
    let m = &mut copy.model;
    for z in &mut m.zones {
        if let Some(q) = cfg.adjacent.get(&z.id) {
            if include_enclosed && q.kind == Kind::Enclosed {
                z.inside = true;
                m.shell.boundary.unheated.remove(&z.id);
            } else {
                m.shell.boundary.unheated.insert(z.id.clone());
            }
        }
    }
    Cow::Owned(copy)
}
pub fn thermal<'a>(c: &'a Case, cfg: &Settings) -> Cow<'a, Case> {
    model(c, cfg, true)
}
pub fn occupied<'a>(c: &'a Case, cfg: &Settings) -> Cow<'a, Case> {
    model(c, cfg, false)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Room {
    pub room: usize,
    pub floor: usize,
    pub id: String,
    pub name: String,
    pub choice: Choice,
    pub factor: Option<f64>,
    pub gross_m3: f64,
    pub excluded_gross_m2: f64,
    pub net_m2: f64,
    pub net_m3: f64,
}
impl Room {
    pub fn format(&self, l: Lang) -> String {
        self.factor.map_or_else(
            || format!("{} m³", l.num(self.gross_m3, 3)),
            |f| format!("fi {}", l.num(f, 4)),
        )
    }
}
pub fn enclosed(cfg: &Settings, z: &Zone) -> bool {
    cfg.adjacent
        .get(&z.id)
        .is_some_and(|q| q.kind == Kind::Enclosed)
}
pub(in crate::klimahaus) fn measure(inv: &mut Inventory, m: &Model, cfg: &Settings) -> Result<()> {
    for (i, z) in m.zones.iter().enumerate() {
        let Some(q) = cfg.adjacent.get(&z.id) else {
            continue;
        };
        let (mut gross_m3, mut excluded_gross_m2) = (0., 0.);
        if q.kind == Kind::Enclosed {
            let ext = inv
                .exterior
                .as_mut()
                .context("A.7 · Außenmaß / Misure esterne")?;
            gross_m3 = ext.space_m3[i];
            excluded_gross_m2 = ext.space_m2[i];
            ensure!(
                gross_m3 > 0. && excluded_gross_m2 >= 0.,
                "A.7 · Hülle / Involucro · R{}",
                i + 1
            );
            let band = ext
                .bands
                .get_mut(&z.floor)
                .context("A.7 · Geschoss / Piano")?;
            band.gross_m2 = (band.gross_m2 - excluded_gross_m2).max(0.);
            ext.space_m2[i] = 0.;
            for total in [
                &mut inv.totals,
                inv.floors
                    .get_mut(&z.floor)
                    .context("A.7 · Geschoss / Piano")?,
            ] {
                total.contour_m2 = (total.contour_m2 - excluded_gross_m2).max(0.);
                total.net_m2 = (total.net_m2 - z.area).max(0.);
                total.net_m3 = (total.net_m3 - z.volume).max(0.);
            }
            for shape in inv
                .shapes
                .iter_mut()
                .filter(|s| s.layer == "KH-ZONE" && s.key == z.id)
            {
                shape.layer = "KH-COLD";
            }
        }
        inv.adjacent.push(Room {
            room: i + 1,
            floor: z.floor,
            id: z.id.clone(),
            name: z.name.clone(),
            choice: q.clone(),
            factor: q.factor()?,
            gross_m3,
            excluded_gross_m2,
            net_m2: z.area,
            net_m3: z.volume,
        });
    }
    ensure!(
        cfg.adjacent.is_empty()
            || inv.totals.contour_m2 > 0. && inv.totals.net_m2 > 0. && inv.totals.net_m3 > 0.,
        "A.7 · Beheizte Flächen prüfen / Verificare superfici riscaldate"
    );
    Ok(())
}
