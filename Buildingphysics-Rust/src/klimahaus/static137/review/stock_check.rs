use super::*;
pub(super) fn audit(a: &mut Assess<'_>, plan: &Plan) {
    if plan.stock.is_empty() {
        return;
    }
    let old = a.ref_id;
    a.ref_id = "1327";
    for (i, r) in plan.stock.iter().enumerate() {
        let id = format!("stock-{:02}", i + 1);
        let tag = format!("C-{:02} · {}", i + 1, r.input.product);
        let count = r.input.targets.len();
        a.test(
            &id,
            "C",
            &format!("{tag} · Zuordnung und Werte"),
            &format!("{tag} · Assegnazione e valori"),
            format!("{count} × {} · {}", r.revision, r.input.reference),
            r.outcome,
        );
        for (j, v) in r.changes.iter().enumerate() {
            let val = format!(
                "{} → {} {}",
                Lang::De.num(v.before, 4),
                Lang::De.num(v.after, 4),
                stock::Record::unit(v)
            );
            let name = |l| format!("{tag} · {} · {} · {}", v.field, v.property, r.label(v, l));
            a.test(
                &format!("{id}-v{j}"),
                &v.table,
                &name(Lang::De),
                &name(Lang::It),
                val,
                if v.cells.is_empty() {
                    Outcome::Review
                } else {
                    Outcome::Met
                },
            );
        }
        for (j, v) in r.insulation.iter().enumerate() {
            let n = |x| Lang::De.num(x, 1);
            let limit = v
                .limits_mm
                .map(|[lo, hi]| {
                    if lo == hi {
                        n(lo)
                    } else {
                        format!("{} / {}", n(lo), n(hi))
                    }
                })
                .unwrap_or_else(|| "–".into());
            let name = |l| format!("{tag} · {}", v.position.label(l));
            a.test(
                &format!("{id}-c2-{j}"),
                "C2",
                &name(Lang::De),
                &name(Lang::It),
                format!("{} mm · C2 {limit} mm", n(v.mm)),
                v.status,
            );
        }
        for note in &r.notes {
            a.test(
                &format!("{id}-note-{note}"),
                "C",
                stock::message(note, Lang::De),
                stock::message(note, Lang::It),
                tag.clone(),
                if matches!(note.as_str(), "shade" | "buffer") {
                    Outcome::Met
                } else {
                    Outcome::Review
                },
            );
        }
        a.doc(
            &format!("{id}-source"),
            "C",
            &format!("{tag} · Bauteilaufnahme und Quellen"),
            &format!("{tag} · Rilievo e fonti"),
        );
        if r.insulation.iter().any(|v| !v.measured) {
            a.doc(
                &format!("{id}-audit"),
                "C2",
                &format!("{tag} · Bestätigung beim Audit"),
                &format!("{tag} · Conferma in sede di audit"),
            );
        }
        if r.insulation.iter().any(|v| v.measured) {
            a.doc(
                &format!("{id}-thickness"),
                "C2",
                &format!("{tag} · Gemessene Dämmdicke"),
                &format!("{tag} · Spessore isolante misurato"),
            );
        }
    }
    a.ref_id = old;
}
