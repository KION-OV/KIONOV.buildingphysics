//! Static site and comparison-climate balances read from the installed workbook.
//! Reconcile the reported annual totals without inferring run times or dispatch.
use super::*;
use review::renewables::{Service, Summary};
mod capacity;
mod checks;
pub use capacity::Capacity;
mod export;
#[cfg(test)]
mod tests;
pub(super) use export::write;

/// Same 1-based cooling season as the static building energy balance.
pub fn summer(month: u8) -> bool {
    (5..=9).contains(&month)
}
pub const CHP: &str = "BHKW";
pub const CURVE: std::ops::RangeInclusive<usize> = 14..=62;
pub const COOLING: [(u8, &str, &str); 5] = [
    (1, "Elektrische Kältemaschine", "Refrigeratore elettrico"),
    (
        2,
        "Direkt befeuerte Absorption",
        "Assorbimento a fiamma diretta",
    ),
    (
        3,
        "Absorption mit KWK-Wärme",
        "Assorbimento da cogenerazione",
    ),
    (4, "Solare Absorption", "Assorbimento da solare termico"),
    (
        5,
        "Andere Anlagen oder Kombination",
        "Altri impianti o combinazioni",
    ),
];
const LAMPS: [(u8, &str, &str); 3] = [
    (1, "Standardleuchten", "Lampade standard"),
    (
        2,
        "Standard- und Effizienzleuchten",
        "Lampade standard e ad alta efficienza",
    ),
    (
        3,
        "Nur Effizienzleuchten",
        "Solo lampade ad alta efficienza",
    ),
];
const LIGHT_USE: [(u8, &str, &str); 9] = [
    (1, "Wohneinheit", "Unità abitativa"),
    (2, "Mehrfamilienhaus", "Edificio plurifamiliare"),
    (3, "Hotel", "Albergo"),
    (4, "Büro", "Ufficio"),
    (5, "Krankenhaus oder Pflege", "Ospedale o casa di cura"),
    (6, "Gastronomie", "Ristorazione"),
    (7, "Schwimmbad oder Sauna", "Piscina o sauna"),
    (8, "Schule oder Kindergarten", "Scuola o asilo"),
    (
        9,
        "Industrie, Gewerbe oder Landwirtschaft",
        "Industria, artigianato o agricoltura",
    ),
];

/// The radio indices are distinct from the linked controls on M7 and I6.
pub fn options(sheet: &str, addr: &str, l: Lang) -> Option<Vec<(u8, &'static str)>> {
    let items = match (sheet, addr) {
        (COOL, "L38") => COOLING.as_slice(),
        (LIGHT, "M11") => LAMPS.as_slice(),
        _ => return None,
    };
    Some(items.iter().map(|&(i, d, t)| (i, l.t(d, t))).collect())
}
fn label(items: &[(u8, &'static str, &'static str)], code: u8, l: Lang) -> &'static str {
    items
        .iter()
        .find(|r| r.0 == code)
        .map_or("–", |&(_, d, t)| l.t(d, t))
}
pub fn profile_label(idx: usize, l: Lang) -> Option<&'static str> {
    LIGHT_USE
        .iter()
        .find(|r| r.0 as usize == idx)
        .map(|&(_, a, b)| l.t(a, b))
}
pub fn suggested(usage: u8) -> Option<u8> {
    Some(match usage {
        1 => 4,
        2 => 1,
        3 => 2,
        5 => 8,
        6 => 3,
        8 => 5,
        11 => 6,
        13 => 7,
        15 => 9,
        _ => return None,
    })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lighting {
    pub usage: u8,
    pub profile: u8,
    pub suggested: Option<u8>,
    pub control: u8,
    pub lamps: u8,
    pub area: Option<f64>,
    pub manual: Option<f64>,
    pub annual: Option<f64>,
    pub carrier: Option<f64>,
    pub leni: Option<f64>,
    /// Monthly standard profile only, never scaled to a manually supplied annual value.
    pub standard: [Option<f64>; 12],
}
impl Lighting {
    pub fn name(&self, l: Lang) -> &'static str {
        label(&LIGHT_USE, self.profile, l)
    }
    pub fn proposal(&self, l: Lang) -> &'static str {
        label(&LIGHT_USE, self.suggested.unwrap_or_default(), l)
    }
    pub fn control(&self, l: Lang) -> &'static str {
        match self.control {
            1 => l.t("Manuell", "Manuale"),
            2 => l.t("Automatisch", "Automatico"),
            _ => "–",
        }
    }
    pub fn lamps(&self, l: Lang) -> &'static str {
        label(&LAMPS, self.lamps, l)
    }
    pub fn expected(&self) -> Option<f64> {
        Some(self.leni? * self.area?)
    }
    pub fn specific(&self) -> Option<f64> {
        Some(self.annual? / self.area.filter(|v| *v > 0.)?)
    }
    pub fn delta(&self) -> Option<f64> {
        Some(self.annual? - self.expected()?)
    }
    pub fn residential(&self) -> bool {
        matches!(self.profile, 1 | 2)
    }
    pub fn monthly(&self, i: usize) -> Option<f64> {
        Some(self.standard.get(i).copied().flatten()? * self.area?)
    }
    pub fn rows(&self, l: Lang) -> [(&'static str, &'static str, Option<f64>); 7] {
        [
            (l.t("Nettogrundfläche", "Superficie netta"), "m²", self.area),
            (
                l.t("Standardwert LENI", "LENI standard"),
                "kWh/(m²a)",
                self.leni,
            ),
            (
                l.t("Standardbedarf", "Fabbisogno standard"),
                "kWh/a",
                self.expected(),
            ),
            (
                l.t("Manuelle Vorgabe", "Valore manuale"),
                "kWh/a",
                self.manual,
            ),
            (
                l.t("Ansatz der Jahresbilanz", "Bilancio annuale"),
                "kWh/a",
                self.annual,
            ),
            (
                l.t("Ansatz je Fläche", "Consumo specifico"),
                "kWh/(m²a)",
                self.specific(),
            ),
            (
                l.t("Differenz zum Standard", "Scostamento dallo standard"),
                "kWh/a",
                self.delta(),
            ),
        ]
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Balance {
    pub lighting: Lighting,
    pub heating: bool,
    pub cooling: u8,
    pub inputs: BTreeMap<String, Input>,
    pub values: BTreeMap<String, Input>,
    /// Supplementary formula cells in the monthly sheet, keyed by address.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub limits: BTreeMap<String, f64>,
    pub missing: Vec<String>,
    pub checks: Vec<Check>,
}
pub use checks::{Check, Status};
pub type Pair = (&'static str, &'static str, Option<f64>, Option<f64>);
impl Balance {
    pub fn active(&self) -> bool {
        self.heating || self.cooling == 3
    }
    pub fn cooling_title(&self, l: Lang) -> &'static str {
        if self.cooling == 0 {
            l.t("Ohne Kühlanlage", "Nessun impianto di raffrescamento")
        } else {
            label(&COOLING, self.cooling, l)
        }
    }
    pub fn num(&self, sh: &str, a: &str) -> Option<f64> {
        let k = format!("{sh}!{a}");
        self.values
            .get(&k)
            .or_else(|| self.inputs.get(&k))
            .and_then(Input::number)
    }
    pub fn point(&self, col: char, r: usize) -> Option<f64> {
        self.num(CHP, &format!("{col}{r}"))
    }
    pub fn electricity(&self, c: char) -> Option<f64> {
        let w = if self.heating {
            self.num(HEAT, &format!("{c}93"))?
        } else {
            0.
        };
        let k = if self.cooling == 3 {
            self.num(COOL, &format!("{c}72"))?
        } else {
            0.
        };
        Some(w + k)
    }
    pub fn coverage(&self, c: char) -> Option<f64> {
        let d = self.point(if c == 'I' { 'C' } else { 'K' }, 10)?;
        if d <= 0. {
            return None;
        }
        Some((self.num(HEAT, &format!("{c}94"))? + self.num(HEAT, &format!("{c}95"))?) * 100. / d)
    }
    pub fn heat_rows(&self, l: Lang) -> Vec<Pair> {
        if !self.heating {
            return Vec::new();
        }
        let mut list = vec![
            (
                l.t("Heizlast", "Potenza di riscaldamento"),
                "kW",
                self.point('C', 9),
                self.point('K', 9),
            ),
            (
                l.t("Jahresbedarf der Lastkurve", "Fabbisogno della curva"),
                "kWh/a",
                self.point('C', 10),
                self.point('K', 10),
            ),
            (
                l.t("KWK-Wärme laut Lastkurve", "Calore da curva"),
                "kWh/a",
                self.point('J', 63),
                self.point('Q', 63),
            ),
        ];
        list.push((
            l.t("Deckung in der Bilanz", "Copertura nel bilancio"),
            "%",
            self.coverage('I'),
            self.coverage('J'),
        ));
        for (n, title) in [
            (93, l.t("Erzeugter Strom", "Energia elettrica prodotta")),
            (94, l.t("Wärme für Heizung", "Calore per riscaldamento")),
            (95, l.t("Wärme für Warmwasser", "Calore per ACS")),
            (
                96,
                l.t(
                    "Energieeinsatz Heizung",
                    "Energia in ingresso per riscaldamento",
                ),
            ),
            (
                97,
                l.t("Energieeinsatz Warmwasser", "Energia in ingresso per ACS"),
            ),
        ] {
            list.push(self.pair(HEAT, n, title, "kWh/a"))
        }
        list
    }
    fn pair(&self, s: &str, n: usize, title: &'static str, u: &'static str) -> Pair {
        (
            title,
            u,
            self.num(s, &format!("I{n}")),
            self.num(s, &format!("J{n}")),
        )
    }
    pub fn cool_rows(&self, l: Lang) -> Vec<Pair> {
        let mut list = Vec::new();
        let primary = l.t("Erzeugte Kälte", "Energia frigorifera prodotta");
        let extra = l.t("Kälte aus Zusatzanlage", "Freddo da integrazione");
        let electrical = l.t("Strombedarf", "Fabbisogno elettrico");
        let heat = l.t("Wärmebedarf", "Fabbisogno termico");
        let extra_demand = l.t("Energiebedarf Zusatzanlage", "Fabbisogno di integrazione");
        let mut add = |n, title, u| list.push(self.pair(COOL, n, title, u));
        match self.cooling {
            1 => {
                add(44, "SEER", "");
                add(45, primary, "kWh/a");
                add(46, electrical, "kWh/a");
            }
            2 => {
                add(53, "GUE", "");
                add(54, primary, "kWh/a");
                add(55, heat, "kWh/a");
            }
            3 => {
                add(69, "GUE", "");
                add(
                    70,
                    l.t("SEER / GUE Zusatzanlage", "SEER / GUE integrazione"),
                    "",
                );
                add(71, primary, "kWh/a");
                add(
                    72,
                    l.t("Erzeugter KWK-Strom", "Elettricità da cogenerazione"),
                    "kWh/a",
                );
                add(73, extra, "kWh/a");
                add(
                    74,
                    l.t("Energieeinsatz KWK", "Energia in ingresso al cogeneratore"),
                    "kWh/a",
                );
                add(75, extra_demand, "kWh/a");
            }
            4 => {
                add(86, l.t("Solarer Deckungsanteil", "Quota solare"), "");
                add(87, l.t("SEER Zusatzanlage", "SEER integrazione"), "");
                add(88, primary, "kWh/a");
                add(89, extra, "kWh/a");
                add(90, extra_demand, "kWh/a");
            }
            5 => {
                add(98, primary, "kWh/a");
                add(99, l.t("Energiebedarf", "Fabbisogno energetico"), "kWh/a");
            }
            _ => {}
        }
        if self.has_months() {
            for (title, unmet) in [
                (l.t("Gesamter Kältebedarf", "Fabbisogno totale"), false),
                (l.t("Ungedeckte Kälte", "Freddo non coperto"), true),
            ] {
                let val = |comparison| {
                    let v = self.period(comparison, 12);
                    if unmet { v.unmet } else { v.demand }
                };
                list.push((title, "kWh/a", val(false), val(true)))
            }
        }
        list
    }
    pub fn verified(&self) -> bool {
        self.missing.is_empty()
            && self
                .checks
                .iter()
                .all(|c| matches!(c.status, Status::Ok | Status::Review))
    }
}
mod months;
pub use months::{CoolingGap, CoolingMonth, MONTHLY};
mod read;
pub(super) use read::read;
