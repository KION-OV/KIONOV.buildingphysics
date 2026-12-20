use super::*;

/// Explicit end-of-year discount series, including zero and negative real rates.
pub(super) fn factor(rate: f64, years: u32) -> Option<f64> {
    if rate <= -1. || years > 100 || !rate.is_finite() {
        return None;
    }
    number((1..=years).map(|k| (1. + rate).powi(-(k as i32))).sum())
}
fn check(log: &mut Vec<Test>, id: String, expected: Option<f64>, actual: Option<f64>) {
    let expected = expected.and_then(number);
    let actual = actual.and_then(number);
    let ok = expected
        .zip(actual)
        .is_some_and(|(x, y)| (x - y).abs() <= 1e-7 + 1e-9 * x.abs().max(y.abs()));
    log.push(Test {
        id,
        expected,
        actual,
        ok,
    });
}
fn sum(it: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    it.sum::<Option<f64>>().and_then(number)
}
impl Balance {
    pub(super) fn reconcile(&mut self) {
        let mut tests = Vec::new();
        let mut issues = Vec::new();
        if self.items.is_empty() {
            issues.push("invest".into());
        }
        if self.running.is_empty() {
            issues.push("running".into());
        }
        for i in &self.items {
            if i.name.trim().is_empty()
                || i.unit.is_none_or(|v| v < 0.)
                || i.amount.is_none_or(|v| v < 0.)
                || !i.years.is_some_and(|n| LIVES.contains(&n))
            {
                issues.push(format!("invest-{}", i.row));
            }
            check(
                &mut tests,
                format!("H{}", i.row),
                i.unit.zip(i.amount).map(|(x, y)| x * y),
                i.total,
            );
        }
        for i in &self.running {
            if i.excluded().is_some() {
                issues.push(format!("excluded-{}", i.row));
            }
            let [hours, wage] = [i.inputs[5], i.inputs[6]];
            if i.name.trim().is_empty()
                || i.inputs.iter().all(Option::is_none)
                || i.inputs.iter().flatten().any(|v| *v < 0.)
                || (hours.is_some() != wage.is_some() && hours.or(wage).is_some_and(|x| x != 0.))
            {
                issues.push(format!("running-{}", i.row));
            }
            check(
                &mut tests,
                format!("Q{}", i.row),
                Some(hours.unwrap_or_default() * wage.unwrap_or_default()),
                i.labour,
            );
        }
        for (ri, source) in [
            (6, 33),
            (7, 34),
            (9, 61),
            (10, 84),
            (11, 107),
            (12, 126),
            (13, 144),
            (14, 159),
        ] {
            let total = sum(self
                .items
                .iter()
                .filter(|v| group(v.row) == ri)
                .map(|v| v.total));
            check(
                &mut tests,
                format!("H{source}"),
                total,
                self.num(INVEST, &format!("H{source}")),
            );
            check(
                &mut tests,
                format!("G{ri}"),
                total,
                self.line(ri).and_then(|v| v.base),
            );
        }
        for (idx, row) in [26, 27, 28, 29, 30, 0, 31, 33, 34].into_iter().enumerate() {
            let v = sum(self.running.iter().map(|r| r.contribution(idx)));
            let addr = format!("{}166", (b'F' + idx as u8) as char);
            check(&mut tests, addr.clone(), v, self.num(OPERATE, &addr));
            if row > 0 {
                check(
                    &mut tests,
                    format!("G{row}"),
                    v,
                    self.line(row).and_then(|r| r.base),
                );
            }
        }
        for (r, paid) in [
            (
                14,
                self.parameter(14).unwrap_or_default() != 0.
                    || self.parameter(15).unwrap_or_default() != 0.,
            ),
            (17, self.parameter(17).unwrap_or_default() != 0.),
        ] {
            if paid
                && self
                    .num(ECON, &format!("E{r}"))
                    .is_none_or(|v| v <= 0. || v.fract() != 0.)
            {
                issues.push(format!("duration-{r}"))
            }
        }
        for row in [21, 22, 26, 27, 28, 29, 30, 31, 32] {
            if self.parameter(row).is_none_or(|v| v <= -1.) {
                issues.push(format!("rate-{row}"))
            }
        }
        if self.years.is_none() {
            issues.push("period".into())
        }
        if self.area.is_none() {
            issues.push("area".into())
        }
        let real = self
            .parameter(21)
            .zip(self.parameter(22))
            .and_then(|(i, m)| {
                if i > -1. {
                    number((m - i) / (1. + i))
                } else {
                    None
                }
            });
        check(&mut tests, "E23".into(), real, self.real_rate);
        self.calendar = self
            .years
            .zip(real)
            .zip(self.parameter(26))
            .and_then(|((n, r), p)| schedule::schedule(&self.items, n, p, r))
            .unwrap_or_default();
        let cal = &self.calendar;
        if !cal.is_empty() {
            check(
                &mut tests,
                "G22".into(),
                cal.last().map(|v| v.residual),
                self.line(22).and_then(|r| r.base),
            );
            check(
                &mut tests,
                "I185".into(),
                cal.last().map(|v| v.residual),
                self.num(INVEST, "I185"),
            );
            for (row, year) in (17..=21).zip([10, 15, 20, 25, 30]) {
                let expected = cal.get(year).map_or(0., |v| v.base);
                check(
                    &mut tests,
                    format!("G{row}"),
                    Some(expected),
                    self.line(row).and_then(|v| v.base),
                );
            }
            check(
                &mut tests,
                "calendar".into(),
                Some(cal.iter().map(|v| v.present).sum()),
                self.owner,
            );
        } else {
            issues.push("calendar".into());
        }
        for v in &self.lines {
            let n = match v.row {
                36 | 37 => {
                    let a = if v.row == 36 { "E14" } else { "E17" };
                    let years = count(self.num(ECON, a)).unwrap_or_default();
                    self.years.map(|y| years.min(y))
                }
                _ => self.years,
            };
            if v.row >= 26 {
                check(
                    &mut tests,
                    format!("J{}", v.row),
                    real.zip(n).and_then(|(r, y)| factor(r, y)),
                    v.factor,
                );
            }
            let expected = (|| {
                let growth = if matches!(v.row, 22 | 36 | 37) {
                    1.
                } else {
                    v.growth?
                };
                let f = if v.row >= 26 { v.factor? } else { 1. };
                Some(v.base? * growth * v.discount? * f)
            })();
            check(
                &mut tests,
                format!("{}{}", if v.row >= 26 { 'L' } else { 'K' }, v.row),
                expected,
                v.present,
            );
        }
        for (r, rate) in [(20, 14), (21, 15), (22, 0)] {
            let units = self.num(ECON, &format!("G{r}"));
            let price = self.parameter(rate).unwrap_or_default();
            check(
                &mut tests,
                format!("I{r}"),
                units.map(|u| -u * price),
                self.num(ECON, &format!("I{r}")),
            );
        }
        let gains = sum((20..=22).map(|r| self.num(ECON, &format!("I{r}"))));
        check(
            &mut tests,
            "G36".into(),
            gains,
            self.line(36).and_then(|v| v.base),
        );
        check(
            &mut tests,
            "G37".into(),
            Some(-self.parameter(17).unwrap_or_default()),
            self.line(37).and_then(|v| v.base),
        );
        for d in 0..5 {
            let q = |j: u8, r: u32| self.num(ECON, &format!("{}{r}", (b'G' + d + 5 * j) as char));
            let expected = |r| q(0, r).zip(q(1, r)).map(|(x, y)| x - y);
            for r in 4..=16 {
                check(
                    &mut tests,
                    format!("{}{r}", (b'Q' + d) as char),
                    expected(r),
                    q(2, r),
                );
            }
            for j in 0..3 {
                check(
                    &mut tests,
                    format!("sum-{}16", (b'G' + d + 5 * j) as char),
                    sum((4..=15).map(|r| q(j, r))),
                    q(j, 16),
                );
            }
        }
        check(
            &mut tests,
            "N41".into(),
            sum([self.initial, self.replacements, self.residual].into_iter()),
            self.owner,
        );
        check(
            &mut tests,
            "O41".into(),
            sum([self.operation, self.credits, self.energy].into_iter()),
            self.user,
        );
        check(
            &mut tests,
            "R45".into(),
            sum([self.owner, self.user].into_iter()),
            self.total,
        );
        self.issues = issues;
        self.checks = tests;
    }
}
