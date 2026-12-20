//! Solar-exposed wall and roof components. The same construction may serve
//! exposed and protected surfaces. Thresholds apply per surface, material
//! results are read once per construction in the local calculation.
use super::super::boundary::Boundary;
use super::*;
mod assessment;
mod export;
#[cfg(test)]
mod tests;
pub(super) use assessment::audit;
pub(super) use export::write;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Surface {
    pub exposed: Option<bool>,
    pub renovated: Option<bool>,
    pub absorption: Option<f64>,
    pub emissivity: Option<f64>,
    pub winter: Option<f64>,
    pub summer: Option<f64>,
    pub sky: Option<f64>,
    pub reference: String,
}
impl Surface {
    pub fn fields(&self) -> [(&'static str, Option<f64>); 5] {
        [
            ("H", self.absorption),
            ("I", self.emissivity),
            ("J", self.winter),
            ("K", self.summer),
            ("L", self.sky),
        ]
    }
    fn validate(&self, key: &str) -> Result<()> {
        ensure!(
            !key.trim().is_empty()
                && key.chars().count() <= 4096
                && !key.chars().any(char::is_control)
                && self.reference.chars().count() <= 160
                && !self.reference.chars().any(char::is_control)
                && self
                    .fields()
                    .into_iter()
                    .filter_map(|(_, n)| n)
                    .all(|n| (0.0..=1.0).contains(&n)),
            "Außenflächen / Superfici esterne · {key}"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub coverage_pct: Option<f64>,
    pub surfaces: BTreeMap<String, Surface>,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.coverage_pct.is_none_or(|v| (0.0..=100.).contains(&v))
                && self.surfaces.len() <= 100,
            "Kühldeckung oder Außenflächen / Copertura del raffrescamento o superfici esterne"
        );
        for (k, v) in &self.surfaces {
            v.validate(k)?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Link {
    pub key: String,
    pub source: String,
    pub row: usize,
    pub direction: Option<usize>,
}
/// The model ID is stable across a change in ordering. The slope's bearing
/// in plan coordinates distinguishes the two halves even when north changes.
pub(in crate::klimahaus::static137) fn feed(
    out: &mut Plan,
    s: &Settings,
    kind: Boundary,
    source: &str,
    row: usize,
    direction: Option<usize>,
    bearing: Option<f64>,
) -> Result<()> {
    if !matches!(kind, Boundary::Wall | Boundary::Roof | Boundary::Slope) {
        return Ok(());
    }
    let key = if let Some(b) = bearing {
        format!("{source}@{:.6}", b.rem_euclid(360.))
    } else {
        source.to_owned()
    };
    ensure!(
        !out.opaque.iter().any(|q| q.key == key),
        "Außenfläche doppelt / Superficie duplicata · {key}"
    );
    if let Some(q) = s.audit.opaque.surfaces.get(&key) {
        for (col, n) in q.fields() {
            if let Some(n) = n {
                out.add(OUTSIDE, &format!("{col}{row}"), n, "opaque");
            }
        }
    }
    out.opaque.push(Link {
        key,
        source: source.into(),
        row,
        direction,
    });
    Ok(())
}
pub(in crate::klimahaus::static137) fn check(out: &mut Plan, s: &Settings) -> Result<()> {
    let survey = &s.audit.opaque;
    if survey.surfaces.is_empty() {
        return Ok(());
    }
    ensure!(
        !s.envelope_manual,
        "Wände und Dach brauchen Modellflächen / Pareti e tetto richiedono le superfici del modello"
    );
    if survey
        .surfaces
        .keys()
        .any(|k| !out.opaque.iter().any(|q| q.key == *k))
    {
        out.issue("opaque-orphan");
    }
    Ok(())
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Assembly {
    pub sheet: usize,
    pub name: String,
    pub code: u8,
    pub u: Option<f64>,
    pub ki: Option<f64>,
    pub ke: Option<f64>,
    pub y12: Option<f64>,
    pub shift: Option<f64>,
    pub y11: Option<f64>,
    pub decrement: Option<f64>,
}
impl Assembly {
    pub fn cells(&self) -> [(&'static str, &'static str, Option<f64>); 7] {
        [
            ("u", "Z19", self.u),
            ("ki", "Z20", self.ki),
            ("ke", "Z21", self.ke),
            ("y12", "Z22", self.y12),
            ("shift", "Z23", self.shift),
            ("y11", "Z24", self.y11),
            ("f", "Z25", self.decrement),
        ]
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResultRow {
    pub key: String,
    pub source: String,
    pub row: usize,
    pub label: String,
    pub sheet: Option<usize>,
    pub area: Option<f64>,
    pub direction: Option<usize>,
    pub inclination: Option<f64>,
    pub parameters: [Option<f64>; 5],
    pub exposure: Outcome,
    pub requirement: Outcome,
    pub performance: Outcome,
    pub reasons: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summary {
    pub zone: String,
    pub cooling: Option<bool>,
    pub coverage_pct: Option<f64>,
    pub checks_active: bool,
    pub min_shift: Option<f64>,
    pub detailed: bool,
    pub cold: bool,
    pub assemblies: Vec<Assembly>,
    pub rows: Vec<ResultRow>,
}
impl Summary {
    pub fn assembly(&self, r: &ResultRow) -> Option<&Assembly> {
        self.assemblies.iter().find(|q| Some(q.sheet) == r.sheet)
    }
}
pub fn reason(s: &str, l: Lang) -> &'static str {
    match s {
        "zone" => l.t("Klimaangaben prüfen", "Verificare il clima"),
        "shift" => l.t("Phasenverschiebung", "Sfasamento"),
        "decrement" => l.t("Abschwächung", "Attenuazione"),
        "admittance" => l.t("Innere Admittanz", "Ammettenza interna"),
        "cooling" => l.t(
            "Kühlung mit voller Deckung nachweisen",
            "Documentare il raffrescamento al 100 %",
        ),
        "assembly" => l.t("Aufbau fehlt", "Stratigrafia mancante"),
        "exposure" => l.t("Direkte Sonne klären", "Chiarire l’esposizione solare"),
        "work" => l.t("Sanierungsumfang klären", "Verificare l’intervento"),
        _ => "–",
    }
}
