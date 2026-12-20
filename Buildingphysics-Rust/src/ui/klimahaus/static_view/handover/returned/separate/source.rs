//! Review one XLSX before choosing an import route. This view has no
//! access to the active study or to an automatically selected workbook.
use super::*;
use kh::exchange::route;
mod second;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use super::super::super::excel;

pub(super) const MODE: usize = 3;

#[derive(Default)]
pub(super) struct Review {
    checking: Option<Job<route::Inspection>>,
    result: Option<route::Inspection>,
    second: second::Second,
    pub queued: Option<PathBuf>,
    error: String,
    #[cfg(windows)]
    target: SelectionPath,
    #[cfg(windows)]
    import: Option<Job<(PathBuf, windows::Receipt)>>,
    #[cfg(windows)]
    texts: windows::TextReview,
    #[cfg(windows)]
    progress: excel::Progress,
    #[cfg(windows)]
    completed: Option<windows::Receipt>,
    #[cfg(windows)]
    verifying: Option<Job<(Report, Files)>>,
}
impl Review {
    pub fn working(&self) -> bool {
        #[cfg(windows)]
        if self.import.is_some() || self.texts.job.is_some() || self.verifying.is_some() {
            return true;
        }
        self.checking.is_some() || self.second.job.is_some()
    }
    #[cfg(windows)]
    pub(super) fn used_original(&self) -> Option<PathBuf> {
        self.texts.ready.as_ref().map(|o| o.file.clone())
    }
    #[cfg(windows)]
    pub(super) fn saved_check(&mut self, ui: &Ui) -> Option<ImportCheck> {
        match poll(ui, &mut self.verifying)? {
            Ok((report, files)) => {
                let mut check = ImportCheck {
                    stamp: report.template_sha256.clone(),
                    phase: filename(&files.export),
                    file: filename(&files.imported),
                    ..Default::default()
                };
                check.show_report(Arc::new(report), Some(files));
                Some(check)
            }
            Err(error) => {
                self.error = error;
                ui.ctx().request_repaint();
                None
            }
        }
    }
    pub fn page(&self) -> usize {
        if self.second.active {
            return self.second.page();
        }
        #[cfg(windows)]
        if self.completed.is_some() {
            return if self.verifying.is_some() { 46 } else { 45 };
        }
        41 + usize::from(self.result.is_some())
    }
    pub fn back(&mut self) -> bool {
        if self.working() {
            return true;
        }
        if self.second.active {
            self.second = Default::default();
            return true;
        }
        if self.result.is_none() && self.error.is_empty() {
            return false;
        }
        *self = Self::default();
        true
    }
    #[cfg(all(target_os = "linux", not(feature = "native")))]
    pub fn snapshot(&self) -> anyhow::Result<&route::Inspection> {
        self.result
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("XLSX · {}", self.error))
    }
    #[cfg(all(target_os = "linux", not(feature = "native")))]
    pub fn second_result(&self) -> anyhow::Result<Option<&kh::exchange::reexport::Report>> {
        if self.second.active {
            return self.second.report().map(Some);
        }
        Ok(None)
    }
    pub fn start(&mut self, ui: &Ui, t: Arc<Template>, file: &SelectionPath) {
        if self.working() {
            return;
        }
        let Some(path) = value(file) else { return };
        let queued = self.queued.take();
        *self = Self {
            queued,
            ..Default::default()
        };
        match work(move || {
            validate(&path, "xlsx", "XLSX")?;
            route::check(&t, &path)
        }) {
            Ok(j) => self.checking = Some(j),
            Err(e) => self.error = e,
        }
        ui.ctx().request_repaint();
    }
    pub fn panel(&self, ui: &mut Ui, l: Lang, file: &SelectionPath) {
        if self.second.panel(ui, l, file) {
            return;
        }
        if let Some(r) = &self.result {
            text(ui, &r.project);
            pair(ui, l.t("Export", "Esportazione"), r.layout.label(l));
            pair(ui, l.t("Direkt aus XLSX", "Da XLSX"), r.direct.to_string());
            pair(
                ui,
                l.t("Bauteiltypen", "Tipi di struttura"),
                r.decoded.to_string(),
            );
            tag(ui, "SHA-256");
            ui.label(
                egui::RichText::new(format!(
                    "{}…{}",
                    &r.export_sha256[..12],
                    &r.export_sha256[52..]
                ))
                .font(font(13.))
                .color(INK),
            )
            .on_hover_text(&r.export_sha256);
        }
        if let Some(p) = value(file) {
            heading(ui, l.t("Quelle", "Origine"));
            ui.label(egui::RichText::new(filename(&p)).font(font(13.)).color(INK))
                .on_hover_text(p.display().to_string());
        }
        #[cfg(windows)]
        if self.completed.is_some() {
            heading(ui, l.t("Nach dem Import", "Dopo l’importazione"));
            text(ui, l.t(
                "Das Zielprojekt in Excel prüfen und am selben Ort speichern. Anschließend den gespeicherten Stand vergleichen.",
                "Controllare il progetto in Excel e salvarlo nello stesso percorso. Poi confrontare la versione salvata.",
            ));
            return;
        }
        text(ui,l.t("Eine XLSX enthält Eingaben. Nur der Vergleich mit dem ursprünglichen Projekt zeigt, was beim Export fehlt.",
            "Un file XLSX contiene dati di ingresso. Solo il confronto con l’originale mostra cosa manca nell’esportazione."));
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        t: Arc<Template>,
        file: &mut SelectionPath,
        compact: bool,
    ) -> Option<PathBuf> {
        if let Some(v) = poll(ui, &mut self.checking) {
            match v {
                Ok(r) => {
                    self.result = Some(r);
                    if let Some(file) = self.queued.take() {
                        self.second.prepare(file);
                    }
                }
                Err(e) => {
                    self.queued = None;
                    self.error = e;
                }
            }
            ui.ctx().request_repaint();
        }
        if self.checking.is_some() {
            heading(
                ui,
                l.t("Importweg wird geprüft", "Verifica importazione in corso"),
            );
            return None;
        }
        let Some(r) = self.result.as_ref() else {
            if !compact {
                heading(
                    ui,
                    l.t("Importweg für eine XLSX", "Importazione di un file XLSX"),
                );
            }
            if choose(
                ui,
                file,
                "xlsx",
                l.t("Export · XLSX", "Esportazione · XLSX"),
                t.path.parent().and_then(Path::parent),
            ) {
                self.error.clear();
            }
            if !self.error.is_empty() {
                note(ui, &self.error, true);
            }
            text(ui,l.t("Aus Excel und aus dem Launcher entstehen unterschiedliche Dateien. Die Prüfung liest den Export lokal, ohne Excel zu starten.",
                "Excel e il launcher generano file diversi. La verifica legge il file in locale senza avviare Excel."));
            if value(file).is_some()
                && action(
                    ui,
                    "kh-source-check",
                    l.t("XLSX prüfen", "Verifica XLSX"),
                    "FileSpreadsheet",
                    true,
                )
            {
                self.start(ui, t, file);
            }
            return None;
        };
        let path = value(file)?;
        #[cfg(windows)]
        if let Some(result) = poll(ui, &mut self.import) {
            match result {
                Ok((dest, receipt)) => {
                    self.completed = Some(receipt);
                    ui.ctx().request_repaint();
                    return Some(dest);
                }
                Err(e) => self.error = e,
            }
        }
        #[cfg(windows)]
        if self.verifying.is_some() {
            heading(
                ui,
                l.t(
                    "Gespeicherten Import prüfen",
                    "Verifica importazione salvata",
                ),
            );
            text(ui, &r.project);
            text(
                ui,
                l.t(
                    "KIONOV vergleicht Original, Export und gespeichertes Zielprojekt.",
                    "KIONOV confronta originale, esportazione e progetto di destinazione salvato.",
                ),
            );
            return None;
        }
        #[cfg(windows)]
        if self.import.is_some() {
            self.progress.show(ui, l, &filename(&path));
            text(ui, &path.display().to_string());
            return None;
        }
        if self.second.active {
            self.second.show(ui, l, t, &path, r);
            return None;
        }
        #[cfg(windows)]
        let completed = self.completed.is_some();
        #[cfg(not(windows))]
        let completed = false;
        heading(
            ui,
            if completed {
                l.t(
                    "IMPORTA in Excel abgeschlossen",
                    "IMPORTA in Excel completato",
                )
            } else if r.excel_import {
                l.t("Importweg über Excel", "Importazione da Excel")
            } else {
                l.t("Neuer Excel-Export nötig", "Esportare di nuovo da Excel")
            },
        );
        text(ui, &r.project);
        #[cfg(windows)]
        if let Some(receipt) = &self.completed {
            if let Some(target) = &self.target {
                pair(
                    ui,
                    l.t("Zielprojekt", "Progetto di destinazione"),
                    filename(target),
                );
            }
            receipt.show(ui, l, self.texts.ready.as_ref());
            if !self.error.is_empty() {
                note(ui, &self.error, true);
            }
            if let (Some(original), Some(target)) = (&self.texts.ready, &self.target)
                && action(
                    ui,
                    "kh-check-saved-import",
                    l.t(
                        "Gespeicherten Import prüfen",
                        "Verifica importazione salvata",
                    ),
                    "FileSpreadsheet",
                    true,
                )
            {
                let files = Files {
                    original: original.file.clone(),
                    export: path.clone(),
                    imported: target.clone(),
                };
                let original = original.plan.original_sha256.clone();
                let export = r.export_sha256.clone();
                let template = t.clone();
                self.error.clear();
                match work(move || windows::check_saved(&template, files, &original, &export, l)) {
                    Ok(job) => self.verifying = Some(job),
                    Err(e) => self.error = e,
                }
                ui.ctx().request_repaint();
                return None;
            }
        }
        pair(ui, l.t("Dateiformat", "Formato"), r.layout.label(l));
        if !completed {
            note(ui, r.guide(l), !r.excel_import);
        }
        let missing = l.t("fehlt", "assente");
        pair(
            ui,
            l.t("Kostenfelder in der XLSX", "Campi di costo nel file XLSX"),
            r.costs.to_string(),
        );
        pair(
            ui,
            l.t("Marktzins · D22", "Tasso di mercato · D22"),
            r.market_rate
                .map(|v| {
                    format!(
                        "{} %",
                        super::super::value(&Some(Input::Number(v * 100.)), l)
                    )
                })
                .unwrap_or_else(|| missing.to_owned()),
        );
        pair(
            ui,
            l.t("Bebaute Fläche für PV · J40", "Superficie coperta FV · J40"),
            r.solar_area
                .map(|v| format!("{} m²", super::super::value(&Some(Input::Number(v)), l)))
                .unwrap_or_else(|| missing.to_owned()),
        );
        pair(
            ui,
            l.t("Öffentliche Nutzung · J6", "Uso pubblico · J6"),
            match r.public_use {
                Some(true) => l.t("Ja", "Sì"),
                Some(false) => l.t("Nein", "No"),
                None => missing,
            },
        );
        ui.label(
            egui::RichText::new(filename(&path))
                .font(font(13.))
                .color(DIM),
        )
        .on_hover_text(path.display().to_string());
        if !completed && !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        if r.excel_import
            && !self.working()
            && row(
                ui,
                "kh-source-second",
                "FileSpreadsheet",
                l.t(
                    "Zwei Excel-Exporte vergleichen",
                    "Confronta due esportazioni Excel",
                ),
            )
        {
            self.second.active = true;
            ui.ctx().request_repaint();
            return None;
        }
        #[cfg(windows)]
        if r.excel_import {
            if !completed {
                if !ui
                    .push_id("kh-import-texts", |ui| self.texts.show(ui, l, &t, &path, r))
                    .inner
                {
                    return None;
                }
                let folder = t
                    .path
                    .parent()
                    .and_then(Path::parent)
                    .map(|p| p.join("project"));
                if choose(
                    ui,
                    &mut self.target,
                    "xlsm",
                    l.t(
                        "Offenes leeres Projekt · XLSM",
                        "Progetto vuoto aperto · XLSM",
                    ),
                    folder.as_deref(),
                ) {
                    self.error.clear();
                }
                if let Some(target) = value(&self.target) {
                    note(ui,l.t("IMPORTA befüllt die geöffnete Mappe. Im Excel-Dialog genau die oben geprüfte XLSX wählen. Die App speichert das Projekt nicht.",
                        "IMPORTA compila la cartella aperta. Nella finestra di Excel scegliere il file XLSX verificato sopra. L’app non salva il progetto."),false);
                    if action(
                        ui,
                        "kh-importa",
                        if self.texts.ready.is_some() {
                            l.t(
                                "IMPORTA mit Originalabgleich",
                                "IMPORTA con confronto originale",
                            )
                        } else {
                            l.t("IMPORTA in Excel starten", "Avvia IMPORTA in Excel")
                        },
                        "FileSpreadsheet",
                        true,
                    ) {
                        let pin = r.export_sha256.clone();
                        self.progress = Default::default();
                        let progress = self.progress.clone();
                        self.error.clear();
                        let original = self.texts.ready.clone();
                        match work(move || {
                            let receipt = windows::run(
                                &t,
                                &path,
                                &pin,
                                &target,
                                original.as_ref(),
                                progress,
                            )?;
                            Ok((target, receipt))
                        }) {
                            Ok(job) => self.import = Some(job),
                            Err(e) => self.error = e,
                        }
                        ui.ctx().request_repaint();
                    }
                }
            }
        }
        #[cfg(not(windows))]
        if r.excel_import {
            text(ui,l.t("IMPORTA benötigt Excel unter Windows. Hier können Sie die XLSX mit der Begleitdatei nachrechnen und mit dem importierten Projekt vergleichen.",
                "IMPORTA richiede Excel per Windows. Qui è possibile ricalcolare il file XLSX con il file integrativo e confrontarlo con il progetto importato."));
        }
        for (addr, err) in &r.errors {
            text(
                ui,
                &format!(
                    "{}  ·  {addr}  ·  {err}",
                    l.t("Fehlerwert im Export", "Errore nel file esportato")
                ),
            );
        }
        if row(
            ui,
            "kh-source-reset",
            "Folder",
            l.t("Andere XLSX prüfen", "Verifica un altro XLSX"),
        ) {
            self.back();
            ui.ctx().request_repaint();
        }
        None
    }
}
