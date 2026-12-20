//! Compare the stored worksheet expressions without parsing them or disclosing
//! their bodies. Result caches, shared group identifiers and the current size
//! of a dynamic spill are output metadata, not calculation instructions.
use super::{Book, Formula, Key};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FormulaDifference {
    Changed,
    Origin,
    Array,
    Missing,
    Additional,
    Overlap,
    Validation,
}

#[derive(Default, Debug)]
pub struct DefinitionSummary {
    pub expected: usize,
    pub changed: usize,
    pub missing: usize,
    pub additional: usize,
}
impl DefinitionSummary {
    pub fn differences(&self) -> usize {
        self.changed + self.missing + self.additional
    }
}
#[derive(Default, Debug)]
pub struct FormulaSummary {
    pub expected: usize,
    pub changed: usize,
    pub missing: usize,
    pub additional: usize,
    pub overlaps: usize,
    pub spill_outputs: usize,
    pub other_spill_outputs: usize,
    pub sheet_order_equal: bool,
    pub date_system_equal: bool,
    pub names: DefinitionSummary,
    pub tables: DefinitionSummary,
    pub controls: DefinitionSummary,
    /// Row-major examples, capped separately per sheet.
    pub examples: BTreeMap<String, Vec<(Key, FormulaDifference)>>,
}
impl FormulaSummary {
    pub fn differences(&self) -> usize {
        self.changed
            + self.missing
            + self.additional
            + self.overlaps
            + self.names.differences()
            + self.tables.differences()
            + self.controls.differences()
            + usize::from(!self.sheet_order_equal)
            + usize::from(!self.date_system_equal)
    }
    fn issue(&mut self, book: &Book, key: Key, kind: FormulaDifference) {
        use FormulaDifference::*;
        match kind {
            Missing => self.missing += 1,
            Additional => self.additional += 1,
            Overlap => self.overlaps += 1,
            Validation => (),
            Changed | Origin | Array => self.changed += 1,
        }
        let name = book.sheets()[key.sheet as usize].as_str();
        if !self.examples.contains_key(name) {
            self.examples.insert(name.to_owned(), Vec::new());
        }
        let list = self.examples.get_mut(name).unwrap();
        let order = (key.row, key.col);
        let i = list.partition_point(|(q, _)| (q.row, q.col) < order);
        if i < 8 {
            list.insert(i, (key, kind));
            list.truncate(8);
        }
    }
}

pub(super) fn spill(f: Formula) -> bool {
    f.dynamic && (f.dc != 0 || f.dr != 0)
}

/// Keep repeated validation ranges separate. A linked control and a list
/// at the same address have different meanings. Their order also matters.
fn controls(book: &Book) -> BTreeMap<(Key, usize), &super::Choices> {
    let mut result = BTreeMap::new();
    let mut next = BTreeMap::new();
    for choice in &book.choices {
        let slot = next.entry(choice.start).or_insert(0usize);
        result.insert((choice.start, *slot), choice);
        *slot += 1;
    }
    result
}

impl Book {
    /// Compare the formulas at the same sheet and coordinate, without
    /// evaluating either file. Shared formulas also require the same
    /// translation from their origin. Equivalent rewrites can differ.
    pub fn compare_formulas(&self, other: &Self) -> FormulaSummary {
        use FormulaDifference::*;
        let mut report = FormulaSummary {
            sheet_order_equal: self.sheets() == other.sheets(),
            date_system_equal: self.date1904 == other.date1904,
            ..FormulaSummary::default()
        };
        let translate = |a: &Self, b: &Self| {
            a.sheets()
                .iter()
                .map(|name| b.sheet_id(name))
                .collect::<Vec<_>>()
        };
        let target = translate(self, other);
        let source = translate(other, self);
        for (&key, cell) in &self.cells {
            let Some(f) = cell.formula else { continue };
            if spill(f) {
                report.spill_outputs += 1;
                continue;
            }
            report.expected += 1;
            let remote = target[key.sheet as usize]
                .and_then(|sheet| other.cells.get(&Key { sheet, ..key }))
                .and_then(|c| c.formula);
            let Some(g) = remote.filter(|g| !spill(*g)) else {
                report.issue(self, key, Missing);
                continue;
            };
            let reason = if f.array != g.array || f.dynamic != g.dynamic {
                Array
            } else if (f.dr, f.dc) != (g.dr, g.dc) {
                Origin
            } else if self.formulas[f.idx as usize].source != other.formulas[g.idx as usize].source
            {
                Changed
            } else {
                continue;
            };
            report.issue(self, key, reason);
        }
        for (&key, cell) in &other.cells {
            let Some(g) = cell.formula else { continue };
            if spill(g) {
                report.other_spill_outputs += 1;
                continue;
            }
            let local = source[key.sheet as usize]
                .and_then(|sheet| self.cells.get(&Key { sheet, ..key }))
                .and_then(|c| c.formula);
            if local.is_none_or(spill) {
                report.issue(other, key, Additional);
            }
        }
        // An explicit expression inside an array must not disappear behind
        // the array anchor, even when the cached value happens to agree.
        for &key in &self.formula_conflicts {
            report.issue(self, key, Overlap);
        }
        for &key in &other.formula_conflicts {
            if source[key.sheet as usize]
                .is_none_or(|sheet| !self.formula_conflicts.contains(&Key { sheet, ..key }))
            {
                report.issue(other, key, Overlap);
            }
        }
        // Names are scoped by sheet index. Moving a sheet is already a
        // structural difference and must not silently retarget local names.
        report.names.expected = self.names.len();
        for (k, v) in &self.names {
            match other.names.get(k) {
                None => report.names.missing += 1,
                Some(t) if t.source != v.source => report.names.changed += 1,
                _ => (),
            }
        }
        report.names.additional = other
            .names
            .keys()
            .filter(|k| !self.names.contains_key(*k))
            .count();
        report.tables.expected = self.tables.len();
        for (k, v) in &self.tables {
            match other.tables.get(k) {
                None => report.tables.missing += 1,
                Some(t)
                    if (t.start, t.end, t.headings, t.totals, &t.columns)
                        != (v.start, v.end, v.headings, v.totals, &v.columns) =>
                {
                    report.tables.changed += 1
                }
                _ => (),
            }
        }
        report.tables.additional = other
            .tables
            .keys()
            .filter(|k| !self.tables.contains_key(*k))
            .count();
        let here = controls(self);
        let there = controls(other);
        report.controls.expected = here.len();
        for (&(key, i), v) in &here {
            let remote =
                target[key.sheet as usize].and_then(|sheet| there.get(&(Key { sheet, ..key }, i)));
            match remote {
                None => {
                    report.controls.missing += 1;
                    report.issue(self, key, Validation);
                }
                Some(t)
                    if (
                        t.end.row,
                        t.end.col,
                        t.kind,
                        t.list.as_ref().map(|q| &q.source),
                    ) != (
                        v.end.row,
                        v.end.col,
                        v.kind,
                        v.list.as_ref().map(|q| &q.source),
                    ) =>
                {
                    report.controls.changed += 1;
                    report.issue(self, key, Validation);
                }
                _ => (),
            }
        }
        for &(key, i) in there.keys() {
            if source[key.sheet as usize]
                .is_none_or(|sheet| !here.contains_key(&(Key { sheet, ..key }, i)))
            {
                report.controls.additional += 1;
                report.issue(other, key, Validation);
            }
        }
        report
    }
}
