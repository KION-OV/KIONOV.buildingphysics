use super::*;
pub fn write(dir: &Path, report: &review::Review, l: Lang) -> Result<()> {
    if report.shafts.is_empty() {
        return Ok(());
    }
    let mut t = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Treppenraeume.csv"))?;
    t.write_record([
        "ID",
        l.t("Typ", "Tipo"),
        l.t("Räume", "Locali"),
        l.t("Decke", "Solaio"),
        l.t("Plan", "Tavola"),
        l.t("Treppe", "Scala"),
        l.t("Öffnung m²", "Foro m²"),
        l.t("Lauf m²", "Rampa m²"),
        l.t("Kontur m²", "Contorno m²"),
        l.t("Ansatz m²", "Superficie m²"),
        l.t("Ausgang m²", "Iniziale m²"),
        l.t("Rest m²", "Residuo m²"),
        "T-diff",
        l.t("Aufbau", "Stratigrafia"),
        "U W/(m²K)",
        "fi",
        "H W/K",
        l.t("Flächenbilanz", "Bilancio aree"),
        l.t("Übertragung", "Trasmissione"),
        l.t("Anwendbar", "Applicabile"),
        l.t("Voraussetzungen", "Requisiti"),
        l.t("Kontur bestätigt", "Contorno confermato"),
        l.t("Bezug", "Riferimento"),
    ])?;
    let v = |a: Option<f64>| a.map(|x| l.num(x, 9)).unwrap_or_default();
    let flag = |a: Option<bool>| a.map(|x| u8::from(x).to_string()).unwrap_or_default();
    for r in &report.shafts {
        let p = &r.position;
        let q = &p.entry;
        let mut reference = q.reference.clone();
        if reference.trim_start().starts_with(['=', '+', '-', '@']) {
            reference.insert(0, '\'');
        }
        t.write_record([
            p.id.clone(),
            q.method.number().to_string(),
            p.rooms(),
            p.deck.clone(),
            format!("KH-27-{}", p.floor),
            q.stair.clone(),
            v(p.cut),
            v((!p.flight.is_empty()).then(|| area(&p.flight))),
            v(Some(p.footprint)),
            v(Some(p.area)),
            v(Some(p.available)),
            v(Some((p.available - r.replaced).max(0.))),
            r.row.map(|i| format!("O{i}")).unwrap_or_default(),
            r.assembly.clone().unwrap_or_default(),
            v(r.u),
            v(r.factor),
            v(r.watts),
            flag(Some(r.surface_ok)),
            flag(Some(r.transfer_ok)),
            flag(r.scope),
            flag(r.proof),
            flag(Some(q.confirmed)),
            reference,
        ])?;
    }
    t.flush()?;
    Ok(())
}
