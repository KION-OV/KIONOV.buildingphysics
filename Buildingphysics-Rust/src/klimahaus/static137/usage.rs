//! Monthly activity inputs for the five non-residential DHW profiles.
//! Read only explicitly set values. In particular a default from the workbook
//! is not a recorded activity and an empty cell is not a closed month.
use super::*;

pub const ACTIVITY: &str = "Wasseranlagen-ACS!L8";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    School,
    Hotel,
    Hospital,
    Catering,
    Sport,
}

impl Kind {
    pub fn from_code(code: usize) -> Option<Self> {
        match code {
            5 => Some(Self::School),
            6 => Some(Self::Hotel),
            8 => Some(Self::Hospital),
            11 => Some(Self::Catering),
            14 => Some(Self::Sport),
            _ => None,
        }
    }

    pub fn code(self) -> usize {
        match self {
            Self::School => 5,
            Self::Hotel => 6,
            Self::Hospital => 8,
            Self::Catering => 11,
            Self::Sport => 14,
        }
    }
    pub fn read(fields: &Fields) -> Option<Self> {
        let v = fields.get(&format!("{OBJECT}!I6"))?.number()?;
        (v.fract() == 0.)
            .then(|| Self::from_code(v as usize))
            .flatten()
    }

    pub fn first(self, l: Lang) -> &'static str {
        match self {
            Self::School => l.t("Kinder", "Bambini"),
            Self::Hotel | Self::Hospital => l.t("Betten", "Letti"),
            Self::Catering => l.t("Gäste/Tag", "Ospiti/giorno"),
            Self::Sport => l.t("Duschen", "Docce"),
        }
    }

    pub fn has_second(self) -> bool {
        matches!(self, Self::Hotel | Self::Catering)
    }

    pub fn second(self, l: Lang) -> Option<&'static str> {
        match self {
            Self::Hotel => Some(l.t("Belegung %", "Occupazione %")),
            Self::Catering => Some(l.t("Mahlz./Gast", "Pasti/ospite")),
            _ => None,
        }
    }

    pub fn hint(self, l: Lang) -> &'static str {
        match self {
            Self::School => l.t("Kinder je Monat angeben. Schließzeiten mit 0 eintragen.","Indicare i bambini per mese. Inserire 0 nei periodi di chiusura."),
            Self::Hotel => l.t("Betten für Gäste und Personal sowie mittlere Belegung je Monat angeben. Bei Schließung 0 % eintragen.","Indicare i letti per ospiti e personale e l’occupazione media per mese. Inserire 0 % nei mesi di chiusura."),
            Self::Hospital => l.t("Betten je Monat angeben und die Dauer der Aufnahme wählen.","Indicare i letti per mese e scegliere la durata del ricovero."),
            Self::Catering => l.t("Gäste pro Tag und tägliche Mahlzeiten pro Gast angeben.","Indicare gli ospiti al giorno e i pasti giornalieri per ospite."),
            Self::Sport => l.t("Anzahl der installierten Duschen je Monat angeben.","Indicare il numero di docce installate per mese."),
        }
    }

    pub fn activities(self) -> std::ops::RangeInclusive<usize> {
        1..=if self == Self::Hotel { 9 } else { 2 }
    }

    pub fn label(self, i: usize, l: Lang) -> String {
        if !self.activities().contains(&i) {
            return l.t("Nutzung wählen", "Scegli attività").into();
        }
        let pair = match self {
            Self::School => [
                l.t("Schule", "Scuola"),
                l.t(
                    "Kindergarten oder Kinderkrippe",
                    "Scuola dell’infanzia o asilo nido",
                ),
            ],
            Self::Hospital => [
                l.t("Tagesklinik", "Day hospital"),
                l.t("Stationärer Aufenthalt", "Ricovero di più giorni"),
            ],
            Self::Catering => [
                l.t("Restaurant", "Ristorante"),
                l.t("Catering oder Selbstbedienung", "Catering o self-service"),
            ],
            Self::Sport => [
                l.t("Sporthalle · E.6(2)", "Palestra · E.6(2)"),
                l.t("Umkleiden · E.6(3)", "Spogliatoi · E.6(3)"),
            ],
            Self::Hotel => {
                if i == 9 {
                    return l
                        .t("Sonstige Unterkunft", "Altra struttura ricettiva")
                        .into();
                }
                let stars = (i - 1) % 4 + 1;
                let unit = if stars == 1 {
                    l.t("Stern", "stella")
                } else {
                    l.t("Sterne", "stelle")
                };
                let laundry = if i <= 4 {
                    l.t("ohne Wäscherei", "senza lavanderia")
                } else {
                    l.t("mit Wäscherei", "con lavanderia")
                };
                return format!("{stars} {unit} · {laundry}");
            }
        };
        pair[i - 1].into()
    }
    pub fn scale(self) -> f64 {
        if self == Self::Hotel { 100. } else { 1. }
    }
    pub fn valid(self, factor: bool, value: f64) -> bool {
        value.is_finite() && value >= 0. && (!factor || self != Self::Hotel || value <= 1.)
    }
}

pub fn cell(month: usize, factor: bool) -> String {
    format!("{OBJECT}!{}{}", if factor { "G" } else { "F" }, month + 38)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub month: usize,
    pub count: Option<f64>,
    /// Occupancy as a fraction or daily meals per guest.
    pub factor: Option<f64>,
    pub hot_water: Option<f64>,
    pub complete: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub kind: Kind,
    pub activity: Option<usize>,
    pub months: Vec<Entry>,
    pub missing: Vec<String>,
    pub hot_water: Option<f64>,
    pub sum_ok: bool,
}

impl Profile {
    pub fn complete(&self) -> bool {
        self.missing.is_empty() && self.sum_ok
    }
}

fn read(fields: &Fields, address: &str) -> Result<Option<f64>> {
    match fields.get(address) {
        Some(Input::Number(x)) if x.is_finite() => Ok(Some(*x)),
        None | Some(Input::Blank) => Ok(None),
        _ => bail!("Zahl erwartet / Numero richiesto · {address}"),
    }
}

fn inputs(fields: &Fields) -> Result<Option<Profile>> {
    let Some(kind) = Kind::read(fields) else {
        return Ok(None);
    };
    let mut missing = Vec::new();
    let activity = if let Some(i) = read(fields, ACTIVITY)? {
        ensure!(
            i.fract() == 0. && kind.activities().contains(&(i as usize)),
            "Warmwassernutzung / Attività ACS · {ACTIVITY}"
        );
        Some(i as usize)
    } else {
        missing.push(ACTIVITY.into());
        None
    };
    let mut months = Vec::with_capacity(12);
    for month in 1..=12 {
        let n = missing.len();
        let mut get = |factor| -> Result<Option<f64>> {
            let key = cell(month, factor);
            let v = read(fields, &key)?;
            match v {
                Some(x) => ensure!(
                    kind.valid(factor, x),
                    "Monatsnutzung / Utilizzo mensile · {key}"
                ),
                None => missing.push(key),
            }
            Ok(v)
        };
        let count = get(false)?;
        let factor = if kind.has_second() { get(true)? } else { None };
        months.push(Entry {
            month,
            count,
            factor,
            hot_water: None,
            complete: n == missing.len(),
        });
    }
    Ok(Some(Profile {
        kind,
        activity,
        months,
        missing,
        hot_water: None,
        sum_ok: false,
    }))
}

pub(super) fn check(plan: &mut Plan) -> Result<()> {
    if inputs(&plan.fields)?.is_some_and(|p| !p.missing.is_empty()) {
        plan.issue("usage-missing");
    }
    Ok(())
}

pub(super) fn evaluate(plan: &Plan, result: &mut ResultSet) -> Result<()> {
    let Some(mut profile) = inputs(&plan.fields)? else {
        return Ok(());
    };
    for line in &mut profile.months {
        line.hot_water = result
            .months
            .get(line.month - 1)
            .filter(|m| m.month == line.month)
            .and_then(|m| m.hot_water)
            .filter(|x| x.is_finite() && *x >= 0.);
    }
    profile.hot_water = result.num("hot_water");
    let sum: Option<f64> = profile.months.iter().map(|line| line.hot_water).sum();
    profile.sum_ok = matches!((profile.hot_water,sum),(Some(year),Some(total)) if year>=0. && (year-total).abs()<1e-6);
    if !profile.sum_ok {
        result.issues.push("usage-sum".into())
    }
    result.usage = Some(profile);
    Ok(())
}

pub(super) fn export(dir: &Path, r: &ResultSet, l: Lang) -> Result<()> {
    let Some(p) = &r.usage else { return Ok(()) };
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Monatsnutzung.csv"))?;
    list.write_record([
        "Variante",
        l.t("Nutzung L8", "Attività L8"),
        l.t("Monat", "Mese"),
        p.kind.first(l),
        p.kind.second(l).unwrap_or("–"),
        l.t("Warmwasser kWh", "ACS kWh"),
        l.t("Eingaben vollständig", "Dati completi"),
        l.t("Monatssumme stimmt", "Somma mesi corretta"),
        "I6",
        "L8",
        l.t("Eingaben SHA-256", "Dati SHA-256"),
    ])?;
    let choice = p.kind.label(p.activity.unwrap_or_default(), l);
    let num = |n: Option<f64>| n.map(|v| l.num(v, 6)).unwrap_or_default();
    let yes = |ok| {
        if ok {
            l.t("Ja", "Sì")
        } else {
            l.t("Nein", "No")
        }
    };
    for m in &p.months {
        list.write_record([
            methods::safe(&r.variant).as_str(),
            &choice,
            &m.month.to_string(),
            &num(m.count),
            &num(m.factor.map(|v| v * p.kind.scale())),
            &num(m.hot_water),
            yes(p.activity.is_some() && m.complete),
            yes(p.sum_ok),
            &p.kind.code().to_string(),
            &p.activity.map(|i| i.to_string()).unwrap_or_default(),
            &r.input_sha256,
        ])?;
    }
    list.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(kind: Kind) -> Fields {
        let mut f = Fields::from([
            (format!("{OBJECT}!I6"), kind.code().into()),
            (ACTIVITY.into(), 1usize.into()),
        ]);
        for month in 1..=12 {
            f.insert(cell(month, false), 12usize.into());
            if kind.has_second() {
                f.insert(
                    cell(month, true),
                    Input::Number(if month == 11 {
                        0.
                    } else if kind == Kind::Hotel {
                        0.75
                    } else {
                        1.5
                    }),
                );
            }
        }
        f
    }

    #[test]
    fn twelve_months_need_explicit_inputs_even_when_excel_calculates_zero() -> Result<()> {
        for i in [5, 6, 8, 11, 14] {
            let kind = Kind::from_code(i).unwrap();
            let mut f = example(kind);
            let p = inputs(&f)?.unwrap();
            assert!(p.missing.is_empty());
            assert!(p.months[10].complete);
            assert_eq!(p.months[10].factor, kind.has_second().then_some(0.));
            f.insert(cell(11, false), Input::Blank);
            assert_eq!(inputs(&f)?.unwrap().missing, [cell(11, false)]);
            f.insert(cell(11, false), 0usize.into());
            f.remove(ACTIVITY);
            let p = inputs(&f)?.unwrap();
            assert!(p.months[10].complete);
            assert_eq!(p.missing, [ACTIVITY]);
            f.insert(ACTIVITY.into(), 3usize.into());
            assert_eq!(inputs(&f).is_ok(), kind == Kind::Hotel);
        }
        Ok(())
    }

    #[test]
    fn occupancy_is_a_fraction_and_meals_are_a_count() -> Result<()> {
        let mut f = example(Kind::Hotel);
        for bad in [
            Input::Number(-0.1),
            Input::Number(75.),
            Input::Flag(true),
            Input::Text("75%".into()),
            Input::Number(f64::NAN),
        ] {
            f.insert(cell(4, true), bad);
            assert!(inputs(&f).is_err());
        }
        f.insert(cell(4, true), Input::Number(1.));
        assert!(inputs(&f)?.unwrap().missing.is_empty());
        f.remove(&cell(4, true));
        assert_eq!(inputs(&f)?.unwrap().missing, [cell(4, true)]);
        assert_eq!(
            inputs(&example(Kind::Catering))?.unwrap().months[1].factor,
            Some(1.5)
        );
        for n in [1usize, 2, 3, 4, 7, 9, 10, 12, 13, 15, 16] {
            f.insert(format!("{OBJECT}!I6"), n.into());
            assert!(inputs(&f)?.is_none());
        }
        Ok(())
    }
}
