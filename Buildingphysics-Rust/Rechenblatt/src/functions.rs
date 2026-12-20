use crate::{
    eval::*,
    syntax::{Expr, Op},
    value::*,
};
use chrono::{Datelike, NaiveDate};
mod aggregate;
mod criteria;
mod lookup;

fn arg(args: &[Expr], i: usize) -> Res<&Expr> {
    args.get(i).ok_or(Fault::Value)
}
fn default_val(args: &[Expr], i: usize) -> Option<&Expr> {
    args.get(i).filter(|x| !matches!(x, Expr::Missing))
}
fn rounding(x: f64, d: f64, mode: &str) -> Res<f64> {
    if d > 308. {
        return Ok(x);
    }
    if d < -308. {
        return if mode == "ROUNDUP" && x != 0. {
            Err(Fault::Num)
        } else {
            Ok(0.)
        };
    }
    let m = 10f64.powi(d.trunc() as i32);
    let z = x * m;
    if !z.is_finite() {
        return Ok(x);
    }
    let rounded = if (z - z.round()).abs() < 1e-14 * z.abs().min(1e8) {
        z.round()
    } else {
        z
    };
    let n = match mode {
        "ROUNDUP" => rounded.abs().ceil().copysign(x),
        "ROUNDDOWN" => rounded.trunc(),
        _ => (rounded.abs() + 1e-14 * rounded.abs().min(1e8))
            .round()
            .copysign(x),
    };
    Ok(n / m)
}
impl Calculation<'_> {
    pub(crate) fn function(&mut self, name: &str, a: &[Expr], f: Frame) -> Res<Item> {
        let num = |this: &mut Self, i| this.num(arg(a, i)?, f);
        match name {
            "TRUE" | "FALSE" => Ok((name == "TRUE").into()),
            "PI" => Ok(std::f64::consts::PI.into()),
            "NA" => Err(Fault::Na),
            "REGEXEXTRACT" => {
                let text = self.val(arg(a, 0)?, f)?.text()?;
                let pattern = self.val(arg(a, 1)?, f)?.text()?;
                let mode = if let Some(e) = default_val(a, 2) {
                    self.num(e, f)? as i32
                } else {
                    0
                };
                let insensitive = if let Some(e) = default_val(a, 3) {
                    self.val(e, f)?.boolean()?
                } else {
                    false
                };
                if pattern.len() > 2048 || text.len() > 65536 {
                    return Err(Fault::Budget);
                }
                let re = fancy_regex::RegexBuilder::new(&pattern)
                    .case_insensitive(insensitive)
                    .delegate_size_limit(1024 * 1024)
                    .backtrack_limit(100_000)
                    .build()
                    .map_err(|_| Fault::Unsupported("regex dialect".into()))?;
                match mode {
                    0 => Ok(Value::from(
                        re.find(text.as_str())
                            .map_err(|_| Fault::Budget)?
                            .ok_or(Fault::Na)?
                            .as_str(),
                    )
                    .into()),
                    1 => {
                        let rows: Vec<_> = re
                            .find_iter(text.as_str())
                            .map(|m| {
                                m.map(|m| Value::from(m.as_str()))
                                    .map_err(|_| Fault::Budget)
                            })
                            .collect::<Res<_>>()?;
                        if rows.is_empty() {
                            return Err(Fault::Na);
                        }
                        Ok(Item::Array(rows.len() as u32, 1, rows))
                    }
                    2 => {
                        let captures = re
                            .captures(text.as_str())
                            .map_err(|_| Fault::Budget)?
                            .ok_or(Fault::Na)?;
                        let cols: Vec<_> = (1..re.captures_len())
                            .map(|i| Value::from(captures.get(i).map_or("", |m| m.as_str())))
                            .collect();
                        if cols.is_empty() {
                            return Err(Fault::Na);
                        }
                        Ok(Item::Array(1, cols.len() as u32, cols))
                    }
                    _ => Err(Fault::Value),
                }
            }
            "VALUE" => {
                let v = self.val(arg(a, 0)?, f)?;
                if let Value::Text(t) = &v {
                    if t.contains(',') && !t.contains('.') {
                        return Ok(Value::from(t.replace(',', ".")).number_coerced()?.into());
                    }
                }
                Ok(v.number_coerced()?.into())
            }
            "NOW" => Ok(self.now.into()),
            "RAND" => {
                let mut n = self.random;
                n ^= n << 13;
                n ^= n >> 7;
                n ^= n << 17;
                self.random = n;
                Ok(((n >> 11) as f64 / 9007199254740992.).into())
            }
            "IF" => {
                let test = self.argument(arg(a, 0)?, f)?;
                if f.array && test.multiple() {
                    let yes = self.argument(arg(a, 1)?, f)?;
                    let no = if let Some(e) = a.get(2) {
                        self.argument(e, f)?
                    } else {
                        false.into()
                    };
                    return self.elementwise(&[test, yes, no], f, |args| {
                        Ok(args[if args[0].boolean()? { 1 } else { 2 }]
                            .clone()
                            .present())
                    });
                }
                let index = if self.scalar(&test, f)?.boolean()? {
                    1
                } else {
                    2
                };
                if let Some(branch) = a.get(index) {
                    self.expr(branch, f)
                } else {
                    Ok(false.into())
                }
            }
            "IFS" => {
                if !(2..=254).contains(&a.len()) || !a.len().is_multiple_of(2) {
                    return Err(Fault::Value);
                }
                // IFS evaluates its arguments, like a regular function. Native
                // spreadsheet errors only propagate from a tested condition or
                // a selected result. Engine failures must remain visible.
                let items = a
                    .iter()
                    .map(|arg| self.argument(arg, f))
                    .collect::<Res<Vec<_>>>()?;
                self.elementwise(&items, f, |values| {
                    for pair in values.chunks_exact(2) {
                        if pair[0].boolean()? {
                            return Ok(pair[1].clone().present());
                        }
                    }
                    Err(Fault::Na)
                })
            }
            "IFERROR" | "IFNA" => {
                let x = self.argument(arg(a, 0)?, f)?;
                let error =
                    |v: &Value| matches!(v,Value::Error(e) if name=="IFERROR"||e==&Fault::Na);
                if f.array && x.multiple() {
                    let alt = self.argument(arg(a, 1)?, f)?;
                    return self.elementwise(&[x, alt], f, |args| {
                        Ok(if error(&args[0]) {
                            args[1].clone()
                        } else {
                            args[0].clone()
                        })
                    });
                }
                let v = self.scalar(&x, f)?;
                if error(&v) {
                    self.expr(arg(a, 1)?, f)
                } else {
                    Ok(v.into())
                }
            }
            "CHOOSE" => {
                let idx = num(self, 0)? as usize;
                if idx == 0 {
                    return Err(Fault::Value);
                }
                self.expr(arg(a, idx)?, f)
            }
            "AND" | "OR" => {
                let mut res = None;
                for e in a {
                    let it = self.expr(e, f)?;
                    let (h, w) = self.bounds(&it);
                    for row in 0..h {
                        for col in 0..w {
                            let v = self.at(&it, row, col)?;
                            if !matches!(it, Item::Val(_))
                                && matches!(v, Value::Text(_) | Value::Empty)
                            {
                                continue;
                            }
                            let b = v.boolean()?;
                            res = Some(if name == "AND" {
                                res.unwrap_or(true) && b
                            } else {
                                res.unwrap_or(false) || b
                            });
                        }
                    }
                }
                Ok(Item::from(res.ok_or(Fault::Value)?))
            }
            "INDIRECT" => {
                if let Some(mode) = default_val(a, 1) {
                    if !self.val(mode, f)?.boolean()? {
                        return Err(Fault::Unsupported("R1C1".into()));
                    }
                }
                let text = self.val(arg(a, 0)?, f)?.text()?;
                self.indirect(&text, f)
            }
            "OFFSET" => {
                let base = self.expr(arg(a, 0)?, f)?.rect()?;
                let row = base
                    .start
                    .row
                    .checked_add_signed(num(self, 1)? as i32)
                    .ok_or(Fault::Ref)?;
                let col = base
                    .start
                    .col
                    .checked_add_signed(num(self, 2)? as i32)
                    .ok_or(Fault::Ref)?;
                let rows = if a.len() > 3 {
                    num(self, 3)? as u32
                } else {
                    base.rows
                };
                let cols = if a.len() > 4 {
                    num(self, 4)? as u32
                } else {
                    base.cols
                };
                if row == 0
                    || col == 0
                    || rows == 0
                    || cols == 0
                    || row.saturating_add(rows - 1) > 1_048_576
                    || col.saturating_add(cols - 1) > 16_384
                {
                    return Err(Fault::Ref);
                }
                Ok(Item::Range(Rect {
                    start: crate::Key {
                        row,
                        col,
                        ..base.start
                    },
                    rows,
                    cols,
                }))
            }
            "ROWS" | "COLUMNS" => {
                let (r, c) = self.expr(arg(a, 0)?, f)?.dims();
                Ok((if name == "ROWS" { r } else { c } as f64).into())
            }
            "ROW" | "COLUMN" => {
                let x = if let Some(e) = a.first() {
                    self.expr(e, f)?.rect()?
                } else {
                    Rect::one(f.id)
                };
                let (start, len) = if name == "ROW" {
                    (x.start.row, x.rows)
                } else {
                    (x.start.col, x.cols)
                };
                if !f.array || len == 1 {
                    return Ok((start as f64).into());
                }
                let (h, w) = if name == "ROW" { (len, 1) } else { (1, len) };
                let mut values = self.allocate((h, w))?;
                values.extend((start..start + len).map(|k| Value::from(k as f64)));
                Ok(Item::Array(h, w, values))
            }
            "CELL" => {
                let t = self.val(arg(a, 0)?, f)?.text()?;
                let k = if let Some(e) = a.get(1) {
                    self.expr(e, f)?.rect()?.start
                } else {
                    f.id
                };
                match t.to_ascii_lowercase().as_str() {
                    "row" => Ok((k.row as f64).into()),
                    "col" => Ok((k.col as f64).into()),
                    "contents" => Ok(self.value(k).into()),
                    _ => Err(Fault::Unsupported("CELL format".into())),
                }
            }
            "SUM" | "MIN" | "MAX" | "COUNT" | "COUNTA" | "COUNTBLANK" | "AVERAGE" | "LARGE"
            | "SMALL" | "AGGREGATE" | "SUMPRODUCT" => self.aggregate(name, a, f),
            "SUMIF" | "SUMIFS" | "COUNTIF" | "COUNTIFS" | "AVERAGEIF" | "AVERAGEIFS" => {
                self.conditional(name, a, f)
            }
            "DMAX" | "DMIN" => self.database(name, a, f),
            "VLOOKUP" | "HLOOKUP" | "LOOKUP" | "XLOOKUP" | "MATCH" | "INDEX" => {
                self.lookup(name, a, f)
            }
            "CONCATENATE" | "CONCAT" => {
                let mut text = String::new();
                for e in a {
                    let v = self.val(e, f)?;
                    text.push_str(&v.text()?);
                    if text.len() > 131072 {
                        return Err(Fault::Value);
                    }
                }
                Ok(Value::from(text).into())
            }
            "ABS" | "ROUND" | "ROUNDDOWN" | "ROUNDUP" | "INT" | "MOD" | "RADIANS" | "DEGREES"
            | "SQRT" | "POWER" | "SIN" | "COS" | "TAN" | "SINH" | "COSH" | "ATAN" | "EXP"
            | "LN" | "LOG" | "MONTH" | "LEN" | "NOT" | "ISERR" | "ISERROR" | "ISNUMBER"
            | "ISBLANK" | "ISTEXT" | "ISNA" | "ISLOGICAL" => {
                let mut args = Vec::with_capacity(a.len());
                for e in a {
                    args.push(self.argument(e, f)?)
                }
                let later = self.book.date1904;
                self.elementwise(&args, f, |v| {
                    let first = v.first().ok_or(Fault::Value)?;
                    match name {
                        "ISERR" => {
                            return Ok(matches!(first,Value::Error(e) if e!=&Fault::Na).into());
                        }
                        "ISERROR" => return Ok(matches!(first, Value::Error(_)).into()),
                        "ISNUMBER" => return Ok(matches!(first, Value::Number(_)).into()),
                        "ISTEXT" => return Ok(matches!(first, Value::Text(_)).into()),
                        "ISBLANK" => return Ok(first.is_empty().into()),
                        "ISNA" => return Ok(matches!(first, Value::Error(Fault::Na)).into()),
                        "ISLOGICAL" => return Ok(matches!(first, Value::Bool(_)).into()),
                        "NOT" => return Ok((!first.boolean()?).into()),
                        "LEN" => return Ok((first.text()?.encode_utf16().count() as f64).into()),
                        _ => (),
                    }
                    let x = first.number_coerced()?;
                    let y = || v.get(1).ok_or(Fault::Value)?.number_coerced();
                    let n = match name {
                        "RADIANS" => x.to_radians(),
                        "DEGREES" => x.to_degrees(),
                        "INT" => x.floor(),
                        "ABS" => x.abs(),
                        "SQRT" => x.sqrt(),
                        "POWER" => crate::power::power(x, y()?)?,
                        "SIN" => crate::real::sin(x),
                        "COS" => crate::real::cos(x),
                        "TAN" => x.tan(),
                        "SINH" => crate::real::sinh(x),
                        "COSH" => crate::real::cosh(x),
                        "ATAN" => x.atan(),
                        "EXP" => crate::real::exp(x),
                        "LN" => crate::real::ln(x),
                        "LOG" => x.log(if v.len() > 1 { y()? } else { 10. }),
                        "MOD" => {
                            let d = y()?;
                            if d == 0. {
                                return Err(Fault::Div0);
                            }
                            x - d * (x / d).floor()
                        }
                        "ROUND" | "ROUNDUP" | "ROUNDDOWN" => rounding(x, y()?, name)?,
                        "MONTH" => {
                            if !(0. ..=2958465.99999).contains(&x) {
                                return Err(Fault::Num);
                            }
                            if !later && x < 1. {
                                1.
                            } else if !later && (60. ..61.).contains(&x) {
                                2.
                            } else {
                                let start = if later {
                                    NaiveDate::from_ymd_opt(1904, 1, 1)
                                } else if x < 60. {
                                    NaiveDate::from_ymd_opt(1899, 12, 31)
                                } else {
                                    NaiveDate::from_ymd_opt(1899, 12, 30)
                                };
                                start
                                    .unwrap()
                                    .checked_add_days(chrono::Days::new(x as u64))
                                    .ok_or(Fault::Num)?
                                    .month() as f64
                            }
                        }
                        _ => return Err(Fault::Unsupported(name.into())),
                    };
                    Ok(Value::from(n))
                })
            }
            _ => Err(Fault::Unsupported(name.into())),
        }
    }
}
