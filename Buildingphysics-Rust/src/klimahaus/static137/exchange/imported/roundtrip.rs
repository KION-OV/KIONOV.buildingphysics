//! Read both XLSM projects in sequence. Retain the inputs, the selected
//! readings and saved cell results. Cached results are observations only,
//! never arguments to a calculation or a proxy for an Excel rebuild.
use super::*;
use crate::klimahaus::static137::reference::cells;
mod coverage;
pub use coverage::Coverage;
pub mod preview;
pub mod replay;
pub mod targeted;
mod trace;
pub use trace::InputChanges;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Equal,
    Different,
    Empty,
    Error,
}
impl State {
    fn compare(a: &Value, b: &Value) -> Self {
        if !matches_value(a, b) {
            return Self::Different;
        }
        match a {
            Value::Error(_) => Self::Error,
            Value::Empty => Self::Empty,
            Value::Text(s) if s.is_empty() => Self::Empty,
            _ => Self::Equal,
        }
    }
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Equal => l.t("gleich", "uguale"),
            Self::Different => l.t("abweichend", "diverso"),
            Self::Empty => l.t("beide leer", "entrambi vuoti"),
            Self::Error => l.t("gleicher Fehler", "stesso errore"),
        }
    }
}
fn matches_value(a: &Value, b: &Value) -> bool {
    a.same(b, 1e-8, 1e-10)
}

#[derive(Clone, Debug, Serialize)]
pub struct Cell {
    pub value: Option<Input>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
impl Cell {
    pub(in crate::klimahaus::static137) fn new(v: Value) -> Self {
        match Input::from_value(v) {
            Ok(x) => Self {
                value: Some(x),
                error: None,
            },
            Err(e) => Self {
                value: None,
                error: Some(e.to_string()),
            },
        }
    }
    fn blank(&self) -> bool {
        self.error.is_none()
            && match &self.value {
                None | Some(Input::Blank) => true,
                Some(Input::Text(v)) => v.is_empty(),
                _ => false,
            }
    }
    fn csv(&self) -> String {
        self.error.clone().unwrap_or_else(|| csv_value(&self.value))
    }
}
#[derive(Serialize)]
pub struct Field {
    pub xlsm: String,
    pub xlsx: Option<String>,
    pub original: Cell,
    pub sent: Option<Cell>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_label: Option<Cell>,
    pub received: Cell,
    pub state: State,
    // If the exported value is blank, distinguish an unchanged template
    // default from a value documented only in one of the source projects.
    pub export_status: Option<Status>,
}
impl Field {
    pub fn attention(&self) -> bool {
        self.state != State::Equal || self.export_status.is_some_and(|s| s.changed())
    }
}
#[derive(Serialize)]
pub struct Reading {
    pub calculated: Cell,
    pub stored: Cell,
    pub cache_matches: Option<bool>,
}
#[derive(Serialize)]
pub struct ResultRow {
    pub id: String,
    pub month: Option<usize>,
    pub xlsm: String,
    pub de: &'static str,
    pub it: &'static str,
    pub unit: &'static str,
    pub state: State,
    pub original: Reading,
    pub received: Reading,
}
impl ResultRow {
    pub fn label(&self, l: Lang) -> String {
        let label = l.t(self.de, self.it);
        match self.month {
            Some(m) => format!("{label} · {m:02}"),
            None => label.into(),
        }
    }
    pub fn attention(&self) -> bool {
        self.state != State::Equal
            || self.original.cache_matches != Some(true)
            || self.received.cache_matches != Some(true)
    }
}
/// Compare the three observations independently. A returned blank has a
/// different meaning from an explicit zero in the project or the export.
#[derive(Serialize, Debug, Default)]
pub struct CostImpact {
    pub original: usize,
    pub original_unmapped: usize,
    pub exported_equal: usize,
    pub exported_different: usize,
    pub missing_in_import: usize,
    pub missing_after_export: usize,
    pub changed_in_import: usize,
    pub added_in_import: usize,
    pub market_rate_unmapped: bool,
    pub original_total: Option<f64>,
    pub imported_total: Option<f64>,
}
impl CostImpact {
    fn compare(fields: &[Field], results: &[ResultRow], layout: Layout) -> Option<Self> {
        let mut a = Self::default();
        for f in fields.iter().filter(|v| layout::economic(&v.xlsm)) {
            if f.original.blank() {
                if !f.received.blank() {
                    a.added_in_import += 1;
                }
                continue;
            }
            a.original += 1;
            if f.xlsx.is_none() {
                a.original_unmapped += 1;
                a.market_rate_unmapped |= layout == Layout::Launcher && f.xlsm == "Daten-Dati!D22";
            } else if f.export_status == Some(Status::Equal) {
                a.exported_equal += 1;
            } else {
                a.exported_different += 1;
            }
            if f.received.blank() {
                a.missing_in_import += 1;
                if f.export_status == Some(Status::Equal) {
                    a.missing_after_export += 1;
                }
            } else if f.state != State::Equal {
                a.changed_in_import += 1;
            }
        }
        if a.original == 0 && a.added_in_import == 0 {
            return None;
        }
        if let Some(r) = results.iter().find(|r| r.id == "global_cost") {
            let numeric = |s: &Cell| match s.value.as_ref() {
                Some(Input::Number(n)) => Some(*n),
                _ => None,
            };
            a.original_total = numeric(&r.original.calculated);
            a.imported_total = numeric(&r.received.calculated);
        }
        Some(a)
    }
    pub fn warning(&self) -> bool {
        self.original_unmapped
            + self.exported_different
            + self.missing_in_import
            + self.changed_in_import
            + self.added_in_import
            > 0
    }
}
#[derive(Serialize)]
pub struct Audit {
    pub cells: Coverage,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather: Option<climate::Audit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targeted: Option<targeted::Trial>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub costs: Option<CostImpact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<preview::Preview>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay: Option<replay::Replay>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pv_area_missing_from_export: Option<f64>,
    pub schema: &'static str,
    pub original_sha256: String,
    pub changed: usize,
    pub input_changes: InputChanges,
    pub export_differences: usize,
    pub fields: Vec<Field>,
    pub equal: usize,
    pub different: usize,
    pub errors: usize,
    pub empty: usize,
    pub cache_differences: usize,
    pub cache_missing: usize,
    pub results: Vec<ResultRow>,
}
struct Measure {
    id: String,
    month: Option<usize>,
    xlsm: String,
    de: &'static str,
    it: &'static str,
    unit: &'static str,
    calculated: Value,
    stored: Value,
}
impl Measure {
    fn reading(self) -> Reading {
        let cache_matches =
            (!self.stored.is_empty()).then(|| matches_value(&self.calculated, &self.stored));
        Reading {
            calculated: Cell::new(self.calculated),
            stored: Cell::new(self.stored),
            cache_matches,
        }
    }
}
pub(super) struct Snapshot {
    pub(super) sha256: String,
    station: Option<climate::Series>,
    inputs: BTreeMap<Key, Value>,
    outputs: Vec<Measure>,
    report: cells::Audit,
    cache: Option<cells::Audit>,
}
impl Snapshot {
    pub(super) fn read(
        t: &Template,
        book: &Book,
        sha256: String,
        saved: &cells::SavedResults,
        received: bool,
    ) -> Result<Self> {
        let mut inputs = BTreeMap::new();
        for k in t.book.inputs().filter(|k| t.allowed_input(*k)) {
            let key = book.key(&t.book.sheets()[k.sheet as usize], &k.address())?;
            ensure!(
                !book.is_formula(key),
                "Formel im Eingabefeld / Formula in un dato · {}",
                book.label(key)
            );
            let value = book.stored(key);
            if !value.is_empty() {
                inputs.insert(k, value);
            }
        }
        let station = if received {
            None
        } else {
            climate::original(t, book)?
        };
        let mut calculation = book.calculation();
        let mut outputs = Vec::with_capacity(metrics().len() + 12 * report::SERIES.len());
        let mut read = |id: String,
                        month: Option<usize>,
                        sheet: &str,
                        addr: &str,
                        de: &'static str,
                        it: &'static str,
                        unit: &'static str|
         -> Result<()> {
            let k = book.key(sheet, addr)?;
            let xlsm = book.label(k);
            ensure!(
                book.is_formula(k),
                "Ergebnisformel fehlt / Formula mancante · {xlsm}"
            );
            let calculated = calculation.value(k);
            if let Some((at, e)) = calculation.first_failure() {
                bail!(
                    "Berechnung unvollständig / Calcolo incompleto · {} · {e}",
                    book.label(*at)
                );
            }
            outputs.push(Measure {
                id,
                month,
                xlsm,
                de,
                it,
                unit,
                calculated,
                stored: book.stored(k),
            });
            Ok(())
        };
        for m in metrics() {
            read(m.id.into(), None, m.sheet, m.cell, m.de, m.it, m.unit)?;
        }
        for month in 1..=12 {
            for s in report::SERIES {
                read(
                    format!("{}-{month}", s.id),
                    Some(month),
                    MONTHLY,
                    &s.address(month),
                    s.de,
                    s.it,
                    "kWh",
                )?;
            }
        }
        let (report, cache) = saved.compare(book, calculation, received)?;
        Ok(Self {
            sha256,
            station,
            inputs,
            outputs,
            report,
            cache,
        })
    }
}
pub(super) fn audit(
    t: &Template,
    export: &Book,
    layout: Layout,
    received: &Book,
    mut before: Snapshot,
    mut after: Snapshot,
    saved: &cells::SavedResults,
) -> Result<Audit> {
    let mut fields = Vec::new();
    let mut labels = t.book.calculation();
    for k in t.book.inputs().filter(|k| t.allowed_input(*k)) {
        let xlsm = t.book.label(k);
        let a = before.inputs.remove(&k).unwrap_or_default();
        let b = after.inputs.remove(&k).unwrap_or_default();
        let (xlsx, sent, decoded) = if let Some((sheet, addr)) = layout.destination(&xlsm) {
            let at = export.key(sheet, &addr)?;
            (Some(export.label(at)), Some(export.stored(at)), None)
        } else if (!a.is_empty() || !b.is_empty())
            && let Some((at, code, description)) = type_label(t, export, &mut labels, &xlsm)?
        {
            (Some(at), Some(code), Some(description))
        } else {
            (None, None, None)
        };
        if sent.is_none() && balcony::factory_pair(t, k, &a, &b) {
            continue;
        }
        if a.is_empty() && b.is_empty() && sent.as_ref().is_none_or(Value::is_empty) {
            continue;
        }
        let state = State::compare(&a, &b);
        let export_status = decoded
            .as_ref()
            .or(sent.as_ref())
            .and_then(|v| classify(v, &a, &t.book.stored(k), false));
        fields.push(Field {
            xlsm,
            xlsx,
            original: Cell::new(a),
            sent: sent.map(Cell::new),
            type_label: decoded.map(Cell::new),
            received: Cell::new(b),
            state,
            export_status,
        });
    }
    fields.sort_by(|a, b| {
        b.attention()
            .cmp(&a.attention())
            .then_with(|| a.xlsm.cmp(&b.xlsm))
    });
    let changed = fields
        .iter()
        .filter(|f| f.state == State::Different)
        .count();
    let export_differences = fields
        .iter()
        .filter(|f| f.export_status.is_some_and(|s| s.changed()))
        .count();
    ensure!(
        before.outputs.len() == after.outputs.len(),
        "Ergebnisse / Risultati"
    );
    let weather = climate::returned(t, before.station.as_ref(), received)?;
    let preview = preview::derive(t, received, layout, &fields, &before.outputs);
    let replay = replay::derive(t, received, &fields, &before.outputs, preview.as_ref());
    let cells = Coverage::check(
        received,
        saved,
        before.report,
        after.report,
        after.cache,
        &fields,
        preview.as_ref(),
        replay.as_ref(),
    )?;
    let targeted = targeted::derive(
        layout,
        received,
        saved,
        &fields,
        &before.outputs,
        preview.as_ref(),
        replay.as_ref(),
    )?;
    let mut results = Vec::with_capacity(before.outputs.len());
    for (a, b) in before.outputs.into_iter().zip(after.outputs) {
        ensure!(
            a.id == b.id && a.xlsm == b.xlsm,
            "Ergebnisse / Risultati · {}",
            a.id
        );
        let state = State::compare(&a.calculated, &b.calculated);
        results.push(ResultRow {
            id: a.id.clone(),
            month: a.month,
            xlsm: a.xlsm.clone(),
            de: a.de,
            it: a.it,
            unit: a.unit,
            state,
            original: a.reading(),
            received: b.reading(),
        });
    }
    let count = |state| results.iter().filter(|r| r.state == state).count();
    let caches = |state| {
        results
            .iter()
            .flat_map(|r| [r.original.cache_matches, r.received.cache_matches])
            .filter(|c| *c == state)
            .count()
    };
    Ok(Audit {
        schema: "kionov.klimahaus.roundtrip/1",
        cells,
        weather,
        targeted,
        preview,
        replay,
        costs: CostImpact::compare(&fields, &results, layout),
        pv_area_missing_from_export: fields
            .iter()
            .find(|f| {
                f.xlsm == format!("{SOLAR}!J40")
                    && f.sent.as_ref().is_some_and(Cell::blank)
                    && f.received.blank()
            })
            .and_then(|f| f.original.value.as_ref()?.number())
            .filter(|a| *a > 0.),
        original_sha256: before.sha256,
        changed,
        input_changes: InputChanges::count(&fields),
        export_differences,
        fields,
        equal: count(State::Equal),
        different: count(State::Different),
        empty: count(State::Empty),
        errors: count(State::Error),
        cache_differences: caches(Some(false)),
        cache_missing: caches(None),
        results,
    })
}
impl Audit {
    pub(super) fn write(&self, dir: &Path) -> Result<()> {
        let csv = || {
            csv::WriterBuilder::new()
                .delimiter(b';')
                .from_writer(vec![0xef, 0xbb, 0xbf])
        };
        let mut fields = csv();
        fields.write_record([
            "XLSM",
            "XLSX",
            "Befund",
            "Esito",
            "Original / Originale",
            "Export",
            "Import",
            "XLSX → Original",
            "XLSX → Originale",
            "Bauteiltyp / Tipo di elemento",
            "Erste feststellbare Abweichung",
            "Prima differenza osservabile",
        ])?;
        for f in &self.fields {
            fields.write_record([
                &f.xlsm[..],
                f.xlsx.as_deref().unwrap_or_default(),
                f.state.label(Lang::De),
                f.state.label(Lang::It),
                &f.original.csv(),
                &f.sent.as_ref().map(Cell::csv).unwrap_or_default(),
                &f.received.csv(),
                f.export_status
                    .map(|s| s.label(Lang::De))
                    .unwrap_or_default(),
                f.export_status
                    .map(|s| s.label(Lang::It))
                    .unwrap_or_default(),
                &f.type_label.as_ref().map(Cell::csv).unwrap_or_default(),
                f.first_difference()
                    .map(|d| d.label(Lang::De))
                    .unwrap_or_default(),
                f.first_difference()
                    .map(|d| d.label(Lang::It))
                    .unwrap_or_default(),
            ])?;
        }
        let mut results = csv();
        results.write_record([
            "ID",
            "XLSM",
            "Kennwert",
            "Indicatore",
            "Einheit / Unità",
            "Befund",
            "Esito",
            "Original / Originale",
            "Import",
            "Gespeichert / Salvato · Original",
            "Gespeichert / Salvato · Import",
            "Cache · Original",
            "Cache · Import",
        ])?;
        let cache = |r: &Reading| match r.cache_matches {
            Some(true) => "OK",
            Some(false) => "Abweichung / Diverso",
            None => "Fehlt / Assente",
        };
        for r in &self.results {
            results.write_record([
                &r.id[..],
                &r.xlsm,
                &r.label(Lang::De),
                &r.label(Lang::It),
                r.unit,
                r.state.label(Lang::De),
                r.state.label(Lang::It),
                &r.original.calculated.csv(),
                &r.received.calculated.csv(),
                &r.original.stored.csv(),
                &r.received.stored.csv(),
                cache(&r.original),
                cache(&r.received),
            ])?;
        }
        store::write(&dir.join("Projektfelder.csv"), &fields.into_inner()?)?;
        store::write(&dir.join("Rechenvergleich.csv"), &results.into_inner()?)?;
        if let Some(p) = &self.preview {
            p.write(dir, &self.results)?;
        }
        if let Some(r) = &self.replay {
            r.write(dir, &self.fields, &self.results)?;
        }
        if let Some(t) = &self.targeted {
            t.write(dir, &self.fields, &self.results)?;
        }
        self.cells.write(dir)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use kionov_rechenblatt::Fault;
    #[test]
    #[ignore = "local 1.3.7 station project, ESPORTA and unmodified IMPORTA"]
    fn import_keeps_the_place_but_can_reset_every_hour() -> Result<()> {
        let t = Template::load(None)?;
        let file = |id: &str| -> Result<PathBuf> {
            Ok(std::env::var_os(format!("KIONOV_KH_WEATHER_{id}"))
                .context("ProCasaClima 1.3.7")?
                .into())
        };
        let report = super::super::compare_with(
            &t,
            Some(&file("ORIGINAL")?),
            &file("EXPORT")?,
            &file("RETURN")?,
        )?;
        let trip = report.roundtrip.context("IMPORTA")?;
        assert_eq!(report.differences, 0);
        let value = serde_json::to_value(&trip)?;
        let site = &value["weather"];
        assert_eq!(site["profile"]["source"]["station"], "Bolzano");
        assert_eq!(site["profile"]["correction_m"], 0.);
        assert_eq!(site["hours"], 8760);
        let reset = std::env::var("KIONOV_KH_WEATHER_PHASE")? == "raw";
        let audit = trip.weather.as_ref().context("Klima / Clima")?;
        assert_eq!(trip.weather_changed(), reset);
        for lang in [Lang::De, Lang::It] {
            let detail = audit.detail(lang);
            assert!(detail.contains("Bolzano") && detail.contains("8.760"));
            assert_eq!(detail.contains("E34:F34"), reset);
        }
        if reset {
            assert_eq!(site["changed"], 8760);
            assert_eq!(site["first_hour"], 1);
            assert!(trip.different > 0);
        } else {
            assert_eq!(site["changed"], 0);
            assert!(site["first_hour"].is_null());
            assert_eq!(trip.different, 0);
        }
        Ok(())
    }

    #[test]
    fn unavailable_values_cannot_inflate_coverage() {
        use Value::{Bool, Empty, Error, Number};
        for v in [Empty, Value::from("")] {
            assert_eq!(State::compare(&v, &v), State::Empty);
        }
        let div = Error(Fault::Div0);
        assert_eq!(State::compare(&div, &div), State::Error);
        assert_eq!(State::compare(&div, &Error(Fault::Na)), State::Different);
        assert_eq!(State::compare(&Number(0.), &Empty), State::Different);
        assert_eq!(State::compare(&Number(0.), &Bool(false)), State::Different);
        assert_eq!(State::compare(&Bool(false), &Bool(false)), State::Equal);
        assert_eq!(
            State::compare(&Number(2.), &Number(2. + 5e-9)),
            State::Equal
        );
        assert_eq!(
            State::compare(&Number(2.), &Number(2. + 5e-7)),
            State::Different
        );
        assert_eq!(Cell::new(Value::from("  =10")).csv(), "'  =10");
        assert_eq!(Cell::new(div).csv(), "#DIV/0!");
    }
    #[test]
    fn cache_does_not_replace_calculated_result() {
        for (stored, state) in [
            (Value::Empty, None),
            (Value::from(1.), Some(false)),
            (Value::from(2.), Some(true)),
        ] {
            let r = Measure {
                id: "demo".into(),
                month: None,
                xlsm: "S!A1".into(),
                de: "",
                it: "",
                unit: "",
                calculated: Value::from(2.),
                stored,
            }
            .reading();
            assert_eq!(r.cache_matches, state);
            assert_eq!(r.calculated.value, Some(Input::Number(2.)));
        }
    }
}
