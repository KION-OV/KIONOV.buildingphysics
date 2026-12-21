use super::*;
fn n(v: Option<f64>) -> String {
    v.map(|x| x.to_string().replace('.', ","))
        .unwrap_or_default()
}
fn value(v: f64) -> String {
    n(Some(v))
}
fn values(impact: Option<Impact>) -> [String; 4] {
    std::array::from_fn(|i| n(impact.map(|v| v.values()[i])))
}

pub(in crate::klimahaus::static137) fn write(
    dir: &Path,
    report: Option<&Balance>,
    products: Option<&review::products::Summary>,
    l: Lang,
) -> Result<()> {
    let Some(b) = report else { return Ok(()) };
    let csv = |file: &str| {
        csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(dir.join(file))
    };
    let mut surfaces = csv("Umweltflaechen.csv")?;
    surfaces.write_record([
        l.t("Feld", "Cella"),
        "ID",
        l.t("Aufbau", "Stratigrafia"),
        l.t("Brutto m²", "Lorda m²"),
        l.t("Öffnungen m²", "Aperture m²"),
        l.t("Opak m²", "Opaca m²"),
    ])?;
    for a in &b.surfaces {
        surfaces.write_record([
            &a.field,
            &a.id,
            &a.assembly,
            &value(a.gross),
            &value(a.openings),
            &value(a.net),
        ])?;
    }
    surfaces.flush()?;
    let mut entries = csv("Umweltbilanz.csv")?;
    let mut header = vec![
        "ID",
        l.t("Bauteil", "Elemento"),
        l.t("Produkt", "Prodotto"),
        l.t("Material", "Materiale"),
        l.t("Position", "Posizione"),
        l.t("Fläche m²", "Superficie m²"),
        l.t("Dicke mm", "Spessore mm"),
        l.t("Rohdichte kg/m³", "Massa volumica kg/m³"),
        l.t("Anteil", "Quota"),
        l.t("Menge", "Quantità"),
        l.t("Einheit", "Unità"),
        l.t("Erklärt a", "Dichiarata a"),
        l.t("Angesetzt a", "Applicata a"),
        l.t("Ersatz", "Sostituzioni"),
        l.t("Ersatz getrennt", "Sostituzioni separate"),
    ]
    .into_iter()
    .map(str::to_string)
    .collect::<Vec<_>>();
    for phase in [
        l.t("Je Einheit", "Per unità"),
        "A1–A3",
        "100 a",
        l.t("100 a getrennt", "100 a separate"),
    ] {
        for indicator in [
            "GWP kg CO₂e",
            "GWP process kg CO₂e",
            "AP kg SO₂e",
            "PENRT MJ",
        ] {
            header.push(format!("{phase} {indicator}"));
        }
    }
    header.push(l.t("Quelle", "Fonte").into());
    header.push(l.t("Felder", "Celle").into());
    entries.write_record(header)?;
    for v in &b.entries {
        let mut row = vec![
            v.key.clone(),
            v.part.title(l).into(),
            v.product.clone(),
            v.name.clone(),
            v.location.clone(),
            n(v.area),
            n(v.thickness_mm),
            n(v.density),
            n(v.share),
            value(v.quantity),
            v.unit.clone(),
            n(v.declared_years),
            n(v.applied_years),
            n(v.replacements.map(f64::from)),
            n(v.separate_replacements.map(f64::from)),
        ];
        for impact in [v.factors, v.production, v.lifecycle, v.separate] {
            row.extend(values(impact));
        }
        row.push(v.source.clone());
        row.push(v.fields.join(" · "));
        entries.write_record(row)?;
    }
    entries.flush()?;
    let mut checks = csv("Umweltvergleich.csv")?;
    checks.write_record([
        "Nature",
        l.t("Kenngröße", "Grandezza"),
        l.t("Einheit", "Unità"),
        l.t("Mengenrechnung", "Computo"),
        "1.3.7",
        l.t("Abweichung", "Scarto"),
        l.t("Einzeltausch", "Sostituzioni separate"),
        l.t("Prüfung", "Verifica"),
    ])?;
    for q in &b.checks {
        let separate = match q.cell.as_str() {
            "L15" => b.separate.map(|v| v.gwp),
            "L17" => b.separate.map(|v| v.process),
            "L19" => b.separate.map(|v| v.ap),
            "L13" => b.separate.map(|v| v.penrt),
            "B22" => b.separate_specific,
            _ => None,
        };
        let status = if q.equal {
            "OK"
        } else if q.expected.is_none() || q.actual.is_none() {
            l.t("Offen", "In sospeso")
        } else {
            l.t("Prüfen", "Verificare")
        };
        checks.write_record([
            &q.cell,
            q.title(l),
            q.unit(),
            &n(q.expected),
            &n(q.actual),
            &n(q.expected.zip(q.actual).map(|(x, y)| x - y)),
            &n(separate),
            status,
        ])?;
    }
    checks.flush()?;
    if let Some(report) = b.contributions(products) {
        let mut file = csv("Umweltbeitraege.csv")?;
        file.write_record([
            l.t("Rang", "Posizione"),
            l.t("Produkt", "Prodotto"),
            l.t("Einträge", "Voci"),
            l.t("Beheizte Nettofläche m²", "Superficie netta riscaldata m²"),
            "A1–A3 GWP kg CO₂e",
            "A1–A3 GWP process kg CO₂e",
            "A1–A3 AP kg SO₂e",
            "A1–A3 PENRT MJ",
            "100 a GWP kg CO₂e",
            "100 a GWP process kg CO₂e",
            "100 a AP kg SO₂e",
            "100 a PENRT MJ",
            l.t("Beitrag A1–A3", "Contributo A1–A3"),
            l.t("Beitrag Ersatz", "Contributo sostituzioni"),
            l.t(
                "Beitrag 100 a ohne Konstanten und Bonus",
                "Contributo 100 a senza costanti e bonus",
            ),
            l.t(
                "Positionen in Umweltbilanz.csv ab 1",
                "Voci in Umweltbilanz.csv da 1",
            ),
        ])?;
        for (i, g) in report.groups.iter().enumerate() {
            let mut cells = vec![
                (i + 1).to_string(),
                g.product.clone(),
                g.members.len().to_string(),
                value(report.net),
            ];
            cells.extend(values(Some(g.production)));
            cells.extend(values(Some(g.lifecycle)));
            cells.extend([value(g.first), value(g.points - g.first), value(g.points)]);
            cells.push(
                g.members
                    .iter()
                    .map(|n| (n + 1).to_string())
                    .collect::<Vec<_>>()
                    .join(" · "),
            );
            file.write_record(cells)?;
        }
        file.flush()?;
    }
    Ok(())
}
