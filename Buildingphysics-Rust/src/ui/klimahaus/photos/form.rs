use super::*;
fn file(ui: &mut Ui, l: Lang, cfg: &Settings, scope: &str, d: &mut Draft) {
    if let Some(i) = d.previous {
        let Some(r) = records(cfg).get(i) else { return };
        pair(ui, l.t("Originaldatei", "File originale"), &r.name);
        if r.scope != scope {
            note(
                ui,
                l.t(
                    "Früherer Projektstand. Nur nach Prüfung erneut zuordnen.",
                    "Revisione precedente. Riassegnare solo dopo la verifica.",
                ),
                true,
            );
        }
        return;
    }
    #[cfg(windows)]
    {
        if row(
            ui,
            "kh-photo-files",
            "Folder",
            l.t("Dateien auswählen", "Scegli file"),
        ) {
            if let Some(files) = rfd::FileDialog::new()
                .add_filter(
                    l.t("Fotos und PDF", "Foto e PDF"),
                    &["pdf", "jpg", "jpeg", "png", "tif", "tiff"],
                )
                .pick_files()
            {
                d.files = files;
                d.files.sort();
                if d.code.trim().is_empty()
                    && let Some((code, n)) = d
                        .files
                        .first()
                        .and_then(|p| p.file_stem())
                        .and_then(|s| s.to_str())
                        .and_then(photos::parse)
                {
                    d.code = code.into();
                    d.number = n;
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        text(
            ui,
            l.t(
                "Lokale Dateien · ein Pfad je Zeile",
                "File locali · un percorso per riga",
            ),
        );
        if ui
            .add(
                egui::TextEdit::multiline(&mut d.paths)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            d.files = d
                .paths
                .lines()
                .map(|s| s.trim().trim_matches('"'))
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect();
            if d.code.trim().is_empty()
                && let Some((code, n)) = d
                    .files
                    .first()
                    .and_then(|p| p.file_stem())
                    .and_then(|s| s.to_str())
                    .and_then(photos::parse)
            {
                d.code = code.into();
                d.number = n;
            }
        }
    }
    if !d.files.is_empty() {
        let names = d
            .files
            .iter()
            .take(3)
            .filter_map(|p| p.file_name())
            .map(|n| n.to_string_lossy())
            .collect::<Vec<_>>()
            .join(", ");
        text(
            ui,
            &format!(
                "{} ×    {}{}",
                d.files.len(),
                names,
                if d.files.len() > 3 { " …" } else { "" }
            ),
        );
    }
    text(ui,l.t("PDF, TIF, JPG oder PNG. Bei mehreren Dateien zählt die Reihenfolge der Liste. Die Originalnamen bleiben erhalten.","PDF, TIF, JPG o PNG. Per più file vale l’ordine dell’elenco. I nomi originali restano invariati."));
}
fn anchor(ui: &mut Ui, l: Lang, index: &Index, d: &mut Draft) {
    let before = d.subject;
    ui.horizontal_wrapped(|ui| {
        for topic in [
            Subject::Detail,
            Subject::Position,
            Subject::Phase,
            Subject::Plant,
        ] {
            ui.selectable_value(&mut d.subject, topic, topic.label(l));
        }
    });
    if before != d.subject {
        if let Some(spot) = index.origin(before, &d.anchor) {
            d.filter = if d.subject == Subject::Position {
                spot.detail.clone()
            } else {
                String::new()
            };
            d.anchor = if d.subject == Subject::Detail {
                spot.detail.clone()
            } else {
                String::new()
            };
        } else {
            d.filter.clear();
            d.anchor.clear();
        }
        if d.code.to_ascii_uppercase().starts_with("KH-") {
            d.code.clear();
        }
    }
    if d.subject.fixed().is_some() {
        text(
            ui,
            l.t(
                "Eindeutige Bezeichnung aus der Projektplanung verwenden.",
                "Usare un codice univoco del progetto.",
            ),
        );
        return;
    }
    let position = d.subject == Subject::Position;
    ui.add(
        egui::TextEdit::singleline(&mut d.filter)
            .desired_width(f32::INFINITY)
            .hint_text(if position {
                l.t(
                    "Position, Detail, Raum oder Bauteil suchen",
                    "Cerca posizione, dettaglio, locale o elemento",
                )
            } else {
                l.t("Detailnummer suchen", "Cerca dettaglio")
            }),
    );
    let title = |spot: &photos::Spot| {
        if position {
            format!(
                "{}    /    {}    /    {}",
                spot.id,
                spot.detail,
                spot.surfaces
                    .iter()
                    .map(|id| photos::surface(id))
                    .collect::<Vec<_>>()
                    .join(" · ")
            )
        } else {
            spot.detail.clone()
        }
    };
    let selected = index
        .origin(d.subject, &d.anchor)
        .map(&title)
        .unwrap_or_else(|| l.t("Bitte auswählen", "Selezionare").to_owned());
    ComboBox::from_id_salt(("kh-photo-spot", position))
        .selected_text(selected)
        .width(ui.available_width() - 10.)
        .truncate()
        .height(270.)
        .show_ui(ui, |ui| {
            let mut seen = std::collections::BTreeSet::new();
            for s in &index.lines {
                let id = if position { &s.id } else { &s.detail };
                if !matches(&d.filter, &[&title(s), &s.rooms.join(" ")]) || !seen.insert(id) {
                    continue;
                }
                if ui
                    .selectable_value(&mut d.anchor, id.clone(), title(s))
                    .changed()
                {
                    if d.code.to_ascii_uppercase().starts_with("KH-") {
                        d.code.clear();
                    }
                }
            }
            if seen.is_empty() {
                text(ui, l.t("Kein Treffer", "Nessun risultato"));
            }
        });
    if let Some(spot) = index.origin(d.subject, &d.anchor) {
        if position {
            pair(ui, l.t("Räume", "Locali"), spot.rooms.join(" · "));
        } else {
            text(
                ui,
                l.t(
                    "Nur dem Typ zuordnen. Für einen konkreten Ort die Position wählen.",
                    "Associazione al solo tipo. Per un punto preciso scegliere la posizione.",
                ),
            );
        }
    }
}
impl Editor {
    pub(super) fn form(&mut self, ui: &mut Ui, r: Rect, cfg: &Settings, l: Lang) {
        let Some(d) = &mut self.editing else { return };
        panel(ui.painter(), r);
        let mut u = sub(ui, r.shrink(14.), "kh-photo-form");
        ScrollArea::vertical().id_salt(("kh-photo-editor",d.previous)).auto_shrink([false,false]).show(&mut u,|ui|{
       heading(ui,l.t("Aufnahmen zuordnen","Associazione foto"));
       file(ui,l,cfg,&self.scope,d);
       ui.add_space(6.);
       anchor(ui,l,&self.index,d);
       ui.add_space(6.);
       let code=if d.subject.fixed().is_some(){l.t("Projektcode","Codice progetto")}else{l.t("Anschlusscode · leer für die Detailnummer","Codice nodo · vuoto per il codice dettaglio")};
       field(ui,code,&mut d.code);
       ui.horizontal_wrapped(|ui|{
          text(ui,l.t("Erste Fotonummer","Primo numero foto"));
          ui.add(egui::DragValue::new(&mut d.number).range(1..=999999999).speed(1.).prefix("#"));
          text(ui,l.t("Maßband im Bild","Metro nella foto"));
          ui.selectable_value(&mut d.ruler,None,"–");
          ui.selectable_value(&mut d.ruler,Some(true),l.t("Ja","Sì"));
          ui.selectable_value(&mut d.ruler,Some(false),l.t("Nein","No"));
       });
       if let Ok(b)=d.binding(&self.index){
          let mut label=b.stem();
          if d.files.len()>1{label.push_str(&format!("  –  {}#{}",b.code,b.number as usize+d.files.len()-1));}
          pair(ui,l.t("Im Dossier","Nel dossier"),label);
       }else{
          text(ui,l.t("Beispiel für einen Anschlusscode mit Nummer   A.N1a#1","Esempio di codice e numero per un nodo   A.N1a#1"));
       }
       field(ui,l.t("Bemerkung zur Ausführung","Nota sull’esecuzione"),&mut d.note);
       text(ui,l.t("Katalogcode nur bei fachlich bestätigter Zuordnung verwenden. Materialdicken nach Möglichkeit mit angelegtem Maßband dokumentieren.","Usare il codice di catalogo dopo la verifica tecnica. Se possibile documentare gli spessori con il metro."));
    });
    }
}
