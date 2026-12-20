use super::*;
use kh::solar::pvgis::{self, Source};
impl Draft {
    pub(super) fn resource(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        cfg: &Settings,
        s: &Study,
        run: Option<&Run>,
    ) {
        heading(
            ui,
            l.t("Standortertrag mit PVGIS", "Resa del sito con PVGIS"),
        );
        text(ui,l.t("JSON aus PVGIS für ein fest montiertes, netzgekoppeltes System laden. Die App liest die Datei lokal und prüft Jahreswert und Monate. Für das Verfahren zusätzlich den Originalnachweis unter Anforderungen zuordnen.","Caricare il JSON PVGIS di un impianto fisso connesso alla rete. L’app legge il file in locale e controlla anno e mesi. Per la pratica allegare anche il documento originale nei requisiti."));
        #[cfg(not(windows))]
        ui.add(
            TextEdit::singleline(&mut self.path)
                .desired_width(f32::INFINITY)
                .hint_text(l.t(
                    "Lokaler Pfad zur JSON-Datei",
                    "Percorso locale del file JSON",
                )),
        );
        if row(
            ui,
            "pv-resource-open",
            "Folder",
            l.t("PVGIS-Datei wählen", "Scegli file PVGIS"),
        ) {
            #[cfg(windows)]
            let file = rfd::FileDialog::new()
                .add_filter("PVGIS", &["json"])
                .pick_file();
            #[cfg(not(windows))]
            let file = Some(self.path.trim().trim_matches('"'))
                .filter(|v| !v.is_empty() && !v.starts_with("//") && !v.contains("://"))
                .map(PathBuf::from);
            if let Some(path) = file {
                match Source::register(&path) {
                    Ok(v) => {
                        self.data.pvgis = Some(v);
                        self.cached = None;
                        self.error.clear();
                    }
                    Err(e) => self.error = e.to_string(),
                }
            }
        }
        if self.data.pvgis.is_some()
            && ui
                .button(l.t("Zuordnung entfernen", "Rimuovi associazione"))
                .clicked()
        {
            self.cached = None;
            self.data.pvgis = None;
            self.request = false;
        }
        ui.checkbox(
            &mut self.request,
            l.t("Ertragsausnahme prüfen", "Verifica deroga per resa"),
        );
        if let Some(v) = cfg.audit.value("solar_yield") {
            pair(
                ui,
                l.t("Manuell erfasst", "Inserito a mano"),
                num(l, Some(v), 4, "kWh/kWp"),
            );
        }
        if let Some(link) = &self.data.pvgis {
            let stored = run.and_then(|r| r.result.review.solar.as_ref());
            let orientation = self
                .data
                .arrays
                .iter()
                .find(|f| f.kind == Kind::Pv)
                .map(|a| (a.tilt, a.azimuth))
                .or_else(|| {
                    stored
                        .filter(|v| v.pv)
                        .and_then(|v| v.cell("G44").zip(v.cell("G43")))
                });
            let station = run.is_some_and(|r| {
                kh::methods::location(&s.project, &r.result) == kh::methods::Location::Same
            });
            let key = store::fingerprint(&(
                link,
                orientation,
                station,
                &s.project.site,
                cfg.audit.value("solar_yield"),
            ));
            if self.cached.as_ref().is_none_or(|(id, _)| id != &key) {
                self.cached = Some((
                    key,
                    link.verify(
                        &s.project.site,
                        station,
                        orientation,
                        cfg.audit.value("solar_yield"),
                    ),
                ));
            }
            if let Some((_, data)) = &self.cached {
                display_source(ui, l, data, stored);
            }
            if ui
                .button(l.t("Datei erneut prüfen", "Ricontrolla il file"))
                .clicked()
            {
                self.cached = None;
            }
        } else {
            text(ui,l.t("Kein PVGIS-Export zugeordnet. Der spezifische Ertrag aus ProCasaClima wird nicht für die Ausnahme verwendet.","Nessun file PVGIS associato. La resa specifica del programma non è usata per la deroga."));
        }
    }
}
fn display_source(ui: &mut Ui, l: Lang, c: &pvgis::Check, model: Option<&Balance>) {
    note(ui, c.state(l), !c.matches() || c.orientation.is_none());
    if let Some(r) = &c.report {
        pair(
            ui,
            l.t("PVGIS · Standortertrag", "PVGIS · Resa specifica"),
            num(l, Some(r.specific), 3, "kWh/kWp"),
        );
        if let Some(v) = model.filter(|x| x.pv) {
            pair(
                ui,
                "ProCasaClima 1.3.7 · N65",
                num(l, v.cell("N65"), 3, "kWh/kWp"),
            );
        }
        for (label, k) in [("Art. 4.6", 800.), ("Nature 1.2", 900.)] {
            let result = if !c.matches() {
                l.t("Zu prüfen", "Da verificare")
            } else if r.specific < k {
                l.t("Darunter", "Inferiore")
            } else {
                l.t("Grenze erreicht oder überschritten", "Pari o superiore")
            };
            pair(ui, &format!("{label}   <  {} kWh/kWp", l.num(k, 0)), result);
        }
        pair(
            ui,
            l.t("Standort", "Località"),
            format!("{}°   ·   {}°", l.num(r.lat, 6), l.num(r.lon, 6)),
        );
        pair(
            ui,
            l.t("Abstand zum Projekt", "Distanza dal progetto"),
            num(l, c.distance_m, 1, "m"),
        );
        pair(
            ui,
            l.t("Azimut und Neigung", "Azimut e inclinazione"),
            format!("{}° / {}°", l.num(r.azimuth, 2), l.num(r.tilt, 2)),
        );
        pair(ui, l.t("Montage", "Montaggio"), &r.mounting);
        pair(
            ui,
            l.t("Anlage und Verluste", "Impianto e perdite"),
            format!("{} kWp   /   {} %", l.num(r.kw, 3), l.num(r.loss, 2)),
        );
        pair(
            ui,
            l.t("Zeitraum", "Periodo"),
            format!("{}  ·  {}–{}", r.database, r.first, r.last),
        );
        if r.optimal || !r.horizon {
            note(
                ui,
                l.t(
                    "Optimierung der Winkel oder fehlenden Abschattungshorizont prüfen.",
                    "Verificare ottimizzazione degli angoli o assenza dell’orizzonte.",
                ),
                true,
            );
        }
    }
    text(ui, &format!("SHA-256    {}", c.source.sha256));
    text(ui,l.t("Die Prüfsumme belegt die Zuordnung zur gewählten Datei. Herkunft, Montageart und Annahmen bleiben fachlich zu prüfen.","L’impronta collega il file selezionato. Verificare origine, tipo di montaggio e ipotesi."));
}
