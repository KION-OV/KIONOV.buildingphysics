use super::*;
impl Calculation<'_> {
    pub(super) fn aggregate(&mut self, mut name: &str, mut a: &[Expr], f: Frame) -> Res<Item> {
        let arr = Frame { array: true, ..f };
        let mut ignore = false;
        if name == "AGGREGATE" {
            let fun = self.num(arg(a, 0)?, f)? as i32;
            let opts = self.num(arg(a, 1)?, f)? as i32;
            ignore = matches!(opts, 2 | 3 | 6 | 7);
            if matches!(opts, 1 | 3 | 5 | 7) {
                return Err(Fault::Unsupported("hidden rows".into()));
            }
            name = match fun {
                1 => "AVERAGE",
                2 => "COUNT",
                3 => "COUNTA",
                4 => "MAX",
                5 => "MIN",
                9 => "SUM",
                14 => "LARGE",
                15 => "SMALL",
                _ => return Err(Fault::Unsupported("aggregate type".into())),
            };
            a = &a[2..];
        }
        if name == "SUMPRODUCT" {
            let mut arrays = Vec::new();
            for e in a {
                arrays.push(self.expr(e, arr)?);
            }
            let dims = self.bounds(arrays.first().ok_or(Fault::Value)?);
            if !arrays.iter().all(|it| self.bounds(it) == dims) {
                return Err(Fault::Value);
            }
            let mut sum = 0.;
            for r in 0..dims.0 {
                for c in 0..dims.1 {
                    let mut p = 1.;
                    for x in &arrays {
                        p *= match self.at(x, r, c)? {
                            Value::Number(n) => n,
                            Value::Error(e) => return Err(e),
                            _ => 0.,
                        };
                    }
                    sum += p;
                }
            }
            return Ok(sum.into());
        }
        let order = matches!(name, "SMALL" | "LARGE");
        let mut samples = Vec::new();
        let mut tally = 0u64;
        let mut previous = 0.;
        let mut sum = 0.;
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let scope = if order { &a[..a.len().min(1)] } else { a };
        for e in scope {
            let it = self.argument(e, if order { arr } else { f })?;
            let (h, w) = self.bounds(&it);
            let direct = matches!(it, Item::Val(_));
            // An exact range may be shared by thousands of translated formulas.
            // Only reuse a completed single-range scan. Arrays, scalar arguments,
            // dynamic spill sheets, errors and mixed arguments keep their normal path.
            let shared = match &it {
                Item::Range(rect)
                    if scope.len() == 1
                        && !ignore
                        && matches!(name, "MIN" | "MAX")
                        && u64::from(h) * u64::from(w) >= 64
                        && !self.book.dynamic.contains_key(&rect.start.sheet) =>
                {
                    let key = (rect.start, h, w);
                    if let Some(&(lo, hi)) = self.scans.extrema.get(&key) {
                        return Ok((if name == "MIN" { lo } else { hi }).into());
                    }
                    Some(key)
                }
                _ => None,
            };
            if name == "COUNTBLANK" {
                let (r, c) = it.dims();
                tally += r as u64 * c as u64 - h as u64 * w as u64;
            }
            for r in 0..h {
                for c in 0..w {
                    let v = self.at(&it, r, c)?;
                    if name == "COUNTBLANK" {
                        tally +=
                            u64::from(v.is_empty() || matches!(v,Value::Text(s) if s.is_empty()));
                        continue;
                    }
                    if name == "COUNTA" {
                        tally += u64::from(!v.is_empty());
                        continue;
                    }
                    let x = match v {
                        Value::Number(n) => n,
                        Value::Error(_) if ignore || name == "COUNT" => continue,
                        Value::Error(e) => return Err(e),
                        Value::Text(_) | Value::Bool(_) if direct => match v.number_coerced() {
                            Err(_) if name == "COUNT" => continue,
                            other => other?,
                        },
                        _ => continue,
                    };
                    tally += 1;
                    if order {
                        if samples.len() > 2_000_000 {
                            return Err(Fault::Budget);
                        }
                        samples.push(x)
                    }
                    previous = sum;
                    sum += x;
                    min = min.min(x);
                    max = max.max(x);
                }
            }
            if let Some(key) = shared
                && self.scans.extrema.len() < 4096
            {
                self.scans
                    .extrema
                    .insert(key, if tally == 0 { (0., 0.) } else { (min, max) });
            }
        }
        Ok(match name {
            "COUNT" | "COUNTBLANK" | "COUNTA" => (tally as f64).into(),
            "SUM" => crate::syntax::finish_sum(previous, sum).into(),
            "MAX" | "MIN" if tally == 0 => 0f64.into(),
            "MAX" => max.into(),
            "MIN" => min.into(),
            "AVERAGE" => {
                if tally == 0 {
                    return Err(Fault::Div0);
                } else {
                    (crate::syntax::finish_sum(previous, sum) / tally as f64).into()
                }
            }
            "LARGE" | "SMALL" => {
                let k = self.expr(arg(a, 1)?, f)?;
                samples.sort_unstable_by(f64::total_cmp);
                self.elementwise(&[k], f, |args| {
                    let i = args[0].number_coerced()?.ceil() as usize;
                    if i == 0 || i > samples.len() {
                        return Err(Fault::Num);
                    }
                    Ok(samples[if name == "SMALL" {
                        i - 1
                    } else {
                        samples.len() - i
                    }]
                    .into())
                })?
            }
            _ => return Err(Fault::Value),
        })
    }
}
