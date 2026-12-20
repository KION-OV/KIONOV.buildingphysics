//! Compare two independently checked round trips. Between variants, subtract
//! A from B. For two imports of one original, show each change separately.
use super::*;
mod sources;
pub use sources::Kind;
use sources::Sources;
mod comparison;
pub use comparison::{Comparison, Effect, ReturnChanges, Side};
mod impact;
pub use impact::Impact;
mod output;
mod present;
mod trial;
pub use present::{priority, reading};
#[cfg(test)]
mod real;

/// Keep the unrounded difference for independent reconciliation. Rounding
/// the two columns first can shift the displayed difference by one cent.
#[derive(Debug, Serialize)]
pub struct Gap {
    pub euros: f64,
    pub cents: i64,
}

impl Gap {
    fn between(a: f64, b: f64) -> Option<Self> {
        let euros = b - a;
        let cents = (euros * 100.).round();
        (cents.abs() < (1_u64 << 53) as f64).then_some(Self {
            euros,
            cents: cents as i64,
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    Unavailable,
    Preserved,
    Reversed,
    Tied,
    TieChanged,
}

/// This describes only the sign of the observed amounts. Even an apparent
/// reversal on incomplete data must remain visible as an import warning.
#[derive(Debug, Serialize)]
pub struct Movement {
    pub original: Option<Gap>,
    pub imported: Option<Gap>,
    pub order: Order,
}

impl Movement {
    fn between(original: Option<Gap>, imported: Option<Gap>) -> Self {
        let order = match (&original, &imported) {
            (Some(a), Some(b)) => match (a.cents.signum(), b.cents.signum()) {
                (0, 0) => Order::Tied,
                (0, _) | (_, 0) => Order::TieChanged,
                (x, y) if x == y => Order::Preserved,
                _ => Order::Reversed,
            },
            _ => Order::Unavailable,
        };
        Self {
            original,
            imported,
            order,
        }
    }
}

fn number(cell: &roundtrip::Cell) -> Option<f64> {
    match cell.value.as_ref()? {
        Input::Number(n) if cell.error.is_none() && n.is_finite() => Some(*n),
        _ => None,
    }
}

#[derive(Default, Debug, Serialize)]
pub struct Values {
    pub original: Option<f64>,
    pub imported: Option<f64>,
}

impl Values {
    fn cost_row(
        rows: &[roundtrip::ResultRow],
        costs_entered: bool,
    ) -> Option<&roundtrip::ResultRow> {
        let mut totals = rows
            .iter()
            .filter(|v| v.id == "global_cost" && v.month.is_none());
        let row = totals.next()?;
        (costs_entered
            && totals.next().is_none()
            && row.unit == "€"
            && row.xlsm == format!("{}!R45", economics::COST))
        .then_some(row)
    }

    fn read(rows: &[roundtrip::ResultRow], costs_entered: bool) -> Self {
        let Some(row) = Self::cost_row(rows, costs_entered) else {
            return Self::default();
        };
        let verified = |r: &roundtrip::Reading| {
            let local = number(&r.calculated)?;
            let saved = number(&r.stored)?;
            (r.cache_matches == Some(true) && (local * 100.).round() == (saved * 100.).round())
                .then_some(saved)
        };
        Self {
            original: verified(&row.original),
            imported: verified(&row.received),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Parameter {
    pub xlsm: String,
    pub a: Values,
    pub b: Values,
}

#[derive(Debug, Serialize)]
pub struct Basis {
    pub parameters: Vec<Parameter>,
}

impl Basis {
    fn compare(a: &[roundtrip::Field], b: &[roundtrip::Field]) -> Self {
        let parameters = economics::BASIS
            .into_iter()
            .map(|n| {
                let xlsm = format!("{}!D{n}", economics::ECON);
                let read = |fields: &[roundtrip::Field]| {
                    let mut matching = fields.iter().filter(|v| v.xlsm == xlsm);
                    let Some(f) = matching.next() else {
                        return Values::default();
                    };
                    if matching.next().is_some() {
                        return Values::default();
                    }
                    let valid = |c| {
                        number(c).filter(|v| {
                            n != 20
                                || economics::PERIODS
                                    .iter()
                                    .any(|years| f64::from(*years) == *v)
                        })
                    };
                    Values {
                        original: valid(&f.original),
                        imported: valid(&f.received),
                    }
                };
                Parameter {
                    a: read(a),
                    b: read(b),
                    xlsm,
                }
            })
            .collect();
        Self { parameters }
    }

    pub fn original_same(&self) -> bool {
        self.parameters
            .iter()
            .all(|p| p.a.original.is_some() && p.a.original == p.b.original)
    }

    pub fn imported_same(&self) -> bool {
        self.parameters
            .iter()
            .all(|p| p.a.imported.is_some() && p.a.imported == p.b.imported)
    }

    pub fn retained(&self) -> bool {
        self.parameters.iter().all(|p| {
            [&p.a, &p.b]
                .into_iter()
                .all(|s| s.original.is_some() && s.original == s.imported)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changed_input_positions_include_a_dropped_zero_and_exclude_missing_blanks() {
        let field = |key: &str, value: Value| roundtrip::Field {
            xlsm: key.to_owned(),
            xlsx: None,
            type_label: None,
            export_status: None,
            state: State::Different,
            original: Cell::new(1.0.into()),
            sent: None,
            received: Cell::new(value),
        };
        let a = [
            field("T!A1", 0.0.into()),
            field("T!A2", Value::Empty),
            field("T!A3", 3.0.into()),
        ];
        let b = [field("T!A3", 4.0.into()), field("T!A4", 0.0.into())];
        assert_eq!(
            ReturnChanges::input_positions(&a, &b),
            ["T!A1", "T!A3", "T!A4"]
        );
        assert!(ReturnChanges::input_positions(&a, &a).is_empty());
    }
    #[test]
    fn two_imports_with_the_same_number_of_changes_can_differ() {
        let both = |n: f64| {
            let mut r = total(0.);
            r.received = observed(n);
            r.state = State::Different;
            r
        };
        let changes = ReturnChanges::between(&[both(1.)], &[both(2.)]).unwrap();
        assert_eq!(changes.calculated, 1);
        assert_eq!(changes.stored, 1);
        let mut stale = both(1.);
        stale.received.stored = Cell {
            value: None,
            error: Some("#NAME?".into()),
        };
        stale.received.cache_matches = Some(false);
        let changes = ReturnChanges::between(&[both(1.)], &[stale]).unwrap();
        assert_eq!(changes.calculated, 0);
        assert_eq!(changes.stored, 1);
        assert!(ReturnChanges::between(&[], &[both(1.)]).is_err());
    }

    #[test]
    fn an_excel_error_is_visible_even_when_local_results_match() {
        let mut r = total(19.);
        r.received.stored = Cell {
            value: None,
            error: Some("#NAME?".into()),
        };
        r.received.cache_matches = Some(false);
        assert!(reading(&r, Lang::De).1.contains("Excel #NAME?"));
    }
    #[test]
    fn two_equal_year_values_do_not_hide_changes_in_pv_costs_or_primary_energy() {
        let changed = |id: &str, unit: &'static str| {
            let mut item = total(0.);
            item.id = id.into();
            item.state = State::Different;
            item.unit = unit;
            item
        };
        let rows = [
            changed("pv_verification", ""),
            changed("primary", "kWh/a"),
            changed("global_primary", "kWh/(m²a)"),
            changed("owner_cost", "€"),
        ];
        let costs = roundtrip::CostImpact {
            original: 109,
            missing_in_import: 109,
            ..Default::default()
        };
        let issues = Impact::inspect(&rows, Some(&costs));
        assert!(issues.pv_changed);
        assert_eq!(issues.cost_results, 1);
        assert_eq!(issues.energy_results, 2);
        let message = issues.headline(Lang::De);
        assert!(message.contains("109") && message.contains("PV") && message.contains("Energie"));
        let message = issues.headline(Lang::It);
        assert!(
            message.contains("109") && message.contains("FV") && message.contains("energetici")
        );
        assert!(
            Impact::inspect(&[total(0.)], None)
                .headline(Lang::It)
                .is_empty()
        );
    }
    #[test]
    fn identity_comes_from_the_files_and_project_titles_not_their_names_on_disk() {
        let a = Sources::new("orig-a", "export-a", "return-a");
        let b = Sources::new("orig-b", "export-b", "return-b");
        assert_eq!(a.pair(&b).unwrap(), Kind::Variants);
        let same_original = Sources::new("orig-a", "export-b", "return-b");
        assert_eq!(a.pair(&same_original).unwrap(), Kind::SameOriginal);
        let same_export = Sources::new("orig-a", "export-a", "return-b");
        assert_eq!(a.pair(&same_export).unwrap(), Kind::SameExport);
        assert!(a.pair(&a).is_err());
        assert!(
            a.pair(&Sources::new("orig-b", "export-a", "return-b"))
                .is_err()
        );
        assert!(
            a.pair(&Sources::new("return-a", "export-b", "return-b"))
                .is_err()
        );
        assert!(
            a.pair(&Sources::new("orig-b", "export-b", "orig-a"))
                .is_err()
        );
        assert!(
            a.pair(&Sources::new("orig-b", "export-b", "orig-b"))
                .is_err()
        );
        assert!(Kind::Variants.check_titles("Hof A", "  HOF  a ").is_err());
        assert!(Kind::Variants.check_titles("Hof A", "Hof B").is_ok());
        assert!(Kind::SameExport.check_titles("Hof A", "Hof B").is_err());
    }
    use roundtrip::{Cell, Reading, ResultRow, State};

    #[test]
    fn both_projects_must_retain_the_whole_basis_including_zero_and_energy_prices() {
        let fields = || {
            economics::BASIS.map(|n| {
                let value = Cell::new((if n == 20 { 30. } else { 0. }).into());
                roundtrip::Field {
                    xlsm: format!("{}!D{n}", economics::ECON),
                    xlsx: None,
                    original: value.clone(),
                    received: value,
                    sent: None,
                    type_label: None,
                    state: State::Equal,
                    export_status: None,
                }
            })
        };
        let a = fields();
        let mut b = fields();
        let ok = Basis::compare(&a, &b);
        assert!(ok.original_same() && ok.imported_same() && ok.retained());
        b.iter_mut()
            .find(|f| f.xlsm.ends_with("!D21"))
            .unwrap()
            .received = Cell::new(Value::Empty);
        b.iter_mut()
            .find(|f| f.xlsm.ends_with("!D3"))
            .unwrap()
            .original = Cell::new(0.13.into());
        let different = Basis::compare(&a, &b);
        assert!(!different.original_same() && !different.imported_same() && !different.retained());
        let mut copy = fields();
        copy.iter_mut()
            .find(|f| f.xlsm.ends_with("!D20"))
            .unwrap()
            .received = Cell::new(25.0.into());
        let changed = Basis::compare(&copy, &copy);
        assert!(changed.original_same() && changed.imported_same() && !changed.retained());
        assert!(!Basis::compare(&[], &[]).retained());
    }

    fn observed(n: f64) -> Reading {
        let value = Cell::new(n.into());
        Reading {
            calculated: value.clone(),
            stored: value,
            cache_matches: Some(true),
        }
    }

    fn total(n: f64) -> ResultRow {
        ResultRow {
            id: "global_cost".into(),
            month: None,
            unit: "€",
            de: "",
            it: "",
            xlsm: format!("{}!R45", economics::COST),
            state: State::Equal,
            original: observed(n),
            received: observed(n),
        }
    }

    #[test]
    fn only_a_unique_annual_total_confirmed_in_both_files_counts() {
        let read = |rows: &[ResultRow]| Values::read(rows, true);
        assert_eq!(read(&[total(0.)]).original, Some(0.));
        assert_eq!(read(&[total(0.)]).imported, Some(0.));
        assert_eq!(Values::read(&[total(13.)], false).original, None);
        assert!(read(&[]).original.is_none());
        assert!(read(&[total(1.), total(2.)]).original.is_none());
        let mut month = total(2.);
        month.month = Some(2);
        assert!(read(&[month]).original.is_none());
        let mut stale = total(-2.);
        stale.received.cache_matches = Some(false);
        let amounts = read(&[stale]);
        assert_eq!(amounts.original, Some(-2.));
        assert_eq!(amounts.imported, None);
        for invalid in [
            Input::Blank,
            Input::Number(f64::NAN),
            Input::Flag(false),
            Input::Text("0".into()),
        ] {
            let mut item = total(0.);
            item.original.stored.value = Some(invalid);
            assert!(read(&[item]).original.is_none());
        }
        let mut error = total(123.);
        error.original.calculated.error = Some("#VALUE!".into());
        assert!(read(&[error]).original.is_none());
    }

    #[test]
    fn a_tie_or_missing_value_never_counts_as_a_reversal() {
        for (old, new, order) in [
            (0., 0.004, Order::Tied),
            (-1., -2., Order::Preserved),
            (1., -0.003, Order::TieChanged),
            (f64::INFINITY, 3., Order::Unavailable),
            (f64::MAX, 0., Order::Unavailable),
        ] {
            assert_eq!(
                Movement::between(Gap::between(0., old), Gap::between(0., new)).order,
                order
            );
        }
    }

    #[test]
    fn a_missing_cost_block_can_reverse_the_apparent_order() {
        let change = Movement::between(
            Gap::between(123909.86211400712, 130599.74765830426),
            Gap::between(15641.518312047503, 15150.326799017608),
        );
        assert_eq!(change.original.as_ref().unwrap().cents, 668989);
        assert_eq!(change.imported.as_ref().unwrap().cents, -49119);
        assert_eq!(change.order, Order::Reversed);
    }
}
