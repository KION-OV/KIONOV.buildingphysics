//! Comparisons against a study or a returned XLSM share the same selection and navigation.
use super::*;
use companion::matching::{Binding, Review, State, check};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    #[default]
    Study,
    Import,
}
enum Compared {
    Study(Box<Review>),
    Import(Box<companion::returned::Review>),
}
#[derive(Default)]
pub(super) struct Compare {
    target: Target,
    pub active: bool,
    other: SelectionPath,
    job: Option<Job<(Compared, PathBuf)>>,
    result: Option<(Compared, PathBuf)>,
    error: String,
    selection: Selection,
    rounded: bool,
    detail: returned::Detail,
}
impl Compare {
    pub fn start(&mut self, target: Target) {
        *self = Self {
            active: true,
            target,
            ..Default::default()
        };
        #[cfg(test)]
        if let Some(path) = std::env::var_os(if target == Target::Study {
            "KIONOV_KH_STUDY_R"
        } else {
            "KIONOV_KH_TEST_PAIRED_IMPORT_R"
        }) {
            set(&mut self.other, PathBuf::from(path));
        }
    }
    pub fn page(&self) -> usize {
        10 + usize::from(self.result.is_some()) + 2 * usize::from(self.target == Target::Import)
    }
    pub fn working(&self) -> bool {
        self.job.is_some()
    }
    pub fn back(&mut self) -> bool {
        if !self.active {
            return false;
        }
        if self.working() {
            return true;
        }
        if self.result.take().is_none() {
            self.active = false;
        }
        self.error.clear();
        self.selection = Selection::default();
        true
    }
    pub fn panel(&self, ui: &mut Ui, l: Lang) {
        if let Some(path) = value(&self.other) {
            tag(
                ui,
                if self.target == Target::Study {
                    l.t("Studie", "Studio")
                } else {
                    l.t("Import", "Importazione")
                },
            );
            ui.label(
                egui::RichText::new(filename(&path))
                    .font(font(13.))
                    .color(INK),
            )
            .on_hover_text(path.display().to_string());
        }
        if let Some((Compared::Import(r), _)) = &self.result {
            pair(
                ui,
                l.t("Import · SHA-256", "Importazione · SHA-256"),
                &r.imported_sha256[..12],
            );
        }
        if let Some((Compared::Study(r), _)) = &self.result {
            pair(ui, l.t("Variante", "Variante"), &r.variant);
            pair(
                ui,
                l.t("Studie · SHA-256", "Studio · SHA-256"),
                &r.study_sha256[..12],
            );
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        t: Arc<Template>,
        r: &Report,
        export: &SelectionPath,
        companion: &SelectionPath,
    ) {
        if let Some(reply) = poll(ui, &mut self.job) {
            match reply {
                Ok(result) => {
                    self.rounded = match &result.0 {
                        Compared::Study(v) => v.inputs.different + v.metrics.different == 0,
                        Compared::Import(v) => {
                            self.detail.reset(v);
                            false
                        }
                    };
                    self.result = Some(result);
                }
                Err(e) => self.error = e,
            }
            ui.ctx().request_repaint();
        }
        if self.working() {
            heading(
                ui,
                l.t(
                    "Beide Rechnungen werden geprüft",
                    "Verifica dei due calcoli in corso",
                ),
            );
            text(
                ui,
                l.t(
                    "KIONOV vergleicht Eingaben, Kennwerte und Formelwerte der Variante.",
                    "KIONOV confronta dati, risultati e formule della variante.",
                ),
            );
            return;
        }
        if let Some((m, dir)) = &self.result {
            match m {
                Compared::Study(m) => {
                    heading(ui, m.status(l));
                    text(
                        ui,
                        &format!("{}   ·   {}   ·   {}", m.project, m.study_name, m.variant),
                    );
                    note(ui, &m.summary(l), m.warning());
                    if !m.export_errors.is_empty() {
                        note(ui, &m.notices(), true);
                    }
                    text(ui, m.scope(l));
                }
                Compared::Import(m) => returned::summary(ui, l, m),
            }
            if row(
                ui,
                "study-pair-open",
                "Folder",
                if self.target == Target::Study {
                    l.t(
                        "Studienvergleich im Ordner zeigen",
                        "Mostra confronto nella cartella",
                    )
                } else {
                    l.t(
                        "Importkontrolle im Ordner zeigen",
                        "Mostra verifica nella cartella",
                    )
                },
            ) {
                open_dir(dir)
            }
            if row(
                ui,
                "study-pair-edit",
                "FileSpreadsheet",
                if self.target == Target::Study {
                    l.t("Andere Studie wählen", "Scegli un altro studio")
                } else {
                    l.t("Anderen Import wählen", "Scegli un’altra importazione")
                },
            ) {
                self.back();
                ui.ctx().request_repaint();
                return;
            }
            if row(
                ui,
                "study-pair-close",
                "ChevronLeft",
                l.t("Zurück zum XLSX-Ergebnis", "Torna al risultato XLSX"),
            ) {
                *self = Self::default();
                ui.ctx().request_repaint();
                return;
            }
            match m {
                Compared::Study(m) => changes(ui, l, m, &mut self.selection, &mut self.rounded),
                Compared::Import(m) => self.detail.show(ui, l, m, &mut self.selection),
            }
            return;
        }
        let is_study = self.target == Target::Study;
        let (heading_text, ext, file_label, button) = if is_study {
            (
                l.t(
                    "Gespeicherte Studie vergleichen",
                    "Confronta lo studio salvato",
                ),
                "kionovbp",
                l.t("Studie · .kionovbp", "Studio · .kionovbp"),
                l.t("Berechnungen vergleichen", "Confronta i calcoli"),
            )
        } else {
            (
                l.t("Import ohne Original prüfen", "Verifica senza originale"),
                "xlsm",
                l.t("Importierte Mappe · XLSM", "File importato · XLSM"),
                l.t("Importwerte prüfen", "Verifica valori importati"),
            )
        };
        heading(ui, heading_text);
        text(ui, &r.project);
        if choose(ui, &mut self.other, ext, file_label, None) {
            self.error.clear();
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        if !is_study {
            if ui.ctx().screen_rect().height() >= 630. {
                text(ui,l.t("Die vom Launcher gespeicherte XLSM wird mit der ergänzten XLSX verglichen. Die Originalmappe ist dafür nicht erforderlich. Alle Dateien bleiben unverändert.",
                    "Il file XLSM salvato dal Launcher viene confrontato con l’XLSX integrato. Non è necessario l’originale. I file restano invariati."));
            } else {
                text(
                    ui,
                    l.t(
                        "Nur gespeicherte Importdatei prüfen.",
                        "Verifica del solo file salvato.",
                    ),
                );
            }
        } else if ui.ctx().screen_rect().height() < 630. {
            text(
                ui,
                l.t(
                    "Nur der gespeicherte Stand wird verglichen.",
                    "Solo confronto dello studio salvato.",
                ),
            );
        } else {
            text(ui,l.t("KIONOV sucht die Variante mit diesem Projektnamen in E13 und rechnet beide Stände neu. Ungespeicherte Änderungen bleiben außen vor. Keine Eingaben werden übernommen.",
        "KIONOV cerca la variante con questo nome in E13 e ricalcola entrambi gli stati. Le modifiche non salvate sono escluse. Nessun dato viene trasferito."));
        }
        if let (Some(other), Some(xlsx), Some(json)) =
            (value(&self.other), value(export), value(companion))
            && action(ui, "study-pair-run", button, "FileSpreadsheet", true)
        {
            let binding = Binding::from(r);
            self.error.clear();
            match work(move || {
                validate(&other, ext, file_label)?;
                validate(&xlsx, "xlsx", "XLSX")?;
                validate(&json, "json", companion::FILENAME)?;
                let label = if is_study {
                    "Studienvergleich"
                } else {
                    "Importkontrolle"
                };
                let dir = store::local()
                    .join("KlimaHaus")
                    .join(format!("{label}-{}", store::unique()));
                let report = if is_study {
                    Compared::Study(Box::new(check(
                        &t,
                        &other,
                        &xlsx,
                        &json,
                        Some(&binding),
                        &dir,
                        l,
                    )?))
                } else {
                    Compared::Import(Box::new(companion::returned::check(
                        &t,
                        &xlsx,
                        &json,
                        &other,
                        Some(&binding),
                        &dir,
                        l,
                    )?))
                };
                Ok((report, dir))
            }) {
                Ok(job) => self.job = Some(job),
                Err(e) => self.error = e,
            }
            ui.ctx().request_repaint();
            return;
        }
        if row(
            ui,
            "study-pair-back",
            "ChevronLeft",
            l.t("Zurück zum XLSX-Ergebnis", "Torna al risultato XLSX"),
        ) {
            self.back();
            ui.ctx().request_repaint();
        }
    }
}

fn changes(ui: &mut Ui, l: Lang, r: &Review, sel: &mut Selection, rounded: &mut bool) {
    if r.inputs.within_tolerance + r.metrics.within_tolerance > 0
        && ui
            .checkbox(
                rounded,
                l.t(
                    "Auch Zahlen innerhalb der Toleranz anzeigen",
                    "Mostra anche i numeri entro la tolleranza",
                ),
            )
            .changed()
    {
        *sel = Selection::default();
    }
    if r.changes().next().is_none() {
        text(
            ui,
            l.t(
                "Keine verschiedenen Eingaben oder Kennwerte.",
                "Nessuna differenza tra dati o risultati.",
            ),
        );
        return;
    }
    sel.search_hint(
        ui,
        ui.make_persistent_id("study-search"),
        l.t(
            "Kennwert oder Zelladresse suchen",
            "Cerca risultato o cella",
        ),
    );
    let query = sel.filter.trim().to_lowercase();
    let list = r
        .changes()
        .filter(|v| {
            (*rounded || v.state == State::Different)
                && (query.is_empty()
                    || v.xlsm.to_lowercase().contains(&query)
                    || v.xlsx
                        .as_ref()
                        .is_some_and(|s| s.to_lowercase().contains(&query))
                    || v.label(l).to_lowercase().contains(&query))
        })
        .collect::<Vec<_>>();
    if list.is_empty() {
        text(
            ui,
            l.t(
                "Keine passenden Unterschiede",
                "Nessuna differenza corrispondente",
            ),
        );
        return;
    }
    let first = sel.first(ui, l, list.len());
    for x in list.into_iter().skip(first).take(PAGE_SIZE) {
        let [a, b] = x.values(l);
        let name = if x.label(l).is_empty() {
            x.xlsm.clone()
        } else {
            format!("{}   ·   {}", x.label(l), x.xlsm)
        };
        text(ui, &format!("{}   ·   {}", name, x.state.label(l)));
        text(
            ui,
            &format!(
                "{}   {}    →    {}   {}   {}",
                l.t("Studie", "Studio"),
                a,
                l.t("XLSX ergänzt", "XLSX integrato"),
                b,
                x.unit
            ),
        );
        if x.result_id.is_none() {
            let provider = x
                .paired_origin
                .map(|v| v.label(l))
                .unwrap_or(l.t("Vorlage", "Modello"));
            let source = x
                .xlsx
                .as_deref()
                .map(|s| format!("   ·   {s}"))
                .unwrap_or_default();
            text(
                ui,
                &format!("{}   ·   {provider}{source}", l.t("Quelle", "Origine")),
            );
        } else if x.state == State::Different
            && let Some(control) = r
                .height_control()
                .and_then(|t| t.results.iter().find(|v| v.xlsm == x.xlsm))
        {
            let [_, value] = control.values(l);
            text(
                ui,
                &format!(
                    "{}   {value}   {}   ·   {}",
                    l.t("Kontrolle mit G18", "Controllo con G18"),
                    x.unit,
                    control.state.label(l)
                ),
            );
        }
    }
}
