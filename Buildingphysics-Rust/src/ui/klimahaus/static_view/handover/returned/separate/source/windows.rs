//! Windows-only hand-off to the operator's open, blank 1.3.7 project.
//! The official picker stays visible. The optional original comparison
//! can reload the station and restore verified labels and missing F2 inputs.
//! No trust or save action.
use super::super::super::super::{bridge_command, excel};
use super::*;
use anyhow::{Context, ensure};

use kh::exchange::companion::texts;
#[derive(Clone)]
pub(super) struct Original {
    pub file: PathBuf,
    pub plan: texts::ImportTexts,
}

#[derive(Default)]
pub(super) struct TextReview {
    pub enabled: bool,
    choice: SelectionPath,
    pub job: Option<Job<Original>>,
    pub ready: Option<Original>,
    error: String,
}

fn template_climate(ui: &mut Ui, l: Lang) {
    note(ui, l.t(
        "Das Original verwendet die Klimawerte der Vorlage. Beim Import wird keine Station neu geladen. Nach dem Speichern alle 8.760 Stunden mit dem Original vergleichen.",
        "L’originale usa i dati climatici del modello. L’importazione non ricarica una stazione. Dopo il salvataggio confrontare tutte le 8.760 ore con l’originale.",
    ), true);
}

impl TextReview {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        t: &Arc<Template>,
        xlsx: &Path,
        r: &route::Inspection,
    ) -> bool {
        if let Some(result) = poll(ui, &mut self.job) {
            match result {
                Ok(v) => self.ready = Some(v),
                Err(e) => self.error = e,
            }
            ui.ctx().request_repaint();
        }
        if self.job.is_some() {
            text(
                ui,
                l.t(
                    "Original wird lokal mit dem Export verglichen …",
                    "Confronto locale tra originale ed esportazione in corso…",
                ),
            );
            return false;
        }
        if !self.enabled {
            if row(
                ui,
                "kh-text-enable",
                "FileSpreadsheet",
                if r.slab_bridge {
                    l.t(
                        "Bodenplatte, Klima und Texte abgleichen",
                        "Confronta pavimento, clima e testi",
                    )
                } else {
                    l.t(
                        "Klimastation und Texte mit dem Original abgleichen",
                        "Confronta stazione e testi con l’originale",
                    )
                },
            ) {
                self.enabled = true;
                ui.ctx().request_repaint();
                return false;
            }
            return true;
        }
        if row(
            ui,
            "kh-text-skip",
            "FileSpreadsheet",
            l.t(
                "Zurück zu IMPORTA ohne Ergänzungen",
                "Torna a IMPORTA senza integrazioni",
            ),
        ) {
            *self = Self::default();
            ui.ctx().request_repaint();
            return false;
        }
        let folder = t
            .path
            .parent()
            .and_then(Path::parent)
            .map(|p| p.join("project"));
        if choose(
            ui,
            &mut self.choice,
            "xlsm",
            l.t("Original zur XLSX", "Originale del file XLSX"),
            folder.as_deref(),
        ) {
            self.error.clear();
            self.ready = None;
            if let Some(file) = value(&self.choice) {
                let t = t.clone();
                let path = xlsx.to_owned();
                let pin = r.export_sha256.clone();
                match work(move || {
                    validate(&file, "xlsm", "XLSM")?;
                    let plan = texts::prepare(&t, &path, &file, &pin)?;
                    Ok(Original { file, plan })
                }) {
                    Ok(job) => self.job = Some(job),
                    Err(e) => self.error = e,
                }
            }
            ui.ctx().request_repaint();
            return false;
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        let Some(ref source) = self.ready else {
            text(ui,l.t("Das ursprünglich exportierte Projekt wählen. Die App prüft die Eingaben und Ergebnisse vor dem Import.",
                "Scegliere il progetto originale esportato. L’app verifica i dati e i risultati prima dell’importazione."));
            return false;
        };
        let plan = &source.plan;
        let n = plan.labels.len() + plan.empty.len();
        pair(
            ui,
            l.t("Zu prüfende Textfelder", "Campi di testo da verificare"),
            n.to_string(),
        );
        if let Some(weather) = &plan.weather {
            text(ui, &weather.summary(l));
            text(ui, l.t(
                "Bleibt nach IMPORTA das Stundenklima der Vorlage stehen, lädt ProCasaClima die Station über den unveränderten Höhenversatz neu. KIONOV prüft jede der 8.760 Stunden.",
                "Se dopo IMPORTA rimangono i dati orari del modello, ProCasaClima ricarica la stazione con lo stesso dislivello. KIONOV verifica tutte le 8.760 ore.",
            ));
        } else {
            template_climate(ui, l);
        }
        if let Some(slab) = &plan.slab {
            heading(ui, l.t("Bodenplatte F2", "Pavimento F2"));
            text(ui, l.t(
                "IMPORTA kann diese Felder auf Vorlagenwerten belassen. KIONOV prüft vor der Ergänzung 154 Zwischenwerte und vergleicht danach alle 154 Ergebnisse mit dem Original.",
                "IMPORTA può lasciare questi campi ai valori del modello. KIONOV controlla 154 valori intermedi prima dell’integrazione e poi confronta tutti i 154 risultati con l’originale.",
            ));
            for (key, v) in &slab.values {
                let addr = key.rsplit('!').next().unwrap_or(key);
                let label = match addr {
                    "G6" => l.t("Leitfähigkeit · W/(m·K)", "Conduttività · W/(m·K)"),
                    "G7" => l.t("Wärmekapazität · MJ/(m³·K)", "Capacità termica · MJ/(m³·K)"),
                    "K14" => l.t("ψ-Wert", "Valore ψ"),
                    "L14" => l.t("Brückenlänge · m", "Lunghezza ponte · m"),
                    _ => l.t("Bezeichnung", "Denominazione"),
                };
                let source = if matches!(addr, "K14" | "L14") {
                    "XLSX + XLSM"
                } else {
                    "XLSM"
                };
                pair(
                    ui,
                    &format!("{addr} · {label}"),
                    format!("{} · {source}", v.display()),
                );
            }
        }
        if plan.available() < 154 {
            heading(
                ui,
                l.t("Ergebnisfelder im Original", "Risultati nell’originale"),
            );
            show_results(ui, l, plan);
        }
        text(ui, l.t(
            "KIONOV ergänzt nur die hier gezeigten fehlenden Eingaben und prüft alle Eingabefelder. Alle 154 Ergebnisfelder einschließlich Leerwerten und Excel-Fehlern müssen mit dem Original übereinstimmen.",
            "KIONOV completa soltanto i dati mancanti indicati qui e verifica tutti i campi di input. Tutti i 154 risultati, compresi i valori vuoti e gli errori Excel, devono coincidere con l’originale.",
        ));
        ui.collapsing(l.t("Textfelder anzeigen", "Mostra campi di testo"), |ui| {
            for (k, v) in &plan.labels {
                pair(ui, k, v);
            }
            for k in &plan.empty {
                pair(ui, k, l.t("Leerer Text", "Testo vuoto"));
            }
        });
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Climate {
    Matched,
    Reloaded,
}

#[derive(Default)]
pub(super) struct Receipt {
    added: usize,
    slab_added: usize,
    climate: Option<Climate>,
}

impl Receipt {
    fn parse(log: &[u8], required: usize, weather: bool, slab: usize) -> anyhow::Result<Self> {
        let s = std::str::from_utf8(log)?;
        let mut lines = s
            .lines()
            .filter_map(|line| line.strip_prefix("IMPORTA-TEXT "));
        let parts = lines
            .next()
            .context("IMPORTA · Texte / Testi")?
            .split_ascii_whitespace()
            .collect::<Vec<_>>();
        ensure!(
            lines.next().is_none()
                && parts.len() == 3
                && parts[0].parse::<usize>()? == required
                && parts[2] == "154",
            "IMPORTA · Textabgleich / Confronto testi"
        );
        let added = parts[1].parse::<usize>()?;
        ensure!(added <= required, "IMPORTA · Texte / Testi");

        let mut lines = s.lines().filter(|s| s.starts_with("IMPORTA-CLIMA"));
        let climate = match (weather, lines.next(), lines.next()) {
            (false, None, None) => None,
            (true, Some("IMPORTA-CLIMA 8760 MATCHED"), None) => Some(Climate::Matched),
            (true, Some("IMPORTA-CLIMA 8760 RELOADED"), None) => Some(Climate::Reloaded),
            _ => anyhow::bail!("IMPORTA · Klima / Clima · 8760"),
        };
        let mut lines = s.lines().filter(|s| s.starts_with("IMPORTA-SLAB"));
        let slab_added = match (slab, lines.next(), lines.next()) {
            (0, None, None) => 0,
            (2..=5, Some(line), None) if line == format!("IMPORTA-SLAB {slab} 0 154") => 0,
            (2..=5, Some(line), None) if line == format!("IMPORTA-SLAB {slab} {slab} 154") => slab,
            _ => anyhow::bail!("IMPORTA · F2 · 154"),
        };
        Ok(Self {
            added,
            climate,
            slab_added,
        })
    }

    pub(super) fn show(&self, ui: &mut Ui, l: Lang, original: Option<&Original>) {
        if let Some(source) = original {
            let plan = &source.plan;
            if let (Some(station), Some(climate)) = (&plan.weather, self.climate) {
                let mode = match climate {
                    Climate::Matched => l.t("Bereits passend", "Già corretti"),
                    Climate::Reloaded => l.t("Neu geladen", "Ricaricati"),
                };
                pair(
                    ui,
                    l.t("Stundenklima", "Dati climatici orari"),
                    format!("{mode} · 8.760 h"),
                );
                text(
                    ui,
                    &format!(
                        "{} · {} {} m",
                        station.source.station,
                        l.t("Höhenkorrektur", "Correzione di quota"),
                        l.num(station.correction_m, 2)
                    ),
                );
            } else if plan.weather.is_none() {
                template_climate(ui, l);
            }
            pair(
                ui,
                l.t("Ergänzte Texte", "Testi integrati"),
                self.added.to_string(),
            );
            if let Some(slab) = &plan.slab {
                pair(
                    ui,
                    l.t("Ergänzte F2-Felder", "Campi F2 integrati"),
                    format!("{} / {}", self.slab_added, slab.values.len()),
                );
            }
            heading(
                ui,
                l.t(
                    "154 Ergebnisfelder geprüft",
                    "154 campi di risultato verificati",
                ),
            );
            show_results(ui, l, plan);
        } else {
            note(ui, l.t(
                "Der Ortsname allein bestätigt die Klimadaten nicht. Prüfen Sie die Stundenwerte und die Bauteilnamen vor dem Speichern.",
                "Il nome della località non conferma i dati climatici. Controllare i dati orari e i nomi delle strutture prima di salvare.",
            ), true);
        }
        note(ui, l.t(
            "Die direkt zugeordneten Eingaben stimmen überein. Das Zielprojekt in Excel prüfen und am selben Ort speichern. Danach die gespeicherten Dateien vergleichen.",
            "I dati associati direttamente coincidono. Verificare il progetto in Excel e salvarlo nello stesso percorso. Poi confrontare i file salvati.",
        ), false);
    }
}

fn show_results(ui: &mut Ui, l: Lang, plan: &texts::ImportTexts) {
    let count = plan.available();
    pair(
        ui,
        l.t("Verfügbare Werte", "Valori disponibili"),
        count.to_string(),
    );
    if count == 154 {
        return;
    }
    pair(
        ui,
        l.t("Leere Ergebnisse", "Risultati vuoti"),
        (plan.results.len() - count).to_string(),
    );
    pair(
        ui,
        l.t("Excel-Fehler", "Errori Excel"),
        plan.errors.len().to_string(),
    );
    ui.collapsing(l.t("Betroffene Zellen", "Celle interessate"), |ui| {
        for (addr, value) in &plan.results {
            if matches!(value, Input::Text(s) if s.is_empty()) {
                pair(ui, addr, l.t("Leer", "Vuoto"));
            }
        }
        for (addr, code) in &plan.errors {
            pair(ui, addr, code);
        }
    });
}

pub(super) fn check_saved(
    t: &Template,
    files: Files,
    original: &str,
    export: &str,
    l: Lang,
) -> anyhow::Result<(Report, Files)> {
    validate(&files.original, "xlsm", l.t("Original", "Originale"))?;
    validate(&files.export, "xlsx", l.t("Export", "Esportazione"))?;
    validate(&files.imported, "xlsm", l.t("Import", "Importazione"))?;
    let pin = store::file_hash(&files.imported)?;
    ensure!(
        pin != t.sha256,
        "{}",
        l.t(
            "Das Zielprojekt ist auf der Festplatte noch leer. In Excel prüfen und am selben Ort speichern.",
            "Il progetto su disco è ancora vuoto. Controllarlo in Excel e salvarlo nello stesso percorso."
        )
    );
    let unchanged = || -> anyhow::Result<bool> {
        Ok(store::file_hash(&files.original)? == original
            && store::file_hash(&files.export)? == export
            && store::file_hash(&files.imported)? == pin
            && store::file_hash(&t.path)? == t.sha256)
    };
    let changed = l.t(
        "Eine Datei hat sich seit der Prüfung geändert. Die drei Dateien erneut auswählen.",
        "Un file è cambiato dopo la verifica. Selezionare di nuovo i tre file.",
    );
    ensure!(unchanged()?, "{changed}");
    let report = imported::compare_with(t, Some(&files.original), &files.export, &files.imported)?;
    ensure!(
        report.template_sha256 == t.sha256
            && report.export_sha256 == export
            && report.import_sha256 == pin
            && report
                .roundtrip
                .as_ref()
                .is_some_and(|r| r.original_sha256 == original)
            && unchanged()?,
        "{changed}"
    );
    Ok((report, files))
}

pub(super) fn run(
    t: &Template,
    xlsx: &Path,
    pin: &str,
    target: &Path,
    original: Option<&Original>,
    progress: excel::Progress,
) -> anyhow::Result<Receipt> {
    validate(xlsx, "xlsx", "XLSX")?;
    validate(target, "xlsm", "XLSM")?;
    let r = route::check(t, xlsx)?;
    ensure!(
        r.excel_import && r.layout == kh::exchange::Layout::Excel && r.export_sha256 == pin,
        "ESPORTA · Excel · 17"
    );
    if let Some(o) = original {
        validate(&o.file, "xlsm", "XLSM")?;
        ensure!(
            o.plan.export_sha256 == pin
                && o.plan.project == r.project
                && store::file_hash(&o.file)? == o.plan.original_sha256,
            "Original geändert / Originale modificato"
        );
    }
    let empty = kh::EmptyProject::for_import(t, target, &r.project, &r.export_sha256)?;
    let checked = serde_json::to_vec(&empty)?;
    let bits = r
        .expected
        .iter()
        .filter_map(|(name, v)| v.number().map(|n| (name, format!("{:016X}", n.to_bits()))))
        .collect::<std::collections::BTreeMap<_, _>>();
    let title = target
        .file_stem()
        .and_then(|s| s.to_str())
        .context("XLSM")?;
    let plan = serde_json::to_vec(&serde_json::json!({
        "schema":"kionov.klimahaus.excel-import/1",
        "Version":kh::VERSION,
        "Vorlage":t.sha256,
        "Layout":r.layout,
        "Ziel":title,
        "Variante":r.project,
        "Modell":r.export_sha256,
        "XLSX":xlsx,
        "Original":original.map(|o| &o.file),
        "Texte":original.map(|o| &o.plan),
        "Eingaben":r.expected,
        "Zahlen64":bits,
    }))?;
    let dir = store::local()
        .join("KlimaHaus")
        .join(format!("IMPORTA-{}", store::unique()));
    let mut cmd = bridge_command(&dir, target)?;
    let file = dir.join("Import.json");
    let blank = dir.join("Startwerte.json");
    store::write(&file, &plan)?;
    let call = (|| -> anyhow::Result<Receipt> {
        store::write(&blank, &checked)?;
        cmd.arg("-Abgleich")
            .arg(&blank)
            .arg("-AbgleichSHA256")
            .arg(store::hash(&checked))
            .arg("-Plan")
            .arg(&file)
            .arg("-PlanSHA256")
            .arg(store::hash(&plan))
            .arg("-ProjektSHA256")
            .arg(&empty.source_sha256)
            .arg("-Aktion")
            .arg(if original.is_some() {
                "ImportMitText"
            } else {
                "Import"
            });
        progress.run(&mut cmd, &dir)?;
        ensure!(
            store::file_hash(xlsx)? == pin && store::file_hash(target)? == t.sha256,
            "IMPORTA · SHA-256"
        );
        if let Some(o) = original {
            ensure!(
                store::file_hash(&o.file)? == o.plan.original_sha256,
                "Original · SHA-256"
            );
            let log = store::read(&dir.join("Excel.log"), 4)?;
            return Receipt::parse(
                &log,
                o.plan.labels.len() + o.plan.empty.len(),
                o.plan.weather.is_some(),
                o.plan.slab.as_ref().map_or(0, |s| s.values.len()),
            );
        }
        Ok(Receipt::default())
    })();
    // Discard only the two literal sets produced by this invocation.
    for path in [&file, &blank] {
        if path.try_exists()? {
            std::fs::remove_file(path)?;
        }
    }
    call
}

#[cfg(test)]
mod tests {
    use super::*;
    // Use real, verified XLSX/XLSM inputs and a replayed bridge response.
    // No action in Excel, including saving, is performed by this UI test.
    impl crate::ui::App {
        pub(crate) fn test_saved_design_import(&self, pins: &[String]) -> anyhow::Result<()> {
            let view = &self.climate.local.files;
            let report = view.check.report.as_ref().context("saved files")?;
            let a = report.roundtrip.as_ref().context("IMPORTA")?;
            ensure!(report.export_sha256 == pins[0] && a.original_sha256 == pins[1]);
            ensure!(report.import_sha256 == pins[2] && a.changed == 0);
            ensure!((a.equal, a.errors, a.empty, a.different) == (145, 6, 3, 0));
            ensure!(a.weather.as_ref().is_some_and(|w| w.matches()));
            Ok(())
        }

        pub(crate) fn test_import_receipt(
            &mut self,
            original: PathBuf,
            target: PathBuf,
            log: &[u8],
        ) -> anyhow::Result<()> {
            let t = Template::load(None)?;
            let view = &mut self.climate.local.files;
            let file = value(&view.export).context("XLSX")?;
            let review = &mut view.paired.source;
            let r = review.result.as_ref().context("IMPORTA")?;
            ensure!(r.excel_import && !review.working());
            let plan = texts::prepare(&t, &file, &original, &r.export_sha256)?;
            ensure!(plan.available() == 145 && plan.errors.len() == 6);
            let files = Files {
                original: original.clone(),
                export: file,
                imported: target.clone(),
            };
            let mut unsaved = files.clone();
            unsaved.imported = t.path.clone();
            let check = |paths, a: &str, b: &str| {
                check_saved(&t, paths, a, b, Lang::De)
                    .err()
                    .context("unexpected match")
            };
            let a = &plan.original_sha256;
            let b = &plan.export_sha256;
            ensure!(check(unsaved, a, b)?.to_string().contains("noch leer"));
            ensure!(check(files.clone(), b, b)?.to_string().contains("geändert"));
            ensure!(check(files, a, a)?.to_string().contains("geändert"));
            let receipt = Receipt::parse(
                log,
                plan.labels.len() + plan.empty.len(),
                plan.weather.is_some(),
                plan.slab.as_ref().map_or(0, |s| s.values.len()),
            )?;
            review.texts.ready = Some(Original {
                file: original,
                plan,
            });
            review.target = Some(target.clone());
            review.import = Some(work(move || Ok((target, receipt))).map_err(anyhow::Error::msg)?);
            Ok(())
        }
    }

    #[test]
    #[ignore = "interactive test only, needs the exact open synthetic project and operator confirmation in Excel"]
    fn operator_import_into_new_marker_project() -> anyhow::Result<()> {
        let t = Template::load(None)?;
        let target = PathBuf::from(std::env::var_os("KIONOV_KH_OPEN_MARKER").context("empty")?);
        let xlsx = PathBuf::from(std::env::var_os("KIONOV_KH_MARKER_3").context("ESPORTA")?);
        let r = route::check(&t, &xlsx)?;
        assert_eq!(r.project, "KIONOV Hof R Kontrolle A");
        assert_eq!(target.file_stem().unwrap(), r.project.as_str());
        assert_eq!(r.costs, 1965);
        assert!(r.excel_import);
        run(
            &t,
            &xlsx,
            &r.export_sha256,
            &target,
            None,
            excel::Progress::default(),
        )?;
        Ok(())
    }

    #[test]
    #[ignore = "interactive IMPORTA, only in a freshly registered synthetic recipient"]
    fn operator_import_design_export() -> anyhow::Result<()> {
        import_sample("DESIGN", "Entwurf", "Empfang")
    }

    #[test]
    #[ignore = "interactive IMPORTA, only in a freshly registered synthetic F2 recipient"]
    fn operator_import_f2_export() -> anyhow::Result<()> {
        import_sample("F2", "F2 Probe", "F2 Import")
    }

    fn import_sample(id: &str, sender: &str, recipient: &str) -> anyhow::Result<()> {
        let key = |suffix: &str| format!("KIONOV_KH_{id}_{suffix}");
        let variant = std::env::var(key("VARIANT"))?;
        ensure!(matches!(variant.as_str(), "A" | "B"), "A / B");
        let target = PathBuf::from(std::env::var_os(key("RECIPIENT")).context("XLSM")?);
        let xlsx = PathBuf::from(std::env::var_os(key("EXPORT")).context("XLSX")?);
        let pin = std::env::var(key("SHA256"))?;
        let t = Template::load(None)?;
        let r = route::check(&t, &xlsx)?;
        ensure!(
            r.excel_import
                && r.project == format!("KIONOV Hof {sender} {variant}")
                && r.export_sha256 == pin
                && xlsx.file_name().and_then(|s| s.to_str())
                    == Some(format!("{}_EXPORT.xlsx", r.project).as_str())
                && target.file_name().and_then(|s| s.to_str())
                    == Some(format!("KIONOV Hof {recipient} {variant}.xlsm").as_str())
                && store::file_hash(&target)? == t.sha256,
            "{sender} · ESPORTA / IMPORTA"
        );
        let original = if id == "F2" {
            let file =
                PathBuf::from(std::env::var_os(key(&format!("SOURCE_{variant}"))).context("F2")?);
            let plan = texts::prepare(&t, &xlsx, &file, &pin)?;
            ensure!(
                r.slab_bridge && plan.slab.as_ref().is_some_and(|s| s.values.len() == 5),
                "F2"
            );
            Some(Original { file, plan })
        } else {
            None
        };
        let receipt = run(
            &t,
            &xlsx,
            &pin,
            &target,
            original.as_ref(),
            excel::Progress::default(),
        )?;
        if id == "F2" {
            assert_eq!(receipt.slab_added, 5);
            assert_eq!(receipt.added, if variant == "A" { 7 } else { 8 });
            assert_eq!(receipt.climate, Some(Climate::Reloaded));
        } else {
            assert_eq!(receipt.added, 0);
            assert!(receipt.climate.is_none());
        }
        println!("BP-{id}-IMPORTA-{variant} {} {} OK", r.direct, r.decoded);
        Ok(())
    }

    #[test]
    fn text_import_requires_a_complete_excel_report() {
        let receipt = |log: &str, weather| Receipt::parse(log.as_bytes(), 7, weather, 0);
        let text = "IMPORTA-TEXT 7 6 154\r\n";
        let result = receipt(text, false).unwrap();
        assert_eq!(result.added, 6);
        assert!(result.climate.is_none());
        let slab = |log: &str| Receipt::parse(format!("{text}{log}").as_bytes(), 7, false, 5);
        assert_eq!(slab("IMPORTA-SLAB 5 5 154").unwrap().slab_added, 5);
        assert_eq!(slab("IMPORTA-SLAB 5 0 154").unwrap().slab_added, 0);
        for extra in [
            "",
            "IMPORTA-SLAB 5 4 154",
            "IMPORTA-SLAB 4 4 154",
            "IMPORTA-SLAB 5 5 153",
            "IMPORTA-SLAB 5 5 154\nIMPORTA-SLAB 5 5 154",
        ] {
            assert!(slab(extra).is_err());
        }
        assert!(receipt(&format!("{text}IMPORTA-SLAB 5 5 154"), false).is_err());
        for x in [
            "",
            "IMPORTA-TEXT 7 6 153",
            "IMPORTA-TEXT 7 8 154",
            "IMPORTA-TEXT 8 6 154",
            "IMPORTA-TEXT 7 7 154\nIMPORTA-TEXT 7 7 154",
        ] {
            assert!(receipt(x, false).is_err());
        }
        let existing = format!("{text}IMPORTA-CLIMA 8760 MATCHED\n");
        let reloaded = format!("{text}IMPORTA-CLIMA 8760 RELOADED\r\n");
        assert_eq!(
            receipt(&existing, true).unwrap().climate,
            Some(Climate::Matched)
        );
        assert_eq!(
            receipt(&reloaded, true).unwrap().climate,
            Some(Climate::Reloaded)
        );
        assert!(receipt(&reloaded, false).is_err());
        assert!(receipt(text, true).is_err());
        for extra in [
            "IMPORTA-CLIMA 8759 MATCHED",
            "IMPORTA-CLIMA 8760 UNKNOWN",
            "IMPORTA-CLIMA 8760 MATCHED extra",
            "IMPORTA-CLIMA 8760 RELOADED\nIMPORTA-CLIMA 8760 MATCHED",
        ] {
            assert!(receipt(&format!("{text}{extra}"), true).is_err());
        }
    }

    #[test]
    #[ignore = "interactive, explicit test only in an empty registered synthetic project"]
    fn operator_import_with_original_texts() -> anyhow::Result<()> {
        let v = std::env::var("KIONOV_KH_TEXT_VARIANT")?;
        ensure!(v == "A" || v == "B", "A / B");
        let getter = |name: &str| -> anyhow::Result<PathBuf> {
            Ok(std::env::var_os(format!("KIONOV_KH_{name}_{v}"))
                .context("example")?
                .into())
        };
        let t = Template::load(None)?;
        let target = getter("OPEN_TEXT")?;
        let xlsx = getter("MACRO")?;
        let file = getter("HEAT_R_SOURCE")?;
        let r = route::check(&t, &xlsx)?;
        assert_eq!(r.project, format!("KIONOV Hof R Solar {v}"));
        assert_eq!(
            target.file_stem().unwrap().to_str(),
            Some(format!("KIONOV Hof R Abgleich {v}").as_str())
        );
        let plan = texts::prepare(&t, &xlsx, &file, &r.export_sha256)?;
        let original = Original { file, plan };
        let receipt = run(
            &t,
            &xlsx,
            &r.export_sha256,
            &target,
            Some(&original),
            excel::Progress::default(),
        )?;
        let count = receipt.added;
        assert_eq!(count, if v == "A" { 7 } else { 8 });
        println!("BP-IMPORTA-{v} {} {count} 154 OK", r.direct);
        Ok(())
    }
}
