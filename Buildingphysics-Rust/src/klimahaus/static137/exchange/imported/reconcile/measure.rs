//! Compare fresh read-only Excel observations with two independently
//! recalculated projects. A replayed record cannot prove Excel provenance.
use super::*;
use std::collections::BTreeSet;
use verify::ExcelReading;

const RAW_SCHEMA: &str = "kionov.klimahaus.excel-readings/1";
const OPEN_SCHEMA: &str = "kionov.klimahaus.excel-open-readings/1";
pub(super) const WINDOW_INPUTS: usize = 29_752;

/// Flags reported by Excel at the time of a read-only observation. Even
/// when all values agree, an open workbook need not equal its disk file.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowState {
    pub calculation_version: u32,
    pub original_saved: bool,
    pub imported_saved: bool,
    pub checked_inputs: usize,
}

impl WindowState {
    pub fn unsaved(self) -> bool {
        !self.original_saved || !self.imported_saved
    }
    fn flags(self, l: Lang) -> &'static str {
        match (self.original_saved, self.imported_saved) {
            (true, true) => l.t("Beide Mappen gespeichert.", "Entrambi i file salvati."),
            (true, false) => l.t(
                "Import mit ungespeicherten Änderungen.",
                "Importazione con modifiche non salvate.",
            ),
            (false, true) => l.t(
                "Original mit ungespeicherten Änderungen.",
                "Originale con modifiche non salvate.",
            ),
            (false, false) => l.t(
                "Beide Mappen mit ungespeicherten Änderungen.",
                "Entrambi i file con modifiche non salvate.",
            ),
        }
    }
}

pub(super) const ADDRESS_FILE: &str = "Messadressen.json";

#[derive(Serialize)]
pub(super) struct Addresses {
    schema: &'static str,
    version: &'static str,
    pub(super) project: String,
    layout: Layout,
    pub(super) template_sha256: String,
    pub(super) original_sha256: String,
    export_sha256: String,
    pub(super) import_sha256: String,
    inputs: Vec<String>,
    results: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Expected {
    pub saved: Cell,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calculated: Option<Cell>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Point {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub metric: String,
    pub xlsm: String,
    pub input: bool,
    pub de: String,
    pub it: String,
    pub unit: &'static str,
    pub original: Expected,
    pub imported: Expected,
}

pub struct Request {
    pub(super) addresses: Addresses,
    points: Vec<Point>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Observation {
    pub(super) role: String,
    pub(super) sha256: String,
    inputs: Vec<ExcelReading>,
    results: Vec<ExcelReading>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    schema: String,
    addresses_sha256: String,
    excel_build: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    window: Option<WindowState>,
    original: Observation,
    imported: Observation,
}

#[derive(Clone, Debug, Serialize)]
pub struct Measured {
    #[serde(flatten)]
    pub point: Point,
    pub before: ExcelReading,
    pub after: ExcelReading,
    pub state: State,
    pub saved_mismatches: usize,
    pub calculation_mismatches: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Comparison {
    pub schema: &'static str,
    pub project: String,
    pub version: &'static str,
    pub layout: Layout,
    pub template_sha256: String,
    pub original_sha256: String,
    pub export_sha256: String,
    pub import_sha256: String,
    pub addresses_sha256: String,
    pub record_sha256: String,
    pub excel_build: String,
    pub live: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowState>,
    pub inputs: usize,
    pub different_inputs: usize,
    pub results: usize,
    pub equal: usize,
    pub different: usize,
    pub errors: usize,
    pub empty: usize,
    pub saved_mismatches: usize,
    pub calculation_mismatches: usize,
    pub rows: Vec<Measured>,
}

fn output(reading: &roundtrip::Reading) -> Expected {
    Expected {
        saved: reading.stored.clone(),
        calculated: Some(reading.calculated.clone()),
    }
}

fn field_label(f: &Field, l: Lang) -> String {
    let name = roundtrip::replay::Section::classify(f).label(l);
    match f.first_difference() {
        Some(phase) => format!("{name} · {}", phase.label(l)),
        None => name.to_owned(),
    }
}

pub fn prepare(r: &Report) -> Result<Request> {
    let a = r
        .roundtrip
        .as_ref()
        .context("Original fehlt / Manca l’originale")?;
    ensure!(
        format_ok(r.layout, &r.version)
            && r.structure.matches()
            && r.original_structure
                .as_ref()
                .is_some_and(structure::Audit::matches)
            && a.original_sha256 != r.import_sha256
            && a.results.len() == 154
            && a.results.len() == metrics().len() + 12 * report::SERIES.len()
            && a.changed <= 4096,
        "ProCasaClima 1.3.7 · Struktur prüfen / Verificare struttura"
    );
    let mut ids = BTreeSet::new();
    let mut points = vec![];
    let mut inputs = vec![];
    for f in a.fields.iter().filter(|f| f.state == State::Different) {
        ensure!(ids.insert(f.xlsm.clone()), "XLSM · {}", f.xlsm);
        inputs.push(f.xlsm.clone());
        points.push(Point {
            xlsm: f.xlsm.clone(),
            input: true,
            metric: String::new(),
            de: field_label(f, Lang::De),
            it: field_label(f, Lang::It),
            unit: "",
            original: Expected {
                saved: f.original.clone(),
                calculated: None,
            },
            imported: Expected {
                saved: f.received.clone(),
                calculated: None,
            },
        });
    }
    ensure!(inputs.len() == a.changed, "Eingaben / Dati");
    let mut results = vec![];
    for v in &a.results {
        ensure!(ids.insert(v.xlsm.clone()), "XLSM · {}", v.xlsm);
        results.push(v.xlsm.clone());
        points.push(Point {
            xlsm: v.xlsm.clone(),
            metric: v.id.clone(),
            input: false,
            de: v.label(Lang::De),
            it: v.label(Lang::It),
            unit: v.unit,
            original: output(&v.original),
            imported: output(&v.received),
        });
    }
    let addresses = Addresses {
        schema: "kionov.klimahaus.measure/1",
        version: VERSION,
        project: r.project.clone(),
        layout: r.layout,
        template_sha256: r.template_sha256.clone(),
        original_sha256: a.original_sha256.clone(),
        export_sha256: r.export_sha256.clone(),
        import_sha256: r.import_sha256.clone(),
        inputs,
        results,
    };
    Ok(Request { addresses, points })
}

impl Addresses {
    pub(super) fn check(&self, t: &Template, files: &Files) -> Result<()> {
        files.check_sources(
            t,
            &self.original_sha256,
            &self.export_sha256,
            &self.import_sha256,
            &self.template_sha256,
        )
    }
    pub(super) fn save(&self, dir: &Path) -> Result<String> {
        let raw = serde_json::to_vec_pretty(self)?;
        store::write(&dir.join(ADDRESS_FILE), &raw)?;
        Ok(store::hash(&raw))
    }
}

fn validate(v: &ExcelReading, key: &str, input: bool) -> Result<()> {
    ensure!(v.xlsm == key, "Excel · {key}");
    if let Some(err) = &v.error {
        ensure!(
            v.value == Input::Blank
                && matches!(
                    err.as_str(),
                    "#NULL!" | "#DIV/0!" | "#VALUE!" | "#REF!" | "#NAME?" | "#NUM!" | "#N/A"
                ),
            "Excel · {key}"
        );
    } else {
        ensure!(
            match &v.value {
                Input::Blank => input,
                Input::Number(x) => x.is_finite(),
                Input::Text(s) => s.len() <= 32768 && !s.contains('\0'),
                Input::Flag(_) => true,
            },
            "Excel · {key}"
        );
    }
    Ok(())
}

pub(super) fn valid_build(s: &str) -> bool {
    let mut it = s.split('.');
    (0..3).all(|_| {
        it.next().is_some_and(|p| {
            !p.is_empty() && p.len() <= 10 && p.bytes().all(|b| b.is_ascii_digit())
        })
    }) && it.next().is_none()
}

fn compare(point: &Point, x: &ExcelReading, y: &ExcelReading) -> Result<Measured> {
    validate(x, &point.xlsm, point.input)?;
    validate(y, &point.xlsm, point.input)?;
    let mut saved = 0;
    let mut calculated = 0;
    for (f, v) in [(&point.original, x), (&point.imported, y)] {
        saved += usize::from(!v.agrees(&f.saved));
        calculated += usize::from(f.calculated.as_ref().is_some_and(|q| !v.agrees(q)));
    }
    let state = if x.error != y.error || !x.value.value().same(&y.value.value(), 1e-8, 1e-10) {
        State::Different
    } else if x.error.is_some() {
        State::Error
    } else if x.value == Input::Blank || matches!(&x.value,Input::Text(s) if s.is_empty()) {
        State::Empty
    } else {
        State::Equal
    };
    Ok(Measured {
        point: point.clone(),
        before: x.clone(),
        after: y.clone(),
        state,
        saved_mismatches: saved,
        calculation_mismatches: calculated,
    })
}

impl Request {
    pub fn description(&self, l: Lang) -> String {
        let a = &self.addresses;
        format!(
            "{}   ·   {} {}   ·   {} {}",
            a.project,
            a.inputs.len(),
            l.t("geänderte Eingaben", "dati modificati"),
            a.results.len(),
            l.t("Ergebnispositionen", "risultati")
        )
    }
    fn evaluate(&self, record: &Record, raw_hash: String, live: bool) -> Result<Comparison> {
        let a = &self.addresses;
        let addresses_sha256 = store::hash(&serde_json::to_vec_pretty(a)?);
        ensure!(
            match record.window {
                None => record.schema == RAW_SCHEMA,
                Some(w) =>
                    record.schema == OPEN_SCHEMA
                        && w.calculation_version > 0
                        && w.checked_inputs == WINDOW_INPUTS,
            } && valid_build(&record.excel_build)
                && record.addresses_sha256 == addresses_sha256
                && self.points.len() == a.inputs.len() + a.results.len(),
            "Excel · Messprotokoll / Registro"
        );
        for (r, role, sha) in [
            (&record.original, "Original", &a.original_sha256),
            (&record.imported, "Imported", &a.import_sha256),
        ] {
            ensure!(
                r.role == role
                    && r.sha256 == *sha
                    && r.inputs.len() == a.inputs.len()
                    && r.results.len() == a.results.len(),
                "Excel · {role} · SHA-256"
            );
        }
        let x = record
            .original
            .inputs
            .iter()
            .chain(&record.original.results);
        let y = record
            .imported
            .inputs
            .iter()
            .chain(&record.imported.results);
        let rows = self
            .points
            .iter()
            .zip(x)
            .zip(y)
            .map(|((f, b), c)| compare(f, b, c))
            .collect::<Result<Vec<_>>>()?;
        let count = |state| {
            rows.iter()
                .filter(|z| !z.point.input && z.state == state)
                .count()
        };
        Ok(Comparison {
            schema: if record.window.is_some() {
                "kionov.klimahaus.excel-open-comparison/1"
            } else {
                "kionov.klimahaus.excel-comparison/1"
            },
            project: a.project.clone(),
            layout: a.layout,
            version: VERSION,
            template_sha256: a.template_sha256.clone(),
            original_sha256: a.original_sha256.clone(),
            export_sha256: a.export_sha256.clone(),
            import_sha256: a.import_sha256.clone(),
            addresses_sha256,
            record_sha256: raw_hash,
            excel_build: record.excel_build.clone(),
            live,
            window: record.window,
            inputs: a.inputs.len(),
            different_inputs: rows
                .iter()
                .filter(|v| v.point.input && v.state == State::Different)
                .count(),
            results: a.results.len(),
            equal: count(State::Equal),
            different: count(State::Different),
            errors: count(State::Error),
            empty: count(State::Empty),
            saved_mismatches: rows.iter().map(|v| v.saved_mismatches).sum(),
            calculation_mismatches: rows.iter().map(|v| v.calculation_mismatches).sum(),
            rows,
        })
    }
}

fn csv_reading(v: &ExcelReading) -> String {
    v.error
        .clone()
        .unwrap_or_else(|| csv_value(&Some(v.value.clone())))
}
fn csv_cell(v: &Cell) -> String {
    v.error.clone().unwrap_or_else(|| csv_value(&v.value))
}

impl Measured {
    pub fn label(&self, l: Lang) -> &str {
        l.t(&self.point.de, &self.point.it)
    }
    pub fn attention(&self) -> bool {
        self.saved_mismatches > 0 || self.calculation_mismatches > 0
    }
    /// Show conflicts with either calculation before transfer differences.
    /// The order of the machine-readable rows and raw observations stays fixed.
    pub fn priority(&self) -> (bool, bool, u8) {
        let rank = match self.point.metric.as_str() {
            "pv_verification" => 0,
            "global_cost" => 1,
            "primary" => 2,
            _ => 3,
        };
        (!self.attention(), self.state != State::Different, rank)
    }
    pub fn displayed(&self, l: Lang) -> (String, String) {
        // Preserve the full value on either side of a disputed measurement.
        // Do not collapse different values that happen to round to the same cent.
        if !self.point.input
            && !self.attention()
            && self.before.error.is_none()
            && self.after.error.is_none()
        {
            let from = Cell::new(self.before.value.value());
            let to = Cell::new(self.after.value.value());
            if let Some(pair) = super::super::checklist::numbers(&from, &to, self.point.unit, l) {
                return pair;
            }
        }
        let show = |before| {
            let value = self.observation(before, l);
            if !self.point.input
                && let Some(local) =
                    super::super::checklist::result_code(&self.point.metric, &value, l)
            {
                return local.to_owned();
            }
            value
        };
        let pair = (show(true), show(false));
        // Unknown texts or a typed number and a text can have the same display.
        if self.state == State::Different && pair.0 == pair.1 {
            let typed = |v: &ExcelReading| {
                if v.error.is_some() {
                    return l.t("Fehler", "Errore");
                }
                match &v.value {
                    Input::Number(_) => l.t("Zahl", "Numero"),
                    Input::Text(_) => l.t("Text", "Testo"),
                    Input::Flag(_) => l.t("Schalter", "Opzione"),
                    Input::Blank => l.t("Leeres Feld", "Campo vuoto"),
                }
            };
            return (
                format!("{} · {}", typed(&self.before), self.observation(true, l)),
                format!("{} · {}", typed(&self.after), self.observation(false, l)),
            );
        }
        pair
    }
    fn observation(&self, original: bool, l: Lang) -> String {
        let r = if original { &self.before } else { &self.after };
        if let Some(e) = &r.error {
            return e.clone();
        }
        match &r.value {
            Input::Blank => l.t("leer", "vuoto").to_owned(),
            Input::Text(s) if s.is_empty() => l.t("leerer Text", "testo vuoto").to_owned(),
            Input::Flag(b) => (if *b {
                l.t("Ja", "Sì")
            } else {
                l.t("Nein", "No")
            })
            .to_owned(),
            Input::Number(x) => x.to_string().replace('.', ","),
            v => v.display(),
        }
    }
}

impl Comparison {
    pub fn note(&self, l: Lang) -> String {
        let source = if self.window.is_some() && self.live {
            l.t(
                "Offene Mappen ohne Neuberechnung gelesen.",
                "File aperti letti senza ricalcolo.",
            )
        } else if self.live {
            l.t(
                "Excel hat beide Projektdateien getrennt neu berechnet.",
                "Excel ha ricalcolato i due progetti separatamente.",
            )
        } else {
            l.t(
                "Gespeichertes Messprotokoll ohne Excel geprüft. Herkunft offen.",
                "Registro salvato verificato senza Excel. Provenienza non accertata.",
            )
        };
        let source = if let Some(window) = self.window {
            let origin = if self.live {
                ""
            } else {
                l.t(
                    " Geöffnete Mappen laut Protokoll.",
                    " File aperti secondo il registro.",
                )
            };
            format!("{source}{origin} {}", window.flags(l))
        } else {
            source.to_owned()
        };
        let mut lines = vec![source];
        if self.inputs > 0 {
            lines.push(format!(
                "{} {} / {}",
                l.t("Abweichende Eingaben", "Dati diversi"),
                self.different_inputs,
                self.inputs
            ));
        }
        if self.equal == self.results && self.results > 0 {
            lines.push(format!(
                "{} / {} {}",
                self.equal,
                self.results,
                l.t("Kennwerte stimmen überein", "risultati coincidenti")
            ));
        } else {
            lines.push(format!(
                "{} {} / {}   ·   {} {}   ·   {} {}",
                l.t("Abweichende Kennwerte", "Risultati diversi"),
                self.different,
                self.results,
                l.t("Gleiche Fehler", "Errori identici"),
                self.errors,
                l.t("Beide leer", "Entrambi vuoti"),
                self.empty
            ));
        }
        lines.join("   ·   ")
    }
    pub fn advice(&self, l: Lang) -> &'static str {
        if self.saved_mismatches > 0 || self.calculation_mismatches > 0 {
            return l.t("Zuerst die markierten Messwerte mit den gespeicherten Werten und der lokalen Rechnung abgleichen.",
                "Verificare innanzitutto le voci evidenziate con i valori salvati e il calcolo locale.");
        }
        if self.different > 0 {
            return l.t("Original und Rückimport liefern unterschiedliche Ergebnisse. Für die Weiterarbeit das geprüfte Original verwenden.",
                "I due progetti danno risultati diversi. Per proseguire usare l’originale verificato.");
        }
        if self.inputs > 0 {
            return l.t("Die geprüften Kennwerte zeigen keinen Unterschied. Die geänderten Eingaben trotzdem im Original prüfen.",
                "I risultati controllati non mostrano differenze. Verificare comunque i dati modificati nell’originale.");
        }
        l.t("Die Prüfung umfasst die ausgewählten Kennwerte. Im Importbericht auch die Formeln und den Export prüfen.",
            "La verifica riguarda i risultati selezionati. Controllare anche le formule e il file esportato nel rapporto d’importazione.")
    }
    pub fn cross_checks(&self, l: Lang) -> String {
        if self.window.is_some()
            && self.live
            && self.saved_mismatches == 0
            && self.calculation_mismatches == 0
        {
            return l.t("Je 29.752 Eingabewerte stimmen mit der zugehörigen Datei überein. Alle geprüften Kennwerte entsprechen den gespeicherten Werten und der lokalen Rechnung.",
                "I 29.752 dati di ogni progetto corrispondono al rispettivo file. Tutti i risultati verificati coincidono con i valori salvati e con il calcolo locale.").into();
        }
        format!(
            "{} {}   ·   {} {}",
            l.t(
                "Abweichungen von gespeicherten Werten",
                "Differenze dai valori salvati"
            ),
            self.saved_mismatches,
            l.t(
                "Abweichungen von der lokalen Rechnung",
                "Differenze dal calcolo locale"
            ),
            self.calculation_mismatches
        )
    }
    fn csv(&self, l: Lang) -> Result<Vec<u8>> {
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        w.write_record([
            l.t("Zelle", "Cella"),
            l.t("Position", "Voce"),
            l.t("Einheit", "Unità"),
            l.t("Original gespeichert", "Originale salvato"),
            l.t("Original KIONOV", "Originale KIONOV"),
            l.t("Original Excel", "Originale Excel"),
            l.t("Import gespeichert", "Importazione salvata"),
            l.t("Import KIONOV", "Importazione KIONOV"),
            l.t("Import Excel", "Importazione Excel"),
            l.t("Vergleich der Excel-Werte", "Confronto valori Excel"),
            l.t("Differenzen zum Speicherstand", "Differenze da file"),
            l.t("Differenzen zu KIONOV", "Differenze da KIONOV"),
        ])?;
        for r in &self.rows {
            let f = &r.point;
            w.write_record([
                crate::klimahaus::csv_text(&f.xlsm),
                crate::klimahaus::csv_text(r.label(l)),
                crate::klimahaus::csv_text(f.unit),
                csv_cell(&f.original.saved),
                f.original
                    .calculated
                    .as_ref()
                    .map(csv_cell)
                    .unwrap_or_default(),
                csv_reading(&r.before),
                csv_cell(&f.imported.saved),
                f.imported
                    .calculated
                    .as_ref()
                    .map(csv_cell)
                    .unwrap_or_default(),
                csv_reading(&r.after),
                r.state.label(l).to_string(),
                r.saved_mismatches.to_string(),
                r.calculation_mismatches.to_string(),
            ])?;
        }
        let mut b = vec![0xef, 0xbb, 0xbf];
        b.extend(w.into_inner()?);
        Ok(b)
    }
    fn write(&self, dir: &Path, l: Lang) -> Result<()> {
        store::write(&dir.join("Excelvergleich.csv"), &self.csv(l)?)?;
        store::write(
            &dir.join("Excelvergleich.pdf"),
            &crate::pdf::import::measurement(self, l)?,
        )?;
        store::write(
            &dir.join("Excelvergleich.json"),
            &serde_json::to_vec_pretty(self)?,
        )?;
        Ok(())
    }
}

#[cfg(windows)]
pub(super) fn finish(
    request: &Request,
    dir: &Path,
    l: Lang,
    excel_build: String,
    addresses_sha256: String,
    (original, imported): (Observation, Observation),
    window: Option<WindowState>,
) -> Result<Comparison> {
    let record = Record {
        schema: if window.is_some() {
            OPEN_SCHEMA
        } else {
            RAW_SCHEMA
        }
        .into(),
        window,
        excel_build,
        addresses_sha256,
        original,
        imported,
    };
    let raw = serde_json::to_vec_pretty(&record)?;
    ensure!(
        raw.len() <= 24 * 1024 * 1024,
        "Excel · Messprotokoll / Registro"
    );
    let checked = request.evaluate(&record, store::hash(&raw), true)?;
    store::write(&dir.join("Messwerte.json"), &raw)?;
    checked.write(dir, l)?;
    Ok(checked)
}

/// The choice is explicit. Never switch from a read-only observation
/// to an independently started Excel process or vice versa.
pub enum SourceMode {
    Record(PathBuf),
    Opened,
    Recalculate,
}

impl SourceMode {
    pub fn run(
        self,
        t: &Template,
        files: &Files,
        request: &Request,
        dir: &Path,
        l: Lang,
    ) -> Result<Comparison> {
        match self {
            Self::Record(path) => replay(t, files, request, &path, dir, l),
            #[cfg(windows)]
            Self::Opened => super::measure_windows(t, files, request, dir, l),
            #[cfg(windows)]
            Self::Recalculate => super::measure_files(t, files, request, dir, l),
            #[cfg(not(windows))]
            Self::Opened | Self::Recalculate => bail!("Excel · Windows"),
        }
    }
}

/// Check a local record from any computer without claiming an Excel run.
/// All expected addresses and values come from the selected three files.
pub fn replay(
    t: &Template,
    files: &Files,
    request: &Request,
    source: &Path,
    dir: &Path,
    l: Lang,
) -> Result<Comparison> {
    ensure!(
        !dir.try_exists()?
            && source
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("json")),
        "Messwerte.json · Neuer Ordner / Nuova cartella"
    );
    let addr = &request.addresses;
    addr.check(t, files)?;
    let raw = store::read(source, 24)?;
    let record: Record = serde_json::from_slice(&raw).context("Messwerte.json")?;
    let result = request.evaluate(&record, store::hash(&raw), false)?;
    addr.check(t, files)?;
    ensure!(
        store::file_hash(source)? == result.record_sha256,
        "Messwerte.json · SHA-256"
    );
    std::fs::create_dir(dir)?;
    addr.save(dir)?;
    result.write(dir, l)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> Request {
        let key = "Test!A1".to_string();
        let data = "Test!A2".to_string();
        let sample = |input, key: &str, value: Value| {
            let cell = Cell::new(value);
            let e = Expected {
                saved: cell.clone(),
                calculated: if input { None } else { Some(cell) },
            };
            Point {
                xlsm: key.to_owned(),
                metric: String::new(),
                input,
                de: "Position".into(),
                it: "Voce".into(),
                unit: "",
                original: e.clone(),
                imported: e,
            }
        };
        let points = vec![
            sample(true, &key, Value::Bool(false)),
            sample(false, &data, Value::Number(12.)),
        ];
        Request {
            addresses: Addresses {
                schema: "kionov.klimahaus.measure/1",
                version: VERSION,
                project: "Test".into(),
                layout: Layout::Launcher,
                template_sha256: "a".repeat(64),
                original_sha256: "b".repeat(64),
                export_sha256: "c".repeat(64),
                import_sha256: "d".repeat(64),
                inputs: vec![key],
                results: vec![data],
            },
            points,
        }
    }
    fn record(r: &Request) -> Record {
        let addr = &r.addresses;
        let obs = |role: &str, pin: &str| Observation {
            role: role.to_owned(),
            sha256: pin.to_owned(),
            inputs: vec![ExcelReading {
                xlsm: "Test!A1".into(),
                value: Input::Flag(false),
                error: None,
            }],
            results: vec![ExcelReading {
                xlsm: "Test!A2".into(),
                value: Input::Number(12.),
                error: None,
            }],
        };
        Record {
            schema: RAW_SCHEMA.into(),
            window: None,
            addresses_sha256: store::hash(&serde_json::to_vec_pretty(addr).unwrap()),
            excel_build: "16.0.20625".into(),
            original: obs("Original", &addr.original_sha256),
            imported: obs("Imported", &addr.import_sha256),
        }
    }
    #[test]
    fn an_open_workbook_is_not_a_full_recalculation() {
        let q = request();
        let mut r = record(&q);
        r.window = Some(WindowState {
            calculation_version: 191029,
            original_saved: false,
            imported_saved: true,
            checked_inputs: WINDOW_INPUTS,
        });
        assert!(q.evaluate(&r, "record".into(), true).is_err());
        r.schema = OPEN_SCHEMA.into();
        let data = serde_json::to_vec(&r).unwrap();
        let mut r: Record = serde_json::from_slice(&data).unwrap();
        let sheet = q.evaluate(&r, "record".into(), true).unwrap();
        assert!(sheet.window.unwrap().unsaved());
        assert!(sheet.cross_checks(Lang::De).contains("29.752"));
        assert!(
            sheet
                .note(Lang::De)
                .contains("Original mit ungespeicherten Änderungen")
        );
        assert!(!sheet.note(Lang::De).contains("neu berechnet"));
        assert!(sheet.note(Lang::It).contains("senza ricalcolo"));
        let replay = q.evaluate(&r, "record".into(), false).unwrap();
        assert!(replay.note(Lang::De).contains("Herkunft offen"));
        assert!(replay.note(Lang::It).contains("secondo il registro"));
        r.window.as_mut().unwrap().checked_inputs -= 1;
        assert!(q.evaluate(&r, "record".into(), false).is_err());
        r.window.as_mut().unwrap().checked_inputs = WINDOW_INPUTS;
        r.window.as_mut().unwrap().calculation_version = 0;
        assert!(q.evaluate(&r, "record".into(), false).is_err());
        r.window = None;
        assert!(q.evaluate(&r, "record".into(), false).is_err());
    }
    #[test]
    fn replay_separates_cache_differences_from_import_differences() {
        let mut r = request();
        let mut v = record(&r);
        let same = r.evaluate(&v, "record".into(), false).unwrap();
        assert!(!same.live);
        assert_eq!(
            (
                same.equal,
                same.saved_mismatches,
                same.calculation_mismatches
            ),
            (1, 0, 0)
        );
        v.imported.results[0].value = Input::Number(14.);
        v.imported.inputs[0].value = Input::Blank;
        let c = r.evaluate(&v, "record".into(), false).unwrap();
        assert_eq!(
            (
                c.different_inputs,
                c.different,
                c.saved_mismatches,
                c.calculation_mismatches
            ),
            (1, 1, 2, 1)
        );
        r.points[1].imported.calculated = Some(Cell::new(Value::Number(14.)));
        let c = r.evaluate(&v, "record".into(), false).unwrap();
        assert_eq!(
            (
                c.different_inputs,
                c.different,
                c.saved_mismatches,
                c.calculation_mismatches
            ),
            (1, 1, 2, 0)
        );
        assert!(c.rows[1].attention());
    }
    #[test]
    fn report_shows_pv_and_global_costs_without_hiding_disagreements() {
        let r = request();
        let data = record(&r);
        let mut row = r
            .evaluate(&data, "file".into(), false)
            .unwrap()
            .rows
            .remove(1);
        row.point.metric = "global_cost".into();
        row.point.unit = "€";
        row.before.value = Input::Number(122132.181298);
        row.after.value = Input::Number(8759.0723);
        row.state = State::Different;
        assert_eq!(
            row.displayed(Lang::De),
            ("122.132,18".into(), "8.759,07".into())
        );
        let mut pv = row.clone();
        pv.point.metric = "pv_verification".into();
        pv.point.unit = "";
        pv.before.value = Input::Text("Soddisfatto".into());
        pv.after.value = Input::Text("Non soddisfatto".into());
        assert_eq!(
            pv.displayed(Lang::De),
            ("erfüllt".into(), "nicht erfüllt".into())
        );
        assert_eq!(pv.displayed(Lang::It).1, "non soddisfatta");
        assert!(pv.priority() < row.priority());
        assert_eq!(pv.observation(true, Lang::De), "Soddisfatto");
        pv.before.value = Input::Text("Nessun requisito".into());
        assert_eq!(pv.displayed(Lang::De).0, "keine Anforderung");
        assert_eq!(pv.observation(true, Lang::De), "Nessun requisito");
        row.after.value = Input::Number(122132.1849);
        let (a, b) = row.displayed(Lang::It);
        assert_ne!(a, b);
        row.after.value = Input::Number(2.0);
        row.calculation_mismatches = 1;
        assert!(row.priority() < pv.priority());
        assert_eq!(row.displayed(Lang::De).0, "122132,181298");
        row.before.value = Input::Text("2".into());
        assert_eq!(
            row.displayed(Lang::De),
            ("Text · 2".into(), "Zahl · 2".into())
        );
    }
    #[test]
    fn reject_swapped_record_missing_input_or_wrong_address() {
        let r = request();
        let edit: [fn(&mut Record); 10] = [
            |v| std::mem::swap(&mut v.original, &mut v.imported),
            |v| v.imported.inputs.clear(),
            |v| v.imported.results.push(v.imported.results[0].clone()),
            |v| v.original.results[0].xlsm = "Test!A1".into(),
            |v| v.original.sha256 = "x".repeat(64),
            |v| v.addresses_sha256.clear(),
            |v| v.excel_build = "custom".into(),
            |v| v.original.results[0].value = Input::Number(f64::INFINITY),
            |v| v.imported.results[0].error = Some("#VALUE!".into()),
            |v| v.original.results[0].value = Input::Blank,
        ];
        for mutate in edit {
            let mut v = record(&r);
            mutate(&mut v);
            assert!(r.evaluate(&v, "record".into(), false).is_err());
        }
        let mut v = record(&r);
        for x in [&mut v.original.results[0], &mut v.imported.results[0]] {
            x.value = Input::Blank;
            x.error = Some("#N/A".into());
        }
        let c = r.evaluate(&v, "record".into(), false).unwrap();
        assert_eq!((c.empty, c.errors, c.equal, c.different), (0, 1, 0, 0));
        for x in [&mut v.original.results[0], &mut v.imported.results[0]] {
            x.value = Input::Text(String::new());
            x.error = None;
        }
        let c = r.evaluate(&v, "record".into(), false).unwrap();
        assert_eq!((c.empty, c.errors, c.equal, c.different), (1, 0, 0, 0));
    }
}
