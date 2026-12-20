//! Compare the actual fields prepared for transfer with the heat-loss surfaces.
//! Walls use the gross area. Matching openings are checked independently and
//! never added to this area a second time.
use super::*;
use crate::klimahaus::takeoff::envelope::{Kind, Row, Schedule, close};
use positions::Position;

#[derive(Default, Serialize)]
struct Check {
    sheet: String,
    row: usize,
    cells: String,
    label: String,
    input_label: Option<String>,
    host: Option<String>,
    input_host: Option<String>,
    keys: Vec<String>,
    parts: Vec<String>,
    floors: BTreeSet<usize>,
    model_m2: Option<f64>,
    input_m2: Option<f64>,
    difference_m2: Option<f64>,
    dimensions_match: Option<bool>,
    equal: bool,
}

fn check(target: &Position, parts: &[&Row], fields: &Fields) -> Check {
    let sheet = &target.sheet;
    let row = target.row;
    let field = |column: &str| fields.get(&format!("{sheet}!{column}{row}"));
    let text = |column: &str| match field(column) {
        Some(Input::Text(v)) => Some(v.clone()),
        _ => None,
    };
    let number = |column: &str| field(column).and_then(Input::number);
    let opening = matches!(sheet.as_str(), WINDOWS | DOORS);
    let mut res = Check {
        sheet: sheet.clone(),
        row,
        label: target.label.clone(),
        keys: target.keys.clone(),
        input_label: text(if opening { "B" } else { "C" }),
        parts: parts
            .iter()
            .map(|q| q.id.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
        floors: parts.iter().map(|q| q.floor).collect(),
        model_m2: (!parts.is_empty()).then(|| parts.iter().map(|q| q.gross_m2).sum()),
        ..Default::default()
    };
    if opening {
        let (wall, x, y) = if sheet == WINDOWS {
            ("G", "H", "I")
        } else {
            ("E", "F", "G")
        };
        res.cells = format!("C{row} × {x}{row} × {y}{row}");
        res.input_host = text(wall);
        let dims = number("C").zip(number(x)).zip(number(y));
        res.input_m2 = dims.map(|((n, w), h)| n * w * h).filter(|v| v.is_finite());
        res.dimensions_match = Some(false);
        if let [v] = parts {
            res.host = v.host.clone();
            res.dimensions_match = Some(dims.is_some_and(|((n, w), h)| {
                n == 1.
                    && v.width_m.is_some_and(|a| close(a, w))
                    && v.height_m.is_some_and(|b| close(b, h))
                    && matches!(v.kind, Kind::Window | Kind::Door)
                    && v.host.is_some()
                    && res.host == res.input_host
                    && if v.boundary == "unheated" {
                        sheet == DOORS && (62..=92).contains(&row)
                    } else if v.kind == Kind::Window {
                        sheet == WINDOWS && (47..=197).contains(&row)
                    } else {
                        sheet == DOORS && (15..=45).contains(&row)
                    }
            }));
        }
    } else {
        res.cells = format!("E{row}");
        res.input_m2 = number("E");
    }
    res.difference_m2 = res.input_m2.zip(res.model_m2).map(|(i, m)| i - m);
    res.equal = res.input_label.as_ref() == Some(&target.label)
        && res
            .input_m2
            .zip(res.model_m2)
            .is_some_and(|(a, b)| close(a, b))
        && res.dimensions_match != Some(false)
        && !target.keys.is_empty()
        && target
            .keys
            .iter()
            .all(|k| parts.iter().any(|q| &q.key == k))
        && parts.iter().all(|q| opening == q.host.is_some());
    res
}

fn unassigned(fields: &Fields, used: &BTreeSet<(String, usize)>) -> Vec<String> {
    let mut extra = vec![];
    for (sheet, start, end, cols) in [
        (OUTSIDE, 8, 107, "CE"),
        (FLOOR, 8, 38, "CE"),
        (ground::TABLE, 8, 38, "CE"),
        (WINDOWS, 47, 197, "BCGHI"),
        (DOORS, 15, 45, "BCEFG"),
        (DOORS, 62, 92, "BCEFG"),
    ] {
        let sheet = sheet.to_string();
        for r in start..=end {
            if !used.contains(&(sheet.clone(), r))
                && cols.chars().any(|col| {
                    fields
                        .get(&format!("{sheet}!{col}{r}"))
                        .is_some_and(|v| match v {
                            Input::Blank => false,
                            Input::Text(s) => !s.trim().is_empty(),
                            _ => true,
                        })
                })
            {
                extra.push(format!("{sheet}!{r}"));
            }
        }
    }
    extra
}

pub(super) fn write(
    sub: &Path,
    calc: &Path,
    report: &Report,
    input: &Transfer,
    r: &ResultSet,
    l: Lang,
) -> Result<Json> {
    let shell: Schedule =
        serde_json::from_slice(&store::read(&sub.join("Huellflaechen.json"), 128)?)?;
    ensure!(
        shell.schema == "kionov.klimahaus.envelope/1"
            && shell.project == report.project
            && shell.case == report.case
            && shell.model == report.model,
        "Hüllflächen / Involucro · {}",
        r.variant
    );
    let positions = positions::Index::read(calc, r)?;
    let mut available: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    for q in &shell.rows {
        available.entry(&q.key).or_default().push(q);
    }
    let mut used = BTreeSet::new();
    let mut checks = vec![];
    for position in &positions.rows {
        ensure!(
            used.insert((position.sheet.clone(), position.row)),
            "Doppelte Zeile / Riga duplicata · {}!{}",
            position.sheet,
            position.row
        );
        let mut parts = vec![];
        for key in &position.keys {
            if let Some(rows) = available.remove(key.as_str()) {
                parts.extend(rows);
            }
        }
        checks.push(check(position, &parts, &input.fields));
    }
    let missing = available.keys().copied().collect::<Vec<_>>();
    let extra = unassigned(&input.fields, &used);
    let opaque_rows = checks
        .iter()
        .filter(|x| !matches!(x.sheet.as_str(), WINDOWS | DOORS));
    let input_m2 = opaque_rows
        .map(|q| q.input_m2)
        .sum::<Option<f64>>()
        .filter(|v| !checks.is_empty() && v.is_finite() && missing.is_empty() && extra.is_empty());
    let difference_m2 = input_m2.map(|x| x - shell.envelope_m2);
    let matched = checks.iter().filter(|x| x.equal).count();
    let equal = !positions.manual
        && shell.equal
        && missing.is_empty()
        && extra.is_empty()
        && matched == checks.len()
        && input_m2.is_some_and(|v| close(v, shell.envelope_m2));
    let summary = json!({"positions":checks.len(),"matched":matched,"manual":positions.manual,"missing":missing,
        "unassigned":extra,"model_m2":shell.envelope_m2,"input_m2":input_m2,"difference_m2":difference_m2,
        "projections_equal":shell.floors.iter().all(|f|f.projections_equal),"inputs_equal":equal});
    fs::write(
        sub.join("Huellenvergleich.json"),
        serde_json::to_vec_pretty(&json!({
            "schema":"kionov.klimahaus.envelope_check/1","project":r.project,"case":r.variant,"model":report.model,
            "input_sha256":r.input_sha256,"summary":summary,"rows":checks
        }))?,
    )?;
    let mut csv = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(sub.join("Huellenvergleich.csv"))?;
    csv.write_record([
        "Variante",
        l.t("Blatt", "Foglio"),
        l.t("Zeile", "Riga"),
        l.t("Zellen", "Celle"),
        l.t("Plan-ID", "ID tavola"),
        l.t("Geschosse", "Piani"),
        l.t("Soll-ID", "ID atteso"),
        l.t("Eingabe-ID", "ID input"),
        l.t("Wand", "Parete"),
        l.t("Wand Eingabe", "Parete input"),
        l.t("Modell m²", "Modello m²"),
        l.t("Eingabe m²", "Input m²"),
        l.t("Eingabe minus Modell m²", "Input meno modello m²"),
        l.t("Stand", "Stato"),
    ])?;
    for q in &checks {
        let floors = q
            .floors
            .iter()
            .map(|k| k.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let state = if q.equal {
            l.t("Gleich", "Uguale")
        } else {
            l.t("Prüfen", "Verificare")
        };
        csv.serialize((
            &r.variant,
            &q.sheet,
            q.row,
            &q.cells,
            q.parts.join(", "),
            floors,
            &q.label,
            &q.input_label,
            &q.host,
            &q.input_host,
            q.model_m2,
            q.input_m2,
            q.difference_m2,
            state,
        ))?;
    }
    for (rows, missing) in [
        (&missing[..], true),
        (
            &extra.iter().map(String::as_str).collect::<Vec<_>>()[..],
            false,
        ),
    ] {
        for key in rows {
            let mut line = [""; 14];
            line[0] = &r.variant;
            line[if missing { 4 } else { 1 }] = key;
            line[13] = if missing {
                l.t("Eingabe fehlt", "Manca input")
            } else {
                l.t("Planbezug fehlt", "Manca riferimento alla tavola")
            };
            csv.write_record(line)?;
        }
    }
    csv.flush()?;
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn window() -> (Position, Row, Fields) {
        let pos = Position::new(WINDOWS, 47, "F-19", "F-19");
        let row = Row {
            id: "F-19".into(),
            key: "F-19".into(),
            kind: Kind::Window,
            floor: 0,
            source: "opening/19".into(),
            zone: "room".into(),
            boundary: "outside".into(),
            area_m2: 2.,
            gross_m2: 2.,
            openings_m2: 0.,
            host: Some("W-6".into()),
            drawn_m2: Some(2.),
            width_m: Some(1.),
            height_m: Some(2.),
            azimuth: Some(0.),
            tilt_deg: 90.,
        };
        let fields = [
            ("B", Input::Text("F-19".into())),
            ("C", Input::Number(1.)),
            ("G", Input::Text("W-6".into())),
            ("H", Input::Number(1.)),
            ("I", Input::Number(2.)),
        ]
        .into_iter()
        .map(|(k, v)| (format!("{WINDOWS}!{k}47"), v))
        .collect();
        (pos, row, fields)
    }
    #[test]
    fn opening_id_host_and_dimensions_cannot_be_substituted() {
        let (p, r, fields) = window();
        assert!(check(&p, &[&r], &fields).equal);
        for (addr, v) in [
            ("G", Input::Text("W-5".into())),
            ("B", Input::Text("F-18".into())),
            ("C", Input::Blank),
        ] {
            let mut changed = fields.clone();
            changed.insert(format!("{WINDOWS}!{addr}47"), v);
            assert!(!check(&p, &[&r], &changed).equal);
        }
        let mut rotated = fields.clone();
        rotated.insert(format!("{WINDOWS}!H47"), Input::Number(2.));
        rotated.insert(format!("{WINDOWS}!I47"), Input::Number(1.));
        let result = check(&p, &[&r], &rotated);
        assert_eq!(result.difference_m2, Some(0.));
        assert_eq!(result.dimensions_match, Some(false));
        assert!(!result.equal);
        assert!(!check(&p, &[], &fields).equal);
    }
    #[test]
    fn uncovered_rows_are_listed_once() {
        let (_, _, mut fields) = window();
        let used = BTreeSet::from([(WINDOWS.into(), 47)]);
        assert!(unassigned(&fields, &used).is_empty());
        fields.insert(format!("{DOORS}!B15"), Input::Text("T-15".into()));
        fields.insert(format!("{DOORS}!G15"), Input::Number(2.));
        fields.insert(format!("{FLOOR}!C8"), Input::Blank);
        assert_eq!(unassigned(&fields, &used), vec![format!("{DOORS}!15")]);
    }
}
