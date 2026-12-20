use super::*;
pub(in super::super) fn write(
    dir: &Path,
    cfg: &Survey,
    s: Option<&Summary>,
    l: Lang,
) -> Result<()> {
    let Some(s) = s else { return Ok(()) };
    if s.rows.is_empty() {
        return Ok(());
    }
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Lueftungsgeraete.csv"))?;
    list.write_record([
        "ID",
        l.t("Gerät", "Unità"),
        l.t("Bauart", "Tipo"),
        l.t("Stand", "Intervento"),
        l.t("Quelle", "Fonte"),
        l.t("Anzahl", "Numero"),
        "qv,d m³/h",
        "VN m³",
        "h/d",
        "t h/d",
        "ηθ %",
        "ηx %",
        "ηθ S %",
        "SFP Wh/m³",
        "qv,ref m³/h",
        "qv,max m³/h",
        l.t("Prüfpunkt", "Punto di prova"),
        "qv,test m³/h",
        "SHA-256",
        l.t("Verweis", "Riferimento"),
        l.t(
            "Nature 4.1 Mindeststrom m³/h",
            "Nature 4.1 portata minima m³/h",
        ),
        l.t("Fehlende Zuluft m³/h", "Portata mancante m³/h"),
        l.t(
            "Wirksamer Referenzstrom m³/h",
            "Portata di riferimento effettiva m³/h",
        ),
        l.t(
            "Rechenprobe Zuluft vor Reduktion m³/h",
            "Prova prima della riduzione m³/h",
        ),
    ])?;
    let mut checks = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Lueftungspruefung.csv"))?;
    checks.write_record([
        "ID",
        l.t("Kriterium", "Criterio"),
        l.t("Wert", "Valore"),
        "Status",
        l.t("Abschnitt", "Sezione"),
    ])?;
    let n = |v: Option<f64>| v.map_or_else(String::new, |q| l.num(q, 7));
    for v in &s.rows {
        let d = cfg.devices.get(&v.number).cloned().unwrap_or_default();
        let p = d.selected();
        list.write_record([
            format!("V{}", v.number),
            v.title.clone(),
            v.kind.label(l).to_owned(),
            v.stage.label(l).to_owned(),
            v.source.label(l).to_owned(),
            n(v.count),
            n(v.flow),
            n(v.volume),
            n(v.hours),
            n(v.expected),
            n(v.recovery),
            n(v.latent),
            n(v.summer),
            n(v.specific),
            n(v.reference),
            n(v.maximum),
            p.map(Point::location).unwrap_or_default(),
            n(p.and_then(|v| v.flow)),
            p.map(|v| v.sha256.clone()).unwrap_or_default(),
            d.reference,
            n(v.nature.as_ref().map(|q| q.minimum)),
            n(v.nature.as_ref().map(|q| q.shortfall)),
            n(v.nature.as_ref().and_then(|q| q.effective_reference)),
            n(v.nature.as_ref().and_then(|q| q.trial_gross)),
        ])?;
    }
    for f in s
        .checks
        .iter()
        .chain(s.rows.iter().flat_map(|v| v.checks.iter()))
    {
        checks.write_record([
            f.id.as_str(),
            f.label(l),
            &f.value,
            f.outcome
                .map_or(l.t("Empfehlung", "Consiglio"), |v| v.label(l)),
            &f.section,
        ])?;
    }
    list.flush()?;
    checks.flush()?;
    Ok(())
}
