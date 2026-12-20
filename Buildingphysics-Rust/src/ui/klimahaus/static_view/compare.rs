use super::*;
use crate::study::Study;
mod cells;
use std::collections::BTreeMap;
#[derive(Clone)]
struct Source {
    stamp: String,
    template: String,
    path: PathBuf,
    sha: String,
}
#[derive(Default)]
pub(super) struct Sources(BTreeMap<String, Source>);
impl Sources {
    pub(super) fn stamp(&self) -> String {
        store::fingerprint(
            &self
                .0
                .iter()
                .map(|(key, v)| (key, &v.sha, &v.template, &v.path))
                .collect::<Vec<_>>(),
        )
    }
    pub(super) fn path(&self, name: &str) -> anyhow::Result<Option<&std::path::Path>> {
        let Some(item) = self.0.get(name) else {
            return Ok(None);
        };
        ensure!(
            store::file_hash(&item.path)? == item.sha,
            "Vergleichsmappe geändert / File modificato · {name}"
        );
        Ok(Some(&item.path))
    }
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }
    pub(super) fn paths(self) -> anyhow::Result<BTreeMap<String, PathBuf>> {
        let mut files = BTreeMap::new();
        for (name, item) in self.0 {
            ensure!(
                store::file_hash(&item.path)? == item.sha,
                "Vergleichsmappe geändert / File modificato · {name}"
            );
            files.insert(name, item.path);
        }
        Ok(files)
    }
}
use anyhow::{Context, ensure};
#[derive(Default)]
pub(super) struct Verify {
    #[cfg(not(windows))]
    path: String,
    job: Option<Job<(PathBuf, PathBuf, kh::Comparison)>>,
    pin: Option<Job<(String, kh::saved::Saved)>>,
    restored: String,
    sources: BTreeMap<String, Source>,
    result: Option<(PathBuf, kh::Comparison)>,
    view: usize,
    error: String,
}

impl Verify {
    pub(super) fn refresh(&mut self) {
        self.restored.clear();
        self.result = None;
    }
    pub(super) fn working(&self) -> bool {
        self.pin.is_some() || self.job.is_some()
    }
    pub(super) fn message(&self) -> &str {
        &self.error
    }
    pub(super) fn pinning(&self) -> bool {
        self.pin.is_some()
    }
    pub(super) fn take_saved(
        &mut self,
        ui: &Ui,
        stamp: &str,
        hold: bool,
    ) -> Option<kh::saved::Saved> {
        match poll(ui, &mut self.pin)? {
            Ok((key, value)) if key == stamp && !hold => Some(value),
            Ok(_) => {
                self.error = "Stand geändert / Versione cambiata".into();
                None
            }
            Err(e) => {
                self.error = e;
                None
            }
        }
    }
    pub(super) fn restore(
        &mut self,
        ui: &Ui,
        settings: &Settings,
        t: &Arc<Template>,
        run: &Arc<Run>,
    ) {
        if self.working() || self.restored == run.result.model_sha256 {
            return;
        }
        self.restored = run.result.model_sha256.clone();
        self.error.clear();
        let Some(link) = settings.reference.clone() else {
            return;
        };
        self.result = None;
        let t = t.clone();
        let run = run.clone();
        match work(move || {
            let report = link.verify(&t, &run)?;
            Ok((PathBuf::new(), link.path()?, report))
        }) {
            Ok(job) => {
                self.job = Some(job);
                ui.ctx().request_repaint();
            }
            Err(e) => self.error = e,
        }
    }
    pub(super) fn sources(
        &self,
        study: &Study,
        t: &Template,
        annual: Option<&super::super::Annual>,
    ) -> Sources {
        let p = &study.project;
        let mut found = Sources::default();
        for case in &p.cases {
            if let Some(record) = self.sources.get(&case.name)
                && record.template == t.sha256
                && record.stamp == kh::stamp(p, case, &Settings::for_case(p, case))
            {
                found.0.insert(case.name.clone(), record.clone());
            } else if let Some(link) = case
                .kh_static
                .as_ref()
                .and_then(|cfg| cfg.reference.as_ref())
            {
                if link.applicable(
                    t,
                    &kh::review::scope(p, case, case.kh_static.as_ref().unwrap()),
                ) && let Ok(path) = link.path()
                {
                    found.0.insert(
                        case.name.clone(),
                        Source {
                            stamp: String::new(),
                            template: t.sha256.clone(),
                            path,
                            sha: link.sha256.clone(),
                        },
                    );
                }
            } else if let Some(y) =
                annual.and_then(|a| a.results.iter().find(|r| r.variant == case.name))
                && y.source.is_file()
            {
                found.0.insert(
                    case.name.clone(),
                    Source {
                        stamp: String::new(),
                        template: t.sha256.clone(),
                        path: y.source.clone(),
                        sha: y.sha256.clone(),
                    },
                );
            }
        }
        found
    }
    pub(super) fn active(&self, stamp: &str) -> Option<&kh::Comparison> {
        self.result
            .as_ref()
            .map(|(_, report)| report)
            .filter(|r| r.model_sha256 == stamp)
    }
    pub(super) fn poll(&mut self, ui: &Ui, stamp: &str) {
        if let Some(res) = poll(ui, &mut self.job) {
            match res {
                Ok((dir, path, report)) => {
                    self.sources.insert(
                        report.variant.clone(),
                        Source {
                            stamp: report.model_sha256.clone(),
                            template: report.template_sha256.clone(),
                            path,
                            sha: report.source_sha256.clone(),
                        },
                    );
                    if report.model_sha256 == stamp {
                        self.error.clear();
                        self.result = Some((dir, report));
                    } else {
                        self.error = format!("{} · {}", report.variant, dir.display());
                    }
                }
                Err(e) => self.error = e,
            }
        }
        if self
            .result
            .as_ref()
            .is_some_and(|(_, r)| r.model_sha256 != stamp)
        {
            self.result = None;
        }
    }
    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        mut r: Rect,
        l: Lang,
        s: &Study,
        t: Arc<Template>,
        run: Arc<Run>,
        pending: bool,
    ) -> Option<Settings> {
        let mut settings = Settings::for_case(&s.project, s.case());
        if !self.working() && !pending {
            let link = settings.reference.as_ref();
            let eligible = self.result.as_ref().map(|(_, r)| r).filter(|r| {
                r.can_keep()
                    && link.is_none_or(|v| {
                        v.sha256 != r.source_sha256 || !v.applicable(&t, &run.result.review.scope)
                    })
            });
            if eligible.is_some() || link.is_some() {
                let bar = boxat(r.left(), r.top(), r.width(), 34.);
                if let Some(report) = eligible {
                    if btn(
                        ui,
                        bar,
                        "kh-137-pin",
                        if report.control_agrees() {
                            l.t(
                                "XLSM mit Rundungsprobe zuordnen",
                                "Associa XLSM con prova di arrotondamento",
                            )
                        } else {
                            l.t(
                                "Geprüfte XLSM als lokale Kopie zuordnen",
                                "Associa una copia locale del file XLSM verificato",
                            )
                        },
                        "FileSpreadsheet",
                        false,
                    ) {
                        if let Some(src) = self.sources.get(&report.variant) {
                            let path = src.path.clone();
                            let report = report.clone();
                            let scope = run.result.review.scope.clone();
                            match work(move || {
                                let saved = kh::saved::Saved::keep(&path, &report, &scope)?;
                                Ok((report.model_sha256, saved))
                            }) {
                                Ok(job) => {
                                    self.pin = Some(job);
                                    ui.ctx().request_repaint();
                                }
                                Err(e) => self.error = e,
                            }
                        }
                    }
                } else if let Some(link) = link {
                    if btn(
                        ui,
                        bar,
                        "kh-137-unpin",
                        &format!(
                            "{} · {}",
                            l.t("XLSM-Zuordnung lösen", "Rimuovi associazione XLSM"),
                            link.sha256.chars().take(12).collect::<String>()
                        ),
                        "X",
                        false,
                    ) {
                        settings.reference = None;
                        self.sources.remove(&run.result.variant);
                        self.result = None;
                        self.error.clear();
                        return Some(settings);
                    }
                }
                r.min.y += 40.;
            }
        }
        let dir = store::local()
            .join("KlimaHaus")
            .join(format!("Excel-{}", store::unique()));
        if !self.working() {
            let mut selected = None;
            #[cfg(windows)]
            let mut draft = false;
            #[cfg(not(windows))]
            let draft = false;
            #[cfg(not(windows))]
            {
                let box_ = boxat(r.left(), r.top(), r.width(), 63.);
                let mut form = sub(ui, box_, "kh-137-compare-path");
                field(
                    &mut form,
                    l.t(
                        "ProCasaClima-Projekt (.xlsm)",
                        "Progetto ProCasaClima (.xlsm)",
                    ),
                    &mut self.path,
                );
                r.min.y += 66.;
            }
            let w = if cfg!(windows) && !pending {
                (r.width() - 8.) * 0.5
            } else {
                r.width()
            };
            let b = boxat(r.left(), r.top(), w, 36.);
            if btn(
                ui,
                b,
                "kh-137-xml",
                l.t("XLSM abgleichen", "Confronta XLSM"),
                "compare",
                true,
            ) {
                #[cfg(windows)]
                {
                    selected = rfd::FileDialog::new()
                        .add_filter("ProCasaClima", &["xlsm"])
                        .pick_file();
                }
                #[cfg(not(windows))]
                {
                    let p = self.path.trim().trim_matches('"');
                    if !p.is_empty() && !p.starts_with("//") && !p.contains("://") {
                        selected = Some(PathBuf::from(p));
                    }
                }
            }
            #[cfg(windows)]
            if !pending
                && btn(
                    ui,
                    b.translate(egui::vec2(w + 8., 0.)),
                    "kh-137-workbook",
                    l.t("Excel-Kopie berechnen", "Calcola copia Excel"),
                    "FileSpreadsheet",
                    false,
                )
            {
                draft = true;
            }
            r.min.y += 46.;
            if selected.is_some() || draft {
                self.result = None;
                self.sources.remove(&run.result.variant);
                self.error.clear();
                let s = s.clone();
                let task = work(move || {
                    s.linked_ok()?;
                    ensure!(
                        run.result.current(&s.project, s.case()),
                        "Projektstand / Versione"
                    );
                    std::fs::create_dir_all(dir.parent().context("KlimaHaus")?)?;
                    std::fs::create_dir(&dir)?;
                    #[cfg(windows)]
                    if draft {
                        selected = Some(workbook(&dir, &t, &s, &run)?);
                    }
                    let source = selected.context("XLSM")?;
                    let check = kh::compare(&t, &run, &source)?;
                    kh::write_check(&dir.join("ProCasaClima"), &check)?;
                    Ok((dir, source, check))
                });
                match task {
                    Ok(job) => {
                        self.job = Some(job);
                        ui.ctx().request_repaint();
                    }
                    Err(e) => self.error = e,
                }
            }
        }
        if self.working() {
            empty(ui,r,"Clock",l.t("Abgleich läuft","Confronto in corso"),
                l.t("Eingaben und gespeicherte Ergebnisse werden geprüft. Excel kann einige Minuten benötigen.","Controllo dei dati e dei risultati salvati. Excel può richiedere alcuni minuti."));
        } else if !self.error.is_empty() {
            let mut u = sub(ui, r, "kh-137-failed");
            ScrollArea::vertical().show(&mut u, |ui| note(ui, &self.error, true));
        } else if let Some((dir, report)) = &self.result {
            let strip = boxat(r.left(), r.top(), r.width(), 39.);
            let mut u = sub(ui, strip, "kh-137-check-results");
            let climate_changed = report.weather.as_ref().is_some_and(|w| !w.matches());
            let deviations = report.deviations + report.extra.len() + report.caption_count();
            let cell_diff = report.cells.as_ref().map_or(0, |a| a.total.differences());
            let mut status = format!(
                "{} · {} {} · {} {}",
                report.variant,
                report.fields,
                l.t("Eingaben", "input"),
                report.results.len(),
                l.t("Ergebnisse", "risultati"),
            );
            if deviations > 0
                || (!climate_changed
                    && cell_diff == 0
                    && report.structure.as_ref().is_some_and(|s| s.matches()))
            {
                status.push_str(&format!(
                    " · {} {}",
                    deviations,
                    l.t("Abweichungen", "differenze")
                ));
            }
            if cell_diff > 0 {
                let label = if report.control_agrees() {
                    if cell_diff == 1 {
                        l.t("abweichender Exporttext", "testo XML discordante")
                    } else {
                        l.t("abweichende Exporttexte", "testi XML discordanti")
                    }
                } else {
                    l.t("Zellabweichungen", "celle discordanti")
                };
                status.push_str(&format!(" · {cell_diff} {label}"));
            }
            if let Some(f) = &report.structure
                && !f.matches()
            {
                status = format!(
                    "{} · {}   /   {status}",
                    l.t(
                        "Formeln und Bezüge prüfen",
                        "Verificare formule e riferimenti"
                    ),
                    f.differences()
                );
            }
            if climate_changed {
                status = format!(
                    "{} · {status}",
                    l.t("Stundenklima prüfen", "Verificare il clima orario")
                );
            }
            if dir.as_os_str().is_empty() {
                text(&mut u, &status);
            } else if row(&mut u, "kh-137-open", "Folder", &status) {
                open_dir(dir);
            }
            r.min.y += 45.;
            if report.cells.is_some() {
                if cells::page(ui, r, l, report, &mut self.view) {
                    return None;
                }
                r.min.y += 41.;
            }
            let mut rows = Vec::new();
            if let Some(w) = &report.weather {
                let name = w
                    .profile
                    .as_ref()
                    .map(|p| p.source.station.as_str())
                    .unwrap_or_else(|| l.t("Vorlage", "Modello"));
                rows.push(vec![
                    format!("{} · {name}", l.t("Stundenklima", "Clima orario")),
                    format!("{} h", w.hours),
                    format!(
                        "{} h {}",
                        w.hours.saturating_sub(w.changed),
                        l.t("gleich", "uguali")
                    ),
                    if w.matches() {
                        "=".into()
                    } else {
                        format!("{} h", w.changed)
                    },
                ]);
                if let Some((h, range)) = w.first_difference() {
                    rows.push(vec![
                        l.t("Erste Abweichung", "Prima differenza").into(),
                        format!("{} {h}", l.t("Stunde", "Ora")),
                        range,
                        "!".into(),
                    ]);
                }
            }
            if !report.annual_complete {
                rows.push(vec![
                    l.t("Jahresbilanz unvollständig", "Bilancio annuale incompleto")
                        .into(),
                    l.t("Angaben prüfen", "Verificare dati").into(),
                    "–".into(),
                    "!".into(),
                ]);
            }
            for (key, note) in &report.input_changes {
                rows.push(vec![
                    key.clone(),
                    if note.caption() {
                        l.t("Bauteiltyp", "Tipo").into()
                    } else {
                        l.t("Vorlage", "Modello").into()
                    },
                    note.label(l),
                    "!".into(),
                ]);
            }
            for key in report
                .extra
                .iter()
                .filter(|name| !report.input_changes.contains_key(*name))
            {
                rows.push(vec![
                    key.clone(),
                    "–".into(),
                    l.t("Zusatzwert", "Dato aggiuntivo").into(),
                    "!".into(),
                ]);
            }
            let label = |id: &str| {
                if let Some((number, key)) =
                    id.strip_prefix("sun-f").and_then(|v| v.split_once('-'))
                {
                    let what = match key {
                        "glass" => l.t("Glas g", "Vetro g"),
                        "device" => l.t("Glas und Schutz", "Vetro e schermo"),
                        "winter" => l.t("Winter", "Inverno"),
                        "summer" => l.t("Sommer", "Estate"),
                        _ => key,
                    };
                    format!("F-{number} · {what}")
                } else if let Some((sheet, k)) =
                    id.strip_prefix("assembly-").and_then(|v| v.split_once('-'))
                {
                    let metric = match k {
                        "u" => "U",
                        "ki" => "κi",
                        "ke" => "κe",
                        "shift" => "Δt",
                        "y11" => "Y11",
                        "y12" => "Y12",
                        "f" => "f",
                        _ => k,
                    };
                    format!("{} {sheet} · {metric}", l.t("Aufbau", "Stratigrafia"))
                } else {
                    kh::metrics()
                        .iter()
                        .find(|m| m.id == id)
                        .map(|m| m.label(l))
                        .unwrap_or(id)
                        .to_owned()
                }
            };
            for same in [false, true] {
                for v in report.results.iter().filter(|v| v.equal == same) {
                    let name = label(&v.id);
                    let fmt = |x: &Input| {
                        x.number()
                            .map(|n| {
                                l.num(
                                    n,
                                    if v.id.starts_with("sun-f") || v.id.starts_with("assembly-") {
                                        5
                                    } else {
                                        3
                                    },
                                )
                            })
                            .unwrap_or_else(|| x.display())
                    };
                    rows.push(vec![
                        name.to_owned(),
                        fmt(&v.local),
                        fmt(&v.reference),
                        if v.equal {
                            "=".into()
                        } else if v.difference.is_some() {
                            opt(l, v.difference, 5, "")
                        } else {
                            "≠".into()
                        },
                    ]);
                }
            }
            for key in &report.missing {
                let name = label(key);
                rows.push(vec![name.to_owned(), "–".into(), "–".into(), "–".into()]);
            }
            table(
                ui,
                r,
                "kh-137-comparison",
                &[
                    (l.t("Prüfwert", "Voce"), 0.36),
                    ("KIONOV", 0.24),
                    ("ProCasaClima", 0.24),
                    ("Δ", 0.16),
                ],
                &rows,
                None,
            );
        } else {
            empty(
                ui,
                r,
                "FileSpreadsheet",
                l.t("Abgleich mit ProCasaClima", "Confronto con ProCasaClima"),
                if pending {
                    l.t("Die gespeicherte XLSM mit dem zuletzt übernommenen Stand dieser Variante vergleichen.",
                        "Confrontare il file XLSM salvato con gli ultimi dati applicati della variante.")
                } else {
                    l.t("Gespeicherte Projektmappe für diese Variante wählen. Unter Windows lässt sich eine neue Arbeitskopie in Excel berechnen. Den offiziellen Export finden Sie unter ProCasaClima und XLSX.",
                    "Scegliere il progetto salvato per questa variante. Su Windows si può calcolare una nuova copia in Excel. Per l’esportazione ufficiale scegliere ProCasaClima e XLSX.")
                },
            );
        }
        None
    }
}
#[cfg(windows)]
fn workbook(dir: &std::path::Path, t: &Template, s: &Study, run: &Run) -> anyhow::Result<PathBuf> {
    use std::os::windows::process::CommandExt;
    let input = kh::transfer(s, t, run)?;
    let plan = dir.join("Eingabeplan.json");
    store::write(&plan, &input)?;
    let script = dir.join("KlimaHaus-Statik.ps1");
    store::write(&script, include_bytes!("../../../../KlimaHaus-Statik.ps1"))?;
    let output = dir.join("Excel");
    let ps = PathBuf::from(std::env::var_os("SystemRoot").context("Windows")?)
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let response = Command::new(ps)
        .creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-File"])
        .arg(&script)
        .arg("-Vorlage")
        .arg(&t.path)
        .arg("-Plan")
        .arg(&plan)
        .arg("-PlanSHA256")
        .arg(store::hash(&input))
        .arg("-Ausgabe")
        .arg(&output)
        .output()?;
    store::write(
        &dir.join("Excel.log"),
        &[response.stdout, response.stderr.clone()].concat(),
    )?;
    let diagnostic = String::from_utf8_lossy(&response.stderr);
    if !response.status.success() && diagnostic.contains("XLOOKUP") {
        anyhow::bail!(
            "{}",
            s.lang.t(
                "Das separate Excel unterstützt XVERWEIS in dieser Sitzung nicht. Es wurde keine Kopie erstellt. Die in ProCasaClima berechnete und gespeicherte Projektmappe über „XLSM abgleichen“ wählen.",
                "Nella sessione separata di Excel CERCA.X non è disponibile. Nessuna copia creata. Selezionare il progetto calcolato e salvato in ProCasaClima con «Confronta XLSM»."
            )
        );
    }
    ensure!(
        response.status.success(),
        "{} · {}",
        dir.display(),
        diagnostic
    );
    Ok(output.join("KIONOV-Entwurf.xlsm"))
}
