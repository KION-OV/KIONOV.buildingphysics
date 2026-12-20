//! Source-linked moisture requirements and monthly checks. A diffusion
//! balance is never a certificate, a transient simulation or approval of
//! the evidence for the installation of an ETICS system.
use super::*;
use crate::library::components::Spec;
use boundary::Boundary;
mod cycle;
pub use cycle::{Climate, Layer, Month, Section, Year, saturation};
mod assessment;
pub(super) use assessment::audit;
mod export;
pub(super) use export::write;
pub fn reason(id: &str, l: Lang) -> &'static str {
    match id {
        "scope" => l.t(
            "Dämmart und Umfang der Maßnahme klären.",
            "Verificare isolamento e portata dell’intervento.",
        ),
        "conflict" => l.t(
            "Eine zugehörige Fläche ist als saniert erfasst.",
            "Una superficie associata risulta risanata.",
        ),
        "system" => l.t(
            "Aufbau und Lage passen nicht zusammen.",
            "Stratigrafia e posizione non corrispondono.",
        ),
        "external" => l.t(
            "Externen Nachweis prüfen.",
            "Verificare la documentazione esterna.",
        ),
        "weather" => l.t(
            "Monatswerte für Temperatur und Luftfeuchte am Standort fehlen.",
            "Mancano i valori mensili di temperatura e umidità esterna.",
        ),
        "unused" => l.t(
            "Für diese Außenfläche gilt das Standortklima. Gesonderte Randwerte entfernen.",
            "Per questa superficie vale il clima locale. Rimuovere i dati del vano adiacente.",
        ),
        "adjacent" => l.t(
            "Monatliche Randbedingungen für Erdreich oder Nachbarraum ergänzen.",
            "Completare le condizioni mensili del terreno o del vano adiacente.",
        ),
        "inside" => l.t(
            "Innenklima nach Nutzung festlegen.",
            "Definire il clima interno per l’uso previsto.",
        ),
        "source" => l.t(
            "Nachweis zu UNI 10349 und Nutzung zuordnen.",
            "Indicare la fonte per UNI 10349 e l’utilizzo.",
        ),
        "usage" => l.t(
            "Bei dieser Nutzung eigene Monatswerte angeben.",
            "Specificare i valori mensili per questo utilizzo.",
        ),
        "materials" => l.t(
            "Schichten, μ-Werte und Rechentiefe prüfen.",
            "Verificare strati, fattori μ e discretizzazione.",
        ),
        "effects" => l.t(
            "Vereinfachtes Verfahren ungeeignet. Nachweis gemäß UNI EN 15026 prüfen.",
            "Metodo semplificato non idoneo. Verificare secondo UNI EN 15026.",
        ),
        "applicability" => l.t(
            "Anwendbarkeit des Monatsverfahrens prüfen.",
            "Verificare l’applicabilità del metodo mensile.",
        ),
        "paths" => l.t(
            "Parallele Pfade sind einzeln berechnet. Seitliche Feuchteströme gesondert beurteilen.",
            "Percorsi paralleli verificati singolarmente. Valutare i flussi laterali.",
        ),
        "ventilated" => l.t(
            "Belüftete Schicht und äußeren Abschluss gesondert prüfen.",
            "Controllare lo strato ventilato e il confine esterno.",
        ),
        "limit" => l.t(
            "Die anfallende Menge erreicht oder überschreitet die Grenze.",
            "Il quantitativo raggiunge o supera il limite.",
        ),
        "remaining" => l.t(
            "Keine vollständige Rücktrocknung im Jahreszyklus.",
            "Rievaporazione incompleta nel ciclo annuale.",
        ),
        "surface" => l.t(
            "Tauwasser an der Oberfläche gesondert prüfen.",
            "Verificare separatamente la condensa superficiale.",
        ),
        _ => l.t("Prüfen", "Verificare"),
    }
}
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Interior {
    #[default]
    Unknown,
    Normal,
    High,
    Monthly,
}
impl Interior {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t("Nutzung wählen", "Scegli utilizzo"),
            Self::Normal => l.t(
                "A · Wohnung oder Büro, normale Belegung",
                "A · Alloggio o ufficio, occupazione normale",
            ),
            Self::High => l.t(
                "B · Wohnung oder Büro, hohe Belegung",
                "B · Alloggio o ufficio, occupazione elevata",
            ),
            Self::Monthly => l.t(
                "Eigene Monatswerte nach Nutzung",
                "Valori mensili per utilizzo",
            ),
        }
    }
    pub fn values(self, te: f64) -> Option<[f64; 2]> {
        let base = match self {
            Self::Normal => 35.,
            Self::High => 40.,
            _ => return None,
        };
        Some([
            20. + 0.5 * (te - 10.).clamp(0., 10.),
            base + (te + 10.).clamp(0., 30.),
        ])
    }
}
pub type Series = [[f64; 2]; 12];
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum System {
    #[default]
    Unknown,
    Other,
    Etics,
    Interior,
    Core,
    TimberRoof,
}
impl System {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t(
                "Dämmung und Aufbau prüfen",
                "Verificare isolamento e stratigrafia",
            ),
            Self::Other => l.t("Sonstiger Aufbau", "Altra stratigrafia"),
            Self::Etics => l.t("Außendämmung mit WDVS", "Cappotto esterno ETICS"),
            Self::Interior => l.t("Innendämmung", "Isolamento interno"),
            Self::Core => l.t("Kerndämmung", "Isolamento in intercapedine"),
            Self::TimberRoof => l.t(
                "Flachdach aus Holz, unbelüftet",
                "Tetto piano in legno non ventilato",
            ),
        }
    }
    fn required(self, new: bool, affected: Option<bool>) -> Option<bool> {
        match self {
            Self::Unknown => None,
            Self::Other | Self::Etics => Some(false),
            Self::Interior | Self::Core if new => Some(false),
            Self::TimberRoof if new => Some(true),
            _ => affected,
        }
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Choice {
    pub system: System,
    pub affected: Option<bool>,
    pub required: bool,
    pub calculate: bool,
    pub applicable: Option<bool>,
    pub external: bool,
    pub limit: Option<f64>,
    pub reference: String,
    pub installation: String,
    pub eta: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boundary: Option<Series>,
}
impl Choice {
    pub fn allowance(&self) -> f64 {
        self.limit.unwrap_or(500.)
    }
    fn checked(&self) -> bool {
        self.limit.is_none_or(|v| v > 0. && v <= 500.)
            && valid_text(&self.reference)
            && valid_text(&self.installation)
            && valid_text(&self.eta)
            && valid_series(self.boundary.as_ref(), false)
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub interior: Interior,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outside: Option<Series>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inside: Option<Series>,
    pub source: String,
    pub elements: BTreeMap<String, Choice>,
}
fn valid_text(s: &str) -> bool {
    s.len() <= 1024 && !s.chars().any(char::is_control)
}
fn valid_series(v: Option<&Series>, inside: bool) -> bool {
    v.is_none_or(|series| {
        series.iter().all(|[t, rh]| {
            (if inside { -50. } else { -80. }..=70.).contains(t) && *rh > 0. && *rh <= 100.
        })
    })
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            valid_text(&self.source)
                && valid_series(self.outside.as_ref(), false)
                && valid_series(self.inside.as_ref(), true)
                && self.elements.len() <= 200
                && self
                    .elements
                    .iter()
                    .all(|(id, v)| !id.trim().is_empty() && valid_text(id) && v.checked()),
            "Feuchte · Monatsdaten und Grenzwerte / Umidità · dati mensili e limiti"
        );
        Ok(())
    }
    pub fn climate(&self, external: &Series, custom: Option<&Series>) -> Option<[Climate; 12]> {
        let mut v = Vec::with_capacity(12);
        for (i, &[te, rh_e]) in self.outside.as_ref().unwrap_or(external).iter().enumerate() {
            // Indoor load is a function of site weather. For a partition
            // the room across the wall must not determine indoor occupancy.
            let [ti, rh_i] = if self.interior == Interior::Monthly {
                self.inside?[i]
            } else {
                self.interior.values(te)?
            };
            let [te, rh_e] = custom.map_or([te, rh_e], |t| t[i]);
            let m = Climate { te, rh_e, ti, rh_i };
            if !m.valid() {
                return None;
            }
            v.push(m);
        }
        v.try_into().ok()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub key: String,
    pub product: String,
    pub positions: Vec<String>,
    pub code: u8,
    pub outdoor: bool,
    pub affected: Option<bool>,
    pub required: Option<bool>,
    pub etics: bool,
    pub limit: f64,
    pub years: Vec<Year>,
    pub reasons: Vec<String>,
    pub outcome: Outcome,
}
impl Entry {
    pub fn peak(&self) -> Option<f64> {
        self.years.iter().map(|v| v.peak).reduce(f64::max)
    }
    pub fn remaining(&self) -> Option<f64> {
        self.years.iter().map(|v| v.remaining).reduce(f64::max)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Summary {
    pub elements: Vec<Entry>,
    pub weather: Option<Series>,
    pub source: String,
    pub orphan: Vec<String>,
    pub legal: bool,
    pub new: bool,
    pub usage: usize,
}
fn sections(spec: &Spec) -> Option<Vec<Section>> {
    spec.check().ok()?;
    let p = &spec.part;
    let mut cuts = vec![0., 1.];
    for q in &p.layers {
        if let Some(other) = &q.parallel {
            cuts.push(other.fraction)
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let mut sections = Vec::new();
    let mut count = 0usize;
    for w in cuts.windows(2) {
        let middle = (w[0] + w[1]) * 0.5;
        let mut layers = Vec::with_capacity(p.layers.len());
        // The shared library stores layers from the exterior to the room.
        for q in &p.layers {
            let id = q
                .parallel
                .as_ref()
                .filter(|v| middle < v.fraction)
                .map_or(&q.material, |v| &v.material);
            let m = spec.materials.get(id)?;
            layers.push(Layer {
                name: m.name.clone(),
                material: id.clone(),
                mm: q.mm,
                lambda: m.lambda,
                mu: m.mu,
            });
        }
        let section = Section::new(w[1] - w[0], p.rsi, p.rse, layers)?;
        count += section.nodes.len();
        if count > 1024 {
            return None;
        }
        sections.push(section);
    }
    Some(sections)
}
