//! Explicit Windows action only. Keep the approved metadata, plan, executable
//! script and imported workbook bound to their digests until Excel has exited.
use super::*;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::{fs::OpenOptionsExt, process::CommandExt};
use std::process::Command;

mod measurement;
pub use measurement::measure_files;
mod opened;
pub use opened::measure_windows;
pub(crate) use opened::registered_inputs;

const SCRIPT: &[u8] = include_bytes!("../../../../../../KlimaHaus-Pruefkopie.ps1");
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn local(path: &Path) -> Result<PathBuf> {
    let p = std::path::absolute(path)?;
    ensure!(
        matches!(p.components().next(),Some(std::path::Component::Prefix(x)) if matches!(x.kind(),std::path::Prefix::Disk(_)))
            && p.components()
                .all(|x| !matches!(x, std::path::Component::ParentDir)),
        "Lokalen Ordner wählen / Scegliere una cartella locale"
    );
    for parent in p.ancestors().filter(|p| p.exists()) {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            parent.symlink_metadata()?.file_attributes() & 0x400 == 0,
            "Verknüpfung / Collegamento"
        );
    }
    Ok(p)
}
fn locked(path: &Path, pin: &str) -> Result<(File, Vec<u8>)> {
    let mut handle = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(path)
        .context("Datei schließen und erneut prüfen / Chiudere il file e ripetere la verifica")?;
    let mut bytes = Vec::new();
    Read::by_ref(&mut handle)
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 64 * 1024 * 1024 && store::hash(&bytes) == pin,
        "Excel · SHA-256"
    );
    Ok((handle, bytes))
}
fn run_bridge(
    path: &Path,
    dir: &Path,
    p: &Plan,
    saved: Option<&str>,
) -> Result<(String, String, Option<verify::Reopened>)> {
    let digest = store::hash(&serde_json::to_vec_pretty(p)?);
    let log = invoke(
        path,
        dir,
        "Ergaenzungsplan.json",
        &digest,
        &p.import_sha256,
        saved.map(|pin| ("-CopyDigest", pin)),
    )?;
    parse_copy(&log, dir, saved)
}

fn invoke(
    path: &Path,
    dir: &Path,
    name: &str,
    digest: &str,
    input_sha256: &str,
    mode: Option<(&str, &str)>,
) -> Result<String> {
    let (_plan, _) = locked(&dir.join(name), digest)?;
    run_script(dir, "KlimaHaus-Pruefkopie.ps1", SCRIPT, |command| {
        command
            .arg("-Imported")
            .arg(path)
            .arg("-Digest")
            .arg(digest)
            .arg("-ImportDigest")
            .arg(input_sha256);
        if let Some((flag, value)) = mode {
            command.arg(flag).arg(value);
        }
    })
}

// Only the compiled-in script is executed. Hold both script and plans
// read-only across the entire child process for each separate action.
fn run_script(
    dir: &Path,
    name: &str,
    bytes: &[u8],
    parameters: impl FnOnce(&mut Command),
) -> Result<String> {
    let shell = PathBuf::from(std::env::var_os("SystemRoot").context("Windows")?)
        .join("System32/WindowsPowerShell/v1.0");
    let script = dir.join(name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&script)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    let (guard, _) = locked(&script, &store::hash(bytes))?;
    let mut command = Command::new(shell.join("powershell.exe"));
    command
        .env("PSModulePath", shell.join("Modules"))
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-STA", "-File"])
        .arg(&script);
    parameters(&mut command);
    let out = command.output();
    drop(guard);
    // This private runner was created exclusively for this call. Keep
    // the plan and the output, not a second executable beside the report.
    if script.symlink_metadata()?.file_type().is_file()
        && store::file_hash(&script)? == store::hash(bytes)
    {
        std::fs::remove_file(&script)?;
    }
    let out = out?;
    ensure!(
        out.stdout.len() <= 12 * 1024 * 1024,
        "Excel · Protokoll zu groß / Registro troppo grande"
    );
    let log = String::from_utf8(out.stdout)?;
    let message = log
        .lines()
        .find_map(|s| s.strip_prefix("BP-COPY-ERROR "))
        .unwrap_or("Excel");
    ensure!(
        out.status.success(),
        "Excel · Prüfung abgebrochen / Verifica interrotta · {message}"
    );
    Ok(log)
}

fn parse_copy(
    log: &str,
    dir: &Path,
    saved: Option<&str>,
) -> Result<(String, String, Option<verify::Reopened>)> {
    let line = log
        .lines()
        .find_map(|s| {
            s.strip_prefix(if saved.is_some() {
                "BP-REOPEN-OK "
            } else {
                "BP-COPY-OK "
            })
        })
        .context("Excel · Protokoll / Registro")?;
    let (build, rest) = line.split_once(' ').context("Excel · SHA-256")?;
    let (sha, readings) = if let Some(pin) = saved {
        let (sha, result) = rest
            .split_once(' ')
            .context("Excel · Ergebnis / Risultato")?;
        ensure!(
            pin.eq_ignore_ascii_case(sha) && result.len() <= 1024 * 1024,
            "Excel · Prüfkopie / Copia"
        );
        (sha, Some(serde_json::from_str::<verify::Reopened>(result)?))
    } else {
        (rest, None)
    };
    ensure!(
        !build.is_empty()
            && build.bytes().all(|b| b.is_ascii_digit() || b == b'.')
            && store::file_hash(&dir.join("Pruefkopie.xlsm"))?.eq_ignore_ascii_case(sha),
        "Excel · SHA-256"
    );
    Ok((build.into(), sha.to_ascii_lowercase(), readings))
}

// An interrupted Excel run must never present an unverified workbook under
// the requested destination. Keep the failed attempt intact for diagnosis.
fn pending(folder: &Path) -> Result<PathBuf> {
    let mut name = folder.file_name().context("Ordner / Cartella")?.to_owned();
    name.push(".unbestaetigt");
    let path = folder.with_file_name(name);
    std::fs::create_dir(&path).with_context(|| {
        format!(
            "Neuen Ordner wählen / Scegliere una nuova cartella · {}",
            path.display()
        )
    })?;
    Ok(path)
}

fn publish(staging: &Path, destination: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileW;
    ensure!(
        staging.parent() == destination.parent() && local(staging)?.is_dir(),
        "Prüfordner / Cartella di verifica"
    );
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let from = wide(staging);
    let to = wide(destination);
    // SAFETY: Both NUL-terminated buffers live until the call returns.
    // MoveFileW never replaces a path created while Excel was working.
    if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
        return Err(std::io::Error::last_os_error()).context("Prüfordner / Cartella di verifica");
    }
    Ok(())
}

pub fn create_copy(t: &Template, files: &Files, p: &Plan, dir: &Path, l: Lang) -> Result<Proof> {
    let path = local(&files.imported)?;
    let folder = local(dir)?;
    ensure!(
        !folder.try_exists()?,
        "Neuen Ordner wählen / Scegliere una nuova cartella"
    );
    files.check(t, p)?;
    let (_handle, import) = locked(&path, &p.import_sha256)?;
    let template = store::read(&t.path, 64)?;
    package::check(&template, &import)?;
    drop(template);
    drop(import);
    let work = pending(&folder)?;
    let checked = check_in_folder(t, files, p, &work, &path, l).and_then(|proof| {
        files.check(t, p)?;
        ensure!(
            store::file_hash(&work.join("Pruefkopie.xlsm"))? == proof.copy_sha256,
            "Excel · SHA-256"
        );
        publish(&work, &folder)?;
        Ok(proof)
    });
    checked.map_err(|e| {
        anyhow::anyhow!(
            "{} · {e:#} · {}",
            l.t(
                "Prüfkopie unbestätigt. Neuen Zielordner verwenden",
                "Copia non confermata. Usare una nuova cartella"
            ),
            work.display()
        )
    })
}

fn check_in_folder(
    t: &Template,
    files: &Files,
    p: &Plan,
    folder: &Path,
    path: &Path,
    l: Lang,
) -> Result<Proof> {
    p.write(folder, l)?;
    let (build, digest, _) = run_bridge(path, folder, p, None)?;
    let copy = folder.join("Pruefkopie.xlsm");
    let (_copy, bytes) = locked(&copy, &digest)?;
    package::check(&store::read(&t.path, 64)?, &bytes)?;
    drop(bytes);
    files.check(t, p)?;
    let (second, _, readings) = run_bridge(&copy, folder, p, Some(&digest))?;
    ensure!(second == build, "Excel · Version / Versione");
    let readings = readings.context("Kopie erneut prüfen / Ripetere la verifica")?;
    verify::read_back(t, files, p, &copy, folder, Some((build, readings)), l)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_complete_folder_can_be_published_to_a_new_path() -> Result<()> {
        let base = std::env::temp_dir().join(format!(
            "bp-return-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        std::fs::create_dir(&base)?;
        let dest = base.join("Netz A");
        let work = pending(&dest)?;
        assert!(!dest.exists() && work.is_dir() && work.ends_with("Netz A.unbestaetigt"));
        assert!(pending(&dest).is_err());
        std::fs::create_dir(&dest)?;
        assert!(publish(&work, &dest).is_err());
        assert!(work.is_dir() && dest.is_dir());
        std::fs::remove_dir(&dest)?;
        publish(&work, &dest)?;
        assert!(dest.is_dir() && !work.exists());
        std::fs::remove_dir(&dest)?;
        std::fs::remove_dir(&base)?;
        Ok(())
    }
}
