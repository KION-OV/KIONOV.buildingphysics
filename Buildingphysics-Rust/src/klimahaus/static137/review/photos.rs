//! Explicit, revision-bound links between construction photographs and the
//! detail schedule. A filename is a label, never evidence of comparability.
use super::*;
mod register;
pub(crate) use register::write;
pub use register::{KEY, Row, attach, register, rows};
#[cfg(test)]
mod tests;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    #[default]
    Detail,
    Position,
    Phase,
    Plant,
}
impl Subject {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Detail => l.t("Anschlusstyp", "Tipo di nodo"),
            Self::Position => l.t("Position", "Posizione"),
            Self::Phase => l.t("Bauphase", "Fase di cantiere"),
            Self::Plant => l.t("Anlage", "Impianto"),
        }
    }
    pub fn fixed(self) -> Option<&'static str> {
        match self {
            Self::Phase => Some("phase"),
            Self::Plant => Some("plant"),
            _ => None,
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub subject: Subject,
    pub code: String,
    pub number: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub type_hash: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub location_hash: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ruler: Option<bool>,
}
fn code_ok(code: &str) -> bool {
    let key = code
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    // Require a compact, portable identifier. The source path is never reused.
    valid_id(code)
        && code.len() <= 40
        && code.as_bytes()[0].is_ascii_alphabetic()
        && code
            .as_bytes()
            .last()
            .is_some_and(u8::is_ascii_alphanumeric)
        && !matches!(key.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(key.len() == 4
            && (key.starts_with("COM") || key.starts_with("LPT"))
            && key.as_bytes()[3].is_ascii_digit())
}
pub fn parse(name: &str) -> Option<(&str, u32)> {
    let (code, n) = name.split_once('#')?;
    if !code_ok(code) || n.len() > 9 || n.is_empty() || !n.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n = n.parse::<u32>().ok()?;
    (n > 0).then_some((code, n))
}
pub fn supported(name: &str) -> bool {
    suffix(name)
        .is_ok_and(|s| matches!(s.as_str(), "pdf" | "jpg" | "jpeg" | "png" | "tif" | "tiff"))
}
impl Binding {
    pub(super) fn validate(&self) -> Result<()> {
        let valid = match self.subject {
            Subject::Detail => hex(&self.type_hash) && self.location_hash.is_empty(),
            Subject::Position => hex(&self.type_hash) && hex(&self.location_hash),
            _ => self.type_hash.is_empty() && self.location_hash.is_empty(),
        };
        ensure!(
            valid
                && code_ok(&self.code)
                && (1..=999999999).contains(&self.number)
                && self.note.len() <= 512
                && !self.note.chars().any(|c| c.is_control()),
            "Fotobezeichnung / Codice foto"
        );
        Ok(())
    }
    pub fn stem(&self) -> String {
        format!("{}#{}", self.code, self.number)
    }
}
fn numbers(zones: &[usize]) -> Vec<String> {
    zones.iter().map(|n| format!("R{}", n + 1)).collect()
}
fn room_ids<'de, D: serde::Deserializer<'de>>(
    data: D,
) -> std::result::Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    struct GeometricLine {
        zones: Vec<usize>,
    }
    Ok(numbers(&GeometricLine::deserialize(data)?.zones))
}
pub fn surface(id: &str) -> &str {
    id.split_once(":room/").map_or(id, |(k, _)| k)
}
#[derive(Clone, Debug, Deserialize)]
pub struct Spot {
    pub id: String,
    pub detail: String,
    pub type_hash: String,
    pub location_hash: String,
    pub surfaces: Vec<String>,
    pub zones: Vec<String>,
    #[serde(rename = "line", deserialize_with = "room_ids")]
    pub rooms: Vec<String>,
}
#[derive(Default, Debug, Deserialize)]
pub struct Locator {
    pub code: String,
    pub ids: Vec<String>,
}
#[derive(Default, Debug, Deserialize)]
pub struct Index {
    pub lines: Vec<Spot>,
    pub positions: Vec<Locator>,
}
impl Index {
    pub fn new(c: &Case) -> Self {
        let thermal = c.kh_static.as_ref().map(|cfg| adjacent::thermal(c, cfg));
        let c = thermal.as_deref().unwrap_or(c);
        let j = c.junctions();
        let ids = crate::klimahaus::details::identities(c, &j, c.kh_static.as_ref());
        let lines = ids
            .into_iter()
            .zip(&j.graph.lines)
            .enumerate()
            .map(|(i, (key, line))| Spot {
                id: format!("J-{:04}", i + 1),
                detail: key.code,
                type_hash: key.token,
                location_hash: key.place,
                surfaces: line.parts.clone(),
                rooms: numbers(&line.zones),
                zones: line
                    .zones
                    .iter()
                    .filter_map(|&i| c.model.zones.get(i))
                    .map(|z| z.id.clone())
                    .collect(),
            })
            .collect();
        Self {
            lines,
            positions: vec![],
        }
    }
    pub fn origin(&self, subject: Subject, key: &str) -> Option<&Spot> {
        self.lines.iter().find(|r| match subject {
            Subject::Detail => r.detail == key,
            Subject::Position => r.id == key,
            _ => false,
        })
    }
    pub fn resolve(&self, b: &Binding) -> Option<&Spot> {
        let mut hits = self.lines.iter().filter(|r| {
            r.type_hash == b.type_hash
                && (b.location_hash.is_empty() || r.location_hash == b.location_hash)
        });
        let first = hits.next()?;
        if b.subject == Subject::Position && hits.next().is_some() {
            return None;
        }
        Some(first)
    }
    pub fn selector(&self, b: &Binding) -> Option<String> {
        if let Some(key) = b.subject.fixed() {
            return Some(key.to_owned());
        }
        self.resolve(b).map(|p| {
            if b.subject == Subject::Detail {
                p.detail.clone()
            } else {
                p.id.clone()
            }
        })
    }
    pub fn binding(&self, anchor: &str, tag: &str) -> Result<Binding> {
        let (code, number) = parse(tag).context("Fotobezeichnung / Codice foto · A.N1a#1")?;
        let subject = match anchor {
            "phase" => Subject::Phase,
            "plant" => Subject::Plant,
            v if v.starts_with("J-") => Subject::Position,
            _ => Subject::Detail,
        };
        let mut b = Binding {
            subject,
            code: code.into(),
            number,
            type_hash: String::new(),
            location_hash: String::new(),
            note: String::new(),
            ruler: None,
        };
        if subject.fixed().is_none() {
            let r = self
                .origin(subject, anchor)
                .context("Anschluss fehlt / Nodo assente")?;
            b.type_hash = r.type_hash.clone();
            if subject == Subject::Position {
                b.location_hash = r.location_hash.clone();
            }
        }
        self.verify(&b)?;
        Ok(b)
    }
    pub fn verify(&self, b: &Binding) -> Result<()> {
        b.validate()?;
        let reserved = b.code.to_ascii_uppercase();
        let spot = self.resolve(b);
        ensure!(
            b.subject.fixed().is_some() || spot.is_some(),
            "Anschluss prüfen / Verificare nodo"
        );
        if reserved.starts_with("KH-") || reserved.starts_with("J-") {
            ensure!(
                spot.is_some_and(|p| p.detail == b.code),
                "Detailnummer prüfen / Verificare codice dettaglio"
            );
        }
        Ok(())
    }
    pub fn get(&self, record: &Record) -> Option<Binding> {
        if let Some(b) = record.photo.as_ref() {
            self.verify(b).ok()?;
            return Some(b.clone());
        }
        // Old projects used only the current working drawing code as filename.
        let stem = record.name.rsplit_once('.')?.0;
        let (prefix, _) = parse(stem)?;
        self.origin(Subject::Detail, prefix)?;
        self.binding(prefix, stem).ok()
    }
}
