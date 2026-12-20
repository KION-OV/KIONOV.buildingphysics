use super::*;
use Code::*;
use review::Outcome::{self, Failed, Met, Missing, Review};
pub type Check = review::Item;
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub code: Option<Code>,
    pub fee: Option<Fee>,
    pub checks: Vec<Check>,
    pub missing_fields: Vec<Field>,
    pub invalid_fields: Vec<Field>,
    pub form_ready: bool,
    pub regular: bool,
}
impl Report {
    fn add(&mut self, source: &str, id: &str, label: (&str, &str), value: &str, outcome: Outcome) {
        self.checks.push(Check {
            id: id.into(),
            de: label.0.into(),
            it: label.1.into(),
            outcome,
            value: value.into(),
            source: source.into(),
            section: String::new(),
        });
    }
    fn check(&mut self, id: &str, de: &str, it: &str, ok: Option<bool>) {
        self.add(
            "1299",
            id,
            (de, it),
            "",
            match ok {
                None => Missing,
                Some(false) => Failed,
                Some(true) => Met,
            },
        );
    }
}
fn high_rating(s: &str) -> Option<bool> {
    match s.trim().to_ascii_uppercase().as_str() {
        "GOLD" | "ORO" | "A" | "A0" | "B" => Some(true),
        "C" | "D" | "E" | "F" | "G" => Some(false),
        _ => None,
    }
}
pub fn assess(cfg: &Settings, fields: &Fields, r: &ResultSet) -> Report {
    assess_with_form(
        cfg,
        fields,
        r,
        cfg.application.form.is_some() && registered(),
    )
}
pub fn assess_with_form(cfg: &Settings, fields: &Fields, r: &ResultSet, available: bool) -> Report {
    let a = &cfg.application;
    let mut out = Report {
        code: a.code,
        fee: None,
        checks: vec![],
        missing_fields: vec![],
        invalid_fields: vec![],
        form_ready: false,
        regular: false,
    };
    let Some(code) = a.code else {
        if a.sheets.iter().any(|(k, s)| k.available(a) && !s.empty()) {
            return out;
        }
        out.check(
            "code",
            "Zertifizierungskodex auswählen",
            "Selezionare il codice di certificazione",
            None,
        );
        return out;
    };
    let obj = |addr: &str| {
        fields
            .get(&format!("{OBJECT}!{addr}"))
            .and_then(Input::number)
    };
    let audit = &cfg.audit;
    let area = a.area(fields);
    let fee = Fee::calculate(code, area, a.public_building);
    let zone = !r.review.checks.iter().any(|q| q.id == "scope")
        && (obj("I15") == Some(2.) || audit.has("south_tyrol"));
    out.check(
        "province",
        "Provinz Bozen",
        "Provincia di Bolzano",
        Some(zone),
    );
    if (fee.tariff < 5 && a.public_building != Some(true)) || code.nature() {
        let status = match (a.area, obj("F10")) {
            (None, None) => Missing,
            (None, Some(_)) => Review,
            (Some(v), Some(m)) if (v - m).abs() > 0.005 => Review,
            _ => Met,
        };
        out.add(
            "16724",
            "area",
            (
                "Nettogeschossfläche mit F10 abgleichen",
                "Confrontare la superficie netta con F10",
            ),
            &area.map(|x| format!("{x:.2} m²")).unwrap_or_default(),
            status,
        );
    }
    if a.public_building != Some(false) {
        out.add(
            "16724",
            "public",
            (
                "Kostenbefreiung für öffentliche Gebäude prüfen",
                "Verificare gratuità per edifici pubblici",
            ),
            "A.7",
            Review,
        );
    }
    if code.nature() && a.public_building == Some(true) {
        out.add(
            "1301",
            "supplement",
            (
                "Nature-Zuschlag mit der Agentur klären",
                "Chiarire il supplemento Nature con l'Agenzia",
            ),
            "9",
            Review,
        );
    }
    out.fee = Some(fee);
    let kind = obj("J8")
        .filter(|n| n.fract() == 0.)
        .map(|n| n as u8)
        .or(r.review.intervention_kind);
    if let (Some(a), Some(b)) = (a.public_building, r.review.public_building)
        && a != b
    {
        out.add(
            "16724",
            "public-j6",
            (
                "Öffentliche Nutzung in J6 abgleichen",
                "Verificare l'uso pubblico in J6",
            ),
            "J6",
            Review,
        );
    }
    let matches = kind.map(|n| match code {
        N1 | N3H => n == 1,
        N2 | N2E => n == 6,
        S1 | S1R => n == 2,
        S1E | S1RE => n == 7,
        S2 | S2R => matches!(n, 3 | 4 | 8),
        S3 => matches!(n, 3 | 8),
        S4 => n == 4,
        B1 | B2 | B3 | B4 => n == 5,
    });
    out.check(
        "j8",
        "Bauvorhaben laut Objektdaten J8",
        "Intervento secondo i dati dell'oggetto J8",
        matches,
    );
    out.check(
        "bonus",
        "Energiebonus im Rechtsprofil",
        "Bonus energia nel profilo normativo",
        Some(audit.legal.bonus == code.bonus()),
    );
    let r_target = audit.target == review::Target::Renovation;
    let nature_target = audit.target == review::Target::Nature || kind == Some(6);
    out.check(
        "target",
        "Zertifizierungsziel Nature oder R abgleichen",
        "Verificare l'obiettivo Nature o R",
        Some(code.renovation_r() == r_target && code.nature() == nature_target),
    );
    if !code.new_building() {
        out.check(
            "extension",
            "Erweiterung mit dem Verfahren abgleichen",
            "Verificare ampliamento e procedura",
            a.extended.map(|v| v == code.extension()),
        );
    }
    let rating = r.string("rating");
    let high = high_rating(&rating).filter(|_| r.annual_complete());
    if matches!(code, S2 | S3 | S4 | B1 | B2) {
        let ok = match code {
            S2 | B1 => high,
            S3 => high.map(|b| !b),
            S4 | B2 => match (high, a.existing) {
                (Some(false), _) => Some(true),
                (_, Some(Certificate::High)) => Some(true),
                (Some(true), Some(_)) => Some(false),
                _ => None,
            },
            _ => None,
        };
        out.add(
            "79825",
            "class",
            (
                "Rechenklasse und früherer Ausweis",
                "Classe di calcolo e certificato precedente",
            ),
            &rating,
            match ok {
                Some(true) => Met,
                Some(false) => Failed,
                None => Review,
            },
        );
    }
    match code {
        B1 => out.check(
            "first",
            "Erstmalige Zertifizierung",
            "Prima certificazione",
            a.existing.map(|e| e == Certificate::None),
        ),
        B3 => {
            out.add(
                "1039",
                "year",
                ("Baujahr vor 1991", "Costruzione prima del 1991"),
                &a.built.map(|n| n.to_string()).unwrap_or_default(),
                match a.built {
                    None => Missing,
                    Some(n) if n < 1991 => Met,
                    _ => Failed,
                },
            );
            out.add(
                "1039",
                "original",
                (
                    "Wesentliche Gebäudeteile energetisch unsaniert",
                    "Parti essenziali senza risanamento energetico",
                ),
                "",
                match a.unrenovated {
                    None => Missing,
                    Some(true) => Met,
                    _ => Failed,
                },
            );
            out.add(
                "1039",
                "separate",
                (
                    "Eigenes Ansuchen B3 verwenden",
                    "Usare il modulo specifico B3",
                ),
                "",
                Review,
            );
        }
        B4 => out.check(
            "legacy",
            "Ausweis ohne Gesamtenergieeffizienz oder hinterlegte Altberechnung prüfen",
            "Verificare il certificato senza efficienza complessiva o il calcolo depositato",
            a.existing.map(|e| {
                e == Certificate::Legacy
                    || (e == Certificate::None
                        && a.sheets
                            .get(&supplement::Kind::B4)
                            .is_some_and(|s| s.get("basis") == "filed"))
            }),
        ),
        _ => {}
    }
    if matches!(code, S3 | S4 | B2) {
        let status = match (a.envelope_percent, a.plants_changed) {
            (Some(v), _) if v == 25. => Review,
            (Some(v), _) if code == S3 && v > 25. || code == S4 && v > 0. && v < 25. => Met,
            (Some(0.), Some(true)) if code != S3 => Met,
            (Some(0.), _) if code == B2 => Met,
            (None, _) if code == B2 => Review,
            (None, _) => Missing,
            (Some(0.), None) if code == S4 => Missing,
            _ => Failed,
        };
        out.add(
            "79825",
            "share",
            (
                "Erneuerte Hülle und Anlageneingriff prüfen",
                "Verificare involucro rinnovato e interventi sugli impianti",
            ),
            &a.envelope_percent
                .map(|x| format!("{x} %"))
                .unwrap_or_default(),
            status,
        );
    }
    if !code.standard() {
        return out;
    }
    out.regular = true;
    let date = audit.legal.date();
    let date_choice = date.and_then(Suap::date);
    out.add(
        "1299",
        "suap",
        (
            "SUAP-Stichtag mit dem Bauantrag abgleichen",
            "Confrontare la data SUAP con la domanda edilizia",
        ),
        &audit.legal.application,
        match (a.suap, date_choice) {
            (None, _) if date.is_some() && date_choice.is_none() => Review,
            (None, _) => Missing,
            (_, None) => Review,
            (x, y) if x == y => Met,
            _ => Failed,
        },
    );
    if date_choice == Some(Suap::Before) || a.suap == Some(Suap::Before) {
        out.add(
            "1299",
            "legacy-rules",
            (
                "Frühere Richtlinie gesondert prüfen",
                "Verificare separatamente la direttiva precedente",
            ),
            "16/2020",
            Review,
        );
    }
    for &f in Field::ALL {
        if !f.group().active(a.contact, a.recipient) {
            continue;
        }
        let value = a.field(fields, f);
        if value.trim().is_empty() {
            if !f.optional(a.code) {
                out.missing_fields.push(f)
            }
            continue;
        }
        let valid = if f.email() {
            value.split_once('@').is_some_and(|(x, y)| {
                !x.is_empty()
                    && !y.contains('@')
                    && y.contains('.')
                    && !y.starts_with('.')
                    && !y.ends_with('.')
            }) && !value.contains(char::is_whitespace)
        } else if matches!(f, Field::Zip | Field::InvoiceZip) {
            value.len() == 5 && value.bytes().all(|c| c.is_ascii_digit())
        } else {
            true
        };
        if !valid || value.chars().any(|c| c.is_control() && f != Field::Note) {
            out.invalid_fields.push(f)
        }
    }
    out.check(
        "recipient",
        "Rechnungsempfänger festlegen",
        "Specificare il destinatario della fattura",
        a.recipient.map(|_| true),
    );
    if a.recipient == Some(Recipient::Public) {
        out.add(
            "1299",
            "split",
            (
                "Split Payment offen lassen und klären. Feldwerte sind vertauscht.",
                "Chiarire lo split payment. I valori del modulo sono invertiti.",
            ),
            "3",
            Review,
        );
    }
    if !out.missing_fields.is_empty() {
        out.add(
            "1299",
            "missing",
            ("Angaben ergänzen", "Integrare i dati"),
            &out.missing_fields.len().to_string(),
            Missing,
        );
    }
    if !out.invalid_fields.is_empty() {
        out.add(
            "1299",
            "invalid",
            (
                "E-Mail-Adressen oder Postleitzahlen prüfen",
                "Controllare e-mail o CAP",
            ),
            &out.invalid_fields.len().to_string(),
            Failed,
        );
    }
    let original_ok = a.form.is_some() && available;
    out.add(
        "1299",
        "template",
        (
            "Leeres Originalformular vor Ort",
            "Modulo originale vuoto in locale",
        ),
        FORM_VERSION,
        if original_ok { Met } else { Missing },
    );
    out.form_ready = original_ok && zone && a.validate().is_ok();
    out
}
