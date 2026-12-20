//! Keep the two-file workflow detached from the study and its evidence.
use super::*;
mod matching;
mod returned;
use kh::exchange::companion::{self, Provider, Report, Source};

#[derive(Default)]
pub(super) struct Pair {
    pub mode: usize,
    pub source: source::Review,
    companion: SelectionPath,
    job: Option<Job<(Report, PathBuf)>>,
    result: Option<(Report, PathBuf)>,
    error: String,
    selection: Selection,
    additions: bool,
    comparison: matching::Compare,
}
impl Pair {
    pub fn init(&mut self, other: PathBuf) {
        self.mode = 2;
        set(&mut self.companion, other);
    }
    pub fn start(&mut self, ui: &mut Ui, l: Lang, t: Arc<Template>, export: &SelectionPath) {
        if self.mode == source::MODE {
            self.source.start(ui, t, export);
            return;
        }
        if let (Some(x), Some(c)) = (value(export), value(&self.companion)) {
            self.begin(ui, l, t, x, c)
        } else {
            self.error = l
                .t(
                    "XLSX und Begleitdatei wählen",
                    "Selezionare XLSX e file integrativo",
                )
                .into();
        }
    }
    #[cfg(all(target_os = "linux", not(feature = "native")))]
    pub fn snapshot(&self) -> anyhow::Result<&Report> {
        self.result
            .as_ref()
            .map(|(r, _)| r)
            .ok_or_else(|| anyhow::anyhow!("XLSX · {}", self.error))
    }
    pub fn scroll_id(&self) -> usize {
        if self.mode == source::MODE {
            return self.source.page();
        }
        if self.comparison.active {
            return self.comparison.page();
        }
        4 + 2 * self.mode + usize::from(self.result.is_some())
    }
    pub fn working(&self) -> bool {
        self.job.is_some() || self.comparison.working() || self.source.working()
    }
    pub fn back(&mut self) -> bool {
        if self.mode == 0 {
            return false;
        }
        if self.working() {
            return true;
        }
        if self.mode == source::MODE && self.source.back() {
            return true;
        }
        if self.comparison.back() {
            return true;
        }
        if self.result.take().is_none() {
            self.mode = 0
        }
        self.error.clear();
        true
    }
    pub fn panel(
        &self,
        ui: &mut Ui,
        l: Lang,
        original: &SelectionPath,
        export: &SelectionPath,
        template: Option<&Template>,
    ) {
        if self.mode == source::MODE {
            self.source.panel(ui, l, export);
            return;
        }
        if let Some((r, _)) = &self.result {
            text(ui, &r.project);
            pair(ui, l.t("Export", "Esportazione"), r.layout.label(l));
            pair(
                ui,
                l.t("Direkt aus XLSX", "Da XLSX"),
                companion::count(r.supplied),
            );
            pair(
                ui,
                l.t("Bauteiltypen", "Tipi di struttura"),
                r.decoded.to_string(),
            );
            pair(
                ui,
                l.t("Aus Begleitdatei", "Da file integrativo"),
                r.added.to_string(),
            );
        }
        heading(ui, l.t("Quellen", "Fonti"));
        for (title, p) in [
            (l.t("Export", "Esportazione"), value(export)),
            if self.mode == 1 {
                (l.t("Original", "Originale"), value(original))
            } else {
                (
                    l.t("Begleitdatei", "File integrativo"),
                    value(&self.companion),
                )
            },
            (l.t("Vorlage", "Modello"), template.map(|t| t.path.clone())),
        ] {
            if let Some(p) = p {
                tag(ui, title);
                ui.label(egui::RichText::new(filename(&p)).font(font(13.)).color(INK))
                    .on_hover_text(p.display().to_string());
            }
        }
        if self.comparison.active {
            self.comparison.panel(ui, l);
        }
        text(ui,l.t("Die Berechnung bleibt von der Studie getrennt. Das offizielle Importprojekt kann andere Werte enthalten.",
            "Il calcolo rimane separato dallo studio. Il progetto importato dal programma ufficiale può contenere valori diversi."));
    }
    pub fn switch(&mut self, ui: &mut Ui, l: Lang) {
        let (r, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 37.), egui::Sense::hover());
        let names = if r.width() >= 668. {
            [
                l.t("Importweg prüfen", "Verifica importazione"),
                l.t("Original und Import", "Originale e importazione"),
                l.t("Begleitdatei sichern", "Salva file integrativo"),
                l.t("XLSX nachrechnen", "Ricalcola XLSX"),
            ]
        } else {
            [
                l.t("Importweg", "Importa"),
                l.t("Vergleichen", "Confronta"),
                l.t("Sichern", "Salva"),
                l.t("Nachrechnen", "Ricalcola"),
            ]
        };
        let order = [source::MODE, 0, 1, 2];
        let current = order.iter().position(|&i| i == self.mode).unwrap_or(1);
        if let Some(i) = tabs(ui, r, "kh-xlsx-mode", &names, current)
            && i != current
            && !self.working()
        {
            self.mode = order[i];
            self.source = Default::default();
            self.comparison = Default::default();
            self.error.clear();
            self.result = None;
            ui.ctx().request_repaint();
        }
    }
    fn begin(&mut self, ui: &mut Ui, l: Lang, t: Arc<Template>, xlsx: PathBuf, other: PathBuf) {
        if self.working() {
            return;
        }
        let create = self.mode == 1;
        self.error.clear();
        self.selection = Selection::default();
        self.additions = false;
        match work(move || {
            validate(&xlsx, "xlsx", "XLSX")?;
            let source = if create {
                validate(&other, "xlsm", l.t("Original", "Originale"))?;
                Source::Prepare(other)
            } else {
                validate(&other, "json", companion::FILENAME)?;
                Source::Recalculate(other)
            };
            let root = store::local().join("KlimaHaus");
            std::fs::create_dir_all(&root)?;
            let dir = root.join(format!("XLSX-{}", store::unique()));
            let report = companion::run(&t, &xlsx, &source, &dir, l)?;
            Ok((report, dir))
        }) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = e,
        }
        ui.ctx().request_repaint();
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        t: Arc<Template>,
        original: &mut SelectionPath,
        export: &mut SelectionPath,
        compact: bool,
    ) {
        if let Some((r, _)) = &self.result
            && self.comparison.active
        {
            self.comparison.show(ui, l, t, r, export, &self.companion);
            return;
        }
        if let Some(res) = poll(ui, &mut self.job) {
            match res {
                Ok((r, dir)) => {
                    if r.original_checked {
                        set(&mut self.companion, dir.join(companion::FILENAME));
                    }
                    self.result = Some((r, dir));
                    ui.ctx().request_repaint();
                }
                Err(e) => self.error = e,
            }
        }
        if self.working() {
            heading(
                ui,
                l.t(
                    "Eingaben und Formeln werden geprüft",
                    "Verifica di dati e formule in corso",
                ),
            );
            text(
                ui,
                l.t(
                    "Alle Quelldateien bleiben unverändert.",
                    "I file di origine rimangono invariati.",
                ),
            );
            return;
        }
        if let Some((r, dir)) = &self.result {
            heading(
                ui,
                if r.original_checked {
                    l.t("Begleitdatei erstellt", "File integrativo creato")
                } else {
                    l.t("XLSX lokal nachgerechnet", "XLSX ricalcolato in locale")
                },
            );
            text(ui, &r.project);
            note(ui, &r.summary(l), false);
            if !r.errors.is_empty() {
                note(ui, &r.warnings(l), true);
            }
            if let Some(warning) = r.height_notice(l) {
                note(ui, &warning, true);
            }
            text(ui, r.scope(l));
            note(
                ui,
                r.layout.import_guide(l),
                r.layout == kh::exchange::Layout::Launcher,
            );
            if row(
                ui,
                "paired-folder",
                "Folder",
                l.t("Ergebnisordner öffnen", "Apri cartella dei risultati"),
            ) {
                open_dir(dir)
            }
            if row(
                ui,
                "paired-compare",
                "FileSpreadsheet",
                l.t(
                    "Mit gespeicherter Studie vergleichen",
                    "Confronta con lo studio salvato",
                ),
            ) {
                self.comparison.start(matching::Target::Study);
                ui.ctx().request_repaint();
                return;
            }
            if row(
                ui,
                "paired-import",
                "FileSpreadsheet",
                l.t(
                    "Mit importierter XLSM vergleichen",
                    "Confronta con XLSM importato",
                ),
            ) {
                self.comparison.start(matching::Target::Import);
                ui.ctx().request_repaint();
                return;
            }
            if row(
                ui,
                "paired-reset",
                "FileSpreadsheet",
                l.t("Dateien neu wählen", "Seleziona altri file"),
            ) {
                self.result = None;
                ui.ctx().request_repaint();
                return;
            }
            rows(ui, l, r, &mut self.selection, &mut self.additions);
            return;
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        let save = self.mode == 1;
        if !compact {
            heading(
                ui,
                if save {
                    l.t("Vor dem Import", "Prima dell’importazione")
                } else {
                    l.t("XLSX mit Begleitdatei", "XLSX con file integrativo")
                },
            );
        }
        let root = t.path.parent().and_then(Path::parent);
        let mut changed = false;
        if save {
            let project = root.map(|p| p.join("project"));
            changed |= choose(
                ui,
                original,
                "xlsm",
                l.t("Original · XLSM", "Originale · XLSM"),
                project.as_deref(),
            );
        }
        changed |= choose(
            ui,
            export,
            "xlsx",
            l.t("Export · XLSX", "Esportazione · XLSX"),
            root,
        );
        if !save {
            changed |= choose(
                ui,
                &mut self.companion,
                "json",
                companion::FILENAME,
                value(export).as_deref().and_then(Path::parent),
            );
        }
        if changed {
            self.error.clear();
        }
        text(
            ui,
            if save {
                l.t("Sichert fehlende Eingaben des Originals in einer lokalen JSON-Datei. Sie kann Projektdaten enthalten.",
            "Salva i dati mancanti dell’originale in un file JSON locale. Può contenere dati di progetto.")
            } else {
                l.t(
                    "Lokale Rechnung aus beiden Dateien ohne Original, Excel oder Makros.",
                    "Calcolo locale dai due file senza originale, Excel o macro.",
                )
            },
        );
        let other = if save {
            value(original)
        } else {
            value(&self.companion)
        };
        if let (Some(file), Some(data)) = (value(export), other)
            && action(
                ui,
                "kh-xlsx-pair",
                if save {
                    l.t(
                        "Prüfen und Begleitdatei erstellen",
                        "Verifica e crea file integrativo",
                    )
                } else {
                    l.t("Mit Begleitdatei rechnen", "Calcola con file integrativo")
                },
                "FileSpreadsheet",
                true,
            )
        {
            self.begin(ui, l, t, file, data);
        }
    }
}
fn rows(ui: &mut Ui, l: Lang, r: &Report, sel: &mut Selection, additions: &mut bool) {
    if ui
        .checkbox(
            additions,
            l.t("Ergänzte Eingaben anzeigen", "Mostra dati integrati"),
        )
        .changed()
    {
        *sel = Selection::default();
    }
    if *additions {
        note(ui, &r.inventory.summary(l), false);
        text(ui, r.inventory.scope(l));
    }
    sel.search_hint(
        ui,
        ui.make_persistent_id("paired-search"),
        if *additions {
            l.t("Eingabe oder Zelladresse suchen", "Cerca dato o cella")
        } else {
            l.t(
                "Kennwert oder Zelladresse suchen",
                "Cerca indicatore o cella",
            )
        },
    );
    let query = sel.filter.trim().to_lowercase();
    let matches = |s: &str| query.is_empty() || s.to_lowercase().contains(&query);
    if *additions {
        let list = r
            .positions
            .iter()
            .filter(|v| {
                v.origin == Provider::Companion
                    && (matches(v.label(l))
                        || matches(&v.xlsm)
                        || v.xlsx.as_deref().is_some_and(matches))
            })
            .collect::<Vec<_>>();
        if list.is_empty() {
            text(
                ui,
                l.t(
                    "Keine passenden Ergänzungen",
                    "Nessuna integrazione corrispondente",
                ),
            );
            return;
        }
        let first = sel.first(ui, l, list.len());
        for v in list.into_iter().skip(first).take(PAGE_SIZE) {
            let label = v.label(l);
            let name = if label.is_empty() {
                v.xlsm.clone()
            } else {
                format!("{label}   ·   {}", v.xlsm)
            };
            text(ui, &format!("{name}   ·   {}", v.display(l)));
            text(
                ui,
                &match &v.xlsx {
                    Some(at) => format!("XLSX · {at} · {}", l.t("leer", "vuoto")),
                    None => l.t("Ohne XLSX-Zuordnung", "Senza associazione XLSX").into(),
                },
            );
            if let Some(entry) = r.inventory.supplements.get(&v.xlsm) {
                text(ui, &entry.note(l));
            }
            ui.add_space(6.);
        }
    } else {
        let mut list = r
            .readings
            .iter()
            .filter(|v| matches(v.label(l)) || matches(&v.xlsm))
            .collect::<Vec<_>>();
        list.sort_by_key(|v| match v.id.as_str() {
            "pv_verification" => 0,
            "global_cost" => 1,
            "primary" => 2,
            _ => 3,
        });
        if list.is_empty() {
            text(
                ui,
                l.t(
                    "Keine passenden Kennwerte",
                    "Nessun risultato corrispondente",
                ),
            );
            return;
        }
        let first = sel.first(ui, l, list.len());
        for v in list.into_iter().skip(first).take(PAGE_SIZE) {
            text(
                ui,
                &format!("{}   ·   {} {}", v.label(l), v.display(l), v.unit),
            );
            text(ui, &v.xlsm);
        }
    }
}
