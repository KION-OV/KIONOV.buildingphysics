//! Local, read-only calculation using the user's unmodified 1.3.7 document.
//! No VBA, template text, climate database or cached formula values are embedded.
use crate::{
    model::{Case, Lang, Project},
    store,
    study::Study,
};
use anyhow::{Context, Result, bail, ensure};
use kionov_rechenblatt::{Book, Calculation, Key, Value};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};
pub mod adjacent;
pub mod application;
pub mod boundary;
pub mod balcony;
mod building;
pub mod cladding;
pub mod climate;
pub mod dimensions;
pub mod district;
pub mod dossier;
pub mod economics;
mod elevation;
pub use elevation::Elevation;
pub mod environment;
pub mod exchange;
pub mod ground;
mod house;
pub mod locality;
#[cfg(windows)]
pub(crate) mod office;
pub use house::{HouseExample, renovation_example, residential_example};
pub mod materials;
mod messages;
pub mod methods;
pub mod parcel;
mod positions;
mod reference;
mod report;
pub mod transfer;
pub use messages::issue;
pub mod dormer;
pub mod production;
pub mod review;
pub mod saved;
pub mod services;
pub mod shaft;
pub mod solar;
pub mod station;
pub mod stock;
#[cfg(test)]
mod tests;
pub mod usage;
pub mod structure;
pub mod workbook;
pub use reference::{Comparison, compare, write_check};
#[cfg(windows)]
pub use reference::{EmptyProject, checked_empty_project, empty_project};
pub use report::{
    Metric, Month, ResultSet, Run, Section, calculate, export, export_checked, metrics, sections,
    transfer,
};
#[cfg(test)]
pub(crate) use house::dach::{build as test_roof, gable as test_gable};

pub const VERSION: &str = "1.3.7";
pub const TEMPLATE: &str = "ProCasaClima 2022 V.1.3.7.xlsm";
pub const GENERAL: &str = "Allg. Daten - dati generali";
pub const OBJECT: &str = "Objektdaten - dati dell'oggetto";
pub const HEAT: &str = "Heizanlagen - Riscaldamento";
pub const COOL: &str = "Kühlanlagen - Raffrescamento";
pub const DHW: &str = "Wasseranlagen-ACS";
pub const AIR: &str = "Lüftung - ventilazione";
pub const SOLAR: &str = "Solaranlage - Impianti solari";
pub const LIGHT: &str = "Beleu-Illumin";
pub const SHADE: &str = "Verschattung-ombreggiatura";
pub const WINDOWS: &str = "Fenster-finestre";
pub const DOORS: &str = "Türen-porte";
pub const OUTSIDE: &str = "aussen-ext";
pub const BRIDGE: &str = "WB-PT";
pub const FLOOR: &str = "T-diff";
pub const QH: &str = "HWB-Qh";
pub const QC: &str = "KB+Entf-Qc+deum";
pub const SUMMARY: &str = "Zusamm-riepilogo";
pub const MONTHLY: &str = "monatliche Berechnung";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Input {
    Number(f64),
    Text(String),
    Flag(bool),
    Blank,
}
impl Input {
    pub fn from_value(v: Value) -> Result<Self> {
        Ok(match v {
            Value::Text(t) => Self::Text(t.to_string()),
            Value::Number(n) => Self::Number(n),
            Value::Bool(b) => Self::Flag(b),
            Value::Empty => Self::Blank,
            Value::Error(e) => bail!("{e}"),
        })
    }
    pub fn value(&self) -> Value {
        match self {
            Self::Text(t) => t.as_str().into(),
            Self::Number(n) => (*n).into(),
            Self::Flag(b) => (*b).into(),
            Self::Blank => Value::Empty,
        }
    }
    pub fn number(&self) -> Option<f64> {
        if let Self::Number(x) = self {
            Some(*x)
        } else {
            None
        }
    }
    pub fn display(&self) -> String {
        self.value().to_string()
    }
    pub(crate) fn check(&self) -> Result<()> {
        match self {
            Self::Number(n) => ensure!(n.is_finite() && n.abs() < 1e15, "Zahl / Numero"),
            Self::Text(s) => ensure!(
                s.chars().count() <= 2048
                    && !s.chars().any(|c| c.is_control() && c != '\n')
                    && !s.trim_start().starts_with(['=', '+', '@', '-']),
                "Text als Eingabe prüfen / Verificare testo"
            ),
            _ => (),
        }
        Ok(())
    }
}
impl From<f64> for Input {
    fn from(v: f64) -> Self {
        Self::Number(v)
    }
}
impl From<usize> for Input {
    fn from(v: usize) -> Self {
        Self::Number(v as f64)
    }
}
impl From<String> for Input {
    fn from(v: String) -> Self {
        Self::Text(v)
    }
}
impl From<&str> for Input {
    fn from(v: &str) -> Self {
        Self::Text(v.into())
    }
}
impl From<bool> for Input {
    fn from(v: bool) -> Self {
        Self::Flag(v)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// An installed station file selected for this variant. Absent for legacy controls.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather: Option<climate::Source>,
    /// Explicit example inputs. Never inferred from a site name.
    pub example: bool,
    pub fields: BTreeMap<String, Input>,
    /// Investment rows whose column G is derived from the current model.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub model_amounts: BTreeSet<u32>,
    pub types: BTreeMap<String, u8>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub cladding: cladding::Choices,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub environment: BTreeMap<String, environment::Declaration>,
    pub north_confirmed: bool,
    pub surfaces_confirmed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gauge: Option<super::geometry::Gauge>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cad: Option<super::cad::Source>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<super::phase::Selection>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub adjacent: adjacent::Choices,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shafts: Vec<shaft::Entry>,
    #[serde(skip_serializing_if = "dormer::Survey::empty")]
    pub dormers: dormer::Survey,
    #[serde(skip_serializing_if = "solar::Survey::empty")]
    pub solar: solar::Survey,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parcel: Option<parcel::Plot>,
    #[serde(skip_serializing_if = "stock::Survey::empty")]
    pub stock: stock::Survey,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub district: Option<district::Selection>,
    #[serde(skip_serializing_if = "application::Application::empty")]
    pub application: application::Application,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub voids: Vec<super::geometry::atria::Cut>,
    pub envelope_manual: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub internal_mass: bool,
    pub notes: String,
    #[serde(skip_serializing_if = "review::Audit::empty")]
    pub audit: review::Audit,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<saved::Saved>,
}
impl Settings {
    pub fn north(&self, p: &Project, c: &Case) -> Option<f64> {
        (self.north_confirmed
            || self.example
            || p.site.oriented && !c.model.questions.iter().any(|q| q == "north"))
        .then_some(p.site.north.rem_euclid(360.))
    }
    pub fn exterior(&self) -> Option<super::geometry::Gauge> {
        self.gauge.or_else(|| {
            (!self.envelope_manual
                && (!self.example
                    || self.parcel.is_some()
                    || !self.shafts.is_empty()
                    || self
                        .adjacent
                        .values()
                        .any(|q| q.kind == adjacent::Kind::Enclosed)))
            .then(Default::default)
        })
    }
    pub fn for_case(p: &Project, c: &Case) -> Self {
        c.kh_static.clone().unwrap_or_else(|| Self {
            example: p.sample && p.uid == "DEMO-HUELLE-6",
            ..Default::default()
        })
    }
    /// The optional offset in metres is relative to the selected municipality
    /// (G18). Use Elevation::offset with F18 to convert an absolute elevation.
    pub fn station(
        &mut self,
        group: u16,
        province: u16,
        town: u16,
        elevation_offset_m: Option<f64>,
    ) -> Result<()> {
        ensure!(
            (1..=4).contains(&group)
                && town > 0
                && (group != 1 || (1..=110).contains(&province))
                && (group != 4 || town <= 20),
            "Klimastandort / Località"
        );
        for (addr, v) in [
            ("I15", Some(group as f64)),
            (
                "I16",
                match group {
                    1 => Some(province as f64),
                    4 => Some(town as f64),
                    _ => None,
                },
            ),
            ("I17", Some(town as f64)),
            ("G18", elevation_offset_m),
        ] {
            self.fields.insert(
                format!("{OBJECT}!{addr}"),
                v.map(Input::Number).unwrap_or(Input::Blank),
            );
        }
        Ok(())
    }
}
pub type Fields = BTreeMap<String, Input>;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub version: String,
    pub project: String,
    pub variants: BTreeMap<String, Settings>,
}
pub fn apply(s: &mut Study, raw: &[u8]) -> Result<()> {
    let p: Preset = serde_json::from_slice(raw)?;
    ensure!(
        p.version == VERSION && p.project == s.project.uid && !p.variants.is_empty(),
        "Vorlage oder Projekt / Modello o progetto"
    );
    let mut cases = s.project.cases.clone();
    for (name, mut settings) in p.variants {
        ensure!(
            cases.iter().filter(|x| x.name == name).count() == 1,
            "Variante {name}"
        );
        ensure!(
            !settings.example || s.project.sample,
            "Beispieldaten / Dati di esempio"
        );
        for x in settings.fields.values() {
            x.check()?;
        }
        settings.audit.validate()?;
        settings.application.validate()?;
        if let Some(q) = &settings.district {
            q.verified()?;
            q.check_manual(&settings)?;
        }
        // A preset without CAD data must keep the validated storeys and
        // frozen phase baseline attached to this study or CLI invocation.
        if settings.cad.is_none() {
            settings.cad = cases
                .iter()
                .find(|c| c.name == name)
                .and_then(|c| c.kh_static.as_ref())
                .and_then(|s| s.cad.clone());
        }
        if let Some(cad) = &settings.cad {
            cad.check(&s.project, cases.iter().find(|c| c.name == name).unwrap())?;
        }
        let c = cases
            .iter_mut()
            .find(|q| q.name == name)
            .context("Variante")?;
        if settings.stock.empty() {
            settings.stock = c
                .kh_static
                .as_ref()
                .map(|old| old.stock.clone())
                .unwrap_or_default();
        } else {
            *c = stock::prepare(c, &mut settings)?;
        }
        if let Some(mut phase) = settings.phase.take() {
            let c = cases.iter().find(|q| q.name == name).context("Variante")?;
            phase.bind(&s.project, c, &settings)?;
            settings.phase = Some(phase);
            super::phase::prepare(&s.project, c, &settings)?;
        }
        if let Some(g) = settings.gauge {
            g.validate()?;
        }
        for data in settings.environment.values() {
            data.validate()?;
        }
        if !settings.voids.is_empty()
            || !settings.adjacent.is_empty()
            || !settings.shafts.is_empty()
            || !settings.dormers.empty()
            || settings.parcel.is_some()
            || !settings.solar.empty()
        {
            let c = cases.iter().find(|c| c.name == name).context("Variante")?;
            super::derive_with(&s.project, c, &settings)?;
        }
        cases.iter_mut().find(|c| c.name == name).unwrap().kh_static = Some(settings);
    }
    s.project.cases = cases;
    Ok(())
}
pub struct Template {
    pub path: PathBuf,
    pub sha256: String,
    pub book: Book,
    localities: std::sync::OnceLock<Option<locality::Directory>>,
}
pub fn find_template() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KIONOV_KH_TEMPLATE") {
        return Some(p.into());
    }
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        let home = PathBuf::from(home);
        for d in [
            "Documents/CasaClima/ProCasaClima/template",
            "Dokumente/CasaClima/ProCasaClima/template",
            ".local/share/kionov/klimahaus",
        ] {
            dirs.push(home.join(d));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        dirs.push(exe.with_file_name("ProCasaClima"));
    }
    dirs.into_iter()
        .map(|d| d.join(TEMPLATE))
        .find(|p| p.is_file())
}
impl Template {
    pub fn load(path: Option<&Path>) -> Result<Arc<Self>> {
        let file = path
            .map(Path::to_owned)
            .or_else(find_template)
            .context("Lokale Vorlage 1.3.7 wählen / Selezionare modello locale 1.3.7")?;
        ensure!(
            file.extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("xlsm")),
            "XLSM"
        );
        let raw = store::read(&file, 64)?;
        let sha256 = store::hash(&raw);
        let b = Book::read(std::io::Cursor::new(raw))?;
        let version = b.key(GENERAL, "K4")?;
        ensure!(
            !b.is_formula(version) && b.stored(version) == Value::from(VERSION),
            "ProCasaClima 1.3.7"
        );
        for sheet in [OUTSIDE, WINDOWS, DOORS, FLOOR] {
            let id = b.sheet_id(sheet).context("Vorlage / Modello")?;
            let (r1, r2, c1, c2) = match sheet {
                WINDOWS => (47, 197, 1, 9),
                DOORS => (15, 45, 2, 7),
                FLOOR => (8, 38, 3, 6),
                _ => (8, 107, 3, 12),
            };
            for k in b.inputs().filter(|k| {
                k.sheet == id
                    && ((r1..=r2).contains(&k.row)
                        || (sheet == DOORS && (62..=92).contains(&k.row)))
                    && (c1..=c2).contains(&k.col)
            }) {
                ensure!(
                    b.stored(k).is_empty(),
                    "Leere Vorlage erforderlich / Modello vuoto richiesto · {}",
                    b.label(k)
                );
            }
        }
        for m in metrics() {
            ensure!(
                b.is_formula(b.key(m.sheet, m.cell)?),
                "{}!{}",
                m.sheet,
                m.cell
            )
        }
        Ok(Arc::new(Self {
            path: file,
            sha256,
            book: b,
            localities: Default::default(),
        }))
    }
    pub fn key(&self, label: &str) -> Result<Key> {
        let (sheet, addr) = label
            .rsplit_once('!')
            .context("Blatt!Zelle / Foglio!Cella")?;
        let k = self.book.key(sheet, addr)?;
        ensure!(
            self.book.label(k) == label,
            "Zelladresse / Indirizzo · {label}"
        );
        Ok(k)
    }
    fn allowed_input(&self, k: Key) -> bool {
        let sheet = &self.book.sheets()[k.sheet as usize];
        if !self.book.editable(k) || !is_input_sheet(sheet) {
            return false;
        }
        if sheet == balcony::SHEET {
            return balcony::allowed(k);
        }
        // The general data sheet also carries program state, including
        // launcher flags. Only allow the project form itself.
        sheet != GENERAL
            || (k.row == 12 && matches!(k.col, 3 | 6) || (13..=51).contains(&k.row) && k.col == 5)
    }
    pub fn input(&self, label: &str) -> Result<Key> {
        let k = self.key(label)?;
        ensure!(
            self.allowed_input(k),
            "Kein Eingabefeld / Campo non modificabile · {label}"
        );
        Ok(k)
    }
    pub fn evaluate(&self, fields: &Fields) -> Result<Calculation<'_>> {
        let mut calc = self.book.calculation();
        for (label, v) in fields {
            let k = self.input(label)?;
            if self.book.sheets()[k.sheet as usize] == balcony::SHEET {
                balcony::check(k, v)?;
            } else {
                v.check()?;
            }
            calc.set(k, v.value())?;
        }
        Ok(calc)
    }
    pub fn options(&self, settings: &Fields, label: &str) -> Result<Vec<(usize, String)>> {
        let mut e = self.evaluate(settings)?;
        let k = self.input(label)?;
        let opts = e.options(k)?;
        Ok(opts
            .into_iter()
            .enumerate()
            .filter_map(|(i, v)| match v {
                Value::Text(t) if !t.trim().is_empty() => Some((i + 1, t.to_string())),
                Value::Number(n) if n != 0. => Some((i + 1, n.to_string())),
                _ => None,
            })
            .collect())
    }
    pub fn inputs(&self, sheet: &str) -> Result<Vec<Key>> {
        ensure!(is_input_sheet(sheet), "Eingabeblatt / Foglio dati");
        let id = self.book.sheet_id(sheet).context("Blatt / Foglio")?;
        let mut out: Vec<Key> = self
            .book
            .inputs()
            .filter(|k| k.sheet == id && self.allowed_input(*k))
            .collect();
        out.sort_unstable();
        Ok(out)
    }
}
pub fn is_input_sheet(sheet: &str) -> bool {
    sheet.parse::<u8>().is_ok_and(|n| (1..=30).contains(&n))
        || matches!(
            sheet,
            GENERAL
                | OBJECT
                | HEAT
                | COOL
                | DHW
                | AIR
                | SOLAR
                | LIGHT
                | SHADE
                | WINDOWS
                | DOORS
                | OUTSIDE
                | BRIDGE
                | FLOOR
                | balcony::SHEET
                | "innen-int"
                | "boden-terr"
                | "calc boden-terr(det)"
                | "Fensterlüft-vent nat"
                | "CO2"
                | "Nature"
                | "Wkw-idrico"
                | "Energieträger"
                | "Elektr Ener - Ausil elettrici"
                | "BACS"
                | "Daten-Dati"
                | "Investition-Investimento"
                | "Betrieb-Esercizio"
                | "Gesamtkosten-Costi globali"
                | "Dati gen_DLH6"
                | "DLH Nr.6 2025 art.4"
                | "Mobilität - Mobilità"
                | "BHKW"
                | "Aggr. Compatti"
                | "Klimadaten-Dati climatici User"
                | "Edificio_Riferimento"
                | "Nzeb"
                | "SIAPE"
                | "Klasse-Classe"
                | SUMMARY
                | QH
                | QC
        )
}
#[derive(Clone, Serialize)]
pub struct Plan {
    #[serde(skip)]
    pub(crate) positions: Vec<positions::Position>,
    #[serde(skip)]
    pub quantities: economics::Quantities,
    #[serde(skip)]
    pub(crate) wood_levels: Vec<review::timber::Floor>,
    pub transfers: Vec<transfer::Link>,
    pub adjacent: Vec<adjacent::Room>,
    pub shafts: Vec<shaft::Projection>,
    pub dormers: Vec<dormer::Projection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solar: Option<solar::Layout>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parcel: Option<parcel::Layout>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stock: Vec<stock::Record>,
    pub partitions: Vec<adjacent::Link>,
    pub voids: super::geometry::atria::Schedule,
    pub ground: Vec<ground::Link>,
    pub joints: Vec<review::joint::Link>,
    pub opaque: Vec<review::opaque::Link>,
    pub products: Vec<environment::Slot>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cladding: Vec<cladding::Link>,
    pub fields: Fields,
    pub origins: BTreeMap<String, String>,
    pub issues: Vec<String>,
    pub example: bool,
    pub manual: bool,
}
impl Plan {
    fn add(&mut self, sheet: &str, cell: &str, v: impl Into<Input>, source: &str) {
        let label = format!("{sheet}!{cell}");
        self.fields.insert(label.clone(), v.into());
        self.origins.insert(label, source.to_owned());
    }
    fn issue(&mut self, v: impl Into<String>) {
        let s = v.into();
        if !self.issues.contains(&s) {
            self.issues.push(s);
        }
    }
}
pub fn plan(t: &Template, p: &Project, c: &Case, settings: &Settings) -> Result<Plan> {
    let base = base_plan(t, p, c, settings, &BTreeMap::new())?;
    if settings.audit.joints.requests_resolution() && !base.joints.is_empty() {
        review::joint::resolve::evaluate(t, p, c, settings, base)
    } else {
        Ok(base)
    }
}
fn base_plan(
    t: &Template,
    p: &Project,
    c: &Case,
    settings: &Settings,
    choices: &review::joint::resolve::Decisions,
) -> Result<Plan> {
    settings.audit.validate()?;
    settings.application.validate()?;
    adjacent::validate(c, settings)?;
    cladding::validate(c, settings)?;
    settings.dormers.check()?;
    settings.solar.validate()?;
    ensure!(
        !settings.envelope_manual || !settings.solar.projected && settings.solar.arrays.is_empty(),
        "Solar · Modellhülle / Involucro del modello"
    );
    ensure!(
        !settings.envelope_manual || settings.dormers.empty(),
        "A.9 · Modellhülle / Involucro del modello"
    );
    ensure!(
        !settings.envelope_manual || settings.shafts.is_empty(),
        "A.5 · Modellhülle / Involucro del modello"
    );
    ensure!(
        !p.component && !c.model.stale,
        "Gebäudemodell / Modello edificio"
    );
    ensure!(
        !settings.example || p.sample,
        "Keine Beispieldaten für reale Projekte / Dati di esempio esclusi"
    );
    ensure!(
        !settings.envelope_manual || settings.voids.is_empty(),
        "Lufträume erfordern die Modellhülle / Per le doppie altezze usare l’involucro del modello"
    );
    let mut out = Plan {
        positions: vec![],
        quantities: Default::default(),
        wood_levels: vec![],
        voids: Default::default(),
        transfers: vec![],
        adjacent: vec![],
        shafts: vec![],
        dormers: vec![],
        solar: None,
        parcel: None,
        stock: vec![],
        partitions: vec![],
        ground: vec![],
        joints: vec![],
        opaque: vec![],
        products: vec![],
        cladding: vec![],
        fields: Fields::new(),
        origins: BTreeMap::new(),
        issues: vec![],
        example: settings.example,
        manual: settings.envelope_manual,
    };
    out.add(
        GENERAL,
        "E13",
        building::default_title(p, c, settings.example),
        "project",
    );
    if settings.example {
        building::example(&mut out, p);
        out.issue("example");
    }
    if let Some(report) = super::phase::prepare(p, c, settings)? {
        if !report.review.is_empty() {
            out.issue("phase-review");
        }
    }
    if settings.envelope_manual {
        out.issue("manual-envelope");
    } else {
        building::derive(t, p, c, settings, &mut out, choices)?;
    }
    review::sun::finish(&mut out, settings)?;
    review::opaque::check(&mut out, settings)?;
    environment::derive(&mut out, settings)?;
    review::products::feed(t, &mut out, settings)?;
    ensure!(settings.fields.len() <= 50000, "Eingaben / Dati");
    for (label, v) in &settings.fields {
        let k = t.input(label)?;
        v.check()?;
        let sheet = &t.book.sheets()[k.sheet as usize];
        if matches!(
            out.origins.get(label).map(String::as_str),
            Some(
                "model"
                    | "material"
                    | "cladding"
                    | "environment"
                    | "nature"
                    | "type"
                    | "sun"
                    | "opaque"
                    | "a11"
                    | "soil"
            )
        ) {
            ensure!(
                out.fields[label].value().same(&v.value(), 1e-8, 1e-10),
                "Modellkonflikt / Conflitto modello · {label}"
            );
            continue;
        }
        out.add(sheet, &k.address(), v.clone(), "user");
    }
    cladding::manual(&mut out, settings);
    district::feed(&mut out, settings)?;
    solar::feed(&mut out, &settings.solar)?;
    parcel::feed(t, &mut out, settings)?;
    review::pressure::feed(&mut out, settings)?;
    review::generator::feed(t, &mut out, settings)?;
    let kind = out
        .fields
        .get(&format!("{OBJECT}!J8"))
        .and_then(Input::number)
        .unwrap_or_default() as usize;
    if settings
        .adjacent
        .values()
        .any(|q| !q.renovation_allowed(kind))
    {
        out.issue("adjacent-renovation");
    }
    let occupied = adjacent::occupied(c, settings);
    let adjusted = out.voids.adjust(&occupied);
    review::mechanical::apply(t, &mut out, settings, &adjusted)?;
    review::mobility::feed(t, &mut out, settings)?;
    ground::check(t, &mut out)?;
    economics::quantities::feed(t, &mut out, settings)?;
    if let Some(title) = settings.fields.get(&format!("{GENERAL}!E13")) {
        ensure!(
            matches!(title, Input::Text(s) if launch_name(s)),
            "Projektname für den Launcher / Nome progetto nel launcher · E13"
        );
    }
    if !out
        .fields
        .get(&format!("{GENERAL}!E13"))
        .is_some_and(|v| matches!(v, Input::Text(s) if launch_name(s)))
    {
        out.issue("project-name");
    }
    let get = |sh: &str, addr: &str| {
        out.fields
            .get(&format!("{sh}!{addr}"))
            .and_then(Input::number)
    };
    let mut issues = vec![];
    for (addr, limit) in [
        ("F9", 1e8),
        ("F10", 1e8),
        ("F11", 1e9),
        ("F12", 1e9),
        ("I6", 16.),
        ("I7", 4.),
        ("I15", 4.),
        ("I17", 1e5),
    ] {
        numeric(&out.fields, OBJECT, addr)?;
        if let Some(n) = get(OBJECT, addr) {
            ensure!(
                n > 0. && n <= limit && (!addr.starts_with('I') || n.fract() == 0.),
                "Objekt / Oggetto · {addr}"
            );
        } else {
            issues.push(format!("missing-{addr}"));
        }
    }
    if get(OBJECT, "I15") == Some(4.) {
        station::check(t, &out.fields)?;
    }
    if get(OBJECT, "I15") == Some(1.) {
        if let Some(n) = get(OBJECT, "I16") {
            ensure!(
                (1.0..=110.).contains(&n) && n.fract() == 0.,
                "Provinz / Provincia"
            );
        } else {
            issues.push("missing-I16".into());
        }
    }
    if let Some(k) = get(OBJECT, "J8") {
        ensure!(
            k.fract() == 0. && (1.0..=8.).contains(&k),
            "Eingriffsart / Tipo di intervento"
        );
    }
    numeric(&out.fields, OBJECT, "J8")?;
    numeric(&out.fields, OBJECT, "G18")?;
    if let Some(h) = get(OBJECT, "G18") {
        ensure!(
            (-9500. ..=9500.).contains(&h),
            "Höhendifferenz / Differenza di quota · G18"
        );
    } else {
        issues.push("missing-G18".into());
    }
    for (g, n) in [("F9", "F10"), ("F11", "F12")] {
        if let (Some(a), Some(b)) = (get(OBJECT, g), get(OBJECT, n)) {
            ensure!(a + 1e-6 >= b, "Brutto < Netto · {g} / {n}");
        }
    }
    for (sh, addr, lo, hi) in [
        (OBJECT, "F13", 0., 1e8),
        (OBJECT, "F28", 0., 200.),
        (HEAT, "J118", 0., 1.),
        (HEAT, "J119", 0., 1.),
        (DHW, "J41", 0., 1.),
        (AIR, "G14", 0., 100.),
        (AIR, "G15", 0., 100.),
        (AIR, "G19", 0., 24.),
        (SOLAR, "G41", 0., 100.),
        (SOLAR, "G43", -180., 180.),
        (SOLAR, "G44", 0., 90.),
        (SOLAR, "G40", 0., 1e8),
        (SOLAR, "J40", 0., 1e8),
        (SOLAR, "G42", 0., 1e8),
        ("Daten-Dati", "D20", 1., 100.),
        ("Daten-Dati", "D21", -0.99999, 10.),
        ("Daten-Dati", "D22", -0.99999, 10.),
        ("Wkw-idrico", "I41", 0., 366.),
        ("Wkw-idrico", "I42", 0., 1.),
        ("Wkw-idrico", "I45", 0., 1e6),
        ("Wkw-idrico", "I46", 0., 1e6),
        ("Wkw-idrico", "I47", 0., 1e6),
    ] {
        numeric(&out.fields, sh, addr)?;
        if let Some(v) = get(sh, addr) {
            ensure!((lo..=hi).contains(&v), "{sh}!{addr}");
        }
    }
    ensure!(
        get(HEAT, "J119").unwrap_or(0.) + get(DHW, "J41").unwrap_or(0.) <= 1.00000001,
        "Warmwasser / ACS > 100 %"
    );
    out.issues.extend(issues);
    usage::check(&mut out)?;
    environment::check(&mut out, settings);
    out.stock = stock::verify(c, settings, &out, kind)?;
    let mut calc = t.evaluate(&out.fields)?;
    for (label, v) in &out.fields {
        let k = t.input(label)?;
        if t.book.control(k).is_none() || matches!(v, Input::Blank) {
            continue;
        }
        match calc.allowed(k, &v.value()) {
            Ok(true) => (),
            Ok(false) => bail!("Auswahl prüfen / Verificare selezione · {label}"),
            Err(e) if e.engine() => bail!("Auswahlliste / Elenco · {label} · {e}"),
            Err(_) => out.issues.push(format!("list-{label}")),
        }
    }
    Ok(out)
}
pub fn launch_name(s: &str) -> bool {
    !s.is_empty()
        && s.trim() == s
        && !s.ends_with('.')
        && !s.contains([
            '<', '>', ':', '"', '/', '\\', '|', '?', '*', '\'', '!', '[', ']',
        ])
        && !s.chars().any(char::is_control)
        && !s.starts_with(['=', '+', '@', '-'])
        && s.chars().count() <= 180
}
fn numeric(fields: &Fields, sheet: &str, addr: &str) -> Result<()> {
    let key = format!("{sheet}!{addr}");
    ensure!(
        matches!(
            fields.get(&key),
            None | Some(Input::Blank | Input::Number(_))
        ),
        "Zahl erwartet / Numero richiesto · {key}"
    );
    Ok(())
}
pub fn stamp(p: &Project, c: &Case, settings: &Settings) -> String {
    stamp_profiles(p, c, settings, &c.usage, &c.per_zone)
}

fn stamp_profiles(
    p: &Project,
    c: &Case,
    settings: &Settings,
    usage: &crate::model::Usage,
    per_zone: &BTreeMap<String, crate::model::Usage>,
) -> String {
    let base = store::fingerprint(&(
        VERSION,
        &p.uid,
        &p.name,
        &p.site,
        p.sample,
        &c.name,
        &c.parts,
        &c.model,
        &c.fabric,
        &c.bridges,
        usage,
        per_zone,
        settings,
    ));
    // Never present an earlier report based on the former implicit offset
    // of +262 m as a current calculation on the reference altitude.
    let base = if settings.example
        && matches!(p.site.city.as_str(), "Bolzano" | "Bozen")
        && !settings.fields.contains_key(&format!("{OBJECT}!G18"))
    {
        store::fingerprint(&(base, "F18+G18", 0.0))
    } else {
        base
    };
    let base = if let Some(source) = &settings.phase {
        store::fingerprint(&(base, source.digest(p, c, settings).ok()))
    } else {
        base
    };
    let base = if settings.audit.joints.empty() {
        base
    } else {
        store::fingerprint(&(base, &c.ham_details))
    };
    if settings
        .audit
        .light_rooms
        .values()
        .any(|room| room.simulate)
    {
        store::fingerprint(&(base, c.optical_input()))
    } else {
        base
    }
}
