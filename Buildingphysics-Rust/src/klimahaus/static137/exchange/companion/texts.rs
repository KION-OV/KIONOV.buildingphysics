//! Optional step after the official IMPORTA macro. Verify all readings
//! against the original before preparing the known text and slab repairs.
use super::*;
mod slab;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImportTexts {
    pub original_sha256: String,
    pub export_sha256: String,
    pub project: String,
    pub labels: BTreeMap<String, String>,
    pub empty: BTreeSet<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slab: Option<slab::Slab>,
    pub results: BTreeMap<String, Input>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub errors: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather: Option<climate::Profile>,
}

impl ImportTexts {
    pub fn available(&self) -> usize {
        self.results
            .values()
            .filter(|v| !matches!(v, Input::Text(s) if s.is_empty()))
            .count()
    }
}

pub(crate) fn prepare(
    t: &Template,
    xlsx: &Path,
    original: &Path,
    pin: &str,
) -> Result<ImportTexts> {
    let export = open_xlsx(xlsx)?;
    ensure!(
        export.layout == Layout::Excel
            && export.version == format!("versione: {VERSION}")
            && export.sha256 == pin,
        "ESPORTA · Excel · 17"
    );
    export_errors(&export)?;
    let (original_sha256, inputs, saved) = project(t, &export, original)?;
    let mut labels = BTreeMap::new();
    for x in inputs.source.iter().filter(|x| x.origin == Provider::Type) {
        let sheet = x.xlsm.strip_suffix("!P6").context("P6")?;
        let n: usize = sheet.parse()?;
        let Input::Text(s) = &x.value else {
            bail!("P6")
        };
        ensure!(
            (1..=30).contains(&n)
                && !s.trim().is_empty()
                && !s.trim_start().starts_with('\'')
                && !s.chars().any(char::is_control)
                && x.xlsx.as_ref() == Some(&format!("{BUILD}!C{}", 1 + (n - 1) * 20))
                && labels.insert(x.xlsm.clone(), s.clone()).is_none(),
            "P6 · {sheet}"
        );
    }
    let mut empty = BTreeSet::new();
    for (cell, sent) in [("C12", "C406"), ("F12", "C407")] {
        let name = format!("{GENERAL}!{cell}");
        let k = t.book.key(GENERAL, cell)?;
        if export.book.stored(export.book.key(DATA, sent)?).is_empty()
            && t.allowed_input(k)
            && !t.book.is_formula(k)
            && !inputs.fields.contains_key(&name)
            && matches!(t.book.stored(k),Value::Text(s) if s.is_empty())
        {
            empty.insert(name);
        }
    }
    ensure!(
        !labels.is_empty() || !empty.is_empty(),
        "Keine Texte zum Abgleich / Nessun testo da verificare"
    );
    let (readings, _) = evaluate(t, &inputs, Some(saved))?;
    // The full cache and the independent reconstruction agreed above.
    // Carry only the exact, known missing Nature / water values through
    // the bridge. They remain unavailable, never zero or a valid result.
    let mut results = BTreeMap::new();
    let mut errors = BTreeMap::new();
    for r in readings {
        let name = &r.xlsm;
        ensure!(
            !results.contains_key(name) && !errors.contains_key(name),
            "Ergebnis / Risultato · {name}"
        );
        match (r.calculated.value, r.calculated.error) {
            (Some(Input::Blank), _) => bail!("Ergebnis / Risultato · {name}"),
            (Some(v), None) => {
                if matches!(&v, Input::Text(s) if s.is_empty()) {
                    ensure!(
                        matches!(
                            name.as_str(),
                            "Nature!L53" | "Zusamm-riepilogo!E19" | "Zusamm-riepilogo!E20"
                        ),
                        "Ergebnis / Risultato · {name}"
                    );
                }
                results.insert(r.xlsm, v);
            }
            (None, Some(e)) if known_error(name, &e) => {
                errors.insert(r.xlsm, e);
            }
            _ => bail!("Ergebnis / Risultato · {name}"),
        }
    }
    let slab = slab::prepare(t, &inputs, &labels, &empty, &results, &errors)?;
    ensure!(
        results.len() + errors.len() == 154
            && store::file_hash(original)? == original_sha256
            && store::file_hash(xlsx)? == pin
            && store::file_hash(&t.path)? == t.sha256,
        "Quelle geändert / Origine modificata"
    );
    Ok(ImportTexts {
        original_sha256,
        export_sha256: export.sha256,
        project: export.project,
        labels,
        empty,
        slab,
        results,
        errors,
        weather: inputs.weather,
    })
}

fn known_error(name: &str, error: &str) -> bool {
    matches!(
        (name, error),
        ("Nature!B22", "#DIV/0!")
            | (
                "Wkw-idrico!I71"
                    | "Wkw-idrico!I79"
                    | "Wkw-idrico!J79"
                    | "Wkw-idrico!B83"
                    | "Wkw-idrico!G83",
                "#N/A"
            )
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_observed_unavailable_values_can_be_confirmed() {
        assert!(known_error("Nature!B22", "#DIV/0!"));
        assert!(known_error("Wkw-idrico!I71", "#N/A"));
        assert!(!known_error("Nature!B22", "#N/A"));
        assert!(!known_error("Wkw-idrico!G83", "#REF!"));
        assert!(!known_error("Wkw-idrico!J71", "#N/A"));
        assert!(!known_error("Nature!B21", "#DIV/0!"));
    }
    #[test]
    #[ignore = "local 1.3.7 station project and exact 17-sheet ESPORTA"]
    fn validated_import_plan_handles_the_missing_water_inventory() -> Result<()> {
        let t = Template::load(None)?;
        let file = |id: &str| -> Result<PathBuf> {
            Ok(std::env::var_os(format!("KIONOV_KH_WEATHER_{id}"))
                .context("ProCasaClima 1.3.7")?
                .into())
        };
        let path = file("EXPORT")?;
        let pin = store::file_hash(&path)?;
        let plan = prepare(&t, &path, &file("ORIGINAL")?, &pin)?;
        let data = serde_json::to_value(&plan)?;
        assert_eq!(data["weather"]["source"]["station"], "Bolzano");
        assert_eq!(data["weather"]["correction_m"], 0.);
        assert_eq!(plan.empty.len(), 2);
        assert_eq!(plan.results.len(), 148);
        assert_eq!(plan.available(), 145);
        assert_eq!(data["errors"].as_object().unwrap().len(), 6);
        assert_eq!(data["errors"]["Nature!B22"], "#DIV/0!");
        assert_eq!(data["errors"]["Wkw-idrico!G83"], "#N/A");
        assert_eq!(data["results"]["Zusamm-riepilogo!E19"], "");
        // Optional isolated hand-off for the Windows bridge test. Only the
        // two synthetic examples may be materialised, and never overwritten.
        if let Some(dir) = std::env::var_os("KIONOV_KH_WEATHER_RECEIPT") {
            use std::io::Write;
            let name = plan.project.as_str();
            ensure!(
                matches!(name, "KIONOV Hof Entwurf A" | "KIONOV Hof Entwurf B"),
                "Beispiel / Esempio"
            );
            let dir = PathBuf::from(dir).canonicalize()?;
            ensure!(
                dir == file("RETURN")?
                    .canonicalize()?
                    .parent()
                    .context("IMPORTA")?,
                "IMPORTA"
            );
            let mut out = std::fs::File::create_new(dir.join("Originalabgleich.json"))?;
            out.write_all(&serde_json::to_vec(&plan)?)?;
            out.sync_all()?;
        }
        assert!(prepare(&t, &path, &file("RETURN")?, &pin).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "local 1.3.7 ESPORTA, original and uncorrected IMPORTA for both F2 examples"]
    fn slab_before_and_after_import() -> Result<()> {
        let t = Template::load(None)?;
        let get = |kind: &str, v: &str| -> Result<PathBuf> {
            Ok(std::env::var_os(format!("KIONOV_KH_F2_{kind}_{v}"))
                .context("F2")?
                .into())
        };
        for (v, other, count, conductivity, capacity) in
            [("A", "B", 5, 1.713, 1.947), ("B", "A", 6, 2.327, 2.183)]
        {
            let path = get("EXPORT", v)?;
            let original = get("SOURCE", v)?;
            let received = get("RAW", v)?;
            let pin = store::file_hash(&path)?;
            let plan = prepare(&t, &path, &original, &pin)?;
            let data = serde_json::to_value(&plan)?;
            assert_eq!(plan.project, format!("KIONOV Hof F2 Probe {v}"));
            assert_eq!(plan.labels.len(), count);
            assert_eq!(plan.empty.len(), 2);
            assert_eq!(plan.available(), 154);
            assert_eq!(data["weather"]["source"]["station"], "Bolzano");
            let slab = &data["slab"];
            let values = slab["values"].as_object().context("F2")?;
            assert_eq!(values.len(), 5);
            let actual = Book::open(&received)?;
            let expected = Book::open(&original)?;
            for (addr, value, raw) in [
                ("G6", Input::Number(conductivity), Input::Number(2.)),
                ("G7", Input::Number(capacity), Input::Number(2.)),
                ("K14", Input::Number(1.), Input::Blank),
                ("L14", Input::Number(38.9), Input::Blank),
                ("M14", Input::Text("BP 14".into()), Input::Blank),
            ] {
                let key = format!("{}!{addr}", ground::SHEET);
                assert_eq!(values[&key], serde_json::to_value(&value)?);
                assert_eq!(
                    expected.stored(expected.key(ground::SHEET, addr)?),
                    value.value()
                );
                assert_eq!(actual.stored(actual.key(ground::SHEET, addr)?), raw.value());
            }
            drop(expected);
            drop(actual);
            let before = slab["before"].as_object().context("F2")?;
            assert_eq!(before.len(), 154);
            assert!(plan.results.iter().all(|(k, _)| before.contains_key(k)));
            assert_ne!(slab["before"], data["results"]);
            assert!(prepare(&t, &path, &get("SOURCE", other)?, &pin).is_err());
            assert!(prepare(&t, &path, &received, &pin).is_err());
        }
        Ok(())
    }

    #[test]
    #[ignore = "controlled original, ESPORTA, IMPORTA and launcher A + B"]
    fn only_observed_text_losses_are_candidates() -> Result<()> {
        let t = Template::load(None)?;
        let get = |name: &str, v: &str| -> Result<PathBuf> {
            Ok(std::env::var_os(format!("KIONOV_KH_{name}_{v}"))
                .context("example")?
                .into())
        };
        for (v, count, other) in [("A", 5, "B"), ("B", 6, "A")] {
            let path = get("MACRO", v)?;
            let pin = store::file_hash(&path)?;
            let original = get("HEAT_R_SOURCE", v)?;
            let plan = prepare(&t, &path, &original, &pin)?;
            assert_eq!(plan.labels.len(), count);
            assert_eq!(plan.empty.len(), 2);
            assert_eq!(plan.results.len(), 154);
            let actual = Book::open(&get("DIRECT", v)?)?;
            let source = Book::open(&original)?;
            for name in plan.labels.keys().chain(&plan.empty) {
                let (s, k) = name.rsplit_once('!').unwrap();
                assert!(actual.stored(actual.key(s, k)?).is_empty());
                let expected = plan.labels.get(name).map_or("", String::as_str);
                assert_eq!(source.stored(source.key(s, k)?), Value::from(expected));
            }
            drop(source);
            drop(actual);
            assert!(prepare(&t, &path, &get("HEAT_R_SOURCE", other)?, &pin).is_err());
            assert!(prepare(&t, &path, &get("DIRECT", v)?, &pin).is_err());
            let wrong = get("HEAT_R_EXPORT", v)?;
            assert!(prepare(&t, &wrong, &original, &store::file_hash(&wrong)?).is_err());
            assert!(
                prepare(
                    &t,
                    &path,
                    &original,
                    &store::file_hash(&get("MACRO", other)?)?
                )
                .is_err()
            );
        }
        Ok(())
    }
}
