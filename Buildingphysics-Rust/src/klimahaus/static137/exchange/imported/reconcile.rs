//! Reconcile only known losses from the two validated export layouts. A plan is derived
//! from a live three-file comparison. No plan is accepted as application input.
use super::*;
use roundtrip::{Cell, Field, State, preview::Source, targeted::Kind};
pub mod measure;
mod verify;
pub use verify::{Files, Proof, verify_copy};
#[cfg(windows)]
mod excel;
#[cfg(windows)]
pub use excel::{create_copy, measure_files,measure_windows};
#[cfg(windows)]
pub(crate) use excel::registered_inputs;
#[cfg(any(test, windows))]
mod package;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Transfer,
    MarketRate,
    Area,
    RenewableFactor,
    EfficientDistrict,
    PublicUse,
    Types,
    Auxiliary,
    Windows,
    ElectricOff,
    ClearPower,
    Ground,
    EmptyText,
}
impl Action {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Transfer => Source::Transfer.label(l),
            Self::MarketRate => Source::MarketRate.label(l),
            Self::Area => Source::Area.label(l),
            Self::RenewableFactor => Source::RenewableFactor.label(l),
            Self::EfficientDistrict => Source::EfficientDistrict.label(l),
            Self::PublicUse => Source::PublicUse.label(l),
            Self::Types => l.t(
                "Bezeichnung laut Typcode",
                "Descrizione dal codice tipologia",
            ),
            Self::Auxiliary => l.t("E85 wie im Original leeren", "Svuotare E85 come in origine"),
            Self::Windows => l.t(
                "Fenstermarkierung aus der XLSX",
                "Indicazione finestre dal file XLSX",
            ),
            Self::ElectricOff => l.t(
                "Direktstromheizung aus der XLSX",
                "Riscaldamento elettrico dal file XLSX",
            ),
            Self::ClearPower => l.t(
                "Leistung J198 wie im Original leeren",
                "Svuotare la potenza J198 come in origine",
            ),
            Self::EmptyText => l.t(
                "Leeren Text wie im Original wiederherstellen",
                "Ripristinare il testo vuoto come nell’originale",
            ),
            Self::Ground => l.t(
                "Erdreich wie im Original leeren",
                "Svuotare i campi terreno come in origine",
            ),
        }
    }
    pub fn clears(self) -> bool {
        matches!(self, Self::Auxiliary | Self::Ground | Self::ClearPower)
    }
    pub fn from_export(self) -> bool {
        matches!(self, Self::Transfer | Self::Windows | Self::ElectricOff)
    }
}
impl TryFrom<Source> for Action {
    type Error = anyhow::Error;
    fn try_from(value: Source) -> Result<Self> {
        Ok(match value {
            Source::Transfer => Self::Transfer,
            Source::MarketRate => Self::MarketRate,
            Source::Area => Self::Area,
            Source::RenewableFactor => Self::RenewableFactor,
            Source::EfficientDistrict => Self::EfficientDistrict,
            Source::PublicUse => Self::PublicUse,
            Source::XlsxArea | Source::XlsxPublicUse => {
                bail!("Nur lokale Probe / Solo prova locale")
            }
        })
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub action: Action,
    pub xlsm: String,
    pub xlsx: Option<String>,
    pub value: Input,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bits: Option<String>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Plan {
    pub schema: &'static str,
    pub version: String,
    pub layout: Layout,
    pub export_version: String,
    pub project: String,
    pub template_sha256: String,
    pub original_sha256: String,
    pub export_sha256: String,
    pub import_sha256: String,
    pub entries: Vec<Entry>,
    pub results: Vec<String>,
    pub changed_results: usize,
    pub changed_formulas: usize,
    pub errors: usize,
    pub empty: usize,
    pub approved: bool,
    pub written: bool,
}
impl Plan {
    pub fn cleared(&self) -> usize {
        self.entries.iter().filter(|x| x.action.clears()).count()
    }
    pub fn exported(&self) -> usize {
        self.entries
            .iter()
            .filter(|x| x.action.from_export())
            .count()
    }
    pub fn summary(&self, l: Lang) -> String {
        let changes = self.entries.len();
        let cleared = self.cleared();
        let filled = changes - cleared;
        let xlsx = self.exported();
        let texts = self
            .entries
            .iter()
            .filter(|e| e.action == Action::EmptyText)
            .count();
        if texts > 0
            && self
                .entries
                .iter()
                .all(|e| matches!(e.action, Action::Types | Action::EmptyText))
        {
            let labels = changes - texts;
            return match l {
                Lang::De => format!(
                    "{labels} Bauteilbezeichnungen aus dem Typcode und {texts} leere Texte aus dem Original wiederherstellen."
                ),
                Lang::It => format!(
                    "Ripristinare {labels} descrizioni di struttura dai codici e {texts} testi vuoti dall’originale."
                ),
            };
        }
        let other = filled - xlsx;
        l.t(&format!("{filled} Leerfelder ergänzen, davon {xlsx} aus der XLSX und {other} aus dem Original. {cleared} Einträge wie im Original leeren."),
            &format!("Compilare {filled} campi vuoti, di cui {xlsx} dal file XLSX e {other} dall’originale. Svuotare {cleared} campi come in origine.")).into()
    }
    pub fn export(&self, dir: &Path, l: Lang) -> Result<()> {
        std::fs::create_dir(dir).with_context(|| dir.display().to_string())?;
        self.write(dir, l)
    }
    pub(super) fn write(&self, dir: &Path, l: Lang) -> Result<()> {
        let mut csv = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(vec![0xef, 0xbb, 0xbf]);
        csv.write_record([
            "XLSM",
            "XLSX",
            l.t("Änderung", "Modifica"),
            l.t("Import", "Importazione"),
            l.t("Prüfkopie", "Copia di verifica"),
        ])?;
        for entry in &self.entries {
            let from = match entry.action {
                Action::Auxiliary => "3",
                Action::Ground => "#N/A",
                Action::ClearPower => l.t("falsch", "falso"),
                _ => l.t("leer", "vuoto"),
            };
            let to = match &entry.value {
                Input::Blank => l.t("leer", "vuoto").to_owned(),
                Input::Flag(true) => l.t("wahr", "vero").to_owned(),
                Input::Flag(false) => l.t("falsch", "falso").to_owned(),
                Input::Text(_) if entry.action == Action::EmptyText => {
                    l.t("leerer Text", "testo vuoto").to_owned()
                }
                Input::Text(text) => crate::klimahaus::csv_text(text),
                Input::Number(n) => n.to_string().replace('.', ","),
            };
            csv.write_record([
                entry.xlsm.as_str(),
                entry.xlsx.as_deref().unwrap_or_default(),
                entry.action.label(l),
                from,
                &to,
            ])?;
        }
        store::write(&dir.join("Ergaenzungsplan.csv"), &csv.into_inner()?)?;
        store::write(
            &dir.join("Ergaenzungsplan.json"),
            &serde_json::to_vec_pretty(self)?,
        )?;
        Ok(())
    }
}

fn blank(v: &Cell) -> bool {
    v.error.is_none() && matches!(v.value, Some(Input::Blank))
}
fn off(v: &Cell) -> bool {
    v.error.is_none() && matches!(v.value, Some(Input::Flag(false)))
}
fn window(f: &Field) -> bool {
    let Some(address) = f.xlsm.strip_prefix("Fenster-finestre!") else {
        return false;
    };
    let sent = match address {
        "AB19" => "Fenster-finestre!L12",
        "AC19" => "Fenster-finestre!M12",
        "AB34" => "Fenster-finestre!N24",
        "AC34" => "Fenster-finestre!O24",
        _ => return false,
    };
    f.state == State::Different
        && f.xlsx.as_deref() == Some(sent)
        && f.export_status == Some(Status::Equal)
        && off(&f.original)
        && f.sent.as_ref().is_some_and(off)
        && blank(&f.received)
}
// Excel's 17-sheet export uses C98 for the switch and C99 for the
// power input. The Launcher assigns C98 differently. Only restore this
// exact pair when both source cells and both export cells agree in type.
const ELECTRIC_OFF: &str = "Heizanlagen - Riscaldamento!L197";
const POWER: &str = "Heizanlagen - Riscaldamento!J198";
fn electric_pair(switch: &Field, power: &Field) -> bool {
    switch.xlsm == ELECTRIC_OFF
        && power.xlsm == POWER
        && switch.xlsx.as_deref() == Some("Heizanlagen - Riscaldamento!C98")
        && power.xlsx.as_deref() == Some("Heizanlagen - Riscaldamento!C99")
        && switch.state == State::Different
        && power.state == State::Different
        && switch.export_status == Some(Status::Equal)
        && power.export_status.is_none()
        && off(&switch.original)
        && switch.sent.as_ref().is_some_and(off)
        && blank(&switch.received)
        && blank(&power.original)
        && power.sent.as_ref().is_some_and(blank)
        && off(&power.received)
}
fn ground(f: &Field) -> bool {
    let Some(addr) = f.xlsm.strip_prefix("calc boden-terr(det)!") else {
        return false;
    };
    matches!(
        addr.as_bytes(),
        [b'G'..=b'M', b'1', b'9'] | [b'G'..=b'M', b'2', b'0']
    ) && f.state == State::Different
        && f.xlsx.is_none()
        && f.sent.is_none()
        && f.export_status.is_none()
        && blank(&f.original)
        && f.received.value.is_none()
        && f.received.error.as_deref() == Some("#N/A")
}
// IMPORTA changes two literal empty strings to blank cells. A direct
// reference then returns numeric zero. Never generalise this to spaces,
// zero, missing data in other fields, or any populated target.
fn empty_text(f: &Field) -> bool {
    let source = match f.xlsm.as_str() {
        "Allg. Daten - dati generali!C12" => "Daten!C406",
        "Allg. Daten - dati generali!F12" => "Daten!C407",
        _ => return false,
    };
    f.state == State::Different
        && f.xlsx.as_deref() == Some(source)
        && f.export_status == Some(Status::Default)
        && f.original.error.is_none()
        && matches!(&f.original.value,Some(Input::Text(s)) if s.is_empty())
        && f.sent.as_ref().is_some_and(blank)
        && blank(&f.received)
}

fn allowed_value(v: &Input) -> bool {
    v.check().is_ok()
        && !matches!(v, Input::Text(s) if s.trim().is_empty() || s.chars().any(char::is_control) || s.trim_start().starts_with('\''))
}
fn entry(f: &Field, action: Action, value: &Input) -> Result<Entry> {
    ensure!(
        f.state == State::Different
            && f.original.error.is_none()
            && (if action == Action::EmptyText {
                empty_text(f) && matches!(value,Input::Text(s) if s.is_empty())
            } else {
                allowed_value(value)
            })
            && f.original.value.as_ref().is_some_and(|v| v.value().same(
                &value.value(),
                1e-8,
                1e-10
            ))
            && (if action.clears() {
                matches!(value, Input::Blank)
            } else {
                blank(&f.received) && !matches!(value, Input::Blank)
            }),
        "Eingabe prüfen / Verificare dato · {}",
        f.xlsm
    );
    Ok(Entry {
        action,
        xlsm: f.xlsm.clone(),
        xlsx: f.xlsx.clone(),
        value: value.clone(),
        bits: value.number().map(|n| format!("{:016X}", n.to_bits())),
    })
}

// Only the observed error of the detected export format can remain
// outside the plan. Neither slot is ever copied to an input value.
fn export_ok(layout: Layout, errors: &BTreeMap<String, String>) -> bool {
    let (address, error) = match layout {
        Layout::Launcher => ("Costi-Benefici!B546", "#N/A"),
        Layout::Excel => ("Daten!B402", "#VALUE!"),
    };
    errors.iter().all(|(k, e)| k == address && e == error)
}
fn format_ok(layout: Layout, version: &str) -> bool {
    match layout {
        Layout::Launcher => version == VERSION,
        Layout::Excel => version == format!("versione: {VERSION}"),
    }
}
fn audited(r: &Report) -> Result<&roundtrip::Audit> {
    let a = r
        .roundtrip
        .as_ref()
        .context("Original fehlt / Manca l’originale")?;
    ensure!(
        format_ok(r.layout, &r.version)
            && r.structure.matches()
            && r.original_structure
                .as_ref()
                .is_some_and(structure::Audit::matches),
        "ProCasaClima 1.3.7 · Struktur prüfen / Verificare struttura"
    );
    ensure!(
        !a.weather_changed(),
        "Stundenklima in ProCasaClima prüfen / Verificare il clima orario in ProCasaClima"
    );
    ensure!(
        export_ok(r.layout, &r.errors),
        "XLSX enthält Fehler / Il file XLSX contiene errori"
    );
    ensure!(
        a.cache_differences == 0
            && a.cache_missing == 0
            && a.cells.original.matches()
            && a.cells.import_cache.matches()
            && a.cells.original.total.evaluated == a.cells.import_cache.total.evaluated
            && a.results.len() == metrics().len() + 12 * report::SERIES.len()
            && !a.results.is_empty()
            && a.results
                .iter()
                .all(|r| r.original.cache_matches == Some(true)
                    && r.received.cache_matches == Some(true)),
        "Gespeicherte Werte prüfen / Controllare i valori salvati"
    );
    Ok(a)
}
fn add(entries: &mut BTreeMap<String, Entry>, e: Entry) -> Result<()> {
    ensure!(
        entries.insert(e.xlsm.clone(), e).is_none(),
        "Doppelte Zelle / Cella duplicata"
    );
    Ok(())
}
fn complete_block(fields: &[Field], n: usize) -> bool {
    if n == 0 {
        return true;
    }
    n == 14
        && ["calc boden-terr(det)!G6", "calc boden-terr(det)!G7"]
            .iter()
            .all(|key| {
                fields.iter().find(|f| f.xlsm == *key).is_some_and(|f| {
                    f.state == State::Equal
                        && [&f.original, &f.received].iter().all(|c| {
                            matches!(c.value, Some(Input::Number(2.))) && c.error.is_none()
                        })
                })
            })
        && fields
            .iter()
            .filter(|f| f.xlsm.starts_with("calc boden-terr(det)!") && f.state != State::Equal)
            .all(ground)
}
fn collect(layout: Layout, a: &roundtrip::Audit) -> Result<Vec<Entry>> {
    let control = a
        .replay
        .as_ref()
        .context("Keine Änderungen / Nessuna modifica")?;
    ensure!(
        a.changed > 0
            && control.blocked.is_empty()
            && control.replaced == 0
            && control.different == 0
            && control.readings.len() == a.results.len()
            && control.adjustments.len() == a.changed
            && a.cells.replay.as_ref().is_some_and(
                |c| c.matches() && c.total.evaluated == a.cells.original.total.evaluated
            ),
        "Kontrollrechnung unvollständig / Verifica di calcolo incompleta"
    );
    let changes = control
        .adjustments
        .iter()
        .map(|x| {
            x.field(&a.fields)
                .map(|f| (f.xlsm.as_str(), f))
                .context("Projektfeld / Dato")
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let field = |key: &str| {
        changes
            .get(key)
            .copied()
            .with_context(|| format!("Eingabe / Dato · {key}"))
    };
    let mut entries = BTreeMap::new();
    if layout == Layout::Excel {
        ensure!(a.preview.is_none() && a.targeted.is_none(), "XLSX · 17");
        if changes.contains_key(ELECTRIC_OFF) || changes.contains_key(POWER) {
            let switch = field(ELECTRIC_OFF)?;
            let power = field(POWER)?;
            ensure!(
                electric_pair(switch, power),
                "Direktstromheizung prüfen / Verificare il riscaldamento elettrico"
            );
            add(
                &mut entries,
                entry(switch, Action::ElectricOff, &Input::Flag(false))?,
            )?;
            add(
                &mut entries,
                entry(power, Action::ClearPower, &Input::Blank)?,
            )?;
        }
    }
    if let Some(p) = &a.preview {
        ensure!(
            p.blocked.is_empty()
                && p.changes.len() == p.stages.iter().map(|x| x.added).sum::<usize>(),
            "Mehrdeutige Eingaben / Dati ambigui"
        );
        for x in &p.changes {
            let f = field(&x.xlsm)?;
            ensure!(
                p.stages.iter().any(|s| s.source == x.source)
                    && x.xlsx == f.xlsx
                    && (x.source != Source::Transfer
                        || (f.export_status == Some(Status::Equal)
                            && layout::economic(&f.xlsm)
                            && f.sent.as_ref().and_then(|v| v.value.as_ref()) == Some(&x.value))),
                "XLSX · {}",
                x.xlsm
            );
            add(&mut entries, entry(f, x.source.try_into()?, &x.value)?)?;
        }
    }
    if let Some(t) = &a.targeted {
        ensure!(
            t.from_preview == entries.len(),
            "Teilprüfung / Verifica parziale"
        );
        for step in &t.steps {
            for address in &step.addresses {
                let f = field(address)?;
                let action = match step.kind {
                    Kind::Types => Action::Types,
                    Kind::Auxiliary => Action::Auxiliary,
                };
                add(
                    &mut entries,
                    entry(f, action, f.original.value.as_ref().context("XLSM")?)?,
                )?;
            }
        }
    }
    for f in changes.values() {
        if entries.contains_key(&f.xlsm) {
            continue;
        }
        let action = if layout == Layout::Excel && roundtrip::targeted::matching_type(f, &a.fields)
        {
            Action::Types
        } else if layout == Layout::Excel && roundtrip::targeted::inserted_auxiliary(f) {
            Action::Auxiliary
        } else if layout == Layout::Excel && empty_text(f) {
            Action::EmptyText
        } else if window(f) {
            Action::Windows
        } else if ground(f) {
            Action::Ground
        } else {
            bail!("Einzeln prüfen / Verificare separatamente · {}", f.xlsm);
        };
        add(
            &mut entries,
            entry(f, action, f.original.value.as_ref().context("XLSM")?)?,
        )?;
    }
    let ground = entries
        .values()
        .filter(|e| e.action == Action::Ground)
        .count();
    // Never clear a partly populated or a differently shaped detail block.
    ensure!(
        complete_block(&a.fields, ground),
        "Erdreich einzeln prüfen / Verificare i dati del terreno"
    );
    ensure!(
        entries.len() == a.changed
            && changes.len() == a.changed
            && a.export_differences
                == usize::from(entries.values().any(|e| e.action == Action::Area)),
        "Nicht alle Übertragungen sind geklärt / Trasferimenti da verificare"
    );
    let mut list = entries.into_values().collect::<Vec<_>>();
    list.sort_by_key(|e| e.action as u8);
    Ok(list)
}

pub fn prepare(report: &Report) -> Result<Plan> {
    let a = audited(report)?;
    Ok(Plan {
        schema: "kionov.klimahaus.return-plan/1",
        version: VERSION.to_owned(),
        layout: report.layout,
        export_version: report.version.clone(),
        project: report.project.clone(),
        template_sha256: report.template_sha256.clone(),
        original_sha256: a.original_sha256.clone(),
        export_sha256: report.export_sha256.clone(),
        import_sha256: report.import_sha256.clone(),
        entries: collect(report.layout, a)?,
        results: a.results.iter().map(|r| r.xlsm.clone()).collect(),
        changed_results: a.different,
        changed_formulas: a.cells.received.total.changed,
        errors: a.errors,
        empty: a.empty,
        approved: false,
        written: false,
    })
}
