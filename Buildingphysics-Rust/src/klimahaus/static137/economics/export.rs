use super::*;
/// Each delta uses the first variant in the study, never the active UI tab.
pub(in crate::klimahaus::static137) fn compare_variants(
    dir: &Path,
    data: &[(&str, Balance, bool)],
    l: Lang,
) -> Result<()> {
    let Some((_, first, _)) = data.first() else {
        return Ok(());
    };
    let mut f = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Kostenvergleich.csv"))?;
    f.write_record([
        "ID",
        l.t("Variante", "Variante"),
        l.t("Angaben vollständig", "Dati completi"),
        l.t("Excel stimmt", "Riscontro Excel"),
        l.t("Ansätze wie V01", "Ipotesi come V01"),
        l.t("Jahre", "Anni"),
        l.t("Realzins", "Tasso reale"),
        "m²",
        l.t("Investition €", "Investimento €"),
        l.t("Ersatz €", "Sostituzioni €"),
        l.t("Restwert €", "Valore residuo €"),
        l.t("Eigentümer €", "Proprietario €"),
        l.t("Betrieb €", "Esercizio €"),
        l.t("Energie €", "Energia €"),
        l.t("Gutschriften €", "Accrediti €"),
        l.t("Nutzer €", "Occupante €"),
        l.t("Gesamt €", "Totale €"),
        "€/m²",
        l.t("Annuität €/a", "Annualità €/a"),
        l.t("Δ Eigentümer €", "Δ Proprietario €"),
        l.t("Δ Nutzer €", "Δ Occupante €"),
        l.t("Δ zu V01 €", "Δ da V01 €"),
        l.t("Δ zu V01 €/m²", "Δ da V01 €/m²"),
    ])?;
    for (idx, (name, b, verified)) in data.iter().enumerate() {
        let same = first.same_basis(b);
        let enabled = same && first.complete() && b.complete();
        let delta =
            |a: Option<f64>, z: Option<f64>| n(a.zip(z).filter(|_| enabled).map(|(x, y)| y - x));
        f.write_record([
            format!("V{:02}", idx + 1),
            literal(name),
            b.complete().to_string(),
            verified.to_string(),
            same.to_string(),
            b.years.map(|v| v.to_string()).unwrap_or_default(),
            n(b.real_rate),
            n(b.area),
            n(b.initial),
            n(b.replacements),
            n(b.residual),
            n(b.owner),
            n(b.operation),
            n(b.energy),
            n(b.credits),
            n(b.user),
            n(b.total),
            n(b.specific),
            n(b.annuity),
            delta(first.owner, b.owner),
            delta(first.user, b.user),
            delta(first.total, b.total),
            delta(first.specific, b.specific),
        ])?;
    }
    f.flush()?;
    Ok(())
}
fn n(v: Option<f64>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}
fn literal(v: &str) -> String {
    if v.trim_start().starts_with(['=', '+', '-', '@']) {
        format!("'{v}")
    } else {
        v.to_owned()
    }
}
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
    let mut f = csv("Gesamtkosten.csv")?;
    f.write_record([
        l.t("Zelle", "Cella"),
        l.t("Anteil", "Quota"),
        l.t("Kostenart", "Voce"),
        l.t("Basis", "Base"),
        l.t("Einheit", "Unità"),
        l.t("Preisentwicklung", "Crescita prezzi"),
        l.t("Abzinsung", "Attualizzazione"),
        l.t("Barwertfaktor", "Fattore di attualizzazione"),
        l.t("Barwert €", "Valore attuale €"),
    ])?;
    let owner = l.t("Eigentümer", "Proprietario");
    let user = l.t("Nutzer", "Occupante");
    let total = l.t("Gesamt", "Totale");
    for v in &b.lines {
        let capital = v.row < 26;
        f.write_record([
            format!("{}{}", if capital { 'K' } else { 'L' }, v.row),
            if capital { owner } else { user }.into(),
            label(v.row, l).into(),
            n(v.base),
            if capital { "€" } else { "€/a" }.into(),
            n(v.growth),
            n(v.discount),
            n(v.factor),
            n(v.present),
        ])?;
    }
    for (src, name, val) in [
        ("N41", owner, b.owner),
        ("O41", user, b.user),
        ("R45", total, b.total),
    ] {
        f.write_record([src, name, total, "", "", "", "", "", &n(val)])?;
    }
    f.flush()?;
    let mut f = csv("Investitionen.csv")?;
    f.write_record([
        l.t("Zeile", "Riga"),
        l.t("Bereich", "Ambito"),
        l.t("Bezeichnung", "Descrizione"),
        l.t("Preis €", "Prezzo €"),
        l.t("Menge", "Quantità"),
        l.t("Lebensdauer a", "Durata a"),
        l.t("Investition €", "Investimento €"),
    ])?;
    for v in &b.items {
        f.write_record([
            v.row.to_string(),
            label(group(v.row), l).into(),
            literal(&v.name),
            n(v.unit),
            n(v.amount),
            v.years.map(|x| x.to_string()).unwrap_or_default(),
            n(v.total),
        ])?;
    }
    f.flush()?;
    if !b.linked.is_empty() {
        let mut f = csv("Kostenmengen.csv")?;
        f.write_record([
            l.t("Zelle", "Cella"),
            l.t("Modellmenge", "Quantità di progetto"),
            l.t("Quelle", "Origine"),
            l.t("Einheit", "Unità"),
            l.t("Anteil", "Contributo"),
            l.t("Gesamt", "Totale"),
        ])?;
        for q in &b.linked {
            for (key, part) in &q.parts {
                f.write_record([
                    format!("{INVEST}!G{}", q.row),
                    q.basis.label(l).into(),
                    literal(key),
                    q.basis.unit().into(),
                    n(Some(*part)),
                    n(Some(q.total())),
                ])?;
            }
        }
        f.flush()?;
    }
    let mut f = csv("Betriebskosten.csv")?;
    f.write_record([
        l.t("Zeile", "Riga"),
        l.t("Bereich", "Ambito"),
        l.t("Bezeichnung", "Descrizione"),
        label(26, l),
        label(27, l),
        label(28, l),
        label(29, l),
        label(30, l),
        "h/a",
        "€/h",
        label(33, l),
        label(34, l),
        label(31, l),
        l.t("Nicht berücksichtigt €/a", "Esclusi €/a"),
        l.t("Berücksichtigt €/a", "Inclusi €/a"),
    ])?;
    for v in &b.running {
        let mut row = vec![
            v.row.to_string(),
            label(group(v.row), l).into(),
            literal(&v.name),
        ];
        row.extend(v.inputs.map(n));
        row.extend([n(v.labour), n(v.excluded()), n(v.annual)]);
        f.write_record(row)?;
    }
    f.flush()?;
    let mut f = csv("Ersatzkalender.csv")?;
    f.write_record([
        l.t("Jahr", "Anno"),
        l.t("Positionen", "Voci"),
        l.t("Basis €", "Base €"),
        l.t("Kaufpreis €", "Prezzo di acquisto €"),
        l.t("Restwert €", "Valore residuo €"),
        l.t("Abzinsung", "Attualizzazione"),
        l.t("Barwert €", "Valore attuale €"),
    ])?;
    for v in &b.calendar {
        f.write_record([
            v.year.to_string(),
            v.positions
                .iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(" "),
            v.base.to_string(),
            v.purchases.to_string(),
            v.residual.to_string(),
            v.discount.to_string(),
            v.present.to_string(),
        ])?;
    }
    f.flush()?;
    let mut f = csv("Stromkosten.csv")?;
    f.write_record([
        l.t("Monat", "Mese"),
        l.t("Verwendung", "Impiego"),
        l.t("Bedarf kWh", "Fabbisogno kWh"),
        l.t("Davon vor Ort erzeugt kWh", "Di cui prodotto in sito kWh"),
        l.t("Netzbezug kWh", "Prelievo dalla rete kWh"),
        "€/kWh",
        l.t("Netzbezug €", "Prelievo dalla rete €"),
    ])?;
    let p = b.parameter(12);
    for row in 4..=16 {
        for j in 0..5 {
            let q = |i: u8| b.num(ECON, &format!("{}{row}", (b'G' + i * 5 + j) as char));
            f.write_record([
                if row == 16 {
                    l.t("Jahr", "Anno").into()
                } else {
                    (row - 3).to_string()
                },
                label(39 + j as u32, l).into(),
                n(q(0)),
                n(q(1)),
                n(q(2)),
                n(p),
                n(q(2).zip(p).map(|(k, r)| k * r)),
            ])?;
        }
    }
    f.flush()?;
    let mut f = csv("Kostenannahmen.csv")?;
    f.write_record([
        l.t("Feld", "Campo"),
        l.t("Bezeichnung", "Nome"),
        l.t("Einheit", "Unità"),
        l.t("Eingabe", "Input"),
        l.t("Ansatz", "Valore"),
        l.t("Quelle", "Origine"),
    ])?;
    for v in &services::forms(services::BUDGET, l)[0].items {
        let col = v.cell.as_bytes()[0];
        let r: u32 = v.cell[1..].parse()?;
        let read = b.num(ECON, &v.cell);
        let used = if col == b'D' { b.parameter(r) } else { read };
        let source = if read.is_some() {
            l.t("Eingabe", "Input")
        } else if used.is_some() {
            l.t("Vorlage", "Modello")
        } else {
            "–"
        };
        f.write_record([
            v.cell.as_str(),
            &v.name,
            v.unit,
            &n(read.map(|x| x * v.scale())),
            &n(used.map(|x| x * v.scale())),
            source,
        ])?;
    }
    f.flush()?;
    let mut f = csv("Kostenstaende.csv")?;
    f.write_record([
        l.t("Zeile", "Riga"),
        l.t("Bezeichnung", "Descrizione"),
        "Qh kWh/(m²a)",
        "Qc kWh/(m²a)",
        "CO₂ kg/(m²a)",
        "EP kWh/(m²a)",
        "€",
        l.t("Klasse", "Classe"),
    ])?;
    for row in (45..=54).filter(|r| !b.record_free(*r)) {
        let mut line = vec![row.to_string()];
        line.extend(RECORD_COLS.into_iter().map(
            |col| match b.value(COST, &format!("{col}{row}")) {
                None => String::new(),
                Some(Input::Number(x)) => x.to_string(),
                Some(v) => literal(&v.display()),
            },
        ));
        f.write_record(line)?;
    }
    f.flush()?;
    let mut f = csv("Kostenpruefung.csv")?;
    f.write_record([
        l.t("Kontrolle", "Verifica"),
        "KIONOV",
        "1.3.7",
        l.t("Stimmt", "Conforme"),
    ])?;
    for v in &b.checks {
        f.write_record([v.id.clone(), n(v.expected), n(v.actual), v.ok.to_string()])?;
    }
    f.flush()?;
    Ok(())
}
