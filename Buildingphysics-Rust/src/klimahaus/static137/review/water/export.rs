use super::*;

pub(in crate::klimahaus::static137) fn write(
    dir: &Path,
    data: Option<&Balance>,
    l: Lang,
) -> Result<()> {
    let Some(b) = data else { return Ok(()) };
    let csv = |name: &str| {
        csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(dir.join(name))
    };
    let number = |x: Option<f64>| {
        x.map(|v| v.to_string().replace('.', ","))
            .unwrap_or_default()
    };
    let flag = |x: Option<bool>| match x {
        Some(true) => l.t("Ja", "Sì"),
        Some(false) => l.t("Nein", "No"),
        _ => "",
    };
    let row = l.t("Zeile", "Riga");
    let status = l.t("Prüfung", "Verifica");
    let mut surfaces = csv("Befestigungen.csv")?;
    surfaces.write_record([
        row,
        l.t("Flächentyp", "Tipo"),
        l.t("Abfluss", "Deflusso"),
        "m²",
        l.t("Beiwert", "Coefficiente"),
        l.t("Versiegelt m²", "Impermeabile m²"),
        l.t("Vegetation cm", "Substrato cm"),
        status,
        "B",
        "G",
    ])?;
    for s in &b.surfaces {
        surfaces.write_record([
            &s.row.to_string(),
            site_label(s.kind, l),
            route_label(s.route, l),
            &number(s.area),
            &number(s.factor),
            &number(s.sealed),
            &number(s.depth_cm),
            s.state.label(l),
            &b.text(&format!("B{}", s.row)),
            &b.text(&format!("G{}", s.row)),
        ])?;
    }
    surfaces.flush()?;
    let mut fixtures = csv("Sanitaer.csv")?;
    fixtures.write_record([
        row,
        l.t("Objekt", "Sanitario"),
        l.t("Anzahl", "Quantità"),
        l.t("Klasse", "Classe"),
        l.t("Grauwasser", "Acque grigie"),
        l.t("Vor Ort", "In loco"),
        l.t("Einheit", "Unità"),
        "ProCasaClima",
        l.t("Tabelle 3", "Tabella 3"),
        "Nature m³/a",
        "Standard m³/a",
        status,
        l.t("Produkt", "Prodotto"),
        l.t("Deklariert", "Dichiarato"),
        l.t("Zwei Mengen", "Doppio tasto"),
        l.t("Datenblatt", "Scheda"),
        "ID",
    ])?;
    for q in &b.fixtures {
        let d = q.declaration.as_ref().filter(|d| d.kind == q.kind);
        fixtures.write_record([
            &q.row.to_string(),
            fixture_label(q.kind, l),
            &number(q.count),
            &b.text(&format!("D{}", q.row)),
            flag(q.grey),
            flag(q.local),
            q.unit(l),
            &number(q.rate),
            &number(q.limit),
            &number(q.annual),
            &number(q.standard),
            q.state.label(l),
            d.map(|v| v.name.as_str()).unwrap_or(""),
            &number(d.and_then(|v| v.rate)),
            flag(d.and_then(|v| v.dual)),
            q.product.label(l),
            &q.proof(),
        ])?;
    }
    fixtures.flush()?;
    let mut totals = csv("Wasserbilanz.csv")?;
    totals.write_record([
        l.t("Zelle", "Cella"),
        l.t("Art", "Tipo"),
        l.t("Wert", "Valore"),
        l.t("Kontrollwert", "Riscontro"),
        status,
    ])?;
    for (fields, kind) in [
        (&b.inputs, l.t("Eingabe", "Dato")),
        (&b.values, l.t("Ergebnis", "Risultato")),
    ] {
        for (addr, v) in fields {
            let check = b.checks.iter().find(|q| q.cell == *addr);
            let value = if let Some(x) = v.number() {
                number(Some(x))
            } else {
                v.display()
            };
            totals.write_record([
                addr.as_str(),
                kind,
                &value,
                &number(check.map(|c| c.expected)),
                check
                    .map(|c| if c.equal { "=" } else { "≠" })
                    .unwrap_or_default(),
            ])?;
        }
    }
    for (addr, msg) in &b.errors {
        totals.write_record([addr.as_str(), l.t("Fehler", "Errore"), msg.as_str(), "", ""])?;
    }
    for check in b.checks.iter().filter(|s| s.actual.is_none()) {
        totals.write_record([
            check.cell.as_str(),
            l.t("Leer", "Vuoto"),
            "",
            &number(Some(check.expected)),
            "≠",
        ])?;
    }
    totals.write_record([
        "I79/J79",
        l.t("Verbesserung %", "Miglioramento %"),
        &number(b.improvement_pct),
        &number(b.displayed_pct),
        b.index().label(l),
    ])?;
    totals.flush()?;
    Ok(())
}
