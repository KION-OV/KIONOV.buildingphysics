mod ranges;
mod spill;
use crate::{
    Book, Key,
    syntax::{self, Expr, MAX_COLS, MAX_ROWS, Op},
    value::*,
};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct Difference {
    pub key: Key,
    pub actual: Value,
    pub expected: Value,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub id: Key,
    pub dr: i32,
    pub dc: i32,
    pub array: bool,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rect {
    pub start: Key,
    pub rows: u32,
    pub cols: u32,
}
impl Rect {
    pub fn from(a: Key, b: Key) -> Res<Self> {
        if a.sheet != b.sheet {
            return Err(Fault::Unsupported("multi-sheet range".into()));
        }
        if (a.row == 0) != (b.row == 0) || (a.col == 0) != (b.col == 0) {
            return Err(Fault::Ref);
        }
        let start = Key {
            sheet: a.sheet,
            row: a.row.min(b.row).max(1),
            col: a.col.min(b.col).max(1),
        };
        Ok(Self {
            start,
            rows: if a.row == 0 {
                MAX_ROWS
            } else {
                a.row.abs_diff(b.row) + 1
            },
            cols: if a.col == 0 {
                MAX_COLS
            } else {
                a.col.abs_diff(b.col) + 1
            },
        })
    }
    pub fn one(k: Key) -> Self {
        Self {
            start: k,
            rows: 1,
            cols: 1,
        }
    }
    pub fn crop(self, r: u32, c: u32, rows: u32, cols: u32) -> Res<Self> {
        if r >= self.rows || c >= self.cols || rows > self.rows - r || cols > self.cols - c {
            return Err(Fault::Ref);
        }
        Ok(Self {
            start: self.start.at(r, c),
            rows,
            cols,
        })
    }
}
#[derive(Clone, Debug)]
pub(crate) enum Item {
    Val(Value),
    Range(Rect),
    Array(u32, u32, Vec<Value>),
}
impl From<Value> for Item {
    fn from(v: Value) -> Self {
        Self::Val(v)
    }
}
impl From<f64> for Item {
    fn from(v: f64) -> Self {
        Value::from(v).into()
    }
}
impl From<bool> for Item {
    fn from(v: bool) -> Self {
        Value::from(v).into()
    }
}
impl Item {
    pub fn dims(&self) -> (u32, u32) {
        match self {
            Self::Val(_) => (1, 1),
            Self::Range(r) => (r.rows, r.cols),
            Self::Array(r, c, _) => (*r, *c),
        }
    }
    pub fn rect(&self) -> Res<Rect> {
        if let Self::Range(r) = self {
            Ok(*r)
        } else {
            Err(Fault::Value)
        }
    }
    pub fn multiple(&self) -> bool {
        self.dims() != (1, 1)
    }
}
pub struct Calculation<'a> {
    pub(crate) book: &'a Book,
    cache: HashMap<Key, Value>,
    pub(crate) scans: ranges::Scans,
    pending: HashMap<u16, Vec<Key>>,
    limits: Vec<(u32, u32)>,
    active: HashSet<Key>,
    inputs: HashMap<Key, Value>,
    steps: u64,
    depth: usize,
    mismatch_count: usize,
    differences: Vec<Difference>,
    compare: bool,
    engine_error: Option<(Key, Fault)>,
    pub(crate) now: f64,
    pub(crate) random: u64,
}
impl<'a> Calculation<'a> {
    pub(crate) fn new(book: &'a Book) -> Self {
        let now = chrono::Local::now()
            .naive_local()
            .and_utc()
            .timestamp_millis();
        Self {
            book,
            cache: HashMap::new(),
            scans: ranges::Scans::default(),
            pending: book.dynamic.clone(),
            limits: book.limits.clone(),
            active: HashSet::new(),
            inputs: HashMap::new(),
            steps: 0,
            depth: 0,
            differences: Vec::new(),
            compare: false,
            engine_error: None,
            mismatch_count: 0,
            now: now as f64 / 86400000. + if book.date1904 { 24107. } else { 25569. },
            random: now as u64,
        }
    }
    pub fn compare(&mut self, enabled: bool) {
        self.clear();
        self.compare = enabled;
    }
    pub fn clear(&mut self) {
        self.steps = 0;
        self.mismatch_count = 0;
        self.differences.clear();
        self.engine_error = None;
        self.cache.clear();
        self.scans.clear();
        self.pending.clone_from(&self.book.dynamic);
        self.limits.clone_from(&self.book.limits);
        self.active.clear();
    }
    pub fn set(&mut self, k: Key, v: Value) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.book.editable(k),
            "No editable field at {}",
            self.book.label(k)
        );
        anyhow::ensure!(
            !matches!(v, Value::Error(_)) && v.number().is_none_or(f64::is_finite),
            "Invalid input"
        );
        self.assign(k, v);
        Ok(())
    }
    fn assign(&mut self, k: Key, v: Value) {
        if !self.cache.is_empty() || !self.scans.is_empty() {
            self.clear()
        }
        self.inputs.insert(k, v);
    }
    /// Use the literal at the same sheet and address in a saved workbook.
    /// The receiving template decides which cells may be changed. Formulas
    /// and cached results in the source are never valid input here.
    /// Unlike manual editing, a saved spreadsheet can contain a literal
    /// error (for example #N/A). Preserve it for IFERROR and comparisons.
    pub fn copy_literal(&mut self, source: &Book, key: Key) -> anyhow::Result<Value> {
        anyhow::ensure!(
            self.book.editable(key),
            "No editable field at {}",
            self.book.label(key)
        );
        anyhow::ensure!(
            self.book.date1904 == source.date1904,
            "Date system mismatch"
        );
        let from = source.key(&self.book.sheets()[key.sheet as usize], &key.address())?;
        anyhow::ensure!(
            !source.is_formula(from),
            "Formula is not an input at {}",
            source.label(from)
        );
        let v = source.stored(from);
        v.fail()?;
        anyhow::ensure!(v.number().is_none_or(f64::is_finite), "Invalid input");
        if self.inputs.contains_key(&key) || v != self.book.stored(key) {
            self.assign(key, v.clone());
        }
        Ok(v)
    }
    pub fn calculated(&self) -> usize {
        self.cache.len()
    }
    /// One-based option numbers are preserved, including blank entries.
    pub fn options(&mut self, k: Key) -> Res<Vec<Value>> {
        let Some(choice) = self.book.choices(k) else {
            return Ok(vec![]);
        };
        if choice.kind != crate::Control::List {
            return self.choice_items(k, choice);
        }
        // Some Excel documents attach more than one validation list to a
        // cell. Lists select by value, so preserve each range's own anchor.
        // In contrast a linked form dropdown must retain its exact indices.
        let mut result = Vec::new();
        let mut unavailable = None;
        let b = self.book;
        for c in b.controls(k).filter(|c| c.kind == crate::Control::List) {
            match self.choice_items(k, c) {
                Ok(mut v) => {
                    if v.len() + result.len() > 20000 {
                        return Err(Fault::Budget);
                    }
                    result.append(&mut v);
                }
                Err(e) if e.engine() => return Err(e),
                Err(e) => unavailable = Some(e),
            }
        }
        if result.is_empty() {
            if let Some(e) = unavailable {
                return Err(e);
            }
        }
        Ok(result)
    }
    fn choice_items(&mut self, k: Key, choice: &crate::xlsx::Choices) -> Res<Vec<Value>> {
        let Some(expr) = &choice.list else {
            return Ok(vec![]);
        };
        let tree = expr.tree()?;
        if let Expr::Const(Value::Text(list)) = tree {
            return Ok(list.split(',').map(Value::from).collect());
        }
        let f = Frame {
            id: k,
            dr: k.row as i32 - choice.start.row as i32,
            dc: k.col as i32 - choice.start.col as i32,
            array: false,
        };
        let items = self.expr(tree, f)?;
        let (h, w) = self.bounds(&items);
        if h as u64 * w as u64 > 20000 {
            return Err(Fault::Budget);
        }
        let mut result = Vec::new();
        for r in 0..h {
            for c in 0..w {
                result.push(self.at(&items, r, c)?);
            }
        }
        Ok(result)
    }
    /// Consume the calculation without copying any stored workbook values.
    pub fn into_results(self) -> impl ExactSizeIterator<Item = (Key, Value)> {
        self.cache.into_iter()
    }
    pub fn compared(&self) -> impl Iterator<Item = (Key, &Value)> + '_ {
        self.cache.iter().map(|(k, v)| (*k, v))
    }
    /// False means the supplied value is outside the defined choices.
    /// Missing or invalid source ranges are returned as faults, so the caller
    /// can distinguish incomplete dependent fields from an invalid value.
    pub fn allowed(&mut self, k: Key, v: &Value) -> Res<bool> {
        use crate::Control;
        if matches!(v, Value::Empty) {
            return Ok(true);
        }
        Ok(match self.book.control(k) {
            None => true,
            Some(Control::Checkbox) => matches!(v, Value::Bool(_)),
            Some(Control::Radio) => v.number().is_some_and(|x| x.fract() == 0. && x > 0.),
            Some(Control::Dropdown) => {
                let Some(i) = v
                    .number()
                    .filter(|n| *n > 0. && n.fract() == 0. && *n <= 20000.)
                else {
                    return Ok(false);
                };
                let items = self.options(k)?;
                if items.is_empty() {
                    return Err(Fault::Ref);
                }
                items.get(i as usize - 1).is_some_and(|x| match x {
                    Value::Text(t) => !t.trim().is_empty(),
                    Value::Error(_) | Value::Empty => false,
                    _ => true,
                })
            }
            Some(Control::List) => {
                let items = self.options(k)?;
                if items.is_empty() {
                    return Err(Fault::Ref);
                }
                items.iter().any(|q| q.same(v, 1e-8, 1e-10))
            }
        })
    }
    pub fn differences(&self) -> &[Difference] {
        &self.differences
    }
    pub fn difference_count(&self) -> usize {
        self.mismatch_count
    }
    pub fn first_failure(&self) -> Option<&(Key, Fault)> {
        self.engine_error.as_ref()
    }
    pub fn value(&mut self, k: Key) -> Value {
        match self.cell(k) {
            Ok(v) => v,
            Err(e) => Value::Error(e),
        }
    }
    pub(crate) fn reserve(&mut self, n: u64) -> Res<()> {
        self.steps = self.steps.saturating_add(n);
        if self.steps > 450_000_000 {
            Err(Fault::Budget)
        } else {
            Ok(())
        }
    }
    pub(crate) fn allocate(&mut self, (height, width): (u32, u32)) -> Res<Vec<Value>> {
        let n = height as u64 * width as u64;
        if n > 2_000_000 {
            return Err(Fault::Budget);
        }
        self.reserve(n)?;
        Ok(Vec::with_capacity(n as usize))
    }
    fn cell(&mut self, k: Key) -> Res<Value> {
        self.reserve(1)?;
        if let Some(v) = self.cache.get(&k) {
            v.fail()?;
            return Ok(v.clone());
        }
        if let Some(v) = self.inputs.get(&k) {
            return if v.is_empty() {
                self.spilled_or_blank(k)
            } else {
                Ok(v.clone())
            };
        }
        let Some(cell) = self.book.cells.get(&k) else {
            return self.spilled_or_blank(k);
        };
        let Some(f) = cell.formula else {
            cell.stored.fail()?;
            return Ok(cell.stored.clone());
        };
        if f.dynamic && (f.dr != 0 || f.dc != 0) {
            return self.spilled_or_blank(k);
        }
        if self.active.len() >= 256 {
            return Err(Fault::Budget);
        }
        if !self.active.insert(k) {
            return Err(Fault::Cycle);
        }
        let before = self.mismatch_count;
        let result = (|| {
            let tree = self.book.formulas[f.idx as usize].tree()?;
            let frame = Frame {
                id: k,
                dr: if f.array { 0 } else { f.dr },
                dc: if f.array { 0 } else { f.dc },
                array: f.array,
            };
            let out = self.expr(tree, frame)?;
            let v = if f.dynamic && out.multiple() {
                self.spill(k, &out)?
            } else if f.array {
                self.at(&out, f.dr as u32, f.dc as u32)?
            } else {
                self.scalar(&out, frame)?
            };
            Ok(v.present())
        })()
        .unwrap_or_else(Value::Error);
        self.active.remove(&k);
        if let Value::Error(e) = &result {
            if e.engine() && self.engine_error.is_none() {
                self.engine_error = Some((k, e.clone()));
            }
        }
        self.remember(k, result.clone(), before);
        result.fail()?;
        Ok(result)
    }
    fn remember(&mut self, k: Key, result: Value, before: usize) {
        if self.compare && !result.same(&self.book.stored(k), 1e-7, 1e-10) {
            if self.differences.len() < 512 && before == self.mismatch_count {
                self.differences.push(Difference {
                    key: k,
                    actual: result.clone(),
                    expected: self.book.stored(k),
                });
            }
            self.mismatch_count += 1;
        }
        self.cache.insert(k, result);
    }
    pub(crate) fn bounds(&self, i: &Item) -> (u32, u32) {
        let mut d = i.dims();
        if let Item::Range(r) = i {
            let lim = self.limits[r.start.sheet as usize];
            if d.0 == MAX_ROWS {
                d.0 = lim.0;
            }
            if d.1 == MAX_COLS {
                d.1 = lim.1;
            }
        }
        d
    }
    pub(crate) fn at(&mut self, it: &Item, row: u32, col: u32) -> Res<Value> {
        self.reserve(1)?;
        let (h, w) = it.dims();
        let r = if h == 1 { 0 } else { row };
        let c = if w == 1 { 0 } else { col };
        if r >= h || c >= w {
            return Ok(Value::Error(Fault::Na));
        }
        let v = match it {
            Item::Val(v) => v.clone(),
            Item::Range(a) => return self.cell(a.start.at(r, c)),
            Item::Array(_, _, a) => a.get((r * w + c) as usize).cloned().ok_or(Fault::Ref)?,
        };
        v.fail()?;
        Ok(v)
    }
    pub(crate) fn scalar(&mut self, it: &Item, f: Frame) -> Res<Value> {
        if let Item::Range(a) = it {
            if it.multiple() && !f.array {
                // An empty implicit intersection is a spreadsheet error value.
                // ISERROR and IFERROR must be able to inspect it like a cell error.
                let offset = |index: u32, start: u32, count: u32| {
                    if count == 1 {
                        Some(0)
                    } else {
                        index.checked_sub(start).filter(|&i| i < count)
                    }
                };
                let (Some(r), Some(c)) = (
                    offset(f.id.row, a.start.row, a.rows),
                    offset(f.id.col, a.start.col, a.cols),
                ) else {
                    return Ok(Value::Error(Fault::Value));
                };
                return self.at(it, r, c);
            }
        }
        self.at(it, 0, 0)
    }
    pub(crate) fn val(&mut self, e: &Expr, f: Frame) -> Res<Value> {
        let it = self.expr(e, f)?;
        self.scalar(&it, f)
    }
    pub(crate) fn num(&mut self, e: &Expr, f: Frame) -> Res<f64> {
        self.val(e, f)?.number_coerced()
    }
    pub(crate) fn argument(&mut self, e: &Expr, f: Frame) -> Res<Item> {
        match self.expr(e, f) {
            Err(e) if !e.engine() => Ok(Item::Val(Value::Error(e))),
            other => other,
        }
    }
    pub(crate) fn expr(&mut self, e: &Expr, f: Frame) -> Res<Item> {
        self.reserve(1)?;
        if self.depth >= 512 {
            return Err(Fault::Budget);
        }
        self.depth += 1;
        let result = self.inner(e, f);
        self.depth -= 1;
        result
    }
    fn sheet(&self, s: Option<&str>, f: Frame) -> Res<u16> {
        if let Some(s) = s {
            self.book.sheet_id(s).ok_or(Fault::Ref)
        } else {
            Ok(f.id.sheet)
        }
    }
    fn inner(&mut self, e: &Expr, f: Frame) -> Res<Item> {
        use Expr::*;
        match e {
            Missing => Ok(Item::Val(Value::Empty)),
            Const(v) => Ok(v.clone().into()),
            Point(sheet, coord) => {
                let (row, col) = coord.shift(f.dr, f.dc)?;
                let k = Key {
                    sheet: self.sheet(sheet.as_deref(), f)?,
                    row,
                    col,
                };
                Ok(Item::Range(Rect::one(k)))
            }
            Name(sheet, n) => {
                let id = self.sheet(sheet.as_deref(), f)?;
                let (name, spec) = n.split_once('[').unwrap_or((n, ""));
                if let Some(t) = self.book.tables.get(name) {
                    let mut a = t.start;
                    let mut b = t.end;
                    let mut cols = Vec::new();
                    let mut header = false;
                    let mut total = false;
                    let mut data = spec.is_empty();
                    let mut current = false;
                    for tag in spec
                        .split(['[', ']'])
                        .map(str::trim)
                        .filter(|s| !matches!(*s, "" | "," | ":"))
                    {
                        match tag {
                            "#ALL" => {
                                header = true;
                                total = true;
                                data = true;
                            }
                            "#HEADERS" => header = true,
                            "#TOTALS" => total = true,
                            "#DATA" => data = true,
                            "#THIS ROW" => current = true,
                            s => {
                                let s = if let Some(stripped) = s.strip_prefix('@') {
                                    current = true;
                                    stripped
                                } else {
                                    s
                                };
                                cols.push(
                                    t.columns.iter().position(|k| k == s).ok_or(Fault::Ref)? as u32
                                );
                            }
                        }
                    }
                    if let Some(&c) = cols.first() {
                        a.col += c;
                        b.col = t.start.col + cols.last().unwrap();
                    }
                    if current {
                        if f.id.row < a.row + t.headings || f.id.row > b.row - t.totals {
                            return Err(Fault::Value);
                        }
                        a.row = f.id.row;
                        b.row = f.id.row;
                    } else {
                        if !header {
                            a.row += t.headings
                        }
                        if !total {
                            b.row -= t.totals
                        }
                        if header && !total && !data {
                            b.row = t.start.row
                        }
                        if total && !header && !data {
                            a.row = t.end.row
                        }
                    }
                    return Ok(Item::Range(Rect::from(a, b)?));
                }
                let entry = self
                    .book
                    .names
                    .get(&(Some(id), n.clone()))
                    .or_else(|| self.book.names.get(&(None, n.clone())))
                    .ok_or(Fault::Name)?;
                self.expr(entry.tree()?, Frame { dr: 0, dc: 0, ..f })
            }
            Call(name, args) => self.function(name, args, f),
            List(width, items) => {
                let mut values = Vec::with_capacity(items.len());
                for e in items {
                    let a = self.argument(e, f)?;
                    values.push(self.scalar(&a, f)?);
                }
                Ok(Item::Array(
                    (items.len() / width) as u32,
                    *width as u32,
                    values,
                ))
            }
            Unary(op, a) => {
                let a = self.argument(a, f)?;
                if *op == Op::At {
                    return Ok(self.scalar(&a, Frame { array: false, ..f })?.into());
                }
                self.elementwise(&[a], f, |args| match op {
                    Op::Percent => Ok((args[0].number_coerced()? / 100.).into()),
                    Op::Sub => Ok((-args[0].number_coerced()?).into()),
                    _ => Ok(args[0].clone()),
                })
            }
            Binary(Op::Range, a, b) => {
                let x = self.expr(a, f)?.rect()?;
                let y = self.expr(b, f)?.rect()?;
                Ok(Item::Range(Rect::from(
                    x.start,
                    y.start.at(y.rows - 1, y.cols - 1),
                )?))
            }
            Binary(op, a, b) => {
                let a = self.argument(a, f)?;
                let b = self.argument(b, f)?;
                self.elementwise(&[a, b], f, |v| op.apply(&v[0], &v[1]))
            }
        }
    }
    pub(crate) fn elementwise(
        &mut self,
        items: &[Item],
        f: Frame,
        callback: impl Fn(&[Value]) -> Res<Value>,
    ) -> Res<Item> {
        let mut args = Vec::with_capacity(items.len());
        if !f.array || !items.iter().any(Item::multiple) {
            for x in items {
                args.push(self.scalar(x, f)?);
            }
            return Ok(callback(&args)?.into());
        }
        let (h, w) = items
            .iter()
            .map(|x| self.bounds(x))
            .fold((1, 1), |(a, b), (c, d)| (a.max(c), b.max(d)));
        let mut out = self.allocate((h, w))?;
        for row in 0..h {
            for col in 0..w {
                args.clear();
                for x in items {
                    args.push(self.at(x, row, col)?);
                }
                let v = callback(&args).unwrap_or_else(Value::Error);
                v.fail()?;
                out.push(v);
            }
        }
        Ok(Item::Array(h, w, out))
    }
    pub(crate) fn indirect(&mut self, text: &str, f: Frame) -> Res<Item> {
        let expr = syntax::parse(text).map_err(|_| Fault::Ref)?;
        fn reference(ex: &Expr) -> bool {
            match ex {
                Expr::Name(..) | Expr::Point(..) => true,
                Expr::Binary(Op::Range, a, b) => reference(a) && reference(b),
                _ => false,
            }
        }
        if !reference(&expr) {
            return Err(Fault::Ref);
        }
        self.expr(&expr, Frame { dr: 0, dc: 0, ..f })
            .map_err(|e| if e.engine() { e } else { Fault::Ref })
    }
}
