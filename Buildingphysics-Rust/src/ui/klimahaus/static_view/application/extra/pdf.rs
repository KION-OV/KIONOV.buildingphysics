use super::*;
impl Extra {
    pub(super) fn copy(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        k: Kind,
        s: &mut Sheet,
        a: &Application,
        fields: &kh::Fields,
        issue: &mut String,
    ) {
        let Ok((hash, url)) = sup::original(k) else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(l.t("Original herunterladen", "Scarica originale"), url);
            ui.label(format!("SHA-256   {}…", &hash[..12]))
                .on_hover_text(&hash);
        });
        text(ui,l.t("Das leere Original einmal lokal auswählen. Unterschriften und Einwilligungen bleiben offen.","Selezionare una volta il modulo vuoto in locale. Firme e consensi restano vuoti."));
        let ready = *self.ready.entry(k).or_insert_with(|| sup::registered(k));
        if ready {
            let mut copy = s.form.is_some();
            if ui
                .checkbox(
                    &mut copy,
                    if k.word() {
                        l.t(
                            "DOCX-Entwurf in die Projektmappe aufnehmen",
                            "Includi bozza DOCX nel dossier",
                        )
                    } else {
                        l.t(
                            "PDF-Kopie in die Projektmappe aufnehmen",
                            "Includi copia PDF nel dossier",
                        )
                    },
                )
                .changed()
            {
                s.form = copy.then_some(hash.clone());
            }
        } else if s.form.is_some() {
            note(
                ui,
                l.t(
                    "Das verknüpfte Original fehlt oder wurde verändert.",
                    "L’originale associato manca o è stato modificato.",
                ),
                true,
            );
            if ui
                .button(l.t("Verknüpfung lösen", "Scollega modulo"))
                .clicked()
            {
                s.form = None;
            }
        }
        #[cfg(not(windows))]
        let path = self.paths.entry(k).or_default();
        #[cfg(not(windows))]
        field(ui, l.t("Pfad zum Original", "Percorso originale"), path);
        if row(
            ui,
            "supplement-source",
            "Folder",
            if k.word() {
                l.t("Leeres DOCX wählen", "Scegli DOCX vuoto")
            } else {
                l.t("Leeres PDF wählen", "Scegli PDF vuoto")
            },
        ) {
            #[cfg(windows)]
            let file = rfd::FileDialog::new()
                .add_filter(k.format(), &[k.extension()])
                .pick_file();
            #[cfg(not(windows))]
            let file = Some(path.trim().trim_matches('"'))
                .filter(|v| !v.is_empty() && !v.starts_with("//") && !v.contains("://"))
                .map(PathBuf::from);
            if let Some(path) = file {
                match sup::register(k, &path) {
                    Ok(sha) => {
                        self.ready.insert(k, true);
                        s.form = Some(sha);
                        issue.clear();
                    }
                    Err(e) => *issue = e.to_string(),
                }
            }
        }
        if s.form.is_some() {
            let r = sup::assess(k, s, a, fields);
            if r.may_fill() {
                pair(ui, l.t("Entwurf", "Bozza"), k.output());
                text(ui,l.t("Nach dem Übernehmen die Projektmappe mit Belegen erstellen. Vor dem Versand alle Felder der Arbeitskopie prüfen.","Dopo aver applicato i dati generare il dossier con allegati. Verificare tutti i campi della bozza prima dell’invio."));
            } else {
                note(
                    ui,
                    l.t(
                        "Angaben unter Prüfung abgleichen, um die Arbeitskopie zu erstellen.",
                        "Controllare i dati nella verifica per creare la bozza.",
                    ),
                    true,
                );
                if ui.button(l.t("Zur Prüfung", "Vai alla verifica")).clicked() {
                    self.view = 1;
                }
            }
        }
        ui.add_space(5.);
        text(ui,l.t("Projekt und Formular können personenbezogene Daten enthalten. Kein automatischer Versand.","Progetto e modulo possono contenere dati personali. Nessun invio automatico."));
    }
}
