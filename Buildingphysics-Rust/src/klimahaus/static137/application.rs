//! Administrative data and working copies for South Tyrol. Explicitly
//! excluded from the technical proof scope. A change to an address must
//! not detach an otherwise identical Excel comparison.
use super::*;
use chrono::NaiveDate;
use std::fs;

mod bundle;
mod check;
pub use bundle::Archive;
mod documents;
mod export;
mod fields;
mod form;
mod procedure;
pub mod supplement;
#[cfg(test)]
mod tests;
pub use check::{Check, Report, assess, assess_with_form};
pub use documents::{Requirement, attach, digest, requirements, scope, valid_type};
pub use export::{MAX_B3_BYTES, MAX_BYTES, instructions, instructions_b3, state, write};
pub use fields::{Field, Group};
pub use form::{VERSION as FORM_VERSION, fill, original, register, registered};
pub use procedure::{Certificate, Code, Fee, Recipient, Suap};
pub const SOURCES: &[&str] = &[
    "1299", "16724", "79825", "1301", "1327", "1367", "1039", "1053", "1153", "1349", "62025",
    "32026", "1089", "1219", "1221",
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Application {
    pub code: Option<Code>,
    pub existing: Option<Certificate>,
    /// Confirmed by the technician, never inferred from the class of the result.
    pub public_building: Option<bool>,
    pub envelope_percent: Option<f64>,
    pub extended: Option<bool>,
    pub plants_changed: Option<bool>,
    pub built: Option<i32>,
    pub unrenovated: Option<bool>,
    pub area: Option<f64>,
    pub suap: Option<Suap>,
    pub contact: bool,
    pub recipient: Option<Recipient>,
    pub fields: BTreeMap<Field, String>,
    /// Opt in to including a form copy, bound to the reviewed local original.
    pub form: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub archive: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sheets: BTreeMap<supplement::Kind, supplement::Sheet>,
}
pub(crate) fn date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .ok()
        .filter(|d| d.to_string() == s && ("1800-01-01"..="2200-12-31").contains(&s))
}
impl Application {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn value(&self, field: Field) -> &str {
        self.fields
            .get(&field)
            .map(|s| s.trim())
            .unwrap_or_default()
    }
    pub fn normalize(&mut self) {
        let code = self.code;
        self.sheets.retain(|kind, sheet| {
            sheet.values.retain(|_, v| !v.trim().is_empty());
            !sheet.empty() && kind.supports(code)
        });
        if !self.code.is_some_and(Code::standard) {
            self.form = None;
        }
        if !self.can_archive() {
            self.archive = false;
        }
        self.fields
            .retain(|f, v| f.group().active(self.contact, self.recipient) && !v.trim().is_empty());
    }
    pub fn can_archive(&self) -> bool {
        self.code.is_some_and(Code::standard)
            || self.code == Some(Code::B3)
                && self
                    .sheets
                    .get(&supplement::Kind::B3)
                    .is_some_and(|s| !s.empty())
    }
    pub fn validate(&self) -> Result<()> {
        for (&k, s) in &self.sheets {
            ensure!(k.available(self), "Verfahren / Procedura · {}", k.key());
            s.validate(k)?;
        }
        ensure!(
            self.area
                .is_none_or(|a| a.is_finite() && a > 0. && a <= 1e8),
            "Nettogeschossfläche / Superficie netta"
        );
        ensure!(
            self.envelope_percent
                .is_none_or(|a| a.is_finite() && (0.0..=100.0).contains(&a)),
            "Gebäudehülle / Involucro"
        );
        ensure!(
            self.built.is_none_or(|n| (1..=2200).contains(&n)),
            "Baujahr / Anno di costruzione"
        );
        ensure!(
            !self.archive || self.can_archive(),
            "ZIP · Verfahren / Procedura"
        );
        if let Some(sha) = &self.form {
            ensure!(
                self.code.is_some_and(Code::standard) && sha == &original()?.0,
                "Formular / Modulo · {FORM_VERSION}"
            );
        }
        for (&f, v) in &self.fields {
            ensure!(
                f.group().active(self.contact, self.recipient),
                "Inaktives Feld / Campo inattivo · {f:?}"
            );
            ensure!(
                v.chars().count() <= if f == Field::Note { 2000 } else { 250 }
                    && !v
                        .chars()
                        .any(|c| c.is_control() && !(f == Field::Note && matches!(c, '\n' | '\r'))),
                "Zeichen / Caratteri · {f:?}"
            );
            if f.is_date() && !v.is_empty() {
                ensure!(date(v).is_some(), "JJJJ-MM-TT / AAAA-MM-GG · {f:?}");
            }
        }
        if let (Some(a), Some(b)) = (
            date(self.value(Field::Start)),
            date(self.value(Field::Finish)),
        ) {
            ensure!(
                a <= b,
                "Baubeginn nach Bauende / Inizio lavori dopo la fine"
            );
        }
        Ok(())
    }
    pub fn field(&self, fields: &Fields, field: Field) -> String {
        let v = self.value(field);
        if !v.is_empty() {
            return v.to_owned();
        }
        field
            .general()
            .and_then(|a| fields.get(&format!("{GENERAL}!{a}")))
            .map(Input::display)
            .filter(|s| s != "–" && s != "0")
            .unwrap_or_default()
    }
    pub fn subject(&self, fields: &Fields, l: Lang) -> String {
        let title = self.field(fields, Field::Title);
        if !title.is_empty() && self.code == Some(Code::B3) {
            return format!(
                "{} – {}",
                l.t(
                    "Ansuchen Zertifizierung Klasse G",
                    "Richiesta di certificazione classe G"
                ),
                title
            );
        }
        if title.is_empty() || self.code.is_none() {
            return String::new();
        }
        format!(
            "{} – {} – {}",
            l.t("Ansuchen Zertifizierung", "Richiesta di certificazione"),
            title,
            self.code.unwrap().id()
        )
    }
    pub fn area(&self, fields: &Fields) -> Option<f64> {
        self.area
            .or_else(|| fields.get(&format!("{OBJECT}!F10")).and_then(Input::number))
            .filter(|n| n.is_finite() && *n > 0.0 && *n <= 1e8)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Applications {
    version: String,
    project: String,
    variants: BTreeMap<String, Application>,
}
/// Add administrative information to an existing study, keeping the design,
/// its calculations and the private reference hashes intact.
pub fn apply(
    s: &mut Study,
    path: Option<&Path>,
    forms: &BTreeMap<String, Vec<PathBuf>>,
) -> Result<()> {
    let mut list = BTreeMap::new();
    if let Some(path) = path {
        let data: Applications = serde_json::from_slice(&store::read(path, 2)?)?;
        ensure!(
            data.version == VERSION && data.project == s.project.uid && !data.variants.is_empty(),
            "Ansuchen · Projekt / Domanda · Progetto"
        );
        list = data.variants;
    }
    let p = &s.project;
    let mut changed = Vec::new();
    for name in list.keys().chain(forms.keys()).collect::<BTreeSet<_>>() {
        let mut cases = p.cases.iter().enumerate().filter(|(_, c)| &c.name == name);
        let (i, c) = cases.next().context("Variante")?;
        ensure!(cases.next().is_none(), "Variante");
        let mut cfg = Settings::for_case(p, c);
        if let Some(a) = list.get(name) {
            cfg.application = a.clone();
        }
        if let Some(paths) = forms.get(name) {
            let mut hashes = BTreeSet::new();
            for f in paths {
                let hash = store::hash(&store::read(f, 2)?);
                ensure!(hashes.insert(hash.clone()), "--kh-form · {name}");
                if hash == original()?.0 {
                    ensure!(
                        cfg.application.code.is_some_and(Code::standard),
                        "Verfahren / Procedura · {name}"
                    );
                    cfg.application.form = Some(register(f)?);
                    continue;
                }
                let kind = supplement::Kind::ALL
                    .into_iter()
                    .find(|&k| {
                        k.available(&cfg.application)
                            && supplement::original(k).is_ok_and(|(h, _)| h == hash)
                    })
                    .with_context(|| format!("PDF / DOCX · SHA-256 · {name}"))?;
                cfg.application.sheets.entry(kind).or_default().form =
                    Some(supplement::register(kind, f)?);
            }
        }
        cfg.application.validate()?;
        changed.push((i, cfg));
    }
    for (i, cfg) in changed {
        s.project.cases[i].kh_static = Some(cfg)
    }
    Ok(())
}
