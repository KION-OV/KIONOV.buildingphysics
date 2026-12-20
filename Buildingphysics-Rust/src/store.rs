use anyhow::{Context, Result, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
pub fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub fn fingerprint(object: &impl Serialize) -> String {
    let mut state = Sha256::new();
    {
        let mut writer = std::io::BufWriter::with_capacity(16384, &mut state);
        serde_json::to_writer(&mut writer, object).expect("serializable data");
        writer.flush().expect("sha256");
    }
    format!("{:x}", state.finalize())
}
pub fn file_hash(path: &Path) -> Result<String> {
    let mut f = fs::File::open(path)?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(format!("{:x}", h.finalize()))
}
pub fn read(path: &Path, max_mb: u64) -> Result<Vec<u8>> {
    let file = fs::File::open(path).with_context(|| path.display().to_string())?;
    let limit = max_mb * 1024 * 1024;
    let info = file.metadata()?;
    ensure!(
        info.is_file() && info.len() <= limit,
        "Dateigröße / Dimensione file · {max_mb} MiB"
    );
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "Dateigröße / Dimensione file");
    Ok(bytes)
}
pub fn unique() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}-{}",
        chrono::Utc::now().format("%Y%m%dT%H%M%S%.6fZ"),
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    )
}
pub fn write(path: &Path, data: &[u8]) -> Result<()> {
    atomic_file(path, |out| {
        out.write_all(data)?;
        Ok(())
    })
}
pub fn atomic_file(path: &Path, save: impl FnOnce(&mut fs::File) -> Result<()>) -> Result<()> {
    let parent = path.parent().context("Pfad / percorso")?;
    let tmp = parent.join(format!(".bp-{}.tmp", unique()));
    let mut w = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let res = (|| -> Result<()> {
        save(&mut w)?;
        w.sync_all()?;
        drop(w);
        fs::rename(&tmp, path).with_context(|| path.display().to_string())?;
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(tmp);
    }
    res
}
pub fn local() -> PathBuf {
    if let Some(dir) = std::env::var_os("KIONOV_BP_HOME") {
        return dir.into();
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("./KIONOV"));
    data_dir(&exe, |dir| {
        dir.join("Cargo.toml").is_file()
            && dir.join("src/store.rs").is_file()
            && dir.join("KlimaHaus-Quellen.json").is_file()
    })
}

// A portable application may itself be unpacked in a folder named "release".
// Only a Cargo target inside this project's source tree uses the project root.
// In particular, do not compile the builder's absolute home directory into the app.
fn data_dir(exe: &Path, is_project: impl Fn(&Path) -> bool) -> PathBuf {
    let dir = exe.parent().unwrap_or(Path::new("."));
    if (dir.ends_with("release") || dir.ends_with("debug"))
        && let Some(target) = dir
            .ancestors()
            .skip(1)
            .take(3)
            .find(|p| p.ends_with("target"))
        && let Some(project) = target.ancestors().skip(1).take(3).find(|p| is_project(p))
    {
        return project.join("Lokal");
    }
    dir.join("Lokal")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_storage_follows_the_running_copy() {
        for p in [
            "kit/KIONOV-buildingphysics",
            "install/release/app.exe",
            "foreign/target/debug/app",
            "source/not-target/release/app",
        ] {
            let exe = Path::new(p);
            assert_eq!(
                data_dir(exe, |dir| dir == Path::new("source")),
                exe.parent().unwrap().join("Lokal")
            );
        }
    }

    #[test]
    fn in_tree_builds_share_the_source_data_directory() {
        for p in [
            "source/target/release/app.exe",
            "source/target/debug/app",
            "source/target/linux/x86_64-unknown-linux-musl/release/app",
            "source/Linux/Portable/target/release/app",
        ] {
            assert_eq!(
                data_dir(Path::new(p), |dir| dir == Path::new("source")),
                Path::new("source/Lokal")
            );
        }
    }
}
