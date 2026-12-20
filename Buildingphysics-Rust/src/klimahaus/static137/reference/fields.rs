//! A ProCasaClima data import can leave the display cell for a construction
//! type empty. Explain that specific difference only when both the numeric
//! selector and its label in the local template agree. Preserve the difference
//! and never qualify an imported workbook with these gaps as a clean pin.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    LabelMissing { selector: String, code: u8 },
    ClearedFalse,
    InsertedFalse,
    CellError { error: String },
    InsertedNumber { value: String },
    ProgramState,
    Formula,
    Other,
}
impl Change {
    pub fn label(&self, l: Lang) -> String {
        match self {
            Self::LabelMissing { selector, code } => format!(
                "{} · {selector} = {code}",
                l.t("Typtext fehlt", "Testo tipo assente")
            ),
            Self::ClearedFalse => l.t("Falsch → leer", "Falso → vuoto").into(),
            Self::InsertedFalse => l.t("Leer → falsch", "Vuoto → falso").into(),
            Self::CellError { error } => format!("{} · {error}", l.t("Fehlerwert", "Errore")),
            Self::InsertedNumber { value } => {
                format!("{} → {}", l.t("Leer", "Vuoto"), value.replace('.', ","))
            }
            Self::ProgramState => l
                .t("Programmfeld geändert", "Campo software modificato")
                .into(),
            Self::Formula => l.t("Formel im Eingabefeld", "Formula in campo dati").into(),
            Self::Other => l
                .t("Eingabe außerhalb des Plans", "Dato fuori dal piano")
                .into(),
        }
    }
    pub fn caption(&self) -> bool {
        matches!(self, Self::LabelMissing { .. })
    }
    pub(super) fn extra(state: bool, formula: bool, default: &Value, stored: &Value) -> Self {
        if formula {
            Self::Formula
        } else if state {
            Self::ProgramState
        } else {
            match (default, stored) {
                (Value::Bool(false), Value::Empty) => Self::ClearedFalse,
                (Value::Empty, Value::Bool(false)) => Self::InsertedFalse,
                (_, Value::Error(e)) => Self::CellError {
                    error: e.to_string(),
                },
                (Value::Empty, Value::Number(n)) => Self::InsertedNumber {
                    value: n.to_string(),
                },
                _ => Self::Other,
            }
        }
    }
}
pub(super) fn missing_label(
    name: &str,
    expected: &Input,
    stored: &Value,
    fields: &Fields,
    t: &Template,
    reference: &Book,
) -> Result<Option<Change>> {
    let Some(part) = name.strip_suffix("!P6") else {
        return Ok(None);
    };
    if !part
        .parse::<usize>()
        .is_ok_and(|n| (1..=30).contains(&n) && n.to_string() == part)
        || !stored.is_empty()
        || !matches!(expected, Input::Text(v) if !v.is_empty())
    {
        return Ok(None);
    }
    let selector = format!("{part}!AG6");
    let Some(code) = fields.get(&selector).and_then(Input::number) else {
        return Ok(None);
    };
    let index = reference.key(part, "AG6")?;
    if reference.is_formula(index)
        || reference.stored(index) != Value::Number(code)
        || !(1. ..=50.).contains(&code)
        || code.fract() != 0.
    {
        return Ok(None);
    }
    let code = code as u8;
    let key = t
        .book
        .key("Faktoren, Tabellen", &format!("B{}", 29 + code))?;
    let mut calc = t.book.calculation();
    if calc.value(key) != expected.value() {
        return Ok(None);
    }
    Ok(Some(Change::LabelMissing { selector, code }))
}

pub(super) fn export(dir: &Path, report: &Comparison) -> Result<()> {
    if report.input_changes.is_empty() {
        return Ok(());
    }
    let mut out = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    out.write_record([
        "Zelle / Cella",
        "Hinweis",
        "Nota",
        "Typnummer / Codice",
        "Typfeld / Campo",
    ])?;
    for (name, change) in &report.input_changes {
        let (code, key) = if let Change::LabelMissing { code, selector } = change {
            (code.to_string(), selector.as_str())
        } else {
            (String::new(), "")
        };
        out.write_record([
            name.as_str(),
            &change.label(Lang::De),
            &change.label(Lang::It),
            &code,
            key,
        ])?;
    }
    let mut data = vec![0xef, 0xbb, 0xbf];
    data.extend(out.into_inner()?);
    store::write(&dir.join("Eingabeabweichungen.csv"), &data)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_and_blank_are_different() {
        use Value::{Bool, Empty};
        assert_eq!(
            Change::extra(false, false, &Bool(false), &Empty),
            Change::ClearedFalse
        );
        assert_eq!(
            Change::extra(false, false, &Empty, &Bool(false)),
            Change::InsertedFalse
        );
        assert_eq!(
            Change::extra(false, false, &Bool(true), &Empty),
            Change::Other
        );
        assert_eq!(
            Change::extra(true, false, &Bool(false), &Empty),
            Change::ProgramState
        );
        assert_eq!(
            Change::extra(true, true, &Bool(false), &Empty),
            Change::Formula
        );
    }
}
