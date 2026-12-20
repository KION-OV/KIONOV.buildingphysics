use super::*;
use Outcome::{Failed, Met, Missing, Review as Pending};
pub(super) fn audit(a: &mut Assess<'_>) {
    let prev = a.ref_id;
    a.ref_id = "1365";
    if let Some(q) = a.report.district.clone() {
        if let Some(s) = &q.assigned {
            let r = &s.network;
            a.test(
                "district-source",
                district::catalogue::VERSION,
                "Netz mit Originaltabelle abgeglichen",
                "Rete confrontata con l’elenco originale",
                r.location(),
                q.source,
            );
            a.test(
                "district-site",
                "D",
                "Versorgte Gemeinde und Klimastandort",
                "Comune servito e località climatica",
                format!("{} · {}", r.town, q.climate),
                q.site,
            );
            let sum = r.sum();
            let text = match r.total {
                Some(total) => format!(
                    "{} + {} = {sum:.3} · M{} = {total:.3}",
                    r.nren, r.ren, r.row
                ),
                None => format!("{} + {} = {sum:.3} · DM 28.10.2025", r.nren, r.ren),
            };
            a.test(
                "district-total",
                &r.primary_cells(),
                "Primärenergiefaktoren und Gesamtwert",
                "Fattori di energia primaria e totale",
                text,
                if r.consistent() { Met } else { Failed },
            );
            a.test(
                "district-connected",
                "B–D",
                "Netzanschluss projektspezifisch bestätigt",
                "Allacciamento confermato per il progetto",
                s.reference.clone(),
                match s.connected {
                    Some(true) if !s.reference.trim().is_empty() => Met,
                    Some(false) => Failed,
                    _ => Missing,
                },
            );
        } else {
            a.test(
                "district-manual",
                "J189:K189 · J190",
                "Manuelle Werte mit dem Versorger prüfen",
                "Verificare i valori manuali con il gestore",
                q.climate.clone(),
                Pending,
            );
        }
        let ok = q.rows.len() == 4 && q.rows.iter().all(|b| b.verified);
        let x = |col| {
            q.sum(col)
                .map(|v| Lang::De.num(v, 2))
                .unwrap_or_else(|| "–".into())
        };
        a.test(
            "district-balance",
            "P–X",
            "Fernwärme, Primärenergie und Emissionen",
            "Teleriscaldamento, energia primaria ed emissioni",
            format!("{} kWh/a · {} kWh/a · {} kg CO₂e/a", x('P'), x('U'), x('X')),
            if ok { Met } else { Failed },
        );
        a.test(
            "district-power",
            "J188",
            "Thermische Nennleistung der Übergabestation",
            "Potenza termica nominale della sottostazione",
            q.kw.map(|v| format!("{v} kW")).unwrap_or_default(),
            match q.kw {
                Some(v) if v > 0. => Met,
                Some(_) => Failed,
                None => Missing,
            },
        );
        a.doc(
            "district-proof",
            "B–N",
            "Anschluss, aktuelle Faktoren und Effizienznachweis des Netzbetreibers",
            "Allacciamento, fattori aggiornati e attestazione di efficienza del gestore",
        );
        if a.cfg.has("fer_network") && !q.potential(false) {
            a.test(
                "district-coverage",
                "All. III B.4",
                "Netzausnahme und vollständige Deckung des betroffenen Dienstes prüfen",
                "Verificare deroga e copertura integrale del servizio interessato",
                q.others.join(" · "),
                Pending,
            );
        }
    }
    a.ref_id = prev;
}
/// A contradictory request for the Nature exception must not suppress the
/// ordinary percentage check or mark the network as covering other uses.
pub(super) fn nature(a: &mut Assess<'_>) -> bool {
    if !a.cfg.has("efficient_heat") {
        return false;
    }
    if a.report
        .district
        .as_ref()
        .is_some_and(|q| q.potential(true))
    {
        return true;
    }
    a.test(
        "nature-network-conflict",
        "1.2",
        "Effiziente Fernwärme und vollständige Deckung aller thermischen Dienste nicht belegt",
        "Teleriscaldamento efficiente e copertura completa dei servizi termici da dimostrare",
        "L186 · L191 · ACS".into(),
        Pending,
    );
    false
}
