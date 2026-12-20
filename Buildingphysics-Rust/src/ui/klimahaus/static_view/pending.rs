//! A dossier spans the whole study. The Excel bridge operates on one case.
//! Do not turn a comma-separated display string back into a variant ID.
use super::*;
use crate::{model::Case, study::Study};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Owners {
    names: Vec<String>,
    pub here: bool,
}
impl Owners {
    pub fn from_drafts<T>(
        s: &Study,
        drafts: &BTreeMap<(String, usize, String), T>,
        is_dirty: impl Fn(&T, &Case) -> bool,
    ) -> Self {
        let mut result = Self::default();
        for ((uid, i, name), d) in drafts {
            if uid != &s.project.uid {
                continue;
            }
            let Some(c) = s.project.cases.get(*i).filter(|v| &v.name == name) else {
                continue;
            };
            if is_dirty(d, c) {
                result.here |= *i == s.selected;
                result.names.push(if name.trim().is_empty() {
                    (i + 1).to_string()
                } else {
                    name.clone()
                });
            }
        }
        result
    }
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}
impl std::fmt::Display for Owners {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.names.join(", "))
    }
}

pub(super) struct Geometry {
    pub owners: Owners,
    pub page: usize,
    pub label: &'static str,
}

impl State {
    pub(super) fn geometry_draft(&self, s: &Study, l: Lang) -> Option<Geometry> {
        let choices = [
            (
                self.atria.pending(s),
                23,
                l.t("Lufträume", "Doppie altezze"),
            ),
            (
                self.neighbours.pending(s),
                24,
                l.t("Nebenräume", "Locali adiacenti"),
            ),
            (
                self.neighbours.pending_stairs(s),
                24,
                l.t("Treppenraum", "Vano scala"),
            ),
            (self.dormers.pending(s), 25, l.t("Dachgauben", "Abbaini")),
            (
                self.stock.pending(s),
                26,
                l.t("Bauteilkennwerte", "Valori termici"),
            ),
        ];
        choices
            .into_iter()
            .filter(|(o, _, _)| !o.is_empty())
            .min_by_key(|(o, _, _)| !o.here)
            .map(|(owners, page, label)| Geometry {
                owners,
                page,
                label,
            })
    }
    pub(super) fn transfer_draft(&self, s: &Study, l: Lang) -> Option<usize> {
        if self.rules.pending(s).1 {
            return Some(10);
        }
        if let Some(page) = self.editor.pending(s).1 {
            return Some(page);
        }
        if let Some(g) = self.geometry_draft(s, l).filter(|x| x.owners.here) {
            return Some(g.page);
        }
        for (page, owners) in [
            (35, self.layers.pending(s)),
            (34, self.claims.pending(s)),
            (30, self.solar.pending(s)),
            (29, self.renewables.pending(s)),
            (28, self.district.pending(s)),
            (27, self.application.pending(s)),
        ] {
            if owners.here {
                return Some(page);
            }
        }
        self.guide.draft_page(s)
    }
    pub(super) fn resume_transfer_draft(&mut self, s: &Study, page: usize) {
        self.page = match page {
            10 => self.rules.current(s).resume().unwrap_or(page),
            24 => {
                self.neighbours.resume(s);
                page
            }
            _ => page,
        };
    }

    /// The plan set includes all variants, even while the preview is
    /// showing a single sheet. A working copy only uses the current one.
    pub(in super::super) fn plan_edits(&self, s: &Study, l: Lang) -> bool {
        !self.rules.pending(s).0.is_empty()
            || !self.editor.pending(s).0.is_empty()
            || self.geometry_draft(s, l).is_some()
            || !self.guide.owners(s).is_empty()
            || !self.application.pending(s).is_empty()
            || !self.layers.pending(s).is_empty()
            || !self.claims.pending(s).is_empty()
            || !self.solar.pending(s).is_empty()
            || !self.renewables.pending(s).is_empty()
            || !self.district.pending(s).is_empty()
    }

    pub(in super::super) fn plan_notice(&mut self, ui: &mut Ui, s: &Study, l: Lang) -> bool {
        let here = self.transfer_draft(s, l);
        let message = if here.is_some() {
            l.t("Offene Eingaben. Pläne und Arbeitskopien zeigen den zuletzt übernommenen Stand.",
                "Modifiche in sospeso. Tavole e copie di lavoro mostrano gli ultimi dati applicati.")
        } else {
            l.t("Eine andere Variante hat offene Eingaben. Der Plansatz enthält je Variante den zuletzt übernommenen Stand.",
                "Altra variante con modifiche in sospeso. Le tavole usano gli ultimi dati applicati di ciascuna variante.")
        };
        note(ui, message, true);
        if let Some(page) = here
            && row(
                ui,
                "kh-plan-resume",
                "Pencil",
                l.t("Offene Eingaben bearbeiten", "Modifica i dati in sospeso"),
            )
        {
            self.resume_transfer_draft(s, page);
            ui.ctx().request_repaint();
            return true;
        }
        false
    }

    /// Keep read-only comparisons reachable. Reserve the actual height of
    /// the wrapped warning before placing the two existing scroll areas.
    pub(super) fn transfer_notice(
        &mut self,
        ui: &mut Ui,
        r: &mut Rect,
        l: Lang,
        s: &Study,
        page: usize,
        section: &str,
    ) -> bool {
        let mut bar = sub(ui, *r, "kh-137-transfer-edits");
        note(&mut bar,l.t(
           "Offener Entwurf. Der Vergleich nutzt den letzten übernommenen Stand. Vor der Übergabe oder Zuordnung die Änderungen übernehmen oder verwerfen.",
           "Modifiche in sospeso. Il confronto usa gli ultimi dati applicati. Applicare o annullare le modifiche prima di trasferire o associare i file."
        ),true);
        let label = format!("{} · {section}", l.t("Entwurf öffnen", "Apri bozza"));
        let clicked = row(&mut bar, "kh-137-resume-edit", "Pencil", &label);
        r.min.y = (bar.cursor().top() + 6.).min(r.max.y);
        if clicked {
            self.resume_transfer_draft(s, page);
            ui.ctx().request_repaint();
        }
        clicked
    }
}
