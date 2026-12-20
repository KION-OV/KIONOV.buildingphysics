//! Explain the two investment blocks. B546 is an error in the launcher
//! layout but a real investment value in the Excel export.
use super::*;
use kionov_rechenblatt::Fault;
use roundtrip::{Field, State};

const ENTRIES: [(&str, &str); 5] = [
    ("Daten-Dati!D21", "Costi-Benefici!B25"),
    ("Investition-Investimento!E158", "Costi-Benefici!B543"),
    ("Investition-Investimento!F158", "Costi-Benefici!B544"),
    ("Investition-Investimento!G158", "Costi-Benefici!B545"),
    ("Investition-Investimento!I158", "Costi-Benefici!B66"),
];

/// A narrow observation about the input format, never a repair instruction.
#[derive(Serialize, Debug)]
#[serde(tag = "finding", rename_all = "snake_case")]
pub enum CostBlock {
    MissingRate {
        market_rate: f64,
        field: &'static str,
        error_cell: &'static str,
        verified: [(&'static str, &'static str); 5],
    },
    ShiftedInvestment {
        row: usize,
        first: usize,
    },
    ExcelLabels {
        from: usize,
        to: usize,
        xlsx: &'static str,
        xlsm: &'static str,
    },
}
fn lost(f: &Field) -> bool {
    f.state == State::Different
        && f.received.error.is_none()
        && matches!(f.received.value, Some(Input::Blank))
}
fn rate_gap(fields: &[Field]) -> Option<f64> {
    let find = |id: &str| fields.iter().find(|f| f.xlsm == id);
    let rate = find(proof::RATE)?;
    if !lost(rate) || rate.xlsx.is_some() || rate.sent.is_some() || rate.export_status.is_some() {
        return None;
    }
    let Some(Input::Number(n)) = &rate.original.value else {
        return None;
    };
    if !(*n * 100.).is_finite() || rate.original.error.is_some() {
        return None;
    }
    for (source, addr) in ENTRIES {
        let f = find(source)?;
        let sent = f.sent.as_ref()?;
        let typed = match &f.original.value {
            Some(Input::Number(n)) => n.is_finite() && !source.ends_with("!E158"),
            Some(Input::Text(v)) => source.ends_with("!E158") && !v.trim().is_empty(),
            _ => false,
        };
        if !lost(f)
            || f.xlsx.as_deref() != Some(addr)
            || f.export_status != Some(Status::Equal)
            || f.original.error.is_some()
            || sent.error.is_some()
            || !typed
            || sent.value != f.original.value
        {
            return None;
        }
    }
    Some(*n)
}

// A changed amount on its own does not identify a shifted record.
// Require a verified text/amount/quantity triplet and two consecutive
// disagreements that match the *next* exported value exactly.
fn shifted_investment(fields: &[Field]) -> Option<CostBlock> {
    let verified = |f: &Field| {
        let sent = f.sent.as_ref()?;
        let (sheet, addr) = Layout::Launcher.destination(&f.xlsm)?;
        if sheet != layout::COSTS
            || f.xlsx.as_deref()? != format!("{sheet}!{addr}")
            || f.export_status != Some(Status::Equal)
            || f.original.error.is_some()
            || f.received.error.is_some()
            || sent.error.is_some()
            || f.original.value != sent.value
        {
            return None;
        }
        let index = addr.strip_prefix('B')?.parse::<usize>().ok()?;
        Some(index)
    };
    let slots = fields
        .iter()
        .filter(|f| f.xlsm.starts_with(economics::INVEST))
        .filter_map(|f| verified(f).map(|i| (i, f)))
        .collect::<BTreeMap<_, _>>();
    slots.iter().rev().find_map(|(&first, &text)| {
        let row: usize = text
            .xlsm
            .strip_prefix(economics::INVEST)?
            .strip_prefix("!E")?
            .parse()
            .ok()?;
        let amount = slots.get(&(first + 1))?;
        let quantity = slots.get(&(first + 2))?;
        if amount.xlsm != format!("{}!F{row}", economics::INVEST)
            || quantity.xlsm != format!("{}!G{row}", economics::INVEST)
            || !matches!(&text.original.value, Some(Input::Text(v)) if !v.trim().is_empty())
            || !matches!(amount.original.value, Some(Input::Number(v)) if v.is_finite())
            || !matches!(quantity.original.value, Some(Input::Number(v)) if v.is_finite())
            || text.state != State::Different
            || amount.state != State::Different
            || text.received.value != amount.original.value
            || amount.received.value != quantity.original.value
            || amount.original.value == quantity.original.value
        {
            return None;
        }
        Some(CostBlock::ShiftedInvestment { row, first })
    })
}

pub(super) fn examine(
    layout: Layout,
    export: &Book,
    receiver: &Book,
    trip: Option<&roundtrip::Audit>,
) -> Option<CostBlock> {
    let sample = trip?;
    let code = |addr: &str| {
        let k = export.key(layout::COSTS, addr).ok()?;
        (!export.is_formula(k)).then(|| export.stored(k))
    };
    match layout {
        Layout::Launcher => {
            if code("B546") != Some(Value::Error(Fault::Na)) {
                return None;
            }
            if let Some(shift) = shifted_investment(&sample.fields) {
                return Some(shift);
            }
            let market_rate = rate_gap(&sample.fields)?;
            Some(CostBlock::MissingRate {
                market_rate,
                field: proof::RATE,
                error_cell: "Costi-Benefici!B546",
                verified: ENTRIES,
            })
        }
        Layout::Excel => {
            // The full label sequence is checked in Layout::detect.
            if receiver.sheet_id(layout::INVEST_LABEL).is_some()
                || receiver.sheet_id(economics::INVEST).is_none()
            {
                return None;
            }
            Some(CostBlock::ExcelLabels {
                from: 27,
                to: 546,
                xlsx: layout::INVEST_LABEL,
                xlsm: economics::INVEST,
            })
        }
    }
}
impl CostBlock {
    pub fn note(&self, l: Lang) -> String {
        match self {
            Self::MissingRate { market_rate, .. } => {
                let rate = checklist::show(
                    Some(&roundtrip::Cell::new(Value::Number(*market_rate * 100.))),
                    l,
                );
                match l {
                    Lang::De => format!(
                        "Der Marktzins in Daten-Dati!D22 beträgt im Original {rate} %. Nach dem Import ist das Feld leer. Die Nutzungsdauer aus I158 steht in Costi-Benefici!B66. B543 bis B545 enthalten E158 bis G158. Für den Fehler #N/A in B546 ist keine Eingabe belegt. Die XLSX unverändert lassen."
                    ),
                    Lang::It => format!(
                        "Il tasso di mercato in Daten-Dati!D22 è del {rate} % nel file originale. Dopo l’importazione il campo è vuoto. La vita utile di I158 si trova in Costi-Benefici!B66. Da B543 a B545 si trovano i dati da E158 a G158. Nessun dato è associato con certezza all’errore #N/A in B546. Lasciare invariato il file XLSX."
                    ),
                }
            }
            Self::ShiftedInvestment { row, first } => {
                let (amount, quantity) = (first + 1, first + 2);
                match l {
                    Lang::De => format!(
                        "Investitionen verschoben. E{row} enthält den Betrag aus Costi-Benefici!B{amount} statt der Bezeichnung aus B{first}. F{row} enthält die Menge aus B{quantity}. Kosten verwerfen und das Original in Excel mit ESPORTA und IMPORTA in ein neues Projekt übertragen."
                    ),
                    Lang::It => format!(
                        "Investimenti sfalsati. E{row} contiene l’importo di Costi-Benefici!B{amount} al posto della descrizione di B{first}. F{row} contiene la quantità di B{quantity}. Scartare i costi e trasferire l’originale in un nuovo progetto con ESPORTA e IMPORTA in Excel."
                    ),
                }
            }
            Self::ExcelLabels { xlsx, xlsm, .. } => match l {
                Lang::De => format!(
                    "Excel nennt das Blatt „{xlsm}“ im Export „{xlsx}“. In Costi-Benefici steht der Marktzins D22 in B26. Die 520 Investitionsfelder folgen in B27 bis B546. Für den Rückimport dieser Datei IMPORTA in Excel verwenden."
                ),
                Lang::It => format!(
                    "Nell’esportazione Excel il foglio «{xlsm}» è indicato come «{xlsx}». In Costi-Benefici il tasso di mercato D22 si trova in B26. I 520 campi per gli investimenti vanno da B27 a B546. Per reimportare questo file usare IMPORTA in Excel."
                ),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use roundtrip::Cell;
    fn data() -> Vec<Field> {
        std::iter::once((proof::RATE, ""))
            .chain(ENTRIES)
            .enumerate()
            .map(|(i, (key, addr))| {
                let v = if i == 0 {
                    Value::Number(0.039)
                } else if key.ends_with("!E158") {
                    Value::from("Anschluss")
                } else {
                    Value::Number(i as f64)
                };
                Field {
                    xlsm: key.to_owned(),
                    xlsx: (i > 0).then(|| addr.to_owned()),
                    original: Cell::new(v.clone()),
                    sent: (i > 0).then(|| Cell::new(v)),
                    type_label: None,
                    received: Cell::new(Value::Empty),
                    state: State::Different,
                    export_status: (i > 0).then_some(Status::Equal),
                }
            })
            .collect()
    }
    #[test]
    fn recognize_a_shift_only_with_two_independent_matches() {
        let mut fields = data();
        fields[2].received = fields[3].original.clone();
        fields[3].received = fields[4].original.clone();
        let case = shifted_investment(&fields).unwrap();
        assert!(matches!(
            case,
            CostBlock::ShiftedInvestment {
                row: 158,
                first: 543
            }
        ));
        for lang in [Lang::De, Lang::It] {
            let note = case.note(lang);
            for s in ["E158", "F158", "B543", "B544", "B545", "ESPORTA", "IMPORTA"] {
                assert!(note.contains(s));
            }
        }
        for i in 2..=4 {
            let mut sample = data();
            sample[2].received = sample[3].original.clone();
            sample[3].received = sample[4].original.clone();
            sample[i].export_status = Some(Status::Different);
            assert!(shifted_investment(&sample).is_none());
        }
        fields[3].received = Cell::new(Value::Empty);
        assert!(shifted_investment(&fields).is_none());
    }
    #[test]
    fn require_verified_neighbors_and_a_missing_market_rate() {
        let fields = data();
        assert_eq!(rate_gap(&fields), Some(0.039));
        for i in 0..fields.len() {
            let mut test = data();
            test.remove(i);
            assert_eq!(rate_gap(&test), None);
            let mut test = data();
            test[i].xlsx = Some("Costi-Benefici!B546".into());
            assert_eq!(rate_gap(&test), None);
            let mut test = data();
            test[i].received = Cell::new(Value::Number(0.));
            assert_eq!(rate_gap(&test), None);
            let mut test = data();
            test[i].sent = Some(Cell::new(Value::Error(Fault::Na)));
            assert_eq!(rate_gap(&test), None);
        }
        let mut test = data();
        test[0].original = Cell::new(Value::Bool(false));
        assert_eq!(rate_gap(&test), None);
    }
}
