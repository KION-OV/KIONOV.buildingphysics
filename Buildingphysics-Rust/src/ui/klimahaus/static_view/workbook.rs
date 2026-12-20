//! Detached saved-workbook calculation. It cannot attach a reference,
//! populate a model, modify the Excel file or invoke an Excel process.
use super::*;
use kh::workbook::Report;

#[derive(Default)]
pub(super) struct View {
    path: String,
    job: Option<Job<Arc<Report>>>,
    export: Option<Job<PathBuf>>,
    last: Option<PathBuf>,
    result: Option<Arc<Report>>,
    problem: Option<String>,
    tab: usize,
    selected: Option<usize>,
    query: String,
    exceptions: bool,
}
impl View {
    pub(super) fn working(&self) -> bool {
        self.job.is_some() || self.export.is_some()
    }
    pub(super) fn back(&mut self) -> bool {
        if self.selected.take().is_some() {
            return true;
        }
        if self.result.is_some() && !self.working() {
            *self = Self::default();
            return true;
        }
        false
    }
    fn sync(&mut self, ui: &Ui) {
        if let Some(res) = poll(ui, &mut self.job) {
            match res {
                Ok(r) => self.result = Some(r),
                Err(e) => self.problem = Some(e),
            }
        }
        if let Some(res) = poll(ui, &mut self.export) {
            match res {
                Ok(dir) => self.last = Some(dir),
                Err(e) => self.problem = Some(e),
            }
        }
    }

    pub(super) fn panel(&mut self, ui: &mut Ui, l: Lang) {
        self.sync(ui);
        heading(ui, l.t("Separate Nachrechnung", "Ricalcolo separato"));
        text(ui,l.t("Die Datei bleibt unverändert. Die Ergebnisse gehören zur gewählten XLSM und werden keiner Variante zugeordnet.","Il file rimane invariato. I risultati si riferiscono al file XLSM e non vengono assegnati a una variante."));
        if let Some(r) = &self.result {
            pair(ui, l.t("Klimastandort", "Località climatica"), r.place());
            text(ui, &r.elevation.summary(l));
            pair(
                ui,
                l.t("Formelzellen", "Celle con formule"),
                r.cells.total.evaluated.to_string(),
            );
            pair(
                ui,
                l.t("Wertabweichungen", "Differenze nei valori"),
                r.cells.total.differences().to_string(),
            );
            pair(
                ui,
                l.t("Fehler in Eingaben", "Errori nei dati"),
                r.inputs.errors.len().to_string(),
            );
            if !r.structure.matches() {
                note(
                    ui,
                    &format!(
                        "{} · {}",
                        l.t(
                            "Formelstruktur prüfen",
                            "Verificare la struttura delle formule"
                        ),
                        r.structure.differences()
                    ),
                    true,
                );
            }
            if r.input_notice(l).is_some() {
                note(
                    ui,
                    l.t(
                        "Hinweise und betroffene Zellen unter Quelle prüfen.",
                        "Controllare gli avvisi e le celle indicate in Origine.",
                    ),
                    true,
                );
            }
        } else {
            heading(ui, l.t("Dateien", "File"));
            text(ui,l.t("Benötigt werden eine gespeicherte Projektmappe und die leere lokale Vorlage 1.3.7. Excel und Makros werden nicht gestartet.","Servono il progetto salvato e il modello vuoto locale 1.3.7. Excel e le macro non vengono avviati."));
        }
        ui.add_space(8.);
        note(ui,l.t("Ohne Gebäudemodell sind Zeichnungen und die Prüfung nach Anlage 8 separat zu erstellen.","Senza il modello dell’edificio, elaborati e verifiche secondo l’allegato 8 vanno preparati separatamente."),false);
    }

    fn file(&mut self, ui: &mut Ui, r: Rect, l: Lang, t: &Arc<Template>) {
        panel(ui.painter(), r);
        let mut u = sub(ui, r.shrink(16.), "kh-xlsm-source");
        ScrollArea::vertical().id_salt("kh-xlsm-input").show(&mut u,|ui|{
            heading(ui,l.t("Gespeicherte Projektmappe","Progetto salvato"));
            text(ui,l.t("Die Eingaben der XLSM werden mit der lokalen ProCasaClima-Vorlage 1.3.7 nachgerechnet. Das geöffnete Modell bleibt unverändert.","Il ricalcolo usa i dati del file XLSM e il modello ProCasaClima 1.3.7 locale. Il progetto aperto rimane invariato."));
            #[cfg(windows)]
            if row(ui,"kh-xlsm-file","Folder",l.t("Projektmappe wählen","Seleziona file di progetto")){
                let mut dlg=rfd::FileDialog::new().add_filter("ProCasaClima 1.3.7",&["xlsm"]);
                if let Some(dir)=t.path.parent().and_then(|d|d.parent()).map(|d|d.join("project")).filter(|d|d.is_dir()){
                    dlg=dlg.set_directory(dir);
                }
                if let Some(path)=dlg.pick_file(){
                    self.path=path.display().to_string();
                    self.problem=None;
                }
            }
            if field(ui,l.t("Pfad zur XLSM","Percorso del file XLSM"),&mut self.path){self.problem=None;}
            if let Some(e)=&self.problem{note(ui,e,true);}
            let path=self.path.trim().trim_matches('"');
            if path.is_empty(){
                text(ui,l.t("Eine gespeicherte XLSM verwenden. Der XLSX-Export enthält nur die übertragenen Daten.","Usare un file XLSM salvato. L’esportazione XLSX contiene solo i dati trasferiti."));
            }else if action(ui,"kh-xlsm-start",l.t("Jetzt nachrechnen","Avvia ricalcolo"),"play",true){
                let book=t.clone();
                let file=PathBuf::from(path);
                self.problem=None;
                match work(move||kh::workbook::calculate(&book,&file).map(Arc::new)){
                    Ok(job)=>{self.job=Some(job);ui.ctx().request_repaint();}
                    Err(e)=>self.problem=Some(e),
                }
            }
        });
    }
    pub(super) fn page(&mut self, ui: &mut Ui, mut r: Rect, l: Lang, t: &Arc<Template>) {
        self.sync(ui);
        if self.job.is_some() {
            empty(
                ui,
                r,
                "Clock",
                l.t("Projektmappe wird nachgerechnet", "Ricalcolo in corso"),
                l.t(
                    "Die gespeicherten Werte werden mit der lokalen Rechnung verglichen.",
                    "Confronto dei valori salvati con il calcolo locale.",
                ),
            );
            return;
        }
        let Some(result) = self.result.clone() else {
            self.file(ui, r, l, t);
            return;
        };
        let m = &*result;
        let bar = boxat(r.left(), r.top(), r.width(), 34.);
        let again = boxat(bar.right() - 130., bar.top(), 130., bar.height());
        let save = boxat(again.left() - 163., bar.top(), 155., bar.height());
        let title = boxat(
            bar.left(),
            bar.top(),
            (save.left() - bar.left() - 12.).max(40.),
            bar.height(),
        );
        let p = ui.painter();
        let view = PathBuf::from(self.path.trim().trim_matches('"'));
        let name = view.file_name().unwrap_or_default().to_string_lossy();
        let mut line = title;
        line.set_height(17.);
        fit(p, line, &m.project, bold(14.), INK);
        line.min.y += 17.;
        line.max.y += 17.;
        fit(p, line, &name, font(12.), DIM);
        if self.export.is_some() {
            fit(p, save, l.t("Speichert …", "Salvataggio …"), font(13.), DIM);
        } else {
            if btn(
                ui,
                again,
                "kh-xlsm-new",
                l.t("Andere Datei", "Altro file"),
                "Folder",
                false,
            ) {
                *self = Self::default();
                ui.ctx().request_repaint();
                return;
            }
            if let Some(dir) = &self.last {
                if btn(
                    ui,
                    save,
                    "kh-xlsm-open",
                    l.t("Bericht öffnen", "Apri rapporto"),
                    "Folder",
                    false,
                ) {
                    open_dir(dir);
                }
            } else if btn(
                ui,
                save,
                "kh-xlsm-save",
                l.t("Bericht sichern", "Salva rapporto"),
                "Download",
                true,
            ) {
                let source = PathBuf::from(self.path.trim().trim_matches('"'));
                let template = t.path.clone();
                let data = result.clone();
                self.problem = None;
                match work(move || {
                    anyhow::ensure!(
                        store::file_hash(&source)? == data.source_sha256
                            && store::file_hash(&template)? == data.template_sha256,
                        "Datei geändert. Erneut nachrechnen. / File modificato. Ripetere il calcolo."
                    );
                    let dir = store::local()
                        .join("KlimaHaus")
                        .join(format!("Nachrechnung-{}", store::unique()));
                    data.write(&dir, l)?;
                    Ok(dir)
                }) {
                    Ok(job) => {
                        self.export = Some(job);
                        ui.ctx().request_repaint();
                    }
                    Err(e) => self.problem = Some(e),
                }
            }
        }
        r.min.y += 43.;
        if let Some(msg) = &self.problem {
            let mut u = sub(ui, r, "kh-xlsm-problem");
            note(&mut u, msg, true);
            return;
        }
        let strip = boxat(r.left(), r.top(), r.width(), 35.);
        if let Some(i) = tabs(
            ui,
            strip,
            "kh-xlsm-views",
            &[
                l.t("Kennwerte", "Indicatori"),
                l.t("Monate", "Mesi"),
                l.t("Zellen", "Celle"),
                l.t("Quelle", "Origine"),
                l.t("Formeln", "Formule"),
            ],
            self.tab,
        ) {
            self.tab = i;
            self.selected = None;
            self.query.clear();
            self.exceptions = false;
        }
        r.min.y += 44.;
        if self.tab == 4 {
            formulas::page(ui, r, l, &m.structure);
            return;
        }
        if !m.structure.matches() {
            let mut u = sub(
                ui,
                boxat(r.left(), r.top(), r.width(), 36.),
                "kh-xlsm-expressions",
            );
            let title = format!(
                "{} · {}",
                l.t(
                    "Formeln und Bezüge prüfen",
                    "Verificare formule e riferimenti"
                ),
                m.structure.differences()
            );
            if row(&mut u, "kh-xlsm-struct", "CircleAlert", &title) {
                self.tab = 4;
                self.selected = None;
                self.query.clear();
                self.exceptions = false;
                ui.ctx().request_repaint();
                return;
            }
            r.min.y += 40.;
        }
        if self.tab == 3 {
            self.source(ui, r, l, m);
            return;
        }
        if let Some(index) = self.selected {
            self.detail(ui, r, l, m, index);
            return;
        }
        if let Some(summary) = m.input_notice(l) {
            let mut u = sub(ui, boxat(r.left(), r.top(), r.width(), 36.), "kh-xlsm-note");
            if row(&mut u, "kh-xlsm-issues", "CircleAlert", &summary) {
                self.tab = 3;
                self.selected = None;
                self.query.clear();
                self.exceptions = false;
                ui.ctx().request_repaint();
                return;
            }
            r.min.y += 40.;
        }
        let mut f = sub(
            ui,
            boxat(r.left(), r.top(), r.width(), 36.),
            "kh-xlsm-filter",
        );
        f.horizontal_centered(|ui| {
            let w = (ui.available_width() - 184.).max(50.);
            ui.add_sized(
                [w, 30.],
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text(l.t("Kennwert, Blatt oder Zelle", "Indicatore, foglio o cella")),
            );
            ui.checkbox(
                &mut self.exceptions,
                l.t("Nur Auffälligkeiten", "Solo anomalie"),
            );
        });
        r.min.y += 43.;
        let q = self.query.to_lowercase();
        let wide = r.width() > 690.;
        if self.tab == 2 {
            let mut indices = vec![];
            let mut rows = vec![];
            for (i, s) in m.cells.sheets.iter().enumerate() {
                let c = &s.counts;
                if self.exceptions && c.same_errors + c.differences() == 0
                    || !s.sheet.to_lowercase().contains(&q)
                {
                    continue;
                }
                indices.push(i);
                rows.push(vec![
                    s.sheet.clone(),
                    c.evaluated.to_string(),
                    c.same_errors.to_string(),
                    c.differences().to_string(),
                ]);
            }
            if rows.is_empty() {
                no_match(ui, r, l);
                return;
            }
            let head = [
                (l.t("Blatt", "Foglio"), 0.43),
                (l.t("Berechnet", "Calcolate"), 0.19),
                (l.t("Fehler gleich", "Stesso errore"), 0.20),
                (l.t("Prüfen", "Verificare"), 0.18),
            ];
            if let Some(i) = table(ui, r, "kh-xlsm-cells", &head, &rows, None) {
                self.selected = indices.get(i).copied();
            }
        } else {
            let mut indices = vec![];
            let mut rows = vec![];
            for (i, item) in m.readings.iter().enumerate() {
                if item.month.is_some() != (self.tab == 1)
                    || self.exceptions
                        && (item.status.agrees() || item.status == kh::workbook::Status::Blank)
                {
                    continue;
                }
                let name = item.label(l);
                if !name.to_lowercase().contains(&q) && !item.cell.to_lowercase().contains(&q) {
                    continue;
                }
                indices.push(i);
                let mut row = vec![
                    name,
                    item.display(false, l),
                    item.display(true, l),
                    item.status.label(l).into(),
                ];
                if wide {
                    row.insert(1, item.unit.into());
                }
                rows.push(row);
            }
            if rows.is_empty() {
                no_match(ui, r, l);
                return;
            }
            let name = l.t("Kennwert", "Indicatore");
            let label = l.t("Vergleich", "Confronto");
            let head = if wide {
                vec![
                    (name, 0.31),
                    (l.t("Einheit", "Unità"), 0.13),
                    ("KIONOV", 0.17),
                    ("XLSM", 0.17),
                    (label, 0.22),
                ]
            } else {
                vec![
                    (name, 0.38),
                    ("KIONOV", 0.19),
                    ("XLSM", 0.19),
                    (label, 0.24),
                ]
            };
            let key = if self.tab == 1 {
                "kh-xlsm-months"
            } else {
                "kh-xlsm-annual"
            };
            if let Some(i) = table(ui, r, key, &head, &rows, None) {
                self.selected = indices.get(i).copied();
            }
        }
    }
    fn detail(&mut self, ui: &mut Ui, r: Rect, l: Lang, m: &Report, i: usize) {
        panel(ui.painter(), r);
        let mut u = sub(ui, r.shrink(16.), ("kh-xlsm-detail", self.tab, i));
        ScrollArea::vertical().id_salt(("kh-xlsm-detail",self.tab,i)).show(&mut u,|ui|{
            if row(ui,"kh-xlsm-close","back",l.t("Zurück zur Liste","Torna all’elenco")){
                self.selected=None;return;
            }
            if self.tab==2{
                let Some(sheet)=m.cells.sheets.get(i)else{return};
                heading(ui,&sheet.sheet);
                let c=&sheet.counts;
                for (name,count) in [
                    (l.t("Berechnete Formeln","Formule calcolate"),c.evaluated),
                    (l.t("Übereinstimmende Werte","Valori concordanti"),c.values()),
                    (l.t("Davon in Toleranz","Di cui in tolleranza"),c.rounded),
                    (l.t("Beide leer","Entrambi vuoti"),c.blank),
                    (l.t("Gleicher Fehler","Stesso errore"),c.same_errors),
                    (l.t("Wert oder Typ verschieden","Valore o tipo diverso"),c.changed),
                    (l.t("Gespeicherter Wert fehlt","Valore salvato assente"),c.missing_cache),
                    (l.t("Fehlende Formeln","Formule mancanti"),c.missing_expressions()),
                    (l.t("Zusätzliche Formeln","Formule aggiuntive"),c.additional_expressions()),
                    (l.t("Rechenfehler","Errori di calcolo"),c.engine_errors)]{
                    pair(ui,name,count.to_string());
                }
                if c.missing_spill > 0 || c.additional_spill > 0 {
                    pair(ui, l.t("Fehlende Matrixwerte", "Valori di matrice mancanti"), c.missing_spill.to_string());
                    pair(ui, l.t("Zusätzliche Matrixwerte", "Valori di matrice aggiuntivi"), c.additional_spill.to_string());
                    text(ui, l.t("Eine dynamische Formel kann mehrere Zellen füllen. Die Formel selbst zählt einmal.",
                                 "Una formula dinamica può riempire più celle. La formula si conta una volta sola."));
                }
                if !sheet.examples.is_empty(){
                    heading(ui,l.t("Erste Abweichungen","Prime differenze"));
                    for example in &sheet.examples{
                        text(ui,&format!("{} · {}",example.address,example.reason.label(l)));
                    }
                }
            }else{
                let Some(item)=m.readings.get(i)else{return};
                heading(ui,&item.label(l));
                text(ui,&item.cell);
                if !item.unit.is_empty(){pair(ui,l.t("Einheit","Unità"),item.unit);}
                pair(ui,l.t("Vergleich","Confronto"),item.status.label(l));
                for (label,saved)in [("KIONOV",false),(l.t("Gespeicherte XLSM","XLSM salvato"),true)]{
                    heading(ui,label);
                    text(ui,&item.full(saved,l));
                }
                if item.id=="summer"{
                    note(ui,l.t("G16 zeigt die Bewertung der Vorlage. Die Prüfung nach Anlage 8 erfordert zusätzliche Projektdaten.","G16 riporta la valutazione del modello. Per la verifica secondo l’allegato 8 occorrono altri dati di progetto."),true);
                }
            }
        });
    }
    fn source(&self, ui: &mut Ui, r: Rect, l: Lang, m: &Report) {
        panel(ui.painter(), r);
        let mut u = sub(ui, r.shrink(16.), "kh-xlsm-origin");
        ScrollArea::vertical()
            .id_salt("kh-xlsm-source-list")
            .show(&mut u, |ui| {
                heading(ui, &m.project);
                text(ui, &self.path);
                let d = m.differences();
                for (name, n) in [
                    (
                        l.t(
                            "Kennwerte einschließlich Monate",
                            "Indicatori inclusi i mesi",
                        ),
                        m.readings.len(),
                    ),
                    (
                        l.t("Werte in Übereinstimmung", "Valori concordanti"),
                        m.equal(),
                    ),
                    (
                        l.t(
                            "Beide leer oder gleicher Fehler",
                            "Entrambi vuoti o stesso errore",
                        ),
                        m.readings.len() - d - m.equal(),
                    ),
                    (l.t("Zu prüfen", "Da verificare"), d),
                    (
                        l.t("Belegte Eingaben", "Dati compilati"),
                        m.inputs.populated,
                    ),
                    (
                        l.t(
                            "Geändert gegenüber der Vorlage",
                            "Modificati rispetto al modello",
                        ),
                        m.inputs.different_from_template,
                    ),
                    (
                        l.t(
                            "Davon geleerte Vorbelegungen",
                            "Di cui valori predefiniti cancellati",
                        ),
                        m.inputs.cleared_defaults,
                    ),
                ] {
                    pair(ui, name, n.to_string());
                }
                for id in &m.issues {
                    note(ui, &kh::issue(l, id), true);
                }
                if !m.inputs.cleared_cells.is_empty() {
                    heading(ui,l.t("Geleerte Vorgaben","Valori predefiniti cancellati"));
                    text(ui,l.t("Diese Zellen waren in der Vorlage vorbelegt. In der Nachrechnung bleiben sie leer.","Queste celle contenevano valori predefiniti nel modello. Nel ricalcolo rimangono vuote."));
                    for key in &m.inputs.cleared_cells {
                        text(ui,key);
                    }
                }
                if !m.inputs.errors.is_empty() {
                    heading(
                        ui,
                        l.t("Fehler in Eingabefeldern", "Errori nei campi di input"),
                    );
                    for (k, v) in &m.inputs.errors {
                        text(ui, &format!("{k} · {v}"));
                    }
                }
                for (label, hash) in [
                    ("XLSM · SHA-256", &m.source_sha256),
                    (
                        l.t("Vorlage · SHA-256", "Modello · SHA-256"),
                        &m.template_sha256,
                    ),
                ] {
                    heading(ui, label);
                    text(ui, hash);
                }
            });
    }
}
fn no_match(ui: &Ui, r: Rect, l: Lang) {
    empty(
        ui,
        r,
        "Search",
        l.t("Keine Treffer", "Nessun risultato"),
        l.t(
            "Suche oder Filter ändern.",
            "Modificare la ricerca o il filtro.",
        ),
    );
}

#[cfg(test)]
impl App {
    pub(crate) fn test_workbook_path(&mut self, path: &str) {
        self.climate.local.workbook.path = path.into();
    }
    pub(crate) fn test_workbook_formula_warning(&mut self) {
        use kh::structure::{Example, Reason};
        let w = &mut self.climate.local.workbook;
        let r = Arc::get_mut(w.result.as_mut().unwrap()).unwrap();
        r.project = "Test · Struktur / Struttura".into();
        r.source_sha256 = String::new();
        w.path = "Test.xlsm".into();
        r.structure.formulas.changed = 1;
        r.structure.examples.push(Example {
            cell: "Test!C5".into(),
            reason: Reason::Text,
        });
    }
    pub(crate) fn test_workbook_output(&self) -> Option<&std::path::Path> {
        self.climate.local.workbook.last.as_deref()
    }
}
