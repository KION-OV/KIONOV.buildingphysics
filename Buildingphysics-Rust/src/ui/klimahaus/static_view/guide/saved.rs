//! Keep unfinished field, water and parcel edits with the case they belong to.
//! Validation jobs only ever apply in their original calculation context.
use super::*;
type Variant = (String, usize, String);

#[derive(Default)]
pub(super) struct Shelf {
    active: Option<Variant>,
    stamp: String,
    base: String,
    saved: BTreeMap<Variant, Draft>,
    page: Option<usize>,
}
struct Draft {
    base: String,
    page: Option<usize>,
    pending: BTreeMap<String, Field>,
    water: water::Editor,
    parcel: parcel::Editor,
    groups: BTreeMap<usize, usize>,
    rows: BTreeMap<(usize, usize), u32>,
}

impl Guide {
    pub(in crate::ui::klimahaus::static_view) fn bind(&mut self, study: &Study, stamp: &str) {
        use std::mem::take;
        let key = (
            study.project.uid.clone(),
            study.selected,
            study.case().name.clone(),
        );
        if let Some(owner) = self.shelf.active.take()
            && self.changed()
        {
            self.shelf.saved.insert(
                owner,
                Draft {
                    base: take(&mut self.shelf.base),
                    page: self.current.map(|v| v.0).or(self.shelf.page),
                    pending: take(&mut self.pending),
                    water: take(&mut self.water),
                    parcel: take(&mut self.parcel),
                    groups: self.groups.clone(),
                    rows: self.rows.clone(),
                },
            );
        }
        self.shelf.active = Some(key.clone());
        self.shelf.page = None;
        self.shelf.stamp = stamp.to_owned();
        self.invalidate();
        if let Some(d) = self.shelf.saved.remove(&key) {
            self.pending = d.pending;
            self.water = d.water;
            self.parcel = d.parcel;
            self.groups = d.groups;
            self.rows = d.rows;
            self.shelf.base = d.base;
            self.shelf.page = d.page;
        }
    }
    pub(in crate::ui::klimahaus::static_view) fn draft_page(&self, study: &Study) -> Option<usize> {
        let key = (
            study.project.uid.clone(),
            study.selected,
            study.case().name.clone(),
        );
        if self.shelf.active.as_ref() == Some(&key) && self.changed() {
            if self.water.len() > 0 || self.parcel.changed() {
                return Some(services::WATER);
            }
            return Some(
                self.current
                    .map(|v| v.0)
                    .or(self.shelf.page)
                    .unwrap_or(services::PLANT),
            );
        }
        self.shelf
            .saved
            .get(&key)
            .map(|d| d.page.unwrap_or(services::PLANT))
    }
    pub(super) fn reset_stamp(&mut self) {
        self.shelf.base.clone_from(&self.shelf.stamp);
    }
    pub(super) fn stale(&self) -> bool {
        self.changed() && self.shelf.base != self.shelf.stamp
    }
    pub(in crate::ui::klimahaus::static_view) fn owners(&self, study: &Study) -> String {
        self.shelf
            .saved
            .keys()
            .chain(self.shelf.active.iter().filter(|_| self.changed()))
            .filter(|(uid, i, name)| {
                study.project.uid == *uid
                    && study.project.cases.get(*i).is_some_and(|c| c.name == *name)
            })
            .map(|(_, i, name)| {
                if name.trim().is_empty() {
                    (i + 1).to_string()
                } else {
                    name.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}
