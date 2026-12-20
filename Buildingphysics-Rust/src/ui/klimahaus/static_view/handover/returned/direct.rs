//! A read-only comparison must also work when an incomplete XLSX cannot be
//! linked as evidence. The two paths live in the current view only.
use super::*;
#[cfg(windows)]
use std::path::Path;

#[derive(Default)]
pub(super) struct Draft {
    #[cfg(windows)]
    export: Option<PathBuf>,
    #[cfg(windows)]
    imported: Option<PathBuf>,
    #[cfg(not(windows))]
    export: String,
    #[cfg(not(windows))]
    imported: String,
}

#[cfg(windows)]
pub(super) fn choose(
    ui: &mut Ui,
    current: &mut Option<PathBuf>,
    ext: &str,
    label: &str,
    directory: Option<&Path>,
) -> bool {
    let mut changed = false;
    let compact = ui.ctx().screen_rect().height() < 630.;
    let caption = current.as_deref().filter(|_| compact).map(|path| {
        format!(
            "{label}    ·    {}",
            path.file_name().unwrap_or_default().to_string_lossy()
        )
    });
    if row(
        ui,
        &format!("import-file-{ext}"),
        "Folder",
        caption.as_deref().unwrap_or(label),
    ) {
        let mut picker = rfd::FileDialog::new().add_filter("ProCasaClima", &[ext]);
        if let Some(dir) = current
            .as_deref()
            .and_then(Path::parent)
            .or(directory)
            .filter(|p| p.is_dir())
        {
            picker = picker.set_directory(dir);
        }
        if let Some(path) = picker.pick_file() {
            *current = Some(path);
            changed = true;
        }
    }
    if !compact && let Some(path) = current {
        let full = path.display().to_string();
        ui.label(
            egui::RichText::new(path.file_name().unwrap_or_default().to_string_lossy())
                .font(font(13.))
                .color(DIM),
        )
        .on_hover_text(full);
    }
    changed
}

#[cfg(not(windows))]
pub(super) fn local(raw: &str) -> Option<PathBuf> {
    let s = raw.trim().trim_matches('"');
    (!s.is_empty() && !s.starts_with("//") && !s.contains("://")).then(|| PathBuf::from(s))
}

impl Draft {
    #[cfg(windows)]
    fn paths(&self) -> Option<(PathBuf, PathBuf)> {
        Some((self.export.clone()?, self.imported.clone()?))
    }
    #[cfg(not(windows))]
    fn paths(&self) -> Option<(PathBuf, PathBuf)> {
        Some((local(&self.export)?, local(&self.imported)?))
    }

    #[cfg(windows)]
    fn files(&mut self, ui: &mut Ui, l: Lang, t: &Template) -> bool {
        let dir = t.path.parent().and_then(Path::parent);
        let project = dir.map(|p| p.join("project"));
        let a = choose(
            ui,
            &mut self.export,
            "xlsx",
            l.t("Exportierte XLSX wählen", "Seleziona XLSX esportato"),
            dir.and_then(Path::parent),
        );
        let b = choose(
            ui,
            &mut self.imported,
            "xlsm",
            l.t("Importierte XLSM wählen", "Seleziona XLSM importato"),
            project.as_deref(),
        );
        a || b
    }
    #[cfg(not(windows))]
    fn files(&mut self, ui: &mut Ui, l: Lang, _: &Template) -> bool {
        let a = field(
            ui,
            l.t(
                "Pfad zur exportierten XLSX",
                "Percorso del file XLSX esportato",
            ),
            &mut self.export,
        );
        let b = field(
            ui,
            l.t(
                "Pfad zur importierten XLSM",
                "Percorso del file XLSM importato",
            ),
            &mut self.imported,
        );
        a || b
    }
}

impl ImportCheck {
    pub(super) fn reference(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        s: &Study,
        t: &Template,
        run: &Run,
    ) -> Option<kh::saved::Saved> {
        let settings = s.case().kh_static.as_ref();
        let original = settings
            .and_then(|cfg| cfg.reference.as_ref())
            .filter(|reference| {
                reference.applicable(t, &run.result.review.scope)
                    && reference.inputs == run.result.input_sha256
            })
            .filter(|reference| reference.path().is_ok_and(|p| p.is_file()));
        if original.is_some() {
            ui.checkbox(
                &mut self.inputs_only,
                l.t(
                    "Nur XLSX und Import prüfen",
                    "Verifica solo XLSX e importazione",
                ),
            );
            if !self.inputs_only {
                text(ui,l.t("Die lokale Originalmappe ist zugeordnet. KIONOV berechnet auch die Kennwerte vor und nach dem Import.","Il file originale locale è associato. KIONOV ricalcola anche i risultati prima e dopo l’importazione."));
            }
        } else {
            text(ui,l.t("Für den Vorher-Nachher-Vergleich im Excel-Abgleich das ursprüngliche Projekt zuordnen. Der Vergleich mit der XLSX ist bereits möglich.","Per confrontare i risultati prima e dopo l’importazione associare il progetto originale nel confronto Excel. Il confronto con XLSX è già disponibile."));
        }
        original.filter(|_| !self.inputs_only).cloned()
    }
    pub(in super::super) fn direct(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        s: &Study,
        t: &Arc<Template>,
        run: &Arc<Run>,
        title: &str,
    ) -> bool {
        let Some(draft) = self.draft.as_mut() else {
            if row(
                ui,
                "import-direct",
                "FileSpreadsheet",
                l.t(
                    "Rückimport aus Dateien prüfen",
                    "Verifica la reimportazione da file",
                ),
            ) {
                self.draft = Some(Draft::default());
                self.error.clear();
                self.inputs_only = false;
                ui.ctx().request_repaint();
                return true;
            }
            return false;
        };
        if row(
            ui,
            "import-cancel",
            "FileSpreadsheet",
            l.t(
                "Zurück zu ProCasaClima und XLSX",
                "Torna a ProCasaClima e XLSX",
            ),
        ) {
            *self = Self::default();
            ui.ctx().request_repaint();
            return true;
        }
        text(ui,l.t("XLSX aus Excel oder dem Launcher mit der nach dem Import gespeicherten XLSM vergleichen. Beide Dateien und alle Belege bleiben unverändert.","Confrontare il file XLSX di Excel o del launcher con il file XLSM salvato dopo l’importazione. I file e i documenti associati restano invariati."));
        if draft.files(ui, l, t) {
            self.error.clear();
        }
        let paths = draft.paths();
        let original = self.reference(ui, l, s, t, run);
        if let Some((file, path)) = paths {
            if action(
                ui,
                "import-detached-run",
                l.t("Dateien prüfen", "Verifica file"),
                "FileSpreadsheet",
                true,
            ) {
                let label = file
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                self.launch(
                    path,
                    t.clone(),
                    Export::File {
                        path: file,
                        expected: title.into(),
                    },
                    original,
                    label,
                    run.result.model_sha256.clone(),
                );
                ui.ctx().request_repaint();
            }
        } else {
            text(
                ui,
                l.t(
                    "Zum Prüfen beide lokalen Dateien auswählen.",
                    "Selezionare entrambi i file locali per la verifica.",
                ),
            );
        }
        true
    }
}

#[cfg(test)]
impl App {
    pub(crate) fn test_direct_files(
        &mut self,
        export: PathBuf,
        imported: PathBuf,
    ) -> anyhow::Result<()> {
        let state = &mut self.climate.local.handover.imported;
        let draft = state
            .draft
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("import view"))?;
        #[cfg(windows)]
        {
            draft.export = Some(export);
            draft.imported = Some(imported);
        }
        #[cfg(not(windows))]
        {
            draft.export = export.display().to_string();
            draft.imported = imported.display().to_string();
        }
        Ok(())
    }
}
