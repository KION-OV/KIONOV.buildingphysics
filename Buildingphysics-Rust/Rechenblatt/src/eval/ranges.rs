//! Short-lived indices for repeated scans over the same inputs.
//! No index is shared across calculations, edits or spill formulas.
use super::{Calculation, Item, Key, Value};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Search {
    start: Key,
    rows: u32,
    number: u64,
}

#[derive(Default)]
pub(crate) struct Scans {
    pub(crate) extrema: HashMap<(Key, u32, u32), (f64, f64)>,
    lookup: HashMap<Search, u32>,
    rows: HashMap<Search, Arc<[u32]>>,
    stored_rows: usize,
}

impl Calculation<'_> {
    /// Only plain one-column references and exact floating-point keys.
    /// Full-column, transposed and dynamic references use the regular scan.
    pub(crate) fn search_key(&self, range: &Item, value: &Value) -> Option<Search> {
        let (Item::Range(column), Value::Number(n)) = (range, value) else {
            return None;
        };
        if column.cols != 1
            || !(64..=65536).contains(&column.rows)
            || !n.is_finite()
            || self.book.dynamic.contains_key(&column.start.sheet)
        {
            return None;
        }
        Some(Search {
            start: column.start,
            rows: column.rows,
            number: n.to_bits(),
        })
    }
}
impl Scans {
    pub(super) fn clear(&mut self) {
        self.extrema.clear();
        self.lookup.clear();
        self.rows.clear();
        self.stored_rows = 0;
    }
    pub(super) fn is_empty(&self) -> bool {
        self.extrema.is_empty() && self.lookup.is_empty() && self.rows.is_empty()
    }
    /// LOOKUP only. The corresponding output column can change per formula.
    pub(crate) fn lookup(&self, key: Search) -> Option<u32> {
        self.lookup.get(&key).copied()
    }
    pub(crate) fn remember_lookup(&mut self, key: Search, row: u32) {
        if self.lookup.len() < 8192 {
            self.lookup.insert(key, row);
        }
    }
    pub(crate) fn rows(&self, key: Search) -> Option<Arc<[u32]>> {
        self.rows.get(&key).cloned()
    }
    pub(crate) fn remember_rows(&mut self, key: Search, indices: Vec<u32>) {
        if self.rows.len() < 1024
            && self.stored_rows + indices.len() <= 262144
            && !self.rows.contains_key(&key)
        {
            self.stored_rows += indices.len();
            self.rows.insert(key, indices.into());
        }
    }
}
