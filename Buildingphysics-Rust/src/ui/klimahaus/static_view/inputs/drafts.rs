//! Keep uncommitted geometry and location edits with their own variant.
//! A newer settings revision must never be replaced by an old form.
use super::*;
type Variant = (String, usize, String);

#[derive(Default)]
pub(super) struct Drafts(BTreeMap<Variant, Form>);

pub(super) struct Form {
    pub(super) base: Settings,
    pub(super) data: Settings,
    pub(super) dimensions: measurements::Panel,
    pub(super) usage: usage::Panel,
    pub(super) page: usize,
}
impl Form {
    pub(super) fn changed(&self) -> bool {
        self.base != self.data || !self.usage.valid()
    }
    pub(super) fn reset(&mut self, cfg: &Settings) {
        self.base = cfg.clone();
        self.data = cfg.clone();
        self.usage = Default::default();
    }
}

impl Drafts {
    pub(super) fn get(&mut self, study: &Study, settings: &Settings, page: usize) -> &mut Form {
        let key = (
            study.project.uid.clone(),
            study.selected,
            study.case().name.clone(),
        );
        let d = self.0.entry(key).or_insert_with(|| Form {
            base: settings.clone(),
            data: settings.clone(),
            dimensions: Default::default(),
            usage: Default::default(),
            page,
        });
        if !d.changed() && d.base != *settings {
            d.reset(settings);
        }
        d
    }
    pub(super) fn pending(&self, study: &Study) -> (String, Option<usize>) {
        let mut page = None;
        let mut owners = Vec::new();
        for ((uid, i, name), d) in &self.0 {
            if d.changed()
                && study.project.uid == *uid
                && study.project.cases.get(*i).is_some_and(|c| c.name == *name)
            {
                owners.push(name.as_str());
                if *i == study.selected {
                    page = Some(d.page);
                }
            }
        }
        (owners.join(", "), page)
    }
}
