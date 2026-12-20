//! The saved original is the constant reference for the three transfer stages.
//! Checks against each file's own Excel results are reported separately.
use super::*;
use kh::exchange::imported::roundtrip::{Audit, targeted::Kind};

#[derive(Default)]
pub(super) struct View {
    stage: usize,
    sheets: Selection,
}

impl View {
    pub(super) fn show(&mut self, ui: &mut Ui, l: Lang, full: &Audit) {
        let proof = &full.cells;
        let step = |kind| {
            full.targeted
                .as_ref()?
                .steps
                .iter()
                .find(|s| s.kind == kind)
        };
        let short = ui.available_width() < 550.;
        let options = [
            (if short { "Import" } else {l.t("Import","Importazione")}, Some(&proof.received),
            l.t("Import neu berechnet und mit dem gespeicherten Original verglichen.",
            "Importazione ricalcolata e confrontata con l’originale salvato.")),
            (l.t("Ergänzt","Integrato"), proof.preview.as_ref(),
            l.t("Leere Felder in der Probe ergänzt. Vergleich mit dem gespeicherten Original.",
            "Campi vuoti integrati nella prova. Confronto con l’originale salvato.")),
            (l.t("Typen","Tipi"), step(Kind::Types).map(|s|&s.cells),
            l.t("Fehlende Bauteiltypen aus übereinstimmenden Schlüsseln ergänzt. Andere Vorgaben des Imports bleiben erhalten.",
            "Descrizioni mancanti dei tipi di struttura integrate dai codici concordanti. Gli altri dati predefiniti restano invariati.")),
            ("E85",step(Kind::Auxiliary).map(|s|&s.cells),
            l.t("Hilfsenergie E85 in der Probe von 3 auf leer gesetzt. Original und XLSX sind dort leer. Die Angabe vor einer Änderung fachlich prüfen.",
            "Energia ausiliaria E85 impostata da 3 a vuoto nella prova. Il campo è vuoto nell’originale e nel file XLSX. Verificare il dato prima di modificarlo.")),
            (l.t("Kontrolle","Controllo"), proof.replay.as_ref(),
            l.t("Import mit allen ursprünglichen Eingaben berechnet. Vergleich mit dem gespeicherten Original.",
            "Importazione ricalcolata con tutti i dati iniziali. Confronto con l’originale salvato.")),
            (l.t("Original","Originale"), Some(&proof.original),
            l.t("Original neu berechnet und mit den in dieser Datei gespeicherten Ergebnissen verglichen.",
            "Originale ricalcolato e confrontato con i risultati salvati nello stesso file.")),
            (if short {"XLSM"}else{l.t("Importdatei","File importato")}, Some(&proof.import_cache),
            l.t("Import neu berechnet und mit den in dieser Datei gespeicherten Ergebnissen verglichen.",
            "Importazione ricalcolata e confrontata con i risultati salvati nello stesso file.")),
        ];
        let stages: Vec<_> = options
            .into_iter()
            .filter_map(|(name, data, detail)| Some((name, data?, detail)))
            .collect();
        self.stage = self.stage.min(stages.len() - 1);
        let labels: Vec<_> = stages.iter().map(|(name, _, _)| *name).collect();
        let (r, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 35.), egui::Sense::hover());
        if let Some(i) = tabs(ui, r, "kh-import-cell-stage", &labels, self.stage) {
            self.stage = i;
            self.sheets = Selection::default();
        }
        let (_, audit, description) = stages[self.stage];
        let counts = &audit.total;
        let differences = counts.differences();
        note(
            ui,
            &format!(
                "{} {}    ·    {} {}    ·    {} {}",
                differences,
                l.t("Abweichungen", "differenze"),
                counts.evaluated,
                l.t("Zellen berechnet", "celle calcolate"),
                counts.values(),
                l.t("gleiche Werte", "valori uguali")
            ),
            differences > 0,
        );
        text(ui, description);
        if let Some(trial) = &full.targeted
            && let Some(i) = trial
                .steps
                .iter()
                .position(|s| std::ptr::eq(&s.cells, audit))
        {
            let count = trial.from_preview
                + trial.steps[..=i]
                    .iter()
                    .map(|s| s.addresses.len())
                    .sum::<usize>();
            let stage = &trial.steps[i];
            text(
                ui,
                &format!(
                    "{} {}   ·   {} {}   ·   {} {}",
                    count,
                    l.t("Eingaben in der Probe", "dati nella prova"),
                    full.changed.saturating_sub(count),
                    l.t("weitere Feldunterschiede", "altre differenze nei dati"),
                    stage.different,
                    l.t("abweichende Kennwerte", "indicatori discordanti")
                ),
            );
            if stage.kind == Kind::Types {
                text(ui, &stage.addresses.join("   ·   "));
            }
        }
        text(
            ui,
            &format!(
                "{} {}   ·   {} {}   ·   {} {}",
                counts.blank,
                l.t("beide leer", "entrambe vuote"),
                counts.same_errors,
                l.t("gleiche Fehler", "errori uguali"),
                counts.rounded,
                l.t(
                    "gerundete Werte im Toleranzbereich",
                    "valori arrotondati entro la tolleranza"
                )
            ),
        );
        if counts.additional_expressions()
            + counts.missing_expressions()
            + counts.missing_cache
            + counts.engine_errors
            > 0
        {
            text(
                ui,
                &format!(
                    "{} {}   ·   {} {}   ·   {} {}   ·   {} {}",
                    counts.missing_expressions(),
                    l.t("fehlende Formeln", "formule mancanti"),
                    counts.additional_expressions(),
                    l.t("zusätzliche Formeln", "formule aggiuntive"),
                    counts.missing_cache,
                    l.t("fehlende Ergebnisse", "risultati mancanti"),
                    counts.engine_errors,
                    l.t("Rechenfehler", "errori di calcolo")
                ),
            );
        }
        if counts.missing_spill > 0 || counts.additional_spill > 0 {
            text(
                ui,
                &format!(
                    "{} {}   ·   {} {}",
                    l.t("Fehlende Matrixwerte", "Valori di matrice mancanti"),
                    counts.missing_spill,
                    l.t("Zusätzliche Matrixwerte", "Valori di matrice aggiuntivi"),
                    counts.additional_spill,
                ),
            );
            text(
                ui,
                l.t(
                    "Eine dynamische Formel kann mehrere Zellen füllen. Die Formel selbst zählt einmal.",
                    "Una formula dinamica può riempire più celle. La formula si conta una volta sola.",
                ),
            );
        }
        let selection = &mut self.sheets;
        if differences > 0 {
            text(ui,l.t("Bis zu acht Beispiele je Blatt. Δ ist das lokale Ergebnis abzüglich des gespeicherten Werts.",
                        "Fino a otto esempi per foglio. Δ è il risultato locale meno il valore salvato."));
        } else {
            text(
                ui,
                l.t(
                    "Die Prüfung verändert keine Excel-Datei.",
                    "La verifica non modifica i file Excel.",
                ),
            );
        }
        if differences > 0
            && ui
                .checkbox(
                    &mut selection.show_all,
                    l.t(
                        "Auch Blätter ohne Abweichungen",
                        "Includi fogli senza differenze",
                    ),
                )
                .changed()
        {
            selection.page = 0;
        }
        selection.search(ui, l, ui.make_persistent_id("kh-import-cell-filter"));
        let query = selection.filter.trim().to_lowercase();
        let mut sheets = audit
            .sheets
            .iter()
            .filter(|s| {
                (differences == 0 || selection.show_all || s.counts.differences() > 0)
                    && (s.sheet.to_lowercase().contains(&query)
                        || s.examples
                            .iter()
                            .any(|e| e.address.to_lowercase().contains(&query)))
            })
            .collect::<Vec<_>>();
        sheets.sort_by_key(|s| std::cmp::Reverse(s.counts.differences()));
        if sheets.is_empty() {
            text(ui, l.t("Kein Blatt gefunden.", "Nessun foglio trovato."));
        }
        let first = selection.first(ui, l, sheets.len());
        for s in sheets.into_iter().skip(first).take(PAGE_SIZE) {
            ui.separator();
            heading(ui, &s.sheet);
            let n = &s.counts;
            text(
                ui,
                &format!(
                    "{}   ·   {} {}   ·   {} {}",
                    if s.expected.is_some() {
                        l.t("Statisches Blatt", "Foglio statico")
                    } else if s.complete_helper {
                        l.t("Ganzes Hilfsblatt", "Foglio ausiliario completo")
                    } else {
                        l.t("Hilfszellen", "Celle ausiliarie")
                    },
                    n.differences(),
                    l.t("Abweichungen", "differenze"),
                    n.evaluated,
                    l.t("berechnet", "calcolate")
                ),
            );
            for x in &s.examples {
                let delta = x
                    .difference
                    .map(|v| format!("    Δ {v:.5e}").replace('.', ","))
                    .unwrap_or_default();
                text(
                    ui,
                    &format!("{}    {}{}", x.address, x.reason.label(l), delta),
                );
            }
        }
    }
}
