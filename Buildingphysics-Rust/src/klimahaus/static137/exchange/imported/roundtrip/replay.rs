//! Control calculation in an isolated calculation on the returned workbook.
//! Reapply original editable values only to diagnose whether the remaining
//! differences explain the results. This is never an Excel write plan.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Fill,
    Replace,
    Clear,
    ClearError,
    Blocked,
}
impl Operation {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Fill => l.t("Leerfeld belegt", "Campo vuoto compilato"),
            Self::Replace => l.t("Wert ersetzt", "Dato sostituito"),
            Self::Clear => l.t("Wert auf leer gesetzt", "Dato rimosso"),
            Self::ClearError => l.t("Fehler auf leer gesetzt", "Errore rimosso"),
            Self::Blocked => l.t("Separat prüfen", "Verificare separatamente"),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    Construction,
    Window,
    Heating,
    Electric,
    Ground,
    Costs,
    Solar,
    Other,
}
impl Section {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Construction => l.t("Bauteiltyp", "Tipo di struttura"),
            Self::Window => l.t("Fenster", "Finestre"),
            Self::Heating => l.t("Heizung", "Riscaldamento"),
            Self::Electric => l.t("Hilfsenergie", "Energia ausiliaria"),
            Self::Ground => l.t("Erdreich im Detail", "Terreno in dettaglio"),
            Self::Costs => l.t("Wirtschaftlichkeit", "Analisi economica"),
            Self::Solar => l.t("Solaranlage", "Impianti solari"),
            Self::Other => l.t("Weitere Eingaben", "Altri dati"),
        }
    }
    pub(in super::super) fn classify(f: &Field) -> Self {
        if layout::economic(&f.xlsm) {
            return Self::Costs;
        }
        if f.type_label.is_some() {
            return Self::Construction;
        }
        match f.xlsm.split_once('!').map(|(sheet, _)| sheet) {
            Some("Fenster-finestre") => Self::Window,
            Some("Heizanlagen - Riscaldamento") => Self::Heating,
            Some("Elektr Ener - Ausil elettrici") => Self::Electric,
            Some("calc boden-terr(det)") => Self::Ground,
            Some(SOLAR) => Self::Solar,
            _ => Self::Other,
        }
    }
}
#[derive(Serialize)]
pub struct Adjustment {
    pub xlsm: String,
    #[serde(skip)]
    pub(super) index: usize,
    pub section: Section,
    pub operation: Operation,
    pub in_preview: bool,
}
impl Adjustment {
    pub fn field<'a>(&self, fields: &'a [Field]) -> Option<&'a Field> {
        fields.get(self.index).filter(|f| f.xlsm == self.xlsm)
    }
}
#[derive(Serialize)]
pub struct Replay {
    pub schema: &'static str,
    pub adjustments: Vec<Adjustment>,
    pub outside_preview: usize,
    pub filled: usize,
    pub replaced: usize,
    pub cleared: usize,
    pub cleared_errors: usize,
    pub blocked: Vec<String>,
    pub equal: usize,
    pub different: usize,
    pub errors: usize,
    pub empty: usize,
    pub readings: Vec<preview::Reading>,
    pub written: bool,
    pub approved: bool,
}
fn classify(from: &Cell, to: &Cell) -> Operation {
    let Some(value) = to.value.as_ref() else {
        return Operation::Blocked;
    };
    if to.error.is_some() || value.check().is_err() {
        return Operation::Blocked;
    }
    if matches!(value, Input::Blank) {
        if from.error.is_some() {
            Operation::ClearError
        } else {
            Operation::Clear
        }
    } else if matches!(from.value, Some(Input::Blank)) && from.error.is_none() {
        Operation::Fill
    } else {
        Operation::Replace
    }
}

pub(super) fn derive(
    t: &Template,
    book: &Book,
    fields: &[Field],
    original: &[Measure],
    preview: Option<&preview::Preview>,
) -> Option<Replay> {
    if !fields.iter().any(|f| f.state == State::Different) {
        return None;
    }
    let mut trial = BTreeSet::new();
    if let Some(p) = preview {
        for c in &p.changes {
            if p.stages.iter().any(|s| s.source == c.source) {
                trial.insert(c.xlsm.as_str());
            }
        }
    }
    let mut calc = book.calculation();
    let mut adjustments = vec![];
    let mut blocked = vec![];
    for (index, f) in fields
        .iter()
        .enumerate()
        .filter(|(_, f)| f.state == State::Different)
    {
        let mut operation = classify(&f.received, &f.original);
        let k = f
            .xlsm
            .rsplit_once('!')
            .and_then(|(sheet, cell)| book.key(sheet, cell).ok());
        if operation == Operation::Blocked
            || t.input(&f.xlsm).is_err()
            || !k.is_some_and(|k| {
                book.editable(k)
                    && !book.is_formula(k)
                    && f.original
                        .value
                        .as_ref()
                        .is_some_and(|value| calc.set(k, value.value()).is_ok())
            })
        {
            blocked.push(f.xlsm.clone());
            operation = Operation::Blocked;
        }
        adjustments.push(Adjustment {
            index,
            xlsm: f.xlsm.clone(),
            operation,
            section: Section::classify(f),
            in_preview: trial.contains(f.xlsm.as_str()),
        });
    }
    // A partial reset is not a control calculation with the original inputs.
    let readings = if blocked.is_empty() {
        match preview::readings(book, &mut calc, original) {
            Ok(v) => v,
            Err(cell) => {
                blocked.push(cell);
                vec![]
            }
        }
    } else {
        vec![]
    };
    let number = |s| readings.iter().filter(|v| v.state == s).count();
    let count = |op| adjustments.iter().filter(|a| a.operation == op).count();
    Some(Replay {
        schema: "kionov.klimahaus.original-input-check/1",
        outside_preview: adjustments.iter().filter(|v| !v.in_preview).count(),
        filled: count(Operation::Fill),
        replaced: count(Operation::Replace),
        cleared: count(Operation::Clear),
        cleared_errors: count(Operation::ClearError),
        blocked,
        adjustments,
        equal: number(State::Equal),
        different: number(State::Different),
        errors: number(State::Error),
        empty: number(State::Empty),
        readings,
        written: false,
        approved: false,
    })
}

impl Replay {
    pub(super) fn write(&self, dir: &Path, fields: &[Field], rows: &[ResultRow]) -> Result<()> {
        let csv = || {
            csv::WriterBuilder::new()
                .delimiter(b';')
                .from_writer(vec![0xef, 0xbb, 0xbf])
        };
        let mut adjusted = csv();
        adjusted.write_record([
            "XLSM",
            "XLSX",
            "Bereich",
            "Settore",
            "Nur Kontrolle",
            "Solo controllo",
            "In Probe / Nella prova",
            "Import",
            "Original / Originale",
        ])?;
        for c in &self.adjustments {
            let f = c.field(fields).context("Projektfeld / Dato")?;
            adjusted.write_record([
                &c.xlsm[..],
                f.xlsx.as_deref().unwrap_or_default(),
                c.section.label(Lang::De),
                c.section.label(Lang::It),
                c.operation.label(Lang::De),
                c.operation.label(Lang::It),
                if c.in_preview {
                    "ja / sì"
                } else {
                    "nein / no"
                },
                &f.received.csv(),
                &f.original.csv(),
            ])?;
        }
        store::write(&dir.join("Kontrolleingaben.csv"), &adjusted.into_inner()?)?;
        if !self.blocked.is_empty() {
            return Ok(());
        }
        ensure!(rows.len() == self.readings.len(), "Kontrolle / Controllo");
        let mut results = csv();
        results.write_record([
            "ID",
            "XLSM",
            "Kennwert",
            "Indicatore",
            "Einheit / Unità",
            "Original / Originale",
            "Import",
            "Kontrollrechnung / Controllo",
            "Vergleich mit Original",
            "Confronto con originale",
        ])?;
        for (r, value) in rows.iter().zip(&self.readings) {
            ensure!(r.id == value.id, "Kontrolle / Controllo");
            results.write_record([
                &r.id[..],
                &r.xlsm,
                &r.label(Lang::De),
                &r.label(Lang::It),
                r.unit,
                &r.original.calculated.csv(),
                &r.received.calculated.csv(),
                &value.value.csv(),
                value.state.label(Lang::De),
                value.state.label(Lang::It),
            ])?;
        }
        store::write(&dir.join("Kontrollrechnung.csv"), &results.into_inner()?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kionov_rechenblatt::Fault;
    #[test]
    fn only_a_physical_blank_is_an_empty_input() {
        let cell = Cell::new;
        let blank = cell(Value::Empty);
        let zero = cell(0.0.into());
        let no = cell(Value::Bool(false));
        let error = cell(Value::Error(Fault::Na));
        assert_eq!(classify(&blank, &no), Operation::Fill);
        assert_eq!(classify(&zero, &no), Operation::Replace);
        assert_eq!(classify(&no, &blank), Operation::Clear);
        assert_eq!(classify(&cell("".into()), &no), Operation::Replace);
        assert_eq!(classify(&error, &blank), Operation::ClearError);
        assert_eq!(classify(&blank, &error), Operation::Blocked);
        assert_eq!(classify(&blank, &cell("=1".into())), Operation::Blocked);
    }
}
