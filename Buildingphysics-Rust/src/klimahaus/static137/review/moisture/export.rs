use super::*;
pub(in super::super) fn write(
    dir: &Path,
    cfg: &Survey,
    summary: Option<&Summary>,
    l: Lang,
) -> Result<()> {
    let Some(s) = summary else { return Ok(()) };
    if cfg.empty() {
        return Ok(());
    }
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Feuchteschutz.csv"))?;
    list.write_record([
        "ID",
        l.t("Positionen", "Posizioni"),
        l.t("Aufbau", "Stratigrafia"),
        l.t("Betroffen", "Interessato"),
        l.t("Erforderlich", "Richiesto"),
        l.t("Außendaten", "Dati esterni"),
        l.t("Nutzung", "Utilizzo"),
        l.t("Klimaquelle", "Origine dati climatici"),
        l.t("Grenze g/m²", "Limite g/m²"),
        l.t("Spitze g/m²", "Massimo g/m²"),
        l.t("Rest g/m²", "Residuo g/m²"),
        l.t("Prüfung", "Verifica"),
        l.t("Hinweise", "Avvisi"),
        l.t("Nachweis", "Prova"),
        l.t("WDVS Ausführung", "Posa ETICS"),
        "ETA",
    ])?;
    let mut flow = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Tauwasser.csv"))?;
    flow.write_record([
        "ID",
        l.t("Pfad", "Percorso"),
        "%",
        l.t("Monat", "Mese"),
        "Te °C",
        "φe %",
        "Ti °C",
        "φi %",
        l.t("Anfall g/m²", "Formazione g/m²"),
        l.t("Verdunstung g/m²", "Evaporazione g/m²"),
        l.t("Summe g/m²", "Totale g/m²"),
    ])?;
    let mut point = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Dampfdruck.csv"))?;
    point.write_record([
        "ID",
        l.t("Pfad", "Percorso"),
        l.t("Monat", "Mese"),
        l.t("Ebene", "Piano"),
        l.t("Schicht", "Strato"),
        l.t("Material", "Materiale"),
        "x mm",
        "sd m",
        "T °C",
        "p Pa",
        "psat Pa",
        l.t("Vorrat g/m²", "Accumulo g/m²"),
    ])?;
    let flag = |v: Option<bool>| {
        match v {
            Some(true) => l.t("ja", "sì"),
            Some(false) => l.t("nein", "no"),
            None => "–",
        }
        .to_owned()
    };
    let f = |v: f64| l.num(v, 8);
    for v in &s.elements {
        let q = cfg.elements.get(&v.key).cloned().unwrap_or_default();
        let data = if !v.outdoor && q.boundary.is_some() {
            l.t("Bauteil", "Elemento")
        } else if !v.outdoor {
            l.t("Angrenzender Raum oder Boden", "Vano adiacente o terreno")
        } else if cfg.outside.is_some() {
            l.t("Monatswerte", "Valori mensili")
        } else {
            "ProCasaClima"
        };
        let why = v
            .reasons
            .iter()
            .map(|k| reason(k, l))
            .collect::<Vec<_>>()
            .join(" · ");
        list.write_record([
            v.key.clone(),
            v.positions.join(", "),
            q.system.label(l).into(),
            flag(v.affected),
            flag(v.required),
            data.into(),
            cfg.interior.label(l).into(),
            s.source.clone(),
            f(v.limit),
            v.peak().map(f).unwrap_or_default(),
            v.remaining().map(f).unwrap_or_default(),
            v.outcome.label(l).into(),
            why,
            q.reference,
            q.installation,
            q.eta,
        ])?;
        for (i, y) in v.years.iter().enumerate() {
            let id = (i + 1).to_string();
            for m in &y.months {
                let b = m.boundary;
                flow.write_record([
                    v.key.clone(),
                    id.clone(),
                    f(y.section.fraction * 100.),
                    m.month.to_string(),
                    f(b.te),
                    f(b.rh_e),
                    f(b.ti),
                    f(b.rh_i),
                    f(m.condensed),
                    f(m.evaporated),
                    f(m.total),
                ])?;
                for (j, p) in y.section.nodes.iter().enumerate() {
                    let name = if p.layer > 0 {
                        y.section.layers[p.layer - 1].name.clone()
                    } else {
                        String::new()
                    };
                    point.write_record([
                        v.key.clone(),
                        id.clone(),
                        m.month.to_string(),
                        j.to_string(),
                        p.layer.to_string(),
                        name,
                        f(p.mm),
                        f(p.sd),
                        f(m.temperature[j]),
                        f(m.pressure[j]),
                        f(saturation(m.temperature[j])),
                        f(m.stores[j]),
                    ])?;
                }
            }
        }
    }
    point.flush()?;
    flow.flush()?;
    list.flush()?;
    Ok(())
}
