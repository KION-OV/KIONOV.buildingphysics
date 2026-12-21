//! Compare the current variant directly with one XLSX. Keep the results
//! separate from the import check and from the application evidence.
use super::*;
use kh::exchange::proof::{self, Report as Proof, Status as State};

#[derive(Default)]
pub(super) struct View {
    pub(super) open: bool,
    path: String,
    job: Option<Job<Proof>>,
    report: Option<Proof>,
    error: String,
    output: Option<PathBuf>,
    selection: Selection,
    show_hourly: bool,
}
impl View {
    pub(super) fn working(&self) -> bool {
        self.job.is_some()
    }

    pub(super) fn render(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        s: &Study,
        t: &Arc<Template>,
        stamp: &str,
    ) {
        if let Some(res) = poll(ui, &mut self.job) {
            match res {
                Ok(r)
                    if r.model_sha256 == stamp
                        && r.variant == s.case().name
                        && r.template_sha256 == t.sha256 =>
                {
                    self.selection.show_all = r.open_count() == 0;
                    self.show_hourly = false;
                    self.report = Some(r);
                }
                Ok(_) => {
                    self.error = l
                        .t(
                            "Variante, Vorlage oder Stand geändert.",
                            "Variante, modello o revisione cambiata.",
                        )
                        .into()
                }
                Err(msg) => self.error = msg,
            }
        }
        if self.working() {
            heading(
                ui,
                l.t("Export wird geprüft", "Verifica del file esportato"),
            );
            text(ui, &s.case().name);
            return;
        }
        if row(
            ui,
            "kh-xlsx-back",
            "back",
            l.t(
                "Zurück zu ProCasaClima und XLSX",
                "Torna a ProCasaClima e XLSX",
            ),
        ) {
            *self = Self::default();
            ui.ctx().request_repaint();
            return;
        }
        heading(ui, l.t("Entwurf und Export", "Progetto ed esportazione"));
        if self.report.as_ref().is_some_and(|r| {
            r.model_sha256 != stamp || r.variant != s.case().name || r.template_sha256 != t.sha256
        }) {
            *self = Self {
                open: true,
                ..Self::default()
            };
            self.error = l
                .t(
                    "Den geänderten Stand erneut prüfen.",
                    "Ripetere la verifica dopo la modifica.",
                )
                .into();
        }
        let Some(r) = &self.report else {
            pair(ui, l.t("Variante", "Variante"), &s.case().name);
            text(ui,l.t("Die Prüfung vergleicht Eingaben mit der exportierten XLSX. Projekt und Belege bleiben unverändert. Für die Ergebnisprüfung die XLSM im Excel-Abgleich verwenden.",
            "La verifica confronta i dati del progetto con il file XLSX esportato. Progetto e documenti restano invariati. Per i risultati usare il confronto Excel con il file XLSM."));
            #[cfg(windows)]
            if row(
                ui,
                "kh-proof-pick",
                "Folder",
                l.t("XLSX wählen", "Seleziona XLSX"),
            ) && let Some(file) = rfd::FileDialog::new()
                .add_filter("ProCasaClima", &["xlsx"])
                .pick_file()
            {
                self.path = file.to_string_lossy().to_string();
                self.error.clear();
            }
            field(ui, l.t("Pfad zur XLSX", "Percorso XLSX"), &mut self.path);
            let name = self.path.trim().trim_matches('"');
            if !self.error.is_empty() {
                note(ui, &self.error, true);
            }
            if !name.is_empty()
                && action(
                    ui,
                    "kh-proof-check",
                    l.t("Export prüfen", "Verifica esportazione"),
                    "FileSpreadsheet",
                    true,
                )
            {
                if name.starts_with("//") || name.starts_with(r"\\") || name.contains("://") {
                    self.error = l
                        .t("Eine lokale Datei wählen.", "Selezionare un file locale.")
                        .into();
                    return;
                }
                let study = s.clone();
                let t = t.clone();
                let file = PathBuf::from(name);
                self.error.clear();
                match work(move || proof::compare(&t, &study, &study.case().name, &file)) {
                    Ok(job) => self.job = Some(job),
                    Err(msg) => self.error = msg,
                }
                ui.ctx().request_repaint();
            }
            return;
        };
        let report = &r.audit;
        pair(
            ui,
            &format!("{} · {}", r.variant, report.layout.label(l)),
            &report.project,
        );
        let counts = format!(
            "{} {}   /   {} {}   /   {} {}   /   {} {}",
            report.fields,
            if report.fields == 1 {
                l.t("Eingabe", "dato")
            } else {
                l.t("Eingaben", "dati")
            },
            report.different.len(),
            if report.different.len() == 1 {
                l.t("Abweichung", "differenza")
            } else {
                l.t("Abweichungen", "differenze")
            },
            report.unmapped.len(),
            if report.unmapped.len() == 1 {
                l.t("ohne Zuordnung", "non associato")
            } else {
                l.t("ohne Zuordnung", "non associati")
            },
            report.errors.len(),
            if report.errors.len() == 1 {
                l.t("Fehler in XLSX", "errore in XLSX")
            } else {
                l.t("Fehler in XLSX", "errori in XLSX")
            }
        );
        note(ui, &counts, r.open_count() > 0);
        hourly(ui, l, &r.local_hourly, &mut self.show_hourly);
        if let Some(path) = &self.output {
            text(ui, &path.display().to_string());
        } else if row(
            ui,
            "kh-proof-save",
            "FileSpreadsheet",
            l.t(
                "Prüfbericht lokal speichern · CSV und JSON",
                "Salva verifica in locale · CSV e JSON",
            ),
        ) {
            let base = store::local().join("KlimaHaus");
            let dir = base.join(format!("Export-{}", store::unique()));
            match std::fs::create_dir_all(&base)
                .map_err(anyhow::Error::from)
                .and_then(|_| r.write(&dir))
            {
                Ok(()) => {
                    self.output = Some(dir);
                    self.error.clear();
                }
                Err(e) => self.error = format!("{e:#}"),
            }
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        let pick = &mut self.selection;
        pick.search(ui, l, ui.make_persistent_id("kh-proof-search"));
        if row(
            ui,
            "kh-proof-filter",
            "Search",
            if pick.show_all {
                l.t(
                    "Nur Abweichungen und offene Felder",
                    "Solo differenze e dati da verificare",
                )
            } else {
                l.t("Alle verglichenen Felder", "Tutti i campi confrontati")
            },
        ) {
            pick.show_all = !pick.show_all;
            pick.page = 0;
        }
        let filter = pick.filter.trim().to_lowercase();
        let items: Vec<_> = r
            .rows
            .iter()
            .filter(|v| pick.show_all || v.status.attention())
            .filter(|item| filter.is_empty() || includes(item, report.layout, &filter, l))
            .collect();
        let count = items.len();
        let first = pick.first(ui, l, count);
        for item in items.into_iter().skip(first).take(PAGE_SIZE) {
            tag(ui, item.status.label(l));
            text(
                ui,
                &format!(
                    "{}  →  {}",
                    item.model.as_deref().unwrap_or("–"),
                    item.xlsx.as_deref().unwrap_or("–")
                ),
            );
            let sent = item
                .error
                .clone()
                .unwrap_or_else(|| labelled(item, &item.sent, l));
            let original = labelled(item, &item.original, l);
            let name = if item.decoded.is_some() {
                format!("  ·  {}", value(&item.decoded, l))
            } else {
                String::new()
            };
            text(
                ui,
                &format!(
                    "{}   {original}   →   XLSX   {sent}{name}",
                    l.t("Entwurf", "Progetto")
                ),
            );
            let hint = item.hint(report.layout, l);
            if !hint.is_empty() {
                note(ui, hint, item.status != State::Unmapped);
            }
            ui.separator();
        }
        if count == 0 {
            text(
                ui,
                l.t(
                    "Keine Einträge in dieser Auswahl.",
                    "Nessun dato per questa selezione.",
                ),
            );
        }
        text(ui, &format!("XLSX   ·   SHA-256   {}", report.sha256));
        text(
            ui,
            &format!(
                "{}   ·   SHA-256   {}",
                l.t("Eingaben", "Dati"),
                r.input_sha256
            ),
        );
    }
}

fn hourly(ui: &mut Ui, l: Lang, local: &proof::hourly::Local, show: &mut bool) {
    use proof::hourly::Basis;
    note(
        ui,
        &local.summary(l),
        matches!(&local.basis, Basis::Unavailable),
    );
    text(ui, proof::hourly::advice(l));
    let Basis::Station {
        vs_template,
        values,
    } = &local.basis
    else {
        return;
    };
    let label = if *show {
        l.t("Stundenklima ausblenden", "Nascondi clima orario")
    } else {
        l.t("Stundenklima vergleichen", "Confronta clima orario")
    };
    if row(ui, "kh-proof-climate", "FileSpreadsheet", label) {
        *show = !*show;
    }
    if !*show {
        return;
    }
    if let Some(profile) = &vs_template.profile {
        text(ui, &profile.summary(l));
    }
    text(ui, l.t(
        "Zwei lokale Rechnungen mit denselben Projekteingaben. Vorlage → Station · Differenz aus ungerundeten Werten.",
        "Due calcoli locali con gli stessi dati del progetto. Modello → stazione · differenza sui valori non arrotondati.",
    ));
    let num = |v: Option<f64>| v.map(|x| l.num(x, 2)).unwrap_or_else(|| "–".into());
    // Keep the summary short on narrow screens. The report also includes
    // energy shares, PV surplus and the individual cost components.
    for id in [
        "primary",
        "co2",
        "global_cost",
        "heat",
        "cool",
        "dehumidification",
        "cool_total",
        "pv_used",
        "pv_export",
    ] {
        let Some(v) = values.get(id) else { continue };
        let Some(m) = kh::metrics().iter().find(|m| m.id == id) else {
            continue;
        };
        let value = format!(
            "{} → {}   ·   {} {}",
            num(v.template),
            num(v.station),
            v.change(l),
            v.unit
        );
        if ui.available_width() < 520. {
            heading(ui, m.label(l));
            text(ui, &value);
        } else {
            pair(ui, m.label(l), value);
        }
    }
    if let Some(profile) = &vs_template.profile {
        text(
            ui,
            &format!(
                "{} · SHA-256   {}",
                profile.source.station, profile.source.sha256
            ),
        );
    }
    ui.separator();
}

fn labelled(item: &proof::Item, input: &Option<Input>, l: Lang) -> String {
    if let Some(Input::Number(n)) = input {
        match item.model.as_deref() {
            Some(proof::SOLAR_AREA) => return format!("{} m²", value(input, l)),
            Some(proof::RATE) if (*n * 100.).is_finite() => {
                return format!("{} %", value(&Some(Input::Number(*n * 100.)), l));
            }
            _ => {}
        }
    }
    value(input, l)
}

fn includes(item: &proof::Item, layout: kh::exchange::Layout, filter: &str, l: Lang) -> bool {
    let has = |s: &str| s.to_lowercase().contains(filter);
    item.model.as_deref().is_some_and(has)
        || item.xlsx.as_deref().is_some_and(has)
        || item.error.as_deref().is_some_and(has)
        || has(item.hint(layout, l))
        || has(item.status.label(l))
        || [&item.original, &item.sent, &item.decoded]
            .into_iter()
            .any(|v| v.is_some() && (has(&value(v, l)) || has(&labelled(item, v, l))))
}

#[cfg(test)]
impl App {
    pub(crate) fn test_export_file(&mut self, path: PathBuf) -> anyhow::Result<()> {
        let sent = &mut self.climate.local.handover.imported.sent;
        anyhow::ensure!(
            sent.open && sent.report.is_none() && !sent.working(),
            "XLSX"
        );
        sent.path = path.to_string_lossy().to_string();
        Ok(())
    }
}
