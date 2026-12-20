//! Explicit working archive for phase 1 only. Nothing here submits, signs,
//! certifies or silently substitutes a local calculation for an export.
use super::*;
use std::io::{BufReader, Read, Write};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};
const NAME: &str = "Ansuchen-Entwurf.zip";

#[derive(Serialize)]
pub struct Item {
    pub name: String,
    pub source: String,
    pub ids: Vec<String>,
    pub draft: bool,
    pub bytes: u64,
    pub sha256: String,
}
#[derive(Serialize)]
pub struct Archive {
    pub file: Option<String>,
    pub bytes: u64,
    pub max_bytes: u64,
    pub within_unsigned_limit: bool,
    pub signed: bool,
    pub entries: Vec<Item>,
    pub missing: Vec<String>,
}
/// Only paths assembled by the current dossier writer are accepted.
fn collect(root: &Path, variant: &str, docs: &[Requirement]) -> Result<(Vec<Item>, Vec<String>)> {
    let mut files = Vec::<Item>::new();
    let mut missing = Vec::new();
    for d in docs.iter().filter(|d| d.phase == 1) {
        if d.files.is_empty() && !d.conditional && d.id != "app-dates" {
            missing.push(d.id.clone());
        }
        let mut links = d.files.clone();
        let draft = links.is_empty();
        if draft
            && !d.working.is_empty()
            && matches!(
                d.id.as_str(),
                "doc-01" | "doc-05" | "doc-06" | "doc-07" | "app-b3" | "app-b4"
            )
        {
            links.push(d.working.clone());
            // A2 is the envelope overview. The detailed set also contains the
            // construction phases and existing condition, where applicable.
            // Ordinary projects get this set under doc-06. Never replace
            // user-supplied doc-05 files by drafts.
            if d.id == "doc-05"
                && d.working == format!("Plaene/{variant}/Einreichplan.pdf")
                && (matches!(d.letter.as_str(), "d" | "e")
                    || root
                        .join(format!("Plaene/{variant}/Bauphasen/Bilanz.json"))
                        .is_file())
                && let Some(sheets) = crate::klimahaus::documents::drawing(root, variant, "doc-06")
                && sheets.ends_with("/KlimaHaus.pdf")
            {
                links.push(sheets);
            }
        }
        for key in links {
            ensure!(
                !key.contains([':', '\\'])
                    && !key
                        .split('/')
                        .any(|q| q.is_empty() || q == "." || q == "..")
                    && (key.starts_with(&format!("Belege/{variant}/"))
                        || draft && key.starts_with(&format!("Plaene/{variant}/"))),
                "Anlage / Allegato"
            );
            if let Some(item) = files.iter_mut().find(|q| q.source == key) {
                item.ids.push(d.id.clone());
                continue;
            }
            let path = root.join(&key);
            let file = path
                .file_name()
                .and_then(|v| v.to_str())
                .context("Name / Nome")?;
            ensure!(!file.to_ascii_lowercase().ends_with(".xlsm"), "XLSM");
            let name = if draft {
                format!("Entwurf/{file}")
            } else {
                format!("{}/{file}", d.id)
            };
            ensure!(!files.iter().any(|q| q.name == name), "Doppelt / Duplicato");
            let metadata = fs::symlink_metadata(&path)?;
            ensure!(metadata.is_file(), "Datei / File");
            files.push(Item {
                name,
                source: key,
                ids: vec![d.id.clone()],
                draft,
                bytes: metadata.len(),
                sha256: store::file_hash(&path)?,
            });
        }
    }
    Ok((files, missing))
}
pub(super) fn write(dir: &Path, variant: &str, docs: &[Requirement]) -> Result<Archive> {
    let root = dir
        .parent()
        .and_then(Path::parent)
        .context("Projektmappe / Dossier")?;
    let (files, missing) = collect(root, variant, docs)?;
    let mut result = Archive {
        file: None,
        bytes: 0,
        max_bytes: if docs.iter().any(|d| d.id == "app-b3") {
            MAX_B3_BYTES
        } else {
            MAX_BYTES
        },
        within_unsigned_limit: false,
        signed: false,
        entries: files,
        missing,
    };
    if result.entries.is_empty() {
        return Ok(result);
    }
    let path = dir.join("Ansuchen").join(NAME);
    let output = fs::File::create_new(&path)?;
    let mut writer = ZipWriter::new(output);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for f in &result.entries {
        writer.start_file(&f.name, options)?;
        let mut source = BufReader::new(fs::File::open(root.join(&f.source))?);
        ensure!(
            std::io::copy(&mut source, &mut writer)? == f.bytes,
            "ZIP · {}",
            f.name
        );
    }
    let mut file = writer.finish()?;
    file.flush()?;
    result.bytes = file.metadata()?.len();
    drop(file);
    let mut archive = ZipArchive::new(BufReader::new(fs::File::open(&path)?))?;
    ensure!(archive.len() == result.entries.len(), "ZIP");
    for (i, f) in result.entries.iter().enumerate() {
        let mut item = archive.by_index(i)?;
        ensure!(
            item.name() == f.name && item.size() == f.bytes,
            "ZIP · {}",
            f.name
        );
        let mut hash = sha2::Sha256::default();
        let mut chunk = [0; 65536];
        use sha2::Digest;
        loop {
            let n = item.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            hash.update(&chunk[..n]);
        }
        ensure!(
            format!("{:x}", hash.finalize()) == f.sha256,
            "ZIP · {}",
            f.name
        );
    }
    drop(archive);
    result.within_unsigned_limit = result.bytes <= result.max_bytes;
    if result.within_unsigned_limit {
        result.file = Some(NAME.into())
    } else {
        fs::remove_file(path)?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_window_sheets_phases_and_attachments_remain_distinct() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("kionov-plan-{}", store::unique()));
        fs::create_dir(&dir)?;
        let sheets = dir.join("Plaene/V01");
        let uploads = dir.join("Belege/V01");
        fs::create_dir_all(&sheets)?;
        fs::create_dir_all(&uploads)?;
        let doc = |id: &str, letter: &str| Requirement {
            id: id.into(),
            letter: letter.into(),
            title: String::new(),
            phase: 1,
            source: String::new(),
            conditional: false,
            state: String::new(),
            files: vec![],
            working: crate::klimahaus::documents::drawing(&dir, "V01", id).unwrap_or_default(),
        };
        fs::write(sheets.join("KlimaHaus.pdf"), b"A4")?;
        let (items, missing) = collect(&dir, "V01", &[doc("doc-05", "a"), doc("doc-06", "a")])?;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].ids, ["doc-05", "doc-06"]);
        assert_eq!(missing.len(), 2);

        fs::write(sheets.join("Einreichplan.pdf"), b"A2")?;
        let (items, missing) = collect(&dir, "V01", &[doc("doc-05", "a"), doc("doc-06", "a")])?;
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "Entwurf/Einreichplan.pdf");
        assert_eq!(items[1].name, "Entwurf/KlimaHaus.pdf");
        assert!(items.iter().all(|i| i.draft));
        assert_eq!(missing, ["doc-05", "doc-06"]);
        assert_eq!(collect(&dir, "V01", &[doc("doc-05", "e")])?.0.len(), 2);

        let phase = sheets.join("Bauphasen");
        fs::create_dir(&phase)?;
        fs::write(phase.join("Bilanz.json"), b"{}")?;
        let (items, _) = collect(&dir, "V01", &[doc("doc-05", "a"), doc("doc-06", "a")])?;
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].ids, ["doc-05", "doc-06"]);
        fs::write(uploads.join("Auswahl.pdf"), b"Eigene Anlage")?;
        let mut supplied = doc("doc-05", "a");
        supplied.files.push("Belege/V01/Auswahl.pdf".into());
        let (items, missing) = collect(&dir, "V01", &[supplied, doc("doc-06", "a")])?;
        assert_eq!(missing, ["doc-06"]);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "doc-05/Auswahl.pdf");
        assert!(!items[0].draft && items[1].draft);
        assert_eq!(items[1].ids, ["doc-06"]);
        assert!(items.iter().all(|i| !i.name.ends_with("Einreichplan.pdf")));
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
