use super::*;
pub fn reason(code: &str, l: Lang) -> &'static str {
    match code {
        "unknown" => l.t("System fehlt", "Sistema mancante"),
        "row" => l.t(
            "Fenster fehlt in der Berechnung",
            "Finestra assente nel calcolo",
        ),
        "season" => l.t(
            "Winter- und Sommerwerte prüfen",
            "Verificare i dati invernali ed estivi",
        ),
        "outside" => l.t(
            "Kein anrechenbarer Sonnenschutz",
            "Nessuna schermatura idonea",
        ),
        "g" => l.t("gtot als Glaswert prüfen", "Verificare gtot del vetro"),
        "glass" => l.t("Verglasung prüfen", "Verificare vetro"),
        "projection" => l.t("Auskragung fehlt", "Aggetto mancante"),
        "detailed" => l.t("Detailliert rechnen", "Calcolo dettagliato necessario"),
        "obstruction" => l.t(
            "Auskragung ohne Hindernis nachweisen",
            "Verificare aggetto senza ostacoli",
        ),
        "closed" => l.t(
            "gtot geschlossen prüfen",
            "Verificare gtot a schermo chiuso",
        ),
        "device" => l.t("Produktdaten fehlen", "Dati prodotto mancanti"),
        "optics" => l.t(
            "Absorption und Transmission ergänzen",
            "Completare assorbimento e trasmissione",
        ),
        "panes" => l.t("Mindestens drei Scheiben", "Almeno tre lastre"),
        "coating" => l.t(
            "IR 3+5 oder 2+5 mit g außen ≤ 0,40",
            "IR 3+5 o 2+5 con g esterno ≤ 0,40",
        ),
        "edge" => "Warm Edge",
        "reflection" => l.t("Reflexion ≥ 80 %", "Riflessione ≥ 80 %"),
        "lab" => l.t("Notifizierte Prüfstelle", "Laboratorio notificato"),
        "monitor" => l.t("Fremdüberwachung", "Sorveglianza esterna"),
        "limit" => l.t("Grenzwert gtot", "Limite gtot"),
        _ => "–",
    }
}
pub(in crate::klimahaus::static137::review) fn write(
    dir: &Path,
    audit: &Audit,
    r: &Review,
    l: Lang,
) -> Result<()> {
    let Some(s) = &r.sun else { return Ok(()) };
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Sonnenschutz.csv"))?;
    list.write_record([
        "ID",
        l.t("Raum", "Vano"),
        l.t("Zeile", "Riga"),
        l.t("Azimut °", "Azimut °"),
        l.t("Richtung", "Orientamento"),
        l.t("System", "Sistema"),
        l.t("Ersetzt", "Sostituita"),
        l.t("Bauauflage", "Vincolo"),
        "g",
        "ggl+sh",
        "gtot H",
        "gtot C",
        l.t("Nachweis gtot", "Verifica gtot"),
        l.t("Grenze", "Limite"),
        l.t("System erfüllt", "Conformità sistema"),
        l.t("Anforderung Fenster", "Requisito finestra"),
        l.t("Hinweise System", "Note sistema"),
        l.t("Winter A.12", "Inverno A.12"),
        "P m",
        "a m",
        "P' L m",
        "b' L m",
        "P' R m",
        "b' R m",
        "R m",
        "S m",
        l.t("Quelle", "Fonte"),
    ])?;
    let n = |x: Option<f64>| x.map(|v| l.num(v, 8)).unwrap_or_default();
    let flag = |x: Option<bool>| {
        x.map(|v| {
            if v {
                l.t("Ja", "Sì")
            } else {
                l.t("Nein", "No")
            }
            .to_string()
        })
        .unwrap_or_default()
    };
    for q in &s.entries {
        let m = audit.sun.windows.get(&q.id).cloned().unwrap_or_default();
        let mut row = vec![
            format!("F-{}", q.id),
            format!("R{}", q.zone),
            q.row.map(|v| v.to_string()).unwrap_or_default(),
            n(q.azimuth),
            compass(q.direction, l).to_owned(),
            q.kind.label(l).to_owned(),
            flag(m.replaced),
            flag(Some(m.constrained)),
            n(q.g),
            n(q.closed),
            n(q.winter),
            n(q.summer),
            n(q.proof()),
            n(q.limit),
            q.outcome.label(l).into(),
            q.requirement.label(l).into(),
            q.reasons
                .iter()
                .map(|k| reason(k, l))
                .collect::<Vec<_>>()
                .join(" · "),
            if q.kind == Kind::Unknown {
                String::new()
            } else {
                flag(q.winter_shade)
            },
        ];
        for pr in [m.top, m.left, m.right, m.obstruction] {
            row.push(n((pr.depth > 0.).then_some(pr.depth)));
            row.push(n((pr.depth > 0.).then_some(pr.gap)));
        }
        row.push(m.reference);
        list.write_record(row)?;
    }
    list.flush()?;
    Ok(())
}
