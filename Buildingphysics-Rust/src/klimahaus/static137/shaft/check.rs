use super::*;
fn all(values: &[Option<bool>]) -> Option<bool> {
    if values.contains(&Some(false)) {
        Some(false)
    } else if values.contains(&None) {
        None
    } else {
        Some(true)
    }
}
impl Entry {
    pub fn applicability(
        &self,
        kind: usize,
        usage: usize,
        apartments: Option<f64>,
    ) -> Option<bool> {
        if self.method == Method::Lower {
            return Some(true);
        }
        if matches!(kind, 3 | 4 | 8) || matches!(kind, 2 | 7) && self.renovation {
            return Some(true);
        }
        if kind == 0 {
            return None;
        }
        if self.method == Method::Open || !matches!(kind, 1 | 6) {
            return Some(false);
        }
        if usage == 0 {
            return None;
        }
        Some(
            (usage == 2 && !apartments.is_some_and(|x| x > 1.))
                || (self.row_house && matches!(usage, 2 | 3)),
        )
    }
    pub fn multiple(&self, usage: usize, apartments: Option<f64>) -> Option<bool> {
        if usage == 3 || apartments.is_some_and(|v| v > 1.) || self.multiple == Some(true) {
            return Some(true);
        }
        if usage == 0 || usage == 4 {
            return self.multiple;
        }
        Some(false)
    }
    pub fn evidence(&self, multiple: Option<bool>) -> Option<bool> {
        match self.method {
            Method::Lower => all(&[
                self.separates,
                self.perimeter_seal,
                self.wall_u.map(|u| u > 0. && u <= 0.8),
                match multiple {
                    Some(false) => Some(true),
                    Some(true) => self.unit_doors,
                    None => None,
                },
            ]),
            Method::Upper => all(&[self.separates, self.perimeter_seal]),
            Method::Open => all(&[self.open_lower, self.open_upper]),
        }
    }
}
pub(in crate::klimahaus::static137) fn read(
    out: &Plan,
    data: &[adjacent::Reading],
    kind: usize,
    usage: usize,
    apartments: Option<f64>,
) -> Vec<ResultRow> {
    let same = |a: f64, b: f64| (a - b).abs() <= 1e-7 + 1e-9 * b.abs();
    out.shafts
        .iter()
        .map(|pos| {
            let p = &pos.entry;
            let mut pieces = data.iter().filter(|x| x.link.source == pos.key);
            let covered = pieces.clone().map(|x| x.link.area).sum::<f64>();
            let replaced = out
                .shafts
                .iter()
                .filter(|x| x.key == pos.key && x.open())
                .map(|x| x.area)
                .sum::<f64>();
            let part = pieces.find(|q| {
                if pos.open() {
                    q.link.code == pos.id
                } else {
                    !out.shafts.iter().any(|e| e.id == q.link.code)
                }
            });
            let row = part.map(|x| x.link.row);
            let assembly = row.and_then(|i| match out.fields.get(&format!("{FLOOR}!D{i}"))? {
                Input::Text(text) => Some(text.clone()),
                _ => None,
            });
            let (u, factor) = (part.and_then(|x| x.u), part.and_then(|x| x.factor));
            let watts = u.zip(factor).map(|(a, b)| a * b * pos.area);
            let surface_ok = same(covered, pos.available)
                && part.is_some_and(|x| {
                    if pos.open() {
                        same(x.link.area, pos.area)
                    } else {
                        same(x.link.area, pos.available - replaced)
                            && x.link.area + 1e-8 >= pos.area
                    }
                });
            let transfer_ok = part.is_some_and(|x| x.verified && x.deducted == 0.)
                && if pos.open() {
                    u.is_some_and(|v| same(v, 2.))
                        && factor.is_some_and(|v| same(v, 1.))
                        && part
                            .and_then(|x| x.watts)
                            .is_some_and(|v| same(v, 2. * pos.area))
                } else {
                    u.is_some_and(|v| v > 0.) && factor.is_some_and(|v| same(v, 0.5))
                };
            let multiple = p.multiple(usage, apartments);
            ResultRow {
                position: pos.clone(),
                row,
                assembly,
                u,
                factor,
                watts,
                replaced,
                surface_ok,
                transfer_ok,
                scope: p.applicability(kind, usage, apartments),
                proof: p.evidence(multiple),
                multiple,
            }
        })
        .collect()
}
