use super::*;
pub(in super::super) fn write(dir: &Path, s: Option<&Summary>, l: Lang) -> Result<()> {
    let Some(s) = s else { return Ok(()) };
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Gebaeudeautomation.csv"))?;
    csv.write_record([
        l.t("Dienst", "Servizio"),
        l.t("Funktion", "Funzione"),
        l.t("Zelle", "Cella"),
        l.t("Auswahl", "Selezione"),
        l.t("Klasse", "Classe"),
        l.t("Punkte", "Punti"),
        l.t("Detailklasse", "Classe di dettaglio"),
        l.t("Wirksame Klasse", "Classe applicata"),
    ])?;
    for (i, active, detail) in s.classes() {
        let (de, it) = GROUPS[i];
        let (a, b) = BANDS[i];
        for n in a..=b {
            csv.write_record([
                l.t(de, it),
                &caption(n, l),
                &format!("V{n}"),
                &s.choices
                    .get(&n)
                    .map(ToString::to_string)
                    .unwrap_or_default(),
                &s.value(&format!("W{n}")),
                &s.value(&format!("X{n}")),
                &detail,
                &active,
            ])?;
        }
    }
    csv.flush()?;
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Automationspruefung.csv"))?;
    csv.write_record([
        "ID",
        l.t("Stichtag", "Data"),
        l.t("Kriterium", "Criterio"),
        l.t("Angabe", "Dato"),
        l.t("Prüfung", "Verifica"),
        "DLH / DPP 6/2025",
    ])?;
    for f in &s.checks {
        let safe = if f.value.trim_start().starts_with(['=', '+', '-', '@']) {
            format!("'{}", f.value)
        } else {
            f.value.clone()
        };
        csv.write_record([
            f.id.as_str(),
            &s.as_of,
            f.label(l),
            &safe,
            f.outcome.map_or(l.t("Frist", "Scadenza"), |o| o.label(l)),
            &f.section,
        ])?;
    }
    csv.flush()?;
    Ok(())
}
