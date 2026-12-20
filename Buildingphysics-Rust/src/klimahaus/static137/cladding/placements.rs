//! A wall or a deck can share a material set with another, differently
//! exposed part. Resolve the real host first, without changing its revision.
use super::*;

pub(crate) struct Placement<'a> {
    pub key: String,
    pub code: u8,
    pub choice: Option<&'a Selection>,
}

impl Placement<'_> {
    pub fn signature(&self) -> String {
        store::fingerprint(&("KH-cladding/1", &self.key, self.code, self.choice))
    }
}
#[derive(Default)]
pub(crate) struct Placements<'a>(BTreeMap<String, Placement<'a>>);
impl<'a> Placements<'a> {
    /// The caller supplies the case with occupied/unheated zones already resolved.
    pub fn new(c: &Case, cfg: Option<&'a Settings>) -> Self {
        let mut map = Self::default();
        let Some(s) = cfg.filter(|s| !s.envelope_manual && !s.types.is_empty()) else {
            return map;
        };
        if !s.types.values().any(|v| ventilated(*v)) {
            return map;
        }
        let mut insert = |part: String, b: Boundary| {
            if !supported(b) {
                return;
            }
            let Some(id) = c.parts.assignments.get(&part) else {
                return;
            };
            let Ok(code) = b.code(id, s) else { return };
            if !ventilated(code) {
                return;
            }
            let key = b.key(id);
            let choice = s.cladding.get(&key).filter(|v| !v.empty());
            map.0.insert(part, Placement { key, code, choice });
        };
        for f in &c.model.faces {
            if let Some((b, _)) = Boundary::face(c, f, false) {
                insert(crate::library::components::wall(f.wall, f.outside()), b);
            }
        }
        for d in c.model.deck_rows() {
            if let Some(b) = Boundary::deck(c, d, false) {
                insert(c.model.slab_key(d), b)
            }
        }
        map
    }
    pub fn get(&self, part: &str) -> Option<&Placement<'a>> {
        self.0.get(part)
    }
    pub fn stamp(&self) -> Option<String> {
        (!self.0.is_empty()).then(|| {
            store::fingerprint(
                &self
                    .0
                    .iter()
                    .map(|(key, q)| (key, q.signature()))
                    .collect::<Vec<_>>(),
            )
        })
    }
}

pub(crate) fn detail_stamp(c: &Case) -> Option<String> {
    Placements::new(c, c.kh_static.as_ref()).stamp()
}
