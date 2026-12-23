//! Self-contained working dossier. The manifest checks consistency and never
//! implies a signature, approval or official origin of a supplied workbook.
use super::*;
use crate::klimahaus::documents;
use serde_json::{Value as Json, json};
use std::fs;

mod areas;
mod overview;

const MANIFEST: &str = "Pruefsummen.json";
const STATUS: &str = "Pruefstand.json";

fn real(path: &Path) -> Result<fs::Metadata> {
    let metadata = fs::symlink_metadata(path)?;
    ensure!(
        !metadata.is_symlink(),
        "Verknüpfung / Collegamento · {}",
        path.display()
    );
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            metadata.file_attributes() & 0x400 == 0,
            "Reparse point · {}",
            path.display()
        );
    }
    Ok(metadata)
}
fn inventory(root: &Path) -> Result<BTreeMap<String, String>> {
    ensure!(real(root)?.is_dir(), "Projektmappe / Cartella");
    let mut result = BTreeMap::new();
    let mut stack = vec![(root.to_path_buf(), String::new(), 0u32)];
    let mut count = 0usize;
    while let Some((dir, prefix, depth)) = stack.pop() {
        ensure!(depth <= 16, "Ordner / Cartelle");
        for entry in fs::read_dir(dir)? {
            count += 1;
            ensure!(count <= 200_000, "Dateien / File");
            let item = entry?;
            let file = item.path();
            let m = real(&file)?;
            let name = item
                .file_name()
                .into_string()
                .map_err(|_| anyhow::anyhow!("UTF-8"))?;
            ensure!(
                !name.contains(['\\', ':']) && !name.chars().any(char::is_control),
                "Dateiname / Nome file"
            );
            let key = format!("{prefix}{name}");
            if m.is_dir() {
                stack.push((file, format!("{key}/"), depth + 1));
            } else {
                ensure!(m.is_file(), "Datei / File · {key}");
                if key != MANIFEST {
                    result.insert(key, store::file_hash(&file)?);
                }
            }
        }
    }
    Ok(result)
}
pub fn verify(root: &Path) -> Result<usize> {
    ensure!(
        real(root)?.is_dir() && real(&root.join(MANIFEST))?.is_file(),
        "Projektmappe / Cartella"
    );
    let expected: BTreeMap<String, String> =
        serde_json::from_slice(&store::read(&root.join(MANIFEST), 48)?)?;
    ensure!(expected.contains_key(STATUS), "Prüfstand / Stato");
    let actual = inventory(root)?;
    for (key, hash) in &expected {
        ensure!(
            actual.get(key) == Some(hash),
            "Geändert oder fehlt / Modificato o assente · {key}"
        );
    }
    for key in actual.keys() {
        ensure!(
            expected.contains_key(key),
            "Zusätzliche Datei / File aggiuntivo · {key}"
        );
    }
    Ok(actual.len())
}
/// Keep the manifest digest from the precise export shown in the UI.
/// Even replacing both the index and its list of checksums invalidates it.
pub(crate) fn manifest_digest(root: &Path) -> Result<String> {
    let path = root.join(MANIFEST);
    ensure!(
        real(root)?.is_dir() && real(&path)?.is_file(),
        "Projektmappe / Dossier"
    );
    store::file_hash(&path)
}

pub(crate) fn checked_index(root: &Path, digest: &str) -> Result<PathBuf> {
    let path = root.join(overview::FILE);
    ensure!(
        manifest_digest(root)? == digest && real(&path)?.is_file(),
        "Projektmappe geändert / Dossier modificato"
    );
    verify(root)?;
    ensure!(
        manifest_digest(root)? == digest,
        "Projektmappe geändert / Dossier modificato"
    );
    Ok(path)
}

fn freeze(root: &Path) -> Result<()> {
    let list = inventory(root)?;
    fs::write(root.join(MANIFEST), serde_json::to_vec_pretty(&list)?)?;
    verify(root)?;
    Ok(())
}
fn copy_documents(
    t: &Template,
    root: &Path,
    variant: &str,
    caption: &str,
    settings: &Settings,
    r: &ResultSet,
    input: &areas::Transfer,
    l: Lang,
) -> Result<Json> {
    let audit = &settings.audit;
    let dir = root.join("Belege").join(variant);
    fs::create_dir_all(&dir)?;
    let schedule: Json = serde_json::from_slice(&store::read(
        &root
            .join("Plaene")
            .join(variant)
            .join("Anschluesse/Anschluesse.json"),
        128,
    )?)?;
    use review::photos;
    let locations: photos::Index = serde_json::from_value(schedule)?;
    let records = audit
        .evidence
        .get(photos::KEY)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let register = photos::rows(&locations, records, &r.review.scope, true);
    photos::write(&dir, caption, &register, l)?;
    let mut xlsx_errors = BTreeSet::new();
    let mut files = Vec::new();
    let mut valid: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut key_number = 0;
    for (key, items) in &audit.evidence {
        key_number += 1;
        for (i, d) in items.iter().enumerate() {
            let mut item = json!({"requirement":key,"name":d.name,"sha256":d.sha256,"bytes":d.bytes,"scope":d.scope});
            let path = d.file();
            let suffix = Path::new(&d.name)
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            let photo = if key == photos::KEY {
                register.get(i)
            } else {
                None
            };
            let name = if let Some(row) = photo {
                item["photo"] = json!(row);
                format!("Fotodokumentation/{}", row.filename)
            } else {
                format!("BH-{key_number:03}-{:03}.{suffix}", i + 1)
            };
            let target = dir.join(&name);
            let issue = if let Some(issue) = photo.and_then(|row| row.issue) {
                Some(issue)
            } else if key.starts_with("app-")
                && (r.review.application_scope.is_empty() || !application::valid_type(key, &d.name))
            {
                Some("application")
            } else if d.scope
                != application::scope(key, &r.review.scope, &r.review.application_scope)
            {
                Some("revision")
            } else if path.is_err() {
                Some("missing-or-changed")
            } else if matches!(key.as_str(), "doc-04" | "doc-20") && suffix != "xlsx" {
                Some("xlsx-required")
            } else if suffix == "xlsx"
                && Book::check_xlsx(fs::File::open(path.as_ref().unwrap())?).is_err()
            {
                Some("invalid-xlsx")
            } else if matches!(key.as_str(), "doc-04" | "doc-20") {
                match exchange::inspect(t, path.as_ref().unwrap(), &input.fields) {
                    Ok(wb) => {
                        let problem = (!wb.compatible()).then_some("xlsx-inputs");
                        if !wb.errors.is_empty() {
                            xlsx_errors.insert(key.to_owned());
                        }
                        item["xlsx"] = json!({"layout":wb.layout,"checked":wb.compared,"type_labels":wb.type_labels.len(),"different":wb.different,"unmapped":wb.unmapped,"errors":wb.errors});
                        fs::write(
                            dir.join(format!("{name}.json")),
                            serde_json::to_vec_pretty(&wb)?,
                        )?;
                        problem
                    }
                    Err(e) => {
                        item["error"] = json!(e.to_string());
                        Some("xlsx-project")
                    }
                }
            } else if target.exists() {
                Some("duplicate")
            } else {
                None
            };
            if let Some(reason) = issue {
                item["excluded"] = json!(reason);
            } else {
                if photo.is_some() {
                    fs::create_dir_all(dir.join("Fotodokumentation"))?;
                }
                fs::copy(path?, &target)?;
                ensure!(
                    store::file_hash(&target)? == d.sha256,
                    "Beleg geändert / Allegato modificato · {}",
                    d.name
                );
                let local = format!("Belege/{variant}/{name}");
                valid.entry(key.clone()).or_default().push(local.clone());
                item["path"] = json!(local);
                item["content_approved"] = json!(false);
            }
            files.push(item);
        }
    }
    let mut tab = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Unterlagen.csv"))?;
    tab.write_record([
        "ID",
        l.t("Phase", "Fase"),
        l.t("Unterlage", "Documento"),
        l.t("Prüfstand", "Stato"),
        l.t("Arbeitsstand", "Elaborato"),
        l.t("Zugeordnete Dateien", "Allegati"),
        l.t("Quelle", "Fonte"),
    ])?;
    let mut docs = Vec::new();
    for (i, task) in documents::checklist(l).into_iter().enumerate() {
        let id = format!("doc-{:02}", i + 1);
        let files = valid.get(&id).cloned().unwrap_or_default();
        let working = match i + 1 {
            5..=7 => documents::drawing(root, variant, &id).unwrap_or_default(),
            12 => format!("Berechnung/{variant}/Umweltdaten.csv"),
            18 => format!("Belege/{variant}/Fotoverzeichnis.pdf"),
            4 | 20 => format!("Berechnung/{variant}/Berechnung.pdf"),
            _ => String::new(),
        };
        let working = if !working.is_empty() && root.join(&working).is_file() {
            working
        } else {
            String::new()
        };
        let state = if !files.is_empty() && xlsx_errors.contains(&id) {
            l.t(
                "Zellfehler im Export prüfen",
                "Verificare errori nelle celle esportate",
            )
        } else if id == photos::KEY && register.iter().any(|q| q.issue.is_some()) {
            l.t(
                "Zurückgestellte Fotos prüfen",
                "Controllare le foto escluse",
            )
        } else if !files.is_empty() {
            l.t(
                "Inhalt und Herkunft prüfen",
                "Verificare contenuto e provenienza",
            )
        } else if audit.evidence.get(&id).is_some_and(|v| !v.is_empty()) {
            l.t("Zuordnung prüfen", "Verificare allegati")
        } else if !working.is_empty() && matches!(i + 1, 5..=7) {
            l.t("Entwurf prüfen", "Verificare bozza")
        } else {
            task.state
        };
        let link = review::source_url(task.source).context("Quelle / Fonte")?;
        tab.write_record([
            &id,
            &task.phase.to_string(),
            task.title,
            state,
            &working,
            &files.join(" | "),
            link,
        ])?;
        docs.push(json!({"id":id,"title":task.title,"phase":task.phase,"state":state,"working":working,"files":files,"source":link}));
    }
    tab.flush()?;
    let request = if settings.application.empty() {
        Json::Null
    } else {
        application::write(
            &dir,
            variant,
            caption,
            settings,
            &input.fields,
            r,
            &valid,
            &xlsx_errors,
            l,
        )?
    };
    Ok(
        json!({"application":request,"documents":docs,"evidence":files,"xlsx_application_attached":valid.contains_key("doc-04"),"xlsx_final_attached":valid.contains_key("doc-20"),"official_origin_verified":false}),
    )
}
pub fn export(
    s: &Study,
    t: &Template,
    dir: &Path,
    l: Lang,
    reference: &BTreeMap<String, PathBuf>,
) -> Result<()> {
    s.linked_ok()?;
    ensure!(!dir.exists(), "Neuer Ordner / Nuova cartella");
    let parent = dir.parent().context("Ausgabe / Output")?;
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".kh-dossier-{}", store::unique()));
    fs::create_dir(&tmp)?;
    let work = (|| -> Result<()> {
        export_checked(s, t, &tmp.join("Berechnung"), l, reference)?;
        crate::klimahaus::export(s, &tmp.join("Plaene"), l)?;
        let proof = crate::engine::fem::validation::verify(&crate::engine::Cancel::default())?;
        fs::write(
            tmp.join("FEM-Pruefung.json"),
            serde_json::to_vec_pretty(&proof)?,
        )?;
        let mut variants = Vec::new();
        let mut page = overview::Overview::default();
        for (i, c) in s.project.cases.iter().enumerate() {
            let key = format!("V{:02}", i + 1);
            let sub = tmp.join("Berechnung").join(&key);
            let r: ResultSet = serde_json::from_slice(&store::read(&sub.join("Statik.json"), 32)?)?;
            let settings = Settings::for_case(&s.project, c);
            ensure!(
                r.review.scope == review::scope(&s.project, c, &settings),
                "Stand / Revisione · {key}"
            );
            let caption = format!(
                "{}    /    {}    /    {}    /    {}",
                s.project.name,
                c.name,
                key,
                &r.review.scope[..12]
            );
            let fem = review::joint::numerical::output::export(
                &sub,
                c,
                &settings,
                &r,
                &caption,
                l,
                proof.passed,
            )?;
            let (input, area_check) = areas::write(s, c, &tmp, &key, &r, l)?;
            let assigned = copy_documents(t, &tmp, &key, &caption, &settings, &r, &input, l)?;
            let mut comparison = None;
            let mut cmp = Json::Null;
            if reference.contains_key(&c.name) {
                let a: Comparison = serde_json::from_slice(&store::read(
                    &sub.join("ProCasaClima/Abgleich.json"),
                    32,
                )?)?;
                ensure!(
                    a.model_sha256 == r.model_sha256
                        && a.input_sha256 == r.input_sha256
                        && a.template_sha256 == r.template_sha256,
                    "Stand / Revisione · {key}"
                );
                cmp = json!({"source_sha256":a.source_sha256,"inputs":a.fields,"evaluated":a.results.len(),"deviations":a.deviations,"missing":a.missing,"additional_inputs":a.extra,"input_changes":a.input_changes,"annual_complete":a.annual_complete,"matches_available":a.matches(),"cells":a.cells.as_ref().map(|v|&v.total),
                    "structure":a.structure.as_ref(),
                    "precision":a.precision.as_ref().map(|p|json!({"inputs":p.inputs.len(),"windows_decimal":p.windows_decimal,
                        "control_agrees":a.control_agrees(),"control":p.control.as_ref().map(|v|&v.total)}))});
                comparison = Some(a);
            }
            page.add(overview::Variant {
                root: &tmp,
                study: s,
                ordinal: i,
                result: &r,
                source: comparison.as_ref(),
                fem: fem.as_ref(),
                l,
            })?;
            variants.push(json!({"folder":key,"name":c.name,"areas":area_check,"example":r.example,"model_sha256":r.model_sha256,"input_sha256":r.input_sha256,
                "review_scope":r.review.scope,"issues":r.issues,"errors":r.errors,"review":r.review.checks,"comparison":cmp,"fem":fem,"attachments":assigned}));
        }
        let status = json!({"schema":"kionov.klimahaus.dossier/1","project":s.project.name,"study_sha256":store::fingerprint(s),
            "version":VERSION,"template_sha256":t.sha256,"variants":variants,"approved":false,
            "note":l.t("Arbeitsstand. Zuordnung, fachliche Nachweise und offizieller Export sind separat zu prüfen. Die Prüfsummen belegen die Konsistenz der Dateien innerhalb dieser Mappe.",
                "Bozza. Verificare separatamente gli allegati, le prove tecniche e l'esportazione ufficiale. Le impronte verificano la coerenza dei file nella cartella.")});
        fs::write(tmp.join(STATUS), serde_json::to_vec_pretty(&status)?)?;
        page.save(&tmp, &s.project.name, l)?;
        freeze(&tmp)?;
        ensure!(!dir.exists(), "Neuer Ordner / Nuova cartella");
        fs::rename(&tmp, dir)?;
        Ok(())
    })();
    if work.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    work
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn index_is_bound_to_the_initial_export() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("kh-{}", store::unique()));
        fs::create_dir(&dir)?;
        fs::write(dir.join(STATUS), b"{}")?;
        freeze(&dir)?;
        let legacy = manifest_digest(&dir)?;
        assert!(checked_index(&dir, &legacy).is_err());
        let index = dir.join(overview::FILE);
        fs::write(&index, b"example")?;
        freeze(&dir)?;
        let original = manifest_digest(&dir)?;
        assert_eq!(checked_index(&dir, &original)?, index);
        fs::write(&index, b"replaced")?;
        assert!(checked_index(&dir, &original).is_err());
        freeze(&dir)?;
        assert!(checked_index(&dir, &original).is_err());
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn detect_changes() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("kh-{}", store::unique()));
        fs::create_dir(&dir)?;
        fs::write(dir.join(STATUS), b"{}")?;
        fs::create_dir(dir.join("Pfad"))?;
        let file = dir.join("Pfad/Test");
        fs::write(&file, b"test")?;
        freeze(&dir)?;
        assert_eq!(verify(&dir)?, 2);
        fs::write(&file, b"neu")?;
        assert!(verify(&dir).is_err());
        fs::write(&file, b"test")?;
        fs::write(dir.join("extra"), b"extra")?;
        assert!(verify(&dir).is_err());
        fs::remove_file(dir.join("extra"))?;
        fs::remove_file(&file)?;
        assert!(verify(&dir).is_err());
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
