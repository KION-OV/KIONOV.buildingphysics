use super::*;
pub(in crate::klimahaus::static137) fn write(
    dir: &Path,
    s: Option<&Summary>,
    l: Lang,
) -> Result<()> {
    let Some(s) = s else { return Ok(()) };
    let csv = |name: &str| {
        csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(dir.join(name))
    };
    let mut d = csv("Dachgauben.csv")?;
    let mut w = csv("Gaubenfenster.csv")?;
    let yn = |v: Option<bool>| v.map(|b| u8::from(b).to_string()).unwrap_or_default();
    let v = |x: Option<f64>| x.map(|n| l.num(n, 9)).unwrap_or_default();
    d.write_record([
        "ID",
        l.t("Raum", "Locale"),
        l.t("Plan", "Tavola"),
        l.t("Klimazone", "Zona climatica"),
        l.t("Erfasst", "Rilevati"),
        l.t("Gesamt", "Totale"),
        l.t("Alle bestätigt", "Tutti confermati"),
        l.t("Grundriss m²", "Pianta m²"),
        l.t("Neigung °", "Pendenza °"),
        l.t("Anteil m²", "Quota m²"),
        l.t("Dachfläche m²", "Falda m²"),
        l.t("Zeile", "Riga"),
        l.t("Blatt", "Foglio"),
        l.t("U Dach W/(m²K)", "U tetto W/(m²K)"),
        l.t("U Seiten W/(m²K)", "U pareti W/(m²K)"),
        l.t("Gleicher U-Wert", "Stessa trasmittanza"),
        l.t("Anschluss", "Nodo"),
        l.t("Fenster", "Finestre"),
        l.t("Ohne Glas", "Senza vetri"),
        l.t("Sonnenschutz", "Schermatura"),
        l.t("Kontur bestätigt", "Contorno confermato"),
        l.t("Zuordnung", "Assegnazione"),
        l.t("Position", "Posizione"),
        l.t("A.9 Gebäude", "A.9 edificio"),
        l.t("Bezug", "Riferimento"),
    ])?;
    w.write_record([
        "ID",
        l.t("Gaube", "Abbaino"),
        l.t("Breite m", "Larghezza m"),
        l.t("Höhe m", "Altezza m"),
        l.t("Fläche m²", "Superficie m²"),
        l.t("Planwinkel °", "Direzione pianta °"),
        l.t("Nord °", "Nord °"),
        "Azimut °",
        l.t("Richtung", "Direzione"),
        l.t("Sonnenschutz", "Schermatura"),
        l.t("Ausnahme", "Eccezione"),
        l.t("Prüfung", "Verifica"),
        l.t("Flügel", "Ante"),
        "DoP m²",
        l.t("Quelle", "Fonte"),
    ])?;
    let ix = |x: Option<usize>| x.map(|n| n.to_string()).unwrap_or_default();
    for r in &s.rows {
        let p = &r.position;
        let q = &p.entry;
        let mut note = q.reference.clone();
        if note.trim_start().starts_with(['=', '+', '-', '@']) {
            note.insert(0, '\'');
        }
        d.write_record([
            p.id.clone(),
            format!("R{}", p.room),
            format!("KH-28-{}", p.floor),
            s.zone.clone(),
            s.rows.len().to_string(),
            ix(s.total),
            yn(Some(s.all_confirmed)),
            v(Some(p.projected_m2)),
            v(Some(p.pitch)),
            v(Some(p.patch_m2)),
            v(Some(p.roof_m2)),
            ix(r.row),
            ix(r.sheet),
            v(r.roof_u),
            q.sides
                .iter()
                .map(|&x| v(x))
                .collect::<Vec<_>>()
                .join(" / "),
            r.match_u.label(l).into(),
            yn(q.junction),
            r.windows.len().to_string(),
            yn(Some(q.unglazed)),
            r.shelter.label(l).into(),
            yn(Some(q.confirmed)),
            yn(Some(r.area_ok)),
            r.outcome.label(l).into(),
            s.outcome.label(l).into(),
            note,
        ])?;
        for f in &r.windows {
            let proof = f.input.declaration.as_ref();
            let mut reference = proof.map(|p| p.source.clone()).unwrap_or_default();
            if reference.trim_start().starts_with(['=', '+', '-', '@']) {
                reference.insert(0, '\'');
            }
            w.write_record([
                f.id.clone(),
                p.id.clone(),
                v(f.input.width),
                v(f.input.height),
                v(f.area),
                v(Some(f.input.plan_deg.unwrap_or(p.plan_deg))),
                v(p.north),
                v(f.azimuth),
                sun::compass(f.direction, l).into(),
                yn(f.input.protected),
                f.exception.clone().unwrap_or_default(),
                f.shade.label(l).into(),
                proof.map(|p| p.leaves.to_string()).unwrap_or_default(),
                v(proof.and_then(|p| p.glass_m2)),
                reference,
            ])?;
        }
    }
    d.flush()?;
    w.flush()?;
    Ok(())
}
