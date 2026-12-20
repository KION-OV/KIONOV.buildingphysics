//! KIONOV.plan Studie 1. Old pilot exports already use Y up.
use crate::{model::*, store::fingerprint};
use anyhow::{Context, Result, ensure};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
#[derive(Deserialize, Serialize)]
struct Value {
    name: String,
    unit: String,
    number: Option<f64>,
}
#[derive(Deserialize, Serialize)]
struct Group {
    source: String,
    version: String,
    values: Vec<Value>,
}
#[derive(Deserialize)]
struct Input {
    groups: [Group; 5],
    date: String,
    model_hash: String,
    inputs_hash: String,
}
/// The saved Plan revision belongs to the source geometry. Local changes to
/// a variant or its calculation inputs never advance this revision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revision {
    pub number: u64,
    pub digest: String,
}
impl Revision {
    pub fn parse(value: &serde_json::Value) -> Option<Self> {
        let rev: Self = serde_json::from_value(value.clone()).ok()?;
        (rev.number > 0
            && rev.digest.len() == 64
            && rev.digest.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some(rev)
    }
    pub fn of(p: &Project) -> Option<Self> {
        Self::parse(p.plan_inputs.as_ref()?.get("commit")?)
    }
}

#[derive(Deserialize)]
struct Header {
    #[serde(default)]
    commit: serde_json::Value,
    #[serde(default)]
    method: String,
    inputs: Option<Input>,
}
impl Group {
    fn number(&self, key: &str, unit: &str, min: f64, max: f64) -> Result<Option<f64>> {
        let mut matches = self.values.iter().filter(|v| v.name == key);
        let Some(v) = matches.next() else {
            return Ok(None);
        };
        ensure!(
            matches.next().is_none()
                && v.unit == unit
                && v.number.is_none_or(|x| (min..=max).contains(&x)),
            "KIONOV.plan · {key} [{unit}]"
        );
        Ok(v.number)
    }
    fn documented(&self) -> bool {
        !self.source.trim().is_empty() && !self.version.trim().is_empty()
    }
}
pub fn apply(p: &mut Project, bytes: &[u8]) -> Result<()> {
    let h: Header = serde_json::from_slice(bytes)?;
    let down = h.method.contains("Y unten");
    if h.inputs.is_none() && !down {
        return Ok(());
    }
    ensure!(down, "Planachsen prüfen / Verificare assi");
    for c in &mut p.cases {
        c.model.shell.flip_y();
        for z in &mut c.model.zones {
            for point in z.axes.iter_mut().chain(&mut z.contour) {
                point.y = -point.y;
            }
        }
        for f in &mut c.model.faces {
            f.a.y = -f.a.y;
            f.b.y = -f.b.y;
            f.outward.y = -f.outward.y;
            for o in &mut f.openings {
                o.a.y = -o.a.y;
                o.b.y = -o.b.y;
            }
            let deg = f.outward.x.atan2(f.outward.y).to_degrees();
            ensure!(
                ((deg - f.plan_angle_deg).to_radians().cos() - 1.).abs() < 1e-8,
                "Planwinkel / Angolo {}",
                f.token
            );
        }
    }
    p.site.oriented = false;
    let Some(i) = h.inputs else { return Ok(()) };
    if p.cases[0].model.stale {
        return Ok(());
    }
    if !i.model_hash.is_empty() || !i.inputs_hash.is_empty() {
        ensure!(
            i.model_hash == p.cases[0].model.fingerprint
                && i.inputs_hash == fingerprint(&(PLAN, &i.groups, &i.date)),
            "Planstand oder Eingaben geändert / Revisione o dati modificati"
        );
    }
    let mut inputs =
        serde_json::json!({"groups":i.groups,"date":i.date,"model_hash":i.model_hash,"inputs_hash":i.inputs_hash});
    // Older analysis exports contain only a number, or no revision at all.
    // They remain usable without claiming a match to a saved .kplan file.
    if let Some(rev) = Revision::parse(&h.commit) {
        inputs["commit"] = serde_json::to_value(rev)?;
    }
    p.plan_inputs = Some(inputs);
    let g = &i.groups[0];
    let s = &i.groups[3];
    let glass = g.number("U Fenster", "W/(m²K)", 0.05, 10.)?;
    let door = g.number("U Tür", "W/(m²K)", 0.05, 10.)?;
    let floor = g.number("U Boden", "W/(m²K)", 0.05, 10.)?;
    let roof = g.number("U Dach", "W/(m²K)", 0.05, 10.)?;
    let lat = s.number("Breite N", "°", -90., 90.)?;
    let lon = s.number("Länge E", "°", -180., 180.)?;
    let north = s.number("Nord ab Planoben rechtsherum", "°", -360., 360.)?;
    let offset = s.number("Versatz zu UTC", "h", -12., 14.)?;
    let hour = s.number("Ortzeit inkl. Sommerzeit", "h", 0., 23.)?;
    let minute = s.number("Minute", "min", 0., 59.)?;
    let mut issues=vec!["Plan · Schichten, Nutzung, Wetter und Akustik prüfen / Verificare strati, uso, meteo e acustica".to_string()];
    p.site.city.clear();
    if let (Some(a), Some(b), Some(n), Some(t), true) = (lat, lon, north, offset, s.documented()) {
        p.site.lat = a;
        p.site.lon = b;
        p.site.north = n.rem_euclid(360.);
        p.site.utc_offset = t;
        p.site.oriented = true;
    } else {
        issues.push("Plan · Sonnenstand unvollständig / Posizione solare incompleta".into());
    }
    let case = &p.cases[0];
    let undoc = |v: Option<f64>| !g.documented() || v.is_none();
    let default_opening = case.model.openings().any(|(f, o)| {
        if !f.outside() {
            return false;
        }
        let (key, value) = if o.window() {
            (crate::library::components::window(o.id), glass)
        } else {
            (crate::library::components::door(o.id), door)
        };
        case.parts.get(&key).is_none() && undoc(value)
    });
    let default_deck = case.model.horizontal.iter().any(|d| {
        !d.junction
            && d.to.is_none()
            && case.parts.get(&case.model.slab_key(d)).is_none()
            && undoc(if d.top { roof } else { floor })
    });
    if default_opening || default_deck {
        issues.push(
            "Plan · U-Werte teilweise Vorgaben / Alcune trasmittanze sono predefinite".into(),
        );
    }
    for c in &mut p.cases {
        for f in &mut c.model.faces {
            if p.site.oriented
                && let Some(a) = f.azimuth
            {
                ensure!(
                    ((f.plan_angle_deg - p.site.north - a).to_radians().cos() - 1.).abs() < 1e-8,
                    "Azimut {}",
                    f.token
                );
            }
            // Recompute from the imported north, including after future changes.
            f.azimuth = None;
        }
        if g.documented() {
            if let Some(v) = glass {
                c.fabric.uw = v
            }
            if let Some(v) = door {
                c.fabric.door_u = v
            }
            if let Some(v) = floor {
                c.fabric.floor_u = v
            }
            if let Some(v) = roof {
                c.fabric.roof_u = v
            }
        }
        if p.site.oriented
            && let (Some(h), Some(m)) = (hour, minute)
            && !i.date.is_empty()
        {
            ensure!(h.fract() == 0. && m.fract() == 0., "Planzeit / Orario");
            c.optics.day = NaiveDate::parse_from_str(&i.date, "%Y-%m-%d")
                .context("Sonnendatum / Data solare")?
                .ordinal();
            c.optics.hour = h + m / 60.;
        }
        c.model.questions.extend(issues.iter().cloned());
    }
    Ok(())
}
