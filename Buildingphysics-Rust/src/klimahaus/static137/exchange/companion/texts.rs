//! Optional step after the official IMPORTA macro. The empty strings
//! cannot be inferred from an absent export record. Use only a verified
//! original and a complete reconstruction with no extra input values.
use super::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImportTexts {
    pub original_sha256: String,
    pub export_sha256: String,
    pub project: String,
    pub labels: BTreeMap<String, String>,
    pub empty: BTreeSet<String>,
    pub results: BTreeMap<String, Input>,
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
    ensure!(
        inputs.supplements().is_empty(),
        "XLSX unvollständig. Original und Export vergleichen. / XLSX incompleto. Confrontare originale ed esportazione."
    );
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
    let (readings, _) = evaluate(t, &inputs.fields, Some(saved))?;
    let mut results = BTreeMap::new();
    for r in readings {
        let v = r
            .calculated
            .value
            .with_context(|| format!("Ergebnis / Risultato · {}", r.xlsm))?;
        ensure!(
            !matches!(v, Input::Blank) && results.insert(r.xlsm.clone(), v).is_none(),
            "Ergebnis / Risultato · {}",
            r.xlsm
        );
    }
    ensure!(
        results.len() == 154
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
        results,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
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
