use super::*;
pub(in crate::klimahaus::static137) fn write(
    dir: &Path,
    survey: &Survey,
    data: Option<&Summary>,
    l: Lang,
) -> Result<()> {
    let Some(s) = data else { return Ok(()) };
    let mut writer = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Nature-Produkte.csv"))?;
    writer.write_record([
        "ID",
        l.t("Produkt", "Prodotto"),
        l.t("Kennwerte", "Dati"),
        l.t(
            "Vergleichsmaterial und Datenquelle",
            "Materiale analogo e fonte",
        ),
        l.t("Ausstellung", "Rilascio"),
        l.t("Gültig bis", "Scadenza"),
        l.t("CO₂-Speicherung", "Stoccaggio CO₂"),
        l.t("Quelle der Prozesse", "Fonte dei processi"),
        l.t("Zertifikat", "Certificato"),
        l.t("Referenz", "Riferimento"),
        l.t("Felder Zertifikat", "Celle certificato"),
        l.t("Felder regional", "Celle regionali"),
        l.t("Material", "Materiale"),
        l.t("Radius km", "Raggio km"),
        l.t("Orte und Abstände km", "Siti e distanze km"),
        l.t("Prüfung", "Verifica"),
        l.t("Hinweise", "Avvisi"),
    ])?;
    let n = |q: Option<f64>| {
        q.map(|v| v.to_string().replace('.', ","))
            .unwrap_or_default()
    };
    let mut docs = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Nature-Belege.csv"))?;
    docs.write_record([
        "ID",
        l.t("Dokument", "Documento"),
        l.t("Aktuell", "Attuale"),
        l.t("Anderer Stand", "Altra revisione"),
        l.t("Ablage", "Archivio"),
        l.t("Fehlt oder geändert", "Mancante o modificato"),
    ])?;
    for p in &s.positions {
        let d = survey.products.get(&p.key).cloned().unwrap_or_default();
        let distances = d
            .material
            .sites(l)
            .iter()
            .zip(d.distances)
            .map(|(name, v)| format!("{name} {}", n(v)))
            .collect::<Vec<_>>()
            .join(" · ");
        let warnings = p
            .issues
            .keys()
            .map(|k| issue(k, l))
            .collect::<Vec<_>>()
            .join(" ");
        let storage = match d.storage {
            Some(true) => l.t("Ja", "Sì"),
            Some(false) => l.t("Nein", "No"),
            None => "–",
        };
        writer.write_record([
            p.key.as_str(),
            &p.title(l),
            d.origin.name(l),
            &d.reference,
            &d.issued,
            &d.expires,
            storage,
            &d.process_source,
            d.certificate.name(l),
            &d.certification,
            &p.certificate.join(", "),
            &p.regional.join(", "),
            d.material.name(l),
            &n(d.material.limit()),
            &distances,
            p.outcome().label(l),
            &warnings,
        ])?;
        for entry in &p.documents {
            docs.write_record([
                p.key.as_str(),
                entry.kind.name(l),
                &entry.current.to_string(),
                &entry.previous.to_string(),
                &entry.id,
                &entry.unavailable.to_string(),
            ])?;
        }
    }
    writer.flush()?;
    docs.flush()?;
    let mut values = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Nature-Punkte.csv"))?;
    values.write_record(["Nature", l.t("Wert", "Valore")])?;
    for (field, v) in &s.values {
        values.write_record([field, &n(Some(*v))])?;
    }
    values.flush()?;
    tally::write(dir, s, l)?;
    Ok(())
}
