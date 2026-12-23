//! Read an unchanged 1.3.7 export with the minimum extra project literals.
//! The companion contains no workbook, formula, file path or cached result.
//! The original's content hash is a binding, not a certificate of origin.
use super::*;
use imported::roundtrip::Cell;
use reference::cells;
use restore::Reconstruction;
mod args;
pub mod inventory;
pub mod matching;
mod output;
pub mod returned;
pub(crate) use output::count;
mod restore;
#[cfg(test)]
mod tests;
#[cfg(any(test, windows))]
pub(crate) mod texts;
pub use args::batch;

const SCHEMA: &str = "kionov.klimahaus.companion/1";
pub const FILENAME: &str = "Begleitdatei.json";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Supplement {
    pub xlsm: String,
    pub value: Input,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    weather: Option<climate::Profile>,
    schema: String,
    version: String,
    layout: Layout,
    project: String,
    template_sha256: String,
    original_sha256: String,
    export_sha256: String,
    inputs_sha256: String,
    formulas: usize,
    supplements: Vec<Supplement>,
    checksum: String,
}

impl File {
    fn seal(&self) -> String {
        let base = store::fingerprint(&(
            &self.schema,
            &self.version,
            self.layout,
            &self.project,
            &self.template_sha256,
            &self.original_sha256,
            &self.export_sha256,
            &self.inputs_sha256,
            self.formulas,
            &self.supplements,
        ));
        if let Some(w) = &self.weather {
            store::fingerprint(&(base, w))
        } else {
            base
        }
    }
    fn check(&self, t: &Template, export: &Export) -> Result<()> {
        ensure!(
            self.schema == SCHEMA
                && self.version == VERSION
                && self.layout == export.layout
                && self.project == export.project
                && self.template_sha256 == t.sha256
                && self.export_sha256 == export.sha256
                && self.formulas > 0
                && self.checksum == self.seal()
                && self.original_sha256.len() == 64
                && self.original_sha256.bytes().all(|b| b.is_ascii_hexdigit())
                && self.original_sha256 != t.sha256
                && self.original_sha256 != export.sha256,
            "Begleitdatei, Vorlage und XLSX prüfen / Verificare file integrativo, modello e XLSX"
        );
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Export,
    Type,
    Companion,
}
impl Provider {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Export => "XLSX",
            Self::Type => l.t("Typ aus XLSX", "Tipo da XLSX"),
            Self::Companion => l.t("Begleitdatei", "File integrativo"),
        }
    }
}

#[derive(Serialize)]
pub struct Position {
    pub xlsm: String,
    pub xlsx: Option<String>,
    pub origin: Provider,
    pub value: Input,
    pub different_from_template: bool,
}

#[derive(Serialize)]
pub struct Reading {
    pub id: String,
    pub xlsm: String,
    pub de: String,
    pub it: String,
    pub unit: &'static str,
    pub calculated: Cell,
}

#[derive(Serialize)]
pub struct Report {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather: Option<climate::Profile>,
    pub schema: &'static str,
    pub version: &'static str,
    pub layout: Layout,
    pub project: String,
    pub template_sha256: String,
    pub original_sha256: String,
    pub export_sha256: String,
    pub companion_sha256: String,
    pub inputs_sha256: String,
    pub original_checked: bool,
    pub approved: bool,
    pub allowed: usize,
    pub supplied: usize,
    pub decoded: usize,
    pub added: usize,
    pub different_from_template: usize,
    pub formulas: usize,
    pub errors: BTreeMap<String, String>,
    pub inventory: inventory::Inventory,
    pub positions: Vec<Position>,
    pub readings: Vec<Reading>,
}

#[derive(Clone)]
pub enum Source {
    Prepare(PathBuf),
    Recalculate(PathBuf),
}

pub(super) fn raw_positions(t: &Template, export: &Export) -> Result<Vec<Position>> {
    Ok(Reconstruction::read(t, export, &[])?.source)
}

pub(super) fn export_errors(export: &Export) -> Result<BTreeMap<String, String>> {
    let mut errors = BTreeMap::new();
    for k in export.book.cells() {
        if let Value::Error(e) = export.book.stored(k) {
            let address = export.book.label(k);
            let accepted = match export.layout {
                Layout::Launcher => ("Costi-Benefici!B546", "#N/A"),
                Layout::Excel => ("Daten!B402", "#VALUE!"),
            };
            ensure!(
                address == accepted.0 && e.to_string() == accepted.1,
                "Fehler in XLSX / Errore in XLSX · {address} · {e}"
            );
            errors.insert(address, e.to_string());
        }
    }
    Ok(errors)
}

fn project(
    t: &Template,
    export: &Export,
    file: &Path,
) -> Result<(String, Reconstruction, cells::SavedResults)> {
    ensure!(
        file.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("xlsm")),
        "XLSM"
    );
    let bytes = store::read(file, 64)?;
    let hash = store::hash(&bytes);
    ensure!(
        hash != t.sha256,
        "Projektmappe wählen / Selezionare il progetto"
    );
    let book = Book::read(std::io::Cursor::new(bytes))?;
    let header = |addr: &str| -> Result<Value> {
        let k = book.key(GENERAL, addr)?;
        ensure!(!book.is_formula(k), "XLSM · {addr}");
        Ok(book.stored(k))
    };
    ensure!(
        header("K4")? == Value::from(VERSION)
            && header("E13")? == Value::from(export.project.as_str()),
        "Version oder Projekt / Versione o progetto · K4, E13"
    );
    ensure!(
        structure::Audit::compare(t, &book).matches(),
        "XLSM · Struktur prüfen / Verificare struttura"
    );
    let inputs = Reconstruction::prepare(t, export, &book)?;
    let saved = cells::SavedResults::capture(&book)?;
    Ok((hash, inputs, saved))
}

fn load_pair(
    t: &Template,
    export: &Export,
    path: &Path,
) -> Result<(Vec<u8>, File, Reconstruction)> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("json")),
        "{FILENAME}"
    );
    let raw = store::read(path, 16)?;
    let file: File = serde_json::from_slice(&raw).context(FILENAME)?;
    file.check(t, export)?;
    let mut inputs = Reconstruction::read(t, export, &file.supplements)?;
    inputs.weather = file.weather.clone();
    ensure!(
        file.inputs_sha256 == store::fingerprint(&inputs.fields),
        "Eingaben geändert / Dati modificati · SHA-256"
    );

    Ok((raw, file, inputs))
}

fn readings(t: &Template, calc: &mut Calculation<'_>) -> Result<Vec<Reading>> {
    let mut results = vec![];
    let mut read = |id: String,
                    sheet: &str,
                    cell: &str,
                    de: String,
                    it: String,
                    unit: &'static str|
     -> Result<()> {
        let k = t.book.key(sheet, cell)?;
        ensure!(t.book.is_formula(k), "Vorlage / Modello · {sheet}!{cell}");
        let calculated = Cell::new(calc.value(k));
        results.push(Reading {
            id,
            xlsm: t.book.label(k),
            de,
            it,
            unit,
            calculated,
        });
        Ok(())
    };
    for m in metrics() {
        read(
            m.id.to_string(),
            m.sheet,
            m.cell,
            m.de.to_string(),
            m.it.to_string(),
            m.unit,
        )?;
    }
    for n in 1..=12 {
        for s in report::SERIES {
            read(
                format!("{}-{n}", s.id),
                MONTHLY,
                &s.address(n),
                format!("{} · {n:02}", s.de),
                format!("{} · {n:02}", s.it),
                "kWh",
            )?;
        }
    }
    ensure!(
        results.len() == 154 && calc.first_failure().is_none(),
        "Kennwerte / Risultati"
    );
    Ok(results)
}

fn evaluate(
    t: &Template,
    inputs: &Reconstruction,
    original: Option<cells::SavedResults>,
) -> Result<(Vec<Reading>, usize)> {
    let mut calc = inputs.evaluate(t)?;
    let results = readings(t, &mut calc)?;
    let count = if let Some(saved) = original {
        let (audit, _) = saved.compare(&t.book, calc, false)?;
        ensure!(
            audit.matches(),
            "Ergänzte Eingaben weichen von der Originalrechnung ab / I risultati non coincidono con l’originale · {}",
            audit.total.differences()
        );
        audit.total.evaluated
    } else {
        let evaluated = report::evaluate_sections(&t.book, &mut calc);
        ensure!(
            calc.first_failure().is_none()
                && evaluated.len() == sections().len() + 30
                && evaluated.iter().all(|s| s.engine_errors == 0),
            "Berechnung unvollständig / Calcolo incompleto"
        );
        calc.calculated()
    };
    Ok((results, count))
}

pub fn run(t: &Template, xlsx: &Path, source: &Source, out: &Path, l: Lang) -> Result<Report> {
    ensure!(
        !out.try_exists()? && std::fs::symlink_metadata(out).is_err(),
        "Neuer Ordner / Nuova cartella"
    );
    let export = open_xlsx(xlsx)?;
    let errors = export_errors(&export)?;
    let original_checked = matches!(source, Source::Prepare(_));
    let (path, raw, file, inputs, readings) = match source {
        Source::Prepare(path) => {
            let (original_sha256, inputs, saved) = project(t, &export, path)?;
            let inputs_sha256 = store::fingerprint(&inputs.fields);
            let supplements = inputs.supplements();
            let (readings, formulas) = evaluate(t, &inputs, Some(saved))?;
            let mut file = File {
                weather: inputs.weather.clone(),
                schema: SCHEMA.to_owned(),
                version: VERSION.to_owned(),
                layout: export.layout,
                project: export.project.clone(),
                template_sha256: t.sha256.clone(),
                original_sha256,
                export_sha256: export.sha256.clone(),
                inputs_sha256,
                formulas,
                supplements,
                checksum: String::new(),
            };
            file.checksum = file.seal();
            let raw = serde_json::to_vec_pretty(&file)?;
            ensure!(
                raw.len() <= 16 * 1024 * 1024,
                "Begleitdatei / File integrativo · 16 MiB"
            );
            // Re-read exactly what is being handed over. No second access to
            // the original project may be needed to rebuild the input set.
            let decoded: File = serde_json::from_slice(&raw)?;
            decoded.check(t, &export)?;
            let replay = Reconstruction::read(t, &export, &decoded.supplements)?;
            ensure!(
                file.inputs_sha256 == store::fingerprint(&replay.fields)
                    && decoded.weather == inputs.weather
                    && inputs.fields == replay.fields,
                "Begleitdatei unvollständig / File integrativo incompleto"
            );
            (path, raw, file, inputs, readings)
        }
        Source::Recalculate(path) => {
            let (raw, file, inputs) = load_pair(t, &export, path)?;
            let (readings, formulas) = evaluate(t, &inputs, None)?;
            ensure!(
                formulas == file.formulas,
                "Abweichende Zahl der Formelwerte / Numero diverso di formule"
            );
            (path, raw, file, inputs, readings)
        }
    };
    let companion_sha256 = store::hash(&raw);
    let pin = if original_checked {
        &file.original_sha256
    } else {
        &companion_sha256
    };
    ensure!(
        store::file_hash(path)? == *pin
            && store::file_hash(xlsx)? == export.sha256
            && store::file_hash(&t.path)? == t.sha256,
        "Quelle geändert / Origine modificata"
    );
    let inventory = inventory::Inventory::read(&export.book, &inputs.source)?;
    ensure!(inventory.assigned == inputs.supplied, "XLSX");
    let report = Report {
        weather: inputs.weather.clone(),
        schema: "kionov.klimahaus.paired-export/1",
        version: VERSION,
        layout: export.layout,
        project: export.project,
        template_sha256: t.sha256.clone(),
        original_sha256: file.original_sha256,
        export_sha256: export.sha256,
        companion_sha256,
        inputs_sha256: file.inputs_sha256,
        original_checked,
        approved: false,
        allowed: inputs.allowed,
        supplied: inputs.supplied,
        decoded: inputs.decoded,
        added: inputs
            .source
            .iter()
            .filter(|x| x.origin == Provider::Companion)
            .count(),
        different_from_template: inputs.fields.len(),
        formulas: file.formulas,
        errors,
        inventory,
        positions: inputs.source,
        readings,
    };
    report.write(out, l, original_checked.then_some(raw.as_slice()))?;
    Ok(report)
}
