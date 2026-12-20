//! Two narrowly-scoped trials for Launcher imports. They are evidence about
//! the effects of individual fields, never a request to modify a workbook.
use super::*;

const AUXILIARY: &str = "Elektr Ener - Ausil elettrici!E85";
const SENT_AUXILIARY: &str = "Elektr Ener - Ausil elettrici!C64";

#[derive(Serialize, PartialEq, Eq, Clone, Copy, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Types,
    Auxiliary,
}
impl Kind {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Types => l.t("Bauteiltypen", "Tipi di struttura"),
            Self::Auxiliary => l.t("Hilfsenergie E85", "Energia ausiliaria E85"),
        }
    }
    fn directory(self) -> &'static str {
        match self {
            Self::Types => "Bauteiltypen",
            Self::Auxiliary => "E85",
        }
    }
}

#[derive(Serialize)]
pub struct Step {
    pub kind: Kind,
    /// Only the additional addresses for this stage. All results are cumulative.
    pub addresses: Vec<String>,
    pub cells: cells::Audit,
    pub readings: Vec<preview::Reading>,
    pub different: usize,
}

#[derive(Serialize)]
pub struct Trial {
    pub schema: &'static str,
    pub from_preview: usize,
    pub steps: Vec<Step>,
    pub untouched: usize,
    pub written: bool,
    pub approved: bool,
}

fn empty(cell: &Cell) -> bool {
    cell.error.is_none() && matches!(cell.value, Some(Input::Blank))
}

/// Both projects have to declare the exact same type code as the XLSX.
/// The template must decode that code to the original editable label.
pub(in super::super) fn matching_type(f: &Field, fields: &[Field]) -> bool {
    let Some(part) = f.xlsm.strip_suffix("!P6") else {
        return false;
    };
    if !part
        .parse::<u8>()
        .is_ok_and(|n| (1..=30).contains(&n) && n.to_string() == part)
    {
        return false;
    }
    let Some(Input::Number(code)) = f.sent.as_ref().and_then(|c| c.value.as_ref()) else {
        return false;
    };
    let Some(Input::Text(label)) = f.type_label.as_ref().and_then(|c| c.value.as_ref()) else {
        return false;
    };
    if !empty(&f.received)
        || f.state != State::Different
        || f.xlsx.is_none()
        || f.export_status != Some(Status::Equal)
        || !(1.0..=50.0).contains(code)
        || code.fract() != 0.
        || label.trim().is_empty()
        || !matches!(f.original.value.as_ref(),Some(Input::Text(x)) if x == label)
    {
        return false;
    }
    let selector = format!("{part}!AG6");
    fields.iter().find(|x|x.xlsm==selector).is_some_and(|x|{
        x.xlsx==f.xlsx && x.state==State::Equal && x.export_status==Some(Status::Equal)
        && [&x.original, &x.received].iter().all(|c|matches!(c.value,Some(Input::Number(n)) if n==*code))
        && matches!(x.sent.as_ref().and_then(|c|c.value.as_ref()),Some(Input::Number(n)) if n==code)
    })
}

/// This is a manual review of one observed Launcher insertion. A numeric zero
/// or a false declaration is never equivalent to an originally empty field.
pub(in super::super) fn inserted_auxiliary(f: &Field) -> bool {
    f.xlsm == AUXILIARY
        && f.xlsx.as_deref() == Some(SENT_AUXILIARY)
        && f.state == State::Different
        && f.export_status.is_none()
        && empty(&f.original)
        && f.sent.as_ref().is_some_and(empty)
        && f.received.error.is_none()
        && matches!(f.received.value, Some(Input::Number(3.0)))
}

pub(super) fn derive(
    layout: Layout,
    book: &Book,
    saved: &cells::SavedResults,
    fields: &[Field],
    original: &[Measure],
    probe: Option<&preview::Preview>,
    control: Option<&replay::Replay>,
) -> Result<Option<Trial>> {
    let Some(r) = control else { return Ok(None) };
    if layout != Layout::Launcher || !r.blocked.is_empty() || r.readings.is_empty() {
        return Ok(None);
    }
    let mut active: Vec<(&str, &Input)> = vec![];
    if let Some(p) = probe {
        active.extend(
            p.changes
                .iter()
                .filter(|c| p.stages.iter().any(|s| s.source == c.source))
                .map(|c| (c.xlsm.as_str(), &c.value)),
        );
    }
    let mut trial = Trial {
        schema: "kionov.klimahaus.targeted-trial/1",
        from_preview: active.len(),
        steps: vec![],
        untouched: 0,
        written: false,
        approved: false,
    };
    for kind in [Kind::Types, Kind::Auxiliary] {
        let start = active.len();
        for change in r.adjustments.iter().filter(|a| !a.in_preview) {
            let f = change.field(fields).context("Projektfeld / Dato")?;
            let allowed = match kind {
                Kind::Types => {
                    change.operation == replay::Operation::Fill && matching_type(f, fields)
                }
                Kind::Auxiliary => {
                    change.operation == replay::Operation::Clear && inserted_auxiliary(f)
                }
            };
            if allowed {
                let v = f.original.value.as_ref().context("Original / Originale")?;
                active.push((f.xlsm.as_str(), v));
            }
        }
        if active.len() == start {
            continue;
        }
        let mut calc = book.calculation();
        for (address, value) in &active {
            let (sheet, cell) = address.rsplit_once('!').context("XLSM")?;
            let key = book.key(sheet, cell)?;
            ensure!(
                book.editable(key) && !book.is_formula(key),
                "XLSM · {address}"
            );
            calc.set(key, value.value())?;
        }
        let readings = preview::readings(book, &mut calc, original)
            .map_err(|at| anyhow::anyhow!("XLSM · {at}"))?;
        let (cells, _) = saved.compare(book, calc, false)?;
        trial.steps.push(Step {
            kind,
            addresses: active[start..].iter().map(|(k, _)| k.to_string()).collect(),
            different: readings
                .iter()
                .filter(|r| r.state == State::Different)
                .count(),
            cells,
            readings,
        });
    }
    ensure!(
        active
            .iter()
            .map(|(k, _)| *k)
            .collect::<BTreeSet<_>>()
            .len()
            == active.len(),
        "XLSM"
    );
    trial.untouched = r
        .adjustments
        .len()
        .checked_sub(active.len())
        .context("XLSM")?;
    Ok((!trial.steps.is_empty()).then_some(trial))
}

impl Trial {
    pub(super) fn write(&self, dir: &Path, fields: &[Field], rows: &[ResultRow]) -> Result<()> {
        let csv = || {
            csv::WriterBuilder::new()
                .delimiter(b';')
                .from_writer(vec![0xef, 0xbb, 0xbf])
        };
        let mut inputs = csv();
        inputs.write_record([
            "Schritt",
            "Passaggio",
            "XLSM",
            "XLSX",
            "Import",
            "Probe / Prova",
            "Abweichungen / Differenze",
            "Rechenwerte abweichend / Risultati discordanti",
        ])?;
        let mut results = csv();
        results.write_record([
            "Schritt",
            "Passaggio",
            "ID",
            "XLSM",
            "Einheit / Unità",
            "Original / Originale",
            "Import",
            "Probe / Prova",
            "Vergleich",
            "Confronto",
        ])?;
        for step in &self.steps {
            let folder = dir.join("Zellen").join(step.kind.directory());
            std::fs::create_dir_all(&folder)?;
            cells::write(&folder, &step.cells)?;
            let de = step.kind.label(Lang::De);
            let it = step.kind.label(Lang::It);
            for k in &step.addresses {
                let f = fields.iter().find(|f| f.xlsm == *k).context("XLSM")?;
                inputs.write_record([
                    de,
                    it,
                    &f.xlsm,
                    f.xlsx.as_deref().unwrap_or_default(),
                    &f.received.csv(),
                    &f.original.csv(),
                    &step.cells.total.differences().to_string(),
                    &step.different.to_string(),
                ])?;
            }
            ensure!(step.readings.len() == rows.len(), "XLSM");
            for (reading, row) in step.readings.iter().zip(rows) {
                ensure!(reading.id == row.id, "XLSM");
                results.write_record([
                    de,
                    it,
                    &row.id,
                    &row.xlsm,
                    row.unit,
                    &row.original.calculated.csv(),
                    &row.received.calculated.csv(),
                    &reading.value.csv(),
                    reading.state.label(Lang::De),
                    reading.state.label(Lang::It),
                ])?;
            }
        }
        store::write(&dir.join("Einzelproben.csv"), &inputs.into_inner()?)?;
        store::write(
            &dir.join("Einzelproben-Ergebnisse.csv"),
            &results.into_inner()?,
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field(key: &str, original: Value, sent: Value, import: Value) -> Field {
        Field {
            xlsm: key.to_owned(),
            xlsx: Some("Konstruktionen!C1".into()),
            type_label: None,
            state: State::compare(&original, &import),
            original: Cell::new(original),
            received: Cell::new(import),
            sent: Some(Cell::new(sent)),
            export_status: Some(Status::Equal),
        }
    }
    #[test]
    fn types_need_unchanged_selector_and_exact_decoding() {
        let mut name = field(
            "1!P6",
            Value::Text("Außenwand".into()),
            1.0.into(),
            Value::Empty,
        );
        name.type_label = Some(Cell::new(Value::Text("Außenwand".into())));
        let mut code = field("1!AG6", 1.0.into(), 1.0.into(), 1.0.into());
        let check = |a: &Field, b: &Field| matching_type(a, std::slice::from_ref(b));
        assert!(check(&name, &code));
        code.xlsx = Some("Konstruktionen!C21".into());
        assert!(!check(&name, &code));
        code.xlsx = name.xlsx.clone();
        code.received = Cell::new(2.0.into());
        assert!(!check(&name, &code));
        code.received = Cell::new(1.0.into());
        name.received = Cell::new(Value::Text("Bestand".into()));
        assert!(!check(&name, &code));
        name.received = Cell::new(Value::Empty);
        name.type_label = Some(Cell::new(Value::Text("Anderer Typ".into())));
        assert!(!check(&name, &code));
    }
    #[test]
    fn no_other_default_or_explicit_zero_qualifies() {
        let mut f = field(AUXILIARY, Value::Empty, Value::Empty, 3.0.into());
        f.xlsx = Some(SENT_AUXILIARY.into());
        f.export_status = None;
        assert!(inserted_auxiliary(&f));
        f.original = Cell::new(0.0.into());
        assert!(!inserted_auxiliary(&f));
        f.original = Cell::new(Value::Empty);
        f.sent = Some(Cell::new(0.0.into()));
        assert!(!inserted_auxiliary(&f));
        f.sent = Some(Cell::new(Value::Empty));
        f.received = Cell::new(4.0.into());
        assert!(!inserted_auxiliary(&f));
        f.received = Cell::new(3.0.into());
        f.xlsx = None;
        assert!(!inserted_auxiliary(&f));
    }
}
