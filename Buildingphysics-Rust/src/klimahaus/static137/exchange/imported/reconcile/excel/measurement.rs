//! Windows only. Validate and lock both workbook states before the
//! first Excel call. Each role starts a clean, read-only, session with macros disabled.
use super::super::measure::{self as protocol, Comparison, Observation, Request};
use super::*;

fn read_one(
    path: &Path,
    dir: &Path,
    digest: &str,
    pin: &str,
    role: &str,
) -> Result<(String, Observation)> {
    let log = invoke(
        path,
        dir,
        protocol::ADDRESS_FILE,
        digest,
        pin,
        Some(("-ReadRole", role)),
    )?;
    let mut messages = log.lines().filter_map(|s| s.strip_prefix("BP-MEASURE-OK "));
    let line = messages
        .next()
        .context("Excel · Messprotokoll / Registro")?;
    ensure!(messages.next().is_none(), "Excel · {role}");
    let (version, tail) = line.split_once(' ').context("Excel · Version / Versione")?;
    let (sha, raw) = tail.split_once(' ').context("Excel · SHA-256")?;
    ensure!(
        protocol::valid_build(version) && sha == pin,
        "Excel · {role} · SHA-256"
    );
    let values: Observation = serde_json::from_str(raw)?;
    ensure!(
        values.role == role && values.sha256 == pin,
        "Excel · {role}"
    );
    Ok((version.into(), values))
}

pub fn measure_files(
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
    let (_first, left) = locked(&original, &a.original_sha256)?;
    package::check(&template, &left)?;
    drop(left);
    let (_second, right) = locked(&imported, &a.import_sha256)?;
    package::check(&template, &right)?;
    drop((right, template));
    let work = pending(&folder)?;
    let check = || -> Result<Comparison> {
        let digest = a.save(&work)?;
        let (version, x) = read_one(&original, &work, &digest, &a.original_sha256, "Original")?;
        a.check(t, files)?;
        let (second, y) = read_one(&imported, &work, &digest, &a.import_sha256, "Imported")?;
        ensure!(version == second, "Excel · Version / Versione");
        a.check(t, files)?;
        let result = protocol::finish(request, &work, l, version, digest, (x, y), None)?;
        ensure!(
            store::file_hash(&work.join(protocol::ADDRESS_FILE))? == result.addresses_sha256
                && store::file_hash(&work.join("Messwerte.json"))? == result.record_sha256,
            "Excel · SHA-256"
        );
        publish(&work, &folder)?;
        Ok(result)
    };
    check().map_err(|e| {
        anyhow::anyhow!(
            "{} · {e:#} · {}",
            l.t(
                "Excel-Vergleich unvollständig. Beide Projektdateien schließen und erneut prüfen",
                "Confronto Excel incompleto. Chiudere entrambi i progetti e riprovare"
            ),
            work.display()
        )
    })
}
