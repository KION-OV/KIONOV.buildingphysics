//! Separate South Tyrol documents. A draft can be written only to a new
//! copy of a verified PDF or DOCX. No signatures or consents.
use super::*;
use review::Outcome;
mod audit;
mod b3;
mod b4;
mod compare;
mod concrete;
mod renewal;
mod report;
mod schema;
#[cfg(test)]
mod tests;
mod word;
mod writer;
pub use audit::{Review, assess};
pub use concrete::{Batch, Concrete};
pub use renewal::Dates;
pub use report::Entry;
pub(super) use report::write;
pub use schema::{Choice, Control, Spec, fields};
pub use writer::{fill, original, register, registered};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Kind {
    B3,
    B4,
    #[serde(rename = "renewal")]
    Renewal,
    #[serde(rename = "concrete")]
    Concrete,
    #[serde(rename = "certificate")]
    CertificateData,
    M2,
    #[serde(rename = "M2-it")]
    M2It,
}
impl Kind {
    pub const ALL: [Self; 7] = [
        Self::B3,
        Self::B4,
        Self::Renewal,
        Self::Concrete,
        Self::CertificateData,
        Self::M2,
        Self::M2It,
    ];
    pub fn word(self) -> bool {
        matches!(self, Self::CertificateData | Self::M2 | Self::M2It)
    }
    pub fn extension(self) -> &'static str {
        if self.word() { "docx" } else { "pdf" }
    }
    pub fn format(self) -> &'static str {
        if self.word() { "DOCX" } else { "PDF" }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::B3 => "B3",
            Self::B4 => "B4",
            Self::Renewal => "renewal",
            Self::Concrete => "concrete",
            Self::CertificateData => "certificate",
            Self::M2 => "M2",
            Self::M2It => "M2-it",
        }
    }
    pub fn source(self) -> &'static str {
        match self {
            Self::B3 => "1039",
            Self::B4 => "1053",
            Self::Renewal => "1153",
            Self::Concrete => "1349",
            Self::CertificateData => "1089",
            Self::M2 => "1219",
            Self::M2It => "1221",
        }
    }
    pub fn name(self, l: Lang) -> &'static str {
        match self {
            Self::B3 => l.t("B3 · Bestand Klasse G", "B3 · Esistente in classe G"),
            Self::B4 => l.t("B4 · Anlagentechnik", "B4 · Questionario impianti"),
            Self::Renewal => l.t("Ausweis erneuern", "Rinnovo certificato"),
            Self::Concrete => l.t("Nature · Ortbeton", "Nature · Calcestruzzo"),
            Self::CertificateData => l.t(
                "Daten für den Energieausweis",
                "Dati per il certificato energetico",
            ),
            Self::M2 => l.t("M2 · Bauauflagen auf Deutsch", "M2 · Vincoli in tedesco"),
            Self::M2It => l.t(
                "M2 · Bauauflagen auf Italienisch",
                "M2 · Vincoli in italiano",
            ),
        }
    }
    pub fn output(self) -> &'static str {
        match self {
            Self::B3 => "B3-Entwurf.pdf",
            Self::B4 => "B4-Entwurf.pdf",
            Self::Renewal => "Erneuerung-Entwurf.pdf",
            Self::Concrete => "Beton-Entwurf.pdf",
            Self::CertificateData => "Ausweisdaten-Entwurf.docx",
            Self::M2 => "M2-Entwurf.docx",
            Self::M2It => "M2-Bozza.docx",
        }
    }
    pub fn available(self, a: &Application) -> bool {
        self.supports(a.code)
    }
    pub(super) fn supports(self, code: Option<Code>) -> bool {
        match self {
            Self::B3 => code == Some(Code::B3),
            Self::B4 => code == Some(Code::B4),
            Self::M2 | Self::M2It => code.is_none_or(|c| {
                matches!(
                    c,
                    Code::S1
                        | Code::S1E
                        | Code::S1R
                        | Code::S1RE
                        | Code::S2
                        | Code::S2R
                        | Code::S3
                        | Code::S4
                )
            }),
            Self::Renewal | Self::Concrete | Self::CertificateData => true,
        }
    }
    pub fn groups(self, l: Lang) -> Vec<&'static str> {
        match self {
            Self::B3 => vec![
                l.t("Antrag und Eigentum", "Domanda e proprietà"),
                l.t("Gebäude und Eingriffe", "Edificio e interventi"),
                l.t("Gebäudehülle", "Involucro"),
                l.t("Verglasung und Heizung", "Vetri e riscaldamento"),
                l.t("Energieträger", "Vettori energetici"),
                l.t("Verteilung und Anlagen", "Distribuzione e impianti"),
                l.t("Vorjahresverbrauch", "Consumi dell’anno precedente"),
            ],
            Self::B4 => vec![
                l.t("Frühere Berechnung", "Calcolo precedente"),
                l.t("Lüftung und Wärmeabgabe", "Ventilazione ed emissione"),
                l.t("Heizung", "Riscaldamento"),
                l.t("Warmwasser", "Acqua calda"),
                l.t("Solarthermie und PV", "Solare termico e FV"),
            ],
            Self::Renewal => vec![l.t("Ausweis und Fristen", "Certificato e scadenze")],
            Self::Concrete => vec![
                l.t("Lieferant und Lieferung", "Fornitore e consegna"),
                l.t("Betonsorten", "Tipi di calcestruzzo"),
            ],
            Self::CertificateData => vec![
                l.t("Projekt und Name", "Progetto e nome"),
                l.t("Adresse in beiden Sprachen", "Indirizzo nelle due lingue"),
                l.t("Kataster und Einheiten", "Catasto e subalterni"),
            ],
            Self::M2 | Self::M2It => vec![
                l.t("Eigentum und Gebäude", "Proprietà ed edificio"),
                l.t("Bindungen", "Vincoli"),
                l.t("Betroffene Teile 1–5", "Elementi interessati 1–5"),
                l.t("Betroffene Teile 6–10", "Elementi interessati 6–10"),
            ],
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sheet {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, String>,
}
impl Sheet {
    pub fn empty(&self) -> bool {
        self.form.is_none() && self.values.values().all(|v| v.trim().is_empty())
    }
    pub fn get(&self, key: &str) -> &str {
        self.values.get(key).map(|s| s.trim()).unwrap_or_default()
    }
    pub fn number(&self, key: &str) -> Option<f64> {
        self.get(key)
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    }
    pub fn yes(&self, key: &str) -> bool {
        self.get(key) == "yes"
    }
    pub fn marked(&self, key: &str) -> bool {
        !self.get(key).is_empty()
    }
    pub fn validate(&self, k: Kind) -> Result<()> {
        if let Some(hash) = &self.form {
            ensure!(hash == &original(k)?.0, "{} · {}", k.format(), k.source());
        }
        let list = fields(k, Lang::De);
        for (key, value) in &self.values {
            let spec = list
                .iter()
                .find(|f| f.key == *key)
                .with_context(|| format!("{} · {key}", k.key()))?;
            spec.validate(value)
                .with_context(|| format!("{} · {key}", k.key()))?;
        }
        Ok(())
    }
}
