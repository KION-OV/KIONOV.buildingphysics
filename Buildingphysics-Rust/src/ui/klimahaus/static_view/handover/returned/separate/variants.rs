//! Detached A/B check. The underlying single check keeps its files and
//! scroll position. Neither view changes the study or attaches evidence.
use super::*;
use imported::variants::{Comparison, Effect};
mod details;

#[derive(Default)]
struct Picker {
    original: SelectionPath,
    export: SelectionPath,
    returned: SelectionPath,
}

impl From<Files> for Picker {
    fn from(f: Files) -> Self {
        let mut picker = Self::default();
        set(&mut picker.original, f.original);
        set(&mut picker.export, f.export);
        set(&mut picker.returned, f.imported);
        picker
    }
}

impl Picker {
    fn read(&self, source: Option<&Self>) -> Option<Files> {
        let from = source.unwrap_or(self);
        Some(Files {
            original: value(&from.original)?,
            export: value(&from.export)?,
            imported: value(&self.returned)?,
        })
    }

    fn show(&mut self, ui: &mut Ui, l: Lang, t: &Template, only_return: bool) -> bool {
        let base = t.path.parent().and_then(Path::parent);
        let dir = base.map(|p| p.join("project"));
        let mut changed = false;
        if !only_return {
            changed |= ui
                .push_id("original", |ui| {
                    choose(
                        ui,
                        &mut self.original,
                        "xlsm",
                        l.t("Original · XLSM", "Originale · XLSM"),
                        dir.as_deref(),
                    )
                })
                .inner;
            changed |= choose(
                ui,
                &mut self.export,
                "xlsx",
                l.t("Export · XLSX", "Esportazione · XLSX"),
                base,
            );
        }
        changed |= ui
            .push_id("import", |ui| {
                choose(
                    ui,
                    &mut self.returned,
                    "xlsm",
                    l.t("Import · XLSM", "Importazione · XLSM"),
                    dir.as_deref(),
                )
            })
            .inner;
        changed
    }
}

#[derive(Default)]
pub(super) struct Review {
    pub active: bool,
    picks: [Picker; 2],
    same: bool,
    side: usize,
    job: Option<Job<Comparison>>,
    result: Option<Arc<Comparison>>,
    detail: Option<Box<ImportCheck>>,
    save: Option<Job<PathBuf>>,
    output: Option<PathBuf>,
    error: String,
    tab: usize,
    selection: Selection,
    inputs: Selection,
}

impl Review {
    pub fn open(&mut self, a: Files, b: Option<Files>) {
        self.active = true;
        self.side = 1;
        self.error.clear();
        if let Some(b) = b {
            self.same = a.original == b.original && a.export == b.export;
            self.picks[1] = b.into();
        }
        self.picks[0] = a.into();
    }

    pub fn page(&self) -> usize {
        if let Some(check) = self.detail.as_ref() {
            let child = if check.copy.open {
                1
            } else if check.measurement.open {
                2
            } else {
                0
            };
            170 + 3 * usize::from(check.pair_tag == Some("B")) + child
        } else if self.result.is_some() {
            162 + self.tab
        } else {
            160 + self.side
        }
    }

    pub fn working(&self) -> bool {
        self.job.is_some()
            || self.save.is_some()
            || self.detail.as_ref().is_some_and(|v| v.working())
    }

    pub fn back(&mut self) -> bool {
        if !self.active {
            return false;
        }
        if self.working() {
            return true;
        }
        if let Some(detail) = self.detail.as_mut() {
            detail.cancel();
            if detail.report.is_none() {
                self.detail = None;
            }
            return true;
        }
        self.error.clear();
        self.output = None;
        self.selection = Selection::default();
        self.inputs = Selection::default();
        self.tab = 0;
        if self.result.take().is_none() {
            self.active = false;
        }
        true
    }

    fn start(&mut self, t: Arc<Template>, l: Lang) {
        let (Some(a), Some(b)) = self.files() else {
            self.error = l
                .t(
                    "Dateien für A und B auswählen.",
                    "Selezionare i file di A e B.",
                )
                .into();
            return;
        };
        self.error.clear();
        match work(move || Comparison::read(&t, a, b)) {
            Ok(j) => self.job = Some(j),
            Err(e) => self.error = e,
        }
    }

    fn files(&self) -> (Option<Files>, Option<Files>) {
        (
            self.picks[0].read(None),
            self.picks[1].read(self.same.then_some(&self.picks[0])),
        )
    }

    fn picker(&mut self, ui: &mut Ui, l: Lang, t: Arc<Template>, compact: bool) {
        if row(
            ui,
            "one-import",
            "FileSpreadsheet",
            l.t("Zurück zur Einzelprüfung", "Torna alla verifica singola"),
        ) {
            self.back();
            ui.ctx().request_repaint();
            return;
        }
        if !compact {
            heading(
                ui,
                l.t(
                    "Zwei Rückimporte vergleichen",
                    "Confronta due reimportazioni",
                ),
            );
            text(ui,l.t("Jeder Import wird mit seinem eigenen Original geprüft. Für zwei Varianten zuerst A, dann B wählen.",
                "Ogni importazione viene verificata con il proprio originale. Per due varianti scegliere prima A, poi B."));
        }
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.), egui::Sense::hover());
        if let Some(index) = tabs(
            ui,
            rect,
            "sources-ab",
            &[l.t("Dateien A", "File A"), l.t("Dateien B", "File B")],
            self.side,
        ) {
            self.side = index;
        }
        let b = self.side == 1;
        if b && ui
            .checkbox(
                &mut self.same,
                l.t(
                    "Original und XLSX von A verwenden",
                    "Usa originale e XLSX di A",
                ),
            )
            .changed()
        {
            self.error.clear();
        }
        if ui
            .push_id(("pair-input", self.side), |ui| {
                self.picks[self.side].show(ui, l, &t, b && self.same)
            })
            .inner
        {
            self.error.clear();
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true)
        }
        match self.files() {
            (Some(_), Some(_)) => {
                if action(
                    ui,
                    "run-ab",
                    l.t("Rückimporte vergleichen", "Confronta reimportazioni"),
                    "FileSpreadsheet",
                    true,
                ) {
                    self.start(t, l);
                    ui.ctx().request_repaint();
                }
            }
            (None, _) if b => {
                if row(
                    ui,
                    "to-a",
                    "Folder",
                    l.t("Dateien A ergänzen", "Completa i file A"),
                ) {
                    self.side = 0
                }
            }
            (Some(_), None) if !b => {
                if row(
                    ui,
                    "to-b",
                    "Folder",
                    l.t("Dateien B auswählen", "Seleziona i file B"),
                ) {
                    self.side = 1
                }
            }
            _ if !compact => text(
                ui,
                l.t(
                    "Alle Dateien werden nur gelesen.",
                    "I file vengono aperti in sola lettura.",
                ),
            ),
            _ => {}
        }
    }

    pub fn panel(&self, ui: &mut Ui, l: Lang) {
        if let Some(c) = &self.result {
            for (tag, s) in c.sides() {
                heading(ui, &format!("{tag}   ·   {}", s.report.project));
                pair(ui, l.t("Export", "Esportazione"), s.report.layout.label(l));
                pair(
                    ui,
                    l.t("Eingaben geändert", "Dati modificati"),
                    s.audit().changed.to_string(),
                );
                pair(
                    ui,
                    l.t("Kennwerte abweichend", "Risultati diversi"),
                    s.audit().different.to_string(),
                );
                note(
                    ui,
                    &s.audit().weather_summary(l),
                    !s.audit().station_confirmed(),
                );
                if let Some(costs) = &s.audit().costs {
                    pair(
                        ui,
                        l.t("Kostenfelder fehlen", "Dati di costo mancanti"),
                        format!("{} / {}", costs.missing_in_import, costs.original),
                    );
                }
            }
            heading(ui, l.t("Gleiche Kostenansätze", "Ipotesi di costo uguali"));
            let count = |imported| {
                c.basis
                    .parameters
                    .iter()
                    .filter(|p| {
                        let (a, b) = if imported {
                            (p.a.imported, p.b.imported)
                        } else {
                            (p.a.original, p.b.original)
                        };
                        a.is_some() && a == b
                    })
                    .count()
            };
            for (name, imported) in [
                (l.t("Originale", "Originali"), false),
                (l.t("Importe", "Importazioni"), true),
            ] {
                pair(
                    ui,
                    name,
                    format!("{} / {}", count(imported), c.basis.parameters.len()),
                );
            }
            text(ui,l.t("Verglichen werden Zeitraum, Zinssätze und Preise. Fehlende Angaben zählen als offen.",
                "Si confrontano periodo, tassi e prezzi. Le ipotesi mancanti restano da verificare."));
        } else {
            let (a, b) = self.files();
            for (label, f) in [
                (l.t("Dateien A", "File A"), a),
                (l.t("Dateien B", "File B"), b),
            ] {
                heading(ui, label);
                if let Some(f) = f {
                    for p in [f.original, f.export, f.imported] {
                        ui.label(egui::RichText::new(filename(&p)).font(font(13.)).color(DIM))
                            .on_hover_text(p.display().to_string());
                    }
                } else {
                    text(ui, l.t("Auswahl unvollständig", "Selezione incompleta"));
                }
            }
        }
        text(
            ui,
            l.t(
                "Die offene Studie und ihre Belege bleiben unverändert.",
                "Lo studio aperto e i suoi documenti rimangono invariati.",
            ),
        );
    }

    pub fn show(&mut self, ui: &mut Ui, l: Lang, t: Arc<Template>, queued: bool) {
        let compact = ui.ctx().screen_rect().height() < 630. || ui.available_height() < 280.;
        if compact {
            ui.spacing_mut().item_spacing.y = 3.;
        }
        if queued {
            self.start(t.clone(), l);
        }
        if let Some(result) = poll(ui, &mut self.job) {
            match result {
                Ok(c) => self.result = Some(Arc::new(c)),
                Err(e) => self.error = e,
            }
            ui.ctx().request_repaint();
        }
        if let Some(result) = poll(ui, &mut self.save) {
            match result {
                Ok(p) => self.output = Some(p),
                Err(e) => self.error = e,
            }
            ui.ctx().request_repaint();
        }
        if self.working() {
            heading(
                ui,
                if self.job.is_some() {
                    l.t(
                        "Originale und Importe werden nachgerechnet",
                        "Ricalcolo di originali e importazioni",
                    )
                } else {
                    l.t("Berichte werden gespeichert", "Salvataggio delle relazioni")
                },
            );
            text(
                ui,
                l.t(
                    "KIONOV liest die Dateien lokal. Die Arbeitsmappen bleiben unverändert.",
                    "KIONOV legge i file in locale senza modificare le cartelle di lavoro.",
                ),
            );
            return;
        }
        let Some(c) = self.result.clone() else {
            return self.picker(ui, l, t, compact);
        };
        if let Some(check) = self.detail.as_mut() {
            check.prepare(ui, l, &t.sha256, None, &t);
            if check.report.is_none() {
                self.detail = None;
                ui.ctx().request_repaint();
            }
            return;
        }
        let (change, save) = ui.columns(2, |cols| {
            let back = row(
                &mut cols[0],
                "edit-ab",
                "Folder",
                l.t("Dateien ändern", "Modifica file"),
            );
            let write = if self.output.is_some() {
                row(
                    &mut cols[1],
                    "folder-ab",
                    "FolderOpen",
                    l.t("Ordner öffnen", "Apri cartella"),
                )
            } else {
                row(
                    &mut cols[1],
                    "save-ab",
                    "FileSpreadsheet",
                    l.t("Bericht speichern", "Salva relazione"),
                )
            };
            (back, write)
        });
        if change {
            self.back();
            ui.ctx().request_repaint();
            return;
        }
        if save {
            if let Some(dir) = &self.output {
                open_dir(dir);
            } else {
                self.error.clear();
                let report = c.clone();
                match work(move || {
                    let out = store::local()
                        .join("KlimaHaus")
                        .join(format!("Rueckimporte-{}", store::unique()));
                    report.write(&t, &out, l)?;
                    Ok(out)
                }) {
                    Ok(j) => self.save = Some(j),
                    Err(e) => self.error = e,
                }
            }
            ui.ctx().request_repaint();
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true)
        }
        self.details(ui, l, &c, compact);
    }

    #[cfg(all(target_os = "linux", not(feature = "native")))]
    pub fn check_frame(&self, visible: impl Fn(&str) -> bool) -> anyhow::Result<()> {
        let c = self
            .result
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("A/B · {}", self.error))?;
        anyhow::ensure!(
            [Lang::De, Lang::It]
                .into_iter()
                .any(|l| visible(c.headline(l))),
            "A/B · Ansicht / Vista"
        );
        println!(
            "BP-TWO-RETURNS-SCREEN {} {} {} {}",
            c.a.report.import_sha256,
            c.b.report.import_sha256,
            c.a.audit().different,
            c.b.audit().different
        );
        Ok(())
    }
}
