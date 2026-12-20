use super::*;
pub(in super::super) fn write(dir: &Path, q: &Survey, s: Option<&Summary>, l: Lang) -> Result<()> {
    let Some(s) = s else { return Ok(()) };
    if s.parking.is_none() && q.empty() {
        return Ok(());
    }
    let n = |x: Option<usize>| x.map(|v| v.to_string()).unwrap_or_default();
    let mut x = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Mobilitaet.csv"))?;
    x.write_record([
        l.t("Stichtag", "Data"),
        l.t("Lage", "Posizione"),
        l.t("Klima", "Clima"),
        l.t("Stellplätze", "Posti auto"),
        l.t("Ladepunkte", "Punti ricarica"),
        l.t("Minimum Projekt", "Minimo progetto"),
        l.t("Vorverkabelt", "Precablati"),
        l.t("Minimum Kabel", "Minimo cavi"),
        l.t("Davon mit Schutzrohren", "Di cui con condotti"),
        l.t("Nur Schutzrohr", "Solo condotti"),
        l.t("Restplätze", "Posti rimanenti"),
        l.t(
            "Alternative 5.4 a · Ladepunkte",
            "Alternativa 5.4 a · punti ricarica",
        ),
        l.t("Alternative 5.4 a · Rohre", "Alternativa 5.4 a · condotti"),
        l.t("Fahrradzugang", "Accesso bici"),
        l.t("Radplätze", "Posti bici"),
        l.t("Minimum Rad", "Minimo bici"),
        l.t("Kostenanteil %", "Quota costi %"),
    ])?;
    x.write_record([
        &s.as_of,
        q.location.label(l),
        &s.zone,
        &n(s.parking),
        &n(s.chargers),
        &n(s.min_chargers),
        &n(q.wired),
        &n(s.min_wired),
        &n(q.wired_conduits),
        &n(q.conduit),
        &n(s.min_conduit),
        &n(s.alternative_chargers),
        &n(s.alternative_conduit),
        q.access.label(l),
        &n(q.bicycle),
        &n(s.min_bikes),
        &s.cost_percent.map(num).unwrap_or_default(),
    ])?;
    x.flush()?;
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Stellplatzpruefung.csv"))?;
    csv.write_record([
        "ID",
        l.t("Kriterium", "Criterio"),
        l.t("Angabe", "Dato"),
        l.t("Prüfung", "Verifica"),
        "DLH / DPP 6/2025",
    ])?;
    for f in &s.checks {
        csv.write_record([
            f.id.as_str(),
            f.label(l),
            &f.value,
            f.outcome.map_or(l.t("Frist", "Scadenza"), |o| o.label(l)),
            &f.section,
        ])?;
    }
    csv.flush()?;
    Ok(())
}
