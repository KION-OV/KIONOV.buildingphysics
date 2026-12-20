//! D.LH. 6/2025, Art. 4.4 d. The building and the carport have different
//! reference areas. Count every kWp at most once in the statutory total.
use super::*;

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Survey {
    pub adjacent: Option<bool>,
    pub area_m2: Option<f64>,
    pub kw: Option<f64>,
    pub included: Option<bool>,
    pub joint: Option<bool>,
    pub feeds: Option<bool>,
    pub feasible_kw: Option<f64>,
    pub reference: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Unknown,
    Earlier,
    Outside,
    Separate,
    Joint,
}

impl Scope {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t("Anwendungsbereich offen", "Ambito da chiarire"),
            Self::Earlier => l.t("Vor dem 1. Januar 2030", "Prima del 1º gennaio 2030"),
            Self::Outside => l.t(
                "Kein neuer angrenzender Parkplatz",
                "Nessun nuovo parcheggio adiacente",
            ),
            Self::Separate => l.t("Getrennte Anlagen", "Impianti separati"),
            Self::Joint => l.t("Gemeinsame Leistung", "Potenza complessiva"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub input: Survey,
    pub scope: Scope,
    pub year: Option<i32>,
    pub model_kw: Option<f64>,
    pub building_kw: Option<f64>,
    pub total_kw: Option<f64>,
    pub nature_kw: Option<f64>,
    pub building_area: Option<f64>,
    pub density: Option<f64>,
    pub building_required: Option<f64>,
    pub parking_required: Option<f64>,
    pub required: Option<f64>,
    pub installed: Option<f64>,
    pub gap: Option<f64>,
    pub outcome: Outcome,
    pub conflict: bool,
    pub joint_permitted: bool,
    pub joint_refused: bool,
    pub exception: bool,
}

impl Survey {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.area_m2.is_none_or(|x| x > 0. && x <= 1e9)
                && [self.kw, self.feasible_kw]
                    .into_iter()
                    .flatten()
                    .all(|v| (0.0..=1e8).contains(&v)),
            "Art. 4.4 d · m² / kWp"
        );
        ensure!(
            self.reference.chars().count() <= 500 && !self.reference.chars().any(char::is_control),
            "Art. 4.4 d · Quelle / Fonte"
        );
        ensure!(
            self.adjacent != Some(false)
                || self.area_m2.is_none()
                    && self.kw.is_none()
                    && self.feasible_kw.is_none()
                    && self.included.is_none()
                    && self.joint.is_none()
                    && self.feeds.is_none(),
            "Art. 4.4 d · Parkplatz / Parcheggio"
        );
        Ok(())
    }

    pub fn calculate(
        &self,
        year: Option<i32>,
        joint_permitted: bool,
        model_kw: Option<f64>,
        building_area: Option<f64>,
        density: Option<f64>,
        exempt: bool,
        technical: bool,
    ) -> Report {
        let applies = year.is_some_and(|y| y >= 2030) && self.adjacent == Some(true);
        let joint_refused = applies && self.joint == Some(true) && !joint_permitted;
        let scope = match (year, self.adjacent) {
            (Some(y), _) if y < 2030 => Scope::Earlier,
            (_, Some(false)) => Scope::Outside,
            (None, _) | (_, None) => Scope::Unknown,
            _ if joint_permitted && self.joint == Some(true) => Scope::Joint,
            _ => Scope::Separate,
        };
        let active = matches!(scope, Scope::Joint | Scope::Separate);
        let conflict =
            self.included == Some(true) && self.kw.zip(model_kw).is_some_and(|(k, m)| k > m + 1e-8);
        let building_kw = if !active {
            model_kw
        } else if conflict {
            None
        } else {
            match (self.included, self.kw) {
                (Some(false), _) | (_, Some(0.)) => model_kw,
                (Some(true), Some(k)) => model_kw.map(|m| (m - k).max(0.)),
                _ => None,
            }
        };
        let total_kw = if active {
            building_kw.zip(self.kw).map(|(b, k)| b + k)
        } else {
            model_kw
        };
        let nature_kw = if active && self.feeds == Some(true) {
            total_kw
        } else {
            building_kw
        };
        let building_area = building_area.filter(|v| *v > 0.);
        let building_required = density.zip(building_area).map(|(n, a)| a * n / 1000.);
        let parking_required = self.area_m2.filter(|_| active).map(|x| x * 50. / 1000.);
        let (installed, required) = match scope {
            Scope::Joint => {
                let b = if density.is_none() {
                    Some(0.)
                } else {
                    building_required
                };
                (total_kw, b.zip(parking_required).map(|(b, p)| b + p))
            }
            Scope::Separate => (self.kw.filter(|_| !conflict), parking_required),
            _ => (None, None),
        };
        let gap = installed.zip(required).map(|(p, r)| (r - p).max(0.));
        let exception = active && (exempt || technical || installed.is_some_and(|v| v > 19.));
        let outcome = match scope {
            Scope::Earlier | Scope::Outside => Outcome::Review,
            Scope::Unknown => Outcome::Missing,
            _ if conflict => Outcome::Failed,
            _ if gap == Some(0.) => Outcome::Met,
            _ if exception => Outcome::Exception,
            _ if gap.is_none() => Outcome::Missing,
            _ => Outcome::Failed,
        };
        Report {
            input: self.clone(),
            scope,
            year,
            model_kw,
            building_kw,
            total_kw,
            nature_kw,
            building_area,
            density,
            building_required,
            parking_required,
            required,
            installed,
            gap,
            outcome,
            conflict,
            joint_permitted,
            joint_refused,
            exception,
        }
    }
}
impl Report {
    pub fn combined(&self) -> bool {
        self.scope == Scope::Joint && self.density.is_some()
    }
    pub fn level(&self) -> Option<f64> {
        if self.combined() {
            self.total_kw
        } else {
            self.building_kw
        }
    }
    pub fn rows(&self, l: Lang) -> Vec<(&'static str, &'static str, Option<f64>)> {
        vec![
            (
                l.t("Überbaute Fläche Gebäude", "Superficie coperta edificio"),
                "m²",
                self.building_area,
            ),
            (
                l.t("Gebäude je m²", "Edificio per m²"),
                "W/m²",
                self.density,
            ),
            (
                l.t("Gebäude erforderlich", "Edificio richiesto"),
                "kWp",
                self.building_required,
            ),
            (
                l.t(
                    "Überbaute Fläche Parkplatz",
                    "Superficie coperta parcheggio",
                ),
                "m²",
                self.input.area_m2,
            ),
            (
                l.t("Parkplatz erforderlich", "Parcheggio richiesto"),
                "kWp",
                self.parking_required,
            ),
            ("ProCasaClima · G42", "kWp", self.model_kw),
            (
                l.t("Davon separat am Gebäude", "Solo edificio"),
                "kWp",
                self.building_kw,
            ),
            (
                l.t("Anlage auf dem Parkplatz", "Impianto sul parcheggio"),
                "kWp",
                self.input.kw,
            ),
            (
                l.t("Summe ohne Doppelzählung", "Totale senza duplicazioni"),
                "kWp",
                self.total_kw,
            ),
            (
                l.t("Erforderliche Leistung", "Potenza richiesta"),
                "kWp",
                self.required,
            ),
            (
                l.t("Angesetzte Leistung", "Potenza considerata"),
                "kWp",
                self.installed,
            ),
            (
                l.t("Fehlende Leistung", "Potenza mancante"),
                "kWp",
                self.gap,
            ),
            (
                l.t("Technisch möglich am Parkplatz", "Fattibile sul parcheggio"),
                "kWp",
                self.input.feasible_kw,
            ),
        ]
    }
    pub fn flags(&self, l: Lang) -> Vec<(&'static str, Option<bool>)> {
        vec![
            (
                l.t(
                    "Neuer überdachter Parkplatz am Gebäude",
                    "Nuovo parcheggio coperto adiacente",
                ),
                self.input.adjacent,
            ),
            (
                l.t("In G42 enthalten", "Incluso in G42"),
                self.input.included,
            ),
            (
                l.t(
                    "Gemeinsame Anrechnung beantragt",
                    "Computo congiunto richiesto",
                ),
                self.input.joint,
            ),
            (
                l.t(
                    "Neubau oder größere Renovierung",
                    "Nuova costruzione o ristrutturazione importante",
                ),
                Some(self.joint_permitted),
            ),
            (
                l.t("Versorgt das Gebäude", "Alimenta l’edificio"),
                self.input.feeds,
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn study() -> Survey {
        Survey {
            adjacent: Some(true),
            area_m2: Some(20.),
            kw: Some(1.25),
            included: Some(false),
            joint: Some(true),
            feeds: Some(true),
            ..Default::default()
        }
    }
    fn run(q: &Survey, year: i32, allowed: bool, pv: f64, building: Option<f64>) -> Report {
        q.calculate(
            Some(year),
            allowed,
            Some(pv),
            Some(95.3296),
            building,
            false,
            false,
        )
    }
    fn near(v: Option<f64>, target: f64) {
        assert!((v.unwrap() - target).abs() < 1e-8)
    }
    #[test]
    fn shared_power_has_one_sum_for_two_areas() {
        let mut q = study();
        let a = run(&q, 2030, true, 5., Some(55.));
        assert_eq!(a.scope, Scope::Joint);
        assert!(a.combined());
        near(a.required, 6.243128);
        near(a.installed, 6.25);
        assert_eq!(a.outcome, Outcome::Met);
        q.included = Some(true);
        let b = run(&q, 2030, true, 6.25, Some(55.));
        near(b.required, 6.243128);
        near(b.installed, 6.25);
        near(b.building_kw, 5.);
        assert_eq!(b.outcome, Outcome::Met);
        let low = run(&q, 2030, true, 6.243127, Some(55.));
        assert_eq!(low.outcome, Outcome::Failed);
        near(low.gap, 0.000001);
        q.feeds = Some(false);
        near(run(&q, 2030, true, 6.25, Some(55.)).nature_kw, 5.);
    }
    #[test]
    fn incomplete_evidence_does_not_increase_the_credit() {
        let mut q = study();
        q.included = None;
        let a = run(&q, 2030, true, 5., Some(55.));
        assert_eq!(a.outcome, Outcome::Missing);
        assert!(a.total_kw.is_none() && a.level().is_none());
        q.included = Some(true);
        let c = run(&q, 2030, true, 0.25, Some(55.));
        assert!(c.conflict && c.building_kw.is_none());
        assert_eq!(c.outcome, Outcome::Failed);
        q.kw = Some(0.);
        q.included = None;
        let d = run(&q, 2031, true, 1., None);
        assert_eq!(d.scope, Scope::Joint);
        assert!(!d.combined());
        near(d.level(), 1.);
        near(d.required, 1.);
        assert_eq!(d.outcome, Outcome::Met);
        q.area_m2 = None;
        assert_eq!(
            run(&q, 2030, true, 6.25, Some(55.)).outcome,
            Outcome::Missing
        );
    }
    #[test]
    fn independent_scope_date_and_capacity_exceptions() {
        let mut q = study();
        q.kw = Some(0.99);
        let before = run(&q, 2029, true, 7., Some(50.));
        assert_eq!(before.scope, Scope::Earlier);
        assert!(before.required.is_none());
        near(before.level(), 7.);
        let no = run(&q, 2030, false, 7., Some(25.));
        assert!(no.joint_refused);
        assert_eq!(no.scope, Scope::Separate);
        near(no.gap, 0.01);
        assert_eq!(no.outcome, Outcome::Failed);
        q.joint = Some(false);
        q.area_m2 = Some(500.);
        q.kw = Some(19.);
        let r = run(&q, 2030, true, 20., None);
        assert_eq!(r.outcome, Outcome::Failed);
        assert!(!r.exception);
        q.kw = Some(19.0001);
        assert_eq!(run(&q, 2030, true, 0., None).outcome, Outcome::Exception);
        q.kw = Some(1.);
        for (exempt, tech) in [(true, false), (false, true)] {
            assert_eq!(
                q.calculate(Some(2030), false, None, None, None, exempt, tech)
                    .outcome,
                Outcome::Exception
            );
        }
        q.adjacent = Some(false);
        assert!(q.validate().is_err());
        q = Survey {
            adjacent: Some(false),
            ..Default::default()
        };
        assert!(q.validate().is_ok());
        assert_eq!(run(&q, 2030, true, 5., Some(55.)).scope, Scope::Outside);
        q.adjacent = Some(true);
        for invalid in [0., -1., f64::NAN, f64::INFINITY] {
            q.area_m2 = Some(invalid);
            assert!(q.validate().is_err());
        }
    }
}
