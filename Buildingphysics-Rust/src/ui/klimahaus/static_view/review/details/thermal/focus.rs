//! Return from the material editor to the same section without losing
//! the overview filter. A changed draft must be applied before reuse.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Edit {
    Plate,
    Frame,
}

pub(super) struct Request {
    pub scope: String,
    pub place: String,
    pub edit: Edit,
}

#[derive(Default)]
pub(super) struct Route(Option<Visit>);

struct Visit {
    page: usize,
    scope: String,
    index: usize,
    place: String,
    edit: Edit,
}

impl Edit {
    pub(super) fn available(r: &Row) -> bool {
        r.link.slab_key.is_some()
            || (joint::placement::family(r.link.kind).is_some() && r.link.opening().is_some())
    }
    pub(super) fn actions(ui: &mut Ui, l: Lang, r: &Row) -> Option<Self> {
        let q = &r.link;
        let plate = q.slab_key.is_some();
        let frame = joint::placement::family(q.kind).is_some() && q.opening().is_some();
        let mut edit = None;
        if plate || frame {
            ui.horizontal_wrapped(|ui| {
                if plate
                    && ui
                        .button(l.t("Sockel bearbeiten", "Modifica zoccolo"))
                        .clicked()
                {
                    edit = Some(Self::Plate);
                }
                if frame
                    && ui
                        .button(l.t("Einbau bearbeiten", "Modifica posa"))
                        .clicked()
                {
                    edit = Some(Self::Frame);
                }
            });
        }
        edit
    }
}
impl Editor {
    pub(in super::super) fn focus(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        c: &Case,
        cfg: &Settings,
        a: &mut review::Audit,
        run: &Run,
        page: &mut usize,
        to_top: &mut bool,
    ) -> bool {
        let report = &run.result.review;
        let Some(s) = report.joints.as_ref() else {
            self.route = Route::default();
            return false;
        };
        let request = self
            .overview
            .take_edit()
            .or_else(|| self.section.take_edit().map(|what| (self.selected, what)));
        if let Some((index, req)) = request
            && matches!(*page, 3 | 5)
            && req.scope == report.scope
            && let Some(r) = s.rows.get(index).filter(|r| r.link.place == req.place)
        {
            let edit = req.edit;
            self.route.0 = Some(Visit {
                page: *page,
                scope: report.scope.clone(),
                index,
                place: r.link.place.clone(),
                edit,
            });
            *page = 2;
            *to_top = true;
            ui.ctx().request_repaint();
            return true;
        }
        let Some(visit) = self.route.0.take() else {
            return false;
        };
        if *page != 2 || visit.scope != report.scope {
            return false;
        }
        let Some(r) = s
            .rows
            .get(visit.index)
            .filter(|r| r.link.place == visit.place)
        else {
            return false;
        };
        let q = &r.link;
        heading(
            ui,
            &format!("{} · {} · {}", q.id, q.detail, q.kind.name(l == Lang::It)),
        );
        text(ui, &format!("{}   /   {}", q.component_marks(), q.rooms()));
        let same = a == &cfg.audit;
        let back = same.then(|| l.t("Zurück zum 2D-Schnitt", "Torna alla sezione 2D"));
        let mut open = true;
        let shown = match visit.edit {
            Edit::Plate => raft::edit(
                ui,
                l,
                c,
                cfg,
                &mut a.joints,
                r,
                &report.ground,
                &mut open,
                back,
            ),
            Edit::Frame => installation::edit(ui, l, c, &mut a.joints, r, &mut open, back),
        };
        if shown {
            self.route.0 = Some(visit);
        } else {
            if same {
                *page = visit.page;
            } else {
                self.group = None;
                self.overview.close();
                self.section = Default::default();
                self.filter = 0;
                self.find.clear();
                self.selected = visit.index;
                self.raft_open = false;
                self.installation_open = false;
            }
            *to_top = true;
            ui.ctx().request_repaint();
        }
        true
    }
}
