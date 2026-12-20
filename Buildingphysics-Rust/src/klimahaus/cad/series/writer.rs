//! Optional local Plan codec, located next to this executable. Never look for
//! an executable in the project folder or in PATH.
use super::*;
use std::process::Command;

const TOOL: &str = if cfg!(windows) {
    "KIONOV-PlanWriter.exe"
} else {
    "KIONOV-PlanWriter"
};
const WRITER: &str =
    "KIONOV-PlanWriter und Prüfsumme prüfen / Verificare KIONOV-PlanWriter e impronta";

pub(super) fn program() -> Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name(TOOL))
}

pub(super) struct Writer {
    program: PathBuf,
    digest: String,
}

impl Writer {
    pub(super) fn installed() -> Result<Self> {
        let program = program()?;
        let pin = program.with_file_name(format!("{TOOL}.sha256"));
        for f in [&program, &pin] {
            ensure!(
                fs::symlink_metadata(f).is_ok_and(|m| m.is_file()),
                "{WRITER}"
            );
        }
        let bytes = store::read(&pin, 1)?;
        let digest = store::file_hash(&program)?;
        ensure!(
            std::str::from_utf8(&bytes)?.trim_end() == format!("{digest}  {TOOL}"),
            "{WRITER}"
        );
        Ok(Self { program, digest })
    }

    pub(super) fn convert(&self, dir: &Path, sheets: &mut [Sheet]) -> Result<()> {
        ensure!(store::file_hash(&self.program)? == self.digest, "{WRITER}");
        let mut cmd = Command::new(&self.program);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let sources = std::env::current_dir()?.join(dir).join("KIONOV.plan");
        let done = cmd
            .arg("--kh-write")
            .arg(&sources)
            .output()
            .context(WRITER)?;
        ensure!(
            done.status.success(),
            "KIONOV.plan · {}",
            String::from_utf8_lossy(&done.stderr)
                .chars()
                .take(360)
                .collect::<String>()
        );
        let response = std::str::from_utf8(&done.stdout)?.trim();
        let mut pages: BTreeMap<String, bool> =
            serde_json::from_str(response.strip_prefix("KIONOV.plan/2 ").context(WRITER)?)?;
        ensure!(
            pages.len() == sheets.len() && store::file_hash(&self.program)? == self.digest,
            "{WRITER}"
        );
        for sheet in sheets {
            let code = &sheet.code;
            let file = sources.join(format!("{code}.kplan"));
            let raw = store::read(&sources.join(format!("{code}.json")), 32)?;
            ensure!(
                store::hash(&raw) == sheet.json_sha256,
                "KIONOV.plan · {code} · JSON"
            );
            let source: Value = serde_json::from_slice(&raw)?;
            let (after, digest) =
                handback::kplan::created(&file).with_context(|| format!("KIONOV.plan · {code}"))?;
            ensure!(
                same(&source, &after),
                "KIONOV.plan · {code} · Modell / Modello"
            );
            let dest = dir.join(format!("{code}.kplan"));
            ensure!(
                !dest.try_exists()? && !dest.is_symlink(),
                "KIONOV.plan · {code}"
            );
            fs::rename(file, &dest)?;
            ensure!(
                store::file_hash(&dest)? == digest,
                "KIONOV.plan · {code} · SHA-256"
            );
            sheet.native_print_preview = Some(pages.remove(code).context(WRITER)?);
            sheet.native_sha256 = Some(digest);
        }
        Ok(())
    }
}

fn identities(v: &Value) -> Option<BTreeMap<&str, (&str, &str)>> {
    let mut ids = BTreeMap::new();
    for row in v["identities"].as_array()? {
        if ids
            .insert(
                row["slot"].as_str()?,
                (row["kind"].as_str()?, row["token"].as_str()?),
            )
            .is_some()
        {
            return None;
        }
    }
    Some(ids)
}

// Plan makes default dimensions explicit in its native format. Do not lose
// any of the original values and do not accept reordered or removed items.
fn same(a: &Value, b: &Value) -> bool {
    let Some((before, after)) = a["items"].as_array().zip(b["items"].as_array()) else {
        return false;
    };
    b["format_version"] == 1
        && a["cad_ng"]["meta"] == b["cad_ng"]["meta"]
        && identities(a)
            .zip(identities(b))
            .is_some_and(|(x, y)| x == y)
        && before.len() == after.len()
        && before.iter().zip(after).all(|(p, q)| {
            p.as_object()
                .is_some_and(|o| o.iter().all(|(k, v)| q.get(k) == Some(v)))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_output_keeps_all_items_and_tokens() {
        let src = json!({"cad_ng":{"meta":{"uid":"test"}},"format_version":1,
            "items":[{"kind":"line","id":1,"a":{"x":2.0}}],
            "identities":[{"slot":"storey/0","kind":"BUILDINGSTOREY","token":"storey/0"},
              {"slot":"item/1","kind":"LINE","token":"item/1"}]});
        let mut out = src.clone();
        out["identities"].as_array_mut().unwrap().reverse();
        out["items"][0]["height"] = json!(3.);
        assert!(same(&src, &out));
        for (pointer, value) in [
            ("/items/0/a/x", json!(2.001)),
            ("/items", json!([])),
            ("/identities/0/token", json!("item/2")),
            ("/identities/0/slot", json!("storey/0")),
            ("/cad_ng/meta/uid", json!("other")),
        ] {
            let mut other = out.clone();
            *other.pointer_mut(pointer).unwrap() = value;
            assert!(!same(&src, &other), "{pointer}");
        }
    }
}
