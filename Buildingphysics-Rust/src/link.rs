//! Plan owns geometry. A linked study retains the original inputs for three-way merges.
use crate::{model::*, store, study::Study};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Link {
    /// Nur für den gerade geprüften lokalen Stand. Keine zweite Geometrie in der Studiendatei.
    #[serde(skip)]
    pub(crate) ansicht: Option<raum::Original>,
    pub path: PathBuf,
    pub base: Project,
    pub revision: u64,
    #[serde(skip)]
    pub issue: Option<String>,
    #[serde(skip)]
    pub changed: bool,
    #[serde(skip)]
    pub stamp: Option<(u64, std::time::SystemTime)>,
}
fn exchange(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|s| s.ends_with(".bp-plan.json"))
}
pub fn is_plan(p: &Path) -> bool {
    if exchange(p) {
        return true;
    }
    p.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("kplan"))
}
fn local(p: &Path) -> Result<()> {
    ensure!(
        p.is_absolute()
            && is_plan(p)
            && !p.to_string_lossy().starts_with("\\\\")
            && !p.to_string_lossy().starts_with("//"),
        "Lokale .kplan / File locale"
    );
    Ok(())
}
pub fn metadata(p: &Path) -> Option<(u64, std::time::SystemTime)> {
    local(p).ok()?;
    let a = p.metadata().ok()?;
    Some((a.len(), a.modified().ok()?))
}
pub(crate) mod raum;
fn load(p: &Path) -> Result<(Project, u64, Option<raum::Original>)> {
    local(p)?;
    ensure!(p.is_file(), "Plan fehlt / Piano assente");
    if exchange(p) {
        let (projekt, revision) = parse(&store::read(p, 256)?)?;
        return Ok((projekt, revision, None));
    }
    let (((bytes, projection), ansicht), _) = checked_project(p, |tx, data, json, hash| {
        let ansicht = raum::lesen(tx, &data, &json)?;
        Ok((project_details(tx, data, json, hash)?, ansicht))
    })?;
    let (mut project, revision) = parse(&bytes)?;
    if let Some(data) = projection {
        for case in &mut project.cases {
            case.model.cad_source = Some(data.clone());
        }
    }
    Ok((project, revision, Some(ansicht)))
}

fn snapshot(p: &Path) -> Result<Vec<u8>> {
    let reader = std::env::current_exe()?.with_file_name(if cfg!(windows) {
        "KIONOV-PlanReader.exe"
    } else {
        "KIONOV-PlanReader"
    });
    ensure!(
        reader.is_file(),
        "KIONOV-PlanReader fehlt. Passende .bp-plan.json öffnen. / Manca KIONOV-PlanReader. Aprire il file .bp-plan.json corrispondente."
    );
    let dir = store::local().join("Plan");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("{}.json", store::unique()));
    let mut cmd = std::process::Command::new(reader);
    cmd.arg("--bp-snapshot").arg(p).arg(&file);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let status = cmd.status()?;
    let buf = store::read(&file, 256);
    let _ = std::fs::remove_file(&file);
    ensure!(status.success(), "Plan nicht lesbar / Piano non leggibile");
    buf
}

/// Access selected object data only after the installed Plan reader has
/// checked the entire revision. File hash and SQLite transaction must match.
pub(crate) fn checked_project<T>(
    path: &Path,
    f: impl FnOnce(&rusqlite::Transaction<'_>, serde_json::Value, serde_json::Value, &str) -> Result<T>,
) -> Result<(T, String)> {
    use rusqlite::{Connection, OpenFlags};
    local(path)?;
    ensure!(path.is_file() && !exchange(path), "KIONOV.plan · .kplan");
    let original = store::file_hash(path)?;
    let data: serde_json::Value = serde_json::from_slice(&snapshot(path)?)?;
    let mut db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")?;
    let tx = db.transaction()?;
    let (n, digest): (u64, String) = tx.query_row(
        "SELECT number,digest FROM revisions ORDER BY number DESC LIMIT 1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    ensure!(
        data["commit"]["number"] == n && data["commit"]["digest"] == digest,
        "Planrevision / Revisione"
    );
    let body: Vec<u8> = tx.query_row(
        "SELECT body FROM project WHERE id=1 AND length(body)<=268435456",
        [],
        |row| row.get(0),
    )?;
    let json: serde_json::Value = serde_json::from_slice(&body)?;
    ensure!(
        json["book"]["meta"]["uid"] == data["meta"]["uid"],
        "Plan-ID"
    );
    let result = f(&tx, data, json, &original)?;
    ensure!(
        store::file_hash(path)? == original,
        "Plan während Import geändert / Piano modificato durante importazione"
    );
    Ok((result, original))
}

/// Legacy files without a window detail allow manual equivalent frames.
fn project_details(
    _tx: &rusqlite::Transaction<'_>,
    mut data: serde_json::Value,
    json: serde_json::Value,
    sha256: &str,
) -> Result<(Vec<u8>, Option<crate::klimahaus::cad::Source>)> {
    if let Some(details) = json["book"]["windows"].as_object() {
        let mut items = std::collections::BTreeMap::new();
        for (id, x) in details {
            let item: Installation = serde_json::from_value(x.clone())?;
            items.insert(id.parse::<u32>()?, item);
        }
        data["model"]["window_details"] = serde_json::to_value(items)?;
    }
    let house = crate::klimahaus::cad::Source::from_checked_book(
        &json["book"],
        sha256,
        crate::plan::Revision::parse(&data["commit"]),
    );
    Ok((serde_json::to_vec(&data)?, house))
}
fn parse(buf: &[u8]) -> Result<(Project, u64)> {
    let v: serde_json::Value = serde_json::from_slice(&buf)?;
    let rev = v["commit"]["number"].as_u64().context("Planrevision")?;
    let project = Project::from_plan(buf)?;
    ensure!(
        project.plan_inputs.is_some() && !project.uid.trim().is_empty(),
        "Plan-ID"
    );
    project.cases[0].model.ready()?;
    project.validate()?;
    Ok((project, rev))
}
fn merge<T: PartialEq + Clone>(val: &mut T, old: &T, new: &T, field: &str) -> Result<()> {
    if old != new {
        ensure!(val == old || val == new, "Konflikt / Conflitto · {field}");
        *val = new.clone();
    }
    Ok(())
}
fn geometry(local: &Model, old: &Model, new: &Model) -> Result<Model> {
    let mut out = new.clone();
    if store::fingerprint(local) == store::fingerprint(old) {
        return Ok(out);
    }
    let mut check = old.clone();
    for (f, o) in local.openings() {
        let Some((_, prev)) = old.opening(o.id) else {
            let ix = local.faces.iter().position(|v| std::ptr::eq(v, f)).unwrap();
            let candidates: Vec<_> = out
                .faces
                .iter()
                .enumerate()
                .filter(|(_, v)| {
                    v.token == f.token && v.outside() && v.a.v() == f.a.v() && v.b.v() == f.b.v()
                })
                .collect();
            ensure!(
                candidates.len() == 1 && out.opening(o.id).is_none(),
                "Konflikt W-{} / Conflitto",
                f.wall
            );
            let size = OpeningSize {
                offset: f.offset(o),
                width: o.width(),
                height: o.height,
                sill: o.sill,
            };
            check.new_window(ix, o.id, size)?;
            out.new_window(candidates[0].0, o.id, size)?;
            continue;
        };
        if store::fingerprint(prev) == store::fingerprint(o) {
            continue;
        }
        let (wall, target) = out
            .openings()
            .find(|(_, q)| q.token == o.token)
            .context("Öffnung entfernt / Apertura rimossa")?;
        ensure!(
            wall.token == f.token
                && (store::fingerprint(target) == store::fingerprint(prev)
                    || store::fingerprint(target) == store::fingerprint(o)),
            "Konflikt F-{} / Conflitto",
            o.id
        );
        let size = OpeningSize {
            offset: f.offset(o),
            width: o.width(),
            height: o.height,
            sill: o.sill,
        };
        check.change_opening(o.id, size)?;
        out.change_opening(target.id, size)?;
    }
    // Coordinates can differ by roundoff after rebuilding an opening. Reject
    // unsupported edits to wall identities and room topology.
    ensure!(
        local.zones.len() == check.zones.len()
            && local.faces.len() == check.faces.len()
            && local.openings().count() == check.openings().count(),
        "Geometriekonflikt / Conflitto geometria"
    );
    Ok(out)
}
impl Study {
    pub fn from_cad(path: &Path) -> Result<Self> {
        let path = std::path::absolute(path)?;
        let stamp = metadata(&path);
        let (p, revision, ansicht) = load(&path)?;
        ensure!(
            stamp == metadata(&path),
            "Plan wurde geändert / Piano modificato"
        );
        let mut study = Self::new(p.clone());
        study.link = Some(Link {
            ansicht,
            path,
            revision,
            base: p,
            issue: None,
            changed: false,
            stamp,
        });
        Ok(study)
    }
    pub fn linked_ok(&self) -> Result<()> {
        if let Some(l) = &self.link {
            if let Some(msg) = &l.issue {
                bail!("{msg}");
            }
            ensure!(
                metadata(&l.path).is_some_and(|v| Some(v) == l.stamp),
                "Plan prüfen / Verificare piano"
            );
        }
        Ok(())
    }
    pub fn refresh(&mut self) -> Result<bool> {
        let Some(link) = &self.link else {
            return Ok(false);
        };
        let path = link.path.clone();
        let stamp = metadata(&path);
        let applied = (|| {
            let (new, revision, ansicht) = load(&path)?;
            ensure!(
                metadata(&path) == stamp,
                "Plan erneut geändert / Piano modificato"
            );
            let geaendert = self.apply_plan(new, revision)?;
            if let Some(l) = &mut self.link {
                l.ansicht = ansicht;
            }
            Ok(geaendert)
        })();
        if let Some(l) = &mut self.link {
            l.stamp = stamp;
            l.issue = applied.as_ref().err().map(|e| format!("{e:#}"));
            if applied.is_err() { l.ansicht = None; }
        }
        applied
    }
    fn apply_plan(&mut self, new: Project, revision: u64) -> Result<bool> {
        let link = self.link.as_ref().context("Plan")?;
        let old = &link.base;
        old.validate()?;
        ensure!(old.uid == self.project.uid, "Plan-ID");
        ensure!(
            old.uid == new.uid && revision >= link.revision,
            "Andere Plan-ID oder ältere Revision / Piano diverso o precedente"
        );
        if old.source == new.source {
            // Recover a missing digest in pre-revision studies only from the
            // identical linked snapshot. No geometry or input is replaced.
            if crate::plan::Revision::of(old).is_none()
                && crate::plan::Revision::of(&self.project).is_none()
                && self.project.source == new.source
                && revision == link.revision
                && let Some(commit) = crate::plan::Revision::of(&new)
                && let Some(inputs) = self.project.plan_inputs.as_mut().filter(|v| v.is_object())
            {
                inputs["commit"] = serde_json::to_value(commit)?;
                self.link.as_mut().unwrap().base = new;
            }
            return Ok(false);
        }
        ensure!(
            revision > link.revision,
            "Abweichende Revision / Revisione diversa"
        );
        let mut p = self.project.clone();
        let zone_id = &self.case().model.zones[self.zone].id;
        let a = &old.cases[0];
        let b = &new.cases[0];
        for (index, c) in p.cases.iter_mut().enumerate() {
            if a.section.is_none()
                && b.section.is_none()
                && (a.wall_key() != b.wall_key() || old.catalog != new.catalog)
                && c.wall_key() == a.wall_key()
            {
                c.fabric.layers = b.fabric.layers.clone();
                c.fabric.strip = b.fabric.strip.clone();
                c.fabric.extra_strips = b.fabric.extra_strips.clone();
                c.catalogue = b.catalogue.clone();
            } else if a.section.is_none()
                && b.section.is_none()
                && a.wall_key() != b.wall_key()
                && c.wall_key() != b.wall_key()
                && index == 0
            {
                bail!("Konflikt · Wandaufbau / Conflitto · Parete");
            }
            c.model = geometry(&c.model, &a.model, &b.model)?;
            crate::parts::reconcile(a, c, b, index == 0)?;
            for id in c.per_zone.keys() {
                ensure!(
                    c.model.zones.iter().any(|z| &z.id == id),
                    "Raumprofil / Profilo locale {id}"
                );
            }
            macro_rules! copy {
                ($field:ident,$k:ident) => {
                    merge(&mut c.$field.$k, &a.$field.$k, &b.$field.$k, stringify!($k))?
                };
            }
            copy!(fabric, uw);
            copy!(fabric, door_u);
            copy!(fabric, roof_u);
            copy!(fabric, floor_u);
            copy!(optics, day);
            copy!(optics, hour);
        }
        macro_rules! site {
            ($k:ident) => {
                merge(&mut p.site.$k, &old.site.$k, &new.site.$k, stringify!($k))?
            };
        }
        site!(lat);
        site!(lon);
        site!(north);
        site!(utc_offset);
        site!(oriented);
        merge(&mut p.name, &old.name, &new.name, "Projekt")?;
        merge(&mut p.sheet, &old.sheet, &new.sheet, "Code")?;
        p.catalog = new.catalog.clone();
        p.plan_inputs = new.plan_inputs.clone();
        p.source = new.source.clone();
        p.validate()?;
        let model = &p.cases[self.selected].model;
        self.zone = model
            .zones
            .iter()
            .position(|z| &z.id == zone_id)
            .unwrap_or(0);
        self.opening = self.opening.filter(|id| model.opening(*id).is_some());
        self.records.retain(|r| {
            (r.result.method() == crate::study::Method::Light
                || p.check_wall(&p.cases[r.case]).is_ok())
                && r.stamp
                    == r.result
                        .method()
                        .stamp(&p, r.case, r.zone.min(model.zones.len() - 1))
                && r.zone < model.zones.len()
        });
        self.project = p;
        let l = self.link.as_mut().unwrap();
        l.base = new;
        l.revision = revision;
        l.changed = true;
        Ok(true)
    }
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
