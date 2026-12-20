//! Materialize dynamic array results from the expression, independent of the
//! range and cached values written by the spreadsheet application last time.
use super::*;

impl Calculation<'_> {
    /// A blank address may be read before the expression that supplies it.
    /// Only anchors above and to its left can possibly produce it.
    pub(super) fn spilled_or_blank(&mut self, k: Key) -> Res<Value> {
        while let Some(candidates) = self.pending.get_mut(&k.sheet) {
            let Some(i) = candidates
                .iter()
                .position(|a| a.row <= k.row && a.col <= k.col)
            else {
                break;
            };
            let anchor = candidates.swap_remove(i);
            if !self.active.contains(&anchor) && !self.cache.contains_key(&anchor) {
                let _ = self.cell(anchor);
            }
            if let Some(v) = self.cache.get(&k) {
                v.fail()?;
                return Ok(v.clone());
            }
        }
        Ok(Value::Empty)
    }

    fn occupied(&self, k: Key) -> bool {
        if self.cache.contains_key(&k) {
            return true;
        }
        if let Some(input) = self.inputs.get(&k) {
            return !input.is_empty();
        }
        self.book.cells.get(&k).is_some_and(|cell| {
            cell.formula.map_or(!cell.stored.is_empty(), |f| {
                !f.dynamic || (f.dr == 0 && f.dc == 0)
            })
        })
    }

    pub(super) fn spill(&mut self, k: Key, out: &Item) -> Res<Value> {
        let (h, w) = out.dims();
        if h == 0 || w == 0 || h > MAX_ROWS - k.row + 1 || w > MAX_COLS - k.col + 1 {
            return Err(Fault::Spill);
        }
        let end = k.at(h - 1, w - 1);
        let intersects = |start: Key, last: Key| {
            start.sheet == k.sheet
                && k.row <= last.row
                && start.row <= end.row
                && k.col <= last.col
                && start.col <= end.col
        };
        if self
            .book
            .merged
            .get(&k.sheet)
            .is_some_and(|ranges| ranges.iter().any(|&(a, b)| intersects(a, b)))
            || self
                .book
                .tables
                .values()
                .any(|t| intersects(t.start, t.end))
        {
            return Err(Fault::Spill);
        }
        let mut values = self.allocate((h, w))?;
        self.reserve(u64::from(h) * u64::from(w))?;
        for r in 0..h {
            for c in 0..w {
                let key = k.at(r, c);
                if key != k && self.occupied(key) {
                    return Err(Fault::Spill);
                }
                let value = match self.at(out, r, c) {
                    Ok(v) => v.present(),
                    Err(fault) if !fault.engine() => Value::Error(fault),
                    Err(fault) => return Err(fault),
                };
                values.push(value);
            }
        }
        // A dependency read above can itself have materialized another array.
        // Never publish a partial rectangle or replace an existing value.
        let key = |i: usize| k.at(i as u32 / w, i as u32 % w);
        if (1..values.len()).any(|i| self.cache.contains_key(&key(i))) {
            return Err(Fault::Spill);
        }
        let first = values[0].clone();
        for (i, v) in values.into_iter().enumerate().skip(1) {
            self.remember(key(i), v, self.mismatch_count);
        }
        let bounds = &mut self.limits[k.sheet as usize];
        bounds.0 = bounds.0.max(end.row);
        bounds.1 = bounds.1.max(end.col);
        Ok(first)
    }
}
