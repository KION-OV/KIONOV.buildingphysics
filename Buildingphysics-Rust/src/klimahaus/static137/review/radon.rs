//! Nature 2026 §5.1–5.2, tables 8–9. The 2026 provincial map is a
//! classification of municipalities, never a site measurement.
use super::*;
use crate::model::Model;
use Outcome::{Exception, Failed, Missing, Review as Pending};
pub(crate) mod kit;
mod towns;
pub use towns::TOWNS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Priority,
    Precaution,
    Research,
    Other,
}
impl Zone {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Priority => l.t("Radonrisikogebiet", "Area prioritaria"),
            Self::Precaution => l.t("Radonvorsorgegebiet", "Area di attenzione"),
            Self::Research => l.t("Zu vertiefende Gemeinde", "Area da approfondire"),
            Self::Other => l.t("Anderes Gebiet", "Altra area"),
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct District(pub u8, pub &'static str, pub &'static str, pub Zone);
impl District {
    pub fn label(self, l: Lang) -> String {
        format!("{} · 021{:03}", l.t(self.1, self.2), self.0)
    }
}
fn norm(s: &str) -> String {
    s.to_lowercase()
        .replace('ß', "ss")
        .chars()
        .filter(|x| x.is_alphanumeric())
        .collect()
}
pub fn find(city: &str) -> Option<District> {
    let s = norm(city);
    if s.is_empty() {
        return None;
    }
    let mut list = TOWNS.iter().filter(|d| {
        let (de, it) = (norm(d.1), norm(d.2));
        s == de
            || s == it
            || s == format!("{de}{it}")
            || s == format!("{it}{de}")
            || s == format!("021{:03}", d.0)
    });
    let first = list.next()?;
    list.next().is_none().then_some(*first)
}
/// Resolve a climate station in the South Tyrol group only. Keep the
/// general lookup strict so that abbreviated labels outside this group
/// cannot assign an unrelated municipality to a site or a radon survey.
pub fn climate_station(s: &str) -> Option<District> {
    if let Some(t) = find(s) {
        return Some(t);
    }
    let suffix = norm(s);
    if suffix.len() < 4 {
        return None;
    }
    if s.trim().ends_with(" i.P.") {
        return find(&s.trim().replace(" i.P.", " in Passiria"));
    }
    let folded = s
        .trim()
        .replace(" a Stelvio", " allo Stelvio")
        .replace("S.Felice", "San Felice");
    if let Some(t) = find(&folded) {
        return Some(t);
    }
    let mut list = TOWNS.iter().filter(|d| {
        let (head, rest) = d.2.split_once([' ', '-']).unwrap_or((d.2, ""));
        (norm(head) == suffix && !rest.is_empty() && !matches!(head, "Santa" | "San" | "Santo"))
            || d.2
                .strip_suffix(" Valgardena")
                .is_some_and(|x| norm(x) == suffix)
            || d.2
                .strip_suffix(" Atesino")
                .is_some_and(|x| norm(x) == suffix)
    });
    let first = list.next()?;
    list.next().is_none().then_some(*first)
}
pub fn district(code: u8) -> Option<District> {
    TOWNS.iter().find(|q| q.0 == code).copied()
}
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Protection {
    /// Last three digits of the ISTAT code in province 021.
    pub municipality: Option<u8>,
    pub contact: Option<bool>,
    #[serde(skip_serializing_if = "kit::Ventilation::empty")]
    pub ventilation: kit::Ventilation,
    pub basic: Option<bool>,
    pub basement: Option<bool>,
    pub slab: Option<bool>,
    pub extraction: Option<bool>,
    pub qualified: bool,
}
impl Protection {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.municipality.is_none_or(|i| district(i).is_some()),
            "Gemeinde 021 / Comune 021"
        );
        Ok(())
    }
}
pub fn at_ground(m: &Model) -> bool {
    let heated = |z: &crate::model::Zone| z.inside && !m.shell.boundary.unheated.contains(&z.id);
    m.deck_rows().into_iter().any(|d| {
        !d.top
            && d.to.is_none()
            && heated(&m.zones[d.from])
            && m.zones[d.from].floor <= m.shell.ground
    }) || m
        .faces
        .iter()
        .any(|f| m.shell.boundary.buried.contains(&f.wall) && heated(&m.zones[f.from]))
}
fn declared(v: Option<bool>) -> Outcome {
    // An assertion of planned work still needs a technical check.
    match v {
        Some(true) => Pending,
        Some(false) => Failed,
        None => Missing,
    }
}
#[derive(PartialEq, Debug)]
struct Required {
    basement: bool,
    slab: bool,
    extraction: bool,
}
fn required(priority: bool, contact: bool) -> Required {
    Required {
        basement: priority && !contact,
        slab: contact,
        extraction: priority && contact,
    }
}
fn waiver(v: Option<f64>, qualified: bool, current: bool) -> bool {
    v.is_some_and(|x| x >= 0. && x < 200.) && qualified && current
}
pub(super) fn audit(a: &mut Assess<'_>, p: &Project, c: &Case) {
    let m = a.cfg;
    let proof = &m.radon;
    let guessed = find(&p.site.city);
    let place = proof.municipality.and_then(district).or(guessed);
    let old = a.ref_id;
    a.ref_id = "620261";
    let level = place.map(|q| q.3);
    let name = place
        .map(|q| format!("021{:03} · {} / {}", q.0, q.1, q.2))
        .unwrap_or_else(|| "–".into());
    let mismatch = place.zip(guessed).is_some_and(|(x, y)| x.0 != y.0);
    let state = if place.is_none() {
        Missing
    } else if proof.municipality.is_none()
        || mismatch
        || matches!(level, Some(Zone::Research | Zone::Precaution))
    {
        Pending
    } else {
        Outcome::Met
    };
    a.test(
        "nature-radon-zone",
        "2026",
        level
            .map(|q| q.label(Lang::De))
            .unwrap_or("Gemeinde zuordnen"),
        level
            .map(|q| q.label(Lang::It))
            .unwrap_or("Assegnare comune"),
        name,
        state,
    );
    if let Some(d) = place {
        if d.conflict() {
            a.ref_id = "1223";
            a.test(
                "nature-radon-kit-de",
                "5.2 · 8",
                "Die DE-Zeichenhilfe weicht vom Risikogebiet der Landesliste ab",
                "La guida DE diverge dall’area prioritaria della Provincia",
                format!("021{:03} · D4 · DE 200 / IT 500 Bq/m³", d.0),
                Pending,
            );
        }
        if d.duplicate() {
            a.ref_id = "1225";
            a.test(
                "nature-radon-kit-it",
                "5.1",
                "SELVA in der IT-Zeichenhilfe mehrdeutig. Gemeindecode prüfen",
                "SELVA è duplicato nella guida IT. Verificare il codice del comune",
                format!("021{:03} · {} / {}", d.0, d.1, d.2),
                Pending,
            );
        }
    }
    a.ref_id = old;
    if mismatch {
        a.test(
            "radon-place",
            "5.1",
            "Abweichung zum Projektort klären",
            "Controllare la differenza dal comune di progetto",
            p.site.city.clone(),
            Pending,
        );
    }
    a.doc(
        "radon",
        "5.1",
        "Risikokarte und Bewertung am Standort",
        "Mappa e valutazione del sito",
    );
    match level {
        Some(Zone::Research) => a.doc(
            "radon-local",
            "5.1",
            "Erdgeschossmessung und örtliche Einstufung",
            "Misura al piano terra e classificazione locale",
        ),
        Some(Zone::Precaution) => a.test(
            "radon-local",
            "5.1",
            "Örtliches Risiko und zusätzliche Vorsorge prüfen",
            "Valutare il rischio locale e misure aggiuntive",
            "–".into(),
            Pending,
        ),
        _ => {}
    }
    let from_model = at_ground(&c.model);
    let active = proof.contact.unwrap_or(from_model);
    let mode = if proof.contact.is_none() {
        "CAD"
    } else {
        "✓"
    };
    a.test(
        "radon-contact",
        "5.2",
        if active {
            "Wohn- oder beheizte Räume am Erdreich"
        } else {
            "Keine Wohn- oder beheizten Räume am Erdreich"
        },
        if active {
            "Locali abitati o riscaldati a contatto col terreno"
        } else {
            "Nessun locale abitato o riscaldato a contatto col terreno"
        },
        mode.into(),
        if proof.contact == Some(from_model) {
            Outcome::Met
        } else {
            Pending
        },
    );
    let priority = level == Some(Zone::Priority);
    a.test(
        "radon-base",
        "5.2 · 8",
        if priority && !active {
            "Basismaßnahmen an erdberührten Teilen der beheizten Hülle"
        } else {
            "Basismaßnahmen an erdberührten Bauteilen"
        },
        if priority && !active {
            "Misure di base per involucro riscaldato controterra"
        } else {
            "Misure di base per elementi controterra"
        },
        "A".into(),
        declared(proof.basic),
    );
    // With unresolved local risk, only evaluate known minima. Never issue
    // a waiver or clear the outstanding map/measurement review.
    let req = required(priority, active);
    if req.basement {
        a.test(
            "radon-basement",
            "5.2 · 8",
            "Typ 1 · Kellertrennung und Durchdringungen",
            "Tipo 1 · Separazione della cantina e passaggi",
            "1".into(),
            declared(proof.basement),
        );
    }
    if req.slab {
        a.test(
            "radon-slab",
            "5.2 · 8",
            "Typ 2 · Bodenplatte und erdberührte Wände oder Absaugung",
            "Tipo 2 · Platea e pareti controterra o aspirazione",
            "2".into(),
            declared(proof.slab),
        );
    }
    let v = m.value("radon_bq");
    if req.extraction {
        let cert = m
            .evidence
            .get("nature-radon-expert")
            .into_iter()
            .flatten()
            .any(|record| record.scope == a.report.scope && record.file().is_ok());
        let examine = v.is_some() || proof.qualified || cert;
        if examine {
            a.doc(
                "radon-expert",
                "5.2 · 8 (2)",
                "Standortgutachten einer qualifizierten Fachkraft",
                "Perizia per il sito di tecnico qualificato",
            );
            a.test(
                "radon-threshold",
                "5.2 · 8 (2)",
                "Ausnahme nur bei belegter Unterschreitung",
                "Deroga solo con valore inferiore documentato",
                format!("{} Bq/m³   /   < 200 Bq/m³", val(v)),
                if waiver(v, proof.qualified, cert) {
                    Exception
                } else {
                    Pending
                },
            );
        }
        let state = if proof.extraction != Some(true) && waiver(v, proof.qualified, cert) {
            Exception
        } else {
            declared(proof.extraction)
        };
        a.test(
            "radon-extraction",
            "5.2 · 8",
            "Bedeutende Maßnahmen · Radonableitung",
            "Misure rilevanti · Allontanamento del radon",
            "D".into(),
            state,
        );
    }
    for (id, de, it) in [
        (
            "radon-project",
            "Projekt der Radonvorsorge",
            "Progetto di prevenzione radon",
        ),
        (
            "radon-photos",
            "Ausführungsfotos der Radonvorsorge",
            "Foto di cantiere delle misure radon",
        ),
        (
            "radon-products",
            "Produkt- und Ausführungsunterlagen Radon",
            "Schede tecniche e documenti delle misure radon",
        ),
    ] {
        a.doc(id, "5.2 · 9", de, it)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provincial_codes_are_unambiguous() {
        assert_eq!(TOWNS.len(), 116);
        let mut totals = [0; 4];
        for &d in TOWNS {
            assert_eq!(district(d.0).unwrap().0, d.0);
            assert_eq!(find(d.1).unwrap().0, d.0, "{}", d.1);
            assert_eq!(find(d.2).unwrap().0, d.0, "{}", d.2);
            totals[d.3 as usize] += 1;
        }
        assert_eq!(totals, [58, 8, 40, 10]);
        assert_eq!(find("Bolzano / Bozen").unwrap().3, Zone::Other);
        assert_eq!(find("021011").unwrap().3, Zone::Priority);
        assert_eq!(find("Brennero").unwrap().3, Zone::Priority);
        assert!(find("San").is_none());
        assert!(
            Protection {
                municipality: Some(90),
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
    #[test]
    fn table_eight_and_expert_derogation() {
        for (risk, ground, settings) in [
            (false, false, (false, false, false)),
            (true, false, (true, false, false)),
            (false, true, (false, true, false)),
            (true, true, (false, true, true)),
        ] {
            let r = required(risk, ground);
            assert_eq!((r.basement, r.slab, r.extraction), settings);
        }
        assert!(!waiver(Some(200.), true, true));
        assert!(!waiver(Some(150.), false, true));
        assert!(!waiver(Some(150.), true, false));
        assert!(waiver(Some(199.99), true, true));
        assert_eq!(declared(Some(true)), Pending);
        assert_eq!(declared(Some(false)), Failed);
    }
}
