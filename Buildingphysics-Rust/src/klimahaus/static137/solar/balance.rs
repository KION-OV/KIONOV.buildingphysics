use super::*;
use review::renewables::{self as fer, Service};

// Source order of the service columns on the solar worksheet.
pub const ORDER: [Service; 5] = [
    Service::Heating,
    Service::Water,
    Service::Cooling,
    Service::Auxiliary,
    Service::Lighting,
];
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Month {
    pub month: u8,
    pub generated: Option<f64>,
    pub demand: Option<f64>,
    pub surplus: Option<f64>,
    pub returned: Option<f64>,
    pub services: [Option<f64>; 5],
    pub potential: Option<f64>,
    pub thermal_demand: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allocation: Option<Thermal>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Thermal {
    pub demand: Option<f64>,
    pub water: Option<f64>,
    pub heating: Option<f64>,
    pub used: Option<f64>,
    pub chiller: Option<f64>,
    pub requested: Option<f64>,
    pub cold: Option<f64>,
}
impl Month {
    pub fn direct(&self) -> Option<f64> {
        self.generated.zip(self.demand).map(|(p, d)| p.min(d))
    }
    pub fn thermal_load(&self) -> Option<f64> {
        if let Some(q) = &self.allocation {
            return Some(q.demand? + q.requested?);
        }
        self.thermal_demand
    }
    pub fn thermal_used(&self) -> Option<f64> {
        if let Some(q) = &self.allocation {
            return Some(q.used? + q.chiller?);
        }
        self.potential
            .zip(self.thermal_demand)
            .map(|(p, d)| p.min(d))
    }
    pub fn grid(&self) -> Option<f64> {
        Some(self.demand? - self.direct()?)
    }
    pub fn pv_ok(&self) -> bool {
        let Some((g, d)) = self.generated.zip(self.demand) else {
            return false;
        };
        let Some(q) = self.returned else { return false };
        let limit = (d - g).max(0.);
        g >= 0.
            && d >= 0.
            && q >= -1e-7
            && q <= limit + 1e-7
            && same(self.surplus, Some((g - d).max(0.)))
            && self.services.iter().all(|v| v.is_some_and(|x| x >= -1e-7))
            && same(self.direct(), self.services.iter().copied().sum())
    }
}
pub(super) fn same(a: Option<f64>, b: Option<f64>) -> bool {
    a.zip(b)
        .is_some_and(|(x, y)| (x - y).abs() <= 1e-7 + y.abs() * 1e-9)
}
fn ratio(amount: Option<f64>, base: Option<f64>) -> Option<f64> {
    amount
        .zip(base)
        .filter(|(_, b)| *b > 0.)
        .map(|(a, b)| a / b)
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Limit {
    pub nature: bool,
    pub density: f64,
    pub area: Option<f64>,
    pub required: Option<f64>,
    pub peak: Option<f64>,
    pub gap: Option<f64>,
    pub outcome: Outcome,
    pub exception: bool,
    #[serde(default)]
    pub joint: bool,
}
impl Limit {
    pub fn label(&self) -> &'static str {
        if self.joint {
            return "Art. 4.4 + d";
        }
        if self.nature {
            "Nature 1.2"
        } else {
            "Art. 4.4"
        }
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Balance {
    pub pv: bool,
    pub thermal: bool,
    pub inputs: BTreeMap<String, Input>,
    pub values: BTreeMap<String, Input>,
    pub missing: Vec<String>,
    pub issues: Vec<String>,
    pub months: Vec<Month>,
    pub layout: Option<Layout>,
    pub confirmed: bool,
    pub reference: String,
    pub limits: Vec<Limit>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub pvgis: Option<pvgis::Check>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub parking: Option<parking::Report>,
}
impl Balance {
    pub fn requirement(
        &mut self,
        nature: bool,
        density: f64,
        peak: Option<f64>,
        footprint: Option<f64>,
        exception: bool,
    ) {
        let area = footprint.filter(|a| *a > 0.);
        let joint = self.parking.as_ref().filter(|r| !nature && r.combined());
        let required = if let Some(r) = joint {
            r.required
        } else {
            area.map(|x| density * x / 1000.)
        };
        let gap = required.zip(peak).map(|(r, p)| (r - p).max(0.));
        let outcome = match gap {
            Some(v) if v <= 0. => Outcome::Met,
            _ if exception => Outcome::Exception,
            Some(_) => Outcome::Failed,
            None => Outcome::Missing,
        };
        self.limits.push(Limit {
            nature,
            density,
            area,
            required,
            peak,
            gap,
            outcome,
            exception,
            joint: joint.is_some(),
        });
    }
    pub fn cell(&self, k: &str) -> Option<f64> {
        self.values
            .get(k)
            .or_else(|| self.inputs.get(k))
            .and_then(Input::number)
            .filter(|v| v.is_finite())
    }
    pub fn program_kw(&self) -> Option<f64> {
        self.cell("J41")
            .filter(|x| *x >= 0. && *x != 99999. && self.cell("J40").is_some_and(|a| a > 0.))
    }
    pub fn status(&self) -> String {
        self.values
            .get("G45")
            .map(Input::display)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("–".into())
    }
    /// G45 is the workbook result. The unrounded minima are checked separately
    /// since the programme can display a different threshold in J41.
    pub fn program_note(&self, l: Lang) -> Option<String> {
        let state = self.status();
        let met = match state.trim().to_lowercase().as_str() {
            "soddisfatto" | "erfüllt" => Some(true),
            "non soddisfatto" | "nicht erfüllt" => Some(false),
            "nessun requisito" | "keine anforderung" => None,
            _ => return None,
        };
        let short = |v: f64| {
            if v > 0. && v < 1e-6 {
                "< 0,000001".to_owned()
            } else {
                l.num(v, 6)
            }
        };
        let gaps: Vec<_> = self
            .limits
            .iter()
            .filter(|a| a.outcome == Outcome::Failed && !a.exception)
            .filter_map(|a| {
                let gap = a.gap.filter(|x| *x > 0.)?;
                Some(format!("{} kWp ({})", short(gap), a.label()))
            })
            .collect();
        if met == Some(false) {
            if self.limits.is_empty()
                || self
                    .limits
                    .iter()
                    .any(|a| a.outcome != Outcome::Met || a.exception)
            {
                return None;
            }
            return Some(l.t(
                "PV · ProCasaClima meldet in G45 „nicht erfüllt“. Die Mindestleistungen nach Fläche sind erreicht. J40, J41 und G42 prüfen.",
                "FV · ProCasaClima indica «non soddisfatto» in G45. Le potenze minime per superficie sono raggiunte. Verificare J40, J41 e G42."
            ).into());
        }
        if gaps.is_empty() {
            return None;
        }
        let status = if met.is_some() {
            l.t("erfüllt", "soddisfatto")
        } else {
            l.t("keine Anforderung", "nessun requisito")
        };
        let missing = gaps.join(l.t(" bzw. ", " oppure "));
        Some(match l {
            Lang::De => format!(
                "PV · ProCasaClima meldet in G45 „{status}“. Zur Mindestleistung nach Fläche fehlen {missing}."
            ),
            Lang::It => format!(
                "FV · ProCasaClima indica «{status}» in G45. Per raggiungere la potenza minima in base alla superficie mancano {missing}."
            ),
        })
    }
    pub fn verified(&self) -> bool {
        self.issues.is_empty() && self.missing.is_empty() && self.months.len() == 12
    }
    pub fn sum(&self, f: impl Fn(&Month) -> Option<f64>) -> Option<f64> {
        self.months.iter().map(f).sum()
    }
    pub fn theoretical_kw(&self) -> Option<f64> {
        Some(self.cell("G40")? * self.cell("G41")? / 100.)
    }
    pub fn matches_kw(&self) -> bool {
        same(self.theoretical_kw(), self.cell("G42"))
    }
    fn test(&mut self, k: &str, ok: bool) {
        if !ok && !self.issues.iter().any(|s| s == k) {
            self.issues.push(k.into())
        }
    }
    fn active(&self, key: &str) -> bool {
        matches!(
            self.inputs.get(key),
            Some(Input::Flag(true) | Input::Number(1.))
        )
    }
    fn check_pv(&mut self, r: &ResultSet, site: Option<&fer::Station>) {
        let generated = self.sum(|m| m.generated);
        let demand = self.sum(|m| m.demand);
        let surplus = self.sum(|m| m.surplus);
        let returned = self.sum(|m| m.returned);
        let direct = self.sum(Month::direct);
        let grid = self.sum(Month::grid);
        let balance = surplus.zip(returned).map(|(p, q)| p - q);
        self.test("N:V", self.months.iter().all(Month::pv_ok));
        for (k, v) in [
            ("N63", generated),
            ("O63", demand),
            ("P63", surplus),
            ("Q63", returned),
            ("I48", direct),
            ("J69", direct),
            ("I49", balance),
            ("I50", returned),
            ("N65", ratio(generated, self.cell("G42"))),
            (
                "N42",
                ratio(self.cell("G42"), self.cell("G40")).map(|x| 1000. * x),
            ),
        ] {
            self.test(k, same(self.cell(k), v));
        }
        self.test("CO2!G43", same(generated, r.num("pv")));
        self.test(
            "O63 · CO2",
            same(
                demand,
                site.map(|s| s.flows.iter().map(|f| f.electricity).sum()),
            ),
        );
        self.test(
            "P63/Q63",
            same(returned, surplus.zip(grid).map(|(p, q)| p.min(q))),
        );
        for (k, base) in [("I46", demand), ("I47", generated)] {
            if base.is_some_and(|x| x > 0.) {
                self.test(k, same(ratio(direct, base), self.cell(k)))
            }
        }
        for (j, (service, c)) in ORDER.iter().zip("RSTUV".chars()).enumerate() {
            let v = self.sum(|m| m.services[j]);
            let addr = format!("{c}63");
            let k = format!(
                "J{}",
                match service {
                    Service::Heating => 64,
                    Service::Cooling => 65,
                    Service::Water => 66,
                    Service::Lighting => 67,
                    Service::Auxiliary => 68,
                }
            );
            self.test(&addr, same(v, self.cell(&addr)) && same(v, self.cell(&k)));
            self.test(
                &format!("PV · {}", service.code()),
                same(v, site.and_then(|s| s.flow(*service)).map(|f| f.pv())),
            );
        }
    }
    fn check_heat(&mut self, site: Option<&fer::Station>) {
        let used = self.sum(|m| m.allocation.as_ref()?.used);
        let cold = self.sum(|m| m.allocation.as_ref()?.chiller);
        self.test(
            "ST · N:O",
            self.months.iter().all(|m| {
                let Some(q) = &m.allocation else { return false };
                let good = |x: Option<f64>| x.is_some_and(|v| v >= -1e-7);
                [
                    m.potential,
                    m.thermal_demand,
                    q.heating,
                    q.water,
                    q.demand,
                    q.used,
                    q.chiller,
                    q.requested,
                    q.cold,
                ]
                .into_iter()
                .all(good)
                    && same(q.used, q.water.zip(q.heating).map(|(a, b)| a + b))
                    && m.thermal_used()
                        .zip(m.potential)
                        .is_some_and(|(x, y)| x <= y + 1e-7)
                    && q.used.zip(q.demand).is_some_and(|(x, y)| x <= y + 1e-7)
                    && q.chiller
                        .zip(q.requested)
                        .is_some_and(|(x, y)| x <= y + 1e-7)
            }),
        );
        self.test(
            "I22",
            same(used, self.cell("I22"))
                && same(
                    used,
                    self.cell("I20").zip(self.cell("I21")).map(|(w, h)| w + h),
                ),
        );
        self.test(
            "CT",
            same(self.cell("I20"), self.sum(|m| m.allocation.as_ref()?.water)),
        );
        self.test(
            "CU",
            same(
                self.cell("I21"),
                self.sum(|m| m.allocation.as_ref()?.heating),
            ),
        );
        self.test(
            "ST · C",
            same(
                cold,
                site.and_then(|f| f.flow(Service::Cooling))
                    .map(|f| f.solar()),
            ),
        );
        for (k, base) in [
            ("I18", self.sum(|m| m.allocation.as_ref()?.demand)),
            ("I19", self.sum(|m| m.potential)),
        ] {
            if base.is_some_and(|x| x > 0.) {
                self.test(k, same(self.cell(k), ratio(used, base)))
            }
        }
        for (k, s) in [("I20", Service::Water), ("I21", Service::Heating)] {
            self.test(
                k,
                same(
                    self.cell(k),
                    site.and_then(|f| f.flow(s)).map(|f| f.solar()),
                ),
            );
        }
        self.test(
            "L8",
            matches!(self.cell("L8"), Some(1. | 2.))
                && (self.cell("L8") != Some(1.) || same(self.cell("I21"), Some(0.))),
        );
    }
}

pub fn read(
    t: &Template,
    s: &Settings,
    plan: &Plan,
    r: &ResultSet,
    calc: &mut Calculation<'_>,
    fer: Option<&fer::Summary>,
    production: Option<&production::Balance>,
) -> Option<Balance> {
    let mut data = Balance {
        layout: plan.solar.clone(),
        confirmed: s.solar.confirmed && !s.solar.reference.trim().is_empty(),
        reference: s.solar.reference.clone(),
        ..Default::default()
    };
    for k in [
        "L6", "G7", "G8", "L8", "G9", "G10", "L12", "G14", "G15", "G16", "L35", "G40", "G41",
        "G42", "G43", "G44", "J40",
    ] {
        if let Some(v) = t
            .book
            .key(SOLAR, k)
            .ok()
            .and_then(|a| Input::from_value(calc.value(a)).ok())
        {
            data.inputs.insert(k.to_owned(), v);
        }
    }
    data.pv = data.active("L35");
    data.thermal = data.active("L6");
    let (pv, heat) = (data.pv, data.thermal);
    let mut cell = |addr: &str, needed: bool| -> Option<f64> {
        let v = t
            .book
            .key(SOLAR, addr)
            .ok()
            .filter(|k| t.book.is_formula(*k))
            .and_then(|a| Input::from_value(calc.value(a)).ok());
        let n = v.as_ref().and_then(Input::number).filter(|n| n.is_finite());
        if needed && n.is_none() {
            data.missing.push(addr.to_string())
        }
        if let Some(v) = v {
            data.values.insert(addr.to_string(), v);
        }
        n
    };
    for id in ["G45", "T48", "O43", "J41"] {
        cell(id, false);
    }
    if pv {
        for id in ["N42", "N65", "J69"] {
            cell(id, true);
        }
        for i in 64..=68 {
            cell(&format!("J{i}"), true);
        }
        for c in "NOPQRSTUV".chars() {
            cell(&format!("{c}63"), true);
        }
        for i in 46..=50 {
            cell(&format!("I{i}"), i >= 48);
            cell(&format!("J{i}"), false);
        }
    }
    if heat {
        cell("K14", false);
        for i in 18..=22 {
            cell(&format!("I{i}"), i >= 20);
            cell(&format!("J{i}"), false);
        }
    }
    for m in 1..=12 {
        let mut value = |c: char| {
            if pv {
                cell(&format!("{c}{}", m + 50), true)
            } else {
                None
            }
        };
        data.months.push(Month {
            month: m,
            allocation: production.filter(|_| heat).map(|p| {
                let col = |c| p.monthly(false, m as usize - 1, c);
                let absorption = |c| {
                    if p.cooling == 4 && production::summer(m) {
                        col(c)
                    } else {
                        Some(0.)
                    }
                };
                Thermal {
                    demand: col("CV"),
                    water: col("CT"),
                    heating: col("CU"),
                    used: col("CW"),
                    chiller: absorption("PV"),
                    requested: absorption("PT"),
                    cold: absorption("PW"),
                }
            }),
            generated: value('N'),
            demand: value('O'),
            surplus: value('P'),
            returned: value('Q'),
            services: ['R', 'S', 'T', 'U', 'V'].map(value),
            potential: if heat {
                cell(&format!("N{}", m + 22), true)
            } else {
                None
            },
            thermal_demand: if heat {
                cell(&format!("O{}", m + 22), true)
            } else {
                None
            },
        });
    }
    let site = fer.and_then(|s| s.site.as_ref());
    if pv {
        data.check_pv(r, site)
    }
    if heat {
        data.check_heat(site)
    }
    Some(data)
}
