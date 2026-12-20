use super::*;
use Outcome::{Failed, Met, Missing, Review as Pending};
use solar::parking::{Scope, Survey};

pub(super) fn density(
    new: bool,
    major: bool,
    public: bool,
    residence: bool,
    roof: bool,
    year: i32,
    area: Option<f64>,
) -> Option<f64> {
    if new {
        return Some(if public { 55. } else { 50. });
    }
    let area = area?;
    if public
        && (year >= 2028 && area > 2000.
            || year >= 2029 && area > 750.
            || year >= 2031 && area > 250.)
    {
        return Some(30.);
    }
    ((major || roof) && area > if residence { 1000. } else { 500. }).then_some(25.)
}

pub(super) struct Credit {
    pub regular: Option<f64>,
    pub nature: Option<f64>,
    pub bonus: Option<f64>,
}
pub(super) fn assess(
    a: &mut Assess<'_>,
    data: Option<&Survey>,
    year: Option<i32>,
    joint_permitted: bool,
    pv: Option<f64>,
    built: Option<f64>,
    density: Option<f64>,
    share: Option<f64>,
) -> Credit {
    let normal = Credit {
        regular: pv,
        nature: pv,
        bonus: pv,
    };
    let law = "Art. 4.4 d";
    let Some(q) = data else {
        if year.is_some_and(|y| y >= 2030) {
            a.doc(
                "parking-roof",
                law,
                "Neue überdachte Parkplätze am Gebäude",
                "Nuovi parcheggi coperti adiacenti all’edificio",
            );
        }
        return normal;
    };
    let m = a.cfg;
    let specific = a.specific_yield();
    let exempt = m.has("pvgis") && specific.is_some_and(|v| (0.0..800.).contains(&v));
    let tech = m.has("solar_technical");
    let r = q.calculate(year, joint_permitted, pv, built, density, exempt, tech);
    let joined = r.combined();
    a.test(
        "parking-scope",
        law,
        "Neuer überdachter Parkplatz am Gebäude",
        "Nuovo parcheggio coperto adiacente",
        format!(
            "{} · {} / {}",
            year.map(|y| y.to_string()).unwrap_or_else(|| "–".into()),
            r.scope.label(Lang::De),
            r.scope.label(Lang::It)
        ),
        match r.scope {
            Scope::Unknown => Missing,
            _ if r.joint_refused => Failed,
            _ if q.reference.trim().is_empty() => Pending,
            _ => Met,
        },
    );
    if matches!(r.scope, Scope::Separate | Scope::Joint) {
        a.test(
            "parking-partition",
            law,
            "G42 und Anlage auf dem Parkplatz",
            "G42 e impianto sul parcheggio",
            format!(
                "{} + {} = {} kWp",
                val(r.building_kw),
                val(q.kw),
                val(r.total_kw)
            ),
            if r.conflict {
                Failed
            } else if r.total_kw.is_none() {
                Missing
            } else if q.included == Some(false) && q.kw.is_some_and(|v| v > 0.) {
                Pending
            } else {
                Met
            },
        );
        if q.included == Some(true)
            && q.kw.is_some_and(|v| v > 0.)
            && a.report
                .solar
                .as_ref()
                .and_then(|b| b.layout.as_ref())
                .is_some_and(|layout| layout.fields.iter().any(|f| f.kind == solar::Kind::Pv))
        {
            a.test(
                "parking-layout",
                law,
                "Parkplatzanteil mit Dachbelegung abgleichen",
                "Confrontare la quota del parcheggio con i moduli sul tetto",
                format!("G42 · {} kWp / {} kWp", val(pv), val(q.kw)),
                Pending,
            );
        }
        if q.included == Some(false) && q.kw.is_some_and(|v| v > 0.) {
            a.doc(
                "parking-energy",
                law,
                "Zusätzliche Erzeugung außerhalb der Jahresbilanz",
                "Produzione aggiuntiva fuori dal bilancio annuo",
            );
        }
        if q.joint.is_none() && joint_permitted {
            a.test(
                "parking-joint",
                law,
                "Gemeinsame Anrechnung klären",
                "Chiarire il computo congiunto",
                "–".into(),
                Pending,
            );
        }
        a.test(
            "parking-power",
            law,
            "Leistung mit Parkplatz",
            "Potenza con parcheggio",
            format!(
                "{} m² × 50 W/m² · {} ≥ {} kWp",
                val(q.area_m2),
                val(r.installed),
                val(r.required)
            ),
            r.outcome,
        );
        if r.outcome == Outcome::Exception && !joined {
            if r.installed.is_some_and(|v| v > 19.) {
                a.limit(
                    "parking-19",
                    "Art. 4.6 b",
                    "Installierte Leistung",
                    "Potenza installata",
                    r.installed,
                    ">",
                    19.,
                    "kWp",
                );
            } else if exempt {
                a.limit(
                    "parking-yield",
                    "Art. 4.6 a",
                    "PVGIS · Standortertrag",
                    "PVGIS · resa del sito",
                    specific,
                    "<",
                    800.,
                    "kWh/kWp",
                );
                a.doc(
                    "parking-pvgis",
                    "Art. 4.6 a",
                    "Ertragsnachweis für den Parkplatz",
                    "Verifica della resa per il parcheggio",
                );
            } else if tech {
                let feasible = if r.scope == Scope::Joint {
                    q.feasible_kw
                        .zip(m.value("feasible_kw"))
                        .map(|(p, b)| p + b)
                } else {
                    q.feasible_kw
                };
                let target = feasible.zip(r.required).map(|(f, t)| f.min(t));
                a.test(
                    "parking-tech",
                    "Art. 4.5 b",
                    "Höchstmögliche Leistung am Parkplatz",
                    "Massima potenza possibile per il parcheggio",
                    format!("{} ≥ {} kWp", val(r.installed), val(target)),
                    observed(r.installed.zip(target).map(|(p, t)| p >= t)),
                );
                a.limit(
                    "parking-renewable",
                    "Art. 4.5 a",
                    "Deckung bei technischer Begrenzung",
                    "Copertura con limite tecnico",
                    share,
                    "≥",
                    65.,
                    "%",
                );
                a.doc(
                    "parking-technical",
                    "Art. 4.5 c",
                    "Technischer Bericht zum Parkplatz",
                    "Relazione tecnica per il parcheggio",
                );
            }
        }
        a.doc(
            "parking-roof",
            law,
            "Grundfläche, Anordnung und Leistungsaufteilung",
            "Superficie, disposizione e ripartizione delle potenze",
        );
    }
    let credit = Credit {
        regular: r.level(),
        nature: r.nature_kw,
        bonus: r.building_kw,
    };
    if let Some(s) = a.report.solar.as_mut() {
        s.parking = Some(r);
    }
    credit
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn areas_and_start_years_are_not_interchangeable() {
        let old = |year, m2| density(false, false, true, true, false, year, Some(m2));
        for (y, n) in [(2028, 2000.), (2029, 750.), (2031, 250.)] {
            assert_eq!(old(y, n), None);
            assert_eq!(old(y - 1, n + 0.001), None);
            assert_eq!(old(y, n + 0.001), Some(30.));
        }
        assert_eq!(density(true, true, true, true, true, 2031, None), Some(55.));
        assert_eq!(
            density(true, false, false, true, false, 2028, None),
            Some(50.)
        );
        assert_eq!(
            density(false, true, false, false, false, 2027, Some(500.)),
            None
        );
        assert_eq!(
            density(false, false, false, true, true, 2027, Some(1000.01)),
            Some(25.)
        );
        assert_eq!(
            density(false, true, true, true, false, 2028, Some(2001.)),
            Some(30.)
        );
    }
}
