//! Review of changes to a working floor plan. One explicit commit applies
//! both the room transfers and the new dimensions to the selected case.
use super::*;
use crate::ui::pages::{summary, table};
use cad::handback::{Draft, Review};

#[derive(Default)]
pub(super) struct Incoming {
    checking: Option<Job<Draft>>,
    file: Option<PathBuf>,
    review: Option<Draft>,
    apply: Option<Draft>,
    error: String,
    #[cfg(not(windows))]
    path: String,
}
impl Incoming {
    pub fn reset(&mut self) {
        self.review = None;
        self.error.clear();
    }
    pub fn cancel(&mut self) -> bool {
        self.review.take().is_some()
    }
    pub fn take(&mut self) -> Option<Draft> {
        self.apply.take()
    }
    pub fn start(&mut self, s: &Study, file: PathBuf) {
        if self.checking.is_some() {
            return;
        }
        self.reset();
        self.file = Some(file.clone());
        let study = s.clone();
        match work(move || cad::handback::preview(&study, &file)) {
            Ok(job) => self.checking = Some(job),
            Err(e) => self.error = e,
        }
    }
    pub fn poll(&mut self, ui: &Ui, s: &Study, l: Lang) {
        if let Some(result) = poll(ui, &mut self.checking) {
            match result {
                Ok(draft) if draft.matches(s) => self.review = Some(draft),
                Ok(_) => {
                    self.error = l
                        .t(
                            "Variante oder Planstand hat sich geändert. Bitte erneut prüfen.",
                            "Variante o revisione cambiata. Ripetere la verifica.",
                        )
                        .into()
                }
                Err(e) => self.error = e,
            }
            ui.ctx().request_repaint();
        }
    }
    pub fn pick(&mut self, ui: &mut Ui, s: &Study, l: Lang, last: Option<&Path>) {
        if self.checking.is_some() {
            text(
                ui,
                l.t(
                    "Arbeitskopie wird geprüft …",
                    "Verifica della copia di lavoro …",
                ),
            );
            return;
        }
        #[cfg(not(windows))]
        {
            if self.path.is_empty()
                && let Some(file) = last.filter(|v| {
                    v.extension().is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("json") || ext.eq_ignore_ascii_case("kplan")
                    })
                })
            {
                self.path = file.to_string_lossy().to_string();
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.path)
                    .desired_width(ui.available_width() - 8.)
                    .hint_text(l.t(
                        "Arbeitskopie (.kplan oder JSON)",
                        "Copia di lavoro (.kplan o JSON)",
                    )),
            );
        }
        if row(
            ui,
            "kh-review-work",
            "Folder",
            l.t("Änderungen aus Plan prüfen", "Verifica modifiche da Plan"),
        ) {
            #[cfg(windows)]
            let file = {
                let mut dialog = rfd::FileDialog::new()
                    .set_title(l.t("Bearbeitete Arbeitskopie", "Copia di lavoro modificata"))
                    .add_filter("KIONOV.plan", &["kplan", "json"]);
                if let Some(dir) = last.and_then(Path::parent) {
                    dialog = dialog.set_directory(dir);
                }
                dialog.pick_file()
            };
            #[cfg(not(windows))]
            let file = Some(PathBuf::from(self.path.trim().trim_matches('"')));
            if let Some(file) = file {
                self.start(s, file);
            }
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
    }
    pub fn side(&mut self, ui: &mut Ui, l: Lang) -> bool {
        let Some(draft) = &self.review else {
            return false;
        };
        let r = &draft.review;
        heading(ui, l.t("Arbeitskopie", "Copia di lavoro"));
        if let Some(path) = &self.file {
            text(ui, &path.file_name().unwrap_or_default().to_string_lossy());
            ui.label(
                egui::RichText::new(format!("SHA-256  {}…", &r.sha256[..12]))
                    .size(12.)
                    .color(DIM),
            )
            .on_hover_text(format!("{}\n{}", path.display(), r.sha256));
        }
        ui.add_space(8.);
        if r.empty() {
            text(
                ui,
                l.t(
                    "Die Arbeitskopie enthält keine Änderungen am Modell.",
                    "La copia di lavoro non modifica il modello.",
                ),
            );
        } else {
            text(ui,l.t("Die Übernahme ändert nur den gewählten Entwurf. Anschließend die betroffenen Berechnungen aktualisieren.",
                "Le modifiche riguardano solo la variante selezionata. Aggiornare poi i calcoli interessati."));
            if r.reference {
                note(
                    ui,
                    l.t(
                        "Der bisherige Excel-Abgleich wird gelöst. Die Mappe bleibt erhalten.",
                        "Il confronto Excel viene scollegato. Il file rimane disponibile.",
                    ),
                    true,
                );
            }
            if r.evidence > 0 {
                pair(
                    ui,
                    l.t("Belege erneut prüfen", "Allegati da rivedere"),
                    r.evidence.to_string(),
                );
            }
            if r.input_override {
                note(ui,l.t("Die Hülle in der Statik wurde manuell eingegeben. Maße dort separat prüfen.",
                           "Involucro inserito a mano. Verificare anche le misure nel calcolo."),true);
            }
            if r.parcel.is_some() {
                note(ui,l.t("Die Übernahme ändert die Wasserbilanz. Beläge und Abläufe bleiben je Teilfläche erhalten. Den Grundstücksplan erneut bestätigen.",
                   "L’applicazione modifica il bilancio idrico. Pavimentazioni e deflussi restano assegnati. Verifica di nuovo la planimetria."),true);
            }
            if !r.rooms.is_empty() {
                text(
                    ui,
                    l.t(
                        "Die Raumbezeichnung ändert keine Nutzungsprofile.",
                        "Il nome del locale non modifica i profili d’uso.",
                    ),
                );
            }
            ui.add_space(8.);
            let title = format!(
                "{} {} {}",
                l.t("In Variante", "Applica alla variante"),
                r.variant,
                l.t("übernehmen", "")
            );
            if action(ui, "kh-commit-work", title.trim(), "Check", true) {
                self.apply = self.review.take();
                return true;
            }
        }
        if row(
            ui,
            "kh-dismiss-work",
            "back",
            if r.parcel.is_some() {
                l.t("Zurück zum Grundstück", "Torna al lotto")
            } else {
                l.t("Zurück zum Grundriss", "Torna alla pianta")
            },
        ) {
            self.cancel();
            return true;
        }
        ui.add_space(6.);
        text(
            ui,
            if r.parcel.is_some() {
                l.t("Die Nummern der Eckpunkte beziehen sich auf die bisherige Zeichnung. Beschriftungen werden neu erzeugt.",
                "La numerazione dei vertici si riferisce al disegno precedente. Le etichette saranno rigenerate.")
            } else {
                l.t(
                    "Bemaßung, Zeichnungstexte und Anschlagrichtung bleiben in KIONOV.plan.",
                    "Quote, testi e verso di apertura restano in KIONOV.plan.",
                )
            },
        );
        true
    }

    pub fn page(&self, ui: &mut Ui, mut r: Rect, l: Lang) -> bool {
        let Some(draft) = &self.review else {
            return false;
        };
        let report = &draft.review;
        if let Some(plot) = &report.parcel {
            summary(
                ui,
                &mut r,
                &[
                    (l.t("Variante", "Variante"), report.variant.clone()),
                    (l.t("Eckpunkte", "Vertici"), plot.points.len().to_string()),
                    (
                        l.t("Grundstück", "Lotto"),
                        n(l, plot.after.total_m2, 2, "m²"),
                    ),
                ],
            );
        } else {
            summary(
                ui,
                &mut r,
                &[
                    (l.t("Variante", "Variante"), report.variant.clone()),
                    (
                        l.t("Öffnungen", "Aperture"),
                        report.changes.len().to_string(),
                    ),
                    (
                        l.t("Raumangaben", "Dati locali"),
                        report.rooms.len().to_string(),
                    ),
                ],
            );
        }
        if report.empty() {
            empty(
                ui,
                r,
                "Layers",
                l.t("Gleicher Planstand", "Stessa revisione"),
                if report.parcel.is_some() {
                    l.t(
                        "Die Grundstücksgrenze und alle Teilflächen sind unverändert.",
                        "Il confine e le superfici del lotto sono invariati.",
                    )
                } else {
                    l.t(
                        "Keine Änderungen an Öffnungen oder Raumangaben.",
                        "Nessuna variazione di aperture o dati dei locali.",
                    )
                },
            );
            return true;
        }
        let rows = diffs(report, l);
        let (property, value) = if report.parcel.is_some() {
            (0.33, 0.26)
        } else {
            (0.25, 0.30)
        };
        table(
            ui,
            r,
            "kh-plan-differences",
            &[
                (l.t("Objekt", "Oggetto"), 0.15),
                (l.t("Eigenschaft", "Proprietà"), property),
                (l.t("Bisher", "Prima"), value),
                (l.t("Arbeitskopie", "Copia di lavoro"), value),
            ],
            &rows,
            None,
        );
        true
    }
}
fn diffs(r: &Review, l: Lang) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    if let Some(plot) = &r.parcel {
        let a = &plot.before;
        let b = &plot.after;
        let mut area = |id: &str, what: &str, x: f64, y: f64| {
            let digits = if (x * 10000.).round() == (y * 10000.).round() && (x - y).abs() > 1e-8 {
                7
            } else {
                4
            };
            rows.push(vec![
                id.into(),
                what.into(),
                n(l, x, digits, "m²"),
                n(l, y, digits, "m²"),
            ]);
        };
        let id = format!("KH-30-{}", r.floor);
        area(&id, l.t("Gesamt", "Totale"), a.total_m2, b.total_m2);
        if a.excluded_m2 > 0. || b.excluded_m2 > 0. {
            area(
                &id,
                l.t("Ausgegrenzt", "Esclusa"),
                a.excluded_m2,
                b.excluded_m2,
            );
        }
        area(
            "Wkw I6",
            l.t("Bezugsfläche", "Superficie di riferimento"),
            a.reference_m2,
            b.reference_m2,
        );
        area(
            "Wkw I7",
            l.t("Gewichtete Fläche", "Superficie ponderata"),
            a.sealed_m2,
            b.sealed_m2,
        );
        if (a.roofs_m2 - b.roofs_m2).abs() > 1e-8 {
            area(&id, l.t("Dächer", "Tetti"), a.roofs_m2, b.roofs_m2);
        }
        for (&row, &before) in &a.allocated {
            if let Some(&after) = b.allocated.get(&row)
                && (before - after).abs() > 1e-8
            {
                area(
                    &format!("Wkw I{row}"),
                    l.t("Zeilensumme", "Totale riga"),
                    before,
                    after,
                );
            }
        }
        for v in &plot.patches {
            let title = if v.name.is_empty() {
                l.t("Teilfläche", "Superficie")
            } else {
                &v.name
            };
            area(&v.id, title, v.before_m2, v.after_m2);
        }
        for v in &plot.points {
            let title = if v.contour == "boundary" {
                l.t("Grenze", "Confine")
            } else {
                &v.contour
            };
            for (dim, x, y) in [("X", v.before.x, v.after.x), ("Y", v.before.y, v.after.y)] {
                if (x - y).abs() <= 1e-8 {
                    continue;
                }
                let digits = if (x * 1000.).round() == (y * 1000.).round() {
                    6
                } else {
                    3
                };
                rows.push(vec![
                    title.into(),
                    format!("{} {} · {dim}", l.t("Punkt", "Vertice"), v.number),
                    n(l, x, digits, "m"),
                    n(l, y, digits, "m"),
                ]);
            }
        }
        return rows;
    }
    for q in &r.changes {
        let code = format!("{}-{}", if q.window { "F" } else { "T" }, q.id);
        let a = &q.before;
        let b = &q.after;
        if q.from != q.to {
            rows.push(vec![
                code.clone(),
                l.t("Raum", "Locale").into(),
                q.from.clone(),
                q.to.clone(),
            ]);
        }
        for (name, x, y) in [
            (l.t("Breite", "Larghezza"), a.width, b.width),
            (l.t("Höhe", "Altezza"), a.height, b.height),
            (l.t("Brüstung", "Davanzale"), a.sill, b.sill),
            (l.t("Ab Wandanfang", "Da inizio tratto"), a.offset, b.offset),
        ] {
            if (x - y).abs() > 1e-6 {
                let digits = if (x * 1000.).round() == (y * 1000.).round() {
                    3
                } else {
                    0
                };
                rows.push(vec![
                    code.clone(),
                    name.into(),
                    n(l, x * 1000., digits, "mm"),
                    n(l, y * 1000., digits, "mm"),
                ]);
            }
        }
    }
    for q in &r.rooms {
        for (name, x, y) in [
            (l.t("Raumname", "Nome locale"), &q.old, &q.name),
            (l.t("Nutzung", "Uso"), &q.old_usage, &q.usage),
        ] {
            if x != y {
                rows.push(vec![
                    format!("R{}", q.zone + 1),
                    name.into(),
                    x.clone(),
                    y.clone(),
                ]);
            }
        }
    }
    rows
}
