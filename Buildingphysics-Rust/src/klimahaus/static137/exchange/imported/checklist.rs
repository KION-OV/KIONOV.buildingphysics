//! Model shared by the human-readable sheet and the machine-readable list.
//! Each entry describes an observation, never a request to write to Excel.
use super::{
    roundtrip::{Audit, Cell, Field, State, preview::Source, targeted::Kind},
    *,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    Preview(Source),
    Single(Kind),
    Inspect,
    ExportOnly,
}
impl Group {
    fn rank(self) -> u8 {
        match self {
            Self::Preview(Source::Transfer) => 0,
            Self::Preview(Source::MarketRate) => 1,
            Self::Preview(Source::Area | Source::XlsxArea) => 2,
            Self::Preview(Source::RenewableFactor) => 3,
            Self::Preview(Source::EfficientDistrict) => 4,
            Self::Preview(Source::PublicUse | Source::XlsxPublicUse) => 5,
            Self::Single(Kind::Types) => 6,
            Self::Single(Kind::Auxiliary) => 7,
            Self::Inspect => 8,
            Self::ExportOnly => 9,
        }
    }
    pub(crate) fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Preview(s) => s.label(l),
            Self::Single(s) => s.label(l),
            Self::Inspect => l.t("Einzeln prüfen", "Da verificare singolarmente"),
            Self::ExportOnly => l.t(
                "Nur im Export abweichend",
                "Differenze solo nel file esportato",
            ),
        }
    }
    pub(crate) fn stage(self, l: Lang) -> &'static str {
        match self {
            Self::Preview(_) => l.t("Ergänzungsprobe", "Prova di integrazione"),
            Self::Single(_) => l.t("Einzelprobe", "Prova mirata"),
            Self::Inspect => l.t("Ohne gezielte Probe", "Senza prova mirata"),
            Self::ExportOnly => l.t("Projektwert unverändert", "Valore del progetto invariato"),
        }
    }
}

pub(crate) struct Entry<'a> {
    pub group: Group,
    pub field: &'a Field,
}

fn order(at: &str) -> (&str, u32, usize, &str) {
    let (sheet, cell) = at.rsplit_once('!').unwrap_or(("", at));
    let col = cell.trim_end_matches(|c: char| c.is_ascii_digit());
    (
        sheet,
        cell[col.len()..].parse().unwrap_or(u32::MAX),
        col.len(),
        col,
    )
}

pub(crate) fn entries(a: &Audit) -> Vec<Entry<'_>> {
    let mut groups = BTreeMap::new();
    if let Some(p) = &a.preview {
        for change in &p.changes {
            groups.insert(change.xlsm.as_str(), Group::Preview(change.source));
        }
    }
    if let Some(t) = &a.targeted {
        for step in &t.steps {
            for at in &step.addresses {
                groups.insert(at.as_str(), Group::Single(step.kind));
            }
        }
    }
    let mut result = a
        .fields
        .iter()
        .filter_map(|field| {
            let group = if field.state == State::Different {
                groups
                    .get(field.xlsm.as_str())
                    .copied()
                    .unwrap_or(Group::Inspect)
            } else if field.export_status.is_some_and(Status::changed) {
                Group::ExportOnly
            } else {
                return None;
            };
            Some(Entry { group, field })
        })
        .collect::<Vec<_>>();
    result.sort_by(|x, y| {
        x.group
            .rank()
            .cmp(&y.group.rank())
            .then_with(|| order(&x.field.xlsm).cmp(&order(&y.field.xlsm)))
            .then_with(|| x.field.xlsm.cmp(&y.field.xlsm))
    });
    result
}

/// Blank, explicit zero, false, a missing XLSX address and an error are
/// different observations. Keep the underlying decimal precision intact.
pub(crate) fn show(cell: Option<&Cell>, l: Lang) -> String {
    let Some(c) = cell else {
        return l.t("nicht zugeordnet", "non associato").into();
    };
    if let Some(e) = &c.error {
        return e.clone();
    }
    match &c.value {
        None | Some(Input::Blank) => l.t("leer", "vuoto").into(),
        Some(Input::Text(v)) if v.is_empty() => l.t("leerer Text", "testo vuoto").into(),
        Some(Input::Text(v)) => format!("«{v}»"),
        Some(Input::Number(n)) => n.to_string().replace('.', ","),
        Some(Input::Flag(true)) => l.t("WAHR", "VERO").into(),
        Some(Input::Flag(false)) => l.t("FALSCH", "FALSO").into(),
    }
}

/// Localize only documented result codes, never free text or CSV source data.
pub(crate) fn result_code(id: &str, value: &str, l: Lang) -> Option<&'static str> {
    match (id, value) {
        ("pv_verification" | "summer" | "nature_state" | "water_gain", "Soddisfatto") => {
            Some(l.t("erfüllt", "soddisfatta"))
        }
        ("pv_verification" | "summer" | "nature_state" | "water_gain", "Non soddisfatto") => {
            Some(l.t("nicht erfüllt", "non soddisfatta"))
        }
        ("pv_verification", "Nessun requisito") => {
            Some(l.t("keine Anforderung", "nessun requisito"))
        }
        ("dlh_action", "Nuovo edificio") => Some(l.t("Neubau", "Nuovo edificio")),
        ("dlh_action", "Ristrutturazione importante (>25% della superficie dell'involucro)") => {
            Some(l.t(
                "Größere Renovierung (>25 % der Hüllfläche)",
                "Ristrutturazione importante (>25% della superficie dell’involucro)",
            ))
        }
        ("dlh_system", "Rinnovamento degli impianti") => {
            Some(l.t("Erneuerung der Anlagen", "Rinnovamento degli impianti"))
        }
        ("dlh_solar" | "dlh_exception" | "dlh_primary" | "dlh_solar_exception", "Si" | "Sì") => {
            Some(l.t("Ja", "Sì"))
        }
        ("dlh_solar" | "dlh_exception" | "dlh_primary" | "dlh_solar_exception", "No") => {
            Some(l.t("Nein", "No"))
        }
        _ => None,
    }
}

pub(crate) fn money(v: Option<f64>, l: Lang) -> String {
    let Some(v) = v else { return "–".to_owned() };
    let cell = Cell::new(v.into());
    let amount = numbers(&cell, &cell, "€", l)
        .map(|pair| pair.0)
        .unwrap_or_else(|| l.num(v, 2));
    format!("{amount} €")
}

/// Paired display values for the results table in the app and PDF.
/// Never turn a small non-zero into zero or round away a difference.
pub(crate) fn numbers(a: &Cell, b: &Cell, unit: &str, l: Lang) -> Option<(String, String)> {
    let (Some(Input::Number(x)), Some(Input::Number(y))) = (&a.value, &b.value) else {
        return None;
    };
    if a.error.is_some() || b.error.is_some() || !x.is_finite() || !y.is_finite() {
        return None;
    }
    let money = matches!(unit, "€" | "€/a");
    let digits = if money || unit.starts_with("kWh") || unit.starts_with("kg/") {
        2
    } else {
        4
    };
    let compact = |v: f64| {
        if v != 0. && v.abs() < 0.5 * 10f64.powi(-(digits as i32)) {
            return v.to_string().replace('.', ",");
        }
        let raw = l.num(v, digits);
        if !money {
            return raw;
        }
        let (whole, rest) = raw.split_once(',').unwrap_or((&raw, ""));
        let mut out = String::new();
        for (i, c) in whole.char_indices() {
            if i > 0 && (whole.len() - i) % 3 == 0 && whole.as_bytes()[i - 1].is_ascii_digit() {
                out.push('.');
            }
            out.push(c);
        }
        format!("{out},{rest}")
    };
    let left = compact(*x);
    let right = compact(*y);
    if x != y && left == right {
        Some((show(Some(a), l), show(Some(b), l)))
    } else {
        Some((left, right))
    }
}

fn typed(cell: Option<&Cell>) -> (&'static str, String) {
    let Some(c) = cell else {
        return ("unmapped", String::new());
    };
    if let Some(e) = &c.error {
        return ("error", csv_value(&Some(Input::Text(e.clone()))));
    };
    match &c.value {
        None | Some(Input::Blank) => ("blank", String::new()),
        Some(Input::Text(_)) => ("text", csv_value(&c.value)),
        Some(Input::Number(_)) => ("number", csv_value(&c.value)),
        Some(Input::Flag(f)) => ("boolean", f.to_string()),
    }
}

pub(crate) fn csv(items: &[Entry<'_>], l: Lang) -> Result<Vec<u8>> {
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    csv.write_record([
        "Nr.",
        l.t("Prüfschritt", "Verifica"),
        l.t("Gruppe", "Gruppo"),
        "XLSM",
        l.t("Originaltyp", "Tipo originale"),
        l.t("Original", "Originale"),
        "XLSX",
        l.t("Exporttyp", "Tipo esportato"),
        "Export",
        l.t("Importtyp", "Tipo importato"),
        "Import",
        l.t("Typ laut Code", "Tipo da codice"),
        l.t("Original und Import", "Originale e importazione"),
    ])?;
    for (i, e) in items.iter().enumerate() {
        let f = e.field;
        let (ot, original) = typed(Some(&f.original));
        let (et, export) = typed(f.sent.as_ref());
        let (it, import) = typed(Some(&f.received));
        let (_, label) = typed(f.type_label.as_ref());
        csv.write_record([
            &(i + 1).to_string(),
            e.group.stage(l),
            e.group.label(l),
            &f.xlsm,
            ot,
            &original,
            f.xlsx.as_deref().unwrap_or(""),
            et,
            &export,
            it,
            &import,
            &label,
            f.state.label(l),
        ])?;
    }
    let mut result = vec![0xef, 0xbb, 0xbf];
    result.extend(csv.into_inner()?);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_shows_cents_without_hiding_a_change() {
        let c = |v| Cell {
            value: Some(Input::Number(v)),
            error: None,
        };
        for l in [Lang::De, Lang::It] {
            let pair = |a, b, u| numbers(&c(a), &c(b), u, l).unwrap();
            assert_eq!(
                pair(123909.86211400712, 15641.518312047503, "€"),
                ("123.909,86".into(), "15.641,52".into())
            );
            assert_eq!(
                pair(-1011.683946, 0., "€/a"),
                ("-1.011,68".into(), "0,00".into())
            );
            assert_eq!(pair(1.001, 1.002, "€"), ("1,001".into(), "1,002".into()));
            assert_eq!(pair(0.001, 0., "€"), ("0,001".into(), "0,00".into()));
            assert_eq!(pair(1., 1.00001, "m²"), ("1".into(), "1,00001".into()));
            assert!(
                numbers(
                    &c(2.),
                    &Cell {
                        value: None,
                        error: Some("#N/A".into())
                    },
                    "€",
                    l
                )
                .is_none()
            );
        }
    }
    #[test]
    fn worksheet_before_row_before_column() {
        assert!(order("a!AA13") < order("a!E121"));
        assert!(order("a!J13") < order("a!K13"));
        assert!(order("a!Z13") < order("a!AA13"));
        assert!(order("a!K121") < order("b!E1"));
    }
    #[test]
    fn values_are_safe_and_preserve_distinct_types() {
        let c = |v| Cell {
            value: Some(v),
            error: None,
        };
        let no = c(Input::Flag(false));
        let zero = c(Input::Number(0.));
        let blank = c(Input::Blank);
        let empty = c(Input::Text(String::new()));
        assert_eq!(typed(None).0, "unmapped");
        assert_eq!(typed(Some(&no)), ("boolean", "false".into()));
        assert_eq!(typed(Some(&zero)), ("number", "0".into()));
        assert_eq!(typed(Some(&blank)).0, "blank");
        assert_eq!(typed(Some(&empty)).0, "text");
        assert_eq!(show(Some(&no), Lang::It), "FALSO");
        assert_eq!(show(Some(&blank), Lang::De), "leer");
        assert_eq!(typed(Some(&c(Input::Text(" =3".into())))).1, "' =3");
    }
}
