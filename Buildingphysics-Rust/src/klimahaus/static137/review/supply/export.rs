use super::*;
pub(in super::super) fn write(
    dir: &Path,
    cfg: &Survey,
    s: Option<&Summary>,
    l: Lang,
) -> Result<()> {
    let Some(s) = s else { return Ok(()) };
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Hilfsenergie.csv"))?;
    list.write_record([
        "ID",
        l.t("Feld", "Campo"),
        "kWh/a",
        l.t("Methode", "Metodo"),
    ])?;
    for (id, addr) in indicators() {
        list.write_record([
            id,
            addr.clone(),
            s.indicators
                .get(&addr)
                .map_or_else(String::new, |v| l.num(*v, 8)),
            if s.detailed {
                l.t("Detailliert", "Dettagliato")
            } else {
                l.t("Pauschal", "Semplificato")
            }
            .into(),
        ])?;
    }
    list.flush()?;
    if cfg.empty() && !s.detailed {
        return Ok(());
    }
    let mut rows = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Verteilung.csv"))?;
    rows.write_record([
        "ID",
        l.t("Prüfpunkt", "Voce"),
        l.t("Wert", "Valore"),
        "Status",
        l.t("Abschnitt", "Sezione"),
        l.t("Beleg", "Prova"),
    ])?;
    for f in &s.checks {
        let mut reference = &cfg.reference;
        for key in Use::ALL {
            if f.id.starts_with(&format!("services-tank-{}", key.code())) {
                if let Some(t) = cfg.tanks.get(&key) {
                    reference = &t.reference
                }
            } else if f.id.starts_with(&format!("services-pipes-{}", key.code())) {
                if let Some(n) = cfg.pipes.get(&key) {
                    reference = &n.reference
                }
            }
        }
        if let Some(row) =
            f.id.strip_prefix("services-E")
                .and_then(|v| v.split_once('-'))
                .and_then(|(v, _)| v.parse::<u32>().ok())
        {
            if let Some(d) = cfg.machines.get(&row) {
                reference = &d.reference;
            }
        }
        rows.write_record([
            f.id.as_str(),
            f.label(l),
            &f.value,
            f.outcome
                .map_or(l.t("Empfehlung", "Consiglio"), |v| v.label(l)),
            &f.section,
            reference,
        ])?;
    }
    rows.flush()?;
    let mut devices = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Hilfsgeraete.csv"))?;
    devices.write_record([
        "ID",
        l.t("Gerät", "Unità"),
        "W",
        l.t("Drehzahlregelung", "Velocità variabile"),
        l.t("Intermittierend", "Intermittente"),
        "h/24 h",
        "EEI",
        "A",
        "622/2012",
        l.t("Hauptsteigleitung", "Montante principale"),
        l.t("Unterbrechung", "Interruzione"),
        l.t("Stand", "Intervento"),
        l.t("Beleg", "Prova"),
    ])?;
    let yn = |v: Option<bool>| {
        match v {
            Some(true) => "1",
            Some(false) => "0",
            _ => "",
        }
        .to_owned()
    };
    for d in &s.machines {
        let q = cfg.machines.get(&d.row).cloned().unwrap_or_default();
        devices.write_record([
            format!("E{}", d.row),
            Machine::label(d.row, l),
            val(d.watts),
            yn(d.automatic),
            yn(d.intermittent),
            val(d.hours),
            val(q.eei),
            yn(q.class_a),
            yn(q.marked),
            yn(q.riser),
            yn(q.timer),
            d.stage.label(l).to_owned(),
            q.reference,
        ])?;
    }
    devices.flush()?;
    Ok(())
}
