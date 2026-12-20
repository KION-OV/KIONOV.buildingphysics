//! Nature 2026 §7. On-site measurements, distinct from the room-acoustics
//! model. Numerical results, sampling coverage and documents are separate.
use super::*;
mod sampling;
mod table;
pub use table::ResultRow;
pub(super) use table::export;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Unspecified,
    Single,
    Dwellings,
    Mixed,
    Services,
    Hospitality,
    Care,
    Outside,
}
impl Category {
    pub fn from_usage(usage: usize) -> Self {
        match usage {
            1 | 7 | 9..=12 => Self::Services,
            2 => Self::Single,
            3 => Self::Dwellings,
            4 => Self::Mixed,
            6 => Self::Hospitality,
            8 => Self::Care,
            5 | 13..=16 => Self::Outside,
            _ => Self::Unspecified,
        }
    }
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Single => l.t(
                "Einfamilienhaus oder einzelne Wohneinheit",
                "Casa unifamiliare o singola abitazione",
            ),
            Self::Dwellings => l.t("Mehrfamilienhaus", "Edificio plurifamiliare"),
            Self::Mixed => l.t(
                "Wohn- und Büronutzung getrennt prüfen",
                "Verificare separatamente abitazioni e uffici",
            ),
            Self::Services => l.t(
                "Büro, Handel und Freizeit · E.2, E.4, E.5",
                "Uffici, commercio e attività ricreative · E.2, E.4, E.5",
            ),
            Self::Hospitality => l.t("Beherbergung · E.1 (3)", "Struttura ricettiva · E.1 (3)"),
            Self::Care => l.t(
                "Krankenhaus oder Pflegeheim · E.3",
                "Ospedale o casa di cura · E.3",
            ),
            Self::Outside => l.t(
                "Keine Kategorie aus Tabelle 11 oder 12",
                "Categoria esclusa dalle tabelle 11 e 12",
            ),
            Self::Unspecified => l.t(
                "Nutzung im Projekt festlegen",
                "Definire l’uso nel progetto",
            ),
        }
    }
    fn residential(self) -> bool {
        matches!(self, Self::Single | Self::Dwellings)
    }
    fn section(self) -> &'static str {
        if self.residential() { "7.1–2" } else { "7.3" }
    }
    pub fn limits(self, kind: Kind) -> Option<Limit> {
        use Kind::*;
        let (facade, sep, impact, cont, short) = match self {
            Self::Single | Self::Dwellings => (40., 50., Some(58.), 32., 35.),
            Self::Services => (42., 55., Some(55.), 32., 35.),
            Self::Hospitality => (40., 55., None, 28., 33.),
            Self::Care => (45., 55., None, 28., 34.),
            _ => return None,
        };
        Some(match kind {
            Facade => Limit::Min(facade),
            Vertical | Horizontal => Limit::Min(sep),
            Impact => impact.map(Limit::Max).unwrap_or(Limit::Unclear),
            Continuous => Limit::Max(cont),
            Periodic => Limit::Max(short),
        })
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Facade,
    Vertical,
    Horizontal,
    Impact,
    Continuous,
    Periodic,
}
pub const KINDS: [Kind; 6] = [
    Kind::Facade,
    Kind::Vertical,
    Kind::Horizontal,
    Kind::Impact,
    Kind::Continuous,
    Kind::Periodic,
];
impl Kind {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Facade => l.t("Fassade · D2m,nT,w", "Facciata · D2m,nT,w"),
            Self::Vertical => l.t("Trennwand · R’w", "Parete divisoria · R’w"),
            Self::Horizontal => l.t("Trenndecke · R’w", "Solaio divisorio · R’w"),
            Self::Impact => l.t("Trittschall · L’nw", "Calpestio · L’nw"),
            Self::Continuous => l.t("Anlage kontinuierlich · Lic", "Impianto continuo · Lic"),
            Self::Periodic => l.t(
                "Anlage diskontinuierlich · Lid",
                "Impianto discontinuo · Lid",
            ),
        }
    }
    pub fn unit(self) -> &'static str {
        if self.plant() { "dB(A)" } else { "dB" }
    }
    pub fn plant(self) -> bool {
        matches!(self, Self::Continuous | Self::Periodic)
    }
    fn legacy(self) -> &'static str {
        match self {
            Self::Facade => "facade_db",
            Self::Vertical | Self::Horizontal => "partition_db",
            Self::Impact => "impact_db",
            Self::Continuous => "noise_cont",
            Self::Periodic => "noise_periodic",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    Min(f64),
    Max(f64),
    Unclear,
}
impl Limit {
    pub fn text(self) -> String {
        match self {
            Self::Min(n) => format!("≥ {}", num(n)),
            Self::Max(n) => format!("≤ {}", num(n)),
            // Both the DE and IT editions print ≥ 53 dB. Do not silently
            // invert a possible misprint or certify a larger impact level.
            Self::Unclear => "≥ 53 (Tab. 12)".to_owned(),
        }
    }
    fn check(self, v: Option<f64>) -> Outcome {
        let Some(n) = v else { return Outcome::Missing };
        match self {
            Self::Min(min) => observed(Some(n >= min)),
            Self::Max(max) => observed(Some(n <= max)),
            Self::Unclear => Outcome::Review,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Source {
    pub name: String,
    pub kind: Kind,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Measurement {
    pub id: u32,
    pub kind: Kind,
    pub room: String,
    pub unit: String,
    pub source: String,
    pub common: bool,
    pub night: bool,
    pub open: bool,
    pub separate: bool,
    pub exposed: bool,
    pub db: Option<f64>,
}
impl Measurement {
    pub fn code(&self) -> String {
        format!("M{}", self.id)
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub detached: Option<bool>,
    pub facades: Vec<String>,
    pub sources: Vec<Source>,
    pub complete: bool,
    pub report: String,
    pub qualified: bool,
    pub signed: bool,
    pub samples: Vec<Measurement>,
}
impl Survey {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        let phrase = |s: &str| s.chars().count() <= 96 && !s.chars().any(char::is_control);
        ensure!(
            self.samples.len() <= 2000
                && self.facades.len() <= 300
                && self.sources.len() <= 300
                && phrase(&self.report),
            "Schallmessungen / Misure acustiche"
        );
        let mut names = BTreeSet::new();
        for f in &self.facades {
            ensure!(
                !f.trim().is_empty() && phrase(f) && names.insert(f.trim().to_lowercase()),
                "Fassadenaufbau / Tipo di facciata"
            );
        }
        let mut sources = BTreeSet::new();
        for s in &self.sources {
            ensure!(
                s.kind.plant()
                    && !s.name.trim().is_empty()
                    && phrase(&s.name)
                    && sources.insert((s.name.trim().to_lowercase(), s.kind)),
                "Anlagenquelle / Sorgente impiantistica"
            );
        }
        let mut ids = BTreeSet::new();
        for m in &self.samples {
            ensure!(
                m.id > 0
                    && ids.insert(m.id)
                    && m.room.len() <= 4096
                    && !m.room.chars().any(char::is_control)
                    && phrase(&m.source)
                    && phrase(&m.unit)
                    && m.db
                        .is_none_or(|n| n.is_finite() && (0. ..=160.).contains(&n))
                    && (!m.common || m.kind.plant()),
                "Messung / Misura · M{}",
                m.id
            );
        }
        Ok(())
    }
    pub fn detached_for(&self, cat: Category) -> bool {
        cat == Category::Single && self.detached == Some(true)
    }
}

fn basic(a: &mut Assess<'_>, cat: Category) {
    // Older projects store one comparison value per criterion without
    // locations. Such a value never counts towards the required sample.
    for kind in KINDS {
        let key = kind.legacy();
        if kind == Kind::Horizontal || (a.cfg.sound.detached_for(cat) && kind != Kind::Facade) {
            continue;
        }
        let Some(v) = a.cfg.value(key) else { continue };
        let Some(limit) = cat.limits(kind) else {
            continue;
        };
        let id = if kind == Kind::Impact { "impact" } else { key };
        let f = measures().iter().find(|f| f.id == key).unwrap();
        a.test(
            id,
            cat.section(),
            &format!("Einzelwert · {}", f.de),
            &format!("Valore singolo · {}", f.it),
            format!("{} / {} {}", num(v), limit.text(), kind.unit()),
            limit.check(Some(v)),
        );
    }
}

pub(super) fn audit(a: &mut Assess<'_>, c: &Case, usage: usize) {
    let cat = Category::from_usage(usage);
    let s = cat.section();
    let survey = &a.cfg.sound;
    if matches!(
        cat,
        Category::Unspecified | Category::Mixed | Category::Outside
    ) {
        let status = match cat {
            Category::Outside => Outcome::Exception,
            Category::Mixed => Outcome::Review,
            _ => Outcome::Missing,
        };
        a.test(
            "sound-category",
            "7",
            cat.label(Lang::De),
            cat.label(Lang::It),
            format!("I6 · {usage}"),
            status,
        );
        if cat == Category::Mixed {
            a.doc(
                "sound",
                "7",
                "Messbericht je Gebäudeteil",
                "Relazione per parte di edificio",
            );
        }
        // Keep entered readings available for review if building use changes.
        a.report.sound = survey
            .samples
            .iter()
            .map(|m| ResultRow::evaluate(c, a.cfg, cat, m))
            .collect();
        return;
    }
    if cat == Category::Single {
        a.test(
            "sound-detached",
            "7.2",
            "Freistehendes Einfamilienhaus · Reihenhäuser ausgenommen",
            "Casa indipendente · escluse le case a schiera",
            match survey.detached {
                Some(true) => "D2m,nT,w",
                Some(false) => "Tab. 11",
                None => "–",
            }
            .into(),
            if survey.detached.is_some() {
                Outcome::Review
            } else {
                Outcome::Missing
            },
        );
    }
    if cat.limits(Kind::Impact) == Some(Limit::Unclear) {
        a.test(
            "sound-sign",
            s,
            "Trittschall · Grenzwertzeichen mit der Agentur klären",
            "Calpestio · chiarire il segno con l’Agenzia",
            "Tab. 12 · L’nw ≥ 53 dB".into(),
            Outcome::Review,
        );
    }
    if survey.samples.is_empty() {
        basic(a, cat)
    }
    for m in &survey.samples {
        let q = ResultRow::evaluate(c, a.cfg, cat, m);
        let id = format!("sound-m{}", m.id);
        let label = |l: Lang| format!("{} · {}", m.code(), m.kind.label(l));
        let where_ = q
            .zone
            .map(|n| format!("{} · R{n}", q.unit))
            .unwrap_or_else(|| "–".into());
        a.test(
            &id,
            s,
            &label(Lang::De),
            &label(Lang::It),
            format!("{} / {} {}", val(q.db), q.limit, q.kind.unit()),
            q.result,
        );
        let loc = |l: Lang| {
            let note = q.notes(l);
            format!(
                "{} · {}",
                m.code(),
                if note.is_empty() {
                    l.t("Messort", "Punto di misura")
                } else {
                    &note
                }
            )
        };
        a.test(
            &format!("{id}-site"),
            s,
            &loc(Lang::De),
            &loc(Lang::It),
            where_,
            q.placement,
        );
        a.report.sound.push(q);
    }
    sampling::coverage(a, c, cat);
    a.test(
        "sound-survey",
        s,
        "Unterzeichneter Messbericht der Akustikfachkraft",
        "Relazione firmata da tecnico competente in acustica",
        survey.report.clone(),
        if survey.qualified && survey.signed && !survey.report.trim().is_empty() {
            Outcome::Review
        } else {
            Outcome::Missing
        },
    );
    a.doc(
        "sound",
        s,
        "Bauakustische Messungen vor Ort und Ergebnistabelle",
        "Misure acustiche in opera e tabella dei risultati",
    );
}
