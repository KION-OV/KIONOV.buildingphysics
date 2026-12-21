//! Locate the first observable difference for inputs whose two project
//! values differ. This is a comparison of three snapshots, not a causal
//! diagnosis. A missing mapping is distinct from a mapped but blank cell.
use super::{Audit, Field, Lang, ResultRow, State, Status, matches_value};
use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Observed {
    InExport,
    AfterExport,
    Unmapped,
    Template,
    Unknown,
}

impl Observed {
    pub(crate) fn label(self, l: Lang) -> &'static str {
        match self {
            Self::InExport => l.t("bereits in der XLSX", "già nel file XLSX"),
            Self::AfterExport => l.t("erst im Import", "solo dopo l’importazione"),
            Self::Unmapped => l.t("ohne XLSX-Zuordnung", "senza associazione XLSX"),
            Self::Template => l.t("Vorgabe der Vorlage", "valore predefinito"),
            Self::Unknown => l.t("nicht feststellbar", "non identificabile"),
        }
    }
}

impl Field {
    pub(crate) fn first_difference(&self) -> Option<Observed> {
        if self.state != State::Different {
            return None;
        }
        let Some(sent) = self.type_label.as_ref().or(self.sent.as_ref()) else {
            return Some(if self.xlsx.is_none() {
                Observed::Unmapped
            } else {
                Observed::Unknown
            });
        };
        let observed = match self.export_status {
            Some(Status::Unmapped) => Observed::Unmapped,
            _ if self.xlsx.is_none() || self.original.error.is_some() || sent.error.is_some() => {
                Observed::Unknown
            }
            Some(Status::Equal) => Observed::AfterExport,
            // classify() omits the pair when both values are empty.
            // A subsequently inserted zero or false is still observable.
            None if self.original.blank() && sent.blank() => Observed::AfterExport,
            Some(Status::Missing | Status::Different | Status::Inserted) => Observed::InExport,
            Some(Status::Default) => Observed::Template,
            Some(Status::Error | Status::Formula) | None => Observed::Unknown,
        };
        Some(observed)
    }
}

#[derive(Default, Debug, Serialize)]
pub struct InputChanges {
    pub in_export: usize,
    pub after_export: usize,
    pub unmapped: usize,
    pub template: usize,
    pub unknown: usize,
}

impl InputChanges {
    pub(super) fn count(fields: &[Field]) -> Self {
        let mut out = Self::default();
        for change in fields.iter().filter_map(Field::first_difference) {
            match change {
                Observed::InExport => out.in_export += 1,
                Observed::AfterExport => out.after_export += 1,
                Observed::Unmapped => out.unmapped += 1,
                Observed::Template => out.template += 1,
                Observed::Unknown => out.unknown += 1,
            }
        }
        out
    }

    pub(crate) fn summary(&self, l: Lang) -> String {
        [
            (self.in_export, Observed::InExport),
            (self.after_export, Observed::AfterExport),
            (self.unmapped, Observed::Unmapped),
            (self.template, Observed::Template),
            (self.unknown, Observed::Unknown),
        ]
        .into_iter()
        .filter(|(count, _)| *count != 0)
        .map(|(count, change)| format!("{count} {}", change.label(l)))
        .collect::<Vec<_>>()
        .join("   ·   ")
    }
}

// A month, an identical error, a missing Excel cache or a local trial must
// never produce a positive statement about the two stored annual values.
fn same_year(results: &[ResultRow], id: &str) -> bool {
    let mut rows = results.iter().filter(|v| v.id == id && v.month.is_none());
    let Some(row) = rows.next() else { return false };
    if rows.next().is_some()
        || row.state != State::Equal
        || row.original.cache_matches != Some(true)
        || row.received.cache_matches != Some(true)
    {
        return false;
    }
    let stored = |reading: &super::Reading| -> Option<f64> {
        let local = reading.calculated.value.as_ref()?.number()?;
        let excel = reading.stored.value.as_ref()?.number()?;
        (local.is_finite() && excel.is_finite()).then_some(excel)
    };
    match (stored(&row.original), stored(&row.received)) {
        (Some(a), Some(b)) => matches_value(&a.into(), &b.into()),
        _ => false,
    }
}

impl Audit {
    pub fn weather_changed(&self) -> bool {
        self.weather.as_ref().is_some_and(|w| !w.matches())
    }

    /// A matching template pair is serialized without a weather entry.
    /// The round-trip comparison still checked both 8,760-hour series.
    pub(crate) fn weather_summary(&self, l: Lang) -> String {
        match &self.weather {
            Some(w) => w.detail(l),
            None => l.t(
                "Stundenklima · 8.760 Stunden wie in der Vorlage. Keine Stationsdatei geprüft.",
                "Clima orario · 8.760 ore come nel modello. Nessun file di stazione verificato.",
            ).into(),
        }
    }

    pub(crate) fn station_confirmed(&self) -> bool {
        self.weather
            .as_ref()
            .is_some_and(|w| w.profile.is_some() && w.matches())
    }

    pub(crate) fn heat_cool_note(&self, l: Lang) -> Option<&'static str> {
        (same_year(&self.results, "heat") && same_year(&self.results, "cool")).then(|| {
            l.t(
                "Die Jahreswerte für Heizwärme und sensible Kühlung stimmen überein.",
                "I valori annui di riscaldamento e raffrescamento sensibile coincidono.",
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Cell, Measure, Value};
    use super::*;
    use kionov_rechenblatt::Fault;
    fn diff(a: Value, sent: Option<Value>, b: Value) -> Field {
        let export_status = sent
            .as_ref()
            .and_then(|v| super::super::classify(v, &a, &Value::Empty, false));
        Field {
            xlsm: "T!B2".into(),
            xlsx: sent.as_ref().map(|_| "S!A1".to_string()),
            state: State::compare(&a, &b),
            original: Cell::new(a),
            sent: sent.map(Cell::new),
            received: Cell::new(b),
            type_label: None,
            export_status,
        }
    }

    #[test]
    fn only_different_project_fields_enter_the_summary() {
        use Value::{Bool, Empty, Error, Number};
        let mut code = diff("Typ".into(), Some("Typ".into()), Empty);
        code.type_label = code.sent.take();
        code.sent = Some(Cell::new(Number(12.)));
        let mut default = diff(Number(3.), Some(Empty), Number(2.));
        default.export_status = Some(Status::Default);
        let rows = [
            diff(Number(95.), Some(Empty), Empty),
            diff(Number(12.), Some(Number(12.)), Empty),
            diff(Empty, Some(Empty), Number(0.)),
            diff(Empty, Some(Empty), Bool(false)),
            diff(Number(0.039), None, Empty),
            diff(Number(1.), Some(Error(Fault::Na)), Empty),
            diff(Number(1.), Some(Number(2.)), Number(1.)),
            diff(Error(Fault::Na), None, Error(Fault::Na)),
            code,
            default,
        ];
        let totals = InputChanges::count(&rows);
        assert_eq!(
            (
                totals.in_export,
                totals.after_export,
                totals.unmapped,
                totals.template,
                totals.unknown
            ),
            (1, 4, 1, 1, 1)
        );
        assert_eq!(rows[8].first_difference(), Some(Observed::AfterExport));
        assert_eq!(rows[6].first_difference(), None);
        assert!(totals.summary(Lang::De).contains("4 erst im Import"));
        assert!(totals.summary(Lang::It).contains("1 già nel file XLSX"));
        assert!(InputChanges::default().summary(Lang::De).is_empty());
    }

    #[test]
    fn annual_claim_needs_two_matching_saved_numbers() {
        let row = |a: Value, b: Value, saved: Value| {
            let read = |calculated: Value, stored: Value| {
                Measure {
                    id: "heat".into(),
                    month: None,
                    xlsm: "H!J37".into(),
                    de: "",
                    it: "",
                    unit: "kWh/a",
                    calculated,
                    stored,
                }
                .reading()
            };
            ResultRow {
                id: "heat".into(),
                month: None,
                xlsm: "H!J37".into(),
                de: "",
                it: "",
                unit: "kWh/a",
                state: State::compare(&a, &b),
                original: read(a.clone(), a),
                received: read(b, saved),
            }
        };
        use Value::{Empty, Error, Number};
        let ok = || row(Number(4.), Number(4.), Number(4.));
        let mut month = ok();
        month.month = Some(1);
        assert!(!same_year(std::slice::from_ref(&month), "heat"));
        assert!(same_year(&[month, ok()], "heat"));
        assert!(!same_year(&[ok()], "cool"));
        assert!(!same_year(&[ok(), ok()], "heat"));
        assert!(!same_year(&[row(Number(4.), Number(4.), Empty)], "heat"));
        assert!(!same_year(
            &[row(Number(4.), Number(4.), Number(5.))],
            "heat"
        ));
        assert!(!same_year(
            &[row(Number(4.), Number(5.), Number(5.))],
            "heat"
        ));
        for x in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            let mut stored = ok();
            stored.original.stored = Cell::new(Number(x));
            let mut calculated = ok();
            calculated.received.calculated = Cell::new(Number(x));
            assert!(!same_year(&[stored], "heat"));
            assert!(!same_year(&[calculated], "heat"));
        }
        for x in [Empty, Error(Fault::Na), Value::from("4")] {
            assert!(!same_year(&[row(x.clone(), x.clone(), x)], "heat"));
        }
    }
}
