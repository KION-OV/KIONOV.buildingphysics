//! Art. 5 of the South Tyrol energy decree. Separate the requirements
//! arising from works, the time-based provisions for all buildings and
//! the additional provisions for offices and public bodies.
use super::*;
use chrono::NaiveDate;
use generator::Finding;
mod export;
mod rules;
#[cfg(test)]
mod tests;
pub(super) use export::write;
pub const SHEET: &str = "Mobilität - Mobilità";
#[derive(Default, Serialize, Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Location {
    #[default]
    Unknown,
    Inside,
    Adjacent,
    Separate,
}
impl Location {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t("Lage offen", "Posizione da definire"),
            Self::Inside => l.t("Im Gebäude", "Nell’edificio"),
            Self::Adjacent => l.t("Angrenzend", "Adiacente"),
            Self::Separate => l.t("Andere Lage", "Altra posizione"),
        }
    }
}
#[derive(Default, Serialize, Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    #[default]
    Unknown,
    Regular,
    Uncommon,
    Impossible,
}
impl Access {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t("Zugang offen", "Accesso da definire"),
            Self::Regular => l.t("Regelmäßig mit dem Fahrrad", "Accesso abituale in bici"),
            Self::Uncommon => l.t(
                "Zugang mit dem Fahrrad unüblich",
                "Accesso in bici non abituale",
            ),
            Self::Impossible => l.t(
                "Mit dem Fahrrad nicht erreichbar",
                "Non raggiungibile in bici",
            ),
        }
    }
}
#[derive(Default, Serialize, Deserialize, PartialEq, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub location: Location,
    pub parking_work: Option<bool>,
    pub building_electrics: Option<bool>,
    pub parking_electrics: Option<bool>,
    pub office: Option<bool>,
    pub public_body: Option<bool>,
    pub wired: Option<usize>,
    pub conduit: Option<usize>,
    pub wired_conduits: Option<usize>,
    pub bicycle: Option<usize>,
    pub access: Access,
    pub average: Option<f64>,
    pub capacity: Option<usize>,
    pub cost_claim: bool,
    pub cost_total: Option<f64>,
    pub cost_installation: Option<f64>,
    pub grid_claim: bool,
    pub isolated: Option<bool>,
    pub operation: Option<bool>,
    pub stability: Option<bool>,
    pub reference: String,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.reference.len() <= 1024 && !self.reference.chars().any(|c| c.is_control()),
            "Art. 5 · Beleg / Documento"
        );
        ensure!(
            [
                self.wired,
                self.wired_conduits,
                self.conduit,
                self.bicycle,
                self.capacity
            ]
            .into_iter()
            .flatten()
            .all(|v| v <= 1000000),
            "Art. 5 · Anzahl / Numero"
        );
        ensure!(
            self.capacity != Some(0)
                && self
                    .average
                    .is_none_or(|v| v.is_finite() && v > 0. && v <= 1e6)
                && self
                    .average
                    .zip(self.capacity)
                    .is_none_or(|(a, n)| a <= n as f64),
            "Art. 5 · Nutzerzahl / Utenti"
        );
        ensure!(
            self.cost_installation
                .is_none_or(|v| v.is_finite() && (0.0..=1e13).contains(&v))
                && self
                    .cost_total
                    .is_none_or(|v| v.is_finite() && (1.0..=1e13).contains(&v)),
            "Art. 5 · Kosten / Costi"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Summary {
    pub legal: bool,
    pub as_of: String,
    pub residence: Option<bool>,
    pub new: bool,
    pub major: Option<bool>,
    pub office: Option<bool>,
    pub public_body: Option<bool>,
    pub zone: String,
    pub apartments: Option<usize>,
    pub parking: Option<usize>,
    pub chargers: Option<usize>,
    pub eligible: Option<bool>,
    pub min_chargers: Option<usize>,
    pub min_wired: Option<usize>,
    pub min_conduit: Option<usize>,
    pub alternative_chargers: Option<usize>,
    pub alternative_conduit: Option<usize>,
    pub total_conduits: Option<usize>,
    pub average_bikes: Option<usize>,
    pub capacity_bikes: Option<usize>,
    pub min_bikes: Option<usize>,
    pub cost_percent: Option<f64>,
    pub indicators: BTreeMap<String, Input>,
    pub checks: Vec<Finding>,
}
impl Summary {
    fn record(
        &mut self,
        code: &str,
        law: &str,
        de: &str,
        it: &str,
        value: String,
        outcome: Option<Outcome>,
    ) {
        self.checks.push(Finding {
            id: format!("mobility-{code}"),
            section: format!("Art. 5.{law}"),
            de: de.into(),
            it: it.into(),
            value,
            outcome,
        })
    }
}
pub(in super::super) fn feed(t: &Template, out: &mut Plan, q: &Settings) -> Result<()> {
    let k = format!("{SHEET}!C5");
    let manual = out.fields.get(&k);
    if let Some(v) = manual
        && *v != Input::Blank
    {
        ensure!(
            v.number()
                .is_some_and(|x| x.fract() == 0. && (0.0..=1e6).contains(&x)),
            "{k} · Stellplätze / Posti auto"
        );
    }
    if let Some(n) = q.audit.value("parking") {
        t.input(&k)?;
        ensure!(
            manual.is_none_or(|v| v.number() == Some(n)),
            "Art. 5 · {k} · Stellplätze abgleichen / Verificare posti auto"
        );
        out.add(SHEET, "C5", n, "mobility");
    }
    Ok(())
}
pub(super) fn audit(
    a: &mut Assess<'_>,
    t: &Template,
    plan: &Plan,
    calc: &mut Calculation<'_>,
    usage: usize,
    kind: usize,
    public: bool,
    zone: &str,
    legal: bool,
) {
    let m = a.cfg;
    let v = &m.mobility;
    let num = |key: &str| m.value(key).map(|x| x as usize);
    let count = |sheet: &str, addr: &str| {
        plan.fields
            .get(&format!("{sheet}!{addr}"))
            .and_then(Input::number)
            .filter(|x| x.fract() == 0. && *x >= 0.)
            .map(|x| x as usize)
    };
    let p = count(SHEET, "C5").or_else(|| num("parking"));
    let home = a.report.automation.as_ref().and_then(|v| v.residence);
    let mut s = Summary {
        legal,
        as_of: m
            .automation
            .date()
            .or(m.legal.date())
            .map(|d| d.to_string())
            .unwrap_or_default(),
        new: matches!(kind, 1 | 6),
        major: a.report.automation.as_ref().and_then(|v| v.major),
        residence: home,
        office: match usage {
            1 => Some(true),
            0 | 4 => v.office,
            _ => Some(false),
        },
        public_body: if public { Some(true) } else { v.public_body },
        zone: zone.trim().to_ascii_uppercase(),
        parking: p,
        chargers: num("chargers"),
        apartments: num("apartments").or_else(|| {
            if usage == 2 {
                Some(1)
            } else {
                count(DHW, "F7").filter(|n| *n > 1)
            }
        }),
        ..Default::default()
    };
    if p.is_some() {
        for addr in ["D4", "J4", "D5", "B19", "D19", "B20", "D20", "B21", "D21"] {
            if let Ok(k) = t.book.key(SHEET, addr)
                && t.book.is_formula(k)
            {
                s.indicators.insert(
                    addr.to_owned(),
                    Input::from_value(calc.value(k)).unwrap_or(Input::Blank),
                );
            }
        }
    }
    if legal {
        let source = a.ref_id;
        a.ref_id = "62025";
        rules::assess(&mut s, v);
        if p.is_none() || p.is_some_and(|n| n > 0) {
            a.doc(
                "mobility",
                "Art. 5",
                "Leitungsinfrastruktur und Radstellplätze",
                "Predisposizione e posti bici",
            );
        }
        if v.cost_claim || v.grid_claim {
            a.doc(
                "mobility-report",
                "Art. 5.8",
                "Technisch-wirtschaftlicher Bericht einer Fachperson",
                "Relazione tecnico-economica di tecnico qualificato",
            );
        }
        if matches!(v.access, Access::Impossible | Access::Uncommon) && home == Some(false) {
            a.doc(
                "mobility-access",
                "Art. 5.1 c / 5.4 b",
                "Fahrradzugang und Begründung",
                "Accesso ciclabile e motivazione",
            );
        }
        for f in &s.checks {
            if let Some(outcome) = f.outcome {
                a.test(&f.id, &f.section, &f.de, &f.it, f.value.clone(), outcome)
            }
        }
        a.ref_id = source;
    }
    a.report.mobility = Some(s);
}
