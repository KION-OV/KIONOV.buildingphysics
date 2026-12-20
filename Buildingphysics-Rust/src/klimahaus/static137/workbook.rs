//! Independent, read-only recalculation of a saved ProCasaClima project.
//! Inputs are the literals allowed by the local blank template. The source
//! supplies no formulas, cached values, macros or external data to the engine.
//! This report deliberately has no KIONOV project id or variant assignment.
use super::*;
use exchange::imported::roundtrip::Cell;
use reference::cells;
mod output;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Equal,
    WithinTolerance,
    Blank,
    SameError,
    Different,
    MissingFormula,
    MissingCache,
    Engine,
}
impl Status {
    fn observe(value: &Value, saved: Option<&Value>) -> Self {
        use cells::{Reason, State};
        match cells::classify(value, saved) {
            State::Number(true) | State::Text | State::Boolean => Self::Equal,
            State::Number(false) => Self::WithinTolerance,
            State::Blank => Self::Blank,
            State::SameError => Self::SameError,
            State::Problem(Reason::Engine) => Self::Engine,
            State::Problem(Reason::MissingFormula) => Self::MissingFormula,
            State::Problem(Reason::MissingCache | Reason::MissingSpill) => Self::MissingCache,
            State::Problem(Reason::Value | Reason::AdditionalFormula | Reason::AdditionalSpill) => {
                Self::Different
            }
        }
    }
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Equal => l.t("Gleich", "Uguale"),
            Self::WithinTolerance => l.t("In Toleranz", "In tolleranza"),
            Self::Blank => l.t("Beide leer", "Entrambi vuoti"),
            Self::SameError => l.t("Gleicher Fehler", "Stesso errore"),
            Self::Different => l.t("Abweichend", "Diverso"),
            Self::MissingFormula => l.t("Formel fehlt", "Formula assente"),
            Self::MissingCache => l.t("Excel-Wert fehlt", "Dato Excel assente"),
            Self::Engine => l.t("Rechenfehler", "Errore di calcolo"),
        }
    }
    pub fn agrees(self) -> bool {
        matches!(self, Self::Equal | Self::WithinTolerance)
    }
    pub fn problem(self) -> bool {
        !self.agrees() && !matches!(self, Self::SameError | Self::Blank)
    }
}

#[derive(Serialize)]
pub struct Item {
    pub id: String,
    pub month: Option<usize>,
    pub group: usize,
    pub cell: String,
    pub de: &'static str,
    pub it: &'static str,
    pub unit: &'static str,
    pub local: Cell,
    pub saved: Option<Cell>,
    pub status: Status,
}
impl Item {
    pub fn label(&self, l: Lang) -> String {
        let text = l.t(self.de, self.it);
        self.month
            .map_or_else(|| text.into(), |m| format!("{text} · {m:02}"))
    }
    pub fn number(&self) -> Option<f64> {
        self.local.value.as_ref()?.number()
    }
    pub fn full(&self, saved: bool, l: Lang) -> String {
        let cell = if saved {
            self.saved.as_ref()
        } else {
            Some(&self.local)
        };
        if let Some(Input::Number(n)) = cell.and_then(|c| c.value.as_ref()) {
            return n.to_string().replace('.', ",");
        }
        self.display(saved, l)
    }
    pub fn display(&self, saved: bool, l: Lang) -> String {
        let cell = if saved {
            let Some(value) = &self.saved else {
                return "–".into();
            };
            value
        } else {
            &self.local
        };
        if let Some(error) = &cell.error {
            return error.clone();
        }
        match &cell.value {
            Some(Input::Number(n)) if *n != 0. && (n.abs() < 0.0001 || n.abs() >= 1.0e9) => {
                format!("{n:.4e}").replace('.', ",")
            }
            Some(Input::Number(n)) => format!("{n:.4}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .replace('.', ","),
            Some(Input::Flag(v)) => (if *v {
                l.t("Ja", "Sì")
            } else {
                l.t("Nein", "No")
            })
            .into(),
            Some(Input::Text(v)) if !v.is_empty() => {
                v.split_whitespace().collect::<Vec<_>>().join(" ")
            }
            _ => "–".into(),
        }
    }
}

#[derive(Serialize, Default)]
pub struct Inputs {
    pub allowed: usize,
    pub populated: usize,
    pub different_from_template: usize,
    pub cleared_defaults: usize,
    pub cleared_cells: Vec<String>,
    pub errors: BTreeMap<String, String>,
}

#[derive(Serialize)]
pub struct Report {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather: Option<climate::Profile>,
    pub schema: &'static str,
    pub version: &'static str,
    pub project: String,
    pub source_sha256: String,
    pub template_sha256: String,
    pub inputs: Inputs,
    pub climate: String,
    pub locality: Option<locality::Place>,
    pub elevation: Elevation,
    pub seasonal_sum_ok: bool,
    pub primary_sum_ok: bool,
    pub issues: Vec<String>,
    pub readings: Vec<Item>,
    pub cells: cells::Audit,
    pub structure: structure::Audit,
}

impl Report {
    pub fn item(&self, key: &str) -> Option<&Item> {
        self.readings.iter().find(|r| r.id == key)
    }
    pub fn equal(&self) -> usize {
        self.readings.iter().filter(|v| v.status.agrees()).count()
    }
    pub fn differences(&self) -> usize {
        self.readings.iter().filter(|v| v.status.problem()).count()
    }
    pub fn place(&self) -> String {
        match &self.locality {
            Some(q) => format!("{} · {}", self.climate, q.code),
            None => self.climate.clone(),
        }
    }
    pub fn input_notice(&self, l: Lang) -> Option<String> {
        let n = self.inputs.errors.len();
        let cleared = self.inputs.cleared_defaults;
        let issues = self.issues.len();
        let mut v = vec![];
        if n > 0 {
            v.push(format!(
                "{} {n}",
                l.t("Fehler in Eingaben", "Errori nei dati")
            ));
        }
        if cleared > 0 {
            v.push(format!(
                "{} {cleared}",
                l.t("Geleerte Vorgaben", "Valori predefiniti cancellati")
            ));
        }
        if issues > 0 {
            v.push(format!("{} {issues}", l.t("Hinweise", "Avvisi")));
        }
        (!v.is_empty()).then(|| v.join("   ·   "))
    }
    /// Numerical comparison only. Same errors and texts without a value
    /// are never counted as usable observations.
    pub fn matches_cache(&self) -> bool {
        self.cells.matches() && self.equal() > 0 && self.differences() == 0
    }
}
/// Detached calculation. No model is inferred from worksheet dimensions.
/// Read the two files once and verify both byte digests again at completion.
pub fn calculate(t: &Template, source: &Path) -> Result<Report> {
    ensure!(
        source
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("xlsm")),
        "XLSM"
    );
    let bytes = store::read(source, 64)?;
    let source_sha256 = store::hash(&bytes);
    ensure!(
        t.sha256 != source_sha256,
        "Projektmappe wählen / Selezionare il progetto"
    );
    let book = Book::read(std::io::Cursor::new(bytes))?;
    let header = |addr: &str| -> Result<Value> {
        let k = book.key(GENERAL, addr)?;
        ensure!(!book.is_formula(k), "Projektfeld / Campo progetto · {addr}");
        Ok(book.stored(k))
    };
    ensure!(
        header("K4")? == Value::from(VERSION),
        "ProCasaClima {VERSION}"
    );
    let project = match header("E13")? {
        Value::Text(name) if !name.trim().is_empty() && name.chars().count() <= 2048 => {
            name.to_string()
        }
        _ => {
            bail!("Projektname fehlt oder ungültig / Nome del progetto mancante o non valido · E13")
        }
    };
    let mut inputs = Inputs::default();
    let mut eval = t.book.calculation();
    for key in t.book.inputs().filter(|k| t.allowed_input(*k)) {
        let v = eval.copy_literal(&book, key)?;
        inputs.allowed += 1;
        inputs.populated += usize::from(!v.is_empty());
        if v != t.book.stored(key) {
            inputs.different_from_template += 1;
            if v.is_empty() {
                inputs.cleared_defaults += 1;
                inputs.cleared_cells.push(t.book.label(key));
            }
        }
        if let Value::Error(e) = v {
            inputs.errors.insert(t.book.label(key), e.to_string());
        }
    }
    inputs.cleared_cells.sort();
    ensure!(
        inputs.populated > 0 && inputs.different_from_template > 0,
        "Projektmappe prüfen / Verificare il progetto"
    );
    // All reads for local values refer exclusively to the template engine.
    let weather = climate::identify(t, &mut eval, &book)?;
    let mut readings = Vec::with_capacity(metrics().len() + 12 * report::SERIES.len());
    let mut measure = |id: String,
                       month: Option<usize>,
                       sheet: &str,
                       addr: &str,
                       de: &'static str,
                       it: &'static str,
                       unit: &'static str,
                       group: usize|
     -> Result<()> {
        let k = t.book.key(sheet, addr)?;
        ensure!(t.book.is_formula(k), "Vorlage / Modello · {sheet}!{addr}");
        let local = eval.value(k);
        let remote = book.key(sheet, addr)?;
        let saved = book.is_formula(remote).then(|| book.stored(remote));
        let status = Status::observe(&local, saved.as_ref());
        readings.push(Item {
            id,
            month,
            group,
            cell: t.book.label(k),
            de,
            it,
            unit,
            local: Cell::new(local),
            saved: saved.map(Cell::new),
            status,
        });
        Ok(())
    };
    for q in metrics() {
        measure(
            q.id.into(),
            None,
            q.sheet,
            q.cell,
            q.de,
            q.it,
            q.unit,
            q.group,
        )?;
    }
    for month in 1..=12 {
        for v in report::SERIES {
            measure(
                format!("{}-{month}", v.id),
                Some(month),
                MONTHLY,
                &v.address(month),
                v.de,
                v.it,
                "kWh",
                4,
            )?;
        }
    }
    // The local observations above must not become workbook inputs.
    let structure = structure::Audit::compare(t, &book);
    let saved = cells::SavedResults::capture(&book)?;
    drop(book);
    let at = |id: &str| readings.iter().find(|r| r.id == id);
    let num = |key: &str| at(key).and_then(Item::number);
    let mut issues = Vec::<String>::new();
    let months = (1..=12)
        .map(|k| Month::read(&t.book, &mut eval, k))
        .collect::<Result<Vec<_>>>()?;
    let seasonal_sum_ok = report::seasonal_sum_ok(&months, num);
    if !seasonal_sum_ok {
        issues.push("seasonal-sum".into());
    }
    let primary_sum_ok = matches!((num("primary"),num("nonrenewable"),num("renewable")),(Some(s),Some(a),Some(b)) if (s-(a+b)).abs()<1e-6);
    if !primary_sum_ok {
        issues.push("primary-sum".into());
    }
    let mut value =
        |addr: &str| -> Result<Option<f64>> { Ok(eval.value(t.book.key(OBJECT, addr)?).number()) };
    for k in ["F9", "F10", "F11", "F12", "I6", "I7", "I15", "I17"] {
        if value(k)?.is_none_or(|x| x <= 0.) {
            issues.push(format!("missing-{k}"))
        }
    }
    let group = value("I15")?;
    if group == Some(1.) && value("I16")?.is_none_or(|x| x <= 0.) {
        issues.push("missing-I16".into());
    }
    let elevation = Elevation::new(num("height"), value("G18")?);
    if let Some(q) = elevation.issue() {
        issues.push(q.into())
    }
    let climate = at("climate")
        .and_then(|q| q.local.value.as_ref())
        .map(Input::display)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "–".into());
    let locality = match locality::resolve(t, &mut eval, &climate, num("height")) {
        Ok(item) => item,
        Err(()) => {
            issues.push("climate-selection".into());
            None
        }
    };
    if group == Some(4.)
        && at("zone").is_none_or(|q| match q.local.value.as_ref() {
            None | Some(Input::Blank) => true,
            Some(Input::Text(v)) => v.trim().is_empty(),
            _ => false,
        })
    {
        issues.push("custom-zone".into());
    }
    let (cells, _) = saved.compare(&t.book, eval, false)?;
    ensure!(
        store::file_hash(source)? == source_sha256 && store::file_hash(&t.path)? == t.sha256,
        "Datei während der Prüfung geändert / File modificato durante la verifica"
    );
    Ok(Report {
        weather,
        schema: "kionov.klimahaus.workbook/1",
        version: VERSION,
        project,
        source_sha256,
        template_sha256: t.sha256.clone(),
        inputs,
        climate,
        locality,
        elevation,
        seasonal_sum_ok,
        primary_sum_ok,
        issues,
        readings,
        cells,
        structure,
    })
}

/// This mode consumes only a blank template, a saved XLSM and a new folder.
/// An accidental --save or a model argument must fail before any output.
pub fn batch(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<()> {
    let mut files = None;
    let mut template = None;
    let mut lang = None;
    let usage =
        "--kh-recalculate-xlsm Projekt.xlsm Ordner [--kh-template Vorlage.xlsm] [--de | --it]";
    while let Some(arg) = args.next() {
        let mut path = || -> Result<PathBuf> {
            let next = args.next().context(usage)?;
            ensure!(
                !next.is_empty() && !next.to_string_lossy().starts_with("--"),
                "{usage}"
            );
            Ok(next.into())
        };
        match arg.to_str() {
            Some("--kh-recalculate-xlsm") if files.is_none() => files = Some((path()?, path()?)),
            Some("--kh-template") if template.is_none() => template = Some(path()?),
            Some("--de") if lang.is_none() => lang = Some(Lang::De),
            Some("--it") if lang.is_none() => lang = Some(Lang::It),
            _ => bail!("{usage}"),
        }
    }
    let (book, dir) = files.context(usage)?;
    ensure!(!dir.try_exists()?, "Neuer Ordner / Nuova cartella");
    let result = std::thread::Builder::new()
        .name("KH-XLSM".into())
        .stack_size(96 * 1024 * 1024)
        .spawn(move || -> Result<Report> {
            let t = Template::load(template.as_deref())?;
            calculate(&t, &book)
        })?
        .join()
        .map_err(|_| anyhow::anyhow!("Rechenfehler / Errore di calcolo"))??;
    let lang = lang.unwrap_or(Lang::De);
    result.write(&dir, lang)?;
    println!("{}", result.structure.summary(lang));
    let c = &result.cells.total;
    println!(
        "{} {} · {} {} · {} {}",
        c.evaluated,
        lang.t("Formelzellen", "celle con formule"),
        c.differences(),
        lang.t("zu prüfen", "da verificare"),
        result.inputs.errors.len(),
        lang.t("Fehler in Eingaben", "errori nei dati")
    );
    Ok(())
}
