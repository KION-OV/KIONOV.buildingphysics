// Optional local command for KIONOV.buildingphysics. The actual Plan codec
// and revision store come from the same checkout as KIONOV-PlanReader.
mod series {
    use crate::{detail, modellkern};
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    fn test_name(code: &str) -> bool {
        code.starts_with("KH-")
            && code.len() <= 18
            && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }

    fn destination(source: &Path) -> PathBuf {
        source.with_extension("kplan")
    }

    fn write(source: &Path) -> Result<(String, bool), String> {
        let path = destination(source);
        let code = source
            .file_stem()
            .and_then(|name| name.to_str())
            .ok_or("Plan-ID")?;
        if !test_name(code) || path.is_symlink() || path.try_exists().map_err(|e| e.to_string())? {
            return Err(format!("KIONOV.plan · {code}"));
        }
        let file = std::fs::File::open(source).map_err(|e| e.to_string())?;
        let mut raw = vec![];
        use std::io::Read;
        file.take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut raw)
            .map_err(|e| e.to_string())?;
        if raw.len() > 32 * 1024 * 1024 {
            return Err("KIONOV.plan · 32 MiB".into());
        }
        let json: serde_json::Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        let meta = &json["cad_ng"]["meta"];
        let uid = meta["uid"].as_str().ok_or("KIONOV.plan · UID")?;
        if !(uid.starts_with("BP137-") || uid.starts_with("BP137P-"))
            || meta["code"].as_str() != Some(code)
            || json["format_version"] != 1
        {
            return Err(format!("KIONOV.plan · {code} · ID"));
        }
        drop(json);
        let ((doc, book), legacy) = detail::decode_project(&raw)?;
        if legacy {
            return Err(format!("KIONOV.plan · {code} · Format 1"));
        }
        let saved = modellkern::save(&path, &doc, &book, None)?;
        let (after, other, revision) = modellkern::load(&path)?;
        if revision != saved.revision || revision.number != 1 || after != doc || other != book {
            return Err(format!("KIONOV.plan · {code} · Revision"));
        }
        let fits = crate::planblatt::fits(&after, &other, &other.meta).is_ok();
        Ok((code.to_string(), fits))
    }

    pub fn run() -> Result<(), String> {
        let mut args = std::env::args_os().skip(1);
        let command = args.next().ok_or("--kh-write")?;
        let dir = PathBuf::from(args.next().ok_or("--kh-write <KIONOV.plan>")?);
        if command != "--kh-write"
            || args.next().is_some()
            || !dir.is_absolute()
            || dir.is_symlink()
            || !dir.is_dir()
            || !dir.ends_with("KIONOV.plan")
        {
            return Err("--kh-write <KIONOV.plan>".into());
        }
        let mut queue = Vec::new();
        for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let item = entry.map_err(|e| e.to_string())?;
            let file = item.path();
            let kind = item.file_type().map_err(|e| e.to_string())?;
            if !kind.is_file() || file.extension().is_none_or(|x| x != "json") {
                return Err("KIONOV.plan · JSON".into());
            }
            queue.push(file);
        }
        if queue.is_empty() {
            return Err("KIONOV.plan · JSON".into());
        }
        queue.sort();
        let mut pages = std::collections::BTreeMap::new();
        for file in &queue {
            let (code, fits) = write(file)?;
            if pages.insert(code, fits).is_some() {
                return Err("KIONOV.plan · ID".into());
            }
        }
        println!(
            "KIONOV.plan/2 {}",
            serde_json::to_string(&pages).map_err(|e| e.to_string())?
        );
        Ok(())
    }
}

fn main() {
    if let Err(e) = series::run() {
        eprintln!("{e}");
        std::process::exit(2);
    }
}
