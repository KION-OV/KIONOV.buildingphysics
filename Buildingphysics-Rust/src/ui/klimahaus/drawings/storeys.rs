//! Attach only the storey metadata to the selected variant. Reading and
//! checking a large Plan file never blocks the drawing canvas.
use super::*;

#[derive(Default)]
pub(super) struct Storeys {
    job: Option<Job<Draft>>,
    draft: Option<Draft>,
    error: String,
    #[cfg(not(windows))]
    path: String,
}

struct Draft {
    name: String,
    key: String,
    source: cad::Source,
}

fn context(s: &Study) -> String {
    store::fingerprint(&(
        key(s),
        &s.project.uid,
        &s.project.source,
        crate::plan::Revision::of(&s.project),
    ))
}

fn counts(ui: &mut Ui, l: Lang, source: &cad::Source) {
    let (floors, stairs) = source.count();
    text(
        ui,
        &format!(
            "{floors} {} · {stairs} {}",
            l.t("Geschosse", "piani"),
            match stairs {
                1 => l.t("Treppe", "scala"),
                _ => l.t("Treppen", "scale"),
            }
        ),
    );
    let kind = source
        .revision
        .as_ref()
        .map(|r| format!("{} {}", l.t("Revision", "Revisione"), r.number))
        .unwrap_or_else(|| "JSON".to_string());
    let id = source.sha256.get(..12).unwrap_or_default();
    text(ui, &format!("{kind} · {id}"));
}

impl Storeys {
    pub(super) fn start(&mut self, s: &Study, file: PathBuf) {
        if self.job.is_some() {
            return;
        }
        self.error.clear();
        self.draft = None;
        let study = s.clone();
        let name = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        match work(move || {
            study.linked_ok()?;
            let source = cad::Source::from_file(&file, &study.project, study.case())?;
            Ok(Draft {
                name,
                key: context(&study),
                source,
            })
        }) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = e,
        }
    }

    pub(super) fn poll(&mut self, ui: &Ui, s: &Study, l: Lang) {
        if let Some(result) = poll(ui, &mut self.job) {
            match result {
                Ok(data) => self.draft = Some(data),
                Err(message) => self.error = message,
            }
        }
        if self
            .draft
            .as_ref()
            .is_some_and(|d| d.key != context(s) || s.linked_ok().is_err())
        {
            self.draft = None;
            self.error = l
                .t(
                    "Variante oder Planstand geändert. Plan erneut prüfen.",
                    "Variante o revisione modificata. Verificare di nuovo il piano.",
                )
                .into();
        }
    }

    pub(super) fn cancel(&mut self) -> bool {
        if self.draft.take().is_some() || !self.error.is_empty() {
            self.error.clear();
            true
        } else {
            false
        }
    }

    pub(super) fn active(&self) -> bool {
        self.job.is_some() || self.draft.is_some() || !self.error.is_empty()
    }

    pub(super) fn panel(
        &mut self,
        ui: &mut Ui,
        s: &Study,
        l: Lang,
        mut cfg: Settings,
    ) -> Option<Settings> {
        heading(ui, l.t("Geschosse und Treppe", "Piani e scala"));
        if self.job.is_some() {
            text(
                ui,
                l.t("Plan wird geprüft …", "Verifica del piano in corso …"),
            );
            return None;
        }
        if let Some(draft) = &self.draft {
            text(ui, &draft.name);
            text(ui, &format!("Variante {}", s.case().name));
            counts(ui, l, &draft.source);
            let current = cad::source(&s.project, s.case(), &cfg).ok().flatten();
            if current.as_ref() == Some(&draft.source) {
                text(
                    ui,
                    l.t(
                        "Dieser Stand ist bereits zugeordnet.",
                        "Revisione già collegata.",
                    ),
                );
            } else {
                text(ui,l.t(
                    "Decken und Treppen aus dem geprüften Stand übernehmen. Die Wände und Fenster der Variante bleiben erhalten.",
                    "Importa solai e scale dalla revisione verificata. Le pareti e le finestre della variante restano invariate."
                ));
                if row(
                    ui,
                    "kh-apply-storeys",
                    "Check",
                    l.t("Geschosse übernehmen", "Applica piani"),
                ) {
                    let d = self.draft.take()?;
                    if d.key == context(s)
                        && s.linked_ok().is_ok()
                        && d.source.check(&s.project, s.case()).is_ok()
                    {
                        cfg.cad = Some(d.source);
                        return Some(cfg);
                    }
                    self.error = l
                        .t("Plan erneut prüfen.", "Verificare di nuovo il piano.")
                        .into();
                }
            }
            if row(
                ui,
                "kh-close-storeys",
                "X",
                l.t("Zurück zu den Plänen", "Torna alle tavole"),
            ) {
                self.cancel();
            }
            return None;
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
            if row(
                ui,
                "kh-close-storeys",
                "X",
                l.t("Zurück zu den Plänen", "Torna alle tavole"),
            ) {
                self.cancel();
                return None;
            }
        } else if let Some(src) = cfg.cad.as_ref() {
            counts(ui, l, src);
            if let Err(e) = src.check(&s.project, s.case()) {
                note(ui, &format!("{e:#}"), true);
            }
            if row(
                ui,
                "kh-disconnect",
                "X",
                l.t("Planzuordnung entfernen", "Scollega il piano"),
            ) {
                cfg.cad = None;
                return Some(cfg);
            }
        } else if let Some(src) = s
            .case()
            .model
            .cad_source
            .as_ref()
            .filter(|v| v.check(&s.project, s.case()).is_ok())
        {
            text(ui, l.t("Aus dem verknüpften Plan", "Dal piano collegato"));
            counts(ui, l, src);
        }
        #[cfg(not(windows))]
        ui.add(
            egui::TextEdit::singleline(&mut self.path)
                .desired_width((ui.available_width() - 8.).max(60.))
                .hint_text("KIONOV.plan · .kplan / JSON"),
        );
        if row(
            ui,
            "kh-join-cad",
            "Folder",
            l.t("Geschossplan prüfen", "Verifica piano"),
        ) {
            #[cfg(windows)]
            let path = rfd::FileDialog::new()
                .add_filter("KIONOV.plan", &["kplan", "json"])
                .pick_file();
            #[cfg(not(windows))]
            let path = Some(PathBuf::from(self.path.trim().trim_matches('"')));
            if let Some(p) = path {
                if p.as_os_str().is_empty() {
                    self.error = l
                        .t("Dateipfad eingeben.", "Inserire il percorso del file.")
                        .into();
                } else {
                    self.start(s, p);
                }
            }
        }
        text(
            ui,
            if crate::plan::Revision::of(&s.project).is_some() {
                l.t(
                "Gespeicherte .kplan derselben Revision oder vollständigen JSON-Export aus KIONOV.plan wählen.",
                "Scegli il file .kplan della stessa revisione o il JSON completo di KIONOV.plan."
            )
            } else {
                l.t(
                "Vollständigen JSON-Export aus KIONOV.plan wählen. Für .kplan zuerst die aktuelle Analyse mit Revision öffnen.",
                "Scegli il JSON completo di KIONOV.plan. Per .kplan apri l’analisi aggiornata con revisione."
            )
            },
        );
        None
    }
}
