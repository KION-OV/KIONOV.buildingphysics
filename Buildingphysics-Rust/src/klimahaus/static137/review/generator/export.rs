use super::*;
pub(in super::super) fn write(
    dir: &Path,
    cfg: &Survey,
    s: Option<&Summary>,
    l: Lang,
) -> Result<()> {
    let Some(s) = s else { return Ok(()) };
    if s.units.is_empty() && s.orphan.is_empty() {
        return Ok(());
    }
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Waermeerzeuger.csv"))?;
    list.write_record([
        "ID",
        l.t("Gerät", "Generatore"),
        l.t("Eintrag", "Campo"),
        l.t("Bezeichnung", "Descrizione"),
        l.t("Art", "Tipo"),
        l.t("Stand", "Intervento"),
        "Pn [kW]",
        l.t("Einbaudatum", "Data di installazione"),
        l.t("Nachweis", "Prova"),
        l.t("Abschnitt", "Sezione"),
        l.t("Kriterium", "Criterio"),
        l.t("Wert", "Valore"),
        "Status",
    ])?;
    let mut hp = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Waermepumpen.csv"))?;
    hp.write_record([
        "ID",
        l.t("Quelle", "Sorgente"),
        l.t("Abgabe", "Utenza"),
        l.t("Beleg", "Prova"),
        l.t("Herkunft", "Origine"),
        l.t("Feld", "Campo"),
        "T1 [°C]",
        "T2 [°C]",
        l.t("Eingabe", "Input"),
        l.t("Faktor", "Fattore"),
        "COP / GUE",
    ])?;
    for v in &s.units {
        let q = cfg.units.get(&v.id).cloned().unwrap_or_default();
        let fallback = Finding {
            id: v.id.clone(),
            section: "–".into(),
            de: "Zuordnung prüfen".into(),
            it: "Verificare associazione".into(),
            value: String::new(),
            outcome: Some(Outcome::Review),
        };
        let rows = if v.checks.is_empty() {
            std::slice::from_ref(&fallback)
        } else {
            v.checks.as_slice()
        };
        for f in rows {
            list.write_record([
                f.id.as_str(),
                &v.id,
                &v.slot,
                &q.title,
                v.kind.label(l),
                v.stage.label(l),
                &val(v.rated),
                &q.installed,
                &q.reference,
                &f.section,
                f.label(l),
                &f.value,
                f.outcome
                    .map_or(l.t("Empfehlung", "Consiglio"), |v| v.label(l)),
            ])?;
        }
        for p in &v.points {
            hp.write_record([
                v.id.as_str(),
                v.medium.label(l),
                v.sink.label(l),
                &q.reference,
                q.source.label(l),
                &p.address,
                &val(p.source),
                &val(p.delivery),
                &val(p.input),
                &num(read::factor(q.source)),
                &val(p.effective),
            ])?;
        }
    }
    hp.flush()?;
    list.flush()?;
    Ok(())
}
