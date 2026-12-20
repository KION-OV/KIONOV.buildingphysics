//! Audit the results actually evaluated locally. A reference workbook supplies only
//! the stored comparison values, never arguments or expressions for the calculation.
use super::*;
mod stored;
pub(in crate::klimahaus::static137) use stored::SavedResults;

const LIMIT: usize = 8;
const SCHEMA: &str = "kionov.klimahaus.cells/1";
const ABSOLUTE: f64 = 1e-7;
const RELATIVE: f64 = 1e-10;

fn zero(value: &usize) -> bool {
    *value == 0
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub evaluated: usize,
    pub numbers: usize,
    /// Subset of numbers that match only within tolerance.
    pub rounded: usize,
    pub texts: usize,
    pub booleans: usize,
    pub blank: usize,
    pub same_errors: usize,
    pub changed: usize,
    /// Missing result positions. The v1 total includes dynamic array outputs.
    pub missing_formula: usize,
    /// Subset of missing_formula belonging to a dynamic array, excluding its anchor.
    #[serde(default, skip_serializing_if = "zero")]
    pub missing_spill: usize,
    pub missing_cache: usize,
    /// Additional result positions, including any extra dynamic array outputs.
    pub additional_formula: usize,
    /// Subset of additional_formula belonging to a dynamic array, excluding its anchor.
    #[serde(default, skip_serializing_if = "zero")]
    pub additional_spill: usize,
    pub engine_errors: usize,
}
impl Counts {
    pub fn values(&self) -> usize {
        self.numbers + self.texts + self.booleans
    }
    pub fn missing_expressions(&self) -> usize {
        self.missing_formula.saturating_sub(self.missing_spill)
    }
    pub fn additional_expressions(&self) -> usize {
        self.additional_formula
            .saturating_sub(self.additional_spill)
    }
    pub fn differences(&self) -> usize {
        self.changed
            + self.missing_formula.max(self.missing_spill)
            + self.missing_cache
            + self.additional_formula.max(self.additional_spill)
            + self.engine_errors
    }
    fn count(&mut self, state: State) {
        if !matches!(
            state,
            State::Problem(Reason::AdditionalFormula | Reason::AdditionalSpill)
        ) {
            self.evaluated += 1;
        }
        match state {
            State::Number(exact) => {
                self.numbers += 1;
                self.rounded += usize::from(!exact);
            }
            State::Text => self.texts += 1,
            State::Boolean => self.booleans += 1,
            State::Blank => self.blank += 1,
            State::SameError => self.same_errors += 1,
            State::Problem(Reason::Value) => self.changed += 1,
            State::Problem(Reason::MissingFormula) => self.missing_formula += 1,
            State::Problem(Reason::AdditionalFormula) => self.additional_formula += 1,
            State::Problem(Reason::MissingSpill) => {
                self.missing_formula += 1;
                self.missing_spill += 1;
            }
            State::Problem(Reason::AdditionalSpill) => {
                self.additional_formula += 1;
                self.additional_spill += 1;
            }
            State::Problem(Reason::MissingCache) => self.missing_cache += 1,
            State::Problem(Reason::Engine) => self.engine_errors += 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Value,
    MissingFormula,
    AdditionalFormula,
    MissingSpill,
    AdditionalSpill,
    MissingCache,
    Engine,
}
impl Reason {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Value => l.t("Wert oder Typ verschieden", "Valore o tipo diverso"),
            Self::MissingFormula => l.t("Formel fehlt", "Formula mancante"),
            Self::AdditionalFormula => l.t("Zusätzliche Formel", "Formula aggiuntiva"),
            Self::MissingSpill => l.t("Matrixwert fehlt", "Valore della matrice mancante"),
            Self::AdditionalSpill => {
                l.t("Zusätzlicher Matrixwert", "Valore della matrice aggiuntivo")
            }
            Self::MissingCache => l.t("Ergebnis fehlt", "Risultato mancante"),
            Self::Engine => l.t("Rechenfehler", "Errore di calcolo"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::klimahaus::static137) enum State {
    Number(bool),
    Text,
    Boolean,
    Blank,
    SameError,
    Problem(Reason),
}
pub(in crate::klimahaus::static137) fn classify(local: &Value, other: Option<&Value>) -> State {
    use State::*;
    if matches!(local,Value::Error(e) if e.engine()) {
        return Problem(Reason::Engine);
    }
    let Some(other) = other else {
        return Problem(Reason::MissingFormula);
    };
    if other.is_empty() {
        return Problem(Reason::MissingCache);
    }
    if !local.same(other, ABSOLUTE, RELATIVE) {
        return Problem(Reason::Value);
    }
    match local {
        Value::Number(_) => Number(local == other),
        Value::Text(s) if s.is_empty() => Blank,
        Value::Text(_) => Text,
        Value::Bool(_) => Boolean,
        Value::Error(_) => SameError,
        Value::Empty => Problem(Reason::MissingCache),
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Finding {
    pub address: String,
    pub reason: Reason,
    pub difference: Option<f64>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Sheet {
    pub sheet: String,
    /// Number of formulas on a static sheet. Helper sheets are separate.
    pub expected: Option<usize>,
    /// Older reports only recorded dependencies that the case happened to use.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub complete_helper: bool,
    pub counts: Counts,
    pub examples: Vec<Finding>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Audit {
    pub schema: String,
    pub absolute: f64,
    pub relative: f64,
    pub total: Counts,
    pub sheets: Vec<Sheet>,
}
impl Audit {
    pub fn matches(&self) -> bool {
        self.schema == SCHEMA
            && self.absolute == ABSOLUTE
            && self.relative == RELATIVE
            && self.total.values() > 0
            && self.total.differences() == 0
            && self.total.evaluated
                == self
                    .sheets
                    .iter()
                    .map(|s| s.counts.evaluated)
                    .sum::<usize>()
            && self.sheets.iter().all(|s| {
                let c = &s.counts;
                (!s.complete_helper || (s.expected.is_none() && c.evaluated > 0))
                    && s.expected.is_none_or(|n| n == c.evaluated)
                    && c.differences() == 0
                    && c.evaluated == c.values() + c.blank + c.same_errors
            })
    }
}

struct Row {
    sheet: Sheet,
    // Workbook storage is unordered. Always show the first addresses in row order.
    findings: BTreeMap<Key, Finding>,
}
impl Row {
    fn record(&mut self, total: &mut Counts, key: Key, state: State, delta: Option<f64>) {
        self.sheet.counts.count(state);
        total.count(state);
        if let State::Problem(reason) = state {
            if self.findings.len() == LIMIT
                && self
                    .findings
                    .last_key_value()
                    .is_some_and(|(k, _)| *k < key)
            {
                return;
            }
            self.findings.insert(
                key,
                Finding {
                    address: key.address(),
                    reason,
                    difference: delta.filter(|d| d.is_finite()),
                },
            );
            if self.findings.len() > LIMIT {
                self.findings.pop_last();
            }
        }
    }
}

pub(super) fn compare(t: &Template, run: &Run, reference: &Book) -> Result<Audit> {
    let sections = &run.result.sections;
    ensure!(
        sections.len() == report::sections().len() + 30
            && run.evaluated_cells.len() == run.result.evaluated
            && run.result.template_sha256 == t.sha256,
        "Vollständige statische Berechnung erforderlich / Calcolo statico completo richiesto"
    );
    audit(&t.book, &run.evaluated_cells, sections, reference)
}

pub(super) fn control(t: &Template, fields: &Fields, reference: &Book, weather: Option<&climate::Profile>) -> Result<Audit> {
    let mut calc = t.evaluate(fields)?;
    climate::apply(t, &mut calc, weather.map(|w| &w.source))?;
    let sections = report::evaluate_sections(&t.book, &mut calc);
    let values = calc.into_results().collect::<Vec<_>>();
    audit(&t.book, &values, &sections, reference)
}

fn audit(
    book: &Book,
    values: &[(Key, Value)],
    sections: &[Section],
    reference: &impl stored::Stored,
) -> Result<Audit> {
    let mut total = Counts::default();
    let mut mapping = vec![];
    let mut from_reference = vec![None; reference.sheet_count()];
    let mut rows = vec![];
    for (i, sheet) in book.sheets().iter().enumerate() {
        let expected = sections
            .iter()
            .find(|s| s.sheet == *sheet)
            .map(|s| s.formulas);
        let complete_helper = report::HELPER_SHEETS.contains(&sheet.as_str());
        let id = reference.find(sheet);
        if expected.is_some() || complete_helper {
            let other = id.with_context(|| format!("Blatt fehlt / Foglio mancante · {sheet}"))?;
            from_reference[other as usize] = Some(i as u16);
        }
        mapping.push(id);
        rows.push(Row {
            sheet: Sheet {
                sheet: sheet.clone(),
                expected,
                complete_helper,
                counts: Counts::default(),
                examples: vec![],
            },
            findings: BTreeMap::new(),
        });
    }
    let mut evaluated = std::collections::HashSet::with_capacity(values.len());
    for &(k, ref local) in values {
        let idx = k.sheet as usize;
        evaluated.insert(k);
        let stored = mapping[idx].and_then(|sheet| reference.result(Key { sheet, ..k }));
        let state = match classify(local, stored.as_ref()) {
            State::Problem(Reason::MissingFormula) if !book.is_expression(k) => {
                State::Problem(Reason::MissingSpill)
            }
            other => other,
        };
        let delta = if state == State::Problem(Reason::Value) {
            local
                .number()
                .zip(stored.as_ref().and_then(Value::number))
                .map(|(x, y)| x - y)
        } else {
            None
        };
        rows[idx].record(&mut total, k, state, delta);
    }
    // Require every local expression even when the reference is missing the
    // same cell. Dynamic spill ranges are calculated, never taken from cache.
    ensure!(
        book.expression_keys().all(|k| {
            let s = &rows[k.sheet as usize].sheet;
            (s.expected.is_none() && !s.complete_helper) || evaluated.contains(&k)
        }),
        "Nicht ausgewertete Formel / Formula non calcolata"
    );
    // Include unexpected formula addresses on complete helpers as well.
    for cell in reference.formulas() {
        if let Some(sheet) = from_reference[cell.sheet as usize] {
            let k = Key { sheet, ..cell };
            if !evaluated.contains(&k) {
                rows[sheet as usize].record(
                    &mut total,
                    k,
                    State::Problem(if reference.spill_member(cell) {
                        Reason::AdditionalSpill
                    } else {
                        Reason::AdditionalFormula
                    }),
                    None,
                );
            }
        }
    }
    let sheets = rows
        .into_iter()
        .filter(|r| {
            r.sheet.expected.is_some() || r.sheet.complete_helper || r.sheet.counts.evaluated > 0
        })
        .map(|mut row| {
            row.sheet.examples = row.findings.into_values().collect();
            row.sheet
        })
        .collect::<Vec<_>>();
    ensure!(
        sheets.iter().filter(|s| s.expected.is_some()).count() == sections.len()
            && sheets
                .iter()
                .all(|s| s.expected.is_none_or(|n| n == s.counts.evaluated)),
        "Zellumfang unvollständig / Copertura delle celle incompleta"
    );
    if sections.len() == report::sections().len() + 30 {
        ensure!(
            sheets
                .iter()
                .filter(|s| s.complete_helper && s.counts.evaluated > 0)
                .count()
                == report::HELPER_SHEETS.len(),
            "Hilfsblätter unvollständig / Fogli ausiliari incompleti"
        );
    }
    Ok(Audit {
        schema: SCHEMA.to_owned(),
        absolute: ABSOLUTE,
        relative: RELATIVE,
        total,
        sheets,
    })
}

pub(in crate::klimahaus::static137) fn write(dir: &Path, a: &Audit) -> Result<()> {
    write_comparison(dir, a, "Δ KIONOV − ProCasaClima")
}
pub(in crate::klimahaus::static137) fn write_comparison(
    dir: &Path,
    a: &Audit,
    delta_header: &str,
) -> Result<()> {
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    let mut findings = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    // Preserve the v1 column order. Show the spill subsets only where a
    // calculated range and a stored range actually differ.
    let spills = a.total.missing_spill > 0 || a.total.additional_spill > 0;
    let mut headers = vec![
        "Blatt / Foglio",
        "Umfang / Ambito",
        "Formeln / Formule",
        "Berechnet / Calcolate",
        "Gleiche Werte / Valori uguali",
        "Zahlen / Numeri",
        "Davon gerundet / Di cui arrotondati",
        "Texte / Testi",
        "Wahrheitswerte / Valori logici",
        "Leer / Vuote",
        "Gleiche Fehler / Errori uguali",
        "Abweichungen / Differenze",
        "Wert oder Typ / Valore o tipo",
        "Fehlende Formeln / Formule mancanti",
        "Fehlende Ergebnisse / Risultati mancanti",
        "Zusätzliche Formeln / Formule aggiuntive",
        "Rechenfehler / Errori di calcolo",
    ];
    if spills {
        headers[13] = "Fehlende Positionen / Posizioni mancanti";
        headers[15] = "Zusätzliche Positionen / Posizioni aggiuntive";
        headers.extend([
            "Davon fehlende Matrixwerte / Di cui valori di matrice mancanti",
            "Davon zusätzliche Matrixwerte / Di cui valori di matrice aggiuntivi",
        ]);
    }
    list.write_record(headers)?;
    findings.write_record([
        "Blatt / Foglio",
        "Zelle / Cella",
        "Hinweis",
        "Nota",
        delta_header,
    ])?;
    for sheet in &a.sheets {
        let c = &sheet.counts;
        let mut name = sheet.sheet.clone();
        if name.trim_start().starts_with(['=', '+', '-', '@']) {
            name.insert(0, '\'');
        }
        let mut row = vec![
            name.clone(),
            if sheet.expected.is_some() {
                "Statik / Statica"
            } else if sheet.complete_helper {
                "Hilfsblatt / Foglio ausiliario"
            } else {
                "Bezug / Riferimento"
            }
            .into(),
            sheet
                .expected
                .or_else(|| sheet.complete_helper.then_some(c.evaluated))
                .map(|n| n.to_string())
                .unwrap_or_default(),
            c.evaluated.to_string(),
            c.values().to_string(),
            c.numbers.to_string(),
            c.rounded.to_string(),
            c.texts.to_string(),
            c.booleans.to_string(),
            c.blank.to_string(),
            c.same_errors.to_string(),
            c.differences().to_string(),
            c.changed.to_string(),
            c.missing_formula.to_string(),
            c.missing_cache.to_string(),
            c.additional_formula.to_string(),
            c.engine_errors.to_string(),
        ];
        if spills {
            row.extend([c.missing_spill.to_string(), c.additional_spill.to_string()]);
        }
        list.write_record(row)?;
        for example in &sheet.examples {
            findings.write_record([
                name.as_str(),
                &example.address,
                example.reason.label(Lang::De),
                example.reason.label(Lang::It),
                &example
                    .difference
                    .map(|d| d.to_string().replace('.', ","))
                    .unwrap_or_default(),
            ])?;
        }
    }
    for (name, writer) in [
        ("Zellvergleich.csv", list),
        ("Zellabweichungen.csv", findings),
    ] {
        let mut bytes = vec![0xef, 0xbb, 0xbf];
        bytes.extend(writer.into_inner()?);
        store::write(&dir.join(name), &bytes)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests;
