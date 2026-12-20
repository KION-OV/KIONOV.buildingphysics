//! Attach the baseline to the native floor model. KIONOV.plan assigns
//! its own numeric item IDs to the working copy. Original IDs belong to
//! the frozen drawing. Rebuild the correspondence from the checked links.
use super::*;
use serde_json::Value;
pub(super) fn attach(
    s: &Selection,
    before: &Baseline,
    after: &Baseline,
    docs: &BTreeMap<usize, views::native::Drawing>,
    active: Option<usize>,
) -> Result<Value> {
    let mut snapshot = Baseline::default();
    for (index, f) in before.0.iter().enumerate() {
        if active.is_some_and(|id| id != index) {
            continue;
        }
        let mut old = f.clone();
        let new = after.0.get(index);
        let mut used = BTreeSet::new();
        let target = docs
            .get(&index)
            .map(|d| {
                d.links
                    .iter()
                    .filter(|v| v["native"].as_bool() == Some(true))
                    .filter_map(|v| Some((v["label"].as_str()?, v["item"].as_u64()?)))
                    .collect::<BTreeMap<_, _>>()
            })
            .unwrap_or_default();
        old.uid = format!("storey/{}", snapshot.0.len());
        if active.is_some() {
            old.z = 0.;
        }
        old.keys.clear();
        for part in &mut old.doc.items {
            part.assembly.clear();
            let peer = new.and_then(|g| {
                g.doc
                    .items
                    .iter()
                    .filter(|q| q.kind == part.kind && !used.contains(&q.id))
                    .filter(|q| q.same(part) || q.id == part.id)
                    .min_by_key(|q| (!q.same(part), q.id != part.id))
            });
            let mut slot = format!("stock/{index}/{}", part.id);
            if let Some(q) = peer.filter(|q| !s.replace.contains(&q.label())) {
                if let Some(id) = target.get(q.label().as_str()) {
                    slot = format!("item/{id}");
                    used.insert(q.id);
                    if part.same(q) && part.start().distance(q.end()) < EPS && part.kind != "door" {
                        std::mem::swap(&mut part.a, &mut part.b);
                    }
                }
            }
            old.keys.insert(part.id, slot);
        }
        snapshot.0.push(old);
    }
    snapshot.check()?;
    Ok(serde_json::to_value(snapshot)?)
}
