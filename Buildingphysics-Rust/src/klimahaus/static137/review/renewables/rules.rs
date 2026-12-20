use super::*;
use Outcome::{Exception, Failed, Met, Missing, Review as Pending};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Water,
    Thermal,
    HeatingCooling,
    Whole,
}
impl Basis {
    pub fn code(self) -> &'static str {
        match self {
            Self::Water => "W",
            Self::Thermal => "H+C+W",
            Self::HeatingCooling => "H+C",
            Self::Whole => "H+C+W+L+A",
        }
    }
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Water => l.t("Warmwasser", "ACS"),
            Self::Thermal => l.t(
                "Heizung, Kühlung und Warmwasser",
                "Riscaldamento, raffrescamento e ACS",
            ),
            Self::HeatingCooling => l.t("Heizung und Kühlung", "Riscaldamento e raffrescamento"),
            Self::Whole => l.t("Gesamtgebäude", "Intero edificio"),
        }
    }
    fn group(self) -> &'static [Service] {
        match self {
            Self::Water => &[Service::Water],
            Self::Thermal => &THERMAL,
            Self::HeatingCooling => &THERMAL[..2],
            Self::Whole => &ALL,
        }
    }
    fn legacy(self) -> &'static str {
        match self {
            Self::Water => "fer_dhw",
            Self::Thermal => "fer_total",
            Self::HeatingCooling => "fer_hc",
            Self::Whole => "",
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Water => "national-dhw",
            Self::Thermal => "national-all",
            Self::HeatingCooling => "national-hc",
            Self::Whole => "",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Requirement {
    pub minimum: f64,
    pub value: Option<f64>,
    pub state: Outcome,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Quota {
    pub basis: Basis,
    pub direct: Option<Energy>,
    pub adjusted: Option<Energy>,
    pub eligible: Option<f64>,
    pub calculated: Option<f64>,
    pub manual: Option<f64>,
    pub requirement: Option<Requirement>,
    pub program: Option<f64>,
    pub program_minimum: Option<f64>,
}
impl Survey {
    pub fn service(&self, site: Option<&Station>, service: Service) -> Option<(Energy, f64)> {
        let (energy, deduction) = match self.method {
            Method::Preview => return None,
            Method::Report => (*self.declared.get(&service)?, 0.),
            Method::Model => {
                let s = site.filter(|s| s.verified)?;
                let aux = s.flow(Service::Auxiliary)?;
                let fraction = self.fraction(s, service)?;
                let energy = s.direct(service)?.plus(aux.primary.scale(fraction));
                let grid = s.flow(service)?.grid() + fraction * aux.grid();
                let passive = if service == Service::Heating {
                    s.recovery.passive
                } else {
                    0.
                };
                let deduction = (if grid == 0. || self.grid? { 0. } else { grid })
                    + (if passive == 0. || self.passive? {
                        0.
                    } else {
                        passive
                    });
                (energy, deduction)
            }
        };
        let eligible =
            energy.renewable - deduction - self.exclude.get(&service).copied().unwrap_or_default();
        if !energy.valid() || eligible < -1e-8 || eligible > energy.renewable + 1e-8 {
            return None;
        }
        Some((energy, eligible.clamp(0., energy.renewable)))
    }
    fn group(&self, site: Option<&Station>, basis: Basis) -> Option<(Energy, f64)> {
        if basis == Basis::Whole {
            return None;
        }
        basis
            .group()
            .iter()
            .try_fold((Energy::default(), 0.), |(e, sum), &s| {
                let (energy, eligible) = self.service(site, s)?;
                Some((e.plus(energy), sum + eligible))
            })
    }
}
pub(super) fn selected(m: &Audit, kind: Option<u8>) -> bool {
    let scope = m.legal.intervention;
    if matches!(kind, Some(2 | 7)) {
        return scope != Intervention::Unspecified;
    }
    let new = matches!(kind, Some(1 | 6));
    scope != Intervention::Unspecified && new == (scope == Intervention::New)
}
pub(super) fn current(m: &Audit) -> bool {
    m.has("fer_current")
        && m.legal
            .date()
            .is_some_and(|d| d >= chrono::NaiveDate::from_ymd_opt(2026, 2, 4).unwrap())
}
fn value_state(q: Option<f64>, limit: f64) -> Outcome {
    match q {
        Some(v) if v >= limit => Met,
        Some(_) => Failed,
        None => Missing,
    }
}
impl Summary {
    pub fn issue_text(id: &str, l: Lang) -> &'static str {
        match id {
            "mixed" => l.t(
                "Prozentangaben und Energiebilanz gleichzeitig erfasst",
                "Percentuali e bilancio energetico inseriti insieme",
            ),
            "date" => l.t(
                "Antragsdatum und anwendbare Fassung bestätigen",
                "Confermare data della domanda e testo applicabile",
            ),
            "classification" => l.t(
                "Einstufung mit dem Eingriff abgleichen",
                "Confrontare la classificazione con l’intervento",
            ),
            "report" => l.t(
                "Dienstebilanz, Anrechenbarkeit und Quelle bestätigen",
                "Confermare bilancio, ammissibilità e fonte",
            ),
            "water" => l.t("Warmwasserbilanz prüfen", "Verificare il bilancio ACS"),
            "auxiliary" => l.t(
                "Anteile, Netzstrom und Rückgewinnung zuordnen",
                "Attribuire quote, rete e recuperi",
            ),
            "program" => l.t(
                "Bezugsgrößen und Grenzen in 1.3.7 gesondert prüfen",
                "Verificare separatamente basi e limiti nella versione 1.3.7",
            ),
            "joule" => l.t(
                "Stromdirektheizung und Effizienzklasse prüfen",
                "Verificare effetto Joule e classe energetica",
            ),
            "external" => l.t(
                "Klimastandort außerhalb der Südtiroler Einreichprüfung",
                "Località fuori dalla verifica per l’Alto Adige",
            ),
            _ => l.t("Energiebilanz prüfen", "Verificare il bilancio energetico"),
        }
    }
    pub fn quota(&self, basis: Basis) -> Option<&Quota> {
        self.quotas.iter().find(|q| q.basis == basis)
    }
}
pub(super) fn evaluate(r: &mut Summary, m: &Audit, kind: Option<u8>) {
    let q = &m.renewables;
    let profile = m.legal.intervention;
    let limits = law::national_limits(profile, r.public);
    let site = r.site.as_ref();
    let declared = q.method != Method::Preview;
    let mixed = declared
        && ["fer_total", "fer_dhw", "fer_hc"]
            .iter()
            .any(|k| m.value(k).is_some());
    let conflict = !selected(m, kind) || r.suggestion.is_some_and(|p| p != profile);
    let proof = q.confirmed && !q.reference.trim().is_empty();
    let joule = match q.joule {
        Some(false) => Some(true),
        Some(true) => q.class_b,
        None => None,
    };
    let mut ok = true;
    if !r.tyrol {
        r.issues.push("external".into());
        ok = false
    }
    if !current(m) {
        r.issues.push("date".into());
        ok = false
    }
    if conflict && limits.is_some() {
        r.issues.push("classification".into());
        ok = false
    }
    if mixed {
        r.issues.push("mixed".into());
        ok = false
    }
    if declared && !proof {
        r.issues.push("report".into());
        ok = false
    }
    if declared && joule != Some(true) {
        r.issues.push("joule".into());
        ok = false
    }
    if q.method == Method::Model && !r.consistent() {
        r.issues.push("water".into());
        ok = false
    }
    if q.method == Method::Model && THERMAL.into_iter().any(|s| q.service(site, s).is_none()) {
        r.issues.push("auxiliary".into());
        ok = false
    }
    for basis in [
        Basis::Water,
        Basis::Thermal,
        Basis::HeatingCooling,
        Basis::Whole,
    ] {
        let direct = if basis == Basis::Water {
            r.water
        } else if basis == Basis::Whole {
            site.map(|s| s.primary)
        } else {
            site.and_then(|s| {
                basis
                    .group()
                    .iter()
                    .try_fold(Energy::default(), |acc, &service| {
                        Some(acc.plus(s.direct(service)?))
                    })
            })
        };
        let group = q.group(site, basis);
        let adjusted = group.map(|x| x.0);
        let eligible = group.map(|x| x.1);
        let calculated = group.and_then(|(e, n)| percent(n, e.total()));
        let manual = m.value(basis.legacy());
        let limit = match (limits, basis) {
            (Some((Some(v), _)), Basis::Water) => Some(v),
            (Some((Some(_), v)), Basis::Thermal) | (Some((None, v)), Basis::HeatingCooling) => {
                Some(v)
            }
            _ => None,
        };
        let requirement = limit.map(|minimum| {
            let value = if declared { calculated } else { manual };
            let state = if !ok {
                Pending
            } else {
                value_state(value, minimum)
            };
            Requirement {
                minimum,
                value,
                state,
            }
        });
        // The template headings refer to heating/cooling and ACS. Neither
        // J39 nor T29 is the national combined H+C+W quantity.
        let program = match basis {
            Basis::Water => r.value("J36"),
            Basis::Whole => r.value("J39"),
            _ => None,
        }
        .map(|x| 100. * x);
        let program_minimum = match basis {
            Basis::Water => r.value("U29"),
            Basis::HeatingCooling => r.value("T29"),
            _ => None,
        }
        .map(|x| 100. * x);
        r.quotas.push(Quota {
            basis,
            direct,
            adjusted,
            eligible,
            calculated,
            manual,
            requirement,
            program,
            program_minimum,
        });
    }
    if let Some((w, h)) = limits {
        if w.is_some()
            || r.value("T29").is_some_and(|x| (100. * x - h).abs() > 1e-7)
            || r.value("U29")
                .is_some_and(|x| (100. * x - w.unwrap_or_default()).abs() > 1e-7)
        {
            r.issues.push("program".into())
        }
    }
}
fn exemption(a: &mut Assess<'_>) -> bool {
    if !a.cfg.has("fer_network") {
        return false;
    }
    let q = &a.cfg.renewables;
    let connected = a.report.district.as_ref().is_some_and(|s| {
        s.potential(false)
            && s.assigned
                .as_ref()
                .is_some_and(|v| v.connected == Some(true) && !v.reference.trim().is_empty())
    });
    let heating = connected && q.full_heat == Some(true);
    let cooling = q.full_cooling == Some(true) && !q.cooling_reference.trim().is_empty();
    a.test(
        "national-coverage",
        "All. III B.4",
        "Netz, Effizienz und volle Deckung je Dienst",
        "Rete, efficienza e copertura integrale per servizio",
        format!(
            "H {} · C {}",
            if heating { "✓" } else { "–" },
            if cooling { "?" } else { "–" }
        ),
        if heating {
            Exception
        } else if cooling {
            Pending
        } else {
            Missing
        },
    );
    a.doc(
        "national-network",
        "All. III B.4",
        "Netzbetreiber, Effizienz und vollständige Deckung",
        "Gestore, efficienza e copertura integrale",
    );
    // No independently verified district cooling catalogue is available.
    // A declaration alone cannot remove the numerical checks.
    heating
}
pub(in super::super) fn national(a: &mut Assess<'_>) {
    let m = a.cfg;
    let q = &m.renewables;
    let kind = a.report.intervention_kind;
    let prev = a.ref_id;
    a.ref_id = "province";
    a.test(
        "national-scope",
        "Art. 4.3 d, 4.7",
        "Aufgehobene Vorgaben · staatliche Prüfung",
        "Prescrizioni annullate · verifica nazionale",
        "23/2026 · 30/2026".to_owned(),
        Pending,
    );
    let profile = m.legal.intervention;
    if q.renovation != Renovation::default() {
        a.ref_id = "281025";
        let suggested = q.renovation.proposed();
        let state = match suggested {
            Some(x) if x == profile => Met,
            Some(_) => Pending,
            None => Missing,
        };
        a.test(
            "national-classification",
            "1.4.1",
            "Sanierungsstufe nach Hüllfläche und Anlagen",
            "Livello di ristrutturazione per involucro e impianti",
            format!(
                "{} % · {}",
                val(q.renovation.ratio()),
                suggested
                    .map(|s| s.label(Lang::De).to_owned() + " / " + s.label(Lang::It))
                    .unwrap_or_else(|| "–".into())
            ),
            state,
        );
    }
    a.ref_id = "fer";
    let section = "All. III A, B.1";
    if !current(m) {
        a.test(
            "national-date",
            section,
            "Antragsdatum und Geltung der Fassung 2026",
            "Data di richiesta e applicazione del testo 2026",
            m.legal.application.clone(),
            if m.legal.date().is_none() {
                Missing
            } else {
                Pending
            },
        );
    } else if !selected(m, kind) {
        a.test(
            "national-profile",
            section,
            "Eingriffsart nach staatlicher Regelung prüfen",
            "Verificare il tipo d’intervento nazionale",
            "D.Lgs. 199/2021".into(),
            if profile == Intervention::Unspecified {
                Missing
            } else {
                Pending
            },
        );
    } else if profile == Intervention::Other {
        a.test(
            "national-other",
            section,
            "Anwendbarkeit klären",
            "Verificare applicabilità",
            "–".into(),
            Pending,
        );
    } else {
        let requested = exemption(a);
        let Some(report) = a.report.renewables.as_ref() else {
            a.ref_id = prev;
            return;
        };
        let quotas = report.quotas.clone();
        let issues = report.issues.clone();
        let mismatch = match (kind, profile, report.program_plant) {
            (Some(8), Intervention::First, Some(true))
            | (Some(3 | 8), Intervention::Second, _)
            | (Some(4 | 5), Intervention::Plant, Some(true))
            | (Some(1 | 6), Intervention::New, _) => false,
            _ => true,
        };
        if mismatch {
            a.test(
                "national-intervention",
                "All. III A",
                "Eingriff und Anlagenerneuerung in der Vorlage prüfen",
                "Verificare intervento e rinnovo impianti nel modello",
                "J8 · I8".into(),
                Pending,
            );
        }
        if issues.iter().any(|k| k == "program") {
            a.test(
                "national-program",
                "All. III B.1, B.5",
                "Bezugsgrößen und Schwellen separat mit 1.3.7 vergleichen",
                "Confrontare separatamente basi e soglie con 1.3.7",
                "CO2!T29 · U29".into(),
                Pending,
            )
        }
        if issues.iter().any(|k| k == "mixed") {
            a.test(
                "national-mixed",
                section,
                "Manuelle Quoten und Energiebilanz gleichzeitig erfasst",
                "Percentuali e bilancio energetico inseriti insieme",
                "H · C · W".into(),
                Pending,
            )
        }
        for entry in quotas {
            let Some(req) = entry.requirement else {
                continue;
            };
            let b = entry.basis;
            let state = if requested {
                Exception
            } else if mismatch && req.state == Met {
                Pending
            } else {
                req.state
            };
            if let Some(q) = a
                .report
                .renewables
                .as_mut()
                .and_then(|r| r.quotas.iter_mut().find(|q| q.basis == b))
                .and_then(|q| q.requirement.as_mut())
            {
                q.state = state;
            }
            a.test(
                b.id(),
                section,
                b.label(Lang::De),
                b.label(Lang::It),
                format!(
                    "{} · {} % / ≥ {} %",
                    b.code(),
                    req.value
                        .map(|x| format!("{x:.6}"))
                        .unwrap_or_else(|| "–".into()),
                    num(req.minimum)
                ),
                state,
            );
        }
        if !requested {
            let state = match (q.joule, q.class_b) {
                (Some(false), _) => Met,
                (Some(true), Some(true)) => Exception,
                (Some(true), Some(false)) => Failed,
                _ => Missing,
            };
            a.test(
                "national-joule",
                "All. III B.2",
                "Stromerzeugung für direkte Widerstandswärme · Klasse B oder besser prüfen",
                "Produzione elettrica per effetto Joule · verificare classe B o superiore",
                "B.2".into(),
                state,
            );
            if state == Exception {
                a.doc(
                    "national-joule-proof",
                    "All. III B.2",
                    "Energieklasse jeder betroffenen Einheit",
                    "Classe energetica di ogni unità interessata",
                );
            }
            a.doc(
                "national-proof",
                "All. III B.1–2, 5",
                "Bilanz nach Energiedienst und Energieträger",
                "Bilancio per servizio e vettore energetico",
            );
        }
    }
    a.ref_id = prev;
}
