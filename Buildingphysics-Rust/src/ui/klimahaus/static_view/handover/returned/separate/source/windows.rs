//! Windows-only hand-off to the operator's open, blank 1.3.7 project.
//! The official picker stays visible. The optional original comparison
//! can reload the station and fill missing labels. No trust or save action.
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
    pub added: usize,
    error: String,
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
                l.t(
                    "Klimastation und Texte mit dem Original abgleichen",
                    "Confronta stazione e testi con l’originale",
                ),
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
            pair(ui, l.t("Standort", "Località"), weather.summary(l));
            text(ui, l.t(
                "Bleibt nach IMPORTA das Stundenklima der Vorlage stehen, lädt ProCasaClima die Station über den unveränderten Höhenversatz neu. KIONOV prüft jede der 8.760 Stunden.",
                "Se dopo IMPORTA rimangono i dati orari del modello, ProCasaClima ricarica la stazione con lo stesso dislivello. KIONOV verifica tutte le 8.760 ore.",
            ));
        }
        let available = plan.available();
        if available < 154 {
            note(
                ui,
                &format!(
                    "{} · {} / 154",
                    l.t("Im Original verfügbar", "Disponibili nell’originale"),
                    available
                ),
                true,
            );
        }
        text(ui, l.t(
            "KIONOV prüft alle Eingaben und 154 Ergebnisfelder. Leere Ergebnisse und Excel-Fehler müssen mit dem Original übereinstimmen. Ergänzt werden nur fehlende Bauteilnamen und leere Originaltexte.",
            "KIONOV verifica tutti i dati e 154 campi di risultato. I valori vuoti e gli errori Excel devono coincidere con l’originale. Vengono completati solo i nomi mancanti delle strutture e i testi vuoti dell’originale.",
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

fn added_count(log: &[u8], required: usize) -> anyhow::Result<usize> {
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
    let changed = parts[1].parse::<usize>()?;
    ensure!(changed <= required, "IMPORTA · Texte / Testi");
    Ok(changed)
}

pub(super) fn run(
    t: &Template,
    xlsx: &Path,
    pin: &str,
    target: &Path,
    original: Option<&Original>,
    progress: excel::Progress,
) -> anyhow::Result<usize> {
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
    let call = (|| -> anyhow::Result<usize> {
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
            return added_count(&log, o.plan.labels.len() + o.plan.empty.len());
        }
        Ok(0)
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
        let variant = std::env::var("KIONOV_KH_DESIGN_VARIANT")?;
        ensure!(matches!(variant.as_str(), "A" | "B"), "A / B");
        let target = PathBuf::from(std::env::var_os("KIONOV_KH_DESIGN_RECIPIENT").context("XLSM")?);
        let xlsx = PathBuf::from(std::env::var_os("KIONOV_KH_DESIGN_EXPORT").context("XLSX")?);
        let pin = std::env::var("KIONOV_KH_DESIGN_SHA256")?;
        let t = Template::load(None)?;
        let r = route::check(&t, &xlsx)?;
        ensure!(
            r.excel_import
                && r.project == format!("KIONOV Hof Entwurf {variant}")
                && r.export_sha256 == pin
                && xlsx.file_name().and_then(|s| s.to_str())
                    == Some(format!("{}_EXPORT.xlsx", r.project).as_str())
                && target.file_name().and_then(|s| s.to_str())
                    == Some(format!("KIONOV Hof Empfang {variant}.xlsm").as_str())
                && store::file_hash(&target)? == t.sha256,
            "Entwurf · ESPORTA / IMPORTA"
        );
        // Preserve the macro result without any optional text completions.
        let added = run(&t, &xlsx, &pin, &target, None, excel::Progress::default())?;
        assert_eq!(added, 0);
        println!("BP-DESIGN-IMPORTA-{variant} {} {} OK", r.direct, r.decoded);
        Ok(())
    }

    #[test]
    fn text_import_requires_a_complete_excel_report() {
        assert_eq!(added_count(b"IMPORTA-TEXT 7 6 154\r\n", 7).unwrap(), 6);
        for x in [
            "",
            "IMPORTA-TEXT 7 6 153",
            "IMPORTA-TEXT 7 8 154",
            "IMPORTA-TEXT 8 6 154",
            "IMPORTA-TEXT 7 7 154\nIMPORTA-TEXT 7 7 154",
        ] {
            assert!(added_count(x.as_bytes(), 7).is_err());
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
        let count = run(
            &t,
            &xlsx,
            &r.export_sha256,
            &target,
            Some(&original),
            excel::Progress::default(),
        )?;
        assert_eq!(count, if v == "A" { 7 } else { 8 });
        println!("BP-IMPORTA-{v} {} {count} 154 OK", r.direct);
        Ok(())
    }
}
