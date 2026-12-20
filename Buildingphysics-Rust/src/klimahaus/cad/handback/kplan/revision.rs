//! Read-only access to KIONOV.plan format 2. A returned working copy needs
//! a full object check. Storey metadata can also come from the exact revision
//! in an analysis projection, without importing individual drawing objects.
use super::*;
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};

mod parameters;

const SCHEMA: [&str; 3] = [
    "CREATE TABLE project (id INTEGER PRIMARY KEY CHECK(id=1), body BLOB NOT NULL) STRICT",
    "CREATE TABLE objects (token TEXT PRIMARY KEY, storey INTEGER NOT NULL, local_id INTEGER NOT NULL, kind TEXT NOT NULL, host TEXT, body BLOB NOT NULL) WITHOUT ROWID, STRICT",
    "CREATE TABLE revisions (number INTEGER PRIMARY KEY, parent TEXT NOT NULL, content TEXT NOT NULL, digest TEXT NOT NULL, objects INTEGER NOT NULL, written INTEGER NOT NULL, removed INTEGER NOT NULL) STRICT",
];
const REVISION: &str = "Planrevision prüfen / Verificare la revisione del piano";
const LOCAL: &str =
    "Gespeicherte lokale Arbeitskopie wählen / Scegliere una copia di lavoro locale salvata";
const FORMAT: &str = "KIONOV.plan · .kplan 2";

fn file_stamp(path: &Path) -> Result<String> {
    let name = path.to_string_lossy();
    ensure!(
        path.is_absolute() && !name.starts_with("//") && !name.starts_with(r"\\"),
        "{LOCAL}"
    );
    let info = std::fs::symlink_metadata(path)?;
    ensure!(info.is_file() && info.len() <= 512 * 1024 * 1024, "{LOCAL}");
    // The preview identifies a single saved file, not a pending WAL change.
    for suffix in ["-wal", "-journal"] {
        let mut other = path.as_os_str().to_os_string();
        other.push(suffix);
        match std::fs::symlink_metadata(other) {
            Ok(f) => ensure!(f.is_file() && f.len() == 0, "{LOCAL}"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    store::file_hash(path)
}

#[cfg(any(not(windows), test))]
pub(super) fn project(file: &Path) -> Result<(Value, String)> {
    checked(file, None)
}

pub(super) fn checked(
    file: &Path,
    geometry: Option<&crate::plan::Revision>,
) -> Result<(Value, String)> {
    let hash = file_stamp(file)?;
    let mut db =
        Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY).context(FORMAT)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")?;
    let tx = db.transaction()?;
    let mut header = verified(&tx, geometry).context(REVISION)?;
    let data = if geometry.is_some() {
        header["book"].take()
    } else {
        unpack(&tx, header)?
    };
    ensure!(file_stamp(file)? == hash, "{REVISION}");
    Ok((data, hash))
}

fn schema(db: &Connection) -> Result<()> {
    for (q, expected) in [
        ("PRAGMA application_id", 0x4b50_4c4e_u32),
        ("PRAGMA user_version", 2),
    ] {
        ensure!(
            db.query_row(q, [], |r| r.get::<_, u32>(0))? == expected,
            "{FORMAT}"
        );
    }
    let mut stmt = db.prepare(
        "SELECT sql FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' ORDER BY rowid LIMIT 4",
    )?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    ensure!(rows == SCHEMA, "{FORMAT}");
    let ok: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    ensure!(ok == "ok", "{FORMAT}");
    Ok(())
}

fn append(h: &mut Sha256, data: &[u8]) {
    h.update((data.len() as u64).to_le_bytes());
    h.update(data);
}

fn verified(db: &Connection, geometry: Option<&crate::plan::Revision>) -> Result<Value> {
    schema(db)?;
    let bytes: Vec<u8> = db.query_row(
        "SELECT body FROM project WHERE id=1 AND length(body) BETWEEN 1 AND 134217728",
        [],
        |r| r.get(0),
    )?;
    let header: Value = serde_json::from_slice(&bytes)?;
    let uid = header["book"]["meta"]["uid"].as_str().context(MODEL)?;
    ensure!(
        (geometry.is_some() && !uid.trim().is_empty())
            || uid.starts_with("BP137-")
            || uid.starts_with("BP137P-"),
        "{MODEL}"
    );
    let levels = header["levels"].as_array().context(STRUCTURE)?;
    ensure!((1..=512).contains(&levels.len()), "{STRUCTURE}");
    let house = &header["book"]["house"];
    if !house.is_null() {
        let floors = house["levels"].as_array().context(STRUCTURE)?;
        ensure!(
            floors.len() == levels.len()
                && floors
                    .iter()
                    .all(|v| v["plan"]["items"].as_array().is_some_and(Vec::is_empty)),
            "{STRUCTURE}"
        );
    }
    let count: u64 = db.query_row("SELECT count(*) FROM objects", [], |r| r.get(0))?;
    ensure!(count <= 1_000_000, "{OBJECTS}");
    let mut h = Sha256::new();
    h.update(b"KIONOV.plan/2/content\0");
    append(&mut h, &bytes);
    h.update(count.to_le_bytes());
    let mut total = bytes.len();
    drop(bytes);
    let mut rows = db.prepare(
        "SELECT token,storey,local_id,kind,host,body FROM objects
         WHERE length(token) BETWEEN 1 AND 64 AND length(kind) BETWEEN 1 AND 32
           AND (host IS NULL OR length(host) BETWEEN 1 AND 64)
           AND length(body) BETWEEN 1 AND 4096 ORDER BY token COLLATE BINARY",
    )?;
    let mut objects = rows.query([])?;
    let mut items = geometry.is_none().then(parameters::Items::default);
    let mut read = 0u64;
    while let Some(row) = objects.next()? {
        let token: String = row.get(0)?;
        let floor: u32 = row.get(1)?;
        let local: u32 = row.get(2)?;
        let kind: String = row.get(3)?;
        let host: Option<String> = row.get(4)?;
        let body: Vec<u8> = row.get(5)?;
        total += body.len();
        ensure!(
            total <= 256 * 1024 * 1024 && (floor as usize) < levels.len(),
            "{OBJECTS}"
        );
        append(&mut h, token.as_bytes());
        h.update(floor.to_le_bytes());
        h.update(local.to_le_bytes());
        append(&mut h, kind.as_bytes());
        append(&mut h, host.as_deref().unwrap_or("").as_bytes());
        append(&mut h, &body);
        read += 1;
        if let Some(list) = &mut items {
            list.add(
                uid,
                parameters::Row {
                    token,
                    floor,
                    local,
                    kind,
                    host,
                },
                &body,
            )?;
        }
    }
    ensure!(read == count, "{OBJECTS}");
    if let Some(list) = items {
        list.finish(count)?;
    }
    let current = chain(db, count, &format!("{:x}", h.finalize()))?;
    if let Some(expected) = geometry {
        ensure!(
            &current == expected,
            "Andere Planrevision / Revisione del piano diversa · {} / {}",
            current.number,
            expected.number
        );
    }
    Ok(header)
}

fn chain(db: &Connection, count: u64, content: &str) -> Result<crate::plan::Revision> {
    let mut stmt=db.prepare(
        "SELECT number,parent,content,digest,objects,written,removed FROM revisions ORDER BY number")?;
    let mut rows = stmt.query([])?;
    let mut previous = 0u64;
    let mut last_hash = String::new();
    let mut last_content = String::new();
    let mut next = 1u64;
    while let Some(row) = rows.next()? {
        let number: u64 = row.get(0)?;
        let parent: String = row.get(1)?;
        let hash: String = row.get(2)?;
        let digest: String = row.get(3)?;
        let objects: u64 = row.get(4)?;
        let written: u64 = row.get(5)?;
        let removed: u64 = row.get(6)?;
        ensure!(
            number == next
                && number <= 1_000_000
                && parent == last_hash
                && hash.len() == 64
                && hash.as_bytes().iter().all(u8::is_ascii_hexdigit)
                && objects <= 1_000_000
                && written <= objects
                && removed <= previous
                && (objects - written..=objects).contains(&(previous - removed)),
            "{REVISION}"
        );
        let mut h = Sha256::new();
        h.update(b"KIONOV.plan/2/revision\0");
        h.update(number.to_le_bytes());
        h.update(parent.as_bytes());
        h.update(hash.as_bytes());
        for v in [objects, written, removed] {
            h.update(v.to_le_bytes());
        }
        ensure!(format!("{:x}", h.finalize()) == digest, "{REVISION}");
        previous = objects;
        last_content = hash;
        last_hash = digest;
        next += 1;
    }
    ensure!(
        next > 1 && count == previous && content == last_content,
        "{REVISION}"
    );
    Ok(crate::plan::Revision {
        number: next - 1,
        digest: last_hash,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stored_kplan_chain_checks_sequence_and_counts() -> Result<()> {
        let db = Connection::open_in_memory()?;
        for q in SCHEMA {
            db.execute_batch(q)?;
        }
        db.execute_batch("PRAGMA application_id=0x4b504c4e; PRAGMA user_version=2;")?;
        schema(&db)?;
        let content = "d".repeat(64);
        assert!(chain(&db, 2, &content).is_err());
        let mut last = String::new();
        for (n, objects, changes, removed) in [(1u64, 5u64, 5u64, 0u64), (2, 2, 1, 3)] {
            let mut input = b"KIONOV.plan/2/revision\0".to_vec();
            input.extend(n.to_le_bytes());
            input.extend(last.as_bytes());
            input.extend(content.as_bytes());
            for v in [objects, changes, removed] {
                input.extend(v.to_le_bytes());
            }
            let digest = store::hash(&input);
            db.execute(
                "INSERT INTO revisions VALUES(?,?,?,?,?,?,?)",
                rusqlite::params![n, last, content, digest, objects, changes, removed],
            )?;
            last = digest;
        }
        chain(&db, 2, &content)?;
        assert!(chain(&db, 5, &content).is_err());
        assert!(chain(&db, 2, &"b".repeat(64)).is_err());
        db.execute("DELETE FROM revisions WHERE number=1", [])?;
        assert!(chain(&db, 2, &content).is_err());
        db.execute_batch("PRAGMA user_version=3;")?;
        assert!(schema(&db).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires local working copies saved by the Plan kernel"]
    fn native_working_copy_matches_plan_export() -> Result<()> {
        let root = std::env::var_os("KIONOV_KH_PLAN_COPIES").context("KIONOV_KH_PLAN_COPIES")?;
        let root = std::env::current_dir()?.join(root);
        for name in ["lot-A", "lot-B", "floor-A", "floor-B"] {
            let native = root.join(format!("{name}.kplan"));
            let export = root.join(format!("{name}.json"));
            let (raw, hash) = project(&native)?;
            assert_eq!(store::file_hash(&native)?, hash);
            let plan: Value = serde_json::from_slice(&store::read(&export, 32)?)?;
            let stable = |v: &Value| {
                v["identities"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.to_string())
                    .collect::<BTreeSet<_>>()
            };
            assert_eq!(stable(&raw), stable(&plan), "{name}");
            assert_eq!(raw["cad_ng"], plan["cad_ng"], "{name}");
            assert_eq!(raw["items"], plan["items"], "{name}");
        }
        for name in ["changed-content", "changed-revision", "wrong-plan"] {
            assert!(
                project(&root.join(format!("{name}.kplan"))).is_err(),
                "{name}"
            );
        }
        Ok(())
    }
}
