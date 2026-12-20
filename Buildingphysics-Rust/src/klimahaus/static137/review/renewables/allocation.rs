//! Source-specific allocation of common auxiliary primary energy.
//! Direct auxiliary consumption remains attributed to its own service.
//! The annual electricity mix is allocated proportionally, which is an
//! explicit modelling assumption and never a monthly PV dispatch.
use super::*;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Allocation {
    pub solar: BTreeMap<Service, f64>,
    pub ventilation: BTreeMap<Service, f64>,
}
impl Allocation {
    pub fn validate(&self) -> Result<()> {
        for map in [&self.solar, &self.ventilation] {
            ensure!(
                map.iter()
                    .all(|(s, v)| THERMAL.contains(s) && (0.0..=100.).contains(v))
                    && map.values().sum::<f64>() <= 100. + 1e-10,
                "FER · Aufteilung / Ripartizione · 0–100 %"
            );
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Auxiliary {
    pub heating: f64,
    pub cooling: f64,
    pub water: f64,
    pub solar: f64,
    pub ventilation: f64,
    pub total: f64,
    pub verified: bool,
}
impl Auxiliary {
    pub(super) fn read(
        t: &Template,
        calc: &mut Calculation<'_>,
        comparison: bool,
        total: f64,
    ) -> Option<Self> {
        let col = if comparison { 'J' } else { 'I' };
        let mut num = |n| {
            let key = t
                .book
                .key(services::auxiliary::SHEET, &format!("{col}{n}"))
                .ok()?;
            calc.value(key)
                .number()
                .filter(|v| v.is_finite() && *v >= 0.)
        };
        let (heating, cooling, water, solar, ventilation) =
            (num(46)?, num(87)?, num(103)?, num(108)?, num(125)?);
        let verified = (total - (heating + cooling + water + solar + ventilation)).abs()
            <= 1e-7 + 1e-10 * total.abs();
        Some(Self {
            heating,
            cooling,
            water,
            solar,
            ventilation,
            total,
            verified,
        })
    }
    pub fn source(&self, s: Service) -> Option<f64> {
        match s {
            Service::Heating => Some(self.heating),
            Service::Cooling => Some(self.cooling),
            Service::Water => Some(self.water),
            _ => None,
        }
    }
    pub fn allocated(&self, s: Service, q: &Allocation) -> Option<f64> {
        if !self.verified {
            return None;
        }
        let split = |source: f64, map: &BTreeMap<Service, f64>| {
            if source == 0. {
                Some(0.)
            } else {
                Some(source * map.get(&s)? / 100.)
            }
        };
        Some(
            self.source(s)?
                + split(self.solar, &q.solar)?
                + split(self.ventilation, &q.ventilation)?,
        )
    }
}
impl Survey {
    pub fn fraction(&self, site: &Station, s: Service) -> Option<f64> {
        let total = site.flow(Service::Auxiliary)?.electricity;
        if let Some(q) = &self.allocation {
            let amount = site.auxiliary.as_ref()?.allocated(s, q)?;
            if total == 0. && amount == 0. {
                Some(0.)
            } else {
                percent(amount, total).map(|p| p / 100.)
            }
        } else {
            Some(*self.auxiliary.get(&s)? / 100.)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allocation_is_explicit_and_never_credits_the_remainder() {
        let aux = Auxiliary {
            heating: 30.,
            cooling: 10.,
            water: 5.,
            solar: 0.,
            ventilation: 55.,
            total: 100.,
            verified: true,
        };
        let mut q = Allocation::default();
        let h = Service::Heating;
        assert!(aux.allocated(h, &q).is_none());
        for (s, x) in THERMAL.into_iter().zip([25., 10., 0.]) {
            q.ventilation.insert(s, x);
        }
        assert!(q.validate().is_ok());
        assert_eq!(aux.allocated(h, &q), Some(43.75));
        assert_eq!(aux.allocated(Service::Cooling, &q), Some(15.5));
        q.ventilation.insert(Service::Water, 65.1);
        assert!(q.validate().is_err());
        q.ventilation.insert(Service::Water, 65.);
        assert!(q.validate().is_ok());
        assert!(
            Auxiliary {
                verified: false,
                ..aux
            }
            .allocated(h, &q)
            .is_none()
        );
    }
}
