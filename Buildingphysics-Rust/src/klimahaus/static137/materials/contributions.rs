//! Attribute only the variable share of the Nature index. Its intercept,
//! the two truncations and the product bonus belong to the building.
use super::*;

pub const ICC_OFFSET: f64 = (-50. + 50. - 60.) / 3.;

impl Impact {
    // Nature rows 26, 28, 30, before the three building-wide offsets.
    fn variable(self, net: f64) -> Option<[f64; 3]> {
        if !net.is_finite() || net <= 0. {
            return None;
        }
        let values = [self.penrt / net / 20., self.gwp / net, self.ap / net * 200.];
        values.iter().all(|v| v.is_finite()).then_some(values)
    }
    pub(super) fn indices(self, net: f64) -> Option<[f64; 3]> {
        let [e, g, a] = self.variable(net)?;
        Some([e - 50., g + 50., a - 60.])
    }
    pub fn contribution(self, net: f64) -> Option<f64> {
        let score = self.variable(net)?.iter().sum::<f64>() / 3.;
        score.is_finite().then_some(score)
    }
}

// Groups and members always refer to the current take-off. Keep indices so
// that even repeated materials and individual openings remain selectable.
#[derive(Debug)]
pub struct ProductImpact {
    pub product: String,
    pub members: Vec<usize>,
    pub production: Impact,
    pub lifecycle: Impact,
    pub first: f64,
    pub points: f64,
}
#[derive(Debug)]
pub struct Contributions {
    pub groups: Vec<ProductImpact>,
    pub net: f64,
    pub indices: [f64; 3],
    pub gross: f64,
    pub before_bonus: f64,
    pub bonus: f64,
    pub icc: f64,
}
pub(super) fn distance(l: Lang, icc: f64) -> String {
    let d = icc - 250.;
    if d == 0. {
        return l.t("Grenze erreicht", "Limite raggiunto").into();
    }
    let unit = if d.abs() == 1. {
        l.t("Punkt", "punto")
    } else {
        l.t("Punkte", "punti")
    };
    let side = if d > 0. {
        l.t("über", "sopra")
    } else {
        l.t("unter", "sotto")
    };
    format!("{} {unit} {side} 250", l.num(d.abs(), 0))
}
impl Contributions {
    pub fn title(&self, l: Lang) -> String {
        format!("ICC {}   ·   {}", l.num(self.icc, 0), distance(l, self.icc))
    }
}
fn close(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-6 + 1e-9 * a.abs().max(b.abs())
}
impl Balance {
    /// Compare the independent take-off with Nature. The product bonus is
    /// taken from the reconciled survey. This is not a check of certificates.
    pub fn contributions(
        &self,
        products: Option<&review::products::Summary>,
    ) -> Option<Contributions> {
        use review::products::icc_whole;
        let s = products?;
        if self.period != PERIOD || !self.verified() || !s.reconciled {
            return None;
        }
        let net = self.heated?;
        let initial = self.production?.indices(net)?;
        let indices = self.lifecycle?.indices(net)?;
        let bonus = s.score("K49")?;
        if !(-100.0..=0.).contains(&bonus)
            || !close(bonus, (s.score("K43")? + s.score("K47")?).max(-100.))
        {
            return None;
        }
        let start = initial.iter().sum::<f64>() / 3.;
        let before_bonus = icc_whole(indices.iter().sum::<f64>() / 3.);
        let icc = icc_whole(before_bonus + bonus);
        for (addr, value) in [
            ("K26", initial[0]),
            ("K28", initial[1]),
            ("K30", initial[2]),
            ("L26", indices[0]),
            ("L28", indices[1]),
            ("L30", indices[2]),
            ("K34", start),
            ("L34", before_bonus),
            ("K53", start + bonus),
            ("L53", icc),
        ] {
            if !close(s.score(addr)?, value) {
                return None;
            }
        }
        let mut map = BTreeMap::<&str, Vec<usize>>::new();
        for (i, e) in self.entries.iter().enumerate() {
            if e.product.trim().is_empty() {
                return None;
            }
            e.production?.contribution(net)?;
            e.lifecycle?.contribution(net)?;
            map.entry(&e.product).or_default().push(i);
        }
        let mut groups = Vec::with_capacity(map.len());
        let mut sum = [Impact::default(); 2];
        for (product, members) in map {
            let mut production = Impact::default();
            let mut lifecycle = Impact::default();
            for &i in &members {
                production = production.add(self.entries[i].production?);
                lifecycle = lifecycle.add(self.entries[i].lifecycle?);
            }
            sum[0] = sum[0].add(production);
            sum[1] = sum[1].add(lifecycle);
            groups.push(ProductImpact {
                product: product.into(),
                members,
                production,
                lifecycle,
                first: production.contribution(net)?,
                points: lifecycle.contribution(net)?,
            });
        }
        for (x, y) in sum.into_iter().zip([self.production?, self.lifecycle?]) {
            if !x
                .values()
                .into_iter()
                .zip(y.values())
                .all(|(a, b)| close(a, b))
            {
                return None;
            }
        }
        groups.sort_by(|a, b| {
            b.points
                .total_cmp(&a.points)
                .then(a.product.cmp(&b.product))
        });
        let gross = groups.iter().map(|g| g.points).sum::<f64>();
        if !close(gross + ICC_OFFSET, indices.iter().sum::<f64>() / 3.) {
            return None;
        }
        Some(Contributions {
            groups,
            net,
            indices,
            gross,
            before_bonus,
            bonus,
            icc,
        })
    }
}
