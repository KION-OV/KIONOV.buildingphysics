use super::*;
fn n(v: Option<f64>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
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
    let mut f = csv("Beleuchtung.csv")?;
    f.write_record([
        l.t("Monat", "Mese"),
        "M7",
        "M8",
        "M11",
        "m²",
        "LENI kWh/m²",
        l.t("Standard kWh", "Standard kWh"),
        "I12 kWh",
        "J12 kWh",
        l.t("Ansatz kWh/m²", "Consumo kWh/m²"),
        l.t("Energieträger kWh", "Vettori kWh"),
        "QS kWh",
    ])?;
    let m = &b.lighting;
    for i in 0..=12 {
        let annual = i == 12;
        let annual_only = |x: Option<f64>| n(x.filter(|_| annual));
        f.write_record([
            if annual {
                l.t("Jahr", "Anno").to_string()
            } else {
                (i + 1).to_string()
            },
            m.profile.to_string(),
            m.control.to_string(),
            m.lamps.to_string(),
            n(m.area),
            n(if annual { m.leni } else { m.standard[i] }),
            n(if annual { m.expected() } else { m.monthly(i) }),
            annual_only(m.manual),
            annual_only(m.annual),
            annual_only(m.specific()),
            annual_only(m.carrier),
            n(b.monthly(false, i, "QS")),
        ])?;
    }
    f.flush()?;
    let mut f = csv("Erzeugung.csv")?;
    f.write_record([
        l.t("Dienst", "Servizio"),
        l.t("Größe", "Grandezza"),
        l.t("Einheit", "Unità"),
        l.t("Standort", "Località"),
        l.t("Vergleichsklima", "Clima di confronto"),
    ])?;
    for (tag, rows) in [("H+W", b.heat_rows(l)), ("C", b.cool_rows(l))] {
        for (name, unit, a, d) in rows {
            f.write_record([tag, name, unit, &n(a), &n(d)])?;
        }
    }
    if b.active() {
        f.write_record([
            "H+W+C",
            l.t("KWK-Strom gesamt", "Elettricità totale da cogenerazione"),
            "kWh/a",
            &n(b.electricity('I')),
            &n(b.electricity('J')),
        ])?;
    }
    f.flush()?;
    let mut f = csv("Erzeugungspruefung.csv")?;
    f.write_record([
        "ID",
        l.t("Prüfung", "Verifica"),
        l.t("Wert", "Valore"),
        l.t("Vergleich", "Confronto"),
        l.t("Ergebnis", "Esito"),
    ])?;
    for c in &b.checks {
        f.write_record([
            c.key.as_str(),
            &c.label(l),
            &n(c.observed),
            &n(c.expected),
            c.status.label(l),
        ])?;
    }
    for c in &b.missing {
        f.write_record(["missing", c.as_str(), "", "", Status::Missing.label(l)])?;
    }
    f.flush()?;
    if b.has_months() {
        let mut f = csv("Kaeltemonate.csv")?;
        f.write_record([
            l.t("Klima", "Clima"),
            l.t("Monat", "Mese"),
            "L38",
            l.t("Bedarf", "Fabbisogno"),
            l.t("Kälte", "Freddo"),
            l.t("Zusatzkälte", "Integrazione"),
            l.t("Ungedeckt", "Non coperto"),
            l.t("Strom erzeugt", "Elettricità prodotta"),
            l.t("Aufwand", "Energia in ingresso"),
            l.t("Aufwand Zusatzanlage", "Energia integrazione"),
            l.t("Wärme Absorber", "Calore assorbitore"),
            l.t("In Jahressumme", "Nel totale annuo"),
            l.t("Einheit", "Unità"),
        ])?;
        for (side, id) in [(false, "I"), (true, "J")] {
            for i in 0..=12 {
                let mut row = vec![
                    id.to_string(),
                    if i < 12 {
                        (i + 1).to_string()
                    } else {
                        l.t("Jahr", "Anno").to_string()
                    },
                    b.cooling.to_string(),
                ];
                row.extend(b.period(side, i).values().map(n));
                row.push(if i == 12 {
                    String::new()
                } else {
                    u8::from(summer((i + 1) as u8)).to_string()
                });
                row.push("kWh".to_string());
                f.write_record(row)?;
            }
        }
        f.flush()?;
        if !b.limits.is_empty() {
            let mut f = csv("Kaelteleistung.csv")?;
            f.write_record([
                l.t("Klima", "Clima"),
                l.t("Monat", "Mese"),
                "L38",
                l.t("Zeile", "Riga"),
                l.t("Leistungszelle", "Cella potenza"),
                "kW",
                "N h",
                l.t("Faktorspalte", "Colonna fattore"),
                l.t("Faktor", "Fattore"),
                l.t("Grenzspalte", "Colonna limite"),
                l.t("Obergrenze kWh", "Limite kWh"),
                l.t("Erzeugung kWh", "Produzione kWh"),
                l.t("Ungedeckt kWh", "Non coperto kWh"),
                l.t("Rechenprobe J42 kW", "Prova J42 kW"),
                l.t("Bedarf OV kWh", "Fabbisogno OV kWh"),
                l.t("Prüfung", "Verifica"),
            ])?;
            for (side, id) in [(false, "I"), (true, "J")] {
                for month in 4..=8 {
                    let mut row = vec![
                        id.to_string(),
                        (month + 1).to_string(),
                        b.cooling.to_string(),
                    ];
                    if let Some(q) = b.capacity(side, month) {
                        row.extend([
                            q.row.to_string(),
                            q.cell.to_string(),
                            q.power.to_string(),
                            q.hours.to_string(),
                            q.factor_column.to_string(),
                            q.factor.to_string(),
                            q.limit_column.to_string(),
                            q.available.to_string(),
                            q.delivered.to_string(),
                            q.missing.to_string(),
                            n(q.trial_kw),
                            q.demand.to_string(),
                            "ok".to_string(),
                        ]);
                    } else {
                        row.resize(15, String::new());
                        row.push("unavailable".to_string());
                    }
                    f.write_record(row)?;
                }
            }
            f.flush()?;
        }
    }
    if b.heating {
        let mut f = csv("BHKW.csv")?;
        let mut header = vec![l.t("Zeile", "Riga")];
        header.extend([
            "C kW", "D kW", "E kWh", "F kWh", "G h", "H kW", "I h", "J kWh", "K kW", "L kW",
            "M kWh", "N kWh", "O", "P kW", "Q kWh",
        ]);
        f.write_record(header)?;
        for r in CURVE {
            f.write_record(
                std::iter::once(r.to_string()).chain(('C'..='Q').map(|c| n(b.point(c, r)))),
            )?;
        }
        f.flush()?;
    }
    Ok(())
}
