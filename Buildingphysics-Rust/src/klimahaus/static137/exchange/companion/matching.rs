//! Match the saved study to an untouched XLSX and its input supplement.
//! Neither side uses the other side's inputs or cached formula results.
use super::*;
pub mod control;
pub(super) mod output;
#[cfg(test)]
mod tests;

pub(super) const ABSOLUTE: f64 = 1e-8;
pub(super) const RELATIVE: f64 = 1e-10;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Binding {
    pub template_sha256: String,
    pub original_sha256: String,
    pub export_sha256: String,
    pub companion_sha256: String,
    pub inputs_sha256: String,
}

impl From<&Report> for Binding {
    fn from(r: &Report) -> Self {
        Self {
            template_sha256: r.template_sha256.clone(),
            original_sha256: r.original_sha256.clone(),
            export_sha256: r.export_sha256.clone(),
            companion_sha256: r.companion_sha256.clone(),
            inputs_sha256: r.inputs_sha256.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Exact,
    WithinTolerance,
    Different,
    Empty,
    SameError,
}

impl State {
    pub(super) fn compare(study: &Value, paired: &Value) -> Self {
        if !study.same(paired, ABSOLUTE, RELATIVE) {
            return Self::Different;
        }
        match study {
            Value::Error(_) => Self::SameError,
            Value::Empty => Self::Empty,
            Value::Text(s) if s.is_empty() => Self::Empty,
            Value::Number(_) if study != paired => Self::WithinTolerance,
            _ => Self::Exact,
        }
    }
}

#[derive(Serialize, Default)]
pub struct Counts {
    pub exact: usize,
    pub within_tolerance: usize,
    pub different: usize,
    pub empty: usize,
    pub same_error: usize,
}

impl Counts {
    fn from_rows(rows: &[Row]) -> Self {
        Self::of(rows.iter().map(|r| r.state))
    }
    pub(super) fn of(iter: impl Iterator<Item = State>) -> Self {
        let mut totals = Self::default();
        for state in iter {
            totals.add(state)
        }
        totals
    }
    pub(super) fn add(&mut self, state: State) {
        match state {
            State::Exact => self.exact += 1,
            State::WithinTolerance => self.within_tolerance += 1,
            State::Different => self.different += 1,
            State::Empty => self.empty += 1,
            State::SameError => self.same_error += 1,
        }
    }
    pub fn total(&self) -> usize {
        self.exact + self.within_tolerance + self.different + self.empty + self.same_error
    }
}

#[derive(Serialize)]
pub struct Row {
    pub xlsm: String,
    pub study: Cell,
    pub paired: Cell,
    pub state: State,
    pub delta: Option<f64>,
    pub study_origin: Option<String>,
    pub paired_origin: Option<Provider>,
    pub xlsx: Option<String>,
    pub result_id: Option<String>,
    pub de: String,
    pub it: String,
    pub unit: &'static str,
}

impl Row {
    fn new(name: &str, a: Value, b: Value) -> Self {
        Self {
            xlsm: name.into(),
            state: State::compare(&a, &b),
            delta: a.number().zip(b.number()).map(|(x, y)| y - x),
            study: Cell::new(a),
            paired: Cell::new(b),
            study_origin: None,
            paired_origin: None,
            xlsx: None,
            result_id: None,
            de: String::new(),
            it: String::new(),
            unit: "",
        }
    }
}

#[derive(Serialize)]
pub struct Review {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub study_weather: Option<climate::Profile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paired_weather: Option<climate::Profile>,
    pub schema: &'static str,
    pub version: &'static str,
    pub layout: Layout,
    pub project: String,
    pub study_name: String,
    pub variant: String,
    pub study_sha256: String,
    pub model_sha256: String,
    pub study_inputs_sha256: String,
    pub binding: Binding,
    pub study_fields: usize,
    pub paired_fields: usize,
    pub study_annual_complete: bool,
    pub study_elevation: Elevation,
    pub paired_elevation: Elevation,
    pub study_issues: Vec<String>,
    pub study_has_link: bool,
    pub approved: bool,
    pub within_tolerance: bool,
    pub absolute: f64,
    pub relative: f64,
    pub export_errors: BTreeMap<String, String>,
    pub inputs: Counts,
    pub metrics: Counts,
    pub fields: Vec<Row>,
    pub results: Vec<Row>,
    pub formulas: cells::Audit,
    pub controls: Vec<control::Trial>,
}

fn select<'a>(p: &'a Project, title: &str) -> Result<&'a Case> {
    let id = format!("{GENERAL}!E13");
    let mut candidates = p.cases.iter().filter(|c| {
        let settings = Settings::for_case(p, c);
        match settings.fields.get(&id) {
            Some(Input::Text(v)) => v == title,
            Some(_) => false,
            None => building::default_title(p, c, settings.example) == title,
        }
    });
    let selected = candidates
        .next()
        .with_context(|| format!("Keine Variante für E13 / Nessuna variante per E13 · {title}"))?;
    ensure!(
        candidates.next().is_none(),
        "Mehrere Varianten für E13 / Più varianti per E13 · {title}"
    );
    Ok(selected)
}

fn inputs(t: &Template, plan: &Plan, restored: &Reconstruction) -> Result<Vec<Row>> {
    // A missing override means the template's actual literal, never a
    // guessed zero. Include overrides that exist on just one side.
    let names: BTreeSet<_> = plan.fields.keys().chain(restored.fields.keys()).collect();
    let source: BTreeMap<_, _> = restored.source.iter().map(|r| (&r.xlsm, r)).collect();
    names
        .into_iter()
        .map(|name| {
            let k = t.input(name)?;
            let effective = |fields: &Fields| {
                fields
                    .get(name)
                    .map(Input::value)
                    .unwrap_or_else(|| t.book.stored(k))
            };
            let mut row = Row::new(name, effective(&plan.fields), effective(&restored.fields));
            row.study_origin = plan.origins.get(name).cloned();
            if let Some(p) = source.get(name) {
                row.paired_origin = Some(p.origin);
                row.xlsx = p.xlsx.clone();
                row.de = p.label(Lang::De).to_owned();
                row.it = p.label(Lang::It).to_owned();
            }
            Ok(row)
        })
        .collect()
}

fn results(
    t: &Template,
    model: &cells::SavedResults,
    calc: &mut Calculation<'_>,
) -> Result<Vec<Row>> {
    readings(t, calc)?
        .into_iter()
        .map(|m| {
            let k = t.key(&m.xlsm)?;
            let av = model
                .value(k)
                .with_context(|| format!("Studie / Studio · {}", m.xlsm))?;
            let mut row = Row::new(&m.xlsm, av.clone(), calc.value(k));
            row.result_id = Some(m.id);
            row.de = m.de;
            row.it = m.it;
            row.unit = m.unit;
            Ok(row)
        })
        .collect()
}

fn read_study(path: &Path) -> Result<(Study, String)> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("kionovbp")),
        ".kionovbp"
    );
    let raw = store::read(path, 512)?;
    let study = Study::from_envelope(&raw)?;
    Ok((study, store::hash(&raw)))
}

impl Binding {
    pub(super) fn unchanged(&self, t: &Template, xlsx: &Path, companion: &Path) -> Result<bool> {
        Ok(store::file_hash(&t.path)? == self.template_sha256
            && store::file_hash(xlsx)? == self.export_sha256
            && store::file_hash(companion)? == self.companion_sha256)
    }
}

pub(super) struct Pair {
    pub project: String,
    pub layout: Layout,
    pub export_errors: BTreeMap<String, String>,
    pub binding: Binding,
    pub restored: Reconstruction,
    pub formulas: usize,
}
impl Pair {
    pub(super) fn read(
        t: &Template,
        xlsx: &Path,
        companion: &Path,
        displayed: Option<&Binding>,
    ) -> Result<Self> {
        let export = open_xlsx(xlsx)?;
        let export_errors = export_errors(&export)?;
        let (raw, file, restored) = load_pair(t, &export, companion)?;
        let binding = Binding {
            template_sha256: t.sha256.clone(),
            original_sha256: file.original_sha256,
            export_sha256: export.sha256,
            companion_sha256: store::hash(&raw),
            inputs_sha256: file.inputs_sha256,
        };
        ensure!(
            displayed.is_none_or(|d| *d == binding),
            "Dateien seit der Nachrechnung geändert / File modificati dopo il ricalcolo"
        );

        Ok(Self {
            project: export.project,
            layout: export.layout,
            export_errors,
            binding,
            restored,
            formulas: file.formulas,
        })
    }
}

pub fn check(
    t: &Template,
    study_path: &Path,
    xlsx: &Path,
    companion: &Path,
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
    let (study, study_sha256) = read_study(study_path)?;
    let p = &study.project;
    let c = select(p, &project)?;
    let settings = Settings::for_case(p, c);
    let run = calculate(t, p, c, &settings, true)?;
    let r = run.result;
    ensure!(
        run.plan.fields.get(&format!("{GENERAL}!E13")) == Some(&Input::Text(project.clone())),
        "Studie / Studio · E13"
    );
    ensure!(
        r.evaluated == run.evaluated_cells.len()
            && r.template_sha256 == t.sha256
            && r.sections.len() == sections().len() + 30
            && r.sections.iter().all(|s| s.engine_errors == 0)
            && run
                .evaluated_cells
                .iter()
                .all(|(_, v)| !matches!(v,Value::Error(e) if e.engine())),
        "Berechnung der Studie unvollständig / Calcolo dello studio incompleto"
    );

    let fields = inputs(t, &run.plan, &restored)?;
    let model = cells::SavedResults::from_run(&t.book, run.evaluated_cells)?;
    let mut calc = restored.evaluate(t)?;
    let results = results(t, &model, &mut calc)?;
    let address = format!("{OBJECT}!G18");
    let offset = t.input(&address)?;
    let elevation = Elevation::new(
        results
            .iter()
            .find(|r| r.result_id.as_deref() == Some("height"))
            .and_then(|r| r.paired.value.as_ref())
            .and_then(Input::number),
        restored
            .fields
            .get(&address)
            .map(Input::value)
            .unwrap_or_else(|| t.book.stored(offset))
            .number(),
    );
    let (formulas, _) = model.compare(&t.book, calc, false)?;
    ensure!(
        formulas.total.evaluated == expected_count && formulas.total.engine_errors == 0,
        "Formelumfang / Copertura delle formule"
    );
    let controls = control::check(
        t,
        &run.plan,
        &restored,
        &model,
        &formulas,
        (r.elevation, elevation),
    )?;
    let inputs = Counts::from_rows(&fields);
    let metrics = Counts::from_rows(&results);
    let within_tolerance = inputs.different == 0
        && r.weather == restored.weather
        && metrics.different == 0
        && formulas.matches()
        && formulas.total.evaluated == r.evaluated;
    ensure!(
        store::file_hash(study_path)? == study_sha256 && binding.unchanged(t, xlsx, companion)?,
        "Quelle geändert / Origine modificata"
    );
    let review = Review {
        study_weather: r.weather.clone(),
        paired_weather: restored.weather.clone(),
        schema: "kionov.klimahaus.study-pair/1",
        version: VERSION,
        layout,
        project,
        study_name: p.name.clone(),
        variant: c.name.clone(),
        study_sha256,
        study_annual_complete: r.annual_complete(),
        study_elevation: r.elevation,
        paired_elevation: elevation,
        study_issues: r.issues,
        study_has_link: study.link.is_some(),
        model_sha256: r.model_sha256,
        study_inputs_sha256: r.input_sha256,
        binding,
        study_fields: run.plan.fields.len(),
        paired_fields: restored.fields.len(),
        approved: false,
        within_tolerance,
        absolute: ABSOLUTE,
        relative: RELATIVE,
        export_errors,
        inputs,
        metrics,
        fields,
        results,
        formulas,
        controls,
    };
    review.write(out, l)?;
    Ok(review)
}
