//! Assignment and documentation checks for Annex A.6–A.8.
use super::*;
use crate::klimahaus::static137::adjacent::Kind;
pub(super) fn audit(a: &mut Assess<'_>, plan: &Plan, kind: usize, enabled: bool) {
    if !enabled {
        return;
    }
    let saved = a.ref_id;
    a.ref_id = "1327";
    for room in &plan.adjacent {
        let q = &room.choice;
        let n = room.room;
        let tag = format!("R{n}");
        let k = format!("neighbour-r{n}");
        let section = q.kind.section();
        let data = a
            .report
            .partitions
            .iter()
            .filter(|v| v.link.room == Some(n))
            .collect::<Vec<_>>();
        let count = data.len();
        let checked = data.iter().all(|r| r.verified);
        let state = if !q.renovation_allowed(kind) {
            Outcome::Failed
        } else if q.kind == Kind::Enclosed {
            if room.gross_m3 > 0. && q.eligible {
                Outcome::Met
            } else {
                Outcome::Failed
            }
        } else if count == 0 {
            Outcome::Review
        } else if !checked {
            Outcome::Failed
        } else if q.kind.air() || q.kind == Kind::Individual || q.kind == Kind::Occasional {
            Outcome::Review
        } else {
            Outcome::Met
        };
        let result = if q.kind == Kind::Enclosed {
            format!(
                "VB +{:.3} m³ · −{:.3} m²",
                room.gross_m3, room.excluded_gross_m2
            )
        } else if !q.renovation_allowed(kind) {
            format!("J8 = {kind} · A.6")
        } else {
            format!("{} · {count} × T-diff", room.format(Lang::De))
        };
        a.test(
            &k,
            section,
            &format!("{tag} · {}", q.kind.label(Lang::De)),
            &format!("{tag} · {}", q.kind.label(Lang::It)),
            result,
            state,
        );
        if q.kind.air() {
            a.test(
                &format!("{k}-surface"),
                section,
                &format!("{tag} · Außenluftbezug und Oberflächenwiderstände prüfen"),
                &format!("{tag} · Verificare condizioni esterne e resistenze superficiali"),
                "fi 1,00".to_string(),
                Outcome::Review,
            );
        }
        if q.kind == Kind::Occasional {
            for (id, de, it) in [
                (
                    "owner",
                    "Erklärung des Eigentümers per E-Mail an die Agentur",
                    "Dichiarazione del proprietario inviata via e-mail all’Agenzia",
                ),
                (
                    "use",
                    "Foto zur tatsächlichen Nutzung",
                    "Foto dell’uso effettivo",
                ),
                (
                    "valve",
                    "Foto des getrennten Heizkreises oder Absperrventils",
                    "Foto del circuito indipendente o della valvola di intercettazione",
                ),
            ] {
                a.doc(
                    &format!("{k}-{id}"),
                    section,
                    &format!("{tag} · {de}"),
                    &format!("{tag} · {it}"),
                );
            }
        }
        if q.kind == Kind::Individual {
            a.test(
                &format!("{k}-period"),
                section,
                &format!("{tag} · Abweichende Heizzeit und Temperaturbezug prüfen"),
                &format!("{tag} · Verificare periodo di riscaldamento e temperature"),
                format!(
                    "Ti {:.2} °C · Te {:.2} °C · {}",
                    q.temperature.unwrap_or_default(),
                    q.outside.unwrap_or_default(),
                    q.reference
                ),
                if q.reference.trim().is_empty() {
                    Outcome::Missing
                } else {
                    Outcome::Review
                },
            );
        }
    }
    a.ref_id = saved;
}
