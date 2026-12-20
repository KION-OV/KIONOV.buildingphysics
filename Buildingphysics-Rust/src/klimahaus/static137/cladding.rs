//! Layers beyond a ventilated cavity. Geometry and the material inventory
//! retain the physical product. Heat and diffusion stop at the ventilation plane.
use super::*;
use crate::library::{
    Material,
    components::{Ply, Spec},
};
use boundary::Boundary;
use std::borrow::Cow;
mod inventory;
mod placements;
pub use inventory::{Row, Summary};
pub(super) use inventory::{assess, export};
pub(crate) use placements::{Placements, detail_stamp};
#[cfg(test)]
mod tests;

pub type Choices = BTreeMap<String, Selection>;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Selection {
    /// Number of leading plies of the existing product, outside first.
    pub outside: usize,
    /// Optional finishes absent from the source build-up, outside first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<Extra>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extra {
    pub mm: f64,
    pub material: Material,
}
impl Extra {
    pub fn id(&self, key: &str) -> String {
        let hash = store::fingerprint(&("KH-skin/1", key, &self.material));
        format!("KH-{}", &hash[..24])
    }
}
pub fn ventilated(code: u8) -> bool {
    matches!(code, 2 | 4 | 6 | 8)
}
pub fn supported(b: Boundary) -> bool {
    matches!(
        b,
        Boundary::Wall | Boundary::Roof | Boundary::Slope | Boundary::Overhang
    )
}
pub fn films(code: u8) -> Option<(f64, f64)> {
    let inner = match code {
        1 | 2 => 0.13,
        3 | 4 | 7 | 8 => 0.10,
        5 | 6 => 0.17,
        _ => return None,
    };
    Some((inner, if ventilated(code) { inner } else { 0.04 }))
}
impl Selection {
    pub fn empty(&self) -> bool {
        self.extra.is_empty() && self.outside == 0
    }
    pub fn count(&self) -> usize {
        self.outside.saturating_add(self.extra.len())
    }
    pub fn whole<'a>(&self, base: &'a Spec, key: &str) -> Result<Cow<'a, Spec>> {
        let n = base.part.layers.len();
        ensure!(
            n > self.outside,
            "Mindestens eine innere Schicht / Almeno uno strato interno · {key}"
        );
        ensure!(
            self.extra.len() <= 12usize.saturating_sub(n),
            "Max. 12 Schichten / Massimo 12 strati · {key}"
        );
        if self.extra.is_empty() {
            return Ok(Cow::Borrowed(base));
        }
        let mut v = base.clone();
        let mut added = Vec::new();
        for layer in &self.extra {
            let id = layer.id(key);
            ensure!(!base.materials.contains_key(&id), "Material · {id}");
            if let Some(previous) = v.materials.insert(id.clone(), layer.material.clone()) {
                ensure!(previous == layer.material, "Material · {id}");
            }
            added.push(Ply {
                material: id,
                mm: layer.mm,
                parallel: None,
            });
        }
        added.append(&mut v.part.layers);
        v.part.layers = added;
        v.check().map_err(anyhow::Error::msg)?;
        Ok(Cow::Owned(v))
    }
}
pub fn validate(c: &Case, s: &Settings) -> Result<()> {
    if s.cladding.is_empty() {
        return Ok(());
    }
    ensure!(
        !s.envelope_manual,
        "Hinterlüftung am Modell / Ventilazione sul modello"
    );
    let keys = boundary::uses(c, s)
        .into_iter()
        .filter(|(_, b)| supported(*b))
        .map(|(id, b)| (b.key(&id), (id, b)))
        .collect::<BTreeMap<_, _>>();
    for (key, x) in &s.cladding {
        let (id, kind) = keys.get(key).with_context(|| {
            format!("Hinterlüftung zuordnen / Assegnare la ventilazione · {key}")
        })?;
        let code = kind.code(id, s)?;
        ensure!(
            ventilated(code),
            "Hinterlüfteten Bauteiltyp wählen / Selezionare un tipo ventilato · {key}"
        );
        let spec = c.parts.products.get(id).with_context(|| id.clone())?;
        let whole = x.whole(spec, key)?;
        let alt = whole
            .part
            .layers
            .iter()
            .filter_map(|v| v.parallel.as_ref().map(|q| &q.material))
            .collect::<BTreeSet<_>>();
        ensure!(
            whole.part.layers.len() + alt.len() <= 13,
            "Max. 13 Materialien / materiali · {key}"
        );
    }
    Ok(())
}
#[derive(Clone, Debug, Serialize)]
pub struct Link {
    pub sheet: String,
    pub id: String,
    pub key: String,
    pub code: u8,
}
/// Derive field coordinates only after the actual construction sheet has
/// been assigned. A change in model order must not move an exclusion.
pub(super) fn project(
    out: &mut Plan,
    t: &Template,
    s: &Settings,
    b: Boundary,
    id: &str,
    code: u8,
    sheet: &str,
    base: &Spec,
) -> Result<()> {
    let key = b.key(id);
    let n = base.part.layers.len();
    let x = s.cladding.get(&key);
    let whole = if let Some(spec) = x {
        spec.whole(base, &key)?
    } else {
        Cow::Borrowed(base)
    };
    building::layers(out, sheet, id, &whole)?;
    if !supported(b) || films(code).is_none() {
        return Ok(());
    }
    out.cladding.push(Link {
        sheet: sheet.into(),
        key: key.clone(),
        id: id.into(),
        code,
    });
    if let Some(x) = x {
        let start = n - x.outside;
        for i in start..whole.part.layers.len() {
            let addr = format!("BA{}", 15 + i);
            let name = format!("{sheet}!{addr}");
            let k = t.input(&name)?;
            ensure!(
                matches!(
                    t.book.control(k),
                    Some(kionov_rechenblatt::Control::Checkbox)
                ),
                "Hinterlüftung / Ventilazione · {name}"
            );
            out.add(sheet, &addr, true, "cladding");
        }
    }
    Ok(())
}
pub(super) fn manual(out: &mut Plan, s: &Settings) {
    if s.envelope_manual {
        return;
    }
    let used = out
        .cladding
        .iter()
        .map(|v| v.key.as_str())
        .collect::<BTreeSet<_>>();
    let missing = s.cladding.keys().any(|k| !used.contains(k.as_str()));
    if missing {
        out.issue("cladding-orphan");
    }
    if s.fields.iter().any(|(key, value)| {
        key.split_once("!BA").is_some_and(|(sheet, row)| {
            sheet.parse::<usize>().is_ok_and(|v| (1..=30).contains(&v))
                && row.parse::<usize>().is_ok_and(|v| (15..=26).contains(&v))
        }) && !matches!(value, Input::Flag(false) | Input::Number(0.) | Input::Blank)
            && out.origins.get(key).is_none_or(|q| q != "cladding")
    }) {
        out.issue("cladding-manual");
    }
}
pub(super) fn for_sheet<'a>(
    base: &'a Spec,
    plan: &Plan,
    s: &Settings,
    sheet: &str,
) -> Result<Cow<'a, Spec>> {
    if let Some(link) = plan.cladding.iter().find(|q| q.sheet == sheet)
        && let Some(x) = s.cladding.get(&link.key)
    {
        return x.whole(base, &link.key);
    }
    Ok(Cow::Borrowed(base))
}
/// One heat-flow path per distinct combination of parallel branches.
/// R' is the inverse of the area-weighted path U. R'' combines each
/// layer's conductivities before adding it in series with the others.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Resistance {
    pub rsi: f64,
    pub rse: f64,
    pub upper: f64,
    pub lower: f64,
    pub u: f64,
    pub error_percent: f64,
}
impl Resistance {
    pub fn from(spec: &Spec) -> Self {
        let p = &spec.part;
        let upper = 1. / spec.opaque_u();
        let lower = p.rsi
            + p.rse
            + p.layers
                .iter()
                .map(|q| {
                    let main = spec.materials[&q.material].lambda;
                    let lambda = q.parallel.as_ref().map_or(main, |v| {
                        main * (1. - v.fraction) + spec.materials[&v.material].lambda * v.fraction
                    });
                    q.mm / 1000. / lambda
                })
                .sum::<f64>();
        Self {
            rsi: p.rsi,
            rse: p.rse,
            upper,
            lower,
            u: 2. / (upper + lower),
            error_percent: 100. * (upper - lower).abs() / (upper + lower),
        }
    }
}
/// Work on an ephemeral view. The project keeps the complete original part.
fn thermal(base: &Spec, code: u8, exclude: impl Fn(usize) -> bool) -> Result<Spec> {
    let mut v = base.clone();
    let (rsi, rse) = films(code).context("Bauteiltyp / Tipo di elemento")?;
    v.part.rsi = rsi;
    v.part.rse = rse;
    v.part.layers = base
        .part
        .layers
        .iter()
        .enumerate()
        .filter(|(i, _)| !exclude(*i))
        .map(|(_, q)| q.clone())
        .collect();
    let used = v
        .part
        .layers
        .iter()
        .flat_map(|q| std::iter::once(&q.material).chain(q.parallel.iter().map(|v| &v.material)))
        .collect::<BTreeSet<_>>();
    v.materials.retain(|k, _| used.contains(k));
    v.check().map_err(anyhow::Error::msg)?;
    Ok(v)
}
pub(crate) fn active_part(base: &Spec, code: u8, outer: usize) -> Result<Spec> {
    ensure!(
        outer < base.part.layers.len() && ventilated(code),
        "Hinterlüftung / Strati ventilati"
    );
    thermal(base, code, |i| i < outer)
}
pub(crate) fn effective<'a>(
    base: &'a Spec,
    s: &Settings,
    key: &str,
    code: u8,
) -> Result<Cow<'a, Spec>> {
    if !ventilated(code) {
        return Ok(Cow::Borrowed(base));
    }
    let outside = s.cladding.get(key).map_or(0, |x| x.outside);
    Ok(Cow::Owned(active_part(base, code, outside)?))
}

/// Only explicitly selected ventilated boundary types affect the two local
/// envelope calculations. A surface facing the ground uses the whole part,
/// even if another wall of the same product is ventilated.
#[derive(Default)]
pub(crate) struct Local(BTreeMap<(String, Boundary), f64>);
impl Local {
    pub(crate) fn for_case(c: &Case) -> Result<Self> {
        let mut map = Self::default();
        let Some(s) = c.kh_static.as_ref() else {
            return Ok(map);
        };
        if s.envelope_manual || s.cladding.is_empty() && !s.types.values().any(|q| ventilated(*q)) {
            return Ok(map);
        }
        validate(c, s)?;
        for (id, b) in boundary::uses(c, s) {
            if !supported(b) {
                continue;
            }
            let code = b.code(&id, s)?;
            if !ventilated(code) {
                continue;
            }
            let base = c.parts.products.get(&id).with_context(|| id.clone())?;
            let spec = effective(base, s, &b.key(&id), code)?;
            map.0.insert((id, b), Resistance::from(&spec).u);
        }
        Ok(map)
    }
    pub(crate) fn face(&self, c: &Case, f: &crate::model::Face) -> Option<f64> {
        if self.0.is_empty() {
            return None;
        }
        let (kind, _) = Boundary::face(c, f, false)?;
        let key = crate::library::components::wall(f.wall, f.outside());
        self.0
            .get(&(c.parts.assignments.get(&key)?.clone(), kind))
            .copied()
    }
    pub(crate) fn deck(&self, c: &Case, d: &crate::model::Deck) -> Option<f64> {
        if self.0.is_empty() {
            return None;
        }
        let kind = Boundary::deck(c, d, false)?;
        let id = c.parts.assignments.get(&c.model.slab_key(d))?;
        self.0.get(&(id.clone(), kind)).copied()
    }
}
/// Keep fingerprints for unchanged, unventilated projects identical. Extra
/// claddings outside the cavity do not change heat transfer through the wall.
pub(crate) fn thermal_stamp(c: &Case) -> Option<String> {
    let s = c.kh_static.as_ref()?;
    if s.envelope_manual || s.cladding.is_empty() && !s.types.values().any(|q| ventilated(*q)) {
        return None;
    }
    match Local::for_case(c) {
        Ok(values) if values.0.is_empty() => None,
        Ok(values) => Some(store::fingerprint(&(
            "KH-ventilation/1",
            values
                .0
                .into_iter()
                .map(|((id, b), u)| (b.key(&id), u))
                .collect::<Vec<_>>(),
        ))),
        Err(_) => Some(store::fingerprint(&(
            "KH-ventilation/invalid",
            &s.cladding,
            &s.types,
        ))),
    }
}
