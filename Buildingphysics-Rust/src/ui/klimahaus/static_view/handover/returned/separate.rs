//! File-only review. Do not bind a reference or read the current variant.
//! A separate copy of the selection lets Esc return to the same three files.
use super::*;
use imported::reconcile::Files;
mod paired;
mod source;
mod variants;
use std::path::Path;

#[cfg(windows)]
type SelectionPath = Option<PathBuf>;
#[cfg(not(windows))]
type SelectionPath = String;

#[cfg(windows)]
fn value(p: &SelectionPath) -> Option<PathBuf> {
    p.clone()
}
#[cfg(not(windows))]
fn value(p: &SelectionPath) -> Option<PathBuf> {
    direct::local(p)
}

fn set(v: &mut SelectionPath, path: PathBuf) {
    #[cfg(windows)]
    {
        *v = Some(path);
    }
    #[cfg(not(windows))]
    {
        *v = path.to_string_lossy().into_owned();
    }
}

fn choose(
    ui: &mut Ui,
    current: &mut SelectionPath,
    ext: &str,
    label: &str,
    dir: Option<&Path>,
) -> bool {
    #[cfg(windows)]
    {
        direct::choose(ui, current, ext, label, dir)
    }
    #[cfg(not(windows))]
    {
        let _ = (dir, ext);
        if ui.ctx().screen_rect().height() < 630. {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [149., 31.],
                    egui::Label::new(egui::RichText::new(label).font(font(13.)).color(DIM)),
                );
                ui.add(
                    egui::TextEdit::singleline(current)
                        .desired_width(f32::INFINITY)
                        .margin(egui::vec2(8., 6.)),
                )
                .changed()
            })
            .inner
        } else {
            field(ui, label, current)
        }
    }
}

fn filename(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn validate(file: &Path, ext: &str, name: &str) -> anyhow::Result<()> {
    let path = file.to_string_lossy();
    anyhow::ensure!(
        !path.starts_with("//")
            && !path.starts_with(r"\\")
            && !path.contains("://")
            && file
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case(ext))
            && file.is_file(),
        "{name} · Lokale Datei prüfen / Verificare file locale · .{ext}"
    );
    Ok(())
}

#[derive(Default)]
pub(in super::super::super) struct View {
    variants: variants::Review,
    original: SelectionPath,
    export: SelectionPath,
    imported: SelectionPath,
    template: SelectionPath,
    loading: Option<Job<Arc<Template>>>,
    book: Option<Arc<Template>>,
    error: String,
    queued: bool,
    check: ImportCheck,
    paired: paired::Pair,
}

pub(super) fn compare_link(ui: &mut Ui, l: Lang) -> bool {
    row(ui, "kh-two-returns", "FileSpreadsheet", l.t("Zwei Importe vergleichen", "Confronta due importazioni"))
}

impl View {
    pub fn init(&mut self, start: crate::entry::ReturnView) {
        use crate::entry::ReturnSources;
        match start.files {
            ReturnSources::Source(path) => {
                set(&mut self.export, path);
                self.paired.mode = source::MODE;
            }
            ReturnSources::Exports { first, second } => {
                set(&mut self.export, first);
                self.paired.mode = source::MODE;
                self.paired.source.queued = Some(second);
            }
            ReturnSources::Comparison(files) => {
                set(&mut self.original, files.original);
                set(&mut self.export, files.export);
                set(&mut self.imported, files.imported);
            }
            ReturnSources::Two { a, b } => {
                set(&mut self.original, a.original.clone());
                set(&mut self.export, a.export.clone());
                set(&mut self.imported, a.imported.clone());
                self.variants.open(a, Some(b));
            }
            ReturnSources::Paired { export, companion } => {
                set(&mut self.export, export);
                self.paired.init(companion)
            }
        }
        if let Some(path) = start.template {
            set(&mut self.template, path);
        }
        self.queued = true;
    }
    fn paths(&self) -> Option<Files> {
        Some(Files {
            original: value(&self.original)?,
            export: value(&self.export)?,
            imported: value(&self.imported)?,
        })
    }
    pub fn working(&self) -> bool {
        self.loading.is_some()
            || self.queued && self.error.is_empty()
            || self.check.working()
            || self.variants.working()
            || self.paired.working()
    }
    pub fn back(&mut self) -> bool {
        self.working() || self.variants.back() || self.paired.back() || self.check.cancel()
    }
    pub fn panel(&self, ui: &mut Ui, l: Lang) {
        heading(ui, l.t("Dateivergleich", "Confronto file"));
        if self.variants.active {
            self.variants.panel(ui,l);
            return;
        }
        if self.paired.mode != 0 {
            self.paired
                .panel(ui, l, &self.original, &self.export, self.book.as_deref());
            return;
        }
        if let Some(report) = &self.check.report {
            text(ui, &report.project);
            pair(ui, "ProCasaClima", &report.version);
            pair(ui, l.t("Export", "Esportazione"), report.layout.label(l));
            if let Some(a) = &report.roundtrip {
                heading(ui, l.t("Original und Import", "Originale e importazione"));
                if let Some(w) = &a.weather {
                    note(ui, &w.detail(l), !w.matches());
                }
                pair(
                    ui,
                    l.t("Geänderte Eingaben", "Dati modificati"),
                    a.changed.to_string(),
                );
                pair(
                    ui,
                    l.t("Abweichende Kennwerte", "Risultati diversi"),
                    a.different.to_string(),
                );
                pair(
                    ui,
                    l.t("Gleiche Kennwerte", "Risultati uguali"),
                    a.equal.to_string(),
                );
                pair(
                    ui,
                    l.t("Fehler in den Ergebnissen", "Errori nei risultati"),
                    a.errors.to_string(),
                );
                pair(
                    ui,
                    l.t("Leere Ergebnisse", "Risultati vuoti"),
                    a.empty.to_string(),
                );
            }
        }
        heading(ui, l.t("Quellen", "Fonti"));
        for (tagline, source) in [
            (l.t("Original", "Originale"), value(&self.original)),
            (l.t("Export", "Esportazione"), value(&self.export)),
            (l.t("Import", "Importazione"), value(&self.imported)),
            (
                l.t("Vorlage", "Modello"),
                self.book.as_ref().map(|t| t.path.clone()),
            ),
        ] {
            if let Some(p) = source {
                tag(ui, tagline);
                ui.label(egui::RichText::new(filename(&p)).font(font(13.)).color(INK))
                    .on_hover_text(p.display().to_string());
            }
        }
        text(ui,l.t("Dieser Vergleich gehört zu den gewählten Dateien. Die offene Studie und ihre Belege bleiben unverändert.",
            "Il confronto riguarda i file selezionati. Lo studio aperto e i suoi documenti rimangono invariati."));
    }
    fn begin(&mut self, files: Files, t: Arc<Template>, l: Lang) {
        let mut check = ImportCheck {
            stamp: t.sha256.clone(),
            phase: filename(&files.export),
            file: filename(&files.imported),
            ..Default::default()
        };
        match work(move || {
            validate(&files.original, "xlsm", l.t("Original", "Originale"))?;
            validate(&files.export, "xlsx", l.t("Export", "Esportazione"))?;
            validate(&files.imported, "xlsm", l.t("Import", "Importazione"))?;
            let report =
                imported::compare_with(&t, Some(&files.original), &files.export, &files.imported)?;
            Ok((report, Some(files)))
        }) {
            Ok(j) => check.job = Some(j),
            Err(e) => check.error = e,
        }
        self.check = check;
    }
    fn load(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        model: Option<&Arc<Template>>,
    ) -> Option<Arc<Template>> {
        if let Some(res) = poll(ui, &mut self.loading) {
            match res {
                Ok(t) => self.book = Some(t),
                Err(e) => self.error = e,
            }
        }
        if let Some(t) = &self.book {
            return Some(t.clone());
        }
        if self.loading.is_none() && self.error.is_empty() {
            let path = value(&self.template);
            if path.is_none()
                && let Some(t) = model
            {
                self.book = Some(t.clone());
                return Some(t.clone());
            }
            match work(move || {
                if let Some(p) = &path {
                    validate(p, "xlsm", l.t("Vorlage", "Modello"))?;
                }
                Template::load(path.as_deref())
            }) {
                Ok(j) => self.loading = Some(j),
                Err(e) => self.error = e,
            }
            ui.ctx().request_repaint();
        }
        if self.error.is_empty() {
            heading(
                ui,
                l.t(
                    "ProCasaClima-Vorlage wird gelesen",
                    "Lettura del modello ProCasaClima",
                ),
            );
        } else {
            note(ui, &self.error, true);
            text(ui,l.t("Die leere Originalvorlage 1.3.7 auswählen. Ihre Dateiauswahl bleibt erhalten.",
                        "Selezionare il modello originale vuoto 1.3.7. La selezione dei file rimane disponibile."));
            let changed = choose(
                ui,
                &mut self.template,
                "xlsm",
                l.t("Vorlage 1.3.7", "Modello 1.3.7"),
                None,
            );
            #[cfg(windows)]
            let retry = changed;
            #[cfg(not(windows))]
            let retry = {
                let _ = changed;
                value(&self.template).is_some()
                    && action(
                        ui,
                        "kh-return-load",
                        l.t("Vorlage laden", "Carica modello"),
                        "Folder",
                        true,
                    )
            };
            if retry {
                self.error.clear();
                ui.ctx().request_repaint();
            }
        }
        None
    }
    #[cfg(all(target_os = "linux", not(feature = "native")))]
    pub fn check_frame(&self, out: &egui::FullOutput) -> anyhow::Result<()> {
        fn contains(s: &egui::Shape, text: &str) -> bool {
            match s {
                egui::Shape::Text(t) => t.galley.text().contains(text),
                egui::Shape::Vec(shapes) => shapes.iter().any(|v| contains(v, text)),
                _ => false,
            }
        }
        let visible = |v: &str| !v.is_empty() && out.shapes.iter().any(|s| contains(&s.shape, v));
        if std::env::var_os("XDG_SESSION_DESKTOP").is_some_and(|s| s == "grat") {
            anyhow::ensure!(
                out.shapes
                    .iter()
                    .any(|s| contains(&s.shape, "buildingphysics"))
                    && !out
                        .shapes
                        .iter()
                        .any(|s| contains(&s.shape, ".buildingphysics")),
                "Grat · Kopfzeile / Intestazione"
            );
            println!("BP-GRAT-HEADER buildingphysics");
        }
        if self.variants.active {
            return self.variants.check_frame(visible);
        }
        if self.paired.mode == source::MODE {
            if let Some(report) = self.paired.source.second_result()? {
                anyhow::ensure!(
                    visible(&report.first.project)
                        && (visible("Excel-Exporte") || visible("esportazioni Excel")),
                    "XLSX · ESPORTA"
                );
                println!(
                    "BP-EXPORTS-SCREEN {} {} {} {} {}",
                    report.first.export_sha256, report.second.export_sha256,
                    report.equal, report.times, report.other()
                );
                return Ok(());
            }
            let item = self.paired.source.snapshot()?;
            anyhow::ensure!(
                visible(&item.project)
                    && (visible("Importweg")
                        || visible("Importazione")
                        || visible("Percorso")
                        || visible("Importa")),
                "XLSX · IMPORTA"
            );
            println!(
                "BP-SOURCE-SCREEN {} {} {} {}",
                item.export_sha256, item.direct, item.costs, item.excel_import
            );
            return Ok(());
        }
        if self.paired.mode != 0 {
            let record = self.paired.snapshot()?;
            anyhow::ensure!(
                visible(&record.project)
                    && !record.original_checked
                    && !record.approved
                    && (visible("XLSX lokal nachgerechnet")
                        || visible("XLSX ricalcolato in locale")),
                "XLSX · Projekt / Progetto"
            );
            let (n, err, empty) = record.counts();
            println!(
                "BP-PAIRED-SCREEN {} {} {} {} {} {} {}",
                record.export_sha256,
                record.companion_sha256,
                record.added,
                record.formulas,
                n,
                err,
                empty
            );
            return Ok(());
        }
        let r =
            self.check.report.as_ref().ok_or_else(|| {
                anyhow::anyhow!("Rückimport · {} {}", self.error, self.check.error)
            })?;
        let a = r
            .roundtrip
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Rückimport · XLSM"))?;
        anyhow::ensure!(visible(&r.project), "Rückimport · Projekt / Progetto");
        println!(
            "BP-RETURN-SCREEN {} {} {} {} {} {}",
            r.export_sha256, a.changed, a.equal, a.different, a.errors, a.empty
        );
        Ok(())
    }
    pub fn show(&mut self, ui: &mut Ui, r: Rect, l: Lang, model: Option<&Arc<Template>>) {
        let mut card = sub(ui, r, "kh-return-files");
        let page = if self.variants.active {
            self.variants.page()
        } else if self.paired.mode != 0 {
            self.paired.scroll_id()
        } else if self.check.measurement.open {
            3
        } else if self.check.copy.open {
            2
        } else if self.check.report.is_some() {
            1
        } else {
            0
        };
        ScrollArea::vertical().id_salt(("kh-return-files",page)).show(&mut card, |ui| {
            let Some(t)=self.load(ui,l,model) else {return};
            if self.variants.active {
                let queued=std::mem::take(&mut self.queued);
                self.variants.show(ui,l,t,queued);
                return;
            }
            if std::mem::take(&mut self.queued) {
                if self.paired.mode!=0{
                    self.paired.start(ui,l,t.clone(),&self.export)
                }else if let Some(files)=self.paths(){
                    self.begin(files,t.clone(),l);
                }
            }
            if self.paired.mode==0 && self.check.prepare(ui,l,&t.sha256,None,&t) {
                if std::mem::take(&mut self.check.compare_two) && let Some(a)=self.paths() {
                    self.variants.open(a,None);
                    ui.ctx().request_repaint();
                }
                return
            }
            let compact=r.height()<290. || ui.ctx().screen_rect().height()<630.;
            if compact {
                ui.spacing_mut().item_spacing.y=4.;
            }
            self.paired.switch(ui,l);
            if self.paired.mode!=0{
                if self.paired.mode==source::MODE {
                    #[cfg(windows)]
                    if let Some(check) = self.paired.source.saved_check(ui) {
                        self.check = check;
                        self.paired = Default::default();
                        ui.ctx().request_repaint();
                        return;
                    }
                    if let Some(path)=self.paired.source.show(ui,l,t,&mut self.export,compact) {
                        #[cfg(windows)]
                        {
                            self.original = self.paired.source.used_original();
                            self.check = Default::default();
                        }
                        set(&mut self.imported,path);
                    }
                } else {
                    self.paired.show(ui,l,t,&mut self.original,&mut self.export,compact);
                }
                return;
            }
            if !compact {
                heading(ui,l.t("Drei Dateien derselben Variante","Tre file della stessa variante"));
                text(ui,l.t("KIONOV rechnet beide Projektstände lokal ohne Excel nach.",
                    "KIONOV ricalcola entrambi gli stati del progetto in locale senza avviare Excel."));
            }
            let project=t.path.parent().and_then(Path::parent).map(|p|p.join("project"));
            let source = if compact {l.t("Original · XLSM","Originale · XLSM")}
                else {l.t("Original vor dem Export · XLSM","Originale prima dell’esportazione · XLSM")};
            let export = if compact {l.t("Export · XLSX","Esportazione · XLSX")}
                else {l.t("Export aus ProCasaClima · XLSX","Esportazione da ProCasaClima · XLSX")};
            let imported = if compact {l.t("Import · XLSM","Importazione · XLSM")}
                else {l.t("Projekt nach dem Import · XLSM","Progetto dopo l’importazione · XLSM")};
            let a=ui.push_id("source",|ui| choose(ui,&mut self.original,"xlsm",source,project.as_deref())).inner;
            let b=choose(ui,&mut self.export,"xlsx",export,t.path.parent().and_then(Path::parent));
            let c=ui.push_id("returned",|ui| choose(ui,&mut self.imported,"xlsm",imported,project.as_deref())).inner;
            if a||b||c {self.check.error.clear();}
            if let Some(files)=self.paths() {
                if !compact {ui.add_space(8.);}
                let (one,two)=ui.columns(2, |cols| (
                    action(&mut cols[0],"kh-check-three",l.t("Drei Dateien vergleichen","Confronta tre file"),"FileSpreadsheet",true),
                    compare_link(&mut cols[1],l)
                ));
                if one {
                    self.begin(files,t,l);
                    ui.ctx().request_repaint();
                } else if two {
                    self.variants.open(files,None);
                    ui.ctx().request_repaint();
                }
            } else if !compact {
                text(ui,l.t("Für den Vergleich mit einem zweiten Import zuerst die drei Dateien von A auswählen.",
                    "Per confrontare una seconda importazione selezionare prima i tre file di A."));
            }
        });
    }
}
