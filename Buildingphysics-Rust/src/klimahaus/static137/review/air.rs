//! Nature 2026 §4. Separate the declared product inventory from measured
//! rooms. Evidence remains tied to the same building and input revision.
use super::*;
use chrono::{Months, NaiveDate};
pub mod limits;
mod products;
pub use products::{Category, Method, Product};
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged, deny_unknown_fields)]
pub enum Reading {
    Value(f64),
    Under { lt: f64 },
}
impl Reading {
    pub fn parse(text: &str) -> Result<Option<Self>> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        let n = text
            .trim_start_matches('<')
            .trim()
            .replace(',', ".")
            .parse::<f64>()?;
        ensure!(!text.starts_with("<<"), "Messwert / Misura");
        let v = if text.starts_with('<') {
            Self::Under { lt: n }
        } else {
            Self::Value(n)
        };
        v.validate()?;
        Ok(Some(v))
    }
    pub fn display(self) -> String {
        match self {
            Self::Value(n) => n.to_string(),
            Self::Under { lt } => format!("<{lt}"),
        }
    }
    fn validate(self) -> Result<()> {
        ensure!(
            match self {
                Self::Value(n) => n.is_finite() && n >= 0.,
                Self::Under { lt } => lt.is_finite() && lt > 0.,
            },
            "Ungültiger Messwert / Misura non valida"
        );
        Ok(())
    }
}
pub type Values = BTreeMap<String, Reading>;
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Indoor {
    pub assessment: String,
    pub submitted: String,
    pub start: String,
    pub products: Vec<Product>,
    pub units: Vec<Unit>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub alternating: BTreeSet<u8>,
}
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Route {
    #[default]
    Open,
    Mechanical,
    Products,
    Measurement,
}
impl Route {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Open => l.t("Offen", "Aperto"),
            Self::Mechanical => l.t("Lüftungsanlage", "Ventilazione meccanica"),
            Self::Products => l.t("Produktnachweis", "Verifica dei prodotti"),
            Self::Measurement => l.t("Raumluftmessung", "Misura dell’aria"),
        }
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Unit {
    pub id: u32,
    pub name: String,
    pub route: Route,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub zones: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub supply: BTreeMap<u8, f64>,
    pub products: BTreeSet<u32>,
    pub complete: bool,
    pub requested: BTreeSet<String>,
    pub rooms: Vec<Sample>,
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Sample {
    pub id: u32,
    pub name: String,
    pub method: Sampling,
    pub values: Values,
}
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Sampling {
    #[default]
    Open,
    Active,
    Passive,
}
impl Sampling {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Open => l.t("Prüfmethode offen", "Metodo da definire"),
            Self::Active => l.t("Aktiv · UNI EN ISO 16000", "Attivo · UNI EN ISO 16000"),
            Self::Passive => l.t("Passiv · UNI EN 14412", "Passivo · UNI EN 14412"),
        }
    }
}
fn date(t: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(t, "%Y-%m-%d")
        .ok()
        .filter(|v| t.len() == 10 && v.year() > 0)
}
fn ids<'a>(iter: impl Iterator<Item = (u32, &'a str)>) -> Result<BTreeSet<u32>> {
    let mut ids = BTreeSet::new();
    for (id, name) in iter {
        ensure!(
            id != 0 && ids.insert(id),
            "Doppelte oder fehlende Nummer / Numero duplicato o mancante · {id}"
        );
        ensure!(
            name.chars().count() <= 96 && !name.chars().any(char::is_control),
            "Bezeichnung / Nome · {id}"
        );
    }
    Ok(ids)
}
fn validate_values(values: &Values, rules: &[limits::Limit]) -> Result<()> {
    for (k, v) in values {
        ensure!(rules.iter().any(|q| q.code == k), "Stoff / Sostanza · {k}");
        v.validate()?;
    }
    Ok(())
}
impl Indoor {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        for d in [&self.assessment, &self.submitted, &self.start] {
            ensure!(d.is_empty() || date(d).is_some(), "Datum / Data · {d}");
        }
        let products = ids(self.products.iter().map(|p| (p.id, p.name.as_str())))?;
        ids(self.units.iter().map(|u| (u.id, u.name.as_str())))?;
        for p in &self.products {
            p.validate()?;
        }
        let mut assigned = BTreeSet::new();
        let valid = |id: &u8| (1..=ventilation::UNITS as u8).contains(id);
        ensure!(self.alternating.iter().all(valid), "Push-Pull");
        for u in &self.units {
            ensure!(
                u.zones.iter().all(|id| !id.trim().is_empty()
                    && !id.chars().any(char::is_control)
                    && assigned.insert(id)),
                "Raum doppelt oder leer / Locale duplicato o vuoto · {}",
                u.name
            );
            ensure!(
                u.supply
                    .iter()
                    .all(|(id, v)| valid(id) && v.is_finite() && (0.0..=1e9).contains(v)),
                "Außenluft / Aria esterna · {}",
                u.name
            );
            ensure!(
                u.products.is_subset(&products),
                "Produkt / Prodotto · {}",
                u.name
            );
            ensure!(
                u.requested
                    .iter()
                    .all(|c| limits::ROOM.iter().any(|q| q.code == c)),
                "Messumfang / Sostanze · {}",
                u.name
            );
            ids(u.rooms.iter().map(|v| (v.id, v.name.as_str())))?;
            for room in &u.rooms {
                validate_values(&room.values, limits::ROOM)?;
            }
        }
        Ok(())
    }
}
fn check_value(
    a: &mut Assess<'_>,
    id: &str,
    section: &str,
    who: &str,
    rule: limits::Limit,
    value: Option<Reading>,
) {
    let label = |l| format!("{who} · {} · {}", rule.label(l), rule.code);
    let reading = value.map_or_else(|| "–".to_owned(), Reading::display);
    a.test(
        &format!("{id}-{}", rule.code),
        section,
        &label(Lang::De),
        &label(Lang::It),
        format!("{reading} {}   /   {}", rule.unit, rule.criterion()),
        rule.evaluate(value),
    );
}

fn room_checks(a: &mut Assess<'_>, u: &Unit, tag: &str, title: &str) {
    let labels = |de: &str, it: &str| (format!("{title} · {de}"), format!("{title} · {it}"));
    let (de, it) = labels("Stoffauswahl der Agentur", "Elenco sostanze dell’Agenzia");
    a.test(
        &format!("{tag}-selection"),
        "4.3",
        &de,
        &it,
        u.requested.len().to_string(),
        if u.requested.is_empty() {
            Outcome::Missing
        } else {
            Outcome::Review
        },
    );
    a.doc(&format!("{tag}-agency"), "4.3", &de, &it);
    if u.rooms.is_empty() {
        let (de, it) = labels("Geprüfte Räume", "Locali esaminati");
        a.test(
            &format!("{tag}-rooms"),
            "4.3",
            &de,
            &it,
            "–".into(),
            Outcome::Missing,
        );
    }
    for q in &u.rooms {
        let id = format!("{tag}-r{}", q.id);
        let who = format!("{title} · {}", q.name);
        a.test(
            &format!("{id}-method"),
            "4.3",
            &format!("{who} · Messverfahren"),
            &format!("{who} · Metodo"),
            match q.method {
                Sampling::Open => "–",
                Sampling::Active => "UNI EN ISO 16000",
                Sampling::Passive => "UNI EN 14412",
            }
            .into(),
            if q.name.trim().is_empty() || q.method == Sampling::Open {
                Outcome::Missing
            } else {
                Outcome::Review
            },
        );
        for &rule in limits::ROOM {
            // Include unsolicited results as well. Removing a requested
            // pollutant from the selection must not hide an existing reading.
            if u.requested.contains(rule.code) || q.values.contains_key(rule.code) {
                check_value(
                    a,
                    &id,
                    "4.3 · 7",
                    &who,
                    rule,
                    q.values.get(rule.code).copied(),
                );
            }
        }
    }
    let (de, it) = labels(
        "Unterzeichneter Messbericht mit Räumen, Methode, Norm und Ergebnissen",
        "Rapporto firmato con locali, metodo, norma ed esiti",
    );
    a.doc(&format!("{tag}-report"), "4.3", &de, &it);
}

pub(super) fn audit(a: &mut Assess<'_>, dwelling: bool, units: Option<f64>, fans: usize) {
    let cfg = a.cfg;
    let list = &cfg.indoor;
    if list.empty() && !cfg.has("no_vent") {
        return;
    }
    if !dwelling {
        a.test(
            "air-scope",
            "4.1",
            "Nichtwohnnutzung erfordert Lüftung mit Rückgewinnung",
            "Uso non residenziale, ventilazione con recupero necessaria",
            "4.2 / 4.3".into(),
            if cfg.has("no_vent") || fans == 0 {
                Outcome::Failed
            } else {
                Outcome::Review
            },
        );
        return;
    }
    let count = list.units.len();
    let expected = units.filter(|x| *x >= 1.);
    a.test(
        "air-units",
        "4.1",
        "Erfasste Einheiten mit Nachweisweg",
        "Unità con modalità di verifica",
        format!("{count}   /   {}", val(expected)),
        if count == 0
            || list
                .units
                .iter()
                .any(|u| u.route == Route::Open || u.name.trim().is_empty())
        {
            Outcome::Missing
        } else {
            observed(expected.map(|n| n == count as f64))
        },
    );
    if count == 0 {
        a.doc(
            "products",
            "4.2–3",
            "Emissionsarme Produkte oder Messung je Einheit",
            "Prodotti a basse emissioni o misura per unità",
        );
        return;
    }
    let mut used = BTreeSet::new();
    let mut covered = BTreeSet::<u32>::new();
    let mut mechanical = false;
    for u in &list.units {
        let tag = format!("air-u{}", u.id);
        let title = format!("U{} · {}", u.id, u.name);
        let label = |l| format!("{title} · {}", u.route.label(l));
        let specific = match u.route {
            Route::Open => Outcome::Missing,
            Route::Mechanical if fans == 0 || cfg.has("no_vent") => Outcome::Failed,
            Route::Products if !u.complete => Outcome::Missing,
            _ if u.name.trim().is_empty() || !used.insert(u.name.trim().to_lowercase()) => {
                Outcome::Missing
            }
            _ => Outcome::Review,
        };
        let product_list = u
            .products
            .iter()
            .map(|n| format!("P{n}"))
            .collect::<Vec<_>>()
            .join(", ");
        let info = match u.route {
            Route::Measurement => format!("{} ×", u.rooms.len()),
            Route::Products if !product_list.is_empty() => product_list,
            Route::Products => "0".into(),
            Route::Mechanical => format!("{fans} ×"),
            Route::Open => "–".into(),
        };
        a.test(
            &format!("{tag}-route"),
            "4.1",
            &label(Lang::De),
            &label(Lang::It),
            info,
            specific,
        );
        match u.route {
            Route::Open => (),
            Route::Mechanical => mechanical = true,
            Route::Measurement => room_checks(a, u, &tag, &title),
            Route::Products => {
                covered.extend(&u.products);
                a.test(
                    &format!("{tag}-complete"),
                    "4.2",
                    &format!("{title} · Vollständigkeit bis zur luftdichten Schicht"),
                    &format!("{title} · Inventario fino allo strato di tenuta all’aria"),
                    if u.complete { "✓" } else { "–" }.into(),
                    if u.complete {
                        Outcome::Review
                    } else {
                        Outcome::Missing
                    },
                );
                if u.products.is_empty() {
                    a.doc(
                        &format!("{tag}-empty"),
                        "4.2",
                        &format!("{title} · Keine betroffenen Produkte nachweisen"),
                        &format!("{title} · Attestare assenza di prodotti soggetti"),
                    );
                }
            }
        }
    }
    if !mechanical && fans > 0 {
        a.test(
            "air-assignment",
            "4.1",
            "Zuordnung der Lüftungsgeräte prüfen",
            "Verificare assegnazione delle unità di ventilazione",
            fans.to_string(),
            Outcome::Review,
        );
    }
    if !covered.is_empty() {
        products::timing(a, list);
    }
    for p in &list.products {
        if covered.contains(&p.id) {
            products::audit(a, list, p);
        } else {
            a.test(
                &format!("air-p{}-unused", p.id),
                "4.2",
                "Produkt ohne zugeordnete Einheit",
                "Prodotto senza un’unità assegnata",
                format!("P{} · {}", p.id, p.name),
                Outcome::Review,
            );
        }
    }
}
