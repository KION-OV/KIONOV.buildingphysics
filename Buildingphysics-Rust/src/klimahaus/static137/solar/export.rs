use super::*;
fn n(v: Option<f64>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}
pub(in crate::klimahaus::static137) fn write(
    dir: &Path,
    s: Option<&Balance>,
    l: Lang,
) -> Result<()> {
    let Some(s) = s else { return Ok(()) };
    let csv = |name: &str| {
        csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(dir.join(name))
    };
    if let Some(p) = &s.parking {
        let mut f = csv("Parkplatz.csv")?;
        f.write_record([
            l.t("Prüfung", "Verifica"),
            l.t("Wert", "Valore"),
            l.t("Einheit", "Unità"),
        ])?;
        f.write_record(["Art. 4.4 d", p.scope.label(l), p.outcome.label(l)])?;
        for (k, v) in p.flags(l) {
            f.write_record([
                k,
                match v {
                    Some(true) => "1",
                    Some(false) => "0",
                    None => "",
                },
                "",
            ])?;
        }
        for (k, u, v) in p.rows(l) {
            f.write_record([k, &n(v), u])?;
        }
        f.flush()?;
    }
    if let Some(c) = &s.pvgis {
        let mut m = csv("PVGIS.csv")?;
        m.write_record([
            l.t("Monat", "Mese"),
            "PVGIS kWh",
            "kWp",
            "PVGIS kWh/kWp",
            "1.3.7 kWh/kWp",
            "Δ kWh/kWp",
            l.t("Breite", "Latitudine"),
            l.t("Länge", "Longitudine"),
            "Azimut °",
            l.t("Neigung °", "Inclinazione °"),
            l.t("Standortabstand m", "Distanza m"),
            l.t("Prüfung", "Verifica"),
            "SHA-256",
        ])?;
        if let Some(v) = &c.report {
            for (i, energy) in v.months.iter().copied().chain([v.annual]).enumerate() {
                let value = energy / v.kw;
                let local = if i < 12 {
                    s.cell("G42")
                        .filter(|q| *q > 0.)
                        .and_then(|k| s.months.get(i)?.generated.map(|e| e / k))
                } else {
                    s.cell("N65")
                };
                let k = if i < 12 {
                    (i + 1).to_string()
                } else {
                    l.t("Jahr", "Anno").into()
                };
                m.write_record([
                    &k[..],
                    &energy.to_string(),
                    &v.kw.to_string(),
                    &value.to_string(),
                    &n(local),
                    &n(local.map(|q| q - value)),
                    &v.lat.to_string(),
                    &v.lon.to_string(),
                    &v.azimuth.to_string(),
                    &v.tilt.to_string(),
                    &n(c.distance_m),
                    c.state(l),
                    &c.source.sha256,
                ])?;
            }
        } else {
            m.write_record([
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                c.state(l),
                &c.source.sha256,
            ])?;
        }
        m.flush()?;
    }
    let mut out = csv("Solarenergie.csv")?;
    out.write_record([
        "ID",
        l.t("Einheit", "Unità"),
        l.t("Wert", "Valore"),
        l.t("Zelle", "Cella"),
    ])?;
    let mut row = |id: &str, unit: &str, v: Option<f64>, addr: &str| {
        out.write_record([id, unit, &n(v), addr])
    };
    row("footprint", "m²", s.cell("J40"), "J40")?;
    row("program", "kWp", s.program_kw(), "J41")?;
    if s.pv {
        for (id, unit, addr) in [
            ("area", "m²", "G40"),
            ("efficiency", "%", "G41"),
            ("peak", "kWp", "G42"),
            ("density", "W/m²", "N42"),
            ("generated", "kWh", "N63"),
            ("demand", "kWh", "O63"),
            ("coverage", "1", "I46"),
            ("own", "1", "I47"),
            ("direct", "kWh", "I48"),
            ("surplus", "kWh", "P63"),
            ("returned", "kWh", "Q63"),
            ("net", "kWh", "I49"),
            ("yield", "kWh/kWp", "N65"),
        ] {
            row(id, unit, s.cell(addr), addr)?
        }
        row("grid", "kWh", s.sum(Month::grid), "")?;
        for (c, v) in "RSTUV".chars().zip(ORDER) {
            let addr = format!("{c}63");
            row(v.code(), "kWh", s.cell(&addr), &addr)?;
        }
    }
    if s.thermal {
        for (id, u, addr) in [
            ("thermal_area_unit", "m²", "G7"),
            ("collectors", "1", "G8"),
            ("thermal_coverage", "1", "I18"),
            ("thermal_use", "1", "I19"),
            ("thermal_W", "kWh", "I20"),
            ("thermal_H", "kWh", "I21"),
            ("thermal", "kWh", "I22"),
        ] {
            row(id, u, s.cell(addr), addr)?
        }
        row("potential", "kWh", s.sum(|m| m.potential), "N23:N34")?;
        row(
            "thermal_C",
            "kWh",
            s.sum(|m| m.allocation.as_ref()?.chiller),
            "PV162:PV166",
        )?;
        row(
            "chilled",
            "kWh",
            s.sum(|m| m.allocation.as_ref()?.cold),
            "PW162:PW166",
        )?;
        row(
            "thermal_total",
            "kWh",
            s.sum(Month::thermal_used),
            "CW170 + PV170",
        )?;
        row(
            "thermal_total_demand",
            "kWh",
            s.sum(Month::thermal_load),
            "CV170 + PT170",
        )?;
        row(
            "thermal_demand",
            "kWh",
            s.sum(|m| m.thermal_demand),
            "O23:O34",
        )?;
    }
    for limit in &s.limits {
        let label = limit.label();
        row(&format!("{label} W"), "W/m²", Some(limit.density), "")?;
        row(&format!("{label} kWp"), "kWp", limit.required, "")?;
        row(&format!("{label} delta"), "kWp", limit.gap, "")?;
    }
    out.write_record(["G45", "", &s.status(), "G45"])?;
    if let Some(notice) = s.program_note(l) {
        out.write_record(["PV-check", "", &notice, "J40 / J41 / G42 / G45"])?;
    }
    out.write_record(["verified", "", &s.verified().to_string(), ""])?;
    out.flush()?;
    let mut m = csv("Solarmonate.csv")?;
    m.write_record([
        l.t("Monat", "Mese"),
        l.t("PV erzeugt", "FV prodotto"),
        l.t("Strombedarf", "Fabbisogno elettrico"),
        l.t("Eigenverbrauch", "Autoconsumo"),
        l.t("Netzbezug", "Prelievo di rete"),
        l.t("Überschuss", "Eccedenza"),
        l.t("Rückbezug", "Prelievo a saldo"),
        "PV H",
        "PV W",
        "PV C",
        "PV A",
        "PV L",
        l.t("Solarwärme verfügbar", "Calore solare disponibile"),
        l.t("Wärmebedarf", "Fabbisogno termico"),
        l.t("Solarwärme genutzt", "Calore solare utilizzato"),
        l.t("Einheit", "Unità"),
    ])?;
    for row in &s.months {
        let mut v = vec![row.month.to_string()];
        v.extend(
            [
                row.generated,
                row.demand,
                row.direct(),
                row.grid(),
                row.surplus,
                row.returned,
            ]
            .into_iter()
            .chain(row.services)
            .chain([row.potential, row.thermal_demand, row.thermal_used()])
            .map(n),
        );
        v.push("kWh".to_string());
        m.write_record(v)?;
    }
    m.flush()?;
    if s.thermal {
        let mut h = csv("Solarwaerme.csv")?;
        h.write_record([
            l.t("Monat", "Mese"),
            l.t("Verfügbar", "Disponibile"),
            l.t("Bedarf H+W", "Fabbisogno H+W"),
            l.t("Bedarf Absorber", "Fabbisogno assorbitore"),
            l.t("Heizung", "Riscaldamento"),
            l.t("Warmwasser", "ACS"),
            l.t("Wärme an Absorber", "Calore all’assorbitore"),
            l.t("Genutzte Wärme", "Calore utilizzato"),
            l.t("Erzeugte Kälte", "Freddo prodotto"),
            l.t("Einheit", "Unità"),
        ])?;
        for m in &s.months {
            let d = m.allocation.as_ref();
            h.write_record([
                m.month.to_string(),
                n(m.potential),
                n(d.and_then(|x| x.demand)),
                n(d.and_then(|x| x.requested)),
                n(d.and_then(|x| x.heating)),
                n(d.and_then(|x| x.water)),
                n(d.and_then(|x| x.chiller)),
                n(m.thermal_used()),
                n(d.and_then(|x| x.cold)),
                "kWh".to_string(),
            ])?;
        }
        h.flush()?;
    }
    let Some(layout) = &s.layout else {
        return Ok(());
    };
    let mut groups = csv("Solaranlagen.csv")?;
    groups.write_record([
        "ID",
        l.t("Art", "Tipo"),
        l.t("Geschoss", "Piano"),
        l.t("Reihen", "File"),
        l.t("Spalten", "Colonne"),
        l.t("Anzahl", "Numero"),
        "X m",
        "Y m",
        "Azimut °",
        l.t("Neigung °", "Inclinazione °"),
        l.t("Netto m²", "Netta m²"),
        l.t("Projektion m²", "Proiezione m²"),
        "kWp",
        "C.3",
        l.t("Belegt", "Documentato"),
    ])?;
    for f in &layout.fields {
        groups.write_record([
            &f.id[..],
            f.kind.label(l),
            &layout.roof.floor.to_string(),
            &f.module.rows.to_string(),
            &f.module.columns.to_string(),
            &f.count.to_string(),
            &f.center.x.to_string(),
            &f.center.y.to_string(),
            &f.module.azimuth.to_string(),
            &f.module.tilt.to_string(),
            &f.surface.to_string(),
            &f.projected_m2.to_string(),
            &n(f.kw),
            f.installation.label(l),
            &s.confirmed.to_string(),
        ])?;
    }
    groups.flush()?;
    Ok(())
}
