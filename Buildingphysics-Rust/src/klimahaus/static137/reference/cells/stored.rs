//! Retain only cell addresses and saved results during a three-file comparison.
//! Neither executable expressions nor input overrides can be taken from this map.
use super::*;
use std::collections::{BTreeSet, HashMap};

pub(super) trait Stored {
    fn sheet_count(&self) -> usize;
    fn find(&self, name: &str) -> Option<u16>;
    fn result(&self, key: Key) -> Option<Value>;
    fn formulas(&self) -> impl Iterator<Item = Key> + '_;
    /// Called only for a key supplied by formulas().
    fn spill_member(&self, key: Key) -> bool;
}

impl Stored for Book {
    fn sheet_count(&self) -> usize {
        self.sheets().len()
    }
    fn find(&self, name: &str) -> Option<u16> {
        self.sheet_id(name)
    }
    fn result(&self, key: Key) -> Option<Value> {
        self.is_formula(key).then(|| self.stored(key))
    }
    fn formulas(&self) -> impl Iterator<Item = Key> + '_ {
        self.formula_keys()
    }
    fn spill_member(&self, key: Key) -> bool {
        !self.is_expression(key)
    }
}

pub(in crate::klimahaus::static137) struct SavedResults {
    sheets: BTreeMap<String, u16>,
    cells: HashMap<Key, Value>,
    spill: BTreeSet<Key>,
}

impl Stored for SavedResults {
    fn sheet_count(&self) -> usize {
        self.sheets.len()
    }
    fn find(&self, name: &str) -> Option<u16> {
        self.sheets.get(&name.to_uppercase()).copied()
    }
    fn result(&self, key: Key) -> Option<Value> {
        self.cells.get(&key).cloned()
    }
    fn formulas(&self) -> impl Iterator<Item = Key> + '_ {
        self.cells.keys().copied()
    }
    fn spill_member(&self, key: Key) -> bool {
        self.spill.contains(&key)
    }
}

impl SavedResults {
    fn index(book: &Book) -> Result<BTreeMap<String, u16>> {
        let sheets: BTreeMap<_, _> = book
            .sheets()
            .iter()
            .enumerate()
            .map(|(i, name)| (name.to_uppercase(), i as u16))
            .collect();
        ensure!(
            sheets.len() == book.sheets().len(),
            "Blattnamen / Nomi dei fogli"
        );
        Ok(sheets)
    }
    /// In-memory results of an independent calculation from the study.
    /// No workbook cache or project evidence enters this map.
    pub fn from_run(book: &Book, values: Box<[(Key, Value)]>) -> Result<Self> {
        let n = values.len();
        let cells: HashMap<_, _> = values.into_vec().into_iter().collect();
        ensure!(
            n > 0 && n == cells.len(),
            "Zellumfang / Copertura delle celle"
        );
        Self::collect(book, cells)
    }
    fn collect(book: &Book, cells: HashMap<Key, Value>) -> Result<Self> {
        // Only evaluated results enter this index. Dynamically expanded ranges
        // can extend beyond the output range saved in the blank template.
        let spill = cells
            .keys()
            .copied()
            .filter(|&k| !book.is_expression(k))
            .collect();
        Ok(Self {
            sheets: Self::index(book)?,
            cells,
            spill,
        })
    }
    pub fn value(&self, k: Key) -> Option<&Value> {
        self.cells.get(&k)
    }
    pub fn capture(book: &Book) -> Result<Self> {
        let cells = book.formula_keys().map(|k| (k, book.stored(k))).collect();
        Self::collect(book, cells)
    }

    /// The caller has evaluated the selected metrics with the correct stand
    /// of the workbook. Extend that same calculation to every static sheet.
    pub fn compare(
        &self,
        book: &Book,
        mut calc: Calculation<'_>,
        check_own_cache: bool,
    ) -> Result<(Audit, Option<Audit>)> {
        let sections = report::evaluate_sections(book, &mut calc);
        ensure!(
            sections.len() == report::sections().len() + 30,
            "Statische Blätter unvollständig / Fogli statici incompleti"
        );
        let values = calc.into_results().collect::<Vec<_>>();
        let current = check_own_cache
            .then(|| audit(book, &values, &sections, book))
            .transpose()?;
        Ok((audit(book, &values, &sections, self)?, current))
    }
}
