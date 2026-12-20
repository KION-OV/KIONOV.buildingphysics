//! Read only the matching, already open pair. An observation of a window
//! never implies that Excel performed a fresh calculation or saved a file.
use super::super::measure::{self as protocol, Comparison, Observation, Request, WindowState};
use super::*;

const READER: &[u8] = include_bytes!("../../../../../../../KlimaHaus-Fenster.ps1");
const AREAS: &str = "Eingabebereiche.json";

#[derive(Serialize)]
struct Area {
    name: String,
    last: String,
    cells: Vec<(u32, u32)>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Side {
    saved: bool,
    values: Vec<Input>,
    observation: Observation,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Windows {
    build: String,
    calculation_version: u32,
    original: Side,
    imported: Side,
}

fn ranges(t: &Template) -> Result<Vec<Area>> {
    let mut groups = BTreeMap::<String, Vec<(u32, u32)>>::new();
    for k in t.book.inputs().filter(|k| t.allowed_input(*k)) {
        groups
            .entry(t.book.sheets()[k.sheet as usize].to_owned())
            .or_default()
            .push((k.row, k.col));
    }
    let mut areas = Vec::new();
    let mut total = 0;
    for (name, mut cells) in groups {
        cells.sort_unstable();
        let mut last = Key {
            sheet: 0,
            row: 2,
            col: 2,
        };
        for &(row, col) in &cells {
            last.row = last.row.max(row);
            last.col = last.col.max(col);
        }
        ensure!(
            u64::from(last.row) * u64::from(last.col) <= 2_000_000
                && cells.windows(2).all(|p| p[0] != p[1]),
            "Excel · {name}"
        );
        total += cells.len();
        areas.push(Area {
            name,
            last: last.address(),
            cells,
        });
    }
    ensure!(
        total == protocol::WINDOW_INPUTS,
        "ProCasaClima 1.3.7 · {total}"
    );
    Ok(areas)
}

fn saved_inputs(template: &[u8], path: &Path, pin: &str, ranges: &[Area]) -> Result<Vec<Input>> {
    let raw = store::read(path, 64)?;
    ensure!(store::hash(&raw) == pin, "Excel · SHA-256");
    package::check(template, &raw)?;
    let saved = Book::read(std::io::Cursor::new(raw))?;
    let mut values = Vec::with_capacity(protocol::WINDOW_INPUTS);
    for area in ranges {
        let sheet = saved.key(&area.name, "A1")?.sheet;
        for &(row, col) in &area.cells {
            let k = Key { sheet, row, col };
            ensure!(!saved.is_formula(k), "Excel · {}", saved.label(k));
            values.push(Input::from_value(saved.stored(k))?);
        }
    }
    Ok(values)
}

/// IMPORTA retains E13 even if the receiving launcher project has a
/// different name. Require both identities and compare every editable
/// input in the saved workbook with its window before allowing ESPORTA.
pub(crate) fn registered_inputs(
    t: &Template,
    run: &crate::klimahaus::static137::Run,
    checked: &crate::klimahaus::static137::Comparison,
    path: &Path,
) -> Result<Option<Vec<u8>>> {
    use crate::klimahaus::static137::{GENERAL, reference};
    let label = format!("{GENERAL}!E13");
    let title = run.plan.fields.get(&label).context("E13")?.display();
    let launcher = path.file_stem().and_then(|v| v.to_str()).context("XLSM")?;
    if title == launcher {
        return Ok(None);
    }
    let file = local(path)?;
    reference::registered_file(&file, &t.path, launcher)?;
    let result = &run.result;
    ensure!(
        !title.trim().is_empty()
            && checked.matches()
            && checked.project == result.project
            && checked.variant == result.variant
            && checked.input_sha256 == result.input_sha256
            && checked.model_sha256 == result.model_sha256
            && checked.template_sha256 == t.sha256
            && checked.source_sha256 != t.sha256,
        "Projekt und Variante prüfen / Verificare progetto e variante"
    );
    let template = store::read(&t.path, 64)?;
    ensure!(store::hash(&template) == t.sha256, "XLSM · SHA-256");
    let areas = ranges(t)?;
    let values = saved_inputs(&template, &file, &checked.source_sha256, &areas)?;
    let e13 = areas
        .iter()
        .flat_map(|a| a.cells.iter().map(move |p| (a.name.as_str(), *p)))
        .position(|k| k == (GENERAL, (13, 5)))
        .context("E13")?;
    ensure!(
        matches!(&values[e13], Input::Text(s) if *s == title),
        "E13 · {title}"
    );

    #[derive(Serialize)]
    struct State<'a> {
        schema: &'static str,
        launcher: &'a str,
        title: &'a str,
        source_sha256: &'a str,
        template_sha256: &'a str,
        model_sha256: &'a str,
        input_sha256: &'a str,
        project: &'a str,
        variant: &'a str,
        areas: Vec<Area>,
        values: Vec<Input>,
    }
    let data = serde_json::to_vec(&State {
        schema: "kionov.klimahaus.registered/1",
        launcher,
        title: &title,
        source_sha256: &checked.source_sha256,
        template_sha256: &checked.template_sha256,
        model_sha256: &checked.model_sha256,
        input_sha256: &checked.input_sha256,
        project: &checked.project,
        variant: &checked.variant,
        areas,
        values,
    })?;
    Ok(Some(data))
}

fn validate_inputs(side: &Side, expected: &[Input], areas: &[Area], role: &str) -> Result<()> {
    ensure!(
        side.values.len() == expected.len() && side.values.len() == protocol::WINDOW_INPUTS,
        "Excel · {role} · Eingaben / Dati"
    );
    if let Some(mut offset) = side
        .values
        .iter()
        .zip(expected)
        .position(|(v, s)| !v.value().same(&s.value(), 1e-8, 1e-10))
    {
        for a in areas {
            if let Some(&(row, col)) = a.cells.get(offset) {
                let key = Key { sheet: 0, row, col }.address();
                bail!(
                    "Excel · {role} · {}!{key} · Eingabe weicht von der Datei ab / Dato diverso dal file",
                    a.name
                );
            }
            offset -= a.cells.len();
        }
        bail!("Excel · {role}");
    }
    Ok(())
}

fn read_message(log: &str) -> Result<Windows> {
    let mut lines = log.lines().filter(|l| !l.trim().is_empty());
    let json = lines
        .next()
        .and_then(|l| l.strip_prefix("BP-OPEN-OK "))
        .context("Excel · Messwerte / Risultati")?;
    ensure!(lines.next().is_none(), "Excel · Protokoll / Registro");
    Ok(serde_json::from_str(json)?)
}

pub fn measure_windows(
    t: &Template,
    files: &Files,
    request: &Request,
    dir: &Path,
    l: Lang,
) -> Result<Comparison> {
    let folder = local(dir)?;
    ensure!(
        !folder.try_exists()?,
        "Neuen Ordner wählen / Scegliere una nuova cartella"
    );
    let original = local(&files.original)?;
    let imported = local(&files.imported)?;
    let a = &request.addresses;
    a.check(t, files)?;
    let template = store::read(&t.path, 64)?;
    ensure!(
        store::hash(&template) == a.template_sha256,
        "Vorlage / Modello"
    );
    let areas = ranges(t)?;
    let left = saved_inputs(&template, &original, &a.original_sha256, &areas)?;
    let right = saved_inputs(&template, &imported, &a.import_sha256, &areas)?;
    drop(template);
    let work = pending(&folder)?;
    let digest = a.save(&work)?;
    let raw = serde_json::to_vec(&areas)?;
    let area_digest = store::hash(&raw);
    let path = work.join(AREAS);
    store::write(&path, &raw)?;
    let log = {
        let (_plan, _) = locked(&work.join(protocol::ADDRESS_FILE), &digest)?;
        let (_cells, _) = locked(&path, &area_digest)?;
        run_script(&work, "KlimaHaus-Fenster.ps1", READER, |cmd| {
            cmd.arg("-Original")
                .arg(&original)
                .arg("-Imported")
                .arg(&imported)
                .arg("-Digest")
                .arg(&digest)
                .arg("-AreaDigest")
                .arg(&area_digest);
        })?
    };
    a.check(t, files)?;
    let observed = read_message(&log)?;
    validate_inputs(
        &observed.original,
        &left,
        &areas,
        l.t("Original", "Originale"),
    )?;
    validate_inputs(
        &observed.imported,
        &right,
        &areas,
        l.t("Import", "Importazione"),
    )?;
    let state = WindowState {
        calculation_version: observed.calculation_version,
        original_saved: observed.original.saved,
        imported_saved: observed.imported.saved,
        checked_inputs: protocol::WINDOW_INPUTS,
    };
    let result = protocol::finish(
        request,
        &work,
        l,
        observed.build,
        digest,
        (observed.original.observation, observed.imported.observation),
        Some(state),
    )?;
    ensure!(
        store::file_hash(&work.join(protocol::ADDRESS_FILE))? == result.addresses_sha256
            && store::file_hash(&path)? == area_digest
            && store::file_hash(&work.join("Messwerte.json"))? == result.record_sha256,
        "Excel · SHA-256"
    );
    a.check(t, files)?;
    publish(&work, &folder)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> String {
        let side = serde_json::json!({"saved":false,"values":[1.25,false,"",null],
         "observation":{"role":"Original","sha256":"pin","inputs":[],"results":[]}});
        let row = serde_json::json!({"build":"16.0.20625","calculation_version":191029,"original":side,"imported":side});
        format!("BP-OPEN-OK {row}\r\n")
    }

    #[test]
    fn only_a_single_complete_window_reading_is_accepted() {
        let log = sample();
        assert!(read_message("").is_err());
        assert!(read_message(&(log.clone() + &log)).is_err());
        assert!(read_message(&log.replace("false", "null")).is_err());
        assert!(read_message(&log.replace("values", "fields")).is_err());
        let mut reading = read_message(&log).unwrap().original;
        let area = Area {
            name: "Test".into(),
            last: "D1".into(),
            cells: vec![(1, 1), (1, 2), (1, 3), (1, 4)],
        };
        let sheets = &[area];
        let saved = vec![
            Input::Number(1.25),
            Input::Flag(false),
            Input::Text(String::new()),
            Input::Blank,
        ];
        assert_eq!(saved, reading.values);
        assert!(validate_inputs(&reading, &saved, sheets, "A").is_err());
        reading.values.resize(protocol::WINDOW_INPUTS, Input::Blank);
        let saved = reading.values.clone();
        assert!(validate_inputs(&reading, &saved, sheets, "A").is_ok());
        reading.values[0] = Input::Number(1.25 + 1e-12);
        assert!(validate_inputs(&reading, &saved, sheets, "A").is_ok());
        reading.values[2] = Input::Blank;
        let issue = validate_inputs(&reading, &saved, sheets, "A").unwrap_err();
        assert!(issue.to_string().contains("Test!C1"));
        reading.values = saved.clone();
        reading.values[1] = Input::Number(0.);
        assert!(validate_inputs(&reading, &saved, sheets, "A").is_err());
    }
}
