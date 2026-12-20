//! Plan format 1 reserves item numbers for editing. A deleted item that
//! reuses a number must not become a different window in buildingphysics.
use super::*;

fn uid(p: &Project, c: &Case, index: usize, floor: usize) -> String {
    let scope = static137::review::scope(p, c, &static137::Settings::for_case(p, c));
    let hash = store::fingerprint(&("kionov.klimahaus.work/1", &p.source, index, floor, scope));
    format!("BP137-{floor}-{hash}")
}

fn slot(id: u32) -> String {
    format!("item/{id}")
}

fn stores(house: &Value) -> Result<BTreeMap<String, String>> {
    let mut list = BTreeMap::new();
    list.insert("storey/0".into(), "BUILDINGSTOREY".into());
    if !house.is_null() {
        list.insert("roof".into(), "ROOF".into());
        list.insert("roof-slab".into(), "SLAB".into());
        for (i, f) in house["levels"]
            .as_array()
            .context(STRUCTURE)?
            .iter()
            .enumerate()
        {
            list.insert(format!("storey/{i}"), "BUILDINGSTOREY".into());
            list.insert(format!("slab/{i}"), "SLAB".into());
            if f["plate"]["finish"].as_f64().context(STRUCTURE)? > 0. {
                list.insert(format!("floor/{i}"), "COVERING".into());
            }
        }
        if let Some(stairs) = house["stairs"].as_array() {
            for s in stairs {
                list.insert(
                    format!("stair/{}", s["lower"].as_u64().context(STRUCTURE)?),
                    "STAIR".into(),
                );
            }
        }
    }
    Ok(list)
}

fn class(kind: &str) -> Result<&'static str> {
    Ok(match kind {
        "wall" => "WALL",
        "window" => "WINDOW",
        "door" => "DOOR",
        "dim" => "DIM",
        "line" => "LINE",
        "circle" => "CIRCLE",
        "light" => "LIGHTFIXTURE",
        "air" => "AIRTERMINAL",
        _ => bail!("{OBJECTS}"),
    })
}

pub(in crate::klimahaus::cad) fn identify(
    project: &mut Value,
    p: &Project,
    c: &Case,
    index: usize,
    floor: usize,
    l: Lang,
) -> Result<()> {
    let code = format!("KH-02-{floor}");
    register(project, p, c, &code, uid(p, c, index, floor), l)
}

/// Independent line and dimension sheets never carry a returnable floor UID.
/// A plan reader can still preserve each object's token across revisions.
pub(in crate::klimahaus::cad) fn drawing(
    project: &mut Value,
    p: &Project,
    c: &Case,
    index: usize,
    code: &str,
    l: Lang,
) -> Result<()> {
    ensure!(
        project
            .as_object()
            .is_some_and(|o| o.len() == 1 && o.contains_key("items")),
        "{OBJECTS}"
    );
    let id = store::fingerprint(&(
        "kionov.klimahaus.drawing/1",
        &p.uid,
        &p.source,
        index,
        &c.name,
        code,
        &project["items"],
    ));
    register(project, p, c, code, format!("BP137-D-{id}"), l)
}

// Plan's drawing window excludes the title block and margins. Allow a
// further 20 mm on each edge for the automatic dimension chains. Coordinates
// and declared units remain exactly the ones used for the DXF.
fn paper(code: &str, items: &[Value]) -> Result<(usize, u32)> {
    let mut lo = DVec2::splat(f64::INFINITY);
    let mut hi = DVec2::splat(f64::NEG_INFINITY);
    for value in items {
        let v = Item::load(value)?;
        let (a, b) = (v.a.v(), v.b.v());
        if v.kind == "circle" {
            let radius = DVec2::splat(a.distance(b));
            lo = lo.min(a - radius);
            hi = hi.max(a + radius);
        } else {
            let gap = DVec2::splat(v.thick.max(0.) * 0.5);
            lo = lo.min(a.min(b) - gap);
            hi = hi.max(a.max(b) + gap);
        }
    }
    let extent = hi - lo;
    ensure!(extent.is_finite(), "KIONOV.plan · {code}");
    let start = match code.split('-').nth(1) {
        Some("00" | "06") => 200,
        Some("09" | "10" | "11" | "12") => 20,
        _ => 50,
    };
    for scale in [20, 50, 100, 200].into_iter().filter(|s| *s >= start) {
        let mm = extent * (1000. / f64::from(scale));
        for (format, (w, h)) in [(292., 226.), (456., 349.), (703., 523.)]
            .into_iter()
            .enumerate()
        {
            if mm.x + 40. <= w && mm.y + 40. <= h {
                return Ok((format, scale));
            }
        }
    }
    // A composite drawing may exceed even A1 at 1:200. The native writer
    // tests the real print preview and the directory links the original PDF.
    Ok((2, 200))
}

#[cfg(test)]
#[test]
fn choose_editable_paper_without_changing_model_coordinates() -> Result<()> {
    let line = |x: f64, y: f64| {
        json!({"a":{"x":0.0,"y":0.0},"b":{"x":x,"y":y},"kind":"line","id":1})
    };
    assert_eq!(paper("KH-10-001", &[line(1., 1.)])?, (0, 20));
    assert_eq!(paper("KH-02-0", &[line(17., 13.)])?, (1, 50));
    assert_eq!(paper("KH-31-G-0", &[line(45., 32.)])?, (2, 100));
    assert_eq!(paper("KH-00-01", &[line(142.5, 100.)])?, (2, 200));
    assert!(paper("KH-04-A", &[]).is_err());
    Ok(())
}

fn register(
    project: &mut Value,
    p: &Project,
    c: &Case,
    code: &str,
    id: String,
    l: Lang,
) -> Result<()> {
    let (format, scale) = paper(code, project["items"].as_array().context(OBJECTS)?)?;
    let title = format!("{} · {}", p.name, c.name)
        .chars()
        .filter(|v| !v.is_control())
        .take(54)
        .collect::<String>();
    project["cad_ng"]["meta"] = json!({
        "uid":id,"project":title,"author":"KIONOV",
        "code":code,"revision":"1","lang":usize::from(l==Lang::It),
        "date":chrono::Utc::now().format("%Y-%m-%d").to_string(),
        "door_mm":0,"sill_mm":0,"format":format,"scale":scale
    });
    let h = &project["cad_ng"]["house"];
    let mut entries = stores(h)?;
    let mut register = |rows: &Value| -> Result<()> {
        for raw in rows.as_array().context(OBJECTS)? {
            let item = Item::load(raw)?;
            ensure!(
                entries
                    .insert(slot(item.id), class(&item.kind)?.to_string())
                    .is_none(),
                "{OBJECTS}"
            );
        }
        Ok(())
    };
    register(&project["items"])?;
    if let Some(levels) = h["levels"].as_array() {
        for level in levels {
            register(&level["plan"]["items"])?;
        }
    }
    project["format_version"] = json!(1);
    project["identities"] = Value::Array(
        entries
            .into_iter()
            .map(|(slot, kind)| json!({"slot":slot,"token":slot,"kind":kind}))
            .collect(),
    );
    Ok(())
}

pub(super) fn origin(v: &Value, s: &Study) -> Result<usize> {
    ensure!(
        v["format_version"] == 1,
        "KIONOV.plan · Projektformat 1 / Formato progetto 1"
    );
    let id = v["cad_ng"]["meta"]["uid"].as_str().context(MODEL)?;
    let floor = id
        .strip_prefix("BP137-")
        .and_then(|v| v.split_once('-'))
        .and_then(|v| v.0.parse::<usize>().ok())
        .context(MODEL)?;
    ensure!(
        id == uid(&s.project, s.case(), s.selected, floor),
        "{MODEL}"
    );
    Ok(floor)
}

pub(super) struct Map<'a> {
    entries: BTreeMap<&'a str, (&'a str, &'a str)>,
}
impl<'a> Map<'a> {
    pub fn checked(v: &'a Value) -> Result<Self> {
        let mut entries = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for row in v["identities"].as_array().context(OBJECTS)? {
            let key = row["slot"].as_str().context(OBJECTS)?;
            let token = row["token"].as_str().context(OBJECTS)?;
            let kind = row["kind"].as_str().context(OBJECTS)?;
            ensure!(
                entries.insert(key, (token, kind)).is_none() && seen.insert(token),
                "{OBJECTS}"
            );
        }
        for (key, kind) in stores(&v["cad_ng"]["house"])? {
            ensure!(
                entries.remove(key.as_str()) == Some((key.as_str(), kind.as_str())),
                "{STRUCTURE}"
            );
        }
        Ok(Self { entries })
    }
    pub fn take_line(&mut self, item: &Item) -> Result<()> {
        let key = slot(item.id);
        ensure!(
            item.kind == "line"
                && self.entries.remove(key.as_str()) == Some((key.as_str(), "LINE")),
            "{OBJECTS} · {key}"
        );
        Ok(())
    }
    pub fn take(&mut self, item: &Item) -> Result<()> {
        let key = slot(item.id);
        let (token, kind) = self.entries.remove(key.as_str()).context(OBJECTS)?;
        ensure!(
            kind == class(&item.kind)? && (!item.native() || token == key),
            "{OBJECTS} · {key}"
        );
        Ok(())
    }
    pub fn finish(self) -> Result<()> {
        ensure!(self.entries.is_empty(), "{OBJECTS}");
        Ok(())
    }
}
