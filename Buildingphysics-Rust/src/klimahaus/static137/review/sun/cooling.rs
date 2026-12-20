//! The workbook's G16 is a result in its own right. It must not be used
//! in place of the local test in Annex 8 §§4.5.1 and 5.3.
use super::*;

pub struct Cooling<'a> {
    pub item: &'a Item,
    pub status: Option<bool>,
    sun: &'a Summary,
}

pub(super) fn relation(measured: Option<f64>, limit: Option<f64>) -> String {
    let comparison = match measured.zip(limit) {
        Some((m, l)) if m > l + 1e-10 => ">",
        Some(_) => "≤",
        None => "/",
    };
    format!("{} {comparison} {} kWh/(m²a)", val(measured), val(limit))
}

fn status(text: &str) -> Option<bool> {
    match text.trim().to_lowercase().as_str() {
        "soddisfatto" | "erfüllt" => Some(true),
        "non soddisfatto" | "nicht erfüllt" => Some(false),
        _ => None,
    }
}

impl ResultSet {
    pub fn cooling_check(&self) -> Option<Cooling<'_>> {
        let item = self
            .review
            .checks
            .iter()
            .find(|q| matches!(q.id.as_str(), "r-cool" | "summer-cooling"))?;
        Some(Cooling {
            item,
            status: status(&self.string("summer")),
            sun: self.review.sun.as_ref()?,
        })
    }
}

impl Cooling<'_> {
    pub fn needs_review(&self) -> bool {
        self.item.outcome != Outcome::Met || self.status != Some(true)
    }
    pub fn disagrees(&self) -> bool {
        matches!(
            (self.status, self.item.outcome),
            (Some(true), Outcome::Failed) | (Some(false), Outcome::Met)
        )
    }
    pub fn value(&self) -> String {
        relation(self.sun.specific, self.sun.limit)
    }
    pub fn program(&self, l: Lang) -> &'static str {
        match self.status {
            Some(true) => l.t("erfüllt", "soddisfatto"),
            Some(false) => l.t("nicht erfüllt", "non soddisfatto"),
            None => l.t("offen", "da verificare"),
        }
    }
    pub fn summary(&self, l: Lang) -> String {
        format!(
            "{} G16 · {}    /    {} § {} · {} · {}",
            l.t("Vorlage", "Modello"),
            self.program(l),
            l.t("Anlage 8", "Allegato 8"),
            self.item.section,
            self.value(),
            self.item.outcome.label(l)
        )
    }
    pub fn explanation(&self, l: Lang) -> &'static str {
        match self.item.outcome{
            Outcome::Exception if self.sun.cold=>l.t(
                "Über 4.000 Heizgradtage. Die standortbezogene Ausnahme ist gesondert zu prüfen.",
                "Oltre 4.000 gradi giorno. Verificare separatamente la deroga per la località."),
            Outcome::Exception=>l.t(
                "Die Angaben zum Sonnenschutz decken alle betroffenen Glasflächen ab. Die Ausnahme und die zugehörigen Belege sind gesondert zu prüfen.",
                "Le schermature dichiarate coprono tutte le vetrate interessate. Verificare separatamente la deroga e la documentazione."),
            Outcome::Failed=>l.t(
                "Der Kühlbedarf am Standort überschreitet den Grenzwert. Für eine Ausnahme den geeigneten Sonnenschutz aller Glasflächen außer Nord belegen.",
                "Il fabbisogno di raffrescamento locale supera il limite. Per una deroga documentare schermature idonee per tutte le vetrate tranne quelle a nord."),
            Outcome::Met=>l.t(
                "Der standortbezogene Kühlbedarf hält den Grenzwert ein. Weitere Sommeranforderungen separat prüfen.",
                "Il raffrescamento locale rispetta il limite. Verificare separatamente gli altri requisiti estivi."),
            _=>l.t(
                "Nutzung und Kühlbedarf am Standort prüfen. Die Anzeige in G16 genügt für diese Prüfung nicht.",
                "Verificare la destinazione d’uso e il raffrescamento locale. L’esito in G16 non basta per questa verifica."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cooling_checks_distinguish_software_limit_and_exception() {
        assert_eq!(relation(Some(16.), Some(15.)), "16 > 15 kWh/(m²a)");
        assert_eq!(relation(Some(15.), Some(15.)), "15 ≤ 15 kWh/(m²a)");
        assert_eq!(relation(None, Some(20.)), "– / 20 kWh/(m²a)");
        assert_eq!(status("Non soddisfatto"), Some(false));
        assert_eq!(status("ERFÜLLT"), Some(true));
        assert_eq!(status("–"), None);
        let mut item = Item {
            id: "summer-cooling".into(),
            de: String::new(),
            it: String::new(),
            outcome: Outcome::Failed,
            value: String::new(),
            source: "1327".into(),
            section: "4.5.1".into(),
        };
        let mut sun = Summary {
            cold: false,
            products: vec![],
            configured: false,
            site_hdd: None,
            official_hdd: None,
            zone: "E".into(),
            specific: Some(16.),
            limit: Some(15.),
            applicable: 0,
            qualified: 0,
            entries: vec![],
        };
        let check = Cooling {
            item: &item,
            status: status("Soddisfatto"),
            sun: &sun,
        };
        assert!(check.needs_review() && check.disagrees());
        assert!(check.summary(Lang::De).contains("4.5.1 · 16 > 15"));
        assert!(check.explanation(Lang::It).contains("nord"));
        item.outcome = Outcome::Exception;
        let check = Cooling {
            item: &item,
            status: Some(true),
            sun: &sun,
        };
        assert!(check.needs_review() && !check.disagrees());
        assert!(check.explanation(Lang::De).contains("Glasflächen"));
        sun.cold = true;
        let check = Cooling {
            item: &item,
            status: Some(false),
            sun: &sun,
        };
        assert!(check.needs_review() && !check.disagrees());
        assert!(check.explanation(Lang::It).contains("4.000"));
        item.outcome = Outcome::Met;
        for ok in [Some(true), Some(false), None] {
            let check = Cooling {
                item: &item,
                status: ok,
                sun: &sun,
            };
            assert_eq!(check.needs_review(), ok != Some(true));
            assert_eq!(check.disagrees(), ok == Some(false));
        }
    }
}
