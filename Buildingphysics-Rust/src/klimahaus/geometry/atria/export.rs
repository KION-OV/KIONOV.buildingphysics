use super::*;
pub fn write(dir: &Path, s: &Schedule, m: &Model, l: Lang) -> Result<()> {
    if s.rows.is_empty() {
        return Ok(());
    }
    let mut table = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Deckenoeffnungen.csv"))?;
    table.write_record([
        "ID",
        l.t("Art", "Tipo"),
        l.t("Geschoss oben", "Piano superiore"),
        l.t("Raum unten", "Locale sotto"),
        l.t("Raum oben", "Locale sopra"),
        l.t("Öffnung m²", "Foro m²"),
        l.t("Abzug BGF m²", "Riduzione lorda m²"),
        l.t("Abzug NGF m²", "Riduzione netta m²"),
        l.t("Zwischenhöhe m", "Spessore m"),
        l.t("Mehrvolumen netto m³", "Aumento volume netto m³"),
        l.t("Beleg", "Riferimento"),
    ])?;
    let num = |x: f64| l.num(x, 6);
    for q in &s.rows {
        let mut note = q.note.clone();
        if note.trim_start().starts_with(['=', '+', '-', '@']) {
            note.insert(0, '\'');
        }
        let room = |n: Option<usize>| n.map(|v| format!("R{v}")).unwrap_or_default();
        table.write_record([
            q.id.as_str(),
            q.label(l),
            &q.floor.to_string(),
            &room(q.lower),
            &room(q.upper),
            &num(q.projection_m2),
            &num(q.gross_deduction_m2),
            &num(q.net_deduction_m2),
            &if q.stair { String::new() } else { num(q.gap_m) },
            &num(q.air_added_m3),
            &note,
        ])?;
    }
    table.flush()?;
    if s.active() {
        let mut t = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(dir.join("Raumflaechen.csv"))?;
        t.write_record([
            "ID",
            l.t("Geschoss", "Piano"),
            "KIONOV.plan m²",
            l.t("Abzug m²", "Detrazione m²"),
            l.t("KlimaHaus netto m²", "CasaClima netta m²"),
            l.t("Modell m³", "Modello m³"),
            l.t("Zusatzluft m³", "Aria aggiunta m³"),
            l.t("KlimaHaus netto m³", "CasaClima netto m³"),
            l.t("Öffnungen", "Fori"),
        ])?;
        for (i, z) in m
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| z.inside && !m.shell.boundary.unheated.contains(&z.id))
        {
            let net = s.room_area(i, z.area);
            let v = s.room_volume(i, z.volume);
            let labels = s
                .rows
                .iter()
                .filter(|o| o.lower == Some(i + 1) || o.upper == Some(i + 1))
                .map(|o| o.id.as_str())
                .collect::<Vec<_>>()
                .join(" / ");
            t.write_record([
                format!("R{}", i + 1),
                z.floor.to_string(),
                num(z.area),
                num(z.area - net),
                num(net),
                num(z.volume),
                num(v - z.volume),
                num(v),
                labels,
            ])?;
        }
        t.flush()?;
    }
    Ok(())
}
