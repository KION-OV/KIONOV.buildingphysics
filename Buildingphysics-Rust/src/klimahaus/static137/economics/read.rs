use super::*;

struct Trace<'a, 'b, 'c> {
    t: &'a Template,
    calc: &'b mut Calculation<'c>,
    inputs: BTreeMap<String, Input>,
    values: BTreeMap<String, Input>,
    errors: BTreeMap<String, String>,
}
impl Trace<'_, '_, '_> {
    fn cell(&mut self, sh: &str, addr: &str) -> Option<Input> {
        let id = format!("{sh}!{addr}");
        let k = self.t.book.key(sh, addr).ok()?;
        let v = match Input::from_value(self.calc.value(k)) {
            Ok(v) => v,
            Err(e) => {
                self.errors.insert(id, e.to_string());
                return None;
            }
        };
        if matches!(&v, Input::Blank) || matches!(&v,Input::Text(s) if s.trim().is_empty()) {
            return None;
        }
        if self.t.book.is_formula(k) {
            if matches!(&v, Input::Number(_)) || (sh == COST && addr == "S45") {
                self.values.insert(id, v.clone());
            }
        } else {
            self.inputs.insert(id, v.clone());
        }
        Some(v)
    }
    fn n(&mut self, sh: &str, col: char, row: u32) -> Option<f64> {
        self.cell(sh, &format!("{col}{row}"))?
            .number()
            .and_then(number)
    }
    fn name(&mut self, sh: &str, row: u32) -> String {
        self.cell(sh, &format!("E{row}"))
            .map(|v| v.display())
            .unwrap_or_default()
    }
    fn items(&mut self) -> Vec<Item> {
        let mut items = Vec::new();
        for row in services::rows(self.t, services::BUDGET, 1) {
            let name = self.name(INVEST, row);
            let unit = self.n(INVEST, 'F', row);
            let amount = self.n(INVEST, 'G', row);
            let life = self.n(INVEST, 'I', row);
            if name.is_empty() && unit.is_none() && amount.is_none() && life.is_none() {
                continue;
            }
            let total = self.n(INVEST, 'H', row);
            items.push(Item {
                row,
                name,
                unit,
                amount,
                years: count(life),
                total,
            });
        }
        items
    }
    fn running(&mut self) -> Vec<Running> {
        let mut running = Vec::new();
        for row in services::rows(self.t, services::BUDGET, 2) {
            let name = self.name(OPERATE, row);
            let inputs = std::array::from_fn(|i| self.n(OPERATE, (b'F' + i as u8) as char, row));
            if name.is_empty() && inputs.iter().all(Option::is_none) {
                continue;
            }
            let labour = self.n(OPERATE, 'Q', row);
            let mut item = Running {
                row,
                name,
                inputs,
                labour,
                annual: None,
            };
            item.annual = item.annual_cost();
            running.push(item);
        }
        running
    }
    fn details(&mut self) {
        for row in 3..=12 {
            self.n(ECON, 'D', row);
            self.n(ECON, 'E', row);
        }
        for row in [14, 15, 17, 20, 21, 22, 23, 24, 26, 27, 28, 29, 30, 31, 32] {
            if !matches!(row, 23 | 24) {
                self.n(ECON, 'D', row);
            }
            if row != 15 {
                self.n(ECON, 'E', row);
            }
        }
        for row in 4..=16 {
            for col in 'G'..='U' {
                self.n(ECON, col, row);
            }
        }
        for row in 20..=22 {
            for col in 'G'..='I' {
                self.n(ECON, col, row);
            }
        }
        self.n(ECON, 'I', 23);
        for row in [33, 34, 61, 84, 107, 126, 144, 159, 160] {
            self.n(INVEST, 'H', row);
        }
        for col in 'J'..='R' {
            for row in [168, 169, 170, 175, 176, 177, 179, 181, 183, 184] {
                self.n(INVEST, col, row);
            }
        }
        for row in [184, 185] {
            self.n(INVEST, 'I', row);
        }
        for col in 'F'..='N' {
            self.n(OPERATE, col, 166);
        }
        for row in 45..=54 {
            for col in RECORD_COLS {
                self.cell(COST, &format!("{col}{row}"));
            }
        }
        for col in 'N'..='S' {
            self.cell(COST, &format!("{col}45"));
        }
    }
}

pub(in crate::klimahaus::static137) fn read(t: &Template, calc: &mut Calculation<'_>) -> Balance {
    let mut d = Trace {
        t,
        calc,
        inputs: BTreeMap::new(),
        values: BTreeMap::new(),
        errors: BTreeMap::new(),
    };
    let items = d.items();
    let running = d.running();
    d.details();
    let lines = OWNER
        .into_iter()
        .chain(USER)
        .map(|row| {
            let mut v = |col| d.n(COST, col, row);
            Line {
                row,
                base: v('G'),
                growth: if matches!(row, 36 | 37) { None } else { v('H') },
                discount: v('I'),
                factor: if row >= 26 { v('J') } else { None },
                present: v(if row >= 26 { 'L' } else { 'K' }),
            }
        })
        .collect::<Vec<_>>();
    let sum = |a, b| {
        lines
            .iter()
            .filter(|v| (a..=b).contains(&v.row))
            .map(|v| v.present)
            .sum::<Option<f64>>()
            .and_then(number)
    };
    let years = count(d.n(ECON, 'E', 20)).filter(|n| PERIODS.contains(n));
    let real_rate = d.n(ECON, 'E', 23);
    // F10 is already compared as part of the building balance.
    let area = t
        .book
        .key(OBJECT, "F10")
        .ok()
        .and_then(|k| Input::from_value(d.calc.value(k)).ok())
        .and_then(|v| v.number())
        .filter(|v| *v > 0.);
    let owner = d.n(COST, 'N', 41);
    let user = d.n(COST, 'O', 41);
    let total = d.n(COST, 'R', 45);
    let specific = total.zip(area).and_then(|(v, s)| number(v / s));
    let annuity = total
        .zip(real_rate)
        .zip(years)
        .and_then(|((v, r), n)| number(v / checks::factor(r, n)?));
    let mut b = Balance {
        initial: sum(6, 14),
        replacements: sum(17, 21),
        residual: sum(22, 22),
        operation: sum(26, 34),
        credits: sum(36, 37),
        energy: sum(39, 43),
        items,
        linked: vec![],
        running,
        lines,
        owner,
        user,
        total,
        specific,
        annuity,
        area,
        years,
        real_rate,
        inputs: d.inputs,
        values: d.values,
        errors: d.errors,
        calendar: Vec::new(),
        issues: Vec::new(),
        checks: Vec::new(),
    };
    b.reconcile();
    b
}
