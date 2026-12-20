use super::*;
pub(super) fn audit(a: &mut Assess<'_>, settings: &Settings, plan: &Plan, tyrol: bool) {
    let Some(s) = dormer::read(&settings.dormers, &plan.dormers, a.report.opaque.as_ref()) else {
        return;
    };
    if tyrol {
        a.test(
            "dormer-climate",
            "A.9",
            "Gauben in Klimazone E oder F",
            "Abbaini in zona climatica E o F",
            s.zone.clone(),
            s.climate,
        );
        a.test(
            "dormer-count",
            "A.9",
            "Alle Gauben des Gebäudes erfasst",
            "Tutti gli abbaini dell’edificio inclusi",
            format!(
                "{} / {}",
                s.rows.len(),
                s.total.map(|v| v.to_string()).unwrap_or_else(|| "–".into())
            ),
            s.count,
        );
        for r in &s.rows {
            let p = &r.position;
            let name = &p.id;
            let id = format!("dormer-{}", name.to_ascii_lowercase());
            let n = |q: Option<f64>| q.map(|x| Lang::De.num(x, 5)).unwrap_or_else(|| "–".into());
            a.test(
                &format!("{id}-roof"),
                "A.9",
                &format!("{name} · Zugeordnete Dachfläche"),
                &format!("{name} · Falda assegnata"),
                format!(
                    "R{} · KH-28-{} · {} / {} m²",
                    p.room,
                    p.floor,
                    n(Some(p.patch_m2)),
                    n(Some(p.roof_m2))
                ),
                if !r.area_ok {
                    Outcome::Failed
                } else if !p.entry.confirmed {
                    Outcome::Missing
                } else {
                    Outcome::Met
                },
            );
            let sides = p
                .entry
                .sides
                .iter()
                .map(|&v| n(v))
                .collect::<Vec<_>>()
                .join(" / ");
            a.test(
                &format!("{id}-u"),
                "A.9",
                &format!("{name} · U-Werte von Dach und Gaubenseiten"),
                &format!("{name} · Trasmittanze del tetto e delle pareti"),
                format!("{} · {} W/(m²K)", n(r.roof_u), sides),
                r.match_u,
            );
            a.test(
                &format!("{id}-joint"),
                "A.9",
                &format!("{name} · Anschluss ohne Wärmebrücke"),
                &format!("{name} · Nodo privo di ponte termico"),
                p.entry.reference.clone(),
                match p.entry.junction {
                    Some(true) => Outcome::Met,
                    Some(false) => Outcome::Failed,
                    None => Outcome::Missing,
                },
            );
            if r.windows.is_empty() {
                a.test(
                    &format!("{id}-glazing"),
                    "A.9",
                    &format!("{name} · Verglasung"),
                    &format!("{name} · Vetrate"),
                    "0".into(),
                    r.shelter,
                );
            }
            for w in &r.windows {
                a.test(
                    &format!("{id}-{}", w.id.to_ascii_lowercase()),
                    "A.9",
                    &format!("{} · Sonnenschutz", w.id),
                    &format!("{} · Schermatura", w.id),
                    format!(
                        "{}° · {}",
                        n(w.azimuth),
                        w.exception.as_deref().unwrap_or(&s.zone)
                    ),
                    w.shade,
                );
            }
        }
        a.test(
            "dormer-simplified",
            "A.9",
            "Durchgehendes opakes Dach",
            "Tetto opaco continuo",
            format!("{} · {} DG", s.zone, s.rows.len()),
            s.outcome,
        );
        a.doc(
            "dormer-proof",
            "A.9",
            "Gauben, Seitenaufbau, Anschluss und Sonnenschutz",
            "Abbaini, stratigrafia delle pareti, nodo e schermature",
        );
    }
    a.report.dormers = Some(s);
}
