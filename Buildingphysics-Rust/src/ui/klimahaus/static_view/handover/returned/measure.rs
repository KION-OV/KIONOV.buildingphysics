//! Independent, explicit Excel reading of the unchanged files. Opening
//! this view and reviewing an existing measurement never starts Excel.
use super::*;
use imported::reconcile::{
    self, Files,
    measure::{Comparison, Request, SourceMode},
};

#[derive(Default)]
pub(super) struct View {
    pub open: bool,
    input: Option<(Files, Arc<Request>)>,
    blocked: Option<String>,
    job: Option<Job<Comparison>>,
    result: Option<Comparison>,
    dir: Option<PathBuf>,
    error: String,
    selection: Selection,
    inputs: bool,
    #[cfg(not(windows))]
    record: String,
}

impl View {
    pub fn from_report(report: &Report, files: Option<Files>) -> Self {
        let mut v = Self::default();
        if let Some(paths) = files {
            match reconcile::measure::prepare(report) {
                Ok(q) => v.input = Some((paths, Arc::new(q))),
                Err(e) => v.blocked = Some(format!("{e:#}")),
            }
        }
        v
    }
    pub fn working(&self) -> bool {
        self.job.is_some()
    }
    pub fn poll(&mut self, ui: &Ui) {
        if let Some(result) = poll(ui, &mut self.job) {
            match result {
                Ok(r) => self.result = Some(r),
                Err(e) => self.error = e,
            }
        }
    }
    pub fn offer(&mut self, ui: &mut Ui, l: Lang) -> bool {
        if self.input.is_none() {
            if let Some(detail) = &self.blocked {
                text(
                    ui,
                    &format!(
                        "{} · {detail}",
                        l.t(
                            "Excel-Vergleich gesperrt",
                            "Confronto Excel non disponibile"
                        )
                    ),
                );
            }
            return false;
        }
        let title = if self.result.is_some() {
            l.t(
                "Ergebnis des Excel-Vergleichs",
                "Risultato del confronto Excel",
            )
        } else if cfg!(windows) {
            l.t(
                "Original und Import in Excel vergleichen",
                "Confronta originale e importazione in Excel",
            )
        } else {
            l.t("Excel-Messwerte prüfen", "Verifica valori di Excel")
        };
        if row(ui, "measure-offer", "FileSpreadsheet", title) {
            self.open = true;
            ui.ctx().request_repaint();
        }
        self.open
    }

    fn begin(&mut self, ui: &Ui, l: Lang, t: Arc<Template>, mode: SourceMode) {
        let Some((files, request)) = self.input.clone() else {
            return;
        };
        if self.working() {
            return;
        }
        let base = store::local().join("KlimaHaus");
        let dir = base.join(format!("Excelvergleich-{}", store::unique()));
        self.dir = Some(dir.clone());
        self.result = None;
        self.error.clear();
        self.inputs = false;
        self.selection = Selection::default();
        match work(move || {
            std::fs::create_dir_all(&base)?;
            mode.run(&t, &files, &request, &dir, l)
        }) {
            Ok(j) => self.job = Some(j),
            Err(e) => self.error = e,
        }
        ui.ctx().request_repaint();
    }

    pub fn render(&mut self, ui: &mut Ui, l: Lang, t: &Arc<Template>) {
        if self.working() {
            heading(
                ui,
                l.t(
                    "Excel-Werte werden geprüft",
                    "Verifica valori di Excel in corso",
                ),
            );
            text(ui,l.t("Beide Projektdateien bleiben unverändert. Die Prüfung kann einige Minuten dauern.",
                "Entrambi i file restano invariati. La verifica può richiedere alcuni minuti."));
            return;
        }
        if row(
            ui,
            "measure-back",
            "FileSpreadsheet",
            l.t("Zurück zum Rückimport", "Torna alla reimportazione"),
        ) {
            self.open = false;
            ui.ctx().request_repaint();
            return;
        }
        heading(
            ui,
            l.t(
                "Original und Import in Excel",
                "Originale e importazione in Excel",
            ),
        );
        if let Some((_, q)) = &self.input {
            text(ui, &q.description(l));
        }
        if let Some(r) = &self.result {
            note(
                ui,
                &r.note(l),
                r.different > 0
                    || r.different_inputs > 0
                    || !r.live
                    || r.window.is_some_and(|s| s.unsaved()),
            );
            note(
                ui,
                &r.cross_checks(l),
                r.saved_mismatches + r.calculation_mismatches > 0,
            );
            text(ui, r.advice(l));
            if let Some(dir) = self.dir.as_ref().filter(|d| d.is_dir()) {
                if row(
                    ui,
                    "measure-folder",
                    "FolderOpen",
                    l.t(
                        "Excel-Vergleich im Ordner zeigen",
                        "Mostra confronto nella cartella",
                    ),
                ) {
                    open_dir(dir);
                }
                if let Some(name) = dir.file_name() {
                    text(ui, &name.to_string_lossy());
                }
            }
            if row(
                ui,
                "measure-reset",
                "FileSpreadsheet",
                l.t("Neuen Vergleich vorbereiten", "Prepara nuovo confronto"),
            ) {
                self.result = None;
                self.dir = None;
                return;
            }
            details(ui, l, r, &mut self.selection, &mut self.inputs);
            return;
        }
        #[cfg(windows)]
        {
            text(ui,l.t("Beide Mappen im selben Excel öffnen. Die Berechnung auf automatisch stellen. Während der Prüfung keine Änderungen vornehmen und das Excel-Fenster nicht wechseln.",
                "Aprire entrambi i file nello stesso Excel con calcolo automatico. Durante la verifica non modificare i file e non cambiare finestra in Excel."));
            if action(
                ui,
                "measure-open",
                l.t("Geöffnete Mappen auslesen", "Leggi i file aperti"),
                "FileSpreadsheet",
                true,
            ) {
                self.begin(ui, l, t.clone(), SourceMode::Opened);
                return;
            }
            text(ui,l.t("KIONOV liest jede Mappe zweimal und prüft 29.752 Eingaben gegen die Datei. Die App startet keine Neuberechnung und speichert die Mappen nicht.",
                "KIONOV legge due volte e verifica i 29.752 dati di ogni file rispetto alla versione salvata. Non richiede a Excel di ricalcolare o salvare i file."));
            if row(
                ui,
                "measure-run",
                "FileSpreadsheet",
                l.t(
                    "Geschlossene Dateien in Excel neu berechnen",
                    "Ricalcola i file chiusi in Excel",
                ),
            ) {
                self.begin(ui, l, t.clone(), SourceMode::Recalculate);
                return;
            }
            text(ui,l.t("Für die Neuberechnung beide Mappen schließen. Excel öffnet sie einzeln und schreibgeschützt mit deaktivierten Makros und schließt sie ohne Speichern.",
                "Per il ricalcolo chiudere entrambi i file. Excel li apre separatamente in sola lettura con le macro disattivate e li chiude senza salvare."));
        }
        if let Some((files, _)) = &self.input {
            for (file, role) in [
                (&files.original, l.t("Original", "Originale")),
                (&files.export, "XLSX"),
                (&files.imported, l.t("Import", "Importazione")),
            ] {
                text(ui, &format!("{role}   ·   {}", file.display()));
            }
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        text(ui,l.t("Für ein vorhandenes Messprotokoll aus Windows die Datei Messwerte.json wählen. KIONOV prüft sie lokal gegen die drei Dateien. Die Herkunft der Messwerte bleibt offen.",
            "Per un registro Windows esistente selezionare Messwerte.json. KIONOV lo confronta con i tre file in locale. La provenienza dei valori non è accertata."));
        #[cfg(windows)]
        if row(
            ui,
            "measure-existing",
            "Folder",
            l.t("Messwerte.json prüfen", "Verifica Messwerte.json"),
        ) && let Some(path) = rfd::FileDialog::new()
            .add_filter("Messwerte", &["json"])
            .pick_file()
        {
            self.begin(ui, l, t.clone(), SourceMode::Record(path));
        }
        #[cfg(not(windows))]
        {
            field(
                ui,
                l.t("Pfad zu Messwerte.json", "Percorso di Messwerte.json"),
                &mut self.record,
            );
            if let Some(path) = direct::local(&self.record)
                && row(
                    ui,
                    "measure-existing",
                    "FileSpreadsheet",
                    l.t("Messwerte.json prüfen", "Verifica Messwerte.json"),
                )
            {
                self.begin(ui, l, t.clone(), SourceMode::Record(path));
            }
        }
    }
}

fn details(ui: &mut Ui, l: Lang, r: &Comparison, sel: &mut Selection, inputs: &mut bool) {
    use imported::roundtrip::State;
    if r.inputs > 0
        && ui
            .checkbox(
                inputs,
                l.t("Geänderte Eingaben anzeigen", "Mostra dati modificati"),
            )
            .changed()
    {
        *sel = Selection::default();
    }
    sel.search_hint(
        ui,
        ui.make_persistent_id("measure-search"),
        l.t(
            "Kennwert, Blatt oder Zelle suchen",
            "Cerca indicatore, foglio o cella",
        ),
    );
    let issue = r
        .rows
        .iter()
        .any(|z| z.point.input == *inputs && (z.state != State::Equal || z.attention()));
    if issue
        && row(
            ui,
            "measure-all",
            "Search",
            if sel.show_all {
                l.t(
                    "Nur Abweichungen und offene Positionen",
                    "Solo differenze e voci da verificare",
                )
            } else {
                l.t("Alle geprüften Positionen", "Tutte le voci verificate")
            },
        )
    {
        sel.show_all = !sel.show_all;
        sel.page = 0;
    }
    let q = sel.filter.trim().to_lowercase();
    let mut list = r
        .rows
        .iter()
        .filter(|z| z.point.input == *inputs)
        .filter(|z| !issue || sel.show_all || z.state != State::Equal || z.attention())
        .filter(|z| {
            q.is_empty()
                || z.label(l).to_lowercase().contains(&q)
                || z.point.metric.to_lowercase().contains(&q)
                || z.point.xlsm.to_lowercase().contains(&q)
        })
        .collect::<Vec<_>>();
    list.sort_by_key(|z| z.priority());
    if list.is_empty() {
        text(
            ui,
            l.t("Keine passenden Positionen", "Nessuna voce corrispondente"),
        );
        return;
    }
    text(
        ui,
        l.t(
            "Excel-Werte im Original → nach dem Import",
            "Valori Excel nell’originale → dopo l’importazione",
        ),
    );
    let first = sel.first(ui, l, list.len());
    for r in list.into_iter().skip(first).take(PAGE_SIZE) {
        let key = &r.point;
        text(ui, &format!("{}   ·   {}", r.label(l), key.xlsm));
        let short = |v: &str| {
            if v.chars().count() > 150 {
                format!("{}…", v.chars().take(149).collect::<String>())
            } else {
                v.to_owned()
            }
        };
        let (left, right) = r.displayed(l);
        let before = short(&left);
        let after = short(&right);
        text(
            ui,
            &format!(
                "{before}   →   {after}   {}   ·   {}",
                key.unit,
                r.state.label(l)
            ),
        );
        if r.saved_mismatches > 0 {
            let original = short(&cell(&key.original.saved, l));
            let imported = short(&cell(&key.imported.saved, l));
            note(
                ui,
                &format!(
                    "{}   {original}   →   {imported}",
                    l.t("Gespeichert", "Salvato")
                ),
                true,
            );
        }
        if r.calculation_mismatches > 0
            && let (Some(a), Some(b)) = (&key.original.calculated, &key.imported.calculated)
        {
            note(
                ui,
                &format!("KIONOV   {}", outcome(a, b, key.unit, l)),
                true,
            );
        }
        ui.add_space(6.);
    }
}
