//! Explicit review of a proposed repair. Keep the report, paths and
//! verification result scoped to this comparison, never to the study.
use super::*;
use imported::reconcile::{self, Action, Files, Plan, Proof};

#[derive(Default)]
pub(super) struct View {
    pub open: bool,
    input: Option<(Files, Plan)>,
    blocked: Option<String>,
    job: Option<Job<Proof>>,
    result: Option<Proof>,
    folder: Option<PathBuf>,
    exported: Option<PathBuf>,
    error: String,
    selection: Selection,
    #[cfg(not(windows))]
    path: String,
}
fn changes(ui: &mut Ui, p: &Plan, l: Lang) {
    if p.entries.iter().any(|e| e.action == Action::EmptyText) {
        note(ui,l.t("Ein leeres Feld kann in einer Formel als 0 erscheinen. Die Prüfkopie stellt den leeren Text aus dem Original wieder her.",
            "Un campo vuoto può comparire come 0 nelle formule. La copia di verifica ripristina il testo vuoto dell’originale."),false);
    }
    let e85 = p.entries.iter().any(|e| e.action == Action::Auxiliary);
    let ground = p.entries.iter().any(|e| e.action == Action::Ground);
    if e85 || ground {
        if e85 {
            pair(
                ui,
                l.t("Hilfsenergie · E85", "Energia ausiliaria · E85"),
                l.t("3 → leer", "3 → vuoto"),
            )
        }
        if ground {
            pair(
                ui,
                l.t("Erdreich · G19 bis M20", "Terreno · da G19 a M20"),
                l.t("14 × #N/A → leer", "14 × #N/A → vuoto"),
            )
        }
    }
    if p.entries.iter().any(|e| e.action == Action::ClearPower) {
        pair(
            ui,
            l.t(
                "Direktstrom · L197 und J198",
                "Riscaldamento elettrico · L197 e J198",
            ),
            l.t("leer / Nein → Nein / leer", "vuoto / No → No / vuoto"),
        );
    }
}
impl View {
    pub fn from_report(r: &Report, files: Option<Files>) -> Self {
        let mut v = Self::default();
        if let Some(paths) = files
            && r.roundtrip.as_ref().is_some_and(|a| a.changed > 0)
        {
            match reconcile::prepare(r) {
                Ok(p) => v.input = Some((paths, p)),
                Err(e) => v.blocked = Some(format!("{e:#}")),
            }
        }
        v
    }
    pub fn working(&self) -> bool {
        self.job.is_some()
    }
    pub fn offer(&mut self, ui: &mut Ui, l: Lang) -> bool {
        if self.input.is_none() {
            if let Some(reason) = &self.blocked {
                text(
                    ui,
                    &format!(
                        "{} · {reason}",
                        l.t("Prüfkopie gesperrt", "Copia di verifica non disponibile")
                    ),
                );
            }
            return false;
        }
        let title = if self.result.is_some() {
            l.t(
                "Ergebnis der Prüfkopie",
                "Risultato della copia di verifica",
            )
        } else {
            l.t("Prüfkopie vorbereiten", "Prepara una copia di verifica")
        };
        if row(ui, "return-proposal", "FileSpreadsheet", title) {
            self.open = true;
            ui.ctx().request_repaint();
        }
        self.open
    }
    fn begin(&mut self, ui: &Ui, l: Lang, t: Arc<Template>, existing: Option<PathBuf>) {
        let Some((files, p)) = self.input.clone() else {
            return;
        };
        if self.working() {
            return;
        }
        let base = store::local().join("KlimaHaus");
        let dir = base.join(format!("Pruefkopie-{}", store::unique()));
        self.folder = Some(dir.clone());
        self.error.clear();
        self.result = None;
        match work(move || {
            std::fs::create_dir_all(&base)?;
            if let Some(copy) = existing {
                return reconcile::verify_copy(&t, &files, &p, &copy, &dir, l);
            }
            #[cfg(windows)]
            {
                reconcile::create_copy(&t, &files, &p, &dir, l)
            }
            #[cfg(not(windows))]
            {
                anyhow::bail!("Excel · Windows")
            }
        }) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = e,
        }
        ui.ctx().request_repaint();
    }
    pub(super) fn poll(&mut self, ui: &Ui) {
        if let Some(result) = poll(ui, &mut self.job) {
            match result {
                Ok(p) => self.result = Some(p),
                Err(e) => self.error = e,
            }
        }
    }
    fn location(&self, ui: &mut Ui, l: Lang) {
        if let Some(dir) = self.folder.as_ref().filter(|d| d.is_dir()) {
            if row(
                ui,
                "return-folder",
                "Folder",
                l.t("Prüfordner öffnen", "Apri cartella di verifica"),
            ) {
                open_dir(dir)
            }
            text(ui, &dir.display().to_string());
        }
    }
    pub(super) fn render(&mut self, ui: &mut Ui, l: Lang, t: &Arc<Template>) {
        if self.working() {
            heading(
                ui,
                l.t(
                    "Prüfkopie wird abgeglichen",
                    "Verifica della copia in corso",
                ),
            );
            text(
                ui,
                l.t(
                    "KIONOV prüft die Quellen, rechnet neu und vergleicht die gespeicherten Werte.",
                    "KIONOV verifica i file di origine, ricalcola e confronta i valori salvati.",
                ),
            );
            return;
        }
        if row(
            ui,
            "return-back",
            "FileSpreadsheet",
            l.t("Zurück zum Rückimport", "Torna alla reimportazione"),
        ) {
            self.open = false;
            ui.ctx().request_repaint();
            return;
        }
        let Some((files, p)) = &self.input else {
            return;
        };
        let compact = ui.ctx().screen_rect().height() < 630.;
        if compact {
            heading(
                ui,
                &format!(
                    "{} · {} · {}",
                    l.t("Prüfkopie", "Copia di verifica"),
                    p.project,
                    p.layout.label(l)
                ),
            );
        } else {
            heading(
                ui,
                l.t(
                    "Prüfkopie des Rückimports",
                    "Copia di verifica della reimportazione",
                ),
            );
            text(
                ui,
                &format!(
                    "{}   /   {} · {}   /   {}",
                    p.project,
                    p.version,
                    p.layout.label(l),
                    files
                        .imported
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                ),
            );
        }
        if let Some(proof) = &self.result {
            note(ui, &proof.summary(l), false);
            if compact {
                text(
                    ui,
                    l.t(
                        "Nur Datenvergleich. Makros deaktiviert lassen.",
                        "Solo confronto dati. Lasciare disattivate le macro.",
                    ),
                );
                self.location(ui, l);
            }
            text(
                ui,
                if proof.excel_build.is_some() {
                    l.t("Excel hat eine eigene Kopie gespeichert. KIONOV hat sie erneut eingelesen.",
                    "Excel ha salvato una copia separata. KIONOV l’ha riletta.")
                } else {
                    l.t("Die Werte der gewählten Datei stimmen überein. Die Herkunft der Kopie ist nicht belegt.",
                    "I valori del file scelto coincidono. La provenienza della copia non è documentata.")
                },
            );
            pair(
                ui,
                l.t("Geprüfte Formelwerte", "Valori delle formule verificati"),
                proof.cells_evaluated.to_string(),
            );
            pair(
                ui,
                l.t("Übereinstimmende Ergebnisse", "Risultati coincidenti"),
                proof.usable_results.to_string(),
            );
            pair(
                ui,
                l.t(
                    "Identische Fehler und leere Positionen",
                    "Errori identici e voci vuote",
                ),
                format!("{} / {}", proof.identical_errors, proof.empty_results),
            );
            pair(
                ui,
                l.t(
                    "XLSX · Unterschiede und Fehler",
                    "XLSX · Differenze ed errori",
                ),
                format!("{} / {}", proof.export_differences, proof.export_errors),
            );
            if let Some(check) = proof.excel_note(l) {
                text(ui, &check);
            }
            note(ui, &proof.binary_note(l), true);
            text(ui,l.t("Die XLSX bleibt unverändert. Keine Freigabe und keine Registrierung im Launcher.",
                "Il file XLSX rimane invariato. Nessuna approvazione o registrazione nel Launcher."));
            if !compact {
                self.location(ui, l);
            }
            text(ui, &format!("SHA-256 · {}", proof.copy_sha256));
            if row(
                ui,
                "repeat-copy",
                "FileSpreadsheet",
                l.t("Weitere Prüfkopie vergleichen", "Confronta un’altra copia"),
            ) {
                self.result = None;
                self.folder = None;
                #[cfg(not(windows))]
                self.path.clear();
                ui.ctx().request_repaint();
                return;
            }
        } else {
            if compact {
                text(ui, &p.summary(l));
            } else {
                note(ui, &p.summary(l), true);
                changes(ui, p, l);
            }
            if !self.error.is_empty() {
                note(ui, &self.error, true);
                self.location(ui, l);
            }
            #[cfg(windows)]
            {
                text(
                    ui,
                    if compact {
                        l.t(
                            "Excel ohne Makros. Quellen unverändert. Keine Registrierung.",
                            "Excel senza macro. Origini invariate. Nessuna registrazione.",
                        )
                    } else {
                        l.t("Excel läuft ohne Makros. Die drei Quelldateien bleiben unverändert. Die Kopie ist kein registriertes Launcher-Projekt.",
                    "Excel opera senza macro. I tre file di origine restano invariati. La copia non è un progetto registrato nel Launcher.")
                    },
                );
                if action(
                    ui,
                    "return-excel",
                    l.t(
                        "Prüfkopie in Excel erstellen",
                        "Crea copia di verifica in Excel",
                    ),
                    "FileSpreadsheet",
                    true,
                ) {
                    self.begin(ui, l, t.clone(), None);
                    return;
                }
                if row(
                    ui,
                    "return-verify",
                    "Folder",
                    l.t(
                        "Vorhandene Prüfkopie vergleichen",
                        "Confronta una copia esistente",
                    ),
                ) && let Some(file) = rfd::FileDialog::new()
                    .add_filter("ProCasaClima", &["xlsm"])
                    .pick_file()
                {
                    self.begin(ui, l, t.clone(), Some(file));
                    return;
                }
            }
            #[cfg(not(windows))]
            {
                text(ui,l.t("Die Kopie lässt sich mit Excel unter Windows erstellen. Hier können Sie eine vorhandene XLSM unabhängig nachrechnen.",
                    "La copia si crea in Excel su Windows. Qui è possibile ricalcolare un file XLSM esistente in modo indipendente."));
                field(
                    ui,
                    l.t("Pfad zur Prüfkopie", "Percorso della copia"),
                    &mut self.path,
                );
                if let Some(file) = super::direct::local(&self.path)
                    && action(
                        ui,
                        "return-verify",
                        l.t("Prüfkopie vergleichen", "Confronta la copia"),
                        "FileSpreadsheet",
                        true,
                    )
                {
                    self.begin(ui, l, t.clone(), Some(file));
                    return;
                }
            }
            if compact {
                text(
                    ui,
                    &format!(
                        "{} · {}",
                        p.version,
                        files
                            .imported
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                    ),
                );
                changes(ui, p, l);
            }
            if let Some(dir) = &self.exported {
                if row(
                    ui,
                    "return-plan-open",
                    "Folder",
                    l.t(
                        "Ordner mit Ergänzungsplan öffnen",
                        "Apri cartella del piano di integrazione",
                    ),
                ) {
                    open_dir(dir);
                }
            } else if row(
                ui,
                "return-plan",
                "FileSpreadsheet",
                l.t(
                    "Ergänzungsplan speichern · CSV und JSON",
                    "Salva piano di integrazione · CSV e JSON",
                ),
            ) {
                let base = store::local().join("KlimaHaus");
                let dir = base.join(format!("Ergaenzungen-{}", store::unique()));
                match std::fs::create_dir_all(&base)
                    .map_err(anyhow::Error::from)
                    .and_then(|_| p.export(&dir, l))
                {
                    Ok(()) => {
                        self.exported = Some(dir);
                        self.error.clear()
                    }
                    Err(err) => self.error = format!("{err:#}"),
                }
            }
        }
        heading(ui, l.t("Änderungen in der Kopie", "Modifiche nella copia"));
        self.selection
            .search(ui, l, ui.make_persistent_id("return-find"));
        let query = self.selection.filter.trim().to_lowercase();
        let list = p
            .entries
            .iter()
            .filter(|e| {
                e.xlsm.to_lowercase().contains(&query)
                    || e.xlsx
                        .as_ref()
                        .is_some_and(|s| s.to_lowercase().contains(&query))
                    || e.action.label(l).to_lowercase().contains(&query)
            })
            .collect::<Vec<_>>();
        let first = self.selection.first(ui, l, list.len());
        if list.is_empty() {
            text(
                ui,
                l.t("Keine passenden Eingaben.", "Nessun dato corrispondente."),
            );
        }
        for e in list.into_iter().skip(first).take(PAGE_SIZE) {
            tag(ui, e.action.label(l));
            text(ui, &e.xlsm);
            if let Some(addr) = &e.xlsx {
                text(ui, &format!("XLSX · {addr}"))
            }
            let from = match e.action {
                Action::Ground => "#N/A",
                Action::Auxiliary => "3",
                Action::ClearPower => l.t("Nein", "No"),
                _ => l.t("leer", "vuoto"),
            };
            let to = if e.action == Action::EmptyText {
                l.t("leerer Text", "testo vuoto").to_owned()
            } else if e.action.clears() {
                l.t("leer", "vuoto").to_owned()
            } else {
                value(&Some(e.value.clone()), l)
            };
            text(ui, &format!("{from}  →  {to}"));
            ui.separator();
        }
    }
}
