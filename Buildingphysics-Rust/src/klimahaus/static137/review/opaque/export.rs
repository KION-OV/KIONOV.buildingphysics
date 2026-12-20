use super::*;
pub(in crate::klimahaus::static137::review) fn write(
    dir: &Path,
    audit: &Audit,
    r: &Review,
    l: Lang,
) -> Result<()> {
    let Some(s) = &r.opaque else { return Ok(()) };
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Sommerbauteile.csv"))?;
    list.write_record([
        "ID",
        l.t("Quelle Modell", "Origine modello"),
        l.t("Blatt", "Foglio"),
        l.t("Aufbau", "Stratigrafia"),
        l.t("Typ", "Tipo"),
        l.t("Zone", "Zona"),
        l.t("Lage", "Orientamento"),
        l.t("Neigung °", "Inclinazione °"),
        "m²",
        l.t("Sonne", "Sole"),
        l.t("Saniert", "Risanato"),
        l.t("Absorption", "Assorbimento"),
        l.t("Emission", "Emissione"),
        l.t("Winter", "Inverno"),
        l.t("Sommer", "Estate"),
        l.t("Himmel", "Cielo"),
        "U W/(m²K)",
        "Ki kJ/(m²K)",
        "Ke kJ/(m²K)",
        "Y12 W/(m²K)",
        "Δt h",
        "Y11 W/(m²K)",
        "f",
        "Δt min h",
        "f max",
        "Y11 min W/(m²K)",
        l.t("Kühldeckung %", "Copertura %"),
        l.t("Aufbau geprüft", "Verifica stratigrafia"),
        l.t("Anforderung Fläche", "Requisito superficie"),
        l.t("Hinweise", "Note"),
        l.t("Beleg", "Documento"),
    ])?;
    let n = |q: Option<f64>| q.map(|x| l.num(x, 8)).unwrap_or_default();
    let flag = |x: Option<bool>| {
        x.map(|v| {
            if v {
                l.t("Ja", "Sì")
            } else {
                l.t("Nein", "No")
            }
            .to_string()
        })
        .unwrap_or_default()
    };
    for q in &s.rows {
        let d = audit
            .opaque
            .surfaces
            .get(&q.key)
            .cloned()
            .unwrap_or_default();
        let m = s.assembly(q).cloned().unwrap_or_default();
        let mut line = vec![
            q.label.clone(),
            q.key.clone(),
            q.sheet.map(|v| v.to_string()).unwrap_or_default(),
            m.name.clone(),
            m.code.to_string(),
            s.zone.clone(),
            if q.direction == Some(8) {
                "H".into()
            } else {
                sun::compass(q.direction, l).to_owned()
            },
            n(q.inclination),
            n(q.area),
            flag(d.exposed),
            flag(d.renovated),
        ];
        line.extend(q.parameters.map(n));
        line.extend(m.cells().map(|(_, _, x)| n(x)));
        line.extend([
            n(s.min_shift),
            n(s.detailed.then_some(0.3)),
            n(s.detailed.then_some(2.)),
            n(s.coverage_pct),
            q.performance.label(l).into(),
            q.requirement.label(l).into(),
            q.reasons
                .iter()
                .map(|id| reason(id, l))
                .collect::<Vec<_>>()
                .join(" · "),
            d.reference,
        ]);
        list.write_record(line)?;
    }
    list.flush()?;
    let mut table = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Aufbauten.csv"))?;
    table.write_record([
        l.t("Blatt", "Foglio"),
        l.t("Aufbau", "Stratigrafia"),
        l.t("Typ", "Tipo"),
        "U W/(m²K)",
        "Ki kJ/(m²K)",
        "Ke kJ/(m²K)",
        "Y12 W/(m²K)",
        "Δt h",
        "Y11 W/(m²K)",
        "f",
    ])?;
    for v in &s.assemblies {
        let mut row = vec![v.sheet.to_string(), v.name.clone(), v.code.to_string()];
        row.extend(v.cells().map(|(_, _, x)| n(x)));
        table.write_record(row)?;
    }
    table.flush()?;
    Ok(())
}
