//! National supplementary check. The South Tyrol regulation and the
//! B.1 proportions remain independent. Work from actual H/C/W services.
use super::*;
use Outcome::{Failed, Met, Missing, Review as Pending};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Location {
    #[default]
    Unknown,
    Building,
    Appurtenance,
    Ground,
}
impl Location {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Unknown => l.t("Lage offen", "Posizione da definire"),
            Self::Building => l.t("Im oder am Gebäude", "Nell’edificio o sull’edificio"),
            Self::Appurtenance => l.t("Zubehörfläche", "Pertinenza"),
            Self::Ground => l.t("Freiflächen-PV", "Fotovoltaico a terra"),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    #[default]
    Regular,
    Technical,
    Economic,
}
impl Reason {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Regular => l.t("Regelprüfung", "Verifica ordinaria"),
            Self::Technical => l.t("Technisch unmöglich", "Impossibilità tecnica"),
            Self::Economic => l.t("Nicht wirtschaftlich", "Mancata convenienza economica"),
        }
    }
}
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reference {
    pub present: Option<bool>,
    pub generator_output: Option<f64>,
    pub aux_nren: Option<f64>,
}
impl Reference {
    fn validate(&self) -> Result<()> {
        ensure!(
            [self.generator_output, self.aux_nren]
                .into_iter()
                .flatten()
                .all(|v| (0.0..=1e15).contains(&v)),
            "H/C/W · kWh"
        );
        ensure!(
            self.present != Some(false)
                || self.generator_output.unwrap_or(0.) == 0. && self.aux_nren.unwrap_or(0.) == 0.,
            "H/C/W · Dienst nicht vorhanden / Servizio assente"
        );
        Ok(())
    }
}
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Inputs {
    pub location: Location,
    pub adjacent: Option<bool>,
    pub adjoining_area: Option<f64>,
    /// Other renewable electric generators on or in the building. Ground
    /// solar is never counted via this separate field.
    pub other_kw: Option<f64>,
    pub standards: Option<bool>,
    pub mounting: Option<bool>,
    pub source: String,
    pub reason: Reason,
    pub options: Option<bool>,
    pub report_required: Option<bool>,
    pub reference: BTreeMap<Service, Reference>,
    pub reference_source: String,
}
impl Inputs {
    pub fn validate(&self) -> Result<()> {
        for s in [&self.source, &self.reference_source] {
            ensure!(
                s.chars().count() <= 500 && !s.chars().any(char::is_control),
                "FER · Quelle / Fonte"
            );
        }
        ensure!(
            self.adjoining_area.is_none_or(|x| x > 0. && x <= 1e10)
                && self.other_kw.is_none_or(|x| (0.0..=1e9).contains(&x)),
            "FER · m² / kW"
        );
        ensure!(
            self.location == Location::Appurtenance
                || self.adjoining_area.is_none() && self.adjacent.is_none(),
            "FER · Zubehörfläche / Pertinenza"
        );
        for (s, r) in &self.reference {
            ensure!(THERMAL.contains(s), "FER · H/C/W");
            r.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Point {
    pub service: Service,
    pub present: Option<bool>,
    pub efficiency: f64,
    pub project: Option<f64>,
    pub input: Option<f64>,
    pub aux: Option<f64>,
    pub reference: Option<f64>,
    pub conflict: bool,
}
impl Point {
    fn value(service: Service, r: &Reference, energy: Option<Energy>) -> Self {
        let efficiency = if service == Service::Heating {
            1.54
        } else {
            1.28
        };
        let project = energy.map(|v| v.nonrenewable);
        let conflict = r.present == Some(false) && energy.is_some_and(|v| v.total() > 1e-8);
        let reference = match r.present {
            Some(false) if !conflict => Some(0.),
            Some(true) => r
                .generator_output
                .zip(r.aux_nren)
                .map(|(heat, aux)| heat / efficiency + aux),
            _ => None,
        };
        Self {
            service,
            present: r.present,
            efficiency,
            project,
            input: r.generator_output,
            aux: r.aux_nren,
            reference,
            conflict,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Comparison {
    pub services: Vec<Point>,
    pub net_area: Option<f64>,
    pub project: Option<f64>,
    pub reference: Option<f64>,
    pub project_index: Option<f64>,
    pub reference_index: Option<f64>,
    pub difference: Option<f64>,
    pub outcome: Outcome,
}
impl Comparison {
    fn assess(
        q: &Survey,
        site: Option<&Station>,
        d: &Inputs,
        net_area: Option<f64>,
        confirmed: bool,
    ) -> Self {
        let services = THERMAL
            .into_iter()
            .map(|s| {
                let r = d.reference.get(&s).cloned().unwrap_or_default();
                Point::value(s, &r, q.service(site, s).map(|v| v.0))
            })
            .collect::<Vec<_>>();
        let net_area = net_area.filter(|v| *v > 0.);
        let project: Option<f64> = services.iter().map(|v| v.project).sum();
        let reference: Option<f64> = services.iter().map(|v| v.reference).sum();
        let difference = project.zip(reference).map(|(p, r)| r - p);
        let ep = |v: Option<f64>| v.zip(net_area).map(|(k, a)| k / a);
        let outcome = if services.iter().any(|v| v.conflict) {
            Failed
        } else if difference.is_none()
            || net_area.is_none()
            || !services.iter().any(|v| v.present == Some(true))
        {
            Missing
        } else if difference.is_some_and(|x| x <= 0.) {
            Failed
        } else if !confirmed
            || !q.confirmed
            || q.reference.trim().is_empty()
            || d.reference_source.trim().is_empty()
        {
            Pending
        } else {
            Met
        };
        Self {
            services,
            net_area,
            project,
            reference,
            project_index: ep(project),
            reference_index: ep(reference),
            difference,
            outcome,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Electrical {
    pub details: Inputs,
    pub current: bool,
    pub new_build: Option<bool>,
    pub public: bool,
    pub footprint: Option<f64>,
    pub density: Option<f64>,
    pub required: Option<f64>,
    pub pv: Option<f64>,
    pub credited: Option<f64>,
    pub available: Option<f64>,
    pub deficit: Option<f64>,
    pub numeric: Outcome,
    pub perimeter: Outcome,
    pub standard: Outcome,
    pub installation: Outcome,
    pub outcome: Outcome,
    pub comparison: Option<Comparison>,
}

fn installation(data: &Inputs, s: Option<&solar::Balance>) -> Outcome {
    let Some(s) = s else { return Missing };
    if !s.thermal && !s.pv {
        return Pending;
    }
    let mut missing = false;
    for (enabled, kind) in [(s.pv, solar::Kind::Pv), (s.thermal, solar::Kind::Thermal)] {
        if !enabled || kind == solar::Kind::Pv && data.location == Location::Ground {
            continue;
        }
        let mut found = false;
        for f in s
            .layout
            .iter()
            .flat_map(|v| &v.fields)
            .filter(|v| v.kind == kind)
        {
            if f.installation == Failed {
                return Failed;
            }
            if f.installation != Met || !s.confirmed {
                missing = true;
            }
            found = true;
        }
        if !found {
            missing = true;
        }
    }
    if data.mounting == Some(false) {
        Failed
    } else if missing {
        observed(data.mounting)
    } else {
        Met
    }
}
impl Inputs {
    fn site(&self, area: Option<f64>, pv: Option<f64>) -> (Outcome, Option<f64>) {
        if pv == Some(0.) {
            return (Met, Some(0.));
        }
        let outcome = match self.location {
            Location::Unknown => Missing,
            Location::Ground => Failed,
            Location::Building => Met,
            Location::Appurtenance => match (self.adjacent, self.adjoining_area, area) {
                (Some(false), _, _) => Failed,
                (_, Some(s), Some(a)) if s > 3. * a => Failed,
                (Some(true), Some(_), Some(_)) => Met,
                _ => Missing,
            },
        };
        (
            outcome,
            match outcome {
                Met => pv,
                Failed => Some(0.),
                _ => None,
            },
        )
    }
    fn calculate(
        &self,
        m: &Audit,
        kind: Option<u8>,
        summary: &Summary,
        solar: Option<&solar::Balance>,
        area: Option<f64>,
        pv: Option<f64>,
        net: Option<f64>,
    ) -> Electrical {
        let profile = m.legal.intervention;
        let new_build = match profile {
            Intervention::New => Some(true),
            Intervention::First | Intervention::Second | Intervention::Plant => Some(false),
            _ => None,
        };
        // Keep applicability a declared project decision. No automatic
        // extension of the province's cross reference to B.1.
        let current =
            rules::current(m) && rules::selected(m, kind) && new_build.is_some() && summary.tyrol;
        let public = summary.public;
        let footprint = area.filter(|v| *v > 0.);
        let density = new_build.map(|new| match (new, public) {
            (true, false) => 50.,
            (true, true) => 55.,
            (false, false) => 25.,
            (false, true) => 27.5,
        });
        let required = footprint.zip(density).map(|(x, n)| x * n / 1000.);
        let (perimeter, credited) = self.site(footprint, pv);
        let available = credited.map(|v| v + self.other_kw.unwrap_or(0.));
        let deficit = required.zip(available).map(|(r, p)| (r - p).max(0.));
        let numeric = observed(deficit.map(|s| s == 0.));
        let standard = observed(self.standards);
        let installation = installation(self, solar);
        let outcome = if !current {
            Pending
        } else if [numeric, standard, installation].contains(&Failed) {
            Failed
        } else if perimeter == Failed {
            // Excluded PV contributes zero. Check the separate proof of any other plant.
            Pending
        } else if [numeric, perimeter, standard, installation].contains(&Missing) {
            Missing
        } else if self.source.trim().is_empty() || installation == Pending {
            Pending
        } else {
            Met
        };
        let comparison = (self.reason != Reason::Regular
            && matches!(profile, Intervention::New | Intervention::First))
        .then(|| {
            Comparison::assess(
                &m.renewables,
                summary.site.as_ref(),
                self,
                net,
                current && summary.issues.iter().all(|issue| issue == "program"),
            )
        });
        Electrical {
            details: self.clone(),
            current,
            new_build,
            public,
            footprint,
            density,
            required,
            pv,
            credited,
            available,
            deficit,
            numeric,
            perimeter,
            standard,
            installation,
            outcome,
            comparison,
        }
    }
}

impl Electrical {
    pub fn rows(&self, l: Lang) -> Vec<(&'static str, &'static str, Option<f64>)> {
        vec![
            (
                l.t("Grundfläche ohne Zubehör", "Superficie senza pertinenze"),
                "m²",
                self.footprint,
            ),
            (
                l.t(
                    "Vorgabe einschließlich öffentlichem Zuschlag",
                    "Requisito incluso aumento pubblico",
                ),
                "W/m²",
                self.density,
            ),
            (
                l.t("Erforderliche Leistung", "Potenza richiesta"),
                "kW",
                self.required,
            ),
            ("PV · G42", "kWp", self.pv),
            (
                l.t("Angrenzende Fläche", "Area confinante"),
                "m²",
                self.details.adjoining_area,
            ),
            (
                l.t(
                    "Höchstens dreifache Grundfläche",
                    "Al massimo tre volte l’impronta",
                ),
                "m²",
                self.footprint.map(|a| 3. * a),
            ),
            (
                l.t("PV nach Lageprüfung", "FV dopo verifica posizione"),
                "kWp",
                self.credited,
            ),
            (
                l.t(
                    "Weitere erneuerbare Stromerzeugung",
                    "Altra generazione elettrica rinnovabile",
                ),
                "kW",
                self.details.other_kw,
            ),
            (
                l.t("Angesetzte Leistung", "Potenza considerata"),
                "kW",
                self.available,
            ),
            (
                l.t("Fehlende Leistung", "Potenza mancante"),
                "kW",
                self.deficit,
            ),
        ]
    }
    pub fn checks(&self, l: Lang) -> [(&'static str, Outcome); 5] {
        [
            (
                l.t(
                    "B.3, B.5   Elektrische Leistung",
                    "B.3, B.5   Potenza elettrica",
                ),
                self.numeric,
            ),
            (
                l.t(
                    "C.1   Technische Anforderungen",
                    "C.1   Specifiche tecniche",
                ),
                self.standard,
            ),
            (
                l.t("C.2   Lage der PV-Anlage", "C.2   Posizione impianto FV"),
                self.perimeter,
            ),
            (
                l.t("C.3   Montage am Dach", "C.3   Montaggio sul tetto"),
                self.installation,
            ),
            (
                l.t(
                    "Stand der Zusatzprüfung",
                    "Esito della verifica integrativa",
                ),
                self.outcome,
            ),
        ]
    }
}

pub(in crate::klimahaus::static137::review) fn audit(
    a: &mut Assess<'_>,
    area: Option<f64>,
    pv: Option<f64>,
    net: Option<f64>,
) {
    let Some(q) = a.cfg.renewables.electrical.as_ref() else {
        return;
    };
    let Some(summary) = a.report.renewables.as_ref() else {
        return;
    };
    let r = q.calculate(
        a.cfg,
        a.report.intervention_kind,
        summary,
        a.report.solar.as_ref(),
        area,
        pv,
        net,
    );
    let prev = a.ref_id;
    a.ref_id = "fer";
    a.test(
        "electric-scope",
        "All. III A–E",
        "Zusatzprüfung und zeitliche Anwendbarkeit",
        "Verifica integrativa e applicabilità temporale",
        a.cfg.legal.application.clone(),
        if r.current { Pending } else { Missing },
    );
    if r.current {
        for (k, key) in [
            "electric-capacity",
            "electric-standard",
            "electric-location",
            "electric-mounting",
            "electric-result",
        ]
        .into_iter()
        .enumerate()
        {
            let (de, status) = r.checks(Lang::De)[k];
            let (it, _) = r.checks(Lang::It)[k];
            let what = match k {
                0 => format!(
                    "{} ≥ {} kW   ({} W/m²)",
                    val(r.available),
                    val(r.required),
                    val(r.density)
                ),
                1 => q.source.clone(),
                2 => format!(
                    "{} / {}",
                    q.location.label(Lang::De),
                    q.location.label(Lang::It)
                ),
                3 => "C.3".into(),
                _ => format!(
                    "{} / {}",
                    q.reason.label(Lang::De),
                    q.reason.label(Lang::It)
                ),
            };
            a.test(
                key,
                [
                    "All. III B.3, B.5",
                    "All. III C.1",
                    "All. III C.2",
                    "All. III C.3",
                    "All. III B–C",
                ][k],
                de,
                it,
                what,
                status,
            );
        }
        a.doc(
            "electric-source",
            "All. III C.1–3",
            "Anlagenstandort, Leistung und Montage",
            "Ubicazione, potenza e montaggio",
        );
        if q.reason != Reason::Regular {
            a.test(
                "electric-options",
                "All. III D.1",
                "Alle verfügbaren Technologien untersucht",
                "Esame di tutte le tecnologie disponibili",
                format!(
                    "{} / {}",
                    q.reason.label(Lang::De),
                    q.reason.label(Lang::It)
                ),
                observed(q.options),
            );
            if let Some(c) = &r.comparison {
                a.test(
                    "electric-nren",
                    "All. III D.2–3",
                    "Nicht erneuerbare Primärenergie H+C+W",
                    "Energia primaria non rinnovabile H+C+W",
                    format!(
                        "{} < {} kWh/m²a",
                        val(c.project_index),
                        val(c.reference_index)
                    ),
                    c.outcome,
                );
                a.doc(
                    "electric-ref",
                    "All. III D.3",
                    "Referenzgebäude, Nutzungsgrade und Hilfsenergie",
                    "Edificio di riferimento, rendimenti e ausiliari",
                );
            }
            a.doc(
                "electric-options-doc",
                "All. III D.1",
                "Begründung je technischer Variante",
                "Motivazione per ogni opzione tecnologica",
            );
        }
        match q.report_required {
            Some(false) if q.reason != Reason::Regular => a.doc(
                "electric-municipality",
                "All. III D.1",
                "Mitteilung an die Gemeinde, falls kein Bericht geschuldet ist",
                "Comunicazione al Comune se la relazione non è dovuta",
            ),
            None | Some(false) => a.test(
                "electric-report-check",
                "All. III E.1",
                "Berichtspflicht und Verfahren klären",
                "Chiarire obbligo di relazione e procedura",
                "Art. 8 · D.Lgs. 192/2005".into(),
                Pending,
            ),
            Some(true) => {
                a.doc(
                    "electric-report",
                    "All. III E.1–2",
                    "Technischer Bericht für die Gemeinde",
                    "Relazione tecnica per il Comune",
                );
                a.doc(
                    "electric-copy",
                    "All. III E.1",
                    "Nachweis der Übermittlung an den GSE",
                    "Riscontro di trasmissione al GSE",
                );
            }
        }
    }
    a.ref_id = prev;
    if let Some(s) = a.report.renewables.as_mut() {
        s.electrical = Some(r);
    }
}
#[cfg(test)]
mod tests {
    use super::super::tests::{report, summary};
    use super::*;

    fn prep() -> Inputs {
        let mut q = Inputs {
            standards: Some(true),
            location: Location::Building,
            source: "DEMO".into(),
            reason: Reason::Technical,
            reference_source: "DEMO".into(),
            ..Default::default()
        };
        for (service, input) in THERMAL.into_iter().zip([462., 64., 44.8]) {
            q.reference.insert(
                service,
                Reference {
                    present: Some(true),
                    generator_output: Some(input),
                    aux_nren: Some(0.),
                },
            );
        }
        q
    }
    #[test]
    fn location_filters_ground_only_and_checks_the_threefold_limit() {
        let mut p = prep();
        p.location = Location::Ground;
        assert_eq!(p.site(Some(100.), Some(7.)), (Failed, Some(0.)));
        p.location = Location::Appurtenance;
        assert_eq!(p.site(Some(100.), Some(7.)), (Missing, None));
        p.adjacent = Some(true);
        p.adjoining_area = Some(300.);
        assert_eq!(p.site(Some(100.), Some(7.)), (Met, Some(7.)));
        p.adjoining_area = Some(300.0001);
        assert_eq!(p.site(Some(100.), Some(7.)), (Failed, Some(0.)));
        p.adjoining_area = Some(1.);
        p.adjacent = Some(false);
        assert_eq!(p.site(Some(100.), Some(7.)), (Failed, Some(0.)));
        p.location = Location::Building;
        assert!(p.validate().is_err());
    }
    #[test]
    fn electric_densities_and_profile_dates_do_not_use_a_rounded_cell() {
        let mut a = report();
        let mut q = prep();
        let mut r = summary();
        for (profile, kind, rate) in [
            (Intervention::New, 1, 50.),
            (Intervention::First, 8, 25.),
            (Intervention::Second, 3, 25.),
            (Intervention::Plant, 4, 25.),
        ] {
            a.legal.intervention = profile;
            for public in [false, true] {
                r.public = public;
                let goal = rate * if public { 1.1 } else { 1. };
                let d = q.calculate(
                    &a,
                    Some(kind),
                    &r,
                    None,
                    Some(100.),
                    Some(goal / 10. - 0.0001),
                    Some(80.),
                );
                assert!((d.density.unwrap() - goal).abs() < 1e-10);
                assert_eq!(d.numeric, Failed);
                assert!(d.current);
                assert_eq!(
                    d.comparison.is_some(),
                    matches!(profile, Intervention::New | Intervention::First)
                );
            }
        }
        q.location = Location::Ground;
        q.other_kw = Some(6.);
        let independent = q.calculate(&a, Some(4), &r, None, Some(100.), Some(5.), Some(80.));
        assert_eq!(independent.numeric, Met);
        assert!(independent.current && independent.outcome == Pending);
        a.facts.remove("fer_current");
        let d = q.calculate(&a, Some(4), &r, None, Some(100.), Some(5.), Some(80.));
        assert_eq!(d.credited, Some(0.));
        assert_eq!(d.available, Some(6.));
        assert_eq!(d.perimeter, Failed);
        assert!(!d.current && d.outcome == Pending);
    }
    #[test]
    fn d3_uses_only_present_services_and_no_second_primary_factor() {
        let mut a = report();
        let mut d = prep();
        let ep = |q: &Survey, d: &Inputs| Comparison::assess(q, None, d, Some(50.), true);
        let c = ep(&a.renewables, &d);
        assert_eq!(c.project, Some(385.));
        assert_eq!(c.reference, Some(385.));
        assert_eq!(c.outcome, Failed);
        d.reference.get_mut(&Service::Water).unwrap().aux_nren = Some(0.001);
        let c = ep(&a.renewables, &d);
        assert_eq!(c.outcome, Met);
        assert!((c.reference_index.unwrap() - 7.70002).abs() < 1e-10);
        a.renewables.confirmed = false;
        assert_eq!(ep(&a.renewables, &d).outcome, Pending);
        a.renewables.confirmed = true;
        let cool = d.reference.get_mut(&Service::Cooling).unwrap();
        *cool = Reference {
            present: Some(false),
            ..Default::default()
        };
        assert_eq!(ep(&a.renewables, &d).outcome, Failed);
        let item = a.renewables.declared.get_mut(&Service::Cooling).unwrap();
        item.nonrenewable = 0.;
        item.renewable = 0.;
        assert_eq!(ep(&a.renewables, &d).outcome, Met);
        d.reference.get_mut(&Service::Heating).unwrap().aux_nren = None;
        assert_eq!(ep(&a.renewables, &d).outcome, Missing);
        d.reference.insert(Service::Lighting, Reference::default());
        assert!(d.validate().is_err());
    }
}
