use super::*;
pub(in crate::klimahaus::static137::review) fn write(
    dir: &Path,
    audit: &Audit,
    r: &Review,
    l: Lang,
) -> Result<()> {
    let Some(row) = &r.pressure else {
        return Ok(());
    };
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Luftdichtheit.csv"))?;
    list.write_record([
        "ID",
        l.t("Einheit", "Unità"),
        l.t("Räume", "Locali"),
        l.t("Dachgeschoss", "Sottotetto"),
        l.t("Neu", "Nuova"),
        l.t("Verfahren", "Metodo"),
        "V m³",
        "q50 m³/h",
        "q50/V 1/h",
        l.t("Unterdruck 1/h", "Depressione 1/h"),
        l.t("Überdruck 1/h", "Pressione 1/h"),
        "n50 1/h",
        l.t("Grenzwert Einheit", "Limite unità"),
        l.t("Prüfung Messwert", "Verifica misura"),
        l.t("Verfahren geprüft", "Verifica metodo"),
        l.t("Mittelwert 1/h", "Media 1/h"),
        "F28",
        "I28",
        l.t("Bericht", "Relazione"),
        l.t("Erstversuch", "Prova iniziale"),
        l.t("Begründung", "Giustificazione"),
    ])?;
    let number = |v: Option<f64>| v.map(|v| l.num(v, 6)).unwrap_or_default();
    let flag = |x: bool| {
        if x {
            l.t("Ja", "Sì").to_owned()
        } else {
            String::new()
        }
    };
    for (q, m) in row.measurements.iter().zip(&audit.pressure.tests) {
        ensure!(q.id == m.id, "BDT · ID");
        list.write_record([
            format!("B{}", m.id),
            m.unit.clone(),
            q.zones
                .iter()
                .map(|n| format!("R{n}"))
                .collect::<Vec<_>>()
                .join(", "),
            flag(m.attic),
            flag(m.added),
            m.method.label(l).to_string(),
            number(m.internal_m3),
            number(m.flow_m3h),
            number(q.calculated),
            number(m.under),
            number(m.over),
            number(q.n50),
            number(q.limit),
            q.value.label(l).into(),
            q.procedure.label(l).into(),
            number(row.mean),
            number(row.entered),
            number(row.effective),
            m.reference.clone(),
            number(m.first),
            m.reason.clone(),
        ])?;
    }
    list.flush()?;
    if !row.measurements.is_empty() {
        geometric_check(dir, audit, row, l)?;
    }
    Ok(())
}

fn geometric_check(dir: &Path, audit: &Audit, summary: &Summary, l: Lang) -> Result<()> {
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Luftdichtheit-Plan.csv"))?;
    list.write_record([
        "ID",
        l.t("Plan", "Tavola"),
        l.t("Räume", "Locali"),
        l.t("Innenfläche m²", "Area interna m²"),
        l.t("Höhe m", "Altezza m"),
        l.t("Geschoss m³", "Piano m³"),
        l.t("Plan gesamt m³", "Totale disegno m³"),
        l.t("Messbericht m³", "Rapporto di prova m³"),
        l.t("Messbericht minus Plan m³", "Rapporto meno disegno m³"),
        l.t("Prüfhinweis", "Avvertenza"),
        l.t("Quelle", "Fonte"),
    ])?;
    let n = |x: Option<f64>| x.map(|v| l.num(v, 6)).unwrap_or_default();
    for (q, m) in summary.measurements.iter().zip(&audit.pressure.tests) {
        let id = format!("B{}", m.id);
        let Some(p) = &q.plan else {
            list.write_record([
                id.as_str(),
                "",
                "",
                "",
                "",
                "",
                "",
                &n(m.internal_m3),
                "",
                l.t(
                    "Grenze und Raumhöhen gesondert aufmessen.",
                    "Rilevare il perimetro e le altezze separatamente.",
                ),
                "1045 · 2.1",
            ])?;
            continue;
        };
        for f in &p.floors {
            list.write_record([
                id.clone(),
                format!("KH-19-{}", f.floor),
                f.rooms
                    .iter()
                    .map(|r| format!("R{r}"))
                    .collect::<Vec<_>>()
                    .join(", "),
                n(Some(f.area_m2)),
                n(Some(f.height_m)),
                n(Some(f.volume_m3)),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                "1045 · 2.1".into(),
            ])?;
        }
        // Keep the unit totals on one line even for a multi-storey test.
        list.write_record([
            id.as_str(),
            "",
            "",
            "",
            "",
            "",
            &n(Some(p.total_m3)),
            &n(m.internal_m3),
            &n(p.difference_m3),
            plan::caution(l),
            "1045 · 2.1",
        ])?;
    }
    list.flush()?;
    Ok(())
}
