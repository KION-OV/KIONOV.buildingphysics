//! A read-only comparison. Sources are immutable for the duration of a run.
//! The selected reports never become evidence of the active KIONOV study.
use super::*;
use reconcile::Files;
use roundtrip::{Cell, ResultRow};
use std::sync::Arc;

/// Compare the two received files directly when the original is identical.
/// Equal counts of changed values alone give no information about which
/// cells differ. Keep saved Excel values separate from local calculations.
#[derive(Debug, Default, Serialize)]
pub struct ReturnChanges {
    pub calculated: usize,
    pub stored: usize,
    pub cells: Vec<String>,
    pub inputs: Vec<String>,
}

impl ReturnChanges {
    fn same(a: &Cell, b: &Cell) -> bool {
        if a.error != b.error {
            return false;
        }
        match (&a.value, &b.value) {
            (Some(Input::Number(x)), Some(Input::Number(y))) => {
                Value::Number(*x).same(&Value::Number(*y), 1e-8, 1e-10)
            }
            (x, y) => x == y,
        }
    }

    pub(super) fn input_positions(a: &[roundtrip::Field], b: &[roundtrip::Field]) -> Vec<String> {
        let mut pairs = BTreeMap::new();
        for (i, fields) in [a, b].into_iter().enumerate() {
            for field in fields {
                pairs.entry(&field.xlsm).or_insert([None, None])[i] = Some(&field.received);
            }
        }
        let blank = Cell::new(Value::Empty);
        pairs
            .into_iter()
            .filter(|(_, pair)| !Self::same(pair[0].unwrap_or(&blank), pair[1].unwrap_or(&blank)))
            .map(|(key, _)| key.clone())
            .collect()
    }
    pub(super) fn between(a: &[ResultRow], b: &[ResultRow]) -> Result<Self> {
        ensure!(a.len() == b.len() && !a.is_empty(), "Kennwerte / Risultati");
        let mut delta = Self::default();
        for (x, y) in a.iter().zip(b) {
            ensure!(
                x.id == y.id && x.month == y.month && x.xlsm == y.xlsm && x.unit == y.unit,
                "Kennwerte / Risultati · {}",
                x.id
            );
            let local = !Self::same(&x.received.calculated, &y.received.calculated);
            let excel = !Self::same(&x.received.stored, &y.received.stored);
            delta.calculated += usize::from(local);
            delta.stored += usize::from(excel);
            if local || excel {
                delta.cells.push(x.xlsm.clone());
            }
        }
        Ok(delta)
    }

    pub fn summary(&self, l: Lang) -> String {
        match l {
            Lang::De => format!(
                "Unterschiede zwischen den Importen A und B   ·   {} Eingaben   ·   {} lokale Kennwerte   ·   {} Excel-Kennwerte",
                self.inputs.len(),
                self.calculated,
                self.stored
            ),
            Lang::It => format!(
                "Differenze tra le importazioni A e B   ·   {} dati   ·   {} risultati locali   ·   {} risultati Excel",
                self.inputs.len(),
                self.calculated,
                self.stored
            ),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum Effect {
    Variants(Movement),
    Returns { a: Option<Gap>, b: Option<Gap> },
}

impl Effect {
    fn compare(kind: Kind, a: &Values, b: &Values) -> Self {
        let gap = |a: Option<f64>, b: Option<f64>| a.zip(b).and_then(|(a, b)| Gap::between(a, b));
        if kind == Kind::Variants {
            Self::Variants(Movement::between(
                gap(a.original, b.original),
                gap(a.imported, b.imported),
            ))
        } else {
            Self::Returns {
                a: gap(a.original, a.imported),
                b: gap(b.original, b.imported),
            }
        }
    }
}

pub struct Side {
    files: Files,
    pub(crate) report: Arc<Report>,
    pub(crate) totals: Values,
}

impl Side {
    fn read(t: &Template, files: Files, pins: Sources) -> Result<Self> {
        let report = compare_with(t, Some(&files.original), &files.export, &files.imported)?;
        let audit = report.roundtrip.as_ref().context("Original / Originale")?;
        ensure!(
            pins == Sources::new(
                &audit.original_sha256,
                &report.export_sha256,
                &report.import_sha256
            ),
            "Dateien geändert. Erneut vergleichen. / File modificati. Ripetere il confronto."
        );
        let totals = Values::read(
            &audit.results,
            audit.costs.as_ref().is_some_and(|c| c.original > 0),
        );
        Ok(Self {
            files,
            report: Arc::new(report),
            totals,
        })
    }

    pub fn audit(&self) -> &roundtrip::Audit {
        self.report
            .roundtrip
            .as_ref()
            .expect("checked in Side::read")
    }

    fn check(&self, t: &Template) -> Result<()> {
        self.files.check_sources(
            t,
            &self.audit().original_sha256,
            &self.report.export_sha256,
            &self.report.import_sha256,
            &self.report.template_sha256,
        )
    }

    pub fn files(&self) -> &Files {
        &self.files
    }
}

pub struct Comparison {
    pub(crate) kind: Kind,
    pub(crate) a: Side,
    pub(crate) b: Side,
    pub(crate) basis: Basis,
    pub(crate) cost: Effect,
    pub(crate) returns: Option<ReturnChanges>,
}

impl Comparison {
    pub fn read(t: &Template, a: Files, b: Files) -> Result<Self> {
        let first = Sources::read(&a).context("A")?;
        let second = Sources::read(&b).context("B")?;
        let kind = first.pair(&second)?;
        // Free each parsed workbook before opening the next one on low-memory machines.
        let a = Side::read(t, a, first).context("A")?;
        let b = Side::read(t, b, second).context("B")?;
        kind.check_titles(&a.report.project, &b.report.project)?;
        let basis = Basis::compare(&a.audit().fields, &b.audit().fields);
        let cost = Effect::compare(kind, &a.totals, &b.totals);
        let returns = (kind != Kind::Variants)
            .then(|| {
                let mut delta = ReturnChanges::between(&a.audit().results, &b.audit().results)?;
                delta.inputs = ReturnChanges::input_positions(&a.audit().fields, &b.audit().fields);
                Ok::<_, anyhow::Error>(delta)
            })
            .transpose()?;
        let comparison = Self {
            kind,
            a,
            b,
            basis,
            cost,
            returns,
        };
        comparison.check(t)?;
        Ok(comparison)
    }

    pub fn check(&self, t: &Template) -> Result<()> {
        self.a.check(t).context("A")?;
        self.b.check(t).context("B")
    }

    pub fn sides(&self) -> [(&'static str, &Side); 2] {
        [("A", &self.a), ("B", &self.b)]
    }
}
