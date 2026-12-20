use super::*;
impl Draft {
    pub(super) fn original(&mut self, ui: &mut Ui, l: Lang, cfg: &Settings, run: &Run) {
        let Some(c) = self.data.code else {
            note(
                ui,
                l.t(
                    "Zuerst das Verfahren auswählen.",
                    "Selezionare prima la procedura.",
                ),
                false,
            );
            if ui
                .button(l.t("Zusatzblätter öffnen", "Apri moduli aggiuntivi"))
                .clicked()
            {
                self.tab = 6;
            }
            return;
        };
        tag(ui, &format!("{}   ·   {}", c.id(), c.title(l)));
        if !c.standard() {
            note(ui,l.t("B3 erfordert das besondere Ansuchen für Bestandsgebäude in Klasse G. Es hat eigene Erklärungen und Versandwege.","B3 richiede il modulo specifico per edifici esistenti in classe G, con dichiarazioni e modalità di invio proprie."),false);
            if ui.button(l.t("B3 ausfüllen", "Compila B3")).clicked() {
                self.to_sheet(Kind::B3);
            }
            if ui
                .button(l.t("B3 und ZIP vorbereiten", "Prepara B3 e ZIP"))
                .clicked()
            {
                self.to_sheet(Kind::B3);
                self.extra.view = 2;
            }
            if let Some(url) = kh::review::source_url("1039") {
                ui.hyperlink_to(l.t("Ansuchen B3 öffnen", "Apri domanda B3"), url);
            }
            return;
        }
        if c == Code::B4
            && ui
                .button(l.t("Fragebogen B4 ergänzen", "Integra questionario B4"))
                .clicked()
        {
            self.to_sheet(Kind::B4);
        }
        let Ok((hash, url)) = app::original() else {
            return;
        };
        let report = self.report(cfg, run);
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(
                format!(
                    "{}   ·   {FORM_VERSION}",
                    l.t("Original herunterladen", "Scarica originale")
                ),
                url,
            );
            ui.label(format!("SHA-256   {}…", &hash[..12]))
                .on_hover_text(&hash);
        });
        text(ui,l.t("Für die bearbeitbare Kopie das leere PDF der Agentur einmal lokal auswählen. Das Original bleibt unverändert.","Per la copia modificabile selezionare una volta il PDF vuoto dell’Agenzia. L’originale resta invariato."));
        let ready = *self.available.get_or_insert_with(app::registered);
        if ready {
            let mut active = self.data.form.is_some();
            if ui
                .checkbox(
                    &mut active,
                    l.t(
                        "PDF-Kopie in die Projektmappe aufnehmen",
                        "Includi copia PDF nel dossier",
                    ),
                )
                .changed()
            {
                self.data.form = active.then_some(hash.clone());
            }
        } else if self.data.form.is_some() {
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
                self.data.form = None;
            }
        }
        #[cfg(not(windows))]
        field(
            ui,
            l.t("Pfad zum Original", "Percorso originale"),
            &mut self.path,
        );
        if row(
            ui,
            "kh-application-register",
            "Folder",
            l.t("Leeres PDF wählen", "Scegli PDF vuoto"),
        ) {
            #[cfg(windows)]
            let file = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .pick_file();
            #[cfg(not(windows))]
            let file = Some(self.path.trim().trim_matches('"'))
                .filter(|v| !v.is_empty() && !v.starts_with("//") && !v.contains("://"))
                .map(PathBuf::from);
            if let Some(f) = file {
                match app::register(&f) {
                    Err(e) => self.issue = e.to_string(),
                    Ok(hash) => {
                        self.data.form = Some(hash);
                        self.available = Some(true);
                        self.issue.clear();
                    }
                }
            }
        }
        ui.checkbox(
            &mut self.data.archive,
            l.t(
                "Unsignierte ZIP-Arbeitskopie erstellen",
                "Crea bozza ZIP non firmata",
            ),
        );
        if self.data.archive {
            text(ui,l.t("Das ZIP enthält zugeordnete Belege der Antragsphase. Bei fehlenden Freigaben kommen PDF-Entwürfe von Ansuchen, Plänen und Details in einen eigenen Unterordner.","Lo ZIP comprende gli allegati associati alla domanda. Le bozze PDF di richiesta, tavole e dettagli senza approvazione sono raccolte in una sottocartella."));
        }
        if self.data.form.is_some() && self.dirty() {
            note(
                ui,
                l.t(
                    "Entwurf übernehmen und Projektmappe mit Belegen erstellen.",
                    "Applicare la bozza e generare il dossier con allegati.",
                ),
                false,
            );
        }
        if report.form_ready {
            pair(ui, l.t("PDF-Entwurf", "Bozza PDF"), "Belege / Ansuchen");
        }
        if !report.missing_fields.is_empty() || !report.invalid_fields.is_empty() {
            ui.add_space(10.);
            tag(ui, l.t("Noch zu bearbeiten", "Da completare"));
            let mut last = None;
            for &f in report.missing_fields.iter().chain(&report.invalid_fields) {
                if last != Some(f.group()) {
                    if last.is_some() {
                        ui.add_space(3.);
                    }
                    last = Some(f.group());
                }
                if ui
                    .link(format!("{}   ·   {}", f.group().title(l), f.label(l)))
                    .clicked()
                {
                    self.tab = match f.group() {
                        Group::Project | Group::Schedule => 1,
                        Group::Technician | Group::Contact => 2,
                        _ => 3,
                    };
                }
            }
        }
        ui.add_space(10.);
        tag(
            ui,
            l.t("Zum Abgleich vor dem Versand", "Controlli prima dell’invio"),
        );
        text(ui, &self.data.subject(&run.plan.fields, l));
        ui.label("technicaldp@pec.agenziacasaclima.it");
        text(ui, app::instructions(l));
        note(ui,l.t("Die Kopie enthält personenbezogene Angaben. Unterschrift und Versand erfolgen außerhalb der App.","La copia contiene dati personali. Firma e invio avvengono fuori dall’app."),false);
    }
}
