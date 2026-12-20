//! Local read-only preview. Edits use the existing per-variant audit draft.
use super::*;
use review::timber::wood::{self as model, Catalog, Line, Proposal, State, Term};

#[derive(Default)]
pub(super) struct Editor {
    pub active: bool,
    pub scroll: bool,
    tab: usize,
    filter: usize,
    cursor: usize,
    catalog: Option<Result<Catalog, String>>,
    preview: Option<(String, Proposal)>,
    message: String,
    #[cfg(not(windows))]
    path: String,
}
impl Editor {
    pub(super) fn start(&mut self) {
        self.active = true;
        self.tab = 0;
        self.scroll = true;
    }
    fn source(&mut self, ui: &mut Ui, l: Lang) {
        heading(ui, model::PRODUCT);
        ui.hyperlink_to(
            l.t(
                "Original bei der Agentur öffnen",
                "Apri originale sul sito dell’Agenzia",
            ),
            model::URL,
        );
        ui.add_space(6.);
        text(ui,l.t("Die App liest die unveränderte ZIP-Datei der Agentur lokal. Sie führt keine Makros aus. Das Werkzeug ist separat und wird nicht in die Projektmappe kopiert.",
       "L’app legge lo ZIP originale dell’Agenzia in locale, senza eseguire macro. Lo strumento è separato e non viene copiato nel fascicolo."));
        if let Some(Ok(_)) = &self.catalog {
            note(
                ui,
                l.t(
                    "Version und Prüfsumme stimmen überein.",
                    "Versione e impronta corrispondono.",
                ),
                false,
            );
        } else {
            note(
                ui,
                l.t(
                    "ZIP-Datei lokal hinterlegen oder die Umgebungsvariable KIONOV_KH_WOOD prüfen.",
                    "Salvare lo ZIP in locale o verificare la variabile KIONOV_KH_WOOD.",
                ),
                true,
            );
            #[cfg(not(windows))]
            field(
                ui,
                l.t("Pfad zur ZIP-Datei", "Percorso ZIP"),
                &mut self.path,
            );
            if row(
                ui,
                "kh-wood-install",
                "Plus",
                l.t("ZIP lokal hinterlegen", "Salva lo ZIP in locale"),
            ) {
                #[cfg(windows)]
                let file = rfd::FileDialog::new()
                    .add_filter(model::PRODUCT, &["zip"])
                    .pick_file();
                #[cfg(not(windows))]
                let file = Some(self.path.trim().trim_matches('"'))
                    .filter(|s| !s.is_empty() && !s.starts_with("//") && !s.contains("://"))
                    .map(PathBuf::from);
                if let Some(file) = file {
                    self.message = match model::install(&file) {
                        Ok(()) => String::new(),
                        Err(e) => e.to_string(),
                    };
                    self.reload();
                }
            }
            if !self.message.is_empty() {
                note(ui, &self.message, true);
            }
        }
        if let Ok(p) = model::local_path() {
            text(ui, &p.to_string_lossy());
        }
        if row(
            ui,
            "kh-wood-read",
            "History",
            l.t("Quelle erneut prüfen", "Verifica nuovamente la fonte"),
        ) {
            self.message.clear();
            self.reload();
        }
    }
    fn reload(&mut self) {
        self.catalog = Some(model::open().map(|b| b.catalog).map_err(|e| e.to_string()));
        self.preview = None;
    }
    fn overview(ui: &mut Ui, q: &Proposal, l: Lang) {
        let temp = q.status != model::Status::Calculated;
        note(ui, q.status.label(l), temp);
        pair(
            ui,
            l.t(
                "Angesetzt / ausgenommen / offen",
                "Inclusi / esclusi / aperti",
            ),
            format!("{}  /  {}  /  {}", q.selected, q.omitted, q.open),
        );
        if let Some(area) = q.area_m2 {
            pair(
                ui,
                if q.area_from_model {
                    l.t("E11 · Modellfläche", "E11 · area di modello")
                } else {
                    l.t("E11 · Eingabe", "E11 · valore inserito")
                },
                format!("{} m²", l.num(area, 4)),
            );
        }
        if let Some(t) = &q.totals {
            pair(
                ui,
                l.t(
                    "I48 · Eingebaute Masse je m²",
                    "I48 · massa in opera per m²",
                ),
                format!("{} kg/m²", l.num(t.kg_m2, 3)),
            );
            pair(
                ui,
                l.t("G · Eingebaute Masse", "G · massa in opera"),
                format!("{} kg", l.num(t.kg, 2)),
            );
            pair(
                ui,
                l.t("H · Trockenmasse", "H · massa secca"),
                format!("{} kg", l.num(t.dry_kg, 2)),
            );
            pair(
                ui,
                l.t("I41 · CO₂-Speicherung", "I41 · CO₂ stoccata"),
                format!("{} t", l.num(t.co2_t, 4)),
            );
            pair(
                ui,
                l.t("I45 · CO₂ je m²", "I45 · CO₂ per m²"),
                format!("{} t/m²", l.num(t.co2_t_m2, 6)),
            );
            pair(
                ui,
                l.t("Masse mit Modelldichten", "Massa con densità di modello"),
                format!("{} kg", l.num(t.model_kg, 2)),
            );
            if let Some(v) = q.delta_kg {
                pair(
                    ui,
                    l.t("Nachweis − Spalte G", "Documento − colonna G"),
                    format!("{} kg", l.num(v, 2)),
                );
            }
            heading(ui, l.t("Mengen nach Material", "Quantità per materiale"));
            for item in &t.materials {
                pair(
                    ui,
                    item.label.label(l),
                    format!(
                        "{} m³   ·   {} kg",
                        l.num(item.volume_m3, 3),
                        l.num(item.kg, 2)
                    ),
                );
            }
            text(ui,l.t("Die Berechnung verwendet die Dichten des CO₂-Tools. Im Export stehen die Eingaben für B4 bis H203 und die zugehörigen Modellpositionen.",
            "Il calcolo usa le densità del CO₂-Tool. L’esportazione contiene gli input da B4 a H203 e le posizioni di modello."));
        }
        if !q.confirmed_area {
            text(
                ui,
                l.t(
                    "Die Bezugsfläche ist noch zu prüfen.",
                    "La superficie di riferimento è da verificare.",
                ),
            );
        }
        text(ui,l.t("Masse und Herkunft unter Messwerte separat belegen. Die Modellrechnung bestätigt keine Förderfähigkeit.",
       "Documentare a parte massa e provenienza in Misure. Il calcolo del modello non conferma il diritto al bonus."));
    }

    fn edit(
        ui: &mut Ui,
        l: Lang,
        q: &Line,
        choices: &mut model::Choices,
        catalog: Option<&Catalog>,
    ) {
        let state = q.status(choices);
        let mut option = match state {
            State::Open | State::Stale => 0,
            State::Incomplete | State::Selected => 1,
            State::Omitted => 2,
        };
        let title = q
            .name
            .split_once(" / ")
            .map(|(de, it)| l.t(de, it))
            .unwrap_or(&q.name);
        heading(ui, &format!("{}  ·  {}", q.material, title));
        text(
            ui,
            &format!(
                "{} m² × {} % × {} mm    /    {} m³",
                l.num(q.area_m2, 3),
                l.num(100. * q.fraction, 2),
                l.num(q.thickness_m * 1000., 2),
                l.num(q.volume_m3(), 5)
            ),
        );
        if state == State::Stale {
            note(
                ui,
                l.t(
                    "Die Zuordnung ist veraltet. Neu prüfen oder entfernen.",
                    "Associazione non aggiornata. Verificarla di nuovo o rimuoverla.",
                ),
                true,
            );
            if row(
                ui,
                "kh-wood-remove",
                "minus",
                l.t(
                    "Alte Zuordnung entfernen",
                    "Elimina associazione precedente",
                ),
            ) {
                choices.remove(&q.key);
            }
        }
        if chip(
            ui,
            &[
                l.t("Offen", "Aperto"),
                l.t("Zuordnen", "Associa"),
                l.t("Ausnehmen", "Escludi"),
            ],
            &mut option,
            "kh-wood-mode",
        ) {
            match option {
                0 => {
                    choices.remove(&q.key);
                }
                1 => {
                    choices.insert(q.key.clone(), q.decide(Some(q.start())));
                }
                _ => {
                    choices.insert(q.key.clone(), q.decide(None));
                }
            }
        }
        if option != 1 {
            return;
        }
        let Some(catalog) = catalog else {
            note(
                ui,
                l.t(
                    "Unter Quelle die Originaldatei wählen.",
                    "Selezionare il file originale in Fonte.",
                ),
                true,
            );
            return;
        };
        let Some(mapping) = choices.get_mut(&q.key).and_then(|d| d.treatment.as_mut()) else {
            return;
        };
        let before = mapping.clone();
        let mut pick = |id: &str, caption: &str, items: &[Term], v: &mut u8| {
            text(ui, caption);
            let empty = l.t("Auswählen", "Seleziona");
            let name = items
                .get(usize::from(*v).wrapping_sub(1))
                .map(|t| t.label(l))
                .unwrap_or(empty);
            let w = ui.available_width() - 12.;
            egui::ComboBox::from_id_salt(id)
                .width(w)
                .height(224.)
                .selected_text(name)
                .truncate()
                .show_ui(ui, |ui| {
                    ui.set_width((w - 32.).max(40.));
                    ui.selectable_value(v, 0, empty);
                    for (j, m) in items.iter().enumerate() {
                        let k = (j + 1) as u8;
                        if id == "B" && !q.component_allowed(k) {
                            continue;
                        }
                        let name = m.label(l);
                        ui.selectable_value(v, k, name).on_hover_text(name);
                    }
                })
                .response
                .on_hover_text(name);
        };
        pick(
            "B",
            l.t("B · Bauteil", "B · elemento"),
            &catalog.components,
            &mut mapping.component,
        );
        pick(
            "E",
            l.t("E · Funktion der Schicht", "E · funzione dello strato"),
            &catalog.layers,
            &mut mapping.layer,
        );
        pick(
            "F",
            l.t("F · Material laut CO₂-Tool", "F · materiale CO₂-Tool"),
            &catalog.materials,
            &mut mapping.material,
        );
        if before != *mapping {
            mapping.checked = false;
        }
        let possible = q.compatible(mapping);
        if !possible {
            if mapping.component != 0 && mapping.material != 0 && mapping.layer != 0 {
                note(ui,l.t("Bauteil, Schichtfunktion und Material passen nicht zusammen. Die anzurechnende Menge muss positiv sein.",
                "Elemento, funzione e materiale non sono compatibili. La quantità deve essere positiva."),true);
            }
            return;
        }
        if matches!(mapping.layer, 3 | 4) {
            note(ui,l.t("Eine Bekleidung nur ansetzen, wenn sie für die tragende Wand konstruktiv erforderlich ist.",
          "Includere il rivestimento soltanto se necessario alla parete portante."),true);
        }
        if matches!(mapping.layer, 5 | 6) {
            text(
                ui,
                l.t(
                    "Nur für Dämmung der Gebäudehülle nach Anlage 11.",
                    "Solo per isolanti dell’involucro ai sensi dell’allegato 11.",
                ),
            );
        }
        ui.checkbox(
            &mut mapping.checked,
            l.t(
                "Verwendung nach Anlage 11 geprüft · im Modell ansetzen",
                "Uso verificato secondo l’allegato 11 · includi nel modello",
            ),
        );
    }

    fn positions(&mut self, ui: &mut Ui, l: Lang, report: &Proposal, choices: &mut model::Choices) {
        if chip(
            ui,
            &[
                l.t("Alle", "Tutti"),
                l.t("Offen", "Aperti"),
                l.t("Angesetzt", "Inclusi"),
                l.t("Ausgenommen", "Esclusi"),
            ],
            &mut self.filter,
            "kh-wood-filter",
        ) {
            self.cursor = 0;
        }
        let mut positions = vec![];
        for (index, e) in report.entries.iter().enumerate() {
            let state = e.line.status(choices);
            let class = match state {
                State::Selected => 2,
                State::Omitted => 3,
                _ => 1,
            };
            if self.filter == 0 || self.filter == class {
                positions.push((index, state));
            }
        }
        if positions.is_empty() {
            text(
                ui,
                l.t("Keine passende Schicht.", "Nessuno strato corrispondente."),
            );
        } else {
            let describe = |j: usize| {
                let (index, state) = positions[j];
                let line = &report.entries[index].line;
                let name = line
                    .name
                    .split_once(" / ")
                    .map(|(de, it)| l.t(de, it))
                    .unwrap_or(&line.name);
                format!(
                    "{}   ·   {} {}   ·   {}.{}   {}    /    {}",
                    line.product,
                    l.t("Geschoss", "Piano"),
                    line.floor,
                    line.layer,
                    line.path,
                    name,
                    state.label(l)
                )
            };
            let mut j = positions
                .iter()
                .position(|(idx, _)| *idx == self.cursor)
                .unwrap_or_else(|| {
                    positions
                        .partition_point(|(idx, _)| *idx < self.cursor)
                        .min(positions.len() - 1)
                });
            ui.horizontal(|ui| {
                if ui.button(l.t("Zurück", "Precedente")).clicked() {
                    j = j.checked_sub(1).unwrap_or(positions.len() - 1);
                }
                ui.strong(format!("{} / {}", j + 1, positions.len()));
                if ui.button(l.t("Weiter", "Successivo")).clicked() {
                    j = (j + 1) % positions.len();
                }
            });
            let width = (ui.available_width() - 14.).max(60.);
            egui::ComboBox::from_id_salt("kh-wood-line")
                .width(width)
                .height(240.)
                .selected_text(describe(j))
                .truncate()
                .show_ui(ui, |ui| {
                    ui.set_width((width - 28.).max(40.));
                    for k in 0..positions.len() {
                        let text = describe(k);
                        ui.selectable_value(&mut j, k, text.as_str())
                            .on_hover_text(text);
                    }
                });
            self.cursor = positions[j].0;
            let item = &report.entries[self.cursor];
            let catalog = self.catalog.as_ref().and_then(|r| r.as_ref().ok());
            ui.push_id(&item.line.key, |ui| {
                Self::edit(ui, l, &item.line, choices, catalog)
            });
        }
        if !report.unassigned.is_empty() {
            note(
                ui,
                &format!(
                    "{}   ·   {}",
                    l.t("Positionen ohne Aufbau", "Posizioni senza stratigrafia"),
                    report.unassigned.len()
                ),
                true,
            );
        }
        for key in &report.unknown {
            if choices.contains_key(key)
                && row(
                    ui,
                    &format!("kh-wood-old-{key}"),
                    "minus",
                    &format!(
                        "{}   ·   {key}",
                        l.t(
                            "Entfallene Position entfernen",
                            "Rimuovi posizione non più presente"
                        )
                    ),
                )
            {
                choices.remove(key);
            }
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        s: &Study,
        draft: &mut review::Audit,
        run: &Run,
        cfg: &Settings,
    ) {
        if row(
            ui,
            "kh-wood-back",
            "back",
            l.t("Zurück zu Geschossen und Bonus", "Torna a piani e bonus"),
        ) {
            self.active = false;
            self.scroll = true;
            return;
        }
        if self.catalog.is_none() {
            self.reload();
        }
        if chip(
            ui,
            &[
                l.t("Holzmengen", "Quantità"),
                l.t("Schichten", "Strati"),
                l.t("Quelle", "Fonte"),
            ],
            &mut self.tab,
            "kh-wood-tabs",
        ) {
            self.scroll = true;
        }
        if self.tab == 2 {
            self.source(ui, l);
            return;
        }
        let Some(applied) = run.result.review.wood.as_ref() else {
            note(ui,l.t("Holzbau zuerst übernehmen. Beim nächsten Rechenlauf werden die Positionen ermittelt.",
          "Applicare prima la costruzione in legno. Il prossimo calcolo determinerà le posizioni."),true);
            return;
        };
        if self.tab == 1 {
            self.positions(ui, l, applied, &mut draft.wood);
        }
        let area = review::timber::summary(&run.plan.wood_levels, draft, cfg.surfaces_confirmed);
        let stamp = |a: &review::Audit| {
            crate::store::fingerprint(&(
                &a.wood,
                &a.wood_levels,
                a.value("wood_kg"),
                a.value("wood_area"),
            ))
        };
        let key = stamp(draft);
        let changed = key != stamp(&cfg.audit);
        if self.preview.as_ref().is_some_and(|(k, _)| *k != key) {
            self.preview = None;
        }
        if self.tab == 0 {
            if let Some((_, q)) = &self.preview {
                heading(ui, l.t("Vorschau der Eingaben", "Anteprima dei dati"));
                Self::overview(ui, q, l);
            } else if !changed {
                Self::overview(ui, applied, l);
            } else {
                note(ui,l.t("Zuordnung oder Bezugsfläche geändert. Vorschau berechnen oder die Eingaben übernehmen.",
               "Associazione o superficie modificata. Calcolare l’anteprima o applicare i dati."),true);
            }
        }
        if self.catalog.as_ref().is_some_and(|s| s.is_err()) {
            if row(
                ui,
                "kh-wood-get",
                "Folder",
                l.t("Lokale Quelle prüfen", "Verifica la fonte locale"),
            ) {
                self.tab = 2;
                self.scroll = true;
            }
        } else if (!draft.wood.is_empty() || changed)
            && row(
                ui,
                "kh-wood-preview",
                "History",
                l.t("Vorschau berechnen", "Calcola anteprima"),
            )
        {
            self.preview = Some((
                key,
                Proposal::from_case(&s.project, s.case(), &run.plan.wood_levels, &area, draft),
            ));
            self.tab = 0;
            self.scroll = true;
        }
    }
}
