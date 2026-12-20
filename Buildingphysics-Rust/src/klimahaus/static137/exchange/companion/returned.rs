//! Verify an imported XLSM at the receiving workstation. Only the exact
//! export and its own input supplement define the expected calculation.
//! The digest recorded for the unavailable original is never evidence.
use super::*;
use matching::{Binding, Counts, Pair, State};
mod output;
#[cfg(test)]
mod tests;

#[derive(Serialize)]
pub struct Change {
    pub xlsm: String,
    pub xlsx: Option<String>,
    pub provider: Option<Provider>,
    pub expected: Cell,
    pub imported: Cell,
    pub state: State,
}

#[derive(Serialize)]
pub struct ResultRow {
    #[serde(flatten)]
    pub reading: Reading,
    pub imported: Cell,
    pub stored: Cell,
    pub state: State,
    pub cache: State,
    pub delta: Option<f64>,
}

#[derive(Serialize)]
pub struct Review {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather: Option<climate::Audit>,
    pub schema: &'static str,
    pub version: &'static str,
    pub layout: Layout,
    pub project: String,
    pub binding: Binding,
    pub imported_sha256: String,
    pub original_checked: bool,
    pub approved: bool,
    pub within_tolerance: bool,
    pub stored_within_tolerance: bool,
    pub absolute: f64,
    pub relative: f64,
    pub export_errors: BTreeMap<String, String>,
    pub expected_height: Elevation,
    pub imported_height: Elevation,
    pub inputs: Counts,
    pub fields: Vec<Change>,
    pub metrics: Counts,
    pub cached_metrics: Counts,
    pub results: Vec<ResultRow>,
    pub formulas: cells::Audit,
    pub cached_formulas: cells::Audit,
}

fn inputs(
    t: &Template,
    restored: &Reconstruction,
    layout: Layout,
    book: &Book,
) -> Result<(Counts, Vec<Change>)> {
    let source: BTreeMap<_, _> = restored
        .source
        .iter()
        .map(|p| (p.xlsm.as_str(), p))
        .collect();
    let mut changes = Vec::new();
    let mut counts = Counts::default();
    let mut n = 0;
    for k in t.book.inputs().filter(|k| t.allowed_input(*k)) {
        n += 1;
        let name = t.book.label(k);
        let at = book.key(&t.book.sheets()[k.sheet as usize], &k.address())?;
        ensure!(
            !book.is_formula(at),
            "Formel im Eingabefeld / Formula in un dato · {name}"
        );
        let expected = restored
            .fields
            .get(&name)
            .map(Input::value)
            .unwrap_or_else(|| t.book.stored(k));
        let imported = book.stored(at);
        let state = State::compare(&expected, &imported);
        counts.add(state);
        if matches!(state, State::Different | State::WithinTolerance) {
            let item = source.get(name.as_str());
            let xlsx = item
                .and_then(|v| v.xlsx.clone())
                .or_else(|| layout.destination(&name).map(|(s, a)| format!("{s}!{a}")));
            changes.push(Change {
                xlsm: name,
                xlsx,
                provider: item.map(|i| i.origin),
                expected: Cell::new(expected),
                imported: Cell::new(imported),
                state,
            });
        }
    }
    ensure!(n == restored.allowed && n > 0, "Eingaben / Dati");
    changes.sort_by(|a, b| {
        (a.state != State::Different, &a.xlsm).cmp(&(b.state != State::Different, &b.xlsm))
    });
    Ok((counts, changes))
}

fn rebuild(
    t: &Template,
    restored: &Reconstruction,
    expected_count: usize,
) -> Result<(cells::SavedResults, Vec<Reading>)> {
    let mut calc = restored.evaluate(t)?;
    let metrics = readings(t, &mut calc)?;
    let sections = report::evaluate_sections(&t.book, &mut calc);
    ensure!(
        sections.len() == report::sections().len() + 30
            && calc.first_failure().is_none()
            && sections.iter().all(|s| s.engine_errors == 0)
            && calc.calculated() == expected_count,
        "XLSX · Berechnung unvollständig / Calcolo incompleto"
    );
    let values = calc.into_results().collect();
    Ok((cells::SavedResults::from_run(&t.book, values)?, metrics))
}

fn results(
    t: &Template,
    saved: &cells::SavedResults,
    rows: Vec<Reading>,
    book: &Book,
    calc: &mut Calculation<'_>,
) -> Result<Vec<ResultRow>> {
    rows.into_iter()
        .map(|reading| {
            let name = &reading.xlsm;
            let (sheet, cell) = name.rsplit_once('!').context("XLSM")?;
            let k = book.key(sheet, cell)?;
            ensure!(
                book.is_formula(k),
                "Ergebnisformel fehlt / Formula mancante · {name}"
            );
            let a = saved
                .value(t.key(name)?)
                .with_context(|| format!("XLSX · {name}"))?;
            let b = calc.value(k);
            let c = book.stored(k);
            Ok(ResultRow {
                state: State::compare(a, &b),
                cache: State::compare(&b, &c),
                delta: a
                    .number()
                    .zip(b.number())
                    .map(|(x, y)| y - x)
                    .filter(|v| v.is_finite()),
                reading,
                imported: Cell::new(b),
                stored: Cell::new(c),
            })
        })
        .collect()
}

fn elevation(results: &[ResultRow], expected: bool, offset: Value) -> Elevation {
    let reference = results
        .iter()
        .find(|r| r.reading.id == "height")
        .map(|r| {
            if expected {
                &r.reading.calculated
            } else {
                &r.imported
            }
        })
        .and_then(|v| v.value.as_ref())
        .and_then(Input::number);
    Elevation::new(reference, offset.number())
}

pub fn check(
    t: &Template,
    xlsx: &Path,
    companion: &Path,
    imported: &Path,
    displayed: Option<&Binding>,
    out: &Path,
    l: Lang,
) -> Result<Review> {
    ensure!(
        !out.try_exists()? && std::fs::symlink_metadata(out).is_err(),
        "Neuer Ordner / Nuova cartella"
    );
    let Pair {
        project,
        layout,
        export_errors,
        binding,
        restored,
        formulas: expected_count,
    } = Pair::read(t, xlsx, companion, displayed)?;
    let (book, imported_sha256) = imported::load_project(t, imported, &project)?;
    ensure!(
        imported_sha256 != binding.original_sha256,
        "Der Import ist mit dem hinterlegten Original identisch / Importazione identica all’originale indicato"
    );
    ensure!(
        structure::Audit::compare(t, &book).matches(),
        "XLSM · Abweichende Formelstruktur / Struttura delle formule diversa"
    );
    let (inputs, fields) = inputs(t, &restored, layout, &book)?;
    let weather = climate::compare_hours(t, &restored.fields, restored.weather.as_ref(), &book)?;
    let station_matches = weather.as_ref().is_none_or(climate::Audit::matches);
    let (saved, rows) = rebuild(t, &restored, expected_count)?;
    let mut calc = book.calculation();
    let results = results(t, &saved, rows, &book, &mut calc)?;
    let metrics = Counts::of(results.iter().map(|v| v.state));
    let cached_metrics = Counts::of(results.iter().map(|v| v.cache));
    let key = format!("{OBJECT}!G18");
    let k = t.input(&key)?;
    let expected_height = elevation(
        &results,
        true,
        restored
            .fields
            .get(&key)
            .map(Input::value)
            .unwrap_or_else(|| t.book.stored(k)),
    );
    let imported_height = elevation(&results, false, book.stored(book.key(OBJECT, "G18")?));
    let (formulas, cache) = saved.compare(&book, calc, true)?;
    let cached_formulas = cache.context("XLSM")?;
    for audit in [&formulas, &cached_formulas] {
        ensure!(
            audit.total.evaluated == expected_count && audit.total.engine_errors == 0,
            "Import · Berechnung unvollständig / Calcolo incompleto"
        );
    }
    ensure!(
        binding.unchanged(t, xlsx, companion)? && store::file_hash(imported)? == imported_sha256,
        "Quelle geändert / Origine modificata"
    );
    let r = Review {
        weather,
        schema: "kionov.klimahaus.paired-import/1",
        version: VERSION,
        layout,
        project,
        binding,
        imported_sha256,
        approved: false,
        original_checked: false,
        within_tolerance: station_matches && inputs.different == 0 && metrics.different == 0 && formulas.matches(),
        stored_within_tolerance: station_matches && cached_metrics.different == 0 && cached_formulas.matches(),
        absolute: matching::ABSOLUTE,
        relative: matching::RELATIVE,
        export_errors,
        expected_height,
        imported_height,
        inputs,
        fields,
        metrics,
        cached_metrics,
        results,
        formulas,
        cached_formulas,
    };
    r.write(out, l)?;
    Ok(r)
}
