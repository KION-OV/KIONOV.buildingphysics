//! Applicable legal checks for South Tyrol. The project date is a planning
//! date. The date of the building application and the national classification
//! are independent inputs. Previous results in 1.3.7 remain visible as such.
use super::*;
use Outcome::{Exception, Failed, Met, Missing, Review as Pending};
use chrono::NaiveDate;

pub fn source_url(id: &str) -> Option<&'static str> {
    static LINKS: std::sync::LazyLock<BTreeMap<String, String>> = std::sync::LazyLock::new(|| {
        let src: Vec<serde_json::Value> =
            serde_json::from_slice(include_bytes!("../../../../KlimaHaus-Quellen.json"))
                .expect("Source index");
        src.iter()
            .filter_map(|q| Some((q["id"].as_str()?.to_owned(), q["link"].as_str()?.to_owned())))
            .collect()
    });
    LINKS.get(id).map(|s| s.as_str())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intervention {
    #[default]
    Unspecified,
    New,
    First,
    Second,
    Plant,
    Other,
}
impl Intervention {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unspecified => l.t("Einstufung offen", "Da classificare"),
            Self::New => l.t("Neubau", "Nuova costruzione"),
            Self::First => l.t(
                "Größere Sanierung erster Stufe",
                "Ristrutturazione importante di primo livello",
            ),
            Self::Second => l.t(
                "Größere Sanierung zweiter Stufe",
                "Ristrutturazione importante di secondo livello",
            ),
            Self::Plant => l.t(
                "Umbau der thermischen Anlage",
                "Ristrutturazione impianto termico",
            ),
            Self::Other => l.t("Anderer Eingriff", "Altro intervento"),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bonus {
    #[default]
    None,
    Nature,
    Timber,
    Existing,
}
impl Bonus {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::None => l.t("Ohne Energiebonus", "Senza bonus energia"),
            Self::Nature => l.t("Neubau mit Nature", "Nuovo con Nature"),
            Self::Timber => l.t("Neubau in Holzbauweise", "Nuovo edificio in legno"),
            Self::Existing => l.t("Bestehendes Gebäude", "Edificio esistente"),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Existing {
    #[default]
    Unspecified,
    Before2005,
    C,
    B,
    A,
}
impl Existing {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unspecified => l.t("Zuordnung offen", "Da classificare"),
            Self::Before2005 => l.t("Stichtag 12.01.2005", "Data 12.01.2005"),
            Self::C => "04.09.2007 · C",
            Self::B => "04.09.2007 · B",
            Self::A => "04.09.2007 · A",
        }
    }
}
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Legal {
    pub application: String,
    pub intervention: Intervention,
    pub bonus: Bonus,
    pub existing: Existing,
}
impl Legal {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn date(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(&self.application, "%Y-%m-%d").ok()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.application.is_empty()
                || self.date().is_some_and(
                    |d| (1900..=2200).contains(&d.year()) && d.to_string() == self.application
                ),
            "Antrag · JJJJ-MM-TT / Domanda · AAAA-MM-GG"
        );
        Ok(())
    }
}
pub(super) fn national_limits(scope: Intervention, public: bool) -> Option<(Option<f64>, f64)> {
    let extra = if public { 5. } else { 0. };
    match scope {
        Intervention::New => Some((Some(60. + extra), 60. + extra)),
        Intervention::First => Some((Some(40. + extra), 40. + extra)),
        Intervention::Second | Intervention::Plant => Some((None, 15. + extra)),
        _ => None,
    }
}
fn bonus_volume(b: Bonus, base: f64, agriculture: bool) -> f64 {
    let vol = if b == Bonus::Existing {
        (0.20 * base).max(200.)
    } else {
        0.10 * base
    };
    if agriculture { vol.min(200.) } else { vol }
}
pub(super) fn bonus(
    a: &mut Assess<'_>,
    rating: &str,
    new: bool,
    kind: usize,
    pv: Option<f64>,
    footprint: Option<f64>,
    share: Option<f64>,
) {
    let m = a.cfg;
    let b = m.legal.bonus;
    if b == Bonus::None {
        return;
    }
    let previous = a.ref_id;
    a.ref_id = "32026";
    let applicable = m.legal.date().map(|d| {
        (20261120..=20291231)
            .contains(&(d.year() * 10000 + d.month() as i32 * 100 + d.day() as i32))
    });
    a.test(
        "bonus-time",
        "Art. 1, 4–5",
        "Fassung ab 20.11.2026 bis Ende 2029",
        "Versione dal 20.11.2026 a fine 2029",
        m.legal.application.clone(),
        match applicable {
            None => Missing,
            Some(false) => Pending,
            _ => Met,
        },
    );
    if applicable != Some(true) {
        a.doc(
            "bonus-law",
            "Art. 4",
            "Maßgebliches Verfahren und Übergangsrecht",
            "Procedimento e disciplina transitoria",
        );
        a.ref_id = previous;
        return;
    }
    let existing = b == Bonus::Existing;
    let farm = m.has("agricultural");
    a.ref_id = "62025";
    a.doc(
        "bonus-scope",
        "Art. 18",
        "Gebiet, Baukonzession und frühere Boni",
        "Zona, titolo edilizio e bonus precedenti",
    );
    a.limit(
        "bonus-home",
        "Art. 19–20",
        "Wohnanteil der oberirdischen Baumasse",
        "Quota residenziale della volumetria fuori terra",
        m.value("home_share"),
        ">",
        50.,
        "%",
    );
    if farm {
        a.limit(
            "bonus-farm",
            "Art. 21.1 b",
            "Wohnbaumasse nach allen Eingriffen",
            "Volume residenziale dopo gli interventi",
            m.value("home_volume_after"),
            "≤",
            1500.,
            "m³",
        );
    }
    a.ref_id = "32026";
    if farm && m.has("closed_farm") {
        a.test(
            "bonus-closed",
            "Art. 1.9",
            "Geschlossener Hof im Landwirtschaftsgebiet",
            "Maso chiuso in zona agricola",
            "–".into(),
            Failed,
        );
    }
    if existing == new || existing && kind == 8 {
        a.test(
            "bonus-route",
            "Art. 1",
            "Eingriffsart und Bonusverfahren abgleichen",
            "Verificare intervento e bonus",
            "–".into(),
            Pending,
        );
    }
    let base = if existing && !m.has("above_allowed") {
        m.value("eligible_volume")
    } else {
        m.value("permitted_volume")
    };
    let possible = base.map(|v| bonus_volume(b, v, farm));
    a.test(
        "bonus-max",
        "Art. 1.2–8",
        "Rechnerischer Bonus bei Erfüllung aller Vorgaben",
        "Bonus teorico subordinato a tutti i requisiti",
        format!("{} m³ → {} m³", val(base), val(possible)),
        if possible.is_none() { Missing } else { Pending },
    );
    if let Some(max) = possible {
        a.limit(
            "bonus-request",
            "Art. 1.2–8",
            "Beantragte Zusatzbaumasse",
            "Volume aggiuntivo richiesto",
            m.value("bonus_volume"),
            "≤",
            max,
            "m³",
        );
    }
    if existing {
        a.ref_id = "62025";
        a.limit(
            "bonus-existing",
            "Art. 20.2",
            "Bestand am 04.09.2007",
            "Volume esistente al 04.09.2007",
            m.value("original_volume"),
            "≥",
            300.,
            "m³",
        );
        a.limit(
            "bonus-demolition",
            "Art. 20.7",
            "Abbruchanteil für Bestandsbonus",
            "Quota demolita per bonus edifici esistenti",
            m.value("demolished"),
            "≤",
            50.,
            "%",
        );
        a.ref_id = "32026";
        a.doc(
            "bonus-improvement",
            "Art. 1.7",
            "Rechtmäßiger Bestand und energetische Verbesserung",
            "Legittimità e miglioramento energetico",
        );
        match m.legal.existing {
            Existing::Before2005 if m.target == Target::Renovation => a.doc(
                "bonus-r",
                "Art. 1.7 a.1",
                "Zertifizierung Klasse B oder KlimaHaus R",
                "Certificato classe B o CasaClima R",
            ),
            Existing::Before2005 | Existing::C => {
                a.check_rating("bonus-class", "Art. 1.7 a", rating, "B")
            }
            Existing::B => a.check_rating("bonus-class", "Art. 1.7 a", rating, "A"),
            Existing::A => a.check_rating("bonus-class", "Art. 1.7 a", rating, "A0"),
            Existing::Unspecified => a.test(
                "bonus-history",
                "Art. 1.7 a",
                "Stichtag und ursprüngliche Wärmeschutzklasse",
                "Data e classe termica originaria",
                "–".into(),
                Missing,
            ),
        }
    } else {
        a.check_rating("bonus-class", "Art. 1.2", rating, "A0");
        a.doc(
            "bonus-zero",
            "Art. 1.2",
            "Nachweis Nullemissionsgebäude",
            "Verifica edificio a emissioni zero",
        );
    }
    if b == Bonus::Nature {
        a.doc(
            "bonus-nature",
            "Art. 1.2 a",
            "Nature für das gesamte Gebäude",
            "Nature per l’intero edificio",
        );
    } else {
        let section = if existing {
            "Art. 1.7 b–d"
        } else {
            "Anl. 11 §1"
        };
        if pv.is_some_and(|p| p > 19.) {
            a.limit(
                "bonus-pv",
                section,
                "Leistung über 19 kWp",
                "Potenza superiore a 19 kWp",
                pv,
                ">",
                19.,
                "kWp",
            );
        } else if m.has("pvgis") && a.specific_yield().is_some_and(|v| v >= 0. && v < 900.) {
            a.limit(
                "bonus-yield",
                section,
                "Spezifischer Solarertrag",
                "Resa solare specifica",
                a.specific_yield(),
                "<",
                900.,
                "kWh/kWp",
            );
            a.doc("bonus-pvgis", section, "Ertragsnachweis", "Verifica resa");
        } else {
            let required = footprint
                .filter(|v| *v > 0.)
                .map(|v| v * if existing { 0.030 } else { 0.060 });
            let threshold = if m.has("solar_technical") {
                a.doc(
                    "bonus-tech",
                    section,
                    "Technischer Bericht zu PV",
                    "Relazione tecnica FV",
                );
                if !existing {
                    a.limit(
                        "bonus-ren",
                        section,
                        "Primärenergie aus erneuerbaren Quellen",
                        "Energia primaria da fonti rinnovabili",
                        share,
                        "≥",
                        65.,
                        "%",
                    );
                }
                required
                    .zip(m.value("feasible_kw"))
                    .map(|(r, f)| if existing && f < 1. { 0. } else { r.min(f) })
            } else {
                required
            };
            a.test(
                "bonus-pv",
                section,
                "PV-Leistung für Energiebonus",
                "Potenza FV per bonus energia",
                format!("{} ≥ {} kWp", val(pv), val(threshold)),
                observed(pv.zip(threshold).map(|(x, t)| x >= t)),
            );
        }
        if b == Bonus::Timber {
            let wood = m
                .value("wood_kg")
                .zip(m.value("wood_area"))
                .map(|(kg, area)| kg / area);
            let section = "Anl. 11 §2";
            if m.has("wood_exception") && wood.is_some_and(|v| (90.0..100.0).contains(&v)) {
                a.test(
                    "bonus-wood",
                    section,
                    "Abweichung während der Ausführung",
                    "Scostamento in corso d’opera",
                    format!("{} kg/m²", val(wood)),
                    Exception,
                );
                a.doc(
                    "bonus-wood-ex",
                    section,
                    "Technischer Bericht und Ausgleich",
                    "Relazione tecnica e compensazione",
                );
            } else {
                a.limit(
                    "bonus-wood",
                    section,
                    "Holzmasse je oberirdischer Geschossfläche",
                    "Massa di legno per superficie fuori terra",
                    wood,
                    "≥",
                    100.,
                    "kg/m²",
                );
            }
            a.limit(
                "bonus-region",
                section,
                "Vollholz aus bis zu 500 km Entfernung",
                "Legno massiccio entro 500 km",
                m.value("wood_region"),
                "≥",
                80.,
                "%",
            );
            for (id, de, it) in [
                (
                    "wood-plan",
                    "Pläne 1:100 und Schichtaufbauten",
                    "Tavole 1:100 e stratigrafie",
                ),
                (
                    "wood-tool",
                    "CO₂-Tool Wood mit Soll- und Ist-Mengen",
                    "CO₂-Tool Wood preventivo e consuntivo",
                ),
                (
                    "wood-site",
                    "Fotodokumentation der Bauteile",
                    "Fotodocumentazione in cantiere",
                ),
                (
                    "wood-chain",
                    "Produktkette und regionale Herkunft",
                    "Catena di custodia e provenienza",
                ),
                (
                    "wood-invoices",
                    "Rechnungen, Zahlungen und Lieferscheine",
                    "Fatture, pagamenti e documenti di trasporto",
                ),
                (
                    "wood-certified",
                    "Digital unterzeichnete Eigenerklärung",
                    "Autodichiarazione firmata digitalmente",
                ),
            ] {
                a.doc(id, "Anl. 11 §3", de, it);
            }
        }
    }
    a.ref_id = previous;
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn national_scopes_have_distinct_denominators() {
        assert_eq!(
            national_limits(Intervention::New, true),
            Some((Some(65.), 65.))
        );
        assert_eq!(
            national_limits(Intervention::First, false),
            Some((Some(40.), 40.))
        );
        assert_eq!(
            national_limits(Intervention::Second, true),
            Some((None, 20.))
        );
        assert_eq!(
            national_limits(Intervention::Plant, false),
            Some((None, 15.))
        );
        assert_eq!(national_limits(Intervention::Unspecified, true), None);
    }
    #[test]
    fn bonus_volume_is_separate_from_approval() {
        assert_eq!(bonus_volume(Bonus::Existing, 700., false), 200.);
        assert_eq!(bonus_volume(Bonus::Existing, 1800., false), 360.);
        assert_eq!(bonus_volume(Bonus::Nature, 3000., true), 200.);
        assert_eq!(bonus_volume(Bonus::Timber, 1400., false), 140.);
    }
}
