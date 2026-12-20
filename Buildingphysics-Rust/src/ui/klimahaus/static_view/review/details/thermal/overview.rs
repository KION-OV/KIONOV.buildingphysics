//! Read-only review of the entire variant. Keep the approved settings and
//! the editable draft separate, even when both refer to the same position.
use super::*;
use crate::{
    engine::Cancel,
    klimahaus::static137::review::joint::numerical::{
        self,
        series::{self, Preview},
    },
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

mod list;

#[derive(Default)]
pub(super) struct Panel {
    scope: String,
    language: Option<Lang>,
    active: bool,
    cancel: Cancel,
    progress: Arc<AtomicUsize>,
    job: Option<Job<Preview>>,
    result: Option<Preview>,
    error: String,
    selected: Option<usize>,
    view: section::Panel,
    filter: list::Filter,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.cancel.stop();
    }
}

impl Panel {
    pub(super) fn take_edit(&mut self) -> Option<(usize, focus::Request)> {
        Some((self.selected?, self.view.take_edit()?))
    }
    pub(super) fn key(&self) -> usize {
        if !self.active {
            0
        } else if let Some(i) = self.selected {
            2 + i
        } else {
            1
        }
    }
    pub(super) fn close(&mut self) {
        self.active = false;
        self.selected = None;
        self.view = Default::default();
    }
    fn begin(&mut self, c: &Case, cfg: &Settings, s: &Summary, run: &Run, l: Lang) {
        self.error.clear();
        let c = c.clone();
        let cfg = cfg.clone();
        let s = s.clone();
        let floors = run.result.review.ground.clone();
        self.cancel = Cancel::default();
        self.progress = Arc::default();
        let (stop, count) = (self.cancel.clone(), self.progress.clone());
        match work(move || {
            series::preview(&c, &cfg, &s, &floors, l, &stop, |n| {
                count.store(n, Ordering::Relaxed);
            })
        }) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = e,
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        c: &Case,
        cfg: &Settings,
        run: &Run,
        changed: bool,
    ) -> bool {
        let report = &run.result.review;
        let Some(s) = report.joints.as_ref().filter(|s| !s.rows.is_empty()) else {
            *self = Self::default();
            return false;
        };
        if self.scope != report.scope {
            *self = Self::default();
            self.scope = report.scope.clone();
            self.language = Some(l);
        }
        if changed {
            if self.active || self.job.is_some() {
                *self = Self::default();
            }
            note(
                ui,
                l.t(
                    "Für die 2D-Vorprüfung zuerst die Änderungen übernehmen oder verwerfen.",
                    "Prima della verifica 2D applicare o annullare le modifiche.",
                ),
                false,
            );
            return false;
        }
        if let Some(answer) = poll(ui, &mut self.job) {
            match answer {
                Ok(data) if data.rows.len() == s.rows.len() => {
                    self.filter = list::Filter::initial(&data, s);
                    self.result = Some(data);
                }
                Ok(_) => {
                    self.error = l
                        .t(
                            "Geänderte Positionen. Neu berechnen.",
                            "Nodi cambiati. Ricalcolare.",
                        )
                        .into()
                }
                Err(e) => self.error = e,
            }
        }
        // Language is presentation state. A running solve and its geometry
        // remain valid. Rebuild only the explanations for missing inputs.
        if self.language != Some(l) && self.job.is_none() {
            if let Some(data) = &mut self.result
                && data.rows.iter().any(|q| q.section.is_err())
            {
                let source = numerical::Source::new(c, cfg, l);
                for (p, r) in data.rows.iter_mut().zip(&s.rows) {
                    if p.section.is_err()
                        && let Err(e) = source.prepare(
                            s,
                            r,
                            cfg.audit.joints.proof(&r.link).face,
                            &report.ground,
                        )
                    {
                        p.section = Err(e.to_string());
                    }
                }
            }
            self.language = Some(l);
        }
        let total = s.rows.len();
        if !self.active {
            let label = if let Some(data) = &self.result {
                let counts = list::Counts::new(data, s, None, false);
                format!(
                    "{} · {} {} · {} {}",
                    l.t("2D-Vorprüfung", "Verifica 2D"),
                    counts.below,
                    l.t("unter Grenze", "sotto il limite"),
                    counts.open,
                    l.t("offen", "aperti")
                )
            } else if self.job.is_some() {
                format!(
                    "{} · {}/{}",
                    l.t("2D-Vorprüfung", "Verifica 2D"),
                    self.progress.load(Ordering::Relaxed),
                    total
                )
            } else {
                format!(
                    "{} · {total}",
                    l.t("Alle 2D-Schnitte vorprüfen", "Verifica tutte le sezioni 2D")
                )
            };
            if !row(ui, "kh-fem-series", "thermometer", &label) {
                return false;
            }
            self.active = true;
            if self.result.is_none() && self.job.is_none() {
                self.begin(c, cfg, s, run, l);
            }
            ui.ctx().request_repaint();
        }
        if let Some(index) = self.selected {
            let q = &s.rows[index];
            let cached = self.result.as_ref().and_then(|data| {
                let i = *data.rows[index].section.as_ref().ok()?;
                data.sections.get(i)?.clone()
            });
            heading(
                ui,
                &format!(
                    "{} · {} · {}",
                    q.link.id,
                    q.link.detail,
                    q.link.kind.name(l == Lang::It)
                ),
            );
            text(
                ui,
                &format!("{}   /   {}", q.link.component_marks(), q.link.rooms()),
            );
            if !self.view.show(
                ui,
                l,
                c,
                cfg,
                s,
                q,
                cfg.audit.joints.proof(&q.link).face,
                &report.ground,
                &report.scope,
                numerical::a11_limit(s, &run.result),
                section::Open::Overview(cached),
            ) {
                self.selected = None;
                self.view = Default::default();
                ui.ctx().request_repaint();
            }
            return true;
        }
        let busy = self.job.is_some();
        let label = if busy {
            l.t("Vorprüfung abbrechen", "Interrompi verifica")
        } else {
            l.t("Zurück zu den Anschlüssen", "Torna ai nodi")
        };
        if action(
            ui,
            "kh-fem-overview-back",
            label,
            if busy { "stop" } else { "back" },
            false,
        ) || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            if busy {
                *self = Default::default();
            } else {
                self.close();
            }
            ui.ctx().request_repaint();
            return true;
        }
        if busy {
            let count = self.progress.load(Ordering::Relaxed);
            heading(ui, l.t("2D-Vorprüfung", "Verifica 2D"));
            ui.add(
                egui::ProgressBar::new(count as f32 / total as f32)
                    .text(format!("{count} / {total}")),
            );
            text(
                ui,
                if count == 0 {
                    l.t(
                        "Referenzfälle und erste Position prüfen …",
                        "Verifica dei casi di riferimento e del primo nodo…",
                    )
                } else {
                    l.t(
                        "Temperaturen und Wärmeverluste berechnen …",
                        "Calcolo delle temperature e delle dispersioni…",
                    )
                },
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        if let Some(data) = &self.result {
            if let Some(i) = self
                .filter
                .show(ui, l, data, s, numerical::a11_limit(s, &run.result))
            {
                self.selected = Some(i);
                self.view = Default::default();
                ui.ctx().request_repaint();
            }
        }
        true
    }
}
