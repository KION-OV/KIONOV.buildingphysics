//! Cross-check the sealed drawing quantities against the actual transfer
//! fields. A manual entry may legitimately differ; preserve both numbers.
use super::*;
mod envelope;

#[derive(Deserialize)]
pub(super) struct Transfer {
    #[serde(rename = "Stundenklima", default)]
    weather: Option<climate::Profile>,
    #[serde(rename = "Eingaben")]
    pub fields: Fields,
    #[serde(rename = "Quellen")]
    sources: BTreeMap<String, String>,
    #[serde(rename = "Projekt")]
    project: String,
    #[serde(rename = "Variante")]
    variant: String,
    #[serde(rename = "Modell")]
    model: String,
    #[serde(rename = "Vorlage")]
    template: String,
    #[serde(rename = "SHA256")]
    study: String,
    #[serde(rename = "Version")]
    version: String,
}

#[derive(Deserialize)]
struct Report {
    schema: String,
    project: String,
    case: String,
    model: String,
    object_sheet: String,
    model_values: BTreeMap<String, f64>,
    floors: Vec<Check>,
    equal: bool,
}
#[derive(Deserialize)]
struct Check {
    confirmed: bool,
    exterior: bool,
    equal: bool,
    grid_complete: bool,
}

#[derive(Deserialize)]
struct Volumes {
    schema: String,
    project: String,
    case: String,
    model: String,
    object_sheet: String,
    model_values: BTreeMap<String, f64>,
    gross_m3: Option<f64>,
    net_m3: f64,
    horizontal_m2: Option<f64>,
    floors: Vec<Volume>,
    equal: bool,
}
#[derive(Deserialize)]
struct Volume {
    code: String,
    floor: usize,
    model_m3: f64,
    model_net_m3: f64,
    model_horizontal_m2: f64,
    calculated_m3: Option<f64>,
    net_m3: f64,
    horizontal_m2: Option<f64>,
    volume_equal: bool,
    net_equal: bool,
    decks_equal: bool,
    per_room: bool,
    stepped: bool,
    equal: bool,
}

fn volumes(sub: &Path, report: &Report, transfer: &Transfer) -> Result<Json> {
    let d: Volumes = serde_json::from_slice(&store::read(&sub.join("Volumen.json"), 128)?)?;
    let mut ids = std::collections::BTreeSet::new();
    ensure!(
        d.schema == "kionov.klimahaus.volume/1"
            && d.project == report.project
            && d.case == report.case
            && d.model == report.model
            && d.object_sheet == report.object_sheet
            && d.floors.len() == report.floors.len()
            && d.floors
                .iter()
                .all(|v| v.code == format!("KH-03-V{}", v.floor) && ids.insert(v.floor))
            && ["F11", "F12"].iter().all(|&k| d
                .model_values
                .get(k)
                .zip(report.model_values.get(k))
                .is_some_and(|(x, y)| (x - y).abs() < 1e-7)),
        "Volumen · abweichender Stand / Volume · revisione diversa"
    );
    let matches = |x: Option<f64>, target: f64| {
        x.is_some_and(|x| (x - target).abs() <= 0.00005 + 1e-7 * target.abs())
    };
    let gross_equal = d
        .floors
        .iter()
        .all(|v| v.volume_equal && matches(v.calculated_m3, v.model_m3))
        && matches(d.gross_m3, report.model_values["F11"]);
    let net_equal = d
        .floors
        .iter()
        .all(|v| v.net_equal && matches(Some(v.net_m3), v.model_net_m3))
        && matches(Some(d.net_m3), report.model_values["F12"]);
    let decks_equal = d
        .floors
        .iter()
        .all(|v| v.decks_equal && matches(v.horizontal_m2, v.model_horizontal_m2))
        && matches(
            d.horizontal_m2,
            d.floors.iter().map(|v| v.model_horizontal_m2).sum(),
        );
    let mut rows = vec![];
    let mut matched = true;
    for (cell, measured) in [("F11", d.gross_m3), ("F12", Some(d.net_m3))] {
        let field = format!("{OBJECT}!{cell}");
        let target = transfer.fields.get(&field).and_then(Input::number);
        let delta = target.zip(measured).map(|(x, m)| x - m);
        let equal = target.is_some_and(|x| matches(measured, x));
        matched &= equal;
        rows.push(
            json!({"cell":cell,"calculated_m3":measured,"input_m3":target,"difference_m3":delta,
            "source":transfer.sources.get(&field),"equal":equal}),
        );
    }
    Ok(json!({
        "gross_m3":d.gross_m3,"net_m3":d.net_m3,"horizontal_m2":d.horizontal_m2,
        "volume_equal":gross_equal,"net_equal":net_equal,"decks_equal":decks_equal,
        "quantities_equal":d.equal && d.floors.iter().all(|v|v.equal)&&gross_equal&&net_equal&&decks_equal,
        "inputs_equal":matched,"rows":rows,
        "per_room":d.floors.iter().filter(|v|v.per_room).map(|v|v.floor).collect::<Vec<_>>(),
        "stepped":d.floors.iter().filter(|v|v.stepped).map(|v|v.floor).collect::<Vec<_>>(),
    }))
}

fn compare(value: f64, input: Option<&Input>) -> (Option<f64>, Option<f64>, bool) {
    let target = input.and_then(Input::number);
    let delta = target.map(|x| x - value);
    (target, delta, delta.is_some_and(|d| d.abs() <= 1e-7))
}

pub(super) fn write(
    s: &Study,
    case: &Case,
    root: &Path,
    key: &str,
    r: &ResultSet,
    l: Lang,
) -> Result<(Transfer, Json)> {
    let sub = root.join("Plaene").join(key).join("Flaechenplaene");
    let report: Report = serde_json::from_slice(&store::read(&sub.join("Flaechen.json"), 128)?)?;
    let transfer: Transfer = serde_json::from_slice(&store::read(
        &root.join("Berechnung").join(key).join("Eingabeplan.json"),
        32,
    )?)?;
    ensure!(
        report.schema == "kionov.klimahaus.takeoff/1"
            && !report.floors.is_empty()
            && report.object_sheet == OBJECT
            && report.model == store::fingerprint(&(s.project.site.clone(), case))
            && report.project == s.project.uid
            && report.project == r.project
            && transfer.project == r.project
            && report.case == case.name
            && report.case == r.variant
            && transfer.variant == r.variant
            && transfer.model == r.model_sha256
            && transfer.template == r.template_sha256
            && transfer.study == store::fingerprint(s)
            && transfer.version == VERSION
            && transfer.weather == r.weather
            && transfer.weather.as_ref().map(|w| &w.source)
                == Settings::for_case(&s.project, case).weather.as_ref()
            && store::fingerprint(&transfer.fields) == r.input_sha256,
        "Flächen · abweichender Stand / Superfici · revisione diversa · {key}"
    );
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(sub.join("Eingabevergleich.csv"))?;
    csv.write_record([
        l.t("Variante", "Variante"),
        l.t("Blatt", "Foglio"),
        l.t("Zelle", "Cella"),
        l.t("Größe", "Grandezza"),
        l.t("Einheit", "Unità"),
        l.t("Modell", "Modello"),
        l.t("Eingabe", "Input"),
        l.t("Eingabe minus Modell", "Input meno modello"),
        l.t("Quelle", "Origine"),
        l.t("Status", "Stato"),
    ])?;
    let mut rows = vec![];
    let mut matched = true;
    for (cell, what, unit) in [
        ("F9", l.t("Bruttogeschossfläche", "Superficie lorda"), "m²"),
        ("F10", l.t("Nettogeschossfläche", "Superficie netta"), "m²"),
        ("F11", l.t("Bruttovolumen", "Volume lordo"), "m³"),
        ("F12", l.t("Nettovolumen", "Volume netto"), "m³"),
    ] {
        let address = format!("{OBJECT}!{cell}");
        let source = transfer.sources.get(&address).map_or("", String::as_str);
        let value = *report
            .model_values
            .get(cell)
            .with_context(|| address.clone())?;
        let (target, delta, equal) = compare(value, transfer.fields.get(&address));
        let state = if equal {
            l.t("Gleich", "Uguale")
        } else if target.is_some() {
            l.t("Abweichung", "Differenza")
        } else {
            l.t("Fehlt", "Manca")
        };
        csv.serialize((
            &case.name, OBJECT, cell, what, unit, value, target, delta, source, state,
        ))?;
        matched &= equal;
        rows.push(json!({"cell":cell,"model":value,"input":target,"difference":delta,"equal":equal,"source":source}));
    }
    csv.flush()?;
    let envelope = envelope::write(
        &sub,
        &root.join("Berechnung").join(key),
        &report,
        &transfer,
        r,
        l,
    )?;
    let summary = json!({
        "envelope":envelope,
        "volume":volumes(&sub,&report,&transfer)?,
        "rows":rows,
        "drawing_sha256":report.model,
        "input_sha256":r.input_sha256,
        "inputs_equal":matched,
        "quantities_equal":report.equal&&report.floors.iter().all(|q|q.equal),
        "dimensions_complete":report.floors.iter().all(|q|q.grid_complete),
        "exterior":report.floors.iter().all(|q|q.exterior),
        "reference_confirmed":report.floors.iter().all(|q|q.confirmed),
    });
    Ok((transfer, summary))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn differences_preserve_raw_values_and_missing_data() {
        assert_eq!(
            compare(5., Some(&Input::Number(4.875))),
            (Some(4.875), Some(-0.125), false)
        );
        assert_eq!(compare(0., None), (None, None, false));
        assert_eq!(compare(0., Some(&Input::Blank)), (None, None, false));
        assert!(compare(5., Some(&Input::Number(5. + 1e-9))).2);
    }
}
