//! A newly registered project can be byte-for-byte identical to the
//! template. Separate file identity from workbook content. The Windows
//! bridge additionally resolves the current user's Documents folder and
//! checks the live workbook before issuing any edits.
use super::*;
use std::os::windows::{fs::MetadataExt, io::AsRawHandle};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT, GetFileInformationByHandle,
};

const NOT_REGISTERED: &str =
    "Neues Launcher-Projekt wählen / Selezionare un nuovo progetto nel launcher";
fn registration(folder: &str, title: &str) -> bool {
    let Some(s) = folder.strip_prefix(title).and_then(|s| s.strip_prefix('_')) else {
        return false;
    };
    !title.is_empty()
        && s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

pub(super) fn project_file(source: &Path, template: &Path, title: &str) -> Result<()> {
    ensure!(
        source.is_absolute() && source.file_stem().and_then(|s| s.to_str()) == Some(title),
        "Dateiname / Nome · {title}"
    );
    let dir = source.parent().context(NOT_REGISTERED)?;
    let base = dir.parent().context(NOT_REGISTERED)?;
    ensure!(
        dir.file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| registration(s, title))
            && base.ends_with("CasaClima/ProCasaClima/project"),
        "{NOT_REGISTERED}"
    );
    for p in [source, dir, base] {
        let v = p.symlink_metadata()?;
        ensure!(
            v.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
            "{NOT_REGISTERED}"
        );
    }
    let file = std::fs::File::open(source)?;
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    // SAFETY: file owns the live handle and info has the layout required
    // by this API. A nonzero return confirms all output fields were set.
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) };
    if ok == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    // SAFETY: the call above succeeded.
    let info = unsafe { info.assume_init() };
    ensure!(
        info.nNumberOfLinks == 1 && source.canonicalize()? != template.canonicalize()?,
        "Projekt und Vorlage müssen getrennte Dateien sein / Progetto e modello devono essere file distinti"
    );
    Ok(())
}

#[derive(Serialize)]
pub struct EmptyProject {
    schema: &'static str,
    pub source_sha256: String,
    template_sha256: String,
    model_sha256: String,
    variant: String,
    sheets: BTreeMap<String, SheetStart>,
}

#[derive(Default, Serialize)]
struct SheetStart {
    area: String,
    cells: Vec<(String, u32, u32, Input)>,
}

impl EmptyProject {
    // IMPORTA may replace every editable value. Only a fresh independent
    // launcher copy can be a target. The original, the template and any
    // previously saved project are ineligible, even with an empty E13.
    pub(crate) fn for_import(
        t: &Template,
        target: &Path,
        original: &str,
        export: &str,
    ) -> Result<Self> {
        let title = target
            .file_stem()
            .and_then(|s| s.to_str())
            .context(NOT_REGISTERED)?;
        ensure!(
            target
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("xlsm")),
            "{NOT_REGISTERED}"
        );
        project_file(target, &t.path, title)?;
        ensure!(
            store::file_hash(target)? == t.sha256 && store::file_hash(&t.path)? == t.sha256,
            "{NOT_REGISTERED}"
        );
        let mut baseline = Self {
            schema: "kionov.klimahaus.empty/1",
            source_sha256: t.sha256.clone(),
            template_sha256: t.sha256.clone(),
            model_sha256: export.to_owned(),
            variant: original.to_owned(),
            sheets: BTreeMap::new(),
        };
        for key in t.book.inputs().filter(|&k| t.allowed_input(k)) {
            let sheet = &t.book.sheets()[key.sheet as usize];
            ensure!(!t.book.is_formula(key), "{}", t.book.label(key));
            baseline.add(sheet, key, t.book.stored(key))?;
        }
        baseline.ranges()?;
        Ok(baseline)
    }

    pub(super) fn new(t: &Template, run: &Run, hash: String) -> Self {
        Self {
            schema: "kionov.klimahaus.empty/1",
            source_sha256: hash,
            template_sha256: t.sha256.clone(),
            model_sha256: run.result.model_sha256.clone(),
            variant: run.result.variant.clone(),
            sheets: BTreeMap::new(),
        }
    }
    pub(super) fn add(&mut self, sheet: &str, k: Key, initial: Value) -> Result<()> {
        let v = if initial.is_empty() {
            Input::Blank
        } else {
            Input::from_value(initial)?
        };
        self.sheets
            .entry(sheet.to_owned())
            .or_default()
            .cells
            .push((k.address(), k.row, k.col, v));
        Ok(())
    }
    pub(super) fn ranges(&mut self) -> Result<()> {
        for (name, q) in &mut self.sheets {
            let mut last = Key {
                sheet: 0,
                row: 2,
                col: 2,
            };
            q.cells.sort_by_key(|(_, r, c, _)| (*r, *c));
            for (_, r, c, _) in &q.cells {
                last.row = last.row.max(*r);
                last.col = last.col.max(*c);
            }
            ensure!(
                u64::from(last.row) * u64::from(last.col) <= 2_000_000,
                "Excel · {name}"
            );
            q.area = format!("A1:{}", last.address());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_registered_working_copy() -> Result<()> {
        const ID: &str = "decaf012-3456-4000-8000-0123456789ab";
        let title = "Muster A";
        let folder = format!("{title}_{ID}");
        assert!(registration(&folder, title));
        assert!(!registration(&folder, "Muster B"));
        assert!(!registration(&format!("{folder}0"), title));
        assert!(!registration(&folder.replace("012-", "012_"), title));
        assert!(!registration(&folder.replace("dec", "zzz"), title));
        let p = std::env::temp_dir()
            .join(format!("bp-{}", store::unique()))
            .join("CasaClima/ProCasaClima");
        let dir = p.join("project").join(&folder);
        std::fs::create_dir_all(&dir)?;
        let original = p.join("template.xlsm");
        let path = dir.join("Muster A.xlsm");
        std::fs::write(&original, b"synthetic identity test")?;
        std::fs::copy(&original, &path)?;
        assert_eq!(store::file_hash(&original)?, store::file_hash(&path)?);
        project_file(&path, &original, title)?;
        assert!(project_file(&path, &path, title).is_err());
        assert!(project_file(&path, &original, "Muster B").is_err());
        assert!(project_file(&original, &original, "template").is_err());
        std::fs::remove_file(&path)?;
        std::fs::hard_link(&original, &path)?;
        assert!(project_file(&path, &original, title).is_err());
        std::fs::remove_file(path)?;
        std::fs::remove_file(original)?;
        std::fs::remove_dir(&dir)?;
        std::fs::remove_dir(p.join("project"))?;
        std::fs::remove_dir(&p)?;
        let cc = p.parent().unwrap();
        std::fs::remove_dir(cc)?;
        std::fs::remove_dir(cc.parent().unwrap())?;
        Ok(())
    }
    #[test]
    #[ignore = "read-only preflight of a freshly registered synthetic project"]
    fn check_fresh_launcher_project() -> Result<()> {
        let (Ok(path), Ok(xlsm), Ok(variant)) = (
            std::env::var("KIONOV_KH_EMPTY_STUDY"),
            std::env::var("KIONOV_KH_EMPTY_PROJECT"),
            std::env::var("KIONOV_KH_EMPTY_VARIANT"),
        ) else {
            return Ok(());
        };
        std::thread::Builder::new()
            .stack_size(96 * 1024 * 1024)
            .spawn(move || -> Result<()> {
                let t = Template::load(None)?;
                let s = Study::open(Path::new(&path))?;
                let p = &s.project;
                ensure!(p.sample && p.uid == "DEMO-HUELLE-6", "Haus am Hof");
                let c = p.cases.iter().find(|c| c.name == variant).context("A/B")?;
                let run = calculate(&t, p, c, &Settings::for_case(p, c), false)?;
                let blank = checked_empty_project(&t, &run, Path::new(&xlsm))?;
                let hash = &blank.source_sha256;
                let cells = blank.sheets.values().map(|q| q.cells.len()).sum::<usize>();
                assert!(cells > 5755 && cells >= run.plan.fields.len());
                println!(
                    "Live preflight · {} sheets · {cells} inputs",
                    blank.sheets.len()
                );
                if let Some(out) = std::env::var_os("KIONOV_KH_EMPTY_PROBE") {
                    let dest = PathBuf::from(out).join(format!("{variant}-Startwerte.json"));
                    ensure!(!dest.exists(), "Test");
                    store::write(&dest, &serde_json::to_vec(&blank)?)?;
                }
                assert_eq!(hash, &store::file_hash(Path::new(&xlsm))?);
                assert!(empty_project(&t, &run, &t.path).is_err());
                if hash == &t.sha256 {
                    assert!(compare(&t, &run, Path::new(&xlsm)).is_err());
                }
                println!("Launcher {variant} · {} · {hash}", run.plan.fields.len());
                Ok(())
            })?
            .join()
            .expect("Launcher")
    }
}
