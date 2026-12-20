use super::*;
use std::cmp::Ordering;

impl Calculation<'_> {
    fn find(
        &mut self,
        table: &Item,
        key: &Value,
        vertical: bool,
        direction: i32,
        reverse: bool,
        pattern: bool,
    ) -> Res<u32> {
        if let Value::Error(e) = key {
            return Err(e.clone());
        }
        let (h, w) = self.bounds(table);
        let len = if vertical { h } else { w };
        let mut candidate = None;
        for i in 0..len {
            let i = if reverse { len - 1 - i } else { i };
            let v = self.at(
                table,
                if vertical { i } else { 0 },
                if vertical { 0 } else { i },
            )?;
            if matches!(v, Value::Error(_) | Value::Empty) {
                continue;
            }
            if !matches!(key, Value::Empty)
                && std::mem::discriminant(&v) != std::mem::discriminant(key)
            {
                continue;
            }
            let cmp = v.ord(key)?;
            if direction == 0 {
                if cmp == Ordering::Equal {
                    return Ok(i);
                }
                if pattern {
                    if let (Value::Text(needle), Value::Text(s)) = (key, &v) {
                        if criteria::wildcard(needle, s) {
                            return Ok(i);
                        }
                    }
                }
            } else if (direction == 1 && cmp.is_le()) || (direction == -1 && cmp.is_ge()) {
                candidate = Some(i);
            } else {
                break;
            }
        }
        candidate.ok_or(Fault::Na)
    }
    fn pick(&mut self, table: &Item, r: u32, c: u32, rows: u32, cols: u32) -> Res<Item> {
        let (h, w) = table.dims();
        if r >= h || c >= w || rows > h - r || cols > w - c {
            return Err(Fault::Ref);
        }
        if let Item::Range(x) = table {
            return Ok(Item::Range(x.crop(r, c, rows, cols)?));
        }
        if rows == 1 && cols == 1 {
            return Ok(self.at(table, r, c)?.into());
        }
        let mut out = self.allocate((rows, cols))?;
        for y in 0..rows {
            for x in 0..cols {
                out.push(self.at(table, r + y, c + x)?);
            }
        }
        Ok(Item::Array(rows, cols, out))
    }
    pub(super) fn lookup(&mut self, name: &str, a: &[Expr], f: Frame) -> Res<Item> {
        let arr = Frame { array: true, ..f };
        if name == "INDEX" {
            let table = self.expr(arg(a, 0)?, arr)?;
            let (h, w) = table.dims();
            let index = |this: &mut Self, i| -> Res<u32> {
                let n = if let Some(e) = default_val(a, i) {
                    this.num(e, f)?
                } else {
                    0.
                };
                if n < 0. {
                    return Err(Fault::Value);
                }
                Ok(n as u32)
            };
            let mut r = index(self, 1)?;
            let mut c = index(self, 2)?;
            if a.len() == 2 && h == 1 {
                c = r;
                r = 1
            }
            if a.len() > 3 && index(self, 3)? != 1 {
                return Err(Fault::Ref);
            }
            return self.pick(
                &table,
                r.saturating_sub(1),
                c.saturating_sub(1),
                if r == 0 { h } else { 1 },
                if c == 0 { w } else { 1 },
            );
        }
        let key = self.val(arg(a, 0)?, f)?.present();
        let table = self.expr(arg(a, 1)?, arr)?;
        let (h, w) = table.dims();
        let vertical = match name {
            "VLOOKUP" => true,
            "HLOOKUP" => false,
            _ => h >= w,
        };
        if name == "MATCH" {
            let mode = if let Some(e) = a.get(2) {
                let n = self.num(e, f)?;
                if n == 0. { 0. } else { n.signum() }
            } else {
                1.
            };
            if h > 1 && w > 1 {
                return Err(Fault::Na);
            }
            let n = self.find(&table, &key, vertical, mode as i32, false, true)?;
            return Ok(((n + 1) as f64).into());
        }
        if name == "XLOOKUP" {
            let out = self.expr(arg(a, 2)?, arr)?;
            let mode = if let Some(e) = default_val(a, 4) {
                self.num(e, f)? as i32
            } else {
                0
            };
            let dir = if let Some(e) = default_val(a, 5) {
                self.num(e, f)? as i32
            } else {
                1
            };
            if !matches!(dir, -1 | 1) || !matches!(mode, 0 | 2) {
                return Err(Fault::Unsupported("XLOOKUP mode".into()));
            }
            let n = match self.find(&table, &key, vertical, 0, dir < 0, mode == 2) {
                Err(Fault::Na) if a.len() > 3 => return self.expr(&a[3], f),
                other => other?,
            };
            let (oh, ow) = out.dims();
            return if vertical {
                self.pick(&out, n, 0, 1, ow)
            } else {
                self.pick(&out, 0, n, oh, 1)
            };
        }
        if name == "LOOKUP" {
            let n = if let Some(index) = self.search_key(&table, &key) {
                if let Some(row) = self.scans.lookup(index) {
                    row
                } else {
                    let row = self.find(&table, &key, vertical, 1, false, false)?;
                    self.scans.remember_lookup(index, row);
                    row
                }
            } else {
                self.find(&table, &key, vertical, 1, false, false)?
            };
            if let Some(e) = a.get(2) {
                let output = self.expr(e, arr)?;
                let (oh, ow) = output.dims();
                return if oh >= ow {
                    self.pick(&output, n, 0, 1, 1)
                } else {
                    self.pick(&output, 0, n, 1, 1)
                };
            }
            return if vertical {
                self.pick(&table, n, w - 1, 1, 1)
            } else {
                self.pick(&table, h - 1, n, 1, 1)
            };
        }
        let pos = self.num(arg(a, 2)?, f)? as u32;
        if pos < 1 {
            return Err(Fault::Value);
        }
        if pos > if vertical { w } else { h } {
            return Err(Fault::Ref);
        }
        let approximate = if let Some(e) = a.get(3) {
            self.val(e, f)?.boolean()?
        } else {
            true
        };
        let n = self.find(&table, &key, vertical, i32::from(approximate), false, true)?;
        if vertical {
            self.pick(&table, n, pos - 1, 1, 1)
        } else {
            self.pick(&table, pos - 1, n, 1, 1)
        }
    }
}
