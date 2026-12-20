//! Country packages contain workflow metadata. There is deliberately no built-in
//! numerical pass criterion until a method and a jurisdiction have been reviewed.
use crate::model::{COUNTRIES, Lang, Note, SUBJECTS, Site};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
pub const IDS: [&str; 13] = [
    "THERMAL", "BRIDGE", "MOISTURE", "ENERGY", "SUMMER", "VENT", "LIGHT", "RT", "AIR", "IMPACT",
    "HVAC", "NOISE", "GLAZING",
];
#[derive(Debug, Serialize, Deserialize)]
pub struct Package {
    pub code: String,
    pub edition: String,
    pub title: [String; 2],
    pub levels: [[String; 2]; 3],
    pub areas: Vec<String>,
    pub subjects: Vec<String>,
}
impl Package {
    pub fn name(&self, l: Lang) -> &str {
        l.t(&self.title[0], &self.title[1])
    }
    pub fn level(&self, l: Lang, index: usize) -> &str {
        l.t(&self.levels[index][0], &self.levels[index][1])
    }
}
pub fn all(_l: Lang) -> &'static [Package; 3] {
    static PACKS: OnceLock<[Package; 3]> = OnceLock::new();
    PACKS.get_or_init(|| {
        [
            include_str!("../Laender/DE.json"),
            include_str!("../Laender/AT.json"),
            include_str!("../Laender/IT.json"),
        ]
        .map(|s| serde_json::from_str(s).expect("Embedded country package"))
    })
}
pub fn pack(site: &Site) -> &'static Package {
    let i = COUNTRIES
        .iter()
        .position(|k| *k == site.country)
        .unwrap_or(0);
    &all(Lang::De)[i]
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum State {
    Outside,
    Missing,
    Draft,
    Unreviewed,
}
impl State {
    pub fn name(self, l: Lang) -> &'static str {
        match self {
            Self::Outside => l.t("Anderer Geltungsbereich", "Altro ambito"),
            Self::Missing => l.t("Angaben fehlen", "Dati mancanti"),
            Self::Draft => l.t("Quelle in Prüfung", "Fonte in esame"),
            Self::Unreviewed => l.t("Ungeprüft", "Da verificare"),
        }
    }
}
pub fn state(pkg: &Package, site: &Site, subject: usize, note: Option<&Note>) -> State {
    if site.country != pkg.code
        || subject >= SUBJECTS.len()
        || !pkg.subjects.iter().any(|id| id == IDS[subject])
    {
        return State::Outside;
    }
    if site.validate().is_err()
        || [&site.city, &site.kind, &site.use_case, &site.region]
            .iter()
            .any(|v| v.trim().is_empty())
    {
        return State::Missing;
    }
    if !pkg.areas.contains(&site.region)
        || !matches!(site.kind.as_str(), "new" | "renovation" | "existing")
        || !matches!(
            site.use_case.as_str(),
            "residential" | "office" | "school" | "other"
        )
    {
        return State::Outside;
    }
    if let Some(n) = note {
        if [&n.source, &n.edition, &n.clause]
            .iter()
            .all(|v| !v.trim().is_empty())
        {
            return State::Draft;
        }
        if !n.source.is_empty() || !n.edition.is_empty() || !n.clause.is_empty() {
            return State::Missing;
        }
    }
    State::Unreviewed
}
pub fn kind(l: Lang, key: &str) -> &str {
    match key {
        "new" => l.t("Neubau", "Nuova costruzione"),
        "renovation" => l.t("Sanierung", "Riqualificazione"),
        "existing" => l.t("Bestand", "Edificio esistente"),
        _ => key,
    }
}
pub fn use_case(l: Lang, key: &str) -> &str {
    match key {
        "residential" => l.t("Wohnen", "Residenziale"),
        "office" => l.t("Büro", "Uffici"),
        "school" => l.t("Schule", "Scuola"),
        "other" => l.t("Andere", "Altro"),
        _ => key,
    }
}
