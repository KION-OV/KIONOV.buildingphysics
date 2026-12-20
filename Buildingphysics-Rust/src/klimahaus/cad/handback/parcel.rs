//! A parcel is a collection of editable, closed contours in the model's local
//! coordinate frame. Recompute the ownership of each edge from the original
//! case. Neither the sidecar nor annotation strokes carry geometry on return.
use super::*;
use static137::parcel::{Layout, Plot, Role};

const PREFIX: &str = "BP137P-";
const DIFFERENT: &str = "Anderes Grundstück oder anderer Planstand / Lotto o revisione diversi";
const OPEN: &str = "Offener oder mehrdeutiger Umriss / Contorno aperto o ambiguo";
const CHANGED: &str = "Teilflächen in buildingphysics anlegen oder entfernen / Aggiungere o rimuovere superfici in buildingphysics";
const BUILDING: &str = "Gebäudeprojektion im Gebäudemodell ändern / Modificare la proiezione nel modello dell’edificio";

#[derive(Serialize, Clone, Debug)]
pub struct Corner {
    /// 'boundary' or the previous plan's surface identifier.
    pub contour: String,
    pub number: usize,
    pub before: Pt,
    pub after: Pt,
}
#[derive(Serialize, Clone, Debug)]
pub struct Balance {
    pub total_m2: f64,
    pub excluded_m2: f64,
    pub reference_m2: f64,
    pub roofs_m2: f64,
    pub sealed_m2: f64,
    pub allocated: BTreeMap<u32, f64>,
}
impl From<&Layout> for Balance {
    fn from(q: &Layout) -> Self {
        Self {
            total_m2: q.area_m2,
            excluded_m2: q.excluded_m2,
            reference_m2: q.reference_m2,
            roofs_m2: q.roofs_m2,
            sealed_m2: q.sealed_m2,
            allocated: q.allocated.clone(),
        }
    }
}
#[derive(Serialize, Clone, Debug)]
pub struct Patch {
    pub id: String,
    pub name: String,
    pub row: u32,
    pub before_m2: f64,
    pub after_m2: f64,
}
#[derive(Serialize, Clone, Debug)]
pub struct Changes {
    pub before: Balance,
    pub after: Balance,
    pub patches: Vec<Patch>,
    pub points: Vec<Corner>,
}

fn uid(s: &Study, floor: usize) -> String {
    let cfg = static137::Settings::for_case(&s.project, s.case());
    let scope = static137::review::scope(&s.project, s.case(), &cfg);
    let digest = store::fingerprint(&(
        "kionov.klimahaus.parcel/1",
        &s.project.source,
        s.selected,
        floor,
        scope,
    ));
    format!("{PREFIX}{floor}-{digest}")
}
pub(super) fn is_parcel(raw: &Value) -> bool {
    raw["cad_ng"]["meta"]["uid"]
        .as_str()
        .is_some_and(|s| s.starts_with(PREFIX))
}
fn manual(q: &Layout) -> impl Iterator<Item = &static137::parcel::Part> {
    q.parts
        .iter()
        .filter(|v| matches!(v.role, Role::Surface | Role::Roof | Role::Excluded))
}
fn check_edges(v: &[Pt]) -> Result<()> {
    ensure!(
        v.len() >= 3
            && v.iter()
                .zip(v.iter().cycle().skip(1))
                .all(|(a, b)| a.v().distance(b.v()) >= 0.001),
        "KIONOV.plan · Kanten ab 1 mm / Lati da 1 mm"
    );
    Ok(())
}
/// Suppress derived leftover edges. They coincide with authored segments or
/// cover several of them and must never add a second, conflicting contour.
fn drawing(plot: &Plot, layout: &Layout, sheet: &nature::Sheet) -> Result<Drawing> {
    let mut plain = Vec::<Shape>::new();
    let mut labels = Vec::new();
    let find = |key: &str| {
        sheet
            .shapes
            .iter()
            .find(|s| s.key == key)
            .context(DIFFERENT)
    };
    let mut add = |key: &str, ring: &[Pt]| -> Result<()> {
        check_edges(ring)?;
        let mut shape = find(key)?.clone();
        shape.points = ring.to_vec();
        plain.push(shape);
        Ok(())
    };
    add("parcel/boundary", &plot.boundary)?;
    ensure!(manual(layout).count() == plot.areas.len(), "{DIFFERENT}");
    for (p, a) in manual(layout).zip(&plot.areas) {
        add(&format!("parcel/{}", p.id), &a.ring)?;
    }
    for p in &layout.parts {
        let key = format!("parcel/{}", p.id);
        match p.role {
            Role::Projection => {
                plain.push(find(&key)?.clone());
                for i in 0..p.geometry.holes.len() {
                    plain.push(find(&format!("{key}/hole/{i}"))?.clone());
                }
            }
            Role::Remainder => labels.push(find(&key)?),
            _ => {}
        }
    }
    plain.extend(
        sheet
            .shapes
            .iter()
            .filter(|v| v.layer == "KH-NORTH")
            .cloned(),
    );
    let shapes = plain.iter().collect::<Vec<_>>();
    let mut doc = views::drawing(None, &sheet.code, &shapes, Default::default(), false)?;
    views::lettering::add(&mut doc, &labels, &sheet.code);
    ensure!(doc.items.len() <= 20000, "KIONOV.plan · 20000");
    Ok(doc)
}

pub(in crate::klimahaus::cad) fn working(
    dir: &Path,
    s: &Study,
    inv: &Inventory,
    sheet: &nature::Sheet,
    l: Lang,
) -> Result<()> {
    let c = s.case();
    let cfg = static137::Settings::for_case(&s.project, c);
    let p = cfg.parcel.as_ref().context(DIFFERENT)?;
    let q = inv.parcel.as_ref().context(DIFFERENT)?;
    let doc = drawing(p, q, sheet)?;
    let mut project = views::project(&doc, None);
    identity::identify(&mut project, &s.project, c, s.selected, sheet.floor, l)?;
    let meta = &mut project["cad_ng"]["meta"];
    meta["code"] = json!(sheet.code);
    meta["uid"] = json!(uid(s, sheet.floor));
    nature::parcel::dxf_file(dir, sheet)?;
    views::save_project(dir, &sheet.code, &doc, project)
}

/// Match both endpoints at every vertex, including the closing edge. A
/// reversal of an individual CAD line or of the item order is harmless.
fn connected(prev: &Item, next: &Item) -> Result<Pt> {
    let mut matched = None;
    for a in [prev.a, prev.b] {
        for b in [next.a, next.b] {
            if a.v().distance(b.v()) <= EPS {
                ensure!(matched.is_none(), "{OPEN}");
                matched = Some(point(a));
            }
        }
    }
    matched.context(OPEN)
}
fn update(
    code: &str,
    ring: &mut [Pt],
    ids: &[u32],
    lines: &BTreeMap<u32, Item>,
    diff: &mut Vec<Corner>,
) -> Result<()> {
    ensure!(
        ids.len() == ring.len() && ids.len() >= 3,
        "{CHANGED} · {code}"
    );
    let count = ids.len();
    let mut result = ring.to_vec();
    for (i, p) in result.iter_mut().enumerate() {
        let a = lines.get(&ids[(i + count - 1) % count]).context(CHANGED)?;
        let b = lines.get(&ids[i]).context(CHANGED)?;
        let next = connected(a, b).with_context(|| format!("{code} · {}", i + 1))?;
        if p.v().distance(next.v()) > EPS {
            diff.push(Corner {
                contour: code.into(),
                number: i + 1,
                before: *p,
                after: next,
            });
            *p = next;
        }
    }
    check_edges(&result)?;
    // Two neighbouring edges can meet at the same end of a displaced
    // segment. The full line must agree with the rebuilt contour.
    for (i, id) in ids.iter().enumerate() {
        let edge = lines.get(id).context(CHANGED)?;
        let a = point(result[i]).v();
        let b = point(result[(i + 1) % count]).v();
        let same = |p: Pt, q: Pt| a.distance(p.v()) <= EPS && b.distance(q.v()) <= EPS;
        ensure!(
            same(edge.a, edge.b) || same(edge.b, edge.a),
            "{OPEN} · {code}"
        );
    }
    ring.copy_from_slice(&result);
    Ok(())
}
fn read(raw: &Value, doc: Drawing, p: &mut Plot, q: &Layout) -> Result<Vec<Corner>> {
    ensure!(raw["cad_ng"]["house"].is_null(), "{DIFFERENT}");
    let mut ids = identity::Map::checked(raw)?;
    let mut required = BTreeSet::<u32>::new();
    let mut fixed = BTreeSet::new();
    let mut contours = BTreeMap::<String, Vec<u32>>::new();
    contours.insert("parcel/boundary".into(), vec![]);
    for a in manual(q) {
        contours.insert(format!("parcel/{}", a.id), vec![]);
    }
    for link in &doc.links {
        if link["layer"] == "KH-ID" {
            continue;
        }
        let id = u32::try_from(link["item"].as_u64().context(OBJECTS)?)?;
        required.insert(id);
        let source = link["source"].as_str().context(OBJECTS)?;
        if let Some(v) = contours.get_mut(source) {
            v.push(id);
        } else {
            fixed.insert(id);
        }
    }
    let mut lines = BTreeMap::new();
    for value in raw["items"].as_array().context(OBJECTS)? {
        let item = Item::load(value)?;
        if !required.contains(&item.id) {
            ensure!(
                matches!(item.kind.as_str(), "dim" | "circle")
                    || item.kind == "line" && item.id > 0 && item.id as usize <= doc.items.len(),
                "{CHANGED}"
            );
            ids.take(&item)?;
            continue;
        }
        ids.take_line(&item)?;
        if fixed.contains(&item.id) {
            let base = Item::load(&doc.items[item.id as usize - 1])?;
            ensure!(base.same_line(&item), "{BUILDING} · {}", item.id);
        }
        ensure!(
            item.a.v().is_finite()
                && item.b.v().is_finite()
                && item.a.v().distance(item.b.v()) >= 0.001
                && lines.insert(item.id, item).is_none(),
            "{OBJECTS}"
        );
    }
    ids.finish()?;
    ensure!(lines.len() == required.len(), "{CHANGED}");
    let mut diff = vec![];
    update(
        "boundary",
        &mut p.boundary,
        &contours["parcel/boundary"],
        &lines,
        &mut diff,
    )?;
    for (part, area) in manual(q).zip(&mut p.areas) {
        let key = format!("parcel/{}", part.id);
        update(&part.id, &mut area.ring, &contours[&key], &lines, &mut diff)?;
    }
    Ok(diff)
}

pub(super) fn preview(s: &Study, raw: &Value, sha256: String) -> Result<Draft> {
    let c = s.case();
    let mut cfg = static137::Settings::for_case(&s.project, c);
    let floor = c.model.shell.ground;
    ensure!(
        raw["format_version"] == 1
            && raw["cad_ng"]["meta"]["uid"].as_str() == Some(uid(s, floor).as_str()),
        "{DIFFERENT}"
    );
    let inv = derive(&s.project, c)?;
    let q = inv.parcel.as_ref().context(DIFFERENT)?;
    ensure!(floor == q.floor, "{DIFFERENT}");
    let sheet = nature::derive(&s.project, c, &inv, Lang::De)?
        .into_iter()
        .find(|sh| sh.subject == nature::Subject::Parcel && sh.floor == floor)
        .context(DIFFERENT)?;
    let p = cfg.parcel.as_mut().context(DIFFERENT)?;
    let doc = drawing(p, q, &sheet)?;
    let points = read(raw, doc, p, q)?;
    let changed = !points.is_empty();
    let mut next = c.clone();
    if changed {
        cfg.audit.facts.remove("water_verified");
    }
    let reference = cfg.reference.is_some();
    let evidence = cfg.audit.evidence.values().map(Vec::len).sum();
    if changed {
        cfg.reference = None;
    }
    next.kh_static = Some(cfg);
    next.validate()?;
    let actual = derive(&s.project, &next)?;
    let after = actual.parcel.as_ref().context(DIFFERENT)?;
    ensure!(manual(q).count() == manual(after).count(), "{CHANGED}");
    let mut patches = vec![];
    for (a, b) in manual(q).zip(manual(after)) {
        ensure!(a.id == b.id && a.row == b.row, "{CHANGED}");
        if points.iter().any(|pt| pt.contour == a.id) {
            patches.push(Patch {
                id: a.id.clone(),
                name: a.name.clone(),
                row: a.row,
                before_m2: a.geometry.area_m2,
                after_m2: b.geometry.area_m2,
            });
        }
    }
    let review = Review {
        project: s.project.uid.clone(),
        variant: c.name.clone(),
        floor,
        sha256,
        changes: vec![],
        rooms: vec![],
        reference,
        evidence,
        input_override: false,
        parcel: Some(Changes {
            before: q.into(),
            after: after.into(),
            patches,
            points,
        }),
    };
    Ok(Draft {
        review,
        selected: s.selected,
        original: stamp(s),
        next,
    })
}

#[cfg(test)]
mod tests;
