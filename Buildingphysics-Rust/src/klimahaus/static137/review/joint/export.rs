use super::*;

fn ledger(dir: &Path, s: &Summary, l: Lang) -> Result<()> {
    let Some(b) = &s.balance else {
        return Ok(());
    };
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Waermebrueckenbilanz.csv"))?;
    list.write_record([
        l.t("Blatt", "Foglio"),
        l.t("Zeile", "Riga"),
        l.t("Zelle L", "Cella L"),
        l.t("Zelle ψ", "Cella ψ"),
        l.t("Anzahl", "Numero"),
        l.t("Positionen", "Nodi"),
        l.t("L Modell m", "L modello m"),
        l.t("ψ × L Modell W/K", "ψ × L modello W/K"),
        l.t("L Eingabe m", "L dato m"),
        l.t("ψ Eingabe W/(mK)", "ψ dato W/(mK)"),
        l.t("ψ × L Eingabe W/K", "ψ × L dato W/K"),
        l.t("Prüfung", "Verifica"),
    ])?;
    let n = |q: Option<f64>| q.map(|x| x.to_string()).unwrap_or_default();
    for p in &b.postings {
        let [m, k] = p.addresses();
        list.write_record([
            p.sheet().into(),
            p.row.to_string(),
            m,
            k,
            p.ids.len().to_string(),
            p.ids.join(", "),
            n(Some(p.length_m)),
            n(Some(p.linear_w_k)),
            n(p.input_m),
            n(p.input_psi),
            n(p.input_w_k()),
            if p.agrees {
                "OK".into()
            } else {
                l.t("Prüfen", "Verificare").into()
            },
        ])?;
    }
    for key in &b.unrelated {
        list.write_record([
            key.as_str(),
            "",
            "",
            "",
            "0",
            "",
            "",
            "",
            "",
            "",
            "",
            l.t("Keine Zuordnung", "Nessuna associazione"),
        ])?;
    }
    list.flush()?;
    Ok(())
}

pub(in crate::klimahaus::static137::review) fn write(
    dir: &Path,
    cfg: &Audit,
    r: &Review,
    l: Lang,
) -> Result<()> {
    let Some(s) = &r.joints else { return Ok(()) };
    ledger(dir, s, l)?;
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Anschlusspruefung.csv"))?;
    list.write_record([
        "ID",
        l.t("Detail", "Dettaglio"),
        l.t("Typ", "Tipo"),
        l.t("Räume", "Locali"),
        l.t("Bauteile", "Elementi"),
        "m",
        "ψ W/(mK)",
        "ψ × L W/K",
        l.t("Ansatz", "Criterio"),
        l.t("Quelle ψ", "Fonte ψ"),
        l.t("Blatt", "Foglio"),
        l.t("Zeile", "Riga"),
        l.t("Eingriff", "Intervento"),
        l.t("Nachweis", "Verifica"),
        l.t("Zone", "Zona"),
        "Te min °C",
        "Ti °C",
        "Te °C",
        "Rsi",
        "Rse",
        l.t("Rsi Vorgabe", "Rsi prescritto"),
        "θsi °C",
        "θsi min °C",
        "fRsi",
        "% RH",
        "W/m",
        "Status",
        l.t("Hinweise", "Note"),
        l.t("Fundstelle", "Riferimento"),
        "SHA256 Detail",
        "SHA256 ID",
    ])?;
    let n = |q: Option<f64>| q.map(|x| l.num(x, 8)).unwrap_or_default();
    for row in &s.rows {
        let q = &row.link;
        let d = cfg.joints.proof(q);
        let sheet = if q.row.is_none() {
            ""
        } else if q.ground {
            "calc boden-terr(det)"
        } else {
            BRIDGE
        };
        list.write_record([
            q.id.clone(),
            q.detail.clone(),
            q.kind.name(l == Lang::It).into(),
            q.rooms(),
            q.parts.join(", "),
            n(Some(q.metres)),
            n(q.psi),
            n(q.psi.map(|x| x * q.metres)),
            q.origin.label(l).into(),
            q.source.clone(),
            sheet.into(),
            q.row.map(|r| r.to_string()).unwrap_or_default(),
            row.work.label(l).into(),
            row.method.label(l).into(),
            s.zone.clone(),
            n(s.coldest),
            n(d.interior),
            n(d.exterior),
            n(d.rsi),
            n(d.rse),
            n(Some(row.required_rsi)),
            n(row.surface),
            n(row.minimum),
            n(row.f_rsi),
            n(d.relative_humidity),
            n(d.watts_per_m),
            row.outcome.label(l).into(),
            row.reasons
                .iter()
                .map(|k| reason(k, l))
                .collect::<Vec<_>>()
                .join(" · "),
            d.reference,
            q.token.clone(),
            q.place.clone(),
        ])?;
    }
    list.flush()?;
    if s.rows.iter().any(|r| r.link.resolution.is_some()) {
        let mut file = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(dir.join("A11.csv"))?;
        file.write_record([
            "ID",
            l.t("Detail", "Dettaglio"),
            l.t("Abzug", "Esclusione"),
            l.t("Befund", "Esito"),
            "m",
            "ψ₀ W/(mK)",
            "ψ₀ × L W/K",
            l.t("Ursprung", "Origine"),
            l.t("Zeile vorher", "Riga iniziale"),
            l.t("Zeile nachher", "Riga finale"),
            "θsi °C",
            "θsi min A.11 °C",
            l.t("Klasse vorher", "Classe iniziale"),
            l.t("Klasse im Prüflauf", "Classe di verifica"),
            l.t("Beleg", "Documento"),
            "SHA256 PDF",
            "SHA256 ID",
        ])?;
        for row in &s.rows {
            let q = &row.link;
            let Some(d) = &q.resolution else { continue };
            let idx = |v: Option<usize>| v.map(|a| a.to_string()).unwrap_or_default();
            file.write_record([
                q.id.clone(),
                q.detail.clone(),
                if d.applied() {
                    l.t("Ja", "Sì")
                } else {
                    l.t("Nein", "No")
                }
                .into(),
                d.state.label(l).into(),
                n(Some(q.metres)),
                n(d.original_psi),
                n(d.original_psi.map(|v| v * q.metres)),
                d.original_origin.label(l).into(),
                idx(d.original_row),
                idx(q.row),
                n(row.surface),
                n(Some(d.minimum)),
                d.original_class.clone(),
                d.trial_class.clone().unwrap_or_default(),
                d.key.clone(),
                d.report_sha256.clone().unwrap_or_default(),
                q.place.clone(),
            ])?;
        }
        file.flush()?;
    }
    Ok(())
}
