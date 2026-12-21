//! Nature 2026 §§2.3–2.7. Eligibility, the effect of the input
//! checkboxes and supporting documents are three separate questions.
use super::*;
use chrono::NaiveDate;
use environment::{Part, Slot};
mod evidence;
mod export;
mod tally;
pub use tally::Tally;
#[cfg(test)]
mod tests;
pub(in crate::klimahaus::static137) use export::write;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    #[default]
    Other,
    Stone,
    Brick,
    Wood,
}
impl Material {
    pub const ALL: [Self; 4] = [Self::Other, Self::Stone, Self::Brick, Self::Wood];
    pub fn name(self, l: Lang) -> &'static str {
        match self {
            Self::Other => l.t("Sonstiges", "Altro"),
            Self::Stone => l.t("Naturstein", "Pietra naturale"),
            Self::Brick => l.t("Ziegel", "Laterizio"),
            Self::Wood => l.t("Holz", "Legno"),
        }
    }
    pub fn limit(self) -> Option<f64> {
        match self {
            Self::Stone => Some(200.),
            Self::Brick | Self::Wood => Some(500.),
            Self::Other => None,
        }
    }
    pub fn sites(self, l: Lang) -> Vec<&'static str> {
        match self {
            Self::Other => vec![],
            Self::Stone => vec![
                l.t("Abbau", "Estrazione"),
                l.t("Verarbeitung", "Lavorazione"),
                l.t("Lieferung", "Fornitura"),
            ],
            Self::Brick => vec![
                l.t("Lehmgewinnung", "Estrazione argilla"),
                l.t("Produktion", "Produzione"),
                l.t("Verarbeitung", "Lavorazione"),
                l.t("Lieferung", "Fornitura"),
            ],
            Self::Wood => vec![
                l.t("Fällung", "Abbattimento"),
                l.t("Verarbeitung", "Lavorazione"),
                l.t("Lieferung", "Fornitura"),
            ],
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Certificate {
    #[default]
    None,
    Fsc,
    Pefc,
    Iso14024,
    KlimaFactory,
    Precertified,
}
impl Certificate {
    pub const ALL: [Self; 6] = [
        Self::None,
        Self::Fsc,
        Self::Pefc,
        Self::Iso14024,
        Self::KlimaFactory,
        Self::Precertified,
    ];
    pub fn name(self, l: Lang) -> &'static str {
        match self {
            Self::None => l.t("Kein Zertifikat angesetzt", "Nessun certificato"),
            Self::Fsc => "FSC",
            Self::Pefc => "PEFC",
            Self::Iso14024 => l.t(
                "Umweltzeichen Typ I · ISO 14024",
                "Marchio di tipo I · ISO 14024",
            ),
            Self::KlimaFactory => "KlimaFactory",
            Self::Precertified => l.t(
                "KlimaFactory · Vorzertifizierung",
                "KlimaFactory · precertificazione",
            ),
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    #[default]
    Unknown,
    Database,
    Equivalent,
    EpdA1,
    EpdA2,
}
impl Origin {
    pub const ALL: [Self; 5] = [
        Self::Unknown,
        Self::Database,
        Self::Equivalent,
        Self::EpdA1,
        Self::EpdA2,
    ];
    pub fn name(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t("Offen", "Da definire"),
            Self::Database => l.t("KlimaHaus-Datenbank", "Banca dati CasaClima"),
            Self::Equivalent => l.t(
                "Vergleichsmaterial der Datenbank",
                "Materiale analogo in banca dati",
            ),
            Self::EpdA1 => "EPD · EN 15804+A1",
            Self::EpdA2 => "EPD · EN 15804+A2",
        }
    }
    pub fn epd(self) -> bool {
        matches!(self, Self::EpdA1 | Self::EpdA2)
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Product {
    pub material: Material,
    pub regional: bool,
    pub distances: [Option<f64>; 4],
    pub certificate: Certificate,
    pub certification: String,
    pub origin: Origin,
    pub reference: String,
    pub issued: String,
    pub expires: String,
    pub independent: Option<bool>,
    pub storage: Option<bool>,
    pub process_source: String,
    pub a2_ghg: Option<bool>,
}
fn date(v: &str) -> Option<NaiveDate> {
    if v.len() != 10 {
        return None;
    }
    NaiveDate::parse_from_str(v, "%Y-%m-%d")
        .ok()
        .filter(|d| d.format("%Y-%m-%d").to_string() == v)
}
impl Product {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        for txt in [&self.reference, &self.certification, &self.process_source] {
            ensure!(
                txt.chars().count() <= 350 && !txt.chars().any(char::is_control),
                "Produktnachweis / Documentazione prodotto"
            );
        }
        for d in [&self.issued, &self.expires] {
            ensure!(
                d.is_empty() || date(d).is_some(),
                "EPD · JJJJ-MM-TT / AAAA-MM-GG"
            );
        }
        let count = self.material.sites(Lang::De).len();
        for (i, d) in self.distances.iter().enumerate() {
            ensure!(
                d.is_none_or(|d| i < count && (0.0..=21000.).contains(&d)),
                "Entfernung / Distanza"
            );
        }
        Ok(())
    }
    pub fn qualifies(&self) -> bool {
        match self.certificate {
            Certificate::None => false,
            Certificate::Fsc | Certificate::Pefc => self.material == Material::Wood,
            _ => true,
        }
    }
    pub fn distance_check(&self) -> Outcome {
        let Some(limit) = self.material.limit() else {
            return Outcome::Failed;
        };
        let sites = &self.distances[..self.material.sites(Lang::De).len()];
        if sites.iter().flatten().any(|d| *d > limit || *d < 0.) {
            Outcome::Failed
        } else if sites.iter().any(Option::is_none) {
            Outcome::Missing
        } else {
            Outcome::Met
        }
    }
    fn flags(&self) -> [bool; 2] {
        [
            self.qualifies(),
            self.regional && self.distance_check() == Outcome::Met,
        ]
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Ord, PartialOrd)]
#[serde(rename_all = "snake_case")]
pub enum Requirement {
    Finishes,
    Etics,
    Reused,
    Ozone,
    Metal,
    Tin,
    Plasticizers,
    Lead,
    Tropical,
}
impl Requirement {
    pub const ALL: [Self; 9] = [
        Self::Finishes,
        Self::Etics,
        Self::Reused,
        Self::Ozone,
        Self::Metal,
        Self::Tin,
        Self::Plasticizers,
        Self::Lead,
        Self::Tropical,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Self::Finishes => "finishes",
            Self::Etics => "etics",
            Self::Reused => "reused",
            Self::Ozone => "ozone",
            Self::Metal => "metal",
            Self::Tin => "tin",
            Self::Plasticizers => "plasticizers",
            Self::Lead => "lead",
            Self::Tropical => "tropical",
        }
    }
    pub fn title(self, l: Lang) -> &'static str {
        match self {
            Self::Finishes => l.t(
                "Verkleidungen, Oberflächen, Abdichtungen und Folien in der Hülle erfasst",
                "Rivestimenti, finiture, impermeabilizzazioni e membrane registrati",
            ),
            Self::Etics => l.t(
                "WDVS vollständig bis auf Dübel oder kein WDVS",
                "Cappotto completo esclusi i tasselli o cappotto assente",
            ),
            Self::Reused => l.t(
                "Erhaltene Schichten bei Teilabbruch geprüft oder kein Teilabbruch",
                "Strati conservati verificati o nessuna demolizione parziale",
            ),
            Self::Ozone => l.t(
                "Ausschluss der Stoffe nach Nature 2.7 und EU 2024/590 geprüft",
                "Verificata esclusione delle sostanze di Nature 2.7 e UE 2024/590",
            ),
            Self::Metal => l.t(
                "Keine Kunststoffe mit Schwermetallen",
                "Nessuna plastica con metalli pesanti",
            ),
            Self::Tin => l.t(
                "Keine Kunststoffe mit zinnorganischen Verbindungen",
                "Nessuna plastica con composti organostannici",
            ),
            Self::Plasticizers => l.t(
                "Keine Kunststoffe mit nieder- oder hochmolekularen Phthalaten",
                "Nessuna plastica con ftalati a basso o alto peso molecolare",
            ),
            Self::Lead => l.t(
                "Keine Bleifolien und Bleche aus Blei",
                "Nessun foglio o lamina di piombo",
            ),
            Self::Tropical => l.t(
                "Tropenholz nur mit FSC oder PEFC oder kein Tropenholz",
                "Legno tropicale solo con FSC o PEFC oppure assente",
            ),
        }
    }
    pub fn article(self) -> &'static str {
        if self <= Self::Reused { "2.3" } else { "2.7" }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub products: BTreeMap<String, Product>,
    pub checks: BTreeMap<Requirement, bool>,
    pub concrete: Option<bool>,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.products.len() <= 500, "Produktliste / Elenco prodotti");
        for (key, v) in &self.products {
            ensure!(
                !key.is_empty() && key.len() <= 4096 && !key.chars().any(char::is_control),
                "Produkt / Prodotto"
            );
            v.validate()?;
        }
        Ok(())
    }
}
/// The coloured input beneath a checkbox is not its linked value.
pub fn bonus_fields(v: &Slot) -> Option<[String; 2]> {
    let cols = match v.part {
        Part::Layer => ["AR", "AS"],
        Part::Glass | Part::Frame => ["AB", "AC"],
        _ => return None,
    };
    Some(cols.map(|col| format!("{}!{col}{}", v.sheet, v.row)))
}
pub(in crate::klimahaus::static137) fn feed(
    t: &Template,
    plan: &mut Plan,
    s: &Settings,
) -> Result<()> {
    let survey = &s.audit.products;
    survey.validate()?;
    for slot in &plan.products {
        if !environment::required(slot, &plan.fields) {
            continue;
        }
        let Some(q) = survey.products.get(&slot.key) else {
            continue;
        };
        let Some(fields) = bonus_fields(slot) else {
            continue;
        };
        for (field, apply) in fields.into_iter().zip(q.flags()) {
            if !apply {
                continue;
            }
            let key = t.input(&field)?;
            ensure!(
                matches!(
                    t.book.control(key),
                    Some(kionov_rechenblatt::Control::Checkbox)
                ),
                "Kontrollkästchen / Casella · {field}"
            );
            plan.fields.insert(field.clone(), Input::Flag(true));
            plan.origins.insert(field, "nature".into());
        }
    }
    Ok(())
}

pub use evidence::{Position, Proof, accepts, issue};
fn flag(fields: &Fields, key: &str) -> bool {
    matches!(fields.get(key), Some(Input::Flag(true) | Input::Number(1.)))
}
fn group(values: impl IntoIterator<Item = Outcome>) -> Outcome {
    let values = values.into_iter().collect::<Vec<_>>();
    [
        Outcome::Failed,
        Outcome::Missing,
        Outcome::Document,
        Outcome::Review,
    ]
    .into_iter()
    .find(|state| values.contains(state))
    .unwrap_or(Outcome::Met)
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summary {
    pub positions: Vec<Position>,
    pub values: BTreeMap<String, f64>,
    pub unmapped: Vec<String>,
    pub unused: Vec<String>,
    pub tests: Vec<Decision>,
    pub reconciled: bool,
    pub capped: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tally: Option<Tally>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Decision {
    pub requirement: Requirement,
    pub answer: Option<bool>,
    pub outcome: Outcome,
}
impl Review {
    /// Distinguish a computed score from the evidence check. An unverified
    /// inventory keeps its open status even when Excel returns a number.
    pub fn icc_summary(&self, l: Lang) -> Option<String> {
        let check = self.checks.iter().find(|q| q.id == "nature-icc")?;
        let data = self.products.as_ref()?;
        let score = data.score("L53")?;
        if !data.reconciled || !score.is_finite() {
            return None;
        }
        let sign = if score > 250. { ">" } else { "≤" };
        let mut label = format!(
            "Nature · ICC {} {sign} 250 {}",
            l.num(score, 0),
            l.t("Punkte", "punti")
        );
        if self.preliminary || matches!(check.outcome, Outcome::Missing | Outcome::Review) {
            label.push_str(l.t(" · Vorprüfung", " · Verifica preliminare"));
        }
        Some(label)
    }
}

impl Summary {
    pub fn score(&self, key: &str) -> Option<f64> {
        self.values.get(key).copied()
    }
    pub fn applied(&self) -> usize {
        self.positions.iter().filter(|v| v.marked()).count()
    }
    pub fn certificates(&self) -> usize {
        self.positions
            .iter()
            .filter(|q| !q.certificate.is_empty())
            .count()
    }
    pub fn regional(&self) -> usize {
        self.positions
            .iter()
            .filter(|q| !q.regional.is_empty())
            .count()
    }
    pub fn pending(&self) -> usize {
        self.positions
            .iter()
            .filter(|q| q.outcome() != Outcome::Met)
            .count()
    }
    pub fn evidence(&self) -> (usize, usize) {
        let mut docs = self.positions.iter().flat_map(|q| &q.documents);
        (
            docs.clone().filter(|q| q.current > 0).count(),
            docs.by_ref().count(),
        )
    }
    pub fn status(&self) -> Outcome {
        let mut list = self
            .positions
            .iter()
            .map(Position::outcome)
            .collect::<Vec<_>>();
        if list.is_empty() {
            return Outcome::Missing;
        }
        if !self.unmapped.is_empty()
            || !self.unused.is_empty()
            || !self.reconciled
            || (self.applied() > 0 && !self.tally.as_ref().is_some_and(|t| t.equal))
        {
            list.push(Outcome::Review);
        }
        group(list)
    }
}
// In 1.3.7 the life-cycle score drops fractions twice, including
// negative fractions. Construction keeps the unrounded points.
pub(in crate::klimahaus::static137) fn icc_whole(x: f64) -> f64 {
    if (x.round() - x).abs() < 1e-10 {
        x.round()
    } else {
        x.trunc()
    }
}
fn reconcile(values: &BTreeMap<String, f64>) -> (bool, bool) {
    let get = |k: &str| values.get(k).copied();
    let Some((c, r)) = get("K43").zip(get("K47")) else {
        return (false, false);
    };
    let capped = c + r < -100.;
    let Some(b) = get("K49") else {
        return (false, capped);
    };
    let mean = |a, b, d| Some((get(a)? + get(b)? + get(d)?) / 3.);
    let construction = get("K34").zip(get("K53")).zip(mean("K26", "K28", "K30"));
    let lifecycle = get("L34").zip(get("L53")).zip(mean("L26", "L28", "L30"));
    let valid = c <= 0.
        && r <= 0.
        && (-100.0..=0.0).contains(&b)
        && (b - (c + r).max(-100.)).abs() < 1e-6
        && construction
            .is_some_and(|((x, y), avg)| (x - avg).abs() < 1e-6 && (x + b - y).abs() < 1e-6)
        && lifecycle.is_some_and(|((x, y), avg)| x == icc_whole(avg) && y == icc_whole(x + b));
    (valid, capped)
}
fn inspect_products(
    t: &Template,
    calc: &mut Calculation<'_>,
    plan: &Plan,
    s: &Settings,
    scope: &str,
) -> Summary {
    let survey = &s.audit.products;
    let mut positions = BTreeMap::new();
    let mut mapped = BTreeSet::new();
    let mut unused = Vec::new();
    for slot in &plan.products {
        if !environment::required(slot, &plan.fields) {
            continue;
        }
        if let Some(fields) = bonus_fields(slot) {
            mapped.extend(fields);
            let visible = if slot.part == Part::Layer {
                ["U", "V"]
            } else {
                ["S", "T"]
            };
            for col in visible {
                let field = format!("{}!{col}{}", slot.sheet, slot.row);
                if plan.fields.get(&field).is_some_and(|v| {
                    !matches!(v, Input::Flag(false) | Input::Number(0.) | Input::Blank)
                        && !v.display().trim().is_empty()
                }) {
                    unused.push(field);
                }
            }
        }
        positions
            .entry(slot.key.clone())
            .or_insert_with(|| Position {
                key: slot.key.clone(),
                product: slot.product.clone(),
                name: slot.name.clone(),
                part: slot.part,
                certificate: Vec::new(),
                regional: Vec::new(),
                documents: Vec::new(),
                issues: BTreeMap::new(),
            });
    }
    let mut unmapped = Vec::new();
    for k in survey
        .products
        .keys()
        .filter(|k| !positions.contains_key(*k))
    {
        unmapped.push(k.clone());
    }
    for (sheet, start, end, cols) in (1..=30)
        .map(|k| (k.to_string(), 15, 27, ["AR", "AS"]))
        .chain([
            (WINDOWS.into(), 8, 19, ["AB", "AC"]),
            (WINDOWS.into(), 23, 34, ["AB", "AC"]),
        ])
    {
        for row in start..=end {
            for col in cols {
                let field = format!("{sheet}!{col}{row}");
                if !mapped.contains(&field) && flag(&plan.fields, &field) {
                    unmapped.push(field);
                }
            }
        }
    }
    for p in positions.values_mut() {
        p.evaluate(plan, s, scope);
    }
    let mut values = BTreeMap::new();
    for cell in [
        "K26", "L26", "K28", "L28", "K30", "L30", "K34", "L34", "K41", "K43", "K45", "K47", "K49",
        "K53", "L53",
    ] {
        if let Some(v) = t
            .book
            .key("Nature", cell)
            .ok()
            .and_then(|k| calc.value(k).number())
            .filter(|v| v.is_finite())
        {
            values.insert(cell.into(), v);
        }
    }
    let (reconciled, capped) = reconcile(&values);
    let tests = Requirement::ALL
        .into_iter()
        .map(|requirement| {
            let answer = survey.checks.get(&requirement).copied();
            Decision {
                requirement,
                answer,
                outcome: observed(answer),
            }
        })
        .collect();
    Summary {
        positions: positions.into_values().collect(),
        tally: None,
        values,
        tests,
        reconciled,
        capped,
        unmapped,
        unused,
    }
}
pub(super) fn audit(
    a: &mut Assess<'_>,
    t: &Template,
    calc: &mut Calculation<'_>,
    plan: &Plan,
    s: &Settings,
) {
    let mut b = inspect_products(t, calc, plan, s, &a.report.scope);
    if b.applied() > 0 || !b.unmapped.is_empty() || b.score("K49").is_some_and(|v| v.abs() > 1e-8) {
        b.tally = a
            .report
            .materials
            .as_ref()
            .and_then(|m| Tally::takeoff(plan, m, &mut b));
        let (label, state) = match b.tally.as_ref() {
            Some(t) => (
                format!(
                    "{} · {} m²   /   {} · {} m²   /   {} P",
                    t.certified.count,
                    val(Some(t.certified.area)),
                    t.regional.count,
                    val(Some(t.regional.area)),
                    val(Some(t.total))
                ),
                if t.equal {
                    Outcome::Met
                } else {
                    Outcome::Review
                },
            ),
            None => ("–".into(), Outcome::Missing),
        };
        a.test(
            "product-areas",
            "2.6",
            "Flächen und Einsätze für Bonuspunkte",
            "Superfici e utilizzi per i bonus",
            label,
            state,
        );
    }
    for d in &b.tests {
        let r = d.requirement;
        a.test(
            r.id(),
            r.article(),
            r.title(Lang::De),
            r.title(Lang::It),
            match d.answer {
                None => "–",
                Some(true) => "Ja / Sì",
                Some(false) => "Nein / No",
            }
            .into(),
            d.outcome,
        );
    }
    let (done, total) = b.evidence();
    a.test(
        "products",
        "2.4–2.6",
        "Produktdaten und Anhänge",
        "Dati prodotto e allegati",
        format!(
            "{} / {} · {done} / {total}",
            b.positions.len() - b.pending(),
            b.positions.len()
        ),
        b.status(),
    );
    if !b.unmapped.is_empty() || !b.unused.is_empty() {
        let text = b
            .unmapped
            .iter()
            .chain(&b.unused)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        a.test(
            "product-input",
            "2.6",
            "Bonusfelder ohne Zuordnung",
            "Caselle bonus senza associazione",
            text,
            Outcome::Review,
        );
    }
    a.test(
        "product-bonus",
        "2.6",
        "Zertifizierte und regionale Produkte",
        "Prodotti certificati e regionali",
        format!(
            "{} · {}   /   {} P",
            b.certificates(),
            b.regional(),
            val(b.score("K49"))
        ),
        if !b.reconciled {
            Outcome::Review
        } else if b.applied() == 0 {
            Outcome::Met
        } else {
            group(
                b.positions
                    .iter()
                    .filter(|p| p.marked())
                    .map(Position::outcome),
            )
        },
    );
    use application::supplement::{self, Kind};
    let sheet = s
        .application
        .sheets
        .get(&Kind::Concrete)
        .filter(|v| !v.empty());
    let (state, label) = match (s.audit.products.concrete, sheet) {
        (Some(false), None) => (
            Outcome::Review,
            "Kein Beton angegeben / Nessun calcestruzzo indicato".into(),
        ),
        (Some(false), Some(_)) => (Outcome::Failed, "Angaben prüfen / Verificare dati".into()),
        (_, Some(src)) => {
            let check = supplement::assess(Kind::Concrete, src, &s.application, &plan.fields);
            let share = check.concrete.and_then(|m| m.share);
            let state = group(
                check
                    .checks
                    .iter()
                    .map(|v| v.outcome)
                    .chain([Outcome::Review]),
            );
            (
                state,
                format!(
                    "{} %   /   {} %",
                    val(share),
                    val(src.number("precast_min"))
                ),
            )
        }
        _ => (Outcome::Missing, "–".into()),
    };
    a.test(
        "product-concrete",
        "2.7",
        "Ortbeton und Betonfertigteile im Gebäude",
        "Calcestruzzo in opera e prefabbricati",
        label,
        state,
    );
    a.report.products = Some(b);
}
