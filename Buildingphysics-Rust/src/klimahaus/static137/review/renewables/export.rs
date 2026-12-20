use super::*;
fn n(v: Option<f64>) -> String {
    v.map(|q| q.to_string()).unwrap_or_default()
}
pub fn write(dir: &Path, q: &Survey, report: Option<&Summary>, l: Lang) -> Result<()> {
    let Some(s) = report else { return Ok(()) };
    let csv = |name: &str| {
        csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(dir.join(name))
    };
    if let Some(d) = &s.electrical {
        let mut w = csv("Stromnachweis.csv")?;
        w.write_record([
            l.t("Bezugsgröße", "Parametro"),
            l.t("Wert", "Valore"),
            l.t("Einheit", "Unità"),
        ])?;
        w.write_record([
            "All. III B–C",
            d.details.location.label(l),
            d.details.reason.label(l),
        ])?;
        for (k, u, v) in d.rows(l) {
            w.write_record([k, &n(v), u])?;
        }
        for (k, v) in d.checks(l) {
            w.write_record([k, v.label(l), ""])?;
        }
        w.flush()?;
        if let Some(c) = &d.comparison {
            let mut f = csv("Referenzenergie.csv")?;
            f.write_record([
                "D.3",
                l.t("Vorhanden", "Presente"),
                "η",
                l.t("Bedarf kWh", "Fabbisogno kWh"),
                l.t("Hilfsenergie kWh", "Ausiliari kWh"),
                l.t("Referenz kWh", "Riferimento kWh"),
                l.t("Projekt kWh", "Progetto kWh"),
                "m²",
                l.t("Referenz kWh/m²a", "Riferimento kWh/m²a"),
                l.t("Projekt kWh/m²a", "Progetto kWh/m²a"),
                l.t("Prüfung", "Verifica"),
            ])?;
            for t in &c.services {
                f.write_record([
                    t.service.code(),
                    match t.present {
                        Some(true) => "1",
                        Some(false) => "0",
                        None => "",
                    },
                    &t.efficiency.to_string(),
                    &n(t.input),
                    &n(t.aux),
                    &n(t.reference),
                    &n(t.project),
                    "",
                    "",
                    "",
                    if t.conflict {
                        Outcome::Failed.label(l)
                    } else {
                        ""
                    },
                ])?;
            }
            f.write_record([
                "H+C+W",
                "",
                "",
                "",
                "",
                &n(c.reference),
                &n(c.project),
                &n(c.net_area),
                &n(c.reference_index),
                &n(c.project_index),
                c.outcome.label(l),
            ])?;
            f.flush()?;
        }
    }
    let mut flows = csv("Energiedienste.csv")?;
    let mut carriers = csv("Energietraeger.csv")?;
    let mut rec = csv("Rueckgewinnung.csv")?;
    let mut rates = csv("Erneuerbare.csv")?;
    let site = l.t("Klima", "Clima");
    let svc = l.t("Dienst", "Servizio");
    let row = l.t("Zeile", "Riga");
    let title = l.t("Bezeichnung", "Descrizione");
    let ok = l.t("Summen geprüft", "Totali verificati");
    flows.write_record([
        site,
        "ID",
        svc,
        row,
        l.t("Thermisch kWh/a", "Termica kWh/a"),
        l.t("Elektrisch kWh/a", "Elettrica kWh/a"),
        "EP nren kWh/a",
        "EP ren kWh/a",
        l.t(
            "Rückgewinnung und Umweltwärme kWh/a",
            "Recupero e calore ambiente kWh/a",
        ),
        "EP tot kWh/a",
        l.t("PV genutzt kWh/a", "FV usato kWh/a"),
        l.t("EP ren Netzstrom kWh/a", "EP ren elettricità di rete kWh/a"),
        "kg CO2e/a",
        ok,
        l.t("Solarwärme separat kWh/a", "Calore solare separato kWh/a"),
    ])?;
    carriers.write_record([
        site,
        "ID",
        svc,
        row,
        title,
        "kWh/a",
        "fp,nren",
        "fp,ren",
        "EP nren kWh/a",
        "EP ren kWh/a",
        "EP tot kWh/a",
        "kg CO2e/kWh",
        "kg CO2e/a",
        ok,
    ])?;
    rec.write_record([site, l.t("Zelle", "Cella"), title, "kWh/a", "EP ren"])?;
    for p in [&s.site, &s.comparison].into_iter().flatten() {
        let name = p.label(l);
        for f in &p.flows {
            let key = f.service.code();
            let label = f.service.label(l);
            let extra = p.recovery.for_service(f.service);
            flows.write_record([
                name,
                key,
                label,
                &f.row.to_string(),
                &f.heat.to_string(),
                &f.electricity.to_string(),
                &f.primary.nonrenewable.to_string(),
                &f.primary.renewable.to_string(),
                &extra.to_string(),
                &(f.primary.total() + extra).to_string(),
                &f.pv().to_string(),
                &f.grid().to_string(),
                &f.emissions.to_string(),
                &f.verified.to_string(),
                &f.solar().to_string(),
            ])?;
            for c in &f.carriers {
                carriers.write_record([
                    name,
                    key,
                    label,
                    &c.row.to_string(),
                    c.label(l),
                    &c.kwh.to_string(),
                    &c.factors.nonrenewable.to_string(),
                    &c.factors.renewable.to_string(),
                    &c.primary.nonrenewable.to_string(),
                    &c.primary.renewable.to_string(),
                    &c.primary.total().to_string(),
                    &c.emission_factor.to_string(),
                    &c.emissions.to_string(),
                    &c.verified.to_string(),
                ])?;
            }
        }
        for (col, (label, v)) in "CDEFGHIJ".chars().zip(p.recovery.sources(l)) {
            rec.write_record([
                name,
                &format!("{}!{col}{}", district::CARRIER, p.recovery.row),
                label,
                &v.to_string(),
                &(col != 'C').to_string(),
            ])?;
        }
    }
    flows.flush()?;
    carriers.flush()?;
    rec.flush()?;
    rates.write_record([
        "ID",
        svc,
        l.t("Methode", "Metodo"),
        "EP nren kWh/a",
        "EP ren kWh/a",
        "EP tot kWh/a",
        l.t("Direkt %", "Diretto %"),
        "EP nren FER kWh/a",
        "EP ren FER kWh/a",
        l.t("Anrechenbar kWh/a", "Ammissibile kWh/a"),
        l.t("Berechnet %", "Calcolato %"),
        l.t("Manuell %", "Manuale %"),
        "B.1 %",
        "B.1 min %",
        "B.1",
        "1.3.7 %",
        "1.3.7 min %",
        l.t("Eingriffsart", "Intervento"),
        l.t("Öffentlich", "Pubblico"),
    ])?;
    for f in &s.quotas {
        let req = f.requirement.as_ref();
        rates.write_record([
            f.basis.code(),
            f.basis.label(l),
            q.method.label(l),
            &n(f.direct.map(|v| v.nonrenewable)),
            &n(f.direct.map(|v| v.renewable)),
            &n(f.direct.map(Energy::total)),
            &n(f.direct.and_then(Energy::percent)),
            &n(f.adjusted.map(|v| v.nonrenewable)),
            &n(f.adjusted.map(|v| v.renewable)),
            &n(f.eligible),
            &n(f.calculated),
            &n(f.manual),
            &n(req.and_then(|v| v.value)),
            &n(req.map(|v| v.minimum)),
            req.map(|v| v.state.label(l)).unwrap_or_default(),
            &n(f.program),
            &n(f.program_minimum),
            s.intervention.label(l),
            &s.public.to_string(),
        ])?;
    }
    rates.flush()?;
    Ok(())
}
