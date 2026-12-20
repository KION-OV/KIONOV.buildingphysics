//! Nature 2026 §3, tables 2–3. Inputs are read from the active model. The
//! workbook indicator stays intact, even if its rounding spans the threshold.
use super::*;
mod export;
mod read;
pub(super) use export::write;
pub fn use_label(i: u8, l: Lang) -> &'static str {
    match i {
        1 => l.t("Hotel mit 3 Sternen", "Albergo a 3 stelle"),
        2 => l.t("Hotel mit 4 Sternen", "Albergo a 4 stelle"),
        3 => l.t("Hotel mit 5 Sternen", "Albergo a 5 stelle"),
        4 => l.t("Wohngebäude", "Residenziale"),
        5 => l.t("Büro oder Schule", "Ufficio o scuola"),
        _ => "–",
    }
}
/// Only an active fixture on the requested variant may receive its data sheet.
pub(crate) fn accepts(cfg: &Settings, id: &str) -> bool {
    if id == "nature-water-data" {
        return cfg.parcel.is_some() || cfg.fields.keys().any(|k| k.starts_with("Wkw-idrico!"));
    }
    let Some(row) = id
        .strip_prefix("nature-water-product-")
        .and_then(|n| n.parse::<u32>().ok())
    else {
        return false;
    };
    (52..=61).contains(&row)
        && id == format!("nature-water-product-{row}")
        && matches!(cfg.fields.get(&format!("{SHEET}!B{row}")), Some(Input::Text(v)) if !v.trim().is_empty())
        && cfg
            .fields
            .get(&format!("{SHEET}!C{row}"))
            .and_then(Input::number)
            .is_some_and(|v| v > 0. && v.fract() == 0.)
}
pub fn site_label(kind: u8, l: Lang) -> &'static str {
    match kind {
        1 => l.t("Asphalt oder Beton", "Asfalto o cemento"),
        2 => l.t("Drainagepflaster", "Pavimento drenante"),
        3 => l.t("Kies auf dichter Fläche", "Ghiaia su fondo impermeabile"),
        4 => l.t(
            "Kies auf durchlässiger Fläche",
            "Ghiaia su fondo permeabile",
        ),
        5 => l.t("Steinplatten oder Pflaster", "Lastre o cubetti"),
        6 => l.t("Holzbelag", "Pavimentazione in legno"),
        7 => l.t("Ziegel- oder Metalldach", "Tegole o lamiera"),
        8 => l.t("Gründach 8–15 cm", "Verde pensile 8–15 cm"),
        9 => l.t("Gründach 16–25 cm", "Verde pensile 16–25 cm"),
        10 => l.t("Gründach 26–35 cm", "Verde pensile 26–35 cm"),
        11 => l.t("Gründach 36–50 cm", "Verde pensile 36–50 cm"),
        12 => l.t("Gründach über 50 cm", "Verde pensile oltre 50 cm"),
        13 => l.t("Bewässerte Grünfläche", "Prato irrigato"),
        14 => l.t("Grünfläche ohne Bewässerung", "Verde non irrigato"),
        _ => "–",
    }
}
pub fn route_label(code: u8, l: Lang) -> &'static str {
    match code {
        1 => l.t("Oberflächengewässer", "Acque superficiali"),
        2 => l.t("Regenwasserkanal", "Fognatura bianca"),
        3 => l.t("Schmutzwasserkanal", "Fognatura nera"),
        4 => l.t("Sickerschacht", "Pozzo disperdente"),
        5 => l.t("Speicher für Bewässerung", "Accumulo per irrigazione"),
        6 => l.t("Speicher für Hauswasser", "Accumulo per usi domestici"),
        _ => "–",
    }
}
pub fn fixture_label(code: u8, l: Lang) -> &'static str {
    match code {
        1 => "Bidet",
        2 => l.t("Dusche", "Doccia"),
        3 => l.t("Waschbecken", "Lavabo"),
        4 => l.t("Küchenspüle", "Lavello"),
        5 => "WC",
        _ => "–",
    }
}
pub fn item_label(row: u32, l: Lang) -> &'static str {
    match row {
        62 => l.t("Sanitärbedarf", "Fabbisogno sanitario"),
        64 => l.t("Regen vor Ort versickert", "Infiltrazione in loco"),
        65 => l.t("Regen für Bewässerung", "Pioggia per irrigazione"),
        66 => l.t("Regen für Hauswasser", "Pioggia per usi domestici"),
        67 => l.t("Grauwasser genutzt", "Acque grigie riutilizzate"),
        68 => l.t("Abwasser vor Ort behandelt", "Reflui trattati in loco"),
        71 => l.t("Trinkwasser", "Acqua potabile"),
        72 => l.t("Abwasser", "Reflui"),
        73 => l.t("Reinigung · Bedarf", "Pulizia · fabbisogno"),
        74 => l.t("Reinigung · Abwasser", "Pulizia · scarichi"),
        75 => l.t("Regenwasser in Kanal", "Pioggia in fognatura"),
        76 => l.t("Bewässerung", "Irrigazione"),
        79 => l.t("Wasserindex gesamt", "Indice idrico totale"),
        80 => l.t("Je Person und Tag", "Per persona al giorno"),
        _ => "–",
    }
}
pub const ITEMS: [u32; 14] = [62, 64, 65, 66, 67, 68, 71, 72, 73, 74, 75, 76, 79, 80];
pub const SHEET: &str = "Wkw-idrico";
pub const LIMIT: f64 = 30.;
pub const DAYS: f64 = 350.;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fixtures: BTreeMap<u32, Declaration>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub vegetation_cm: BTreeMap<u32, f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Declaration {
    /// Fixture category when the data was recorded. A new category requires confirmation.
    pub kind: u8,
    pub name: String,
    pub rate: Option<f64>,
    pub dual: Option<bool>,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self.fixtures.is_empty() && self.vegetation_cm.is_empty()
    }
    pub fn validate(&self) -> Result<()> {
        for (&row, item) in &self.fixtures {
            ensure!(
                (52..=61).contains(&row)
                    && (1..=5).contains(&item.kind)
                    && item.name.chars().count() <= 180
                    && !item.name.chars().any(char::is_control)
                    && item.rate.is_none_or(|n| n.is_finite() && n > 0. && n < 1e6)
                    && (item.kind == 5 || item.dual.is_none()),
                "Sanitärdaten / Dati sanitari · {row}"
            );
            Input::Text(item.name.clone()).check()?;
        }
        for (&row, &cm) in &self.vegetation_cm {
            ensure!(
                (16..=32).contains(&row) && cm.is_finite() && cm > 0. && cm < 1e6,
                "Vegetationsschicht / Substrato · {row}"
            );
        }
        Ok(())
    }
}
/// Indices in the 1.3.7 selection lists. Do not compare translated labels.
pub fn coefficient(kind: u8) -> Option<f64> {
    Some(match kind {
        1 | 7 => 0.95,
        2 | 6 => 0.50,
        3 => 0.70,
        4 => 0.30,
        5 => 0.80,
        8 => 0.45,
        9 => 0.35,
        10 => 0.25,
        11 => 0.20,
        12..=14 => 0.10,
        _ => return None,
    })
}
pub fn green_roof(cm: f64) -> Option<u8> {
    // Do not silently round depths falling between the published bands.
    match cm {
        8.0..=15.0 => Some(8),
        16.0..=25.0 => Some(9),
        26.0..=35.0 => Some(10),
        36.0..=50.0 => Some(11),
        v if v.is_finite() && v > 50. => Some(12),
        _ => None,
    }
}
pub fn rates(kind: u8, class: u8) -> Option<(f64, f64)> {
    let standard = match kind {
        2 => 18.,
        1 | 3..=5 => 12.,
        _ => return None,
    };
    let rate = match (kind, class) {
        (2, 1) => 8.,
        (2, 2) => 12.,
        (2, 3) => standard,
        (2, _) => return None,
        (4, 1) => 9.,
        (_, 1) => 6.,
        (_, 2) => standard,
        _ => return None,
    };
    Some((rate, standard))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Surface {
    pub row: u32,
    pub kind: u8,
    pub route: u8,
    pub area: Option<f64>,
    pub factor: Option<f64>,
    pub sealed: Option<f64>,
    pub depth_cm: Option<f64>,
    pub state: Outcome,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fixture {
    pub row: u32,
    pub kind: u8,
    pub class: u8,
    pub count: Option<f64>,
    pub rate: Option<f64>,
    pub limit: Option<f64>,
    pub grey: Option<bool>,
    pub local: Option<bool>,
    pub annual: Option<f64>,
    pub standard: Option<f64>,
    pub declaration: Option<Declaration>,
    pub state: Outcome,
    pub product: Outcome,
}
impl Fixture {
    pub fn unit(&self, l: Lang) -> &'static str {
        if self.kind == 5 {
            l.t("l/Vollspülung", "l/scarico completo")
        } else {
            "l/min"
        }
    }
    pub fn proof(&self) -> String {
        format!("nature-water-product-{}", self.row)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    pub cell: String,
    #[serde(default)]
    pub from_parcel: bool,
    pub actual: Option<f64>,
    pub expected: f64,
    pub equal: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Balance {
    pub inputs: Fields,
    pub values: Fields,
    pub errors: BTreeMap<String, String>,
    pub checks: Vec<Check>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parcel: Option<parcel::Layout>,
    pub surfaces: Vec<Surface>,
    pub fixtures: Vec<Fixture>,
    pub unused: Vec<u32>,
    pub dwelling: bool,
    pub use_kind: u8,
    pub confirmed: bool,
    pub improvement_pct: Option<f64>,
    pub displayed_pct: Option<f64>,
}
impl Balance {
    pub fn value(&self, addr: &str) -> Option<&Input> {
        self.inputs.get(addr).or_else(|| self.values.get(addr))
    }
    pub fn n(&self, addr: &str) -> Option<f64> {
        self.value(addr).and_then(Input::number)
    }
    pub fn text(&self, addr: &str) -> String {
        self.value(addr).map(Input::display).unwrap_or_default()
    }
    fn check(&mut self, addr: &str, expected: f64) {
        if !expected.is_finite() {
            return;
        }
        let actual = self.n(addr);
        self.checks.push(Check {
            cell: addr.into(),
            from_parcel: false,
            actual,
            expected,
            equal: actual.is_some_and(|v| close(v, expected)),
        });
    }
    pub fn days(&self) -> Outcome {
        let Some(days) = self.n("I41") else {
            return Outcome::Missing;
        };
        observed(Some(if self.dwelling || self.use_kind == 4 {
            days == DAYS
        } else {
            days.fract() == 0. && (1.0..=366.).contains(&days)
        }))
    }
    pub fn use_data(&self) -> Outcome {
        use Outcome::*;
        if self.use_kind == 0
            || ["I40", "I42", "I45", "N38"]
                .iter()
                .any(|a| self.n(a).is_none())
        {
            return Missing;
        }
        if self.n("N38") != Some(2.)
            || self.n("I40").unwrap() <= 0.
            || !self.n("I42").is_some_and(|v| v > 0. && v <= 1.)
            || self.n("I45").unwrap() <= 0.
            || ["I46", "I47", "I48"]
                .iter()
                .any(|a| self.n(a).is_some_and(|v| v < 0.))
        {
            return Failed;
        }
        if self.surfaces.iter().any(|s| matches!(s.route, 5 | 6))
            && !self.n("I46").is_some_and(|v| v > 0.)
        {
            return Missing;
        }
        if self.dwelling != (self.use_kind == 4) {
            return Review;
        }
        Met
    }
    pub fn site_state(&self) -> Outcome {
        if self.surfaces.is_empty() || !self.n("I6").is_some_and(|v| v > 0.) {
            return Outcome::Missing;
        }
        state(self.surfaces.iter().map(|q| q.state))
    }
    pub fn fixtures_state(&self) -> Outcome {
        if self.fixtures.is_empty() {
            return Outcome::Missing;
        }
        state(self.fixtures.iter().map(|q| q.state))
    }
    pub fn verified(&self) -> bool {
        !self.checks.is_empty() && self.errors.is_empty() && self.checks.iter().all(|q| q.equal)
    }
    pub fn rounded_limit(&self) -> bool {
        self.improvement_pct
            .zip(self.displayed_pct)
            .is_some_and(|(raw, d)| passes(raw) != passes(d))
    }
    pub fn index(&self) -> Outcome {
        use Outcome::*;
        let Some((raw, shown)) = self.improvement_pct.zip(self.displayed_pct) else {
            return Missing;
        };
        if self.rounded_limit() || !self.verified() {
            return Review;
        }
        if !passes(raw) && !passes(shown) {
            return Failed;
        }
        if !self.confirmed
            || [
                self.days(),
                self.use_data(),
                self.site_state(),
                self.fixtures_state(),
            ]
            .iter()
            .any(|q| *q != Met)
            || !self.unused.is_empty()
            || self.fixtures.iter().any(|q| q.product == Failed)
        {
            return Review;
        }
        Met
    }
}
fn passes(value: f64) -> bool {
    value >= LIMIT || close(value, LIMIT)
}
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.)
}
fn state(items: impl Iterator<Item = Outcome>) -> Outcome {
    use Outcome::*;
    items.fold(Met, |a, b| match (a, b) {
        (Failed, _) | (_, Failed) => Failed,
        (Missing, _) | (_, Missing) => Missing,
        (Met, Met) => Met,
        _ => Review,
    })
}
fn product(kind: u8, limit: Option<f64>, d: Option<&Declaration>) -> Outcome {
    use Outcome::*;
    let Some((limit, d)) = limit.zip(d) else {
        return Missing;
    };
    if kind != d.kind {
        return Review;
    }
    if d.name.trim().is_empty() {
        return Missing;
    }
    let Some(rate) = d.rate else { return Missing };
    if rate > limit && !close(rate, limit) {
        return Failed;
    }
    if kind == 5 {
        let Some(dual) = d.dual else { return Missing };
        if !dual && limit < 12. {
            return Failed;
        }
        if dual && limit == 12. {
            return Review;
        }
    }
    // A data sheet is the only acceptable proof. A typed value is a plausibility check.
    Review
}

pub(super) fn read(
    t: &Template,
    calc: &mut Calculation<'_>,
    cfg: &Audit,
    plan: &Plan,
    residence: bool,
) -> Option<Balance> {
    (cfg.has("water_verified")
        || !cfg.water.empty()
        || plan.fields.keys().any(|k| k.starts_with("Wkw-idrico!")))
    .then(|| {
        let mut b = read::balance(t, calc, cfg, residence);
        if let Some(q) = &plan.parcel {
            b.parcel = Some(q.clone());
            let start = b.checks.len();
            b.check("I6", q.reference_m2);
            b.check("I7", q.sealed_m2);
            for (&row, &area) in &q.allocated {
                b.check(&format!("I{row}"), area);
            }
            for check in &mut b.checks[start..] {
                check.from_parcel = true;
            }
        }
        b
    })
}
pub(super) fn audit(a: &mut Assess<'_>) {
    use Outcome::{Met, Missing, Review};
    let Some(b) = a.report.water.take() else {
        a.test(
            "water",
            "3.1",
            "Verbesserung des Wasserindex",
            "Miglioramento indice idrico",
            "– / ≥ 30 %".into(),
            Missing,
        );
        a.doc(
            "water-data",
            "3.2",
            "Grundstücksplan und Sanitärdatenblätter",
            "Planimetria e schede dei sanitari",
        );
        return;
    };
    a.test(
        "water",
        "3.1",
        "Verbesserung des Wasserindex",
        "Miglioramento indice idrico",
        format!("{} % / ≥ 30 %", val(b.displayed_pct)),
        b.index(),
    );
    a.test(
        "water-ratio",
        "3.1",
        "Ungerundetes Verhältnis der Jahressummen",
        "Rapporto dei totali annui senza arrotondamento",
        format!("{} % / ≥ 30 %", val(b.improvement_pct)),
        if b.rounded_limit() {
            Review
        } else {
            observed(b.improvement_pct.map(passes))
        },
    );
    let target = if b.dwelling || b.use_kind == 4 {
        " / 350"
    } else {
        ""
    };
    a.test(
        "water-days",
        "3.2",
        "Nutzungstage",
        "Giorni di utilizzo",
        format!("{}{target} d/a", val(b.n("I41"))),
        b.days(),
    );
    a.test(
        "water-use",
        "3.2",
        "Nutzung, Personen, Niederschlag und Speicher",
        "Uso, persone, precipitazioni e accumulo",
        format!(
            "{} · {} · {} mm/a · {} m³",
            b.text("G39"),
            val(b.n("I40")),
            val(b.n("I45")),
            val(b.n("I46"))
        ),
        b.use_data(),
    );
    a.test(
        "water-input",
        "3.2",
        "Vollständigkeit der Angaben bestätigt",
        "Completezza dei dati confermata",
        if b.confirmed { "✓" } else { "–" }.into(),
        if b.confirmed { Review } else { Missing },
    );
    a.test(
        "water-surfaces",
        "3.2 · 2",
        "Grundstück und versiegelte Fläche",
        "Lotto e superficie impermeabile",
        format!("{} m² · {} m²", val(b.n("I6")), val(b.n("I7"))),
        b.site_state(),
    );
    a.test(
        "water-balance",
        "3.2",
        "Kontrolle der Flächen, Mengen und Summen",
        "Controllo di superfici, quantità e totali",
        format!(
            "{} / {}",
            b.checks.iter().filter(|q| q.equal).count(),
            b.checks.len()
        ),
        if b.verified() { Met } else { Review },
    );
    for q in &b.surfaces {
        if q.state != Met || (8..=12).contains(&q.kind) {
            let cm = if (8..=12).contains(&q.kind) {
                format!(" · {} cm", val(q.depth_cm))
            } else {
                String::new()
            };
            a.test(
                &format!("water-surface-{}", q.row),
                "3.2 · 2",
                &format!("Befestigung und Ablauf · {}", q.row),
                &format!("Superficie e deflusso · {}", q.row),
                format!("{} m² · {}{cm}", val(q.area), val(q.factor)),
                q.state,
            );
        }
    }
    if let Some(q) = &b.parcel {
        a.test(
            "water-data",
            "3.2",
            "Abgeleiteten Grundstücksplan prüfen",
            "Verificare la planimetria generata",
            format!("KH-30-{} · {} m²", q.floor, num(q.reference_m2)),
            Review,
        );
    } else {
        a.doc(
            "water-data",
            "3.2",
            "Grundstücksplan mit Befestigungen und Flächen",
            "Planimetria con pavimentazioni e superfici",
        );
    }
    a.test(
        "water-fixtures",
        "3.2 · 3",
        "Sanitärobjekte, Menge und Verbrauchsklasse",
        "Sanitari, numero e classe di consumo",
        b.fixtures.len().to_string(),
        b.fixtures_state(),
    );
    for q in &b.fixtures {
        let row = q.row;
        let name = format!("{row} · {}", b.text(&format!("B{row}")));
        let flow = q
            .declaration
            .as_ref()
            .and_then(|d| (d.kind == q.kind).then_some(d.rate).flatten());
        let unit = if q.kind == 5 { "l" } else { "l/min" };
        a.test(
            &format!("water-rate-{row}"),
            "3.2 · 3",
            &format!("Verbrauch · {name}"),
            &format!("Consumo · {name}"),
            format!("{} / {} {unit}", val(flow), val(q.limit)),
            q.product,
        );
        a.doc(
            &q.proof(),
            "3.2 · 3",
            &format!("Produktdatenblatt · {name}"),
            &format!("Scheda tecnica · {name}"),
        );
    }
    if !b.unused.is_empty() {
        a.test(
            "water-unused",
            "3.2",
            "Nicht mehr zugeordnete Daten",
            "Dati non più assegnati",
            b.unused
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            Review,
        );
    }
    a.report.water = Some(b);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nature_tables_and_depth_boundaries() {
        assert_eq!(coefficient(3), Some(0.7));
        assert_eq!(coefficient(4), Some(0.3));
        assert_eq!(coefficient(0), None);
        for (x, k) in [
            (8., 8),
            (15., 8),
            (16., 9),
            (25., 9),
            (26., 10),
            (35., 10),
            (36., 11),
            (50., 11),
            (50.01, 12),
        ] {
            assert_eq!(green_roof(x), Some(k));
        }
        for x in [7.9, 15.01, 25.9, 35.87, f64::INFINITY] {
            assert_eq!(green_roof(x), None);
        }
        assert_eq!(rates(2, 1), Some((8., 18.)));
        assert_eq!(rates(2, 2), Some((12., 18.)));
        assert_eq!(rates(4, 1), Some((9., 12.)));
        assert_eq!(rates(5, 2), Some((12., 12.)));
        assert_eq!(rates(2, 4), None);
        let mut d = Declaration {
            kind: 5,
            name: "Test".into(),
            rate: Some(6.),
            dual: Some(false),
        };
        assert_eq!(product(5, Some(6.), Some(&d)), Outcome::Failed);
        d.dual = Some(true);
        assert_eq!(product(5, Some(6.), Some(&d)), Outcome::Review);
        d.rate = Some(6.1);
        assert_eq!(product(5, Some(6.), Some(&d)), Outcome::Failed);
        assert_eq!(product(1, Some(6.), Some(&d)), Outcome::Review);
    }
    #[test]
    fn days_and_rounded_result_are_independent() {
        let mut b = Balance {
            dwelling: true,
            confirmed: true,
            ..Default::default()
        };
        assert_eq!(b.days(), Outcome::Missing);
        b.inputs.insert("I41".into(), 365.0.into());
        assert_eq!(b.days(), Outcome::Failed);
        b.dwelling = false;
        assert_eq!(b.days(), Outcome::Met);
        b.use_kind = 4;
        assert_eq!(b.days(), Outcome::Failed);
        b.inputs.insert("I41".into(), 350.0.into());
        assert_eq!(b.days(), Outcome::Met);
        b.improvement_pct = Some(29.864856574);
        b.displayed_pct = Some(30.);
        assert!(b.rounded_limit());
        assert_eq!(b.index(), Outcome::Review);
        b.improvement_pct = Some(30.);
        assert!(!b.rounded_limit());
        let mut s = Survey::default();
        s.vegetation_cm.insert(15, 10.);
        assert!(s.validate().is_err());
        s.vegetation_cm.clear();
        s.fixtures.insert(
            52,
            Declaration {
                kind: 2,
                name: "=1".into(),
                ..Default::default()
            },
        );
        assert!(s.validate().is_err());
    }
}
