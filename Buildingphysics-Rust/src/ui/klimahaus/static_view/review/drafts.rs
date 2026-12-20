//! Never transfer a review draft to another case or overwrite a newer input.
//! Also keep the raw buffers and invalid entries in the originating editor.
use super::*;

type Variant = (String, usize, String);

#[derive(Default)]
pub(in super::super) struct Drafts(BTreeMap<Variant, ReviewEditor>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Place {
    page: usize,
    tab: usize,
    group: usize,
    equipment: usize,
    wood: bool,
}

impl Drafts {
    pub(in super::super) fn current(&mut self, s: &Study) -> &mut ReviewEditor {
        self.0
            .entry((s.project.uid.clone(), s.selected, s.case().name.clone()))
            .or_default()
    }

    pub(in super::super) fn pending(&self, s: &Study) -> (String, bool) {
        let mut owners = Vec::new();
        let mut here = false;
        for ((key, i, name), form) in &self.0 {
            if form.edited.is_some()
                && *key == s.project.uid
                && s.project.cases.get(*i).is_some_and(|c| c.name == *name)
            {
                here |= s.selected == *i;
                owners.push(name.as_str());
            }
        }
        (owners.join(", "), here)
    }
}

impl ReviewEditor {
    pub(in super::super) fn synchronize(&mut self, stamp: &str) {
        if self.edited.is_none() {
            self.invalidate();
            self.base = stamp.into();
        }
    }

    pub(in super::super) fn resume(&mut self) -> Option<usize> {
        let edit = self.edited?;
        self.tab = edit.tab;
        self.group = edit.group;
        self.generator.page = edit.equipment;
        self.wood.active = edit.wood;
        if edit.wood {
            self.wood.scroll = true;
        }
        self.focus = None;
        self.return_from = None;
        Some(edit.page)
    }

    fn changed(&self, saved: &review::Audit) -> bool {
        self.draft.as_ref().is_some_and(|draft| draft != saved)
            || !self.error.is_empty()
            || !self.sun.ready()
            || !self.pressure.ready()
            || !self.air.ready()
            || !self.rooms.ready()
            || !self.sound.ready()
    }

    fn position(&self, page: usize) -> Place {
        Place {
            page,
            tab: self.tab,
            group: self.group,
            equipment: self.generator.page,
            wood: self.wood.active,
        }
    }

    pub(in super::super) fn page(
        &mut self,
        ui: &mut Ui,
        mut r: Rect,
        l: Lang,
        s: &Study,
        run: &Run,
        page: &mut usize,
        stamp: &str,
    ) -> Option<Settings> {
        if self.edited.is_some() && self.base != stamp {
            panel(ui.painter(), r);
            let mut u = sub(ui, r.shrink(16.), "kh-rule-changed");
            heading(
                &mut u,
                l.t("Anforderungen geändert", "Requisiti modificati"),
            );
            note(&mut u,l.t(
                "Der Entwurf gehört zu einer früheren Berechnung dieser Variante. Die aktuellen Eingaben bleiben erhalten.",
                "La bozza riguarda un calcolo precedente della variante. I dati attuali sono conservati."
            ),true);
            if row(
                &mut u,
                "kh-rule-reload",
                "History",
                l.t(
                    "Entwurf verwerfen und aktuellen Stand laden",
                    "Scarta la bozza e carica i dati attuali",
                ),
            ) {
                self.invalidate();
                self.base = stamp.into();
                ui.ctx().request_repaint();
            }
            return None;
        }
        if self.edited.is_some() && *page == 10 && self.tab == 0 {
            let mut u = sub(
                ui,
                boxat(r.left(), r.top(), r.width(), 34.),
                "kh-rule-draft",
            );
            if row(
                &mut u,
                "kh-rule-resume",
                "Pencil",
                l.t("Eingaben weiterbearbeiten", "Riprendi modifiche"),
            ) {
                *page = self.resume()?;
                ui.ctx().request_repaint();
                return None;
            }
            r.min.y += 39.;
        }
        let cfg = Settings::for_case(&s.project, s.case());
        let original = cfg.audit.clone();
        let before = self.draft.clone();
        let previous_error = self.error.clone();
        let start = *page;
        let next = self.content(ui, r, l, s, run, page, cfg);
        if next.is_some() || !self.changed(&original) {
            self.edited = None;
        } else if self.edited.is_none() || before != self.draft || previous_error != self.error {
            self.edited = Some(self.position(start));
        }
        next
    }
}
