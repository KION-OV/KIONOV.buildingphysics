use super::*;

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    #[default]
    Wood,
    Insulation,
    Liquid,
}
impl Category {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Wood => l.t("Verleimtes Holz", "Legno incollato"),
            Self::Insulation => l.t(
                "Innen- und Schalldämmung",
                "Isolanti termici e acustici interni",
            ),
            Self::Liquid => l.t("Flüssigprodukt", "Prodotto liquido"),
        }
    }
    pub fn methods(self) -> &'static [Method] {
        use Method::*;
        match self {
            Self::Wood => &[Chamber, ChamberPpm, Gas, Perforator, Desiccator],
            Self::Insulation => &[Chamber, ChamberPpm, Air, AirPpm],
            Self::Liquid => &[Chamber],
        }
    }
    pub fn seals(self) -> &'static [&'static str] {
        // All restrictions for the actual product group, certificate and
        // edition still need professional verification on the original.
        match self {
            Self::Wood => &[
                "natureplus RL0200ff",
                "UZ 07",
                "Blauer Engel UZ 113",
                "Blauer Engel UZ 76",
                "Blauer Engel UZ 176",
                "ANAB ICEA",
                "EU Ecolabel 2010/18/EG",
                "FR A",
                "FR A+",
                "RTS M1",
                "Biosafe",
            ],
            Self::Insulation => &[
                "natureplus RL0100ff",
                "natureplus RL0400ff",
                "Blauer Engel UZ 132",
                "ANAB ICEA",
                "RTS M1",
                "GEV Emicode EC1",
                "GEV Emicode EC1plus",
                "Indoor Air Comfort Gold",
                "Biosafe",
            ],
            Self::Liquid => &[
                "natureplus RL0600ff",
                "natureplus RL0700ff",
                "UZ 01",
                "UZ 17",
                "Blauer Engel UZ 102",
                "Blauer Engel UZ 12a",
                "ANAB ICEA",
                "EU Ecolabel 2014/312/EU",
                "GEV Emicode EC1",
                "GEV Emicode EC1plus",
                "FR A+",
                "Indoor Air Comfort Gold",
                "RTS M1",
                "Biosafe",
            ],
        }
    }
    fn section(self) -> &'static str {
        match self {
            Self::Wood => "4.2.1 · 4",
            Self::Insulation => "4.2.2 · 5",
            Self::Liquid => "4.2.3 · 6",
        }
    }
}
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    Chamber,
    ChamberPpm,
    Gas,
    Perforator,
    Desiccator,
    Air,
    AirPpm,
}
impl Method {
    pub fn label(self) -> &'static str {
        match self {
            Self::Chamber => "EN 717-1 · mg/m³",
            Self::ChamberPpm => "EN 717-1 · ppm",
            Self::Gas => "EN ISO 12460-3:2015 · mg/(h·m²)",
            Self::Perforator => "EN ISO 12460-5:2016 · mg/100 g",
            Self::Desiccator => "JIS A1460 F**** · mg/l",
            Self::Air => "EN ISO 16000-3 · mg/m³",
            Self::AirPpm => "EN ISO 16000-3 · ppm",
        }
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Product {
    pub id: u32,
    pub name: String,
    pub category: Category,
    pub method: Method,
    pub issued: String,
    pub seal: String,
    pub values: Values,
}
impl Product {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.category.methods().contains(&self.method),
            "Prüfmethode / Metodo · {}",
            self.name
        );
        ensure!(
            self.issued.is_empty() || date(&self.issued).is_some(),
            "Ausstellung / Emissione · {}",
            self.name
        );
        ensure!(
            self.seal.is_empty() || self.category.seals().contains(&self.seal.as_str()),
            "Siegel / Marchio · {}",
            self.name
        );
        validate_values(&self.values, &limits::product(self.category, self.method))
    }
}
pub(super) fn recent(issued: Option<NaiveDate>, at: Option<NaiveDate>) -> Option<bool> {
    let (issued, at) = issued.zip(at)?;
    Some(issued <= at && at <= issued.checked_add_months(Months::new(36))?)
}
pub(super) fn timing(a: &mut Assess<'_>, list: &Indoor) {
    a.test(
        "air-submission",
        "4.1",
        "Produktunterlagen vor Baubeginn",
        "Documentazione prodotti prima dei lavori",
        format!("{}   /   {}", list.submitted, list.start),
        observed(
            date(&list.submitted)
                .zip(date(&list.start))
                .map(|(d, start)| d < start),
        ),
    );
    a.doc(
        "air-delivery",
        "4.1",
        "Nachweis der Übermittlung vor Baubeginn",
        "Prova d’invio prima dei lavori",
    );
}
pub(super) fn audit(a: &mut Assess<'_>, list: &Indoor, p: &Product) {
    let id = format!("air-p{}", p.id);
    let s = p.category.section();
    let who = format!("P{} · {}", p.id, p.name);
    let label = |l| format!("{who} · {}", p.category.label(l));
    let mode = if p.category == Category::Liquid {
        "28 d · µg/m³"
    } else {
        p.method.label()
    };
    a.test(
        &format!("{id}-route"),
        s,
        &label(Lang::De),
        &label(Lang::It),
        if p.seal.is_empty() {
            mode.into()
        } else {
            p.seal.clone()
        },
        if p.name.trim().is_empty() {
            Outcome::Missing
        } else {
            Outcome::Review
        },
    );
    let at = date(&list.assessment);
    let issued = date(&p.issued);
    a.test(
        &format!("{id}-age"),
        "4.2.4",
        &format!("{who} · Ausstellung vor höchstens 3 Jahren"),
        &format!("{who} · Rilascio da non oltre 3 anni"),
        format!("{}   /   {}", p.issued, list.assessment),
        observed(recent(issued, at)),
    );
    if let Some((issue, submission)) = issued.zip(date(&list.submitted)) {
        a.test(
            &format!("{id}-order"),
            "4.1",
            &format!("{who} · Ausstellung bis zur Vorlage"),
            &format!("{who} · Emissione entro l’invio"),
            format!("{issue}   /   {submission}"),
            if issue > submission {
                Outcome::Review
            } else {
                Outcome::Met
            },
        );
    }
    for rule in limits::product(p.category, p.method) {
        if p.seal.is_empty() || p.values.contains_key(rule.code) {
            check_value(a, &id, s, &who, rule, p.values.get(rule.code).copied());
        }
    }
    for (field, de, it) in [
        ("data", "Technisches Datenblatt", "Scheda tecnica"),
        ("safety", "Sicherheitsdatenblatt", "Scheda di sicurezza"),
        (
            "lab",
            "Prüfbericht oder Zertifikat mit Laborwerten",
            "Rapporto di prova o certificato con valori di laboratorio",
        ),
        (
            "photos",
            "Fotos der Verwendung auf der Baustelle",
            "Foto di cantiere del prodotto impiegato",
        ),
        (
            "declaration",
            "Unterzeichnete Herstellererklärung",
            "Dichiarazione del produttore firmata",
        ),
    ] {
        if field != "declaration" || p.category == Category::Liquid {
            a.doc(
                &format!("{id}-{field}"),
                "4.2.4",
                &format!("{who} · {de}"),
                &format!("{who} · {it}"),
            );
        }
    }
}
