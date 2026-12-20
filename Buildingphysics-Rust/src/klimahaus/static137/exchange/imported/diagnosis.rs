//! Evidence around the file-name error seen in the 17-sheet transfer.
//! The transfer does not identify a source address within DB. Do not assign
//! a value, infer the user's Office language, or suppress the export error.
use super::*;
use kionov_rechenblatt::Fault;

#[derive(Serialize)]
pub struct FileNameCheck {
    pub export_cell: &'static str,
    pub source_sheet: &'static str,
    pub info_type: &'static str,
    pub original_formula_error: bool,
    pub imported_formula_error: bool,
    pub template_constant_error: bool,
}

fn stored(book: &Book, sheet: &str, cell: &str) -> Option<Value> {
    let k = book.key(sheet, cell).ok()?;
    (!book.is_formula(k)).then(|| book.stored(k))
}

pub(super) fn query_fails(book: &Book) -> bool {
    let Ok(k) = book.key("DB", "A1") else {
        return false;
    };
    book.matches_formula(k, r#"CELL("nomefile")"#) && book.stored(k) == Value::Error(Fault::Value)
}

pub(super) fn examine(
    layout: Layout,
    export: &Book,
    original: Option<bool>,
    imported: &Book,
    template: &Book,
) -> Option<FileNameCheck> {
    if layout != Layout::Excel
        || original != Some(true)
        || !query_fails(imported)
        || stored(template, "DB", "B1") != Some(Value::Error(Fault::Value))
        || stored(export, DATA, "B402") != Some(Value::Error(Fault::Value))
        || !["A402", "A403", "A404"]
            .into_iter()
            .all(|cell| stored(export, DATA, cell) == Some(Value::from("DB")))
        || !["B403", "B404"].into_iter().all(|cell| {
            matches!(
            stored(export,DATA,cell),Some(Value::Number(n)) if n.is_finite() && n>0.)
        })
    {
        return None;
    }
    Some(FileNameCheck {
        export_cell: "Daten!B402",
        source_sheet: "DB",
        info_type: "nomefile",
        original_formula_error: true,
        imported_formula_error: true,
        template_constant_error: true,
    })
}

impl FileNameCheck {
    pub fn note(&self, l: Lang) -> &'static str {
        l.t(
            "Daten!B402 gehört zum Block DB. In beiden XLSM liefert DB!A1 bei der Dateinamenabfrage mit „nomefile“ den Fehler #VALUE!. Die Excel-Sprache prüfen. Bereits die Vorlage enthält in DB!B1 denselben Fehler als festen Wert. Aus welcher Zelle der Export ihn übernimmt, ist offen.",
            "Daten!B402 appartiene al blocco DB. In entrambi i file XLSM la richiesta del nome del file con «nomefile» in DB!A1 restituisce #VALUE!. Verificare la lingua di Excel. Nel modello DB!B1 contiene già lo stesso errore come valore fisso. Non è nota la cella di origine nell’esportazione."
        )
    }
}
