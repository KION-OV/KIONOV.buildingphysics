//! Reassemble a saved working copy in its original floor and item order.
//! Windows validates the snapshot with the installed Plan reader. Portable
//! builds check the saved format and its revision chain in-process.
use super::*;

mod revision;

/// Read only the storey metadata of a previously projected revision. Do
/// not import individual objects or relax the checks for returned drawings.
pub(in crate::klimahaus::cad) fn geometry(
    file: &Path,
    expected: &crate::plan::Revision,
) -> Result<(Value, String)> {
    revision::checked(&std::env::current_dir()?.join(file), Some(expected))
}

/// Verify a just-written local file independently of the optional external
/// writer. User-selected return files always follow the normal project path.
pub(in crate::klimahaus::cad) fn created(file: &Path) -> Result<(Value, String)> {
    revision::checked(&std::env::current_dir()?.join(file), None)
}

pub(super) fn project(file: &Path) -> Result<(Value, String)> {
    let path = std::env::current_dir()?.join(file);
    #[cfg(windows)]
    {
        crate::link::checked_project(&path, |tx, _, header, _| unpack(tx, header))
    }
    #[cfg(not(windows))]
    {
        revision::project(&path)
    }
}

fn unpack(tx: &rusqlite::Transaction<'_>, header: Value) -> Result<Value> {
    let n: usize = tx.query_row("SELECT count(*) FROM objects", [], |r| r.get(0))?;
    ensure!(n <= 1_000_000, "KIONOV.plan · 1000000");
    let mut objects = BTreeMap::new();
    let mut entries = header["other"].as_array().context(OBJECTS)?.clone();
    let mut book = header["book"].clone();
    let levels = header["levels"].as_array().context(STRUCTURE)?;
    let house = &book["house"];
    let active = if house.is_null() {
        ensure!(levels.len() == 1, "{STRUCTURE}");
        0
    } else {
        ensure!(
            house["levels"].as_array().context(STRUCTURE)?.len() == levels.len(),
            "{STRUCTURE}"
        );
        house["active"].as_u64().context(STRUCTURE)? as usize
    };
    ensure!(active < levels.len(), "{STRUCTURE}");
    let mut stmt=tx.prepare(
            "SELECT token,storey,local_id,kind,body FROM objects WHERE length(body) BETWEEN 1 AND 4096 AND length(token) BETWEEN 1 AND 64 AND length(kind)<=32"
        )?;
    let mut rows = stmt.query([])?;
    let mut size = 0usize;
    while let Some(row) = rows.next()? {
        let token: String = row.get(0)?;
        let floor: usize = row.get(1)?;
        let local: u32 = row.get(2)?;
        let kind: String = row.get(3)?;
        let data: Vec<u8> = row.get(4)?;
        size += data.len();
        ensure!(size <= 256 * 1024 * 1024, "KIONOV.plan · 256 MiB");
        let mut payload: Value = serde_json::from_slice(&data)?;
        let item = payload["item"].take();
        ensure!(
            item["id"] == local && objects.insert((floor, local), item).is_none(),
            "{OBJECTS}"
        );
        entries.push(json!({"slot":format!("item/{local}"),"kind":kind,"token":token}));
    }
    ensure!(objects.len() == n, "{OBJECTS}");
    let mut main = Vec::new();
    for (ix, ids) in levels.iter().enumerate() {
        let ids = ids.as_array().context(STRUCTURE)?;
        ensure!(ids.len() <= 20000, "KIONOV.plan · 20000");
        let mut items = Vec::with_capacity(ids.len());
        for id in ids {
            let key = u32::try_from(id.as_u64().context(OBJECTS)?)?;
            items.push(objects.remove(&(ix, key)).context(OBJECTS)?);
        }
        if ix == active {
            main = items;
        } else {
            book["house"]["levels"][ix]["plan"]["items"] = Value::Array(items);
        }
    }
    ensure!(objects.is_empty(), "{OBJECTS}");
    let mut raw = json!({"format_version":1});
    raw["identities"] = Value::Array(entries);
    raw["items"] = Value::Array(main);
    raw["cad_ng"] = book;
    Ok(raw)
}
