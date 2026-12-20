//! Reconciliation with the two optional Nature-Radon sheets (DE 1223,
//! IT 1225). The provincial district, not D4, determines the audit.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ventilation {
    pub all_dwellings: Option<bool>,
    pub balance: Option<bool>,
    pub intake: Option<bool>,
    pub year_round: Option<bool>,
}
impl Ventilation {
    pub(super) fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn fields(&self) -> [Option<bool>; 4] {
        [
            self.all_dwellings,
            self.balance,
            self.intake,
            self.year_round,
        ]
    }
}

impl District {
    pub fn conflict(self) -> bool {
        matches!(self.0, 20 | 76 | 80)
    }
    pub fn duplicate(self) -> bool {
        matches!(self.0, 88 | 89)
    }

    /// The two 2026 lists contain 200 or 500. No measurement is inferred.
    pub fn indicator(self, l: Lang) -> u16 {
        if self.3 == Zone::Priority && !(l == Lang::De && self.conflict()) {
            500
        } else {
            200
        }
    }

    /// Only spelling differences to the canonical municipal register.
    /// The exact spelling (including spaces) is a VLOOKUP key.
    pub fn key(self, l: Lang) -> String {
        match (l, self.0) {
            (Lang::De, 4) => "Eppan".into(),
            (Lang::De, 15) => "Kaltern".into(),
            (Lang::De, 24) => "Kurtatsch".into(),
            (Lang::De, 25) => "Kurtinig".into(),
            (Lang::De, 27) => "Graun".into(),
            (Lang::De, 33) => "Villnöss".into(),
            (Lang::De, 45) => "Margreid".into(),
            (Lang::De, 52) => "Welsberg".into(),
            (Lang::De, 53) => "Montan".into(),
            (Lang::De, 54) => "Moos i.P.".into(),
            (Lang::De, 57) => "Natz Schabs".into(),
            (Lang::De, 67) => "Prad am Stilfser Joch".into(),
            (Lang::De, 71) => "Rasen Antholz".into(),
            (Lang::De, 76) => "Salurn".into(),
            (Lang::De, 80) => "St. Leonhard".into(),
            (Lang::De, 82) => "St. M. i.Thurn".into(),
            (Lang::De, 83) => "St. Martin i.P.".into(),
            (Lang::De, 85) => "St. Christina".into(),
            (Lang::De, 89) => "Wolkenstein".into(),
            (Lang::De, 98) => "Tramin".into(),
            (Lang::De, 102) => "Truden".into(),
            (Lang::De, 103) => "Taufers i. MT".into(),
            (Lang::De, 118) => "U.l.F. im Walde".into(),
            (Lang::It, 4) => "APPIANO".into(),
            (Lang::It, 15) => "CALDARO".into(),
            (Lang::It, 16) => "CAMPO TRENS".into(),
            (Lang::It, 23) => "CORNEDO".into(),
            (Lang::It, 24) => "CORTACCIA".into(),
            (Lang::It, 25) => "CORTINA".into(),
            (Lang::It, 27) => "CURON VENOSTA ".into(),
            (Lang::It, 31) => "FIE' ALLO SCILIAR ".into(),
            (Lang::It, 35) => "GARGAZONE".into(),
            (Lang::It, 45) => "MAGRE'".into(),
            (Lang::It, 46) => "MALLES".into(),
            (Lang::It, 52) => "MONGUELFO".into(),
            (Lang::It, 53) => "MONTAGNA".into(),
            (Lang::It, 54) => "MOSO I. P. ".into(),
            (Lang::It, 58) => "NUOVA LEVANTE ".into(),
            (Lang::It, 59) => "NUOVA PONENTE".into(),
            (Lang::It, 65) => "PONTE GARDENA ".into(),
            (Lang::It, 67) => "PRATO STELVIO".into(),
            (Lang::It, 71) => "RASUN ANTERSELVA".into(),
            (Lang::It, 74) => "RIO DI PUSTERIA ".into(),
            (Lang::It, 76) => "SALORNO".into(),
            (Lang::It, 79) => "SAN GENESIO".into(),
            (Lang::It, 80) => "S.LEONARDO".into(),
            (Lang::It, 81) => "S. LORENZO".into(),
            (Lang::It, 84) => "S. PANCRAZIO".into(),
            (Lang::It, 85) => "S. CRISTINA".into(),
            (Lang::It, 88 | 89) => "SELVA".into(),
            (Lang::It, 98) => "TERMENO".into(),
            (Lang::It, 102) => "TRODENA".into(),
            (Lang::It, 107) => "VAL DI VIZZE ".into(),
            (Lang::It, 118) => "SENALE - SAN FELICE".into(),
            (Lang::De, _) => self.1.into(),
            (Lang::It, _) => self.2.to_uppercase(),
        }
    }

    pub fn caution(self, l: Lang) -> Option<&'static str> {
        if self.conflict() {
            Some(l.t("Die deutsche Zeichenhilfe führt einen niedrigeren Tabellenwert. Die Landesliste weist die Gemeinde als Risikogebiet aus. Radonwerte zum Einfügen gibt es hier nur auf Italienisch.","La guida tedesca riporta un valore inferiore. Vale la classificazione provinciale come area prioritaria. I dati da incollare sono disponibili soltanto in italiano."))
        } else if self.duplicate() {
            Some(l.t("Die italienische Liste führt SELVA zweimal. Mühlwald und Wolkenstein lassen sich dort nicht eindeutig wählen. Der Gemeindecode bleibt maßgebend.","L’elenco italiano riporta SELVA due volte. Non distingue Selva dei Molini da Selva di Val Gardena. Verificare il codice del comune."))
        } else {
            None
        }
    }

    fn reason(self, l: Lang) -> Option<&'static str> {
        match l {
            Lang::De if self.conflict() => {
                Some("Landesliste und deutsche Tabelle weichen voneinander ab.")
            }
            Lang::It if self.duplicate() => {
                Some("SELVA non identifica un solo comune nel foglio italiano.")
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Measures {
    Basic,
    Basement,
    Slab,
    Extraction,
}
impl Measures {
    fn for_case(priority: bool, contact: bool) -> Self {
        let q = required(priority, contact);
        if q.extraction {
            Self::Extraction
        } else if q.slab {
            Self::Slab
        } else if q.basement {
            Self::Basement
        } else {
            Self::Basic
        }
    }
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Basic => l.t("Basis", "Base"),
            Self::Basement => l.t("Basis + Typ 1", "Base + tipo 1"),
            Self::Slab => l.t("Basis + Typ 2", "Base + tipo 2"),
            Self::Extraction => l.t(
                "Basis + Typ 2 + bedeutende Maßnahmen",
                "Base + tipo 2 + misure significative",
            ),
        }
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct Sheet {
    pub code: String,
    pub district: String,
    pub zone: &'static str,
    pub key: String,
    pub de: u16,
    pub it: u16,
    pub choice: Option<u8>,
    pub contact: Option<bool>,
    pub inferred: bool,
    pub ventilation: [Option<bool>; 4],
    pub official_row: u8,
    pub worksheet: Option<Measures>,
    pub provincial: Option<Measures>,
    pub notice: Option<&'static str>,
    pub blocked: Option<&'static str>,
}
impl Sheet {
    pub(crate) fn new(city: &str, inferred: bool, survey: &Protection, l: Lang) -> Option<Self> {
        let site = find(city);
        let d = survey.municipality.and_then(district).or(site)?;
        let mismatch = site.is_some_and(|s| s.0 != d.0);
        let blocked = d.reason(l).or_else(|| {
            if survey.municipality.is_none() {
                Some(l.t("Gemeinde bestätigen.", "Confermare il comune."))
            } else if mismatch {
                Some(l.t(
                    "Die gewählte Gemeinde weicht vom Projektort ab.",
                    "Il comune scelto non corrisponde al comune del progetto.",
                ))
            } else if survey.contact.is_none() {
                Some(l.t(
                    "Erdkontakt der Wohn- oder beheizten Räume bestätigen.",
                    "Confermare il contatto col terreno dei locali abitati o riscaldati.",
                ))
            } else {
                None
            }
        });
        let contact = survey.contact;
        let ventilation = if d.indicator(l) < 300 {
            survey.ventilation.fields()
        } else {
            [None; 4]
        };
        Some(Self {
            code: format!("021{:03}", d.0),
            district: l.t(d.1, d.2).into(),
            zone: d.3.label(l),
            key: d.key(l),
            de: d.indicator(Lang::De),
            it: d.indicator(Lang::It),
            choice: survey.municipality,
            contact,
            inferred,
            ventilation,
            official_row: if l == Lang::De { 13 } else { 12 },
            worksheet: contact.map(|c| Measures::for_case(d.indicator(l) > 200, c)),
            provincial: contact.map(|c| Measures::for_case(d.3 == Zone::Priority, c)),
            notice: d.caution(l),
            blocked,
        })
    }

    pub fn inputs(&self, l: Lang) -> [String; 5] {
        let answer = |v: Option<bool>| match v {
            None => String::new(),
            Some(true) => l.t("Ja", "Si").into(),
            Some(false) => l.t("Nein", "No").into(),
        };
        let mut a = [self.contact; 5];
        a[1..].copy_from_slice(&self.ventilation);
        a.map(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn radon_guide_requires_a_single_confirmed_key() {
        let p = Protection::default();
        for l in [Lang::De, Lang::It] {
            assert!(Sheet::new("SELVA", true, &p, l).is_none());
            assert!(Sheet::new("Bozen", true, &p, l).unwrap().blocked.is_some());
            let mut q = Protection {
                municipality: Some(8),
                ..Default::default()
            };
            assert!(Sheet::new("Bozen", true, &q, l).unwrap().blocked.is_some());
            q.contact = Some(false);
            assert!(
                Sheet::new("Brixen", false, &q, l)
                    .unwrap()
                    .blocked
                    .is_some()
            );
            let sheet = Sheet::new("Bozen", true, &q, l).unwrap();
            assert!(sheet.blocked.is_none());
            assert_eq!(sheet.inputs(l), [l.t("Nein", "No"), "", "", "", ""]);
            assert_eq!(sheet.provincial, Some(Measures::Basic));
            q.ventilation = Ventilation {
                all_dwellings: Some(true),
                balance: None,
                intake: Some(false),
                year_round: Some(true),
            };
            let sheet = Sheet::new("Bozen", true, &q, l).unwrap();
            assert_eq!(
                sheet.inputs(l),
                [
                    l.t("Nein", "No"),
                    l.t("Ja", "Si"),
                    "",
                    l.t("Nein", "No"),
                    l.t("Ja", "Si")
                ]
            );
            q.municipality = Some(11);
            let sheet = Sheet::new("Brixen", false, &q, l).unwrap();
            assert_eq!(sheet.inputs(l), [l.t("Nein", "No"), "", "", "", ""]);
            assert_eq!(sheet.provincial, Some(Measures::Basement));
        }
    }

    #[test]
    fn radon_guide_preserves_provincial_risk_in_both_languages() {
        for l in [Lang::De, Lang::It] {
            let mut blocked = Vec::new();
            for &d in TOWNS {
                for contact in [true, false] {
                    let q = Protection {
                        municipality: Some(d.0),
                        contact: Some(contact),
                        ..Default::default()
                    };
                    let sheet = Sheet::new(d.1, contact, &q, l).unwrap();
                    assert_eq!(sheet.key, d.key(l));
                    assert_eq!(
                        sheet.provincial,
                        Some(Measures::for_case(d.3 == Zone::Priority, contact))
                    );
                    if sheet.blocked.is_some() {
                        if contact {
                            blocked.push(d.0);
                        }
                        assert!(sheet.notice.is_some());
                    } else {
                        assert_eq!(sheet.provincial, sheet.worksheet);
                    }
                    if d.conflict() {
                        assert_eq!((sheet.de, sheet.it), (200, 500));
                        assert_eq!(
                            sheet.provincial,
                            Some(if contact {
                                Measures::Extraction
                            } else {
                                Measures::Basement
                            })
                        );
                        if l == Lang::De {
                            assert_ne!(sheet.provincial, sheet.worksheet);
                        }
                    }
                    if d.duplicate() {
                        assert_eq!(sheet.code, format!("021{:03}", d.0));
                        assert_eq!(sheet.key == "SELVA", l == Lang::It);
                    }
                }
            }
            assert_eq!(
                blocked,
                if l == Lang::De {
                    vec![20, 76, 80]
                } else {
                    vec![88, 89]
                }
            );
        }
    }
}
