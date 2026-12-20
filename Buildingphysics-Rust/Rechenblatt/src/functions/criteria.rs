use super::*;
pub(super) fn wildcard(pattern: &str, text: &str) -> bool {
    if !pattern.contains(['*', '?', '~']) {
        return pattern.eq_ignore_ascii_case(text);
    }
    let p: Vec<char> = pattern.to_uppercase().chars().collect();
    let t: Vec<char> = text.to_uppercase().chars().collect();
    let (mut i, mut j) = (0, 0);
    let mut back = None;
    let mut steps = 0;
    while j < t.len() {
        steps += 1;
        if steps > 1_000_000 {
            return false;
        }
        match p.get(i) {
            Some('*') => {
                i += 1;
                back = Some((i, j));
            }
            Some('~') if p.get(i + 1) == t.get(j) => {
                i += 2;
                j += 1;
            }
            Some(x) if *x == '?' || *x == t[j] => {
                i += 1;
                j += 1;
            }
            _ => {
                if let Some((u, v)) = back {
                    i = u;
                    j = v + 1;
                    back = Some((i, j));
                } else {
                    return false;
                }
            }
        }
    }
    p[i..].iter().all(|&c| c == '*')
}
#[derive(Clone)]
struct Test {
    op: Op,
    target: Value,
}
impl Test {
    fn new(v: Value) -> Res<Self> {
        let mut op = Op::Eq;
        let target = match v {
            Value::Text(t) => {
                let mut s = &*t;
                for (prefix, cmp) in [
                    ("<>", Op::Ne),
                    (">=", Op::Ge),
                    ("<=", Op::Le),
                    ("=", Op::Eq),
                    (">", Op::Gt),
                    ("<", Op::Lt),
                ] {
                    if let Some(rest) = s.strip_prefix(prefix) {
                        op = cmp;
                        s = rest;
                        break;
                    }
                }
                if let Ok(n) = s.trim().replace(',', ".").parse::<f64>() {
                    n.into()
                } else if s.eq_ignore_ascii_case("TRUE") {
                    true.into()
                } else if s.eq_ignore_ascii_case("FALSE") {
                    false.into()
                } else {
                    s.into()
                }
            }
            Value::Error(e) => return Err(e),
            v => v.present(),
        };
        Ok(Self { op, target })
    }
    fn matches(&self, v: &Value) -> bool {
        if let (Value::Text(a), Value::Text(b)) = (&self.target, v) {
            if matches!(self.op, Op::Eq | Op::Ne) && a.contains(['*', '?', '~']) {
                return wildcard(a, b) == (self.op == Op::Eq);
            }
        }
        let mut value = v.clone();
        if matches!(self.target, Value::Number(_))
            && matches!(v, Value::Text(_))
            && matches!(self.op, Op::Eq | Op::Ne)
        {
            if let Ok(x) = v.number_coerced() {
                value = x.into();
            }
        }
        if value.is_empty() {
            return match &self.target {
                Value::Text(s) if s.is_empty() => matches!(self.op, Op::Eq | Op::Le | Op::Ge),
                _ => self.op == Op::Ne,
            };
        }
        if std::mem::discriminant(&value) != std::mem::discriminant(&self.target) {
            return self.op == Op::Ne;
        }
        value
            .ord(&self.target)
            .is_ok_and(|ord| self.op.compare(ord))
    }
}
impl Calculation<'_> {
    pub(super) fn conditional(&mut self, name: &str, a: &[Expr], f: Frame) -> Res<Item> {
        let plural = name.ends_with("IFS");
        let count = name.starts_with("COUNT");
        let at = usize::from(plural && !count);
        let mut criteria = Vec::new();
        let mut dims = None;
        let mut actual = None;
        let stop = if plural { a.len() } else { 2 };
        for i in (at..stop).step_by(2) {
            let range = self.expr(arg(a, i)?, f)?;
            let shape = range.dims();
            if dims.is_some_and(|s| s != shape) {
                return Err(Fault::Value);
            }
            dims = Some(shape);
            actual = Some(self.bounds(&range));
            let test = Test::new(self.val(arg(a, i + 1)?, f)?)?;
            criteria.push((range, test));
        }
        let (h, w) = actual.ok_or(Fault::Value)?;
        let sum_range = if count {
            None
        } else if plural {
            Some(self.expr(arg(a, 0)?, f)?)
        } else if let Some(e) = a.get(2) {
            Some(self.expr(e, f)?)
        } else {
            None
        };
        let sum_range = if let Some(ref s) = sum_range {
            if plural && Some(s.dims()) != dims {
                return Err(Fault::Value);
            }
            if let Item::Range(x) = s {
                Item::Range(Rect {
                    rows: h,
                    cols: w,
                    ..*x
                })
            } else {
                s.clone()
            }
        } else {
            criteria[0].0.clone()
        };
        let mut n = 0u64;
        let mut total = 0.;
        let (full_r, full_c) = dims.ok_or(Fault::Value)?;
        if count && criteria.iter().all(|(_, test)| test.matches(&Value::Empty)) {
            n = full_r as u64 * full_c as u64 - h as u64 * w as u64;
        }
        // Repeated SUMIF and COUNTIFS often use one month as their
        // first condition. Preserve row-major summation order and continue
        // to test all further conditions and the actual output column.
        let (first, test) = &criteria[0];
        let index = if test.op == Op::Eq && w == 1 && first.dims() == (h, w) {
            self.search_key(first, &test.target)
        } else {
            None
        };
        let saved = index.and_then(|key| self.scans.rows(key));
        let mut matched = Vec::new();
        let size = saved.as_ref().map_or(h, |v| v.len() as u32);
        for at in 0..size {
            let r = saved.as_ref().map_or(at, |v| v[at as usize]);
            'cell: for c in 0..w {
                if saved.is_none() {
                    if !test.matches(&self.at(first, r, c)?) {
                        continue 'cell;
                    }
                    if index.is_some() {
                        matched.push(r);
                    }
                }
                for (range, test) in &criteria[1..] {
                    if !test.matches(&self.at(range, r, c)?) {
                        continue 'cell;
                    }
                }
                if count {
                    n += 1;
                    continue;
                }
                match self.at(&sum_range, r, c)? {
                    Value::Number(x) => {
                        total += x;
                        n += 1;
                    }
                    Value::Error(e) => return Err(e),
                    _ => (),
                }
            }
        }
        // Never install a truncated list if a tested cell or sum failed.
        if let Some(key) = index
            && saved.is_none()
        {
            self.scans.remember_rows(key, matched);
        }
        Ok(if count {
            n as f64
        } else if name.starts_with("AVERAGE") {
            if n == 0 {
                return Err(Fault::Div0);
            }
            total / n as f64
        } else {
            total
        }
        .into())
    }
    fn field(&mut self, db: &Item, label: Value) -> Res<u32> {
        if let Some(i) = label.number() {
            if i > 0. && i <= db.dims().1 as f64 {
                return Ok(i as u32 - 1);
            }
        }
        for c in 0..db.dims().1 {
            if self.at(db, 0, c)?.ord(&label)?.is_eq() {
                return Ok(c);
            }
        }
        Err(Fault::Value)
    }
    pub(super) fn database(&mut self, name: &str, a: &[Expr], f: Frame) -> Res<Item> {
        let db = self.expr(arg(a, 0)?, f)?;
        let label = self.val(arg(a, 1)?, f)?;
        let field = self.field(&db, label)?;
        let criteria = self.expr(arg(a, 2)?, f)?;
        let (h, w) = self.bounds(&criteria);
        let mut rules = Vec::new();
        for r in 1..h {
            let mut and = Vec::new();
            for c in 0..w {
                let target = self.at(&criteria, r, c)?;
                if target.is_empty() {
                    continue;
                }
                let header = self.at(&criteria, 0, c)?;
                and.push((self.field(&db, header)?, Test::new(target)?));
            }
            rules.push(and);
        }
        let mut out: Option<f64> = None;
        for r in 1..self.bounds(&db).0 {
            'choice: for rule in &rules {
                for (col, test) in rule {
                    if !test.matches(&self.at(&db, r, *col)?) {
                        continue 'choice;
                    }
                }
                if let Some(x) = self.at(&db, r, field)?.number() {
                    out = Some(if name == "DMIN" {
                        out.unwrap_or(x).min(x)
                    } else {
                        out.unwrap_or(x).max(x)
                    });
                }
                break;
            }
        }
        Ok(out.unwrap_or(0.).into())
    }
}
