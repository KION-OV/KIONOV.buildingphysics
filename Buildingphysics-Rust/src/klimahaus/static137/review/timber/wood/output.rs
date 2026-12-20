use super::*;
use assemblies::text;
fn number(v: Option<f64>) -> String {
    v.map(|n| n.to_string()).unwrap_or_default()
}
pub fn write(dir: &Path, r: &Review, l: Lang) -> Result<()> {
    let Some(q) = &r.wood else { return Ok(()) };
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("CO2-Tool-Positionen.csv"))?;
    list.write_record([
        "key",
        "product",
        "floor",
        "layer",
        "path",
        "material",
        "name",
        "model_m2",
        "fraction",
        "input_m2",
        "thickness_m",
        "volume_m3",
        "model_kg",
        "state",
        "input_row",
        "B",
        "E",
        "F",
        "digest",
    ])?;
    for v in &q.entries {
        let t = &v.line;
        let field = |i: usize| {
            v.fields
                .as_ref()
                .map(|a| text(a[i].label(l)))
                .unwrap_or_default()
        };
        list.write_record([
            text(&t.key),
            text(&t.product),
            t.floor.to_string(),
            t.layer.to_string(),
            t.path.to_string(),
            text(&t.material),
            text(&t.name),
            t.area_m2.to_string(),
            t.fraction.to_string(),
            t.treated_m2().to_string(),
            t.thickness_m.to_string(),
            t.volume_m3().to_string(),
            t.model_kg.to_string(),
            v.state.label(l).to_string(),
            v.row.map(|n| n.to_string()).unwrap_or_default(),
            field(0),
            field(1),
            field(2),
            t.digest.clone(),
        ])?;
    }
    for (keys, caption) in [
        (&q.unknown, l.t("Entfallen", "Rimosso")),
        (&q.unassigned, l.t("Ohne Aufbau", "Senza stratigrafia")),
    ] {
        for key in keys {
            let mut record = vec![String::new(); 19];
            record[0] = text(key);
            record[13] = caption.into();
            list.write_record(record)?;
        }
    }
    list.flush()?;
    let t = q.totals.as_ref();
    let mut out = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("CO2-Tool-Wood.csv"))?;
    out.write_record([
        "version",
        "sha256",
        "status",
        "selected",
        "omitted",
        "open",
        "model_area",
        "confirmed_area",
        "E11_m2",
        "model_kg",
        "installed_kg",
        "dry_kg",
        "I41_t_CO2",
        "I45_t_CO2_m2",
        "I48_kg_m2",
        "declared_kg",
        "declared_minus_installed_kg",
    ])?;
    out.write_record([
        PRODUCT.into(),
        t.map(|x| x.source.clone()).unwrap_or_default(),
        q.status.label(l).to_owned(),
        q.selected.to_string(),
        q.omitted.to_string(),
        q.open.to_string(),
        q.area_from_model.to_string(),
        q.confirmed_area.to_string(),
        number(q.area_m2),
        number(t.map(|x| x.model_kg)),
        number(t.map(|x| x.kg)),
        number(t.map(|x| x.dry_kg)),
        number(t.map(|x| x.co2_t)),
        number(t.map(|x| x.co2_t_m2)),
        number(t.map(|x| x.kg_m2)),
        number(q.entered_kg),
        number(q.delta_kg),
    ])?;
    out.flush()?;
    let Some(t) = t else { return Ok(()) };
    let mut totals = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("CO2-Tool-Materialien.csv"))?;
    totals.write_record([
        "sheet_row",
        "material",
        "E_m3",
        "model_kg",
        "G_kg",
        "H_dry_kg",
        "I_CO2_kg",
    ])?;
    for m in &t.materials {
        totals.write_record([
            m.row.to_string(),
            text(m.label.label(l)),
            m.volume_m3.to_string(),
            m.model_kg.to_string(),
            m.kg.to_string(),
            m.dry_kg.to_string(),
            m.co2_kg.to_string(),
        ])?;
    }
    totals.flush()?;
    // Exactly seven columns, no header or formula column. The local worksheet
    // uses decimal commas. The separate audit CSV and JSON keep decimal points.
    let mut input = csv::WriterBuilder::new()
        .delimiter(b'\t')
        .terminator(csv::Terminator::CRLF)
        .from_path(dir.join("CO2-Tool-Input-B4.tsv"))?;
    let mut n = 0;
    for v in &q.entries {
        let Some(fields) = &v.fields else { continue };
        let line = &v.line;
        ensure!(
            v.row == Some(n + 4) && line.product.chars().all(|c| !c.is_control()),
            PRODUCT
        );
        input.write_record([
            text(fields[0].label(l)),
            text(&line.product),
            line.floor.to_string(),
            text(fields[1].label(l)),
            text(fields[2].label(l)),
            line.treated_m2().to_string().replace('.', ","),
            line.thickness_m.to_string().replace('.', ","),
        ])?;
        n += 1;
    }
    ensure!(n == q.selected && n <= CAPACITY, PRODUCT);
    input.flush()?;
    Ok(())
}
