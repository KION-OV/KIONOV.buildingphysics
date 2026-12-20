use super::*;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Proof {
    Epd,
    Certificate,
    Delivery,
    Photo,
}
impl Proof {
    pub fn name(self, l: Lang) -> &'static str {
        match self {
            Self::Epd => l.t("Vollständige EPD", "EPD completa"),
            Self::Certificate => l.t(
                "Produkt- oder Werkszertifikat",
                "Certificato del prodotto o stabilimento",
            ),
            Self::Delivery => l.t(
                "Herkunft und Lieferscheine",
                "Provenienza e bolle di consegna",
            ),
            Self::Photo => l.t(
                "Foto des eingebauten Produkts",
                "Foto del prodotto in opera",
            ),
        }
    }
    pub fn id(self, key: &str) -> String {
        let tag = match self {
            Self::Epd => "epd",
            Self::Certificate => "cert",
            Self::Delivery => "region",
            Self::Photo => "photo",
        };
        format!("nat-{tag}-{}", store::fingerprint(&key))
    }
    fn accepts(self, name: &str) -> bool {
        let ext = Path::new(name)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        match self {
            Self::Epd => matches!(ext.as_str(), "pdf" | "p7m"),
            Self::Photo => matches!(
                ext.as_str(),
                "jpg" | "jpeg" | "png" | "tif" | "tiff" | "pdf"
            ),
            _ => matches!(
                ext.as_str(),
                "jpg" | "jpeg" | "png" | "tif" | "tiff" | "pdf" | "p7m" | "docx" | "odt"
            ),
        }
    }
}
pub fn accepts(id: &str, path: &str) -> bool {
    for (tag, kind) in [
        ("epd", Proof::Epd),
        ("cert", Proof::Certificate),
        ("region", Proof::Delivery),
        ("photo", Proof::Photo),
    ] {
        if id.starts_with(&format!("nat-{tag}-")) {
            return kind.accepts(path);
        }
    }
    true
}
impl Product {
    pub fn proofs(&self) -> Vec<Proof> {
        let mut list = Vec::new();
        if self.origin.epd() {
            list.push(Proof::Epd);
        }
        if self.certificate != Certificate::None {
            list.push(Proof::Certificate);
        }
        if self.regional {
            list.push(Proof::Delivery);
        }
        if self.regional || self.certificate != Certificate::None {
            list.push(Proof::Photo);
        }
        list
    }
    fn validity(&self, application: Option<NaiveDate>) -> Outcome {
        let Some((start, end)) = date(&self.issued).zip(date(&self.expires)) else {
            return Outcome::Missing;
        };
        if end < start {
            return Outcome::Failed;
        }
        match application {
            Some(d) => passed((start..=end).contains(&d)),
            None => Outcome::Review,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub kind: Proof,
    pub id: String,
    pub current: usize,
    pub previous: usize,
    #[serde(default)]
    pub unavailable: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Position {
    pub key: String,
    pub product: String,
    pub name: String,
    pub part: Part,
    pub certificate: Vec<String>,
    pub regional: Vec<String>,
    pub documents: Vec<Document>,
    pub issues: BTreeMap<String, Outcome>,
}
impl Position {
    pub fn title(&self, l: Lang) -> String {
        format!(
            "{} · {}",
            self.product,
            if self.name.is_empty() {
                self.part.title(l)
            } else {
                &self.name
            }
        )
    }
    pub fn outcome(&self) -> Outcome {
        for state in [
            Outcome::Failed,
            Outcome::Missing,
            Outcome::Document,
            Outcome::Review,
        ] {
            if self.issues.values().any(|q| *q == state) {
                return state;
            }
        }
        Outcome::Met
    }
    pub fn marked(&self) -> bool {
        !self.certificate.is_empty() || !self.regional.is_empty()
    }
    pub fn has_bonus(&self) -> bool {
        self.marked() || self.documents.iter().any(|q| q.kind != Proof::Epd)
    }
    fn test(&mut self, code: &str, state: Outcome) {
        if state != Outcome::Met {
            self.issues.insert(code.into(), state);
        }
    }
    pub(super) fn evaluate(&mut self, plan: &Plan, s: &Settings, scope: &str) {
        let audit = &s.audit;
        let slots = plan
            .products
            .iter()
            .filter(|v| v.key == self.key && environment::required(v, &plan.fields))
            .collect::<Vec<_>>();
        let source = s.environment.get(&self.key);
        if slots.is_empty() {
            self.test("assignment", Outcome::Failed);
            return;
        }
        let data = audit
            .products
            .products
            .get(&self.key)
            .cloned()
            .unwrap_or_default();
        let mut expected = data.flags();
        let has_direct = slots.iter().any(|v| v.filled(&plan.fields));
        if data.origin == Origin::Unknown {
            self.test("origin", Outcome::Missing);
        } else if source.is_none() && data.reference.trim().is_empty() {
            self.test("source", Outcome::Missing);
        }
        if data.origin == Origin::Equivalent && data.reference.trim().is_empty() {
            self.test("comparable", Outcome::Missing);
        }
        if data.origin.epd() {
            self.test("validity", data.validity(audit.legal.date()));
            self.test("independent", observed(data.independent));
            if data.origin == Origin::EpdA2 {
                if data.a2_ghg.is_none() {
                    self.test("ghg", Outcome::Missing);
                }
                if data.reference.trim().is_empty() {
                    self.test("a2", Outcome::Missing);
                }
            }
        }
        if data.origin != Origin::Unknown || has_direct {
            match data.storage {
                Some(true) if data.process_source.trim().is_empty() => {
                    self.test("carbon", Outcome::Missing)
                }
                None => self.test("storage", Outcome::Missing),
                _ => (),
            }
        }
        if data.certificate != Certificate::None {
            if !data.qualifies() {
                self.test("wood", Outcome::Failed);
            }
            if data.certification.trim().is_empty() {
                self.test("certificate", Outcome::Missing);
            }
        }
        if data.regional {
            self.test("distance", data.distance_check());
        }
        if bonus_fields(slots[0]).is_none()
            && (data.certificate != Certificate::None || data.regional)
        {
            self.test("not-supported", Outcome::Review);
            expected = [false; 2];
        }
        for item in slots {
            if !item.filled(&plan.fields) {
                self.test("indicator", Outcome::Missing);
            }
            if data.storage == Some(false) {
                let [_, g, p, _, _] = item
                    .labels()
                    .map(|k| plan.fields.get(&k).and_then(Input::number));
                if g.zip(p).is_some_and(|(x, y)| (x - y).abs() > 1e-8) {
                    self.test("process", Outcome::Failed);
                }
            }
            if let Some(keys) = bonus_fields(item) {
                for (idx, field) in keys.into_iter().enumerate() {
                    let actual = super::flag(&plan.fields, &field);
                    if actual {
                        if idx == 0 {
                            self.certificate.push(field);
                        } else {
                            self.regional.push(field);
                        }
                    }
                    if expected[idx] != actual {
                        self.test("manual", Outcome::Review);
                    }
                }
            }
        }
        for kind in data.proofs() {
            let id = kind.id(&self.key);
            let records = audit
                .evidence
                .get(&id)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let previous = records.iter().filter(|v| v.scope != scope).count();
            let current = records
                .iter()
                .filter(|v| v.scope == scope && kind.accepts(&v.name) && v.file().is_ok())
                .count();
            let unavailable = records.len() - current - previous;
            if unavailable > 0 {
                self.test("file", Outcome::Document);
            }
            if current == 0 {
                self.test("attachment", Outcome::Document);
            } else {
                self.test("inspect", Outcome::Review);
            }
            self.documents.push(Document {
                kind,
                id,
                current,
                previous,
                unavailable,
            });
        }
    }
}

pub fn issue(code: &str, l: Lang) -> &'static str {
    match code {
        "assignment" => l.t(
            "Produkt gehört zu einem anderen Aufbau oder Stand.",
            "Prodotto di un’altra stratigrafia o revisione.",
        ),
        "origin" => l.t(
            "Herkunft der Kennwerte festlegen.",
            "Definire l’origine degli indicatori.",
        ),
        "source" => l.t("Produkt und Quelle angeben.", "Indicare prodotto e fonte."),
        "comparable" => l.t(
            "Vergleichsmaterial und Dichte begründen.",
            "Motivare materiale analogo e densità.",
        ),
        "validity" => l.t(
            "Laufzeit der EPD und Antragsdatum prüfen.",
            "Verificare validità dell’EPD e data della domanda.",
        ),
        "independent" => l.t(
            "Validierung durch eine akkreditierte dritte Stelle prüfen.",
            "Verificare la validazione di un ente terzo accreditato.",
        ),
        "ghg" => l.t(
            "Anwendbarkeit des GWP-GHG nach +A1 angeben.",
            "Indicare l’applicabilità di GWP-GHG secondo +A1.",
        ),
        "a2" => l.t(
            "Quelle für AP und gegebenenfalls GWP aus der Datenbank ergänzen.",
            "Indicare la fonte dalla banca dati per AP ed eventualmente GWP.",
        ),
        "storage" => l.t("CO₂-Speicherung angeben.", "Indicare lo stoccaggio di CO₂."),
        "carbon" => l.t(
            "Datenbankquelle für GWP der Prozesse angeben.",
            "Indicare la fonte del GWP di processo in banca dati.",
        ),
        "process" => l.t(
            "Ohne CO₂-Speicherung müssen beide GWP-Werte übereinstimmen.",
            "Senza stoccaggio di CO₂ i due GWP devono coincidere.",
        ),
        "wood" => l.t(
            "FSC und PEFC sind hier nur für Holz vorgesehen.",
            "FSC e PEFC qui valgono solo per legno.",
        ),
        "certificate" => l.t(
            "Bezeichnung des Zertifikats ergänzen.",
            "Indicare il certificato.",
        ),
        "distance" => l.t(
            "Entfernung aller Standorte zur Baustelle prüfen.",
            "Verificare la distanza di tutti i siti dal cantiere.",
        ),
        "not-supported" => l.t(
            "Für diese Produktart gibt es kein Bonusfeld in 1.3.7.",
            "Questa tipologia non ha una casella bonus in 1.3.7.",
        ),
        "indicator" => l.t(
            "Produktkennwerte oder Nutzungsdauer fehlen.",
            "Indicatori o durata mancanti.",
        ),
        "manual" => l.t(
            "Manuell belegte Bonusfelder prüfen.",
            "Verificare le caselle bonus inserite manualmente.",
        ),
        "secondary" => l.t("Für den parallelen Materialanteil weist die Flächenkontrolle keine eigene Bonusfläche aus. Die Masse bleibt in der Ökobilanz.","Per la quota di materiale parallela il controllo non attribuisce una superficie bonus separata. La massa resta nel bilancio ambientale."),
        "file" => l.t("Eine Belegdatei fehlt oder passt nicht mehr zum gespeicherten Stand.","Un allegato è assente o non coincide più con il file registrato."),
        "attachment" => l.t(
            "Mindestens ein aktueller Produktbeleg fehlt.",
            "Manca almeno un allegato aggiornato del prodotto.",
        ),
        "inspect" => l.t(
            "Inhalt und Gültigkeit der Belege fachlich prüfen.",
            "Verificare contenuto e validità degli allegati.",
        ),
        _ => l.t("Produkt prüfen.", "Verificare prodotto."),
    }
}
