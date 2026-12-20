use super::*;
use crate::klimahaus::static137::shaft::Method;

pub(super) fn audit(a: &mut Assess<'_>, plan: &Plan, kind: usize, usage: usize, tyrol: bool) {
    if plan.shafts.is_empty() {
        return;
    }
    let saved = a.ref_id;
    a.ref_id = "1327";
    let rows = shaft::read(
        plan,
        &a.report.partitions,
        kind,
        usage,
        a.cfg.value("apartments"),
    );
    let status = |value| match value {
        Some(true) => Outcome::Met,
        Some(false) => Outcome::Failed,
        None => Outcome::Missing,
    };
    for r in &rows {
        let pos = &r.position;
        let q = &pos.entry;
        let code = pos.id.to_ascii_lowercase();
        let data = |v: Option<f64>, digits| {
            v.map(|x| Lang::De.num(x, digits))
                .unwrap_or_else(|| "–".into())
        };
        a.test(
            &format!("shaft-{code}-heat"),
            "A.5",
            &format!("{} · Trennfläche und Wärmeübertragung", pos.id),
            &format!("{} · Superficie di separazione e trasmissione", pos.id),
            format!(
                "{} · {} m² · U {} · fi {} · {} W/K",
                pos.deck,
                data(Some(pos.area), 4),
                data(r.u, 4),
                data(r.factor, 3),
                data(r.watts, 4)
            ),
            status(Some(r.surface_ok && r.transfer_ok)),
        );
        if !tyrol {
            continue;
        }
        a.test(
            &format!("shaft-{code}-scope"),
            "A.5",
            &format!("{} · Typ {} anwendbar", pos.id, q.method.number()),
            &format!("{} · Tipo {} applicabile", pos.id, q.method.number()),
            format!("J8 = {kind} · I6 = {usage}"),
            status(r.scope),
        );
        let fact = |a: &mut Assess<'_>, id: &str, de: &str, it: &str, flag: Option<bool>| {
            a.test(
                &format!("shaft-{code}-{id}"),
                "A.5",
                &format!("{} · {de}", pos.id),
                &format!("{} · {it}", pos.id),
                pos.rooms(),
                status(flag),
            );
        };
        fact(
            a,
            "projection",
            "Vollständige Treppenraumfläche bestätigt",
            "Superficie completa del vano scala confermata",
            q.confirmed.then_some(true),
        );
        if q.method == Method::Open {
            fact(
                a,
                "open-lower",
                "Keine Trenntür im unbeheizten Geschoss",
                "Nessuna porta di separazione al piano non riscaldato",
                q.open_lower,
            );
            fact(
                a,
                "open-upper",
                "Keine Trenntür im beheizten Geschoss",
                "Nessuna porta di separazione al piano riscaldato",
                q.open_upper,
            );
        } else {
            let (de, it) = if q.method == Method::Lower {
                (
                    "Trenntüren in den unbeheizten Untergeschossen",
                    "Porte di separazione ai piani non riscaldati sottostanti",
                )
            } else {
                (
                    "Trenntür im untersten beheizten Geschoss",
                    "Porta al piano riscaldato più basso",
                )
            };
            fact(a, "doors", de, it, q.separates);
            fact(
                a,
                "seal",
                "Umlaufende Dichtung an allen Trenntüren",
                "Guarnizione perimetrale su tutte le porte",
                q.perimeter_seal,
            );
            if q.method == Method::Lower {
                a.test(
                    &format!("shaft-{code}-walls"),
                    "A.5",
                    &format!("{} · Wände zu unbeheizten Bereichen", pos.id),
                    &format!("{} · Pareti verso vani non riscaldati", pos.id),
                    format!("U {} ≤ 0,8 W/(m²K)", data(q.wall_u, 4)),
                    status(q.wall_u.map(|u| u <= 0.8)),
                );
                if r.multiple != Some(false) {
                    fact(
                        a,
                        "units",
                        "Luftdichte Wohnungseingangstüren bei Mehrfamilienhäusern",
                        "Porte di accesso agli alloggi a tenuta all’aria in edifici plurifamiliari",
                        r.multiple.and(q.unit_doors),
                    );
                }
            }
        }
        if q.reference.trim().is_empty() || pos.cut.is_none() || pos.flight.is_empty() {
            a.test(
                &format!("shaft-{code}-source"),
                "A.5",
                &format!("{} · Planbezug, Lauf, Podeste und Schacht prüfen", pos.id),
                &format!(
                    "{} · Verificare tavola, rampa, pianerottoli e vano ascensore",
                    pos.id
                ),
                format!("KH-27-{}", pos.floor),
                Outcome::Review,
            );
        }
    }
    a.report.shafts = rows;
    a.ref_id = saved;
}
