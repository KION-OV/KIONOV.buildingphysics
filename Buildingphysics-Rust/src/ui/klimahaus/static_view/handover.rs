use super::*;
#[cfg(windows)]
mod excel;
mod returned;
use crate::study::Study;
#[cfg(windows)]
use anyhow::{Context, ensure};
pub(super) use returned::ReturnFiles;

#[derive(Default)]
pub(super) struct Handover {
    #[cfg(not(windows))]
    path: String,
    #[cfg(windows)]
    target: Option<PathBuf>,
    #[cfg(windows)]
    progress: Option<excel::Progress>,
    job: Option<Job<(String, Option<Settings>)>>,
    imported: returned::ImportCheck,
    stamp: String,
    info: String,
    error: String,
}

impl super::State {
    pub(in super::super) fn escape_handover(&mut self) -> bool {
        self.page == 12 && self.handover.imported.cancel()
    }
}

impl Handover {
    pub(super) fn working(&self) -> bool {
        self.job.is_some() || self.imported.working()
    }
    #[cfg(test)]
    pub(super) fn test_import(
        &mut self,
        path: PathBuf,
        t: Arc<Template>,
        source: kh::review::Record,
        original: Option<kh::saved::Saved>,
        stamp: String,
    ) {
        self.imported.launch(
            path,
            t,
            returned::Export::Attached(source),
            original,
            "XLSX".to_owned(),
            stamp,
        );
    }
    fn start(
        &mut self,
        ui: &Ui,
        stamp: &str,
        task: impl FnOnce() -> anyhow::Result<(String, Option<Settings>)> + Send + 'static,
    ) {
        #[cfg(windows)]
        {
            self.progress = None;
        }
        self.info.clear();
        self.error.clear();
        self.stamp = stamp.to_owned();
        match work(task) {
            Ok(job) => {
                self.job = Some(job);
                ui.ctx().request_repaint();
            }
            Err(e) => self.error = e,
        }
    }
    pub(super) fn page(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        l: Lang,
        s: &Study,
        t: Arc<Template>,
        run: Arc<Run>,
        pending: bool,
    ) -> Option<Settings> {
        let stamp = &run.result.model_sha256;
        if let Some(res) = poll(ui, &mut self.job) {
            match res {
                Ok((info, settings))
                    if &self.stamp == stamp && (!pending || settings.is_none()) =>
                {
                    self.info = info;
                    if settings.is_some() {
                        return settings;
                    }
                }
                Ok(_) => {
                    self.error = l
                        .t(
                            "Variante oder Stand geändert. Zuordnung erneut prüfen.",
                            "Variante o revisione cambiata. Verificare nuovamente.",
                        )
                        .into();
                }
                Err(e) => self.error = e,
            }
        }
        let mut u = sub(ui, r, "kh-137-project");
        if self.job.is_some() {
            #[cfg(windows)]
            if let Some(progress) = &self.progress {
                progress.show(&mut u, l, &run.result.variant);
                return None;
            }
            empty(
                &mut u,
                r,
                "Clock",
                l.t("XLSX wird geprüft", "Verifica XLSX"),
                l.t(
                    "Die Datei wird mit den Eingaben der Variante verglichen.",
                    "Confronto del file con i dati della variante.",
                ),
            );
            return None;
        }
        if &self.stamp != stamp {
            self.info.clear();
            self.error.clear();
            #[cfg(windows)]
            {
                self.target = None;
            }
            self.stamp = stamp.to_owned();
        }
        ScrollArea::vertical().id_salt("kh-137-handover").show(&mut u,|ui|{
            if self.imported.prepare(ui,l,stamp,Some(s),&t){return;}
            let title=run.plan.fields.get(&format!("{}!E13",kh::GENERAL)).map(Input::display).unwrap_or_default();
            heading(ui,"ProCasaClima 1.3.7");
            pair(ui,l.t("Variante","Variante"),&run.result.variant);
            pair(ui,l.t("Projekt in Excel","Progetto in Excel"),if title.is_empty(){"–"}else{&title});
            if !self.error.is_empty(){note(ui,&self.error,true);}
            if !self.info.is_empty(){note(ui,&self.info,false);}
            if title.trim().is_empty(){
                note(ui,l.t("Unter Eingabefelder die Projektbezeichnung E13 ergänzen. Pro Variante einen eigenen Namen verwenden.","Specificare il nome del progetto E13 nei campi di input. Usare un nome per ogni variante."),true);
                return;
            }
            text(ui,l.t(
                "Für den Excel-Abgleich genügt die berechnete Original-XLSM. Der optionale Rückimport zeigt, welche Daten beim Übertragen per XLSX erhalten bleiben.",
                "Per il confronto Excel basta il file XLSM originale già calcolato. La reimportazione facoltativa mostra quali dati si conservano nel passaggio tramite XLSX.",
            ));
            if self.imported.offer(ui,l){return;}
            if self.imported.direct(ui,l,s,&t,&run,&title){return;}
            self.imported.actions(ui,l,s,&t,&run);
            if self.imported.working(){return;}
            #[cfg(windows)]
            {
                if !pending {
                    text(ui,l.t("Für die erste Übernahme ein leeres Launcher-Projekt mit dem Namen aus E13 öffnen. In Excel prüfen und speichern. Für den erneuten Export die gespeicherte Mappe wählen.","Per il primo trasferimento aprire un progetto vuoto nel launcher con il nome in E13. Verificare e salvare in Excel. Per una nuova esportazione scegliere la cartella salvata."));
                }
                if row(ui,"kh-137-pick-project","Folder",l.t("Offenes Launcher-Projekt wählen","Seleziona progetto aperto nel launcher")){
                    let mut dlg=rfd::FileDialog::new().add_filter("ProCasaClima",&["xlsm"]);
                    if let Some(path)=t.path.parent().and_then(|d|d.parent()).map(|d|d.join("project")).filter(|d|d.is_dir()){
                        dlg=dlg.set_directory(path);
                    }
                    if let Some(path)=dlg.pick_file(){
                        self.target=Some(path); self.error.clear(); self.info.clear();
                    }
                }
                if let Some(path)=self.target.as_ref().cloned(){
                    text(ui,&path.display().to_string());
                    let n=run.plan.fields.len();
                    pair(ui,l.t("Eingabefelder","Campi di input"),n.to_string());
                    let launcher=path.file_stem().and_then(|s|s.to_str()).unwrap_or_default();
                    let separate=launcher!=title;
                    let (blank,fill)=if separate {
                        pair(ui,l.t("Name im Launcher","Nome nel launcher"),launcher);
                        text(ui,l.t("Der Dateiname weicht von E13 ab. Für Vergleich und Export müssen alle 29.752 Eingabewerte der geöffneten Mappe zum gespeicherten Stand passen.",
                            "Il nome del file è diverso da E13. Per il confronto e l’esportazione i 29.752 valori della cartella aperta devono coincidere con il file salvato."));
                        (false,false)
                    }else{
                        heading(ui,l.t("Neue Projektmappe","Nuova cartella"));
                        let blank=row(ui,"kh-137-test-blank","Check",l.t("Leeres Projekt prüfen","Verifica progetto vuoto"));
                        let fill=!pending && row(ui,"kh-137-fill","Pencil",l.t("In leeres Projekt eintragen","Compila progetto vuoto"));
                        (blank,fill)
                    };
                    heading(ui,l.t("Gespeicherte Projektmappe","Cartella salvata"));
                    let check=row(ui,"kh-137-check","Check",l.t("Mit geöffneter Mappe vergleichen","Confronta con la cartella aperta"));
                    let label=if separate{l.t("Prüfen und erneut exportieren","Verifica ed esporta di nuovo")}else{l.t("Abgleichen und in Excel exportieren","Confronta ed esporta in Excel")};
                    let export=!pending && action(ui,"kh-137-official",label,"FileSpreadsheet",true);
                    if !pending {
                        text(ui,l.t("Den Zielordner in Excel wählen und die Abschlussmeldung prüfen. Danach die XLSX hier zuordnen.","Selezionare la destinazione in Excel e verificare il messaggio finale. Poi associare qui il file XLSX."));
                    }
                    let op=[(blank,excel::Action::Empty),(fill,excel::Action::Fill),(check,excel::Action::Compare),(export,excel::Action::Export)]
                        .into_iter().find_map(|(clicked,act)| clicked.then_some(act));
                    if let Some(op)=op{
                        let study=s.clone();
                        let template=t.clone();
                        let result=run.clone();
                        let progress=excel::Progress::default();
                        let reader=progress.clone();
                        self.start(ui,stamp,move||execute(&study,&template,&result,path,op,progress,l));
                        self.progress=Some(reader);
                        return;
                    }
                }
            }
            #[cfg(not(windows))]
            {
                text(ui,l.t("Der offizielle Export erfolgt in ProCasaClima unter Windows. Hier können Sie die exportierten Daten mit dieser Variante abgleichen.","L’esportazione ufficiale avviene in ProCasaClima su Windows. Qui è possibile verificare i dati con questa variante."));
                if !pending { field(ui,l.t("Pfad zur XLSX","Percorso XLSX"),&mut self.path); }
            }
            ui.add_space(12.);
            heading(ui,l.t("XLSX aus ProCasaClima","XLSX da ProCasaClima"));
            if !pending { text(ui,l.t("Beim Zuordnen werden Versionsnummer, Projekt und übertragene Eingaben geprüft. Die Datei ersetzt den bisherigen Beleg für diese Phase und diesen Stand.","L’associazione controlla versione, progetto e dati esportati. Il file sostituisce il documento della stessa fase e revisione.")); }
            for (key,label) in [
                ("doc-04",l.t("Antrag zuordnen","Associa alla domanda")),
                ("doc-20",l.t("Endstand zuordnen","Associa al calcolo finale")),
            ]{
                if !pending && row(ui,key,"Plus",label){
                    #[cfg(windows)]
                    let selected=rfd::FileDialog::new().add_filter("ProCasaClima",&["xlsx"]).pick_file();
                    #[cfg(not(windows))]
                    let selected=Some(self.path.trim().trim_matches('"')).filter(|s|!s.is_empty()&&!s.starts_with("//")&&!s.contains("://")).map(PathBuf::from);
                    if let Some(path)=selected{
                        let mut study=s.clone();
                        let t=t.clone();
                        self.start(ui,stamp,move||{
                            study.linked_ok()?;
                            let files=std::collections::BTreeMap::from([(study.case().name.clone(),path)]);
                            kh::exchange::attach(&mut study,&t,&files,key)?;
                            Ok((String::new(),Some(Settings::for_case(&study.project,study.case()))))
                        });
                        return;
                    }
                }
            }
            for item in &run.result.exports{
                heading(ui,&item.label(l));
                note(ui,&item.message(l),item.warning());
                text(ui,&format!("SHA-256   {}",item.sha256));
            }
            text(ui,l.t("Der XLSX-Abgleich prüft Eingaben. Jahres- und Monatswerte stehen im Excel-Abgleich der XLSM. Herkunft und fachliche Eignung der Unterlagen gesondert beurteilen.","Il confronto XLSX verifica i dati in ingresso. Consultare il confronto XLSM per i risultati annuali e mensili. Verificare origine e idoneità dei documenti."));
        });
        None
    }
}
#[cfg(windows)]
fn bridge_command(dir: &std::path::Path, path: &std::path::Path) -> anyhow::Result<Command> {
    use std::os::windows::process::CommandExt;
    let script = dir.join("KlimaHaus-Projekt.ps1");
    let shell = PathBuf::from(std::env::var_os("SystemRoot").context("Windows")?)
        .join("System32/WindowsPowerShell/v1.0");
    let mut cmd = Command::new(shell.join("powershell.exe"));
    cmd.creation_flags(0x08000000)
        // The parent can be PowerShell 7 or a custom launcher. The bridge
        // uses only Windows PowerShell modules supplied with the OS.
        .env("PSModulePath", shell.join("Modules"))
        .args(["-NoProfile", "-NonInteractive", "-File"])
        .arg(&script)
        .arg("-Projekt")
        .arg(path);
    std::fs::create_dir_all(dir)?;
    store::write(&script, include_bytes!("../../../../KlimaHaus-Projekt.ps1"))?;
    Ok(cmd)
}

#[cfg(windows)]
fn execute(
    s: &Study,
    t: &Template,
    run: &Run,
    path: PathBuf,
    op: excel::Action,
    progress: excel::Progress,
    l: Lang,
) -> anyhow::Result<(String, Option<Settings>)> {
    s.linked_ok()?;
    ensure!(run.result.current(&s.project, s.case()), "Stand / Versione");
    let dir = store::local()
        .join("KlimaHaus")
        .join(format!("ProCasaClima-{}", store::unique()));
    let file = dir.join("Eingabeplan.json");
    let mut cmd = bridge_command(&dir, &path)?;
    let input = kh::transfer(s, t, run)?;
    store::write(&file, &input)?;
    let empty = dir.join("Startwerte.json");
    let state = dir.join("Projektstand.json");
    let mut temporary = None;
    let hash = if op.initial() {
        let checked = kh::checked_empty_project(t, run, &path)?;
        let bytes = serde_json::to_vec(&checked)?;
        store::write(&empty, &bytes)?;
        cmd.arg("-Abgleich")
            .arg(&empty)
            .arg("-AbgleichSHA256")
            .arg(store::hash(&bytes));
        temporary = Some(empty);
        checked.source_sha256
    } else {
        let checked = kh::compare(t, run, &path)?;
        ensure!(
            checked.annual_complete,
            "{}",
            l.t(
                "Jahreswerte fehlen oder die Summenprüfung ist offen. Modell und Hinweise prüfen.",
                "Valori annuali mancanti o totali incoerenti. Controllare modello e avvisi."
            )
        );
        if let Some(w) = &checked.weather {
            ensure!(w.matches(), "{}", w.detail(l));
        }
        ensure!(
            checked.matches(),
            "{} · {} / {} / {}",
            l.t(
                "Abweichungen bei Kennwerten, Eingaben oder Zellen",
                "Differenze tra indicatori, input o celle"
            ),
            checked.deviations,
            checked.input_changes.len(),
            checked
                .cells
                .as_ref()
                .map_or_else(|| "–".to_owned(), |c| c.total.differences().to_string())
        );
        kh::write_check(&dir.join("ProCasaClima"), &checked)?;
        let report = dir.join("ProCasaClima/Abgleich.json");
        cmd.arg("-Abgleich")
            .arg(&report)
            .arg("-AbgleichSHA256")
            .arg(store::file_hash(&report)?);
        if let Some(data) =
            kh::exchange::imported::reconcile::registered_inputs(t, run, &checked, &path)?
        {
            store::write(&state, &data)?;
            cmd.arg("-Projektstand")
                .arg(&state)
                .arg("-ProjektstandSHA256")
                .arg(store::hash(&data));
            temporary = Some(state);
        }
        checked.source_sha256
    };
    cmd.arg("-Plan")
        .arg(&file)
        .arg("-PlanSHA256")
        .arg(store::hash(&input))
        .arg("-ProjektSHA256")
        .arg(hash)
        .arg("-Aktion")
        .arg(op.name());
    let result = progress.run(&mut cmd, &dir);
    if let Some(snapshot) = temporary {
        // Never keep the workbook-wide input snapshot after Excel returns.
        std::fs::remove_file(snapshot)?;
    }
    result?;
    Ok((op.success(l, run.plan.fields.len()), None))
}

#[cfg(all(test, windows))]
impl App {
    pub(crate) fn test_137_target(&mut self, path: PathBuf) {
        self.climate.local.handover.target = Some(path);
    }
}
