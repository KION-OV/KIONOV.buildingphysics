//! Examine two exports of one project without an active Excel connection.
use super::*;
use kh::exchange::{companion::count, reexport};

#[derive(Default)]
pub(super) struct Second {
    pub active: bool,
    queued: bool,
    pub job: Option<Job<(reexport::Report, PathBuf)>>,
    file: SelectionPath,
    result: Option<(reexport::Report, PathBuf)>,
    error: String,
}

impl Second {
    pub fn prepare(&mut self, path: PathBuf) {
        self.active = true;
        self.queued = true;
        set(&mut self.file, path);
    }
    #[cfg(all(target_os = "linux", not(feature = "native")))]
    pub fn report(&self) -> anyhow::Result<&reexport::Report> {
        self.result
            .as_ref()
            .map(|p| &p.0)
            .ok_or_else(|| anyhow::anyhow!("XLSX · {}", self.error))
    }
    pub fn page(&self) -> usize {
        43 + usize::from(self.result.is_some())
    }

    pub(super) fn panel(&self, ui: &mut Ui, l: Lang, first: &SelectionPath) -> bool {
        let Some((r, _)) = &self.result else {
            return false;
        };
        text(ui, &r.first.project);
        pair(ui, l.t("Export", "Esportazione"), r.first.layout.label(l));
        for (name, p, source) in [
            ("XLSX 1", first, &r.first),
            ("XLSX 2", &self.file, &r.second),
        ] {
            heading(ui, name);
            if let Some(path) = value(p) {
                ui.label(
                    egui::RichText::new(filename(&path))
                        .font(font(13.))
                        .color(INK),
                )
                .on_hover_text(path.display().to_string());
            }
            pair(ui, l.t("Direkt aus XLSX", "Da XLSX"), count(source.direct));
            pair(
                ui,
                l.t("Davon Kostenfelder", "Di cui campi di costo"),
                count(source.costs),
            );
            let sha = &source.export_sha256;
            ui.label(
                egui::RichText::new(format!("SHA-256 · {}…{}", &sha[..12], &sha[52..]))
                    .font(font(13.))
                    .color(DIM),
            )
            .on_hover_text(sha);
        }
        text(ui, l.t("Die Reihenfolge entspricht der Auswahl. Die vollständigen Prüfsummen stehen im PDF.",
            "L’ordine corrisponde alla selezione. Le impronte complete sono riportate nel PDF."));
        true
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        t: Arc<Template>,
        first: &Path,
        expected: &route::Inspection,
    ) {
        if let Some(result) = poll(ui, &mut self.job) {
            match result {
                Ok(r) => self.result = Some(r),
                Err(e) => self.error = e,
            }
            ui.ctx().request_repaint();
        }
        heading(ui, l.t("Zwei Excel-Exporte", "Due esportazioni Excel"));
        text(ui, &expected.project);
        if self.job.is_some() {
            text(
                ui,
                l.t(
                    "Werte und Datentypen werden verglichen …",
                    "Confronto dei valori e dei tipi di dati in corso …",
                ),
            );
            return;
        }
        if let Some((r, dir)) = &self.result {
            note(ui, &r.summary(l), r.other() > 0);
            if row(
                ui,
                "second-report",
                "FileText",
                l.t("Prüfbericht als PDF öffnen", "Apri rapporto PDF"),
            ) {
                let pdf = dir.join("Exportvergleich.pdf");
                self.error = if !matches!(
                    store::read(&pdf, 16), Ok(data) if store::hash(&data) == r.pdf_sha256
                ) {
                    l.t(
                        "PDF fehlt oder wurde geändert. Die Exporte erneut vergleichen.",
                        "PDF mancante o modificato. Ripetere il confronto.",
                    )
                    .into()
                } else if Command::new(if cfg!(windows) {
                    "explorer.exe"
                } else {
                    "xdg-open"
                })
                .arg(&pdf)
                .spawn()
                .is_err()
                {
                    format!(
                        "{} · {}",
                        l.t(
                            "PDF im Ergebnisordner öffnen",
                            "Aprire il PDF dalla cartella dei risultati"
                        ),
                        pdf.display()
                    )
                } else {
                    String::new()
                };
            }
            if !self.error.is_empty() {
                note(ui, &self.error, true);
            }
            pair(
                ui,
                l.t("Geänderte Eingaben", "Dati modificati"),
                count(r.direct_changes),
            );
            pair(
                ui,
                l.t("Davon Kostenfelder", "Di cui campi di costo"),
                count(r.cost_changes),
            );
            for (addr, err) in &r.first.errors {
                if r.second.errors.get(addr) == Some(err) {
                    text(
                        ui,
                        &format!(
                            "{} · {addr} · {err}",
                            l.t("Fehler in beiden Dateien", "Errore in entrambi i file")
                        ),
                    );
                }
            }
            for d in r
                .differences
                .iter()
                .filter(|v| !v.time)
                .chain(r.differences.iter().filter(|v| v.time))
                .take(8)
            {
                let label = if let Some(source) = &d.xlsm {
                    format!("{} · {source}", d.xlsx)
                } else {
                    format!("{} · {}", d.xlsx, d.category(l))
                };
                heading(ui, &label);
                if d.time {
                    ui.label(
                        egui::RichText::new(format!(
                            "{}  →  {}",
                            d.first.clock(l),
                            d.second.clock(l)
                        ))
                        .font(font(13.))
                        .color(DIM),
                    )
                    .on_hover_text(format!("{}  →  {}", d.first.text, d.second.text));
                } else {
                    text(ui, &format!("1   {}", d.first.label(l)));
                    text(ui, &format!("2   {}", d.second.label(l)));
                }
            }
            if r.differences.len() > 8 {
                text(
                    ui,
                    l.t(
                        "Alle Änderungen stehen in Unterschiede.csv.",
                        "Tutte le modifiche sono elencate in Unterschiede.csv.",
                    ),
                );
            }
            text(ui, r.scope(l));
            if row(
                ui,
                "second-dir",
                "Folder",
                l.t("Ergebnisordner öffnen", "Apri cartella dei risultati"),
            ) {
                open_dir(dir)
            }
            if row(
                ui,
                "second-reset",
                "FileSpreadsheet",
                l.t(
                    "Anderen Export vergleichen",
                    "Confronta un’altra esportazione",
                ),
            ) {
                *self = Self {
                    active: true,
                    ..Default::default()
                };
                ui.ctx().request_repaint();
                return;
            }
        } else {
            text(ui,l.t("Nach IMPORTA in Excel nochmals mit ESPORTA exportieren. Die zweite XLSX desselben Projekts auswählen.",
                "Dopo IMPORTA in Excel usare di nuovo ESPORTA. Selezionare il secondo XLSX dello stesso progetto."));
            pair(ui, l.t("Erste XLSX", "Primo XLSX"), filename(first));
            if choose(
                ui,
                &mut self.file,
                "xlsx",
                l.t("Zweite XLSX", "Secondo XLSX"),
                first.parent(),
            ) {
                self.error.clear();
            }
            if !self.error.is_empty() {
                note(ui, &self.error, true);
            }
            if let Some(second) = value(&self.file)
                && (std::mem::take(&mut self.queued)
                    || action(
                        ui,
                        "second-go",
                        l.t("Alle Zellen vergleichen", "Confronta tutte le celle"),
                        "FileSpreadsheet",
                        true,
                    ))
            {
                let first = first.to_path_buf();
                let hash = expected.export_sha256.clone();
                self.error.clear();
                match work(move || {
                    validate(&first, "xlsx", "XLSX 1")?;
                    validate(&second, "xlsx", "XLSX 2")?;
                    let dir = store::local()
                        .join("KlimaHaus")
                        .join(format!("Excel-Exporte-{}", store::unique()));
                    let r = reexport::check(&t, &first, &second, Some(&hash), &dir, l)?;
                    Ok((r, dir))
                }) {
                    Ok(job) => self.job = Some(job),
                    Err(e) => self.error = e,
                }
                ui.ctx().request_repaint();
                return;
            }
        }
        if row(
            ui,
            "second-back",
            "Undo",
            l.t("Zurück zum Importweg", "Torna all’importazione"),
        ) {
            *self = Self::default();
            ui.ctx().request_repaint();
        }
    }
}
