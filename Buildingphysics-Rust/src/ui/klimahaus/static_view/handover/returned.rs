use super::*;
mod cells;
mod copy;
mod direct;
mod measure;
mod preview;
mod replay;
mod sent;
mod separate;
pub(in super::super) use separate::View as ReturnFiles;
pub(super) enum Export {
    Attached(kh::review::Record),
    File { path: PathBuf, expected: String },
}
use kh::exchange::imported::{
    self, Report, Status,
    roundtrip::{
        Cell, Field, ResultRow,
        preview::{Change, Reading},
        replay::Adjustment,
    },
};
fn value(input: &Option<Input>, l: Lang) -> String {
    input
        .as_ref()
        .filter(|x| !matches!(x, Input::Blank))
        .map(|x| match x {
            Input::Flag(b) => if *b {
                l.t("Ja", "Sì")
            } else {
                l.t("Nein", "No")
            }
            .to_string(),
            Input::Number(n) => {
                let digits = format!("{n:.12}");
                let nearest = digits.parse::<f64>().unwrap_or(*n);
                if (nearest - n).abs() <= 4. * f64::EPSILON * n.abs() {
                    digits
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .replace('.', ",")
                } else {
                    n.to_string().replace('.', ",")
                }
            }
            _ => x.display(),
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "–".into())
}

fn errors(rep: &Report) -> String {
    rep.errors
        .iter()
        .take(6)
        .map(|(k, v)| format!("{k} {v}"))
        .collect::<Vec<_>>()
        .join("   ·   ")
}
fn outcome(a: &Cell, b: &Cell, unit: &str, l: Lang) -> String {
    if let Some((first, last)) = imported::checklist::numbers(a, b, unit, l) {
        format!("{first}  →  {last}  {unit}")
    } else {
        format!("{}  →  {}  {}", cell(a, l), cell(b, l), unit)
    }
}

fn cell(v: &Cell, l: Lang) -> String {
    v.error.clone().unwrap_or_else(|| value(&v.value, l))
}
fn pv_notice(ui: &mut Ui, rep: &Report, l: Lang) {
    let Some(full) = rep.roundtrip.as_ref() else {
        return;
    };
    let pv = full
        .results
        .iter()
        .find(|r| r.id == "pv_verification" && r.state == imported::roundtrip::State::Different);
    let mut lines = Vec::new();
    if let Some(row) = pv {
        let status = |c: &Cell| match cell(c, l).as_str() {
            "Soddisfatto" => l.t("erfüllt", "soddisfatta").to_owned(),
            "Non soddisfatto" => l.t("nicht erfüllt", "non soddisfatta").to_owned(),
            other => other.to_owned(),
        };
        lines.push(format!(
            "{}   {}  →  {}",
            l.t("PV-Prüfung", "Verifica FV"),
            status(&row.original.calculated),
            status(&row.received.calculated)
        ));
    }
    if let Some(area) = full.pv_area_missing_from_export {
        let value = l.num(area, 4);
        lines.push(match l {
            Lang::De=>format!("Die bebaute Fläche von {value} m² fehlt bereits in der XLSX. Im importierten Projekt J40 auf dem Blatt Solaranlage prüfen."),
            Lang::It=>format!("La superficie coperta di {value} m² manca già nel file XLSX. Nel progetto importato verificare J40 nel foglio Impianti solari."),
        });
    }
    if !lines.is_empty() {
        note(ui, &lines.join("\n"), true);
    }
}

fn cost_notice(ui: &mut Ui, rep: &Report, l: Lang) {
    let Some(c) = rep.roundtrip.as_ref().and_then(|r| r.costs.as_ref()) else {
        let n = rep
            .rows
            .iter()
            .filter(|v| v.status == Status::Missing && kh::exchange::cost_field(&v.xlsm))
            .count();
        if n > 0 {
            note(ui,&format!("{n} {}",l.t("Kostenfelder aus der XLSX fehlen im Import. Die ursprüngliche XLSM aufbewahren.","campi di costo del file XLSX mancano dopo l’importazione. Conservare il file XLSM originale.")),true);
        }
        return;
    };
    if !c.warning() {
        return;
    }
    let mut line = if c.missing_in_import > 0 {
        format!(
            "{} / {} {}. {} {}.",
            c.missing_in_import,
            c.original,
            l.t(
                "Kostenfelder fehlen im Import",
                "campi di costo mancanti dopo l’importazione"
            ),
            c.missing_after_export,
            l.t(
                "davon standen korrekt in der XLSX",
                "di questi erano corretti nel file XLSX"
            )
        )
    } else {
        format!(
            "{} {}   ·   {} {}",
            c.changed_in_import + c.added_in_import,
            l.t("Kostenfelder geändert", "campi di costo modificati"),
            c.original_unmapped + c.exported_different,
            l.t("im Export zu prüfen", "da verificare nell’esportazione")
        )
    };
    if c.market_rate_unmapped {
        line.push_str(l.t(
            " Für den Marktzins D22 ist kein XLSX-Feld zugeordnet.",
            " Al tasso di mercato D22 non è associato un campo XLSX.",
        ));
    }
    if let (Some(a), Some(b)) = (c.original_total, c.imported_total) {
        let amount = |value| Cell {
            value: Some(Input::Number(value)),
            error: None,
        };
        let (left, right) = imported::checklist::numbers(&amount(a), &amount(b), "€", l)
            .unwrap_or_else(|| (l.num(a, 2), l.num(b, 2)));
        line.push_str(&format!(
            "\n{}   {left} €  →  {right} €",
            l.t("Gesamtkosten", "Costi globali")
        ));
    }
    line.push_str(l.t(
        "\nFür die weitere Bearbeitung die ursprüngliche XLSM und die KIONOV-Studie verwenden.",
        "\nPer proseguire usare il file XLSM originale e lo studio KIONOV.",
    ));
    note(ui, &line, true);
}
enum Entry<'a> {
    Export(&'a imported::Item),
    Field(&'a Field),
    Result(&'a ResultRow),
    Trial(&'a ResultRow, &'a Reading),
    Added(&'a Change),
    Replay(&'a Adjustment, &'a Field),
}
impl Entry<'_> {
    fn attention(&self) -> bool {
        match self {
            Self::Export(v) => v.status.changed() || v.status == Status::Unmapped,
            Self::Field(v) => v.attention(),
            Self::Result(v) => v.attention(),
            Self::Trial(v, q) => v.attention() || q.state != imported::roundtrip::State::Equal,
            Self::Added(_) | Self::Replay(_, _) => true,
        }
    }
    fn is_cost(&self) -> bool {
        kh::exchange::cost_field(match self {
            Self::Export(v) => &v.xlsm,
            Self::Field(v) => &v.xlsm,
            Self::Result(v) | Self::Trial(v, _) => &v.xlsm,
            Self::Added(v) => &v.xlsm,
            Self::Replay(v, _) => &v.xlsm,
        })
    }
    fn includes(&self, filter: &str, l: Lang) -> bool {
        let has = |s: &str| s.to_lowercase().contains(filter);
        match self {
            Self::Export(v) => {
                has(&v.xlsm)
                    || v.xlsx.as_deref().is_some_and(has)
                    || v.type_source.as_deref().is_some_and(has)
            }
            Self::Field(v) => {
                has(&v.xlsm)
                    || v.xlsx.as_deref().is_some_and(has)
                    || v.first_difference()
                        .is_some_and(|point| has(point.label(l)))
            }
            Self::Result(v) | Self::Trial(v, _) => has(&v.xlsm) || has(&v.id) || has(&v.label(l)),
            Self::Replay(a, f) => {
                has(&a.xlsm)
                    || has(a.section.label(l))
                    || has(a.operation.label(l))
                    || has(&cell(&f.original, l))
                    || has(&cell(&f.received, l))
            }
            Self::Added(v) => {
                has(&v.xlsm) || v.xlsx.as_deref().is_some_and(has) || has(v.source.label(l))
            }
        }
    }
    fn show(&self, ui: &mut Ui, l: Lang) {
        match self {
            Self::Export(v) => {
                tag(ui, &v.finding(l));
                text(
                    ui,
                    &format!(
                        "{}  →  {}",
                        v.xlsx
                            .as_deref()
                            .or(v.type_source.as_deref())
                            .unwrap_or("–"),
                        v.xlsm
                    ),
                );
                text(
                    ui,
                    &format!(
                        "{}  →  {}  {}",
                        value(&v.sent, l),
                        value(&v.received, l),
                        v.error.as_deref().unwrap_or_default()
                    ),
                );
            }
            Self::Field(v) => {
                let status = if let Some(point) = v.first_difference() {
                    point.label(l)
                } else if v.export_status.is_some_and(|s| s.changed()) {
                    l.t(
                        "Original und Export prüfen",
                        "Verificare originale ed esportazione",
                    )
                } else {
                    v.state.label(l)
                };
                tag(ui, status);
                text(
                    ui,
                    &format!(
                        "{}   ·   XLSX  /  {}",
                        v.xlsm,
                        v.xlsx
                            .as_deref()
                            .unwrap_or_else(|| l.t("ohne Zuordnung", "senza associazione"))
                    ),
                );
                let middle = match (&v.sent, &v.type_label) {
                    (Some(code), Some(label)) => format!("{} ({})", cell(code, l), cell(label, l)),
                    (Some(s), None) => cell(s, l),
                    _ => l.t("ohne Zuordnung", "senza associazione").to_owned(),
                };
                text(
                    ui,
                    &format!(
                        "{}  →  {}  →  {}",
                        cell(&v.original, l),
                        middle,
                        cell(&v.received, l)
                    ),
                );
            }
            Self::Replay(c, f) => replay::show_item(ui, l, c, f),
            Self::Added(c) => {
                tag(ui, c.source.label(l));
                let from = if c.source.from_export() {
                    c.xlsx.as_deref().unwrap_or("XLSX")
                } else {
                    "XLSM"
                };
                text(ui, &format!("{}  →  {}", from, c.xlsm));
                text(ui, &value(&Some(c.value.clone()), l));
            }
            Self::Trial(v, q) => {
                tag(ui, q.state.label(l));
                text(ui, &format!("{}   ·   {}", v.label(l), v.xlsm));
                text(ui, &outcome(&v.received.calculated, &q.value, v.unit, l));
                if q.state == imported::roundtrip::State::Different {
                    text(
                        ui,
                        &format!(
                            "{}   {}",
                            l.t("Original", "Originale"),
                            cell(&v.original.calculated, l)
                        ),
                    );
                }
            }
            Self::Result(v) => {
                tag(ui, v.state.label(l));
                text(ui, &format!("{}   ·   {}", v.label(l), v.xlsm));
                text(
                    ui,
                    &outcome(&v.original.calculated, &v.received.calculated, v.unit, l),
                );
                if v.original.cache_matches != Some(true) || v.received.cache_matches != Some(true)
                {
                    text(
                        ui,
                        &format!(
                            "{}  /  {}",
                            l.t("Gespeichert", "Salvato"),
                            outcome(&v.original.stored, &v.received.stored, v.unit, l)
                        ),
                    );
                }
            }
        }
    }
}

#[derive(Default)]
struct Selection {
    show_all: bool,
    only_costs: bool,
    page: usize,
    filter: String,
}

impl Selection {
    fn search(&mut self, ui: &mut Ui, l: Lang, id: egui::Id) {
        self.search_hint(
            ui,
            id,
            l.t("Blatt oder Zelle suchen", "Cerca foglio o cella"),
        );
    }
    fn search_hint(&mut self, ui: &mut Ui, id: egui::Id, hint: &str) {
        let active = ui.memory(|m| m.has_focus(id));
        let edge = if active {
            egui::Stroke::new(2_f32, PET)
        } else {
            egui::Stroke::new(1_f32, LINE)
        };
        egui::Frame::new()
            .fill(WHITE)
            .stroke(edge)
            .corner_radius(7)
            .inner_margin(7)
            .show(ui, |ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .id(id)
                        .frame(false)
                        .font(font(14.))
                        .text_color(INK)
                        .desired_width(f32::INFINITY)
                        .hint_text(hint),
                );
                if response.changed() {
                    self.page = 0;
                }
            });
    }
    fn first(&mut self, ui: &mut Ui, l: Lang, count: usize) -> usize {
        self.page = self.page.min(count.saturating_sub(1) / PAGE_SIZE);
        if count > PAGE_SIZE {
            ui.horizontal_wrapped(|ui| {
                let back =
                    ui.add_enabled(self.page > 0, egui::Button::new(l.t("Zurück", "Indietro")));
                if back.clicked() {
                    self.page = self.page.saturating_sub(1);
                }
                let first = self.page * PAGE_SIZE;
                text(
                    ui,
                    &format!("{}–{} / {count}", first + 1, (first + PAGE_SIZE).min(count)),
                );
                if ui
                    .add_enabled(
                        first + PAGE_SIZE < count,
                        egui::Button::new(l.t("Weiter", "Avanti")),
                    )
                    .clicked()
                {
                    self.page += 1;
                }
            });
        }
        self.page * PAGE_SIZE
    }
}
const PAGE_SIZE: usize = 40;

#[derive(Default)]
pub(super) struct ImportCheck {
    compare_two: bool,
    pair_tag: Option<&'static str>,
    sent: sent::View,
    draft: Option<direct::Draft>,
    job: Option<Job<(Report, Option<imported::reconcile::Files>)>>,
    copy: copy::View,
    measurement: measure::View,
    report: Option<Arc<Report>>,
    file: String,
    phase: String,
    stamp: String,
    error: String,
    selection: [Selection; 7],
    control: replay::View,
    cells: cells::View,
    trial_inputs: bool,
    view: usize,
    inputs_only: bool,
    output: Option<PathBuf>,
    #[cfg(not(windows))]
    location: String,
}
impl ImportCheck {
    fn show_report(&mut self, report: Arc<Report>, files: Option<imported::reconcile::Files>) {
        self.measurement = measure::View::from_report(&report, files.clone());
        self.copy = copy::View::from_report(&report, files);
        self.report = Some(report);
    }
    pub(super) fn cancel(&mut self) -> bool {
        if self.measurement.open && !self.measurement.working() {
            self.measurement.open = false;
            return true;
        }
        if self.copy.open && !self.copy.working() {
            self.copy.open = false;
            return true;
        }
        if self.working() || self.draft.is_none() && self.report.is_none() && !self.sent.open {
            return false;
        }
        *self = Self::default();
        true
    }

    pub(super) fn working(&self) -> bool {
        self.job.is_some()
            || self.sent.working()
            || self.copy.working()
            || self.measurement.working()
    }
    pub(super) fn prepare(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        stamp: &str,
        study: Option<&Study>,
        t: &Arc<Template>,
    ) -> bool {
        self.measurement.poll(ui);
        if self.measurement.working() {
            self.measurement.render(ui, l, t);
            return true;
        }
        self.copy.poll(ui);
        if self.copy.working() {
            self.copy.render(ui, l, t);
            return true;
        }
        if self.stamp != stamp {
            *self = Self {
                stamp: stamp.into(),
                ..Default::default()
            }
        }
        if self.sent.open
            && let Some(study) = study
        {
            self.sent.render(ui, l, study, t, stamp);
            return true;
        }
        if let Some(res) = poll(ui, &mut self.job) {
            match res {
                Ok((report, files)) => self.show_report(Arc::new(report), files),
                Err(e) => self.error = e,
            }
        }
        if self.working() {
            heading(ui, l.t("Import prüfen", "Verifica importazione"));
            text(
                ui,
                l.t(
                    "KIONOV prüft die gespeicherten Dateien.",
                    "KIONOV verifica i file salvati.",
                ),
            );
            return true;
        }
        if self.measurement.open {
            self.measurement.render(ui, l, t);
            return true;
        }
        if self.copy.open {
            self.copy.render(ui, l, t);
            return true;
        }
        if let Some(rep) = self.report.as_ref() {
            let back = |ui: &mut Ui| {
                let label = if self.pair_tag.is_some() {
                    l.t("Zurück zum Vergleich A/B", "Torna al confronto A/B")
                } else if study.is_none() {
                    l.t("Zurück zur Dateiauswahl", "Torna alla selezione dei file")
                } else {
                    l.t(
                        "Zurück zu ProCasaClima und XLSX",
                        "Torna a ProCasaClima e XLSX",
                    )
                };
                row(ui, "import-back", "FileSpreadsheet", label)
            };
            let close = if self.pair_tag.is_none() && study.is_none() && rep.roundtrip.is_some() {
                ui.columns(2, |cols| {
                    self.compare_two = separate::compare_link(&mut cols[1], l);
                    back(&mut cols[0])
                })
            } else {
                back(ui)
            };
            if close {
                *self = Self::default();
                ui.ctx().request_repaint();
                return true;
            }
            let title = if study.is_none() || self.draft.is_some() {
                l.t("Rückimport aus Dateien", "Reimportazione da file")
            } else {
                l.t("Import prüfen", "Verifica importazione")
            };
            if let Some(tag) = self.pair_tag {
                heading(ui, &format!("{tag}   ·   {title}"));
            } else {
                heading(ui, title);
            }
            if study.is_none() {
                text(
                    ui,
                    &format!("{}   ·   {}", rep.project, rep.layout.label(l)),
                );
                if let Some(a) = &rep.roundtrip {
                    let alert = a.impact().headline(l);
                    let title = l.t("Original → Import", "Originale → Importazione");
                    if alert.is_empty() {
                        text(
                            ui,
                            &format!(
                                "{title}   ·   {} {}   ·   {} {}",
                                a.changed,
                                l.t("geänderte Eingaben", "dati modificati"),
                                a.different,
                                l.t("abweichende Kennwerte", "risultati diversi")
                            ),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(format!("{title}   ·   {alert}"))
                                .font(bold(13.))
                                .color(WARN),
                        );
                    }
                }
            } else {
                text(
                    ui,
                    &format!(
                        "{}  /  {}  /  {}  /  {}",
                        self.phase,
                        rep.layout.label(l),
                        rep.project,
                        self.file
                    ),
                );
                if let Some(a) = &rep.roundtrip {
                    let alert = a.impact().headline(l);
                    if !alert.is_empty() {
                        ui.label(egui::RichText::new(alert).font(bold(13.)).color(WARN));
                    }
                }
            }

            if !rep.structure.matches()
                || rep
                    .original_structure
                    .as_ref()
                    .is_some_and(|s| !s.matches())
            {
                note(
                    ui,
                    l.t(
                        "Formeln oder Bezüge weichen von der Vorlage ab. XLSM einzeln prüfen.",
                        "Formule o riferimenti differiscono dal modello. Verificare i file XLSM separatamente.",
                    ),
                    true,
                );
            }
            let mut cell_page = None;
            if let Some(full) = &rep.roundtrip {
                let (r, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 37.),
                    egui::Sense::hover(),
                );
                let mut labels = vec![
                    if r.width() < 540. {
                        "XLSX"
                    } else {
                        "XLSX → Import"
                    },
                    if r.width() < 540. {
                        l.t("Felder", "Dati")
                    } else {
                        l.t("Projektfelder", "Dati progetto")
                    },
                    if r.width() < 540. {
                        l.t("Werte", "Risultati")
                    } else {
                        l.t("Rechenwerte", "Risultati")
                    },
                ];
                if full.preview.is_some() {
                    labels.push(l.t("Probe", "Prova"));
                }
                let cells = labels.len();
                labels.push(l.t("Zellen", "Celle"));
                self.view = self.view.min(labels.len() - 1);
                if let Some(i) = tabs(ui, r, "import-views", &labels, self.view) {
                    self.view = i;
                }
                if self.view == cells {
                    cell_page = Some(full);
                }
                if study.is_none() && matches!(self.view, 0 | 1 | 2) && self.copy.offer(ui, l) {
                    return true;
                }
                if study.is_none() && matches!(self.view, 0 | 2) && self.measurement.offer(ui, l) {
                    return true;
                }
                note(ui, &full.weather_summary(l), !full.station_confirmed());
                if matches!(self.view, 0 | 2)
                    && let Some(message) = full.heat_cool_note(l)
                {
                    text(ui, message);
                }
                if self.view != 0 && !rep.errors.is_empty() {
                    text(ui, &format!("XLSX  /  {}", errors(rep)));
                }
                if self.view == 3
                    && let Some(p) = &full.preview
                {
                    preview::summary(ui, l, p);
                    if let Some(r) = &full.replay
                        && self.control.from_probe(ui, l, r)
                    {
                        self.view = 1;
                        self.selection[5] = Selection::default();
                        ui.ctx().request_repaint();
                        return true;
                    }
                    preview::steps(ui, l, full, p);
                }
                if self.view == 1 {
                    let mapped = full
                        .fields
                        .iter()
                        .filter(|v| v.xlsx.is_some() && v.sent.is_some())
                        .count();
                    note(
                        ui,
                        &format!(
                            "{} {}   ·   {} {} / {}",
                            full.changed,
                            l.t("Projektfelder geändert", "campi di progetto modificati"),
                            l.t(
                                "Original und XLSX, Abweichungen",
                                "Originale e XLSX, differenze"
                            ),
                            full.export_differences,
                            mapped
                        ),
                        full.changed > 0 || full.export_differences > 0,
                    );
                    if full.changed > 0 {
                        text(ui, &full.input_changes.summary(l));
                    }
                    if let Some(r) = &full.replay {
                        self.control.show(ui, l, r);
                    }
                    if !self.control.open {
                        text(ui,l.t("Original → XLSX → Import. Leere Felder sind mit einem Strich gekennzeichnet.","Originale → XLSX → importazione. Un trattino indica un campo vuoto."));
                    }
                } else if self.view == 2 {
                    note(
                        ui,
                        &format!(
                            "{} {}   ·   {} {}   ·   {} {}   ·   {} {}",
                            full.equal,
                            l.t("gleich", "uguali"),
                            full.different,
                            l.t("abweichend", "diversi"),
                            full.errors,
                            l.t("Fehler in beiden", "errori in entrambi"),
                            full.empty,
                            l.t("beide leer", "vuoti in entrambi")
                        ),
                        full.different > 0 || full.errors > 0 || full.empty > 0,
                    );
                    text(ui,l.t("Original → Import. Beide Werte sind in KIONOV neu berechnet. Zum Nachweis in Excel prüfen.","Originale → importazione. KIONOV ricalcola entrambi i risultati. Per la verifica ufficiale controllare in Excel."));
                    if full.cache_differences + full.cache_missing > 0 {
                        text(
                            ui,
                            &format!(
                                "{} {}   ·   {} {}",
                                full.cache_differences,
                                l.t("gespeicherte Werte weichen ab", "valori salvati diversi"),
                                full.cache_missing,
                                l.t("gespeicherte Werte fehlen", "valori salvati assenti")
                            ),
                        );
                    }
                    if full.export_differences > 0 {
                        note(ui,l.t("Das Original weicht vom Export ab. Die Projektfelder prüfen.","L’originale è diverso dall’esportazione. Verificare i dati del progetto."),true);
                    }
                }
            }
            if self.view == 0 {
                let verified = rep.confirmed_types();
                let open = rep.unresolved();
                let issue = rep.differences > 0 || open > 0 || !rep.errors.is_empty();
                let mut summary = format!(
                    "{}   ·   {} {}   ·   {} {}   ·   {} {}",
                    l.t("XLSX → Import", "XLSX → Importazione"),
                    rep.equal,
                    l.t("gleich", "uguali"),
                    rep.differences,
                    l.t("abweichend", "diversi"),
                    rep.defaults,
                    l.t("Vorgaben", "predefiniti")
                );
                if verified > 0 {
                    summary.push_str(&format!(
                        "   ·   {verified} {}",
                        l.t("Namen aus Typcodes", "nomi dai codici tipo")
                    ));
                }
                if open > 0 {
                    summary.push_str(&format!(
                        "   ·   {open} {}",
                        l.t("ohne Zuordnung", "non associati")
                    ));
                }
                note(ui, &summary, issue);
                if !rep.errors.is_empty() {
                    text(ui, &format!("XLSX  /  {}", errors(rep)));
                }
                if let Some(full) = &rep.roundtrip {
                    text(
                        ui,
                        &format!(
                            "{}   ·   {} {}   ·   {} {}   ·   {} {}",
                            l.t("Original → Import", "Originale → Importazione"),
                            full.changed,
                            l.t("Projektfelder geändert", "dati modificati"),
                            full.equal,
                            l.t("Kennwerte gleich", "risultati uguali"),
                            full.different,
                            l.t("abweichend", "diversi")
                        ),
                    );
                } else {
                    text(ui,l.t("Verglichen werden zugeordnete Eingabefelder der XLSX und des eingelesenen Projekts.","Confronto dei dati associati tra XLSX e progetto importato."));
                }
            }
            if self.view == 0 {
                if let Some(check) = &rep.file_name_check {
                    text(ui, check.note(l));
                }
                preview::lost_inputs(ui, rep, l);
                pv_notice(ui, rep, l);
                cost_notice(ui, rep, l);
                if let Some(check) = &rep.cost_block {
                    text(ui, &check.note(l));
                }
            }
            if study.is_some() && matches!(self.view, 0 | 1 | 2) && self.copy.offer(ui, l) {
                return true;
            }
            if study.is_some() && matches!(self.view, 0 | 2) && self.measurement.offer(ui, l) {
                return true;
            }
            if self.pair_tag.is_some() {
                text(
                    ui,
                    l.t(
                        "Der A/B-Bericht enthält beide Einzelprüfungen.",
                        "La relazione A/B include entrambe le verifiche singole.",
                    ),
                );
            } else if let Some(path) = &self.output {
                text(ui, &path.display().to_string());
                if row(
                    ui,
                    "import-open",
                    "FolderOpen",
                    l.t(
                        "Prüfbericht im Ordner zeigen",
                        "Mostra la verifica nella cartella",
                    ),
                ) {
                    open_dir(path);
                }
            } else if row(
                ui,
                "import-save",
                "FileSpreadsheet",
                if rep.roundtrip.is_some() {
                    l.t(
                        "Prüfbericht lokal speichern · PDF, CSV und JSON",
                        "Salva verifica in locale · PDF, CSV e JSON",
                    )
                } else {
                    l.t(
                        "Prüfbericht lokal speichern · CSV und JSON",
                        "Salva verifica in locale · CSV e JSON",
                    )
                },
            ) {
                let base = store::local().join("KlimaHaus");
                let dir = base.join(format!("Import-{}", store::unique()));
                match std::fs::create_dir_all(&base)
                    .map_err(anyhow::Error::from)
                    .and_then(|_| rep.write_localized(&dir, l))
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
            if let Some(full) = cell_page {
                self.cells.show(ui, l, full);
                return true;
            }
            if self.view == 3 {
                ui.checkbox(
                    &mut self.trial_inputs,
                    l.t("Ergänzte Eingaben anzeigen", "Mostra i dati integrati"),
                );
            }
            let view = if self.view == 1
                && self.control.open
                && rep.roundtrip.as_ref().is_some_and(|q| q.replay.is_some())
            {
                if self.control.results { 6 } else { 5 }
            } else if self.view == 3 && self.trial_inputs {
                4
            } else {
                self.view
            };
            let selected = &mut self.selection[view];
            let hint = if view == 1 {
                l.t(
                    "Blatt, Zelle oder Abweichung suchen",
                    "Cerca foglio, cella o differenza",
                )
            } else {
                l.t(
                    "Kennwert, Blatt oder Zelle suchen",
                    "Cerca indicatore, foglio o cella",
                )
            };
            selected.search_hint(ui, ui.make_persistent_id(("import-search", view)), hint);
            if !matches!(view, 4 | 5)
                && row(
                    ui,
                    "import-all",
                    "Search",
                    if selected.show_all {
                        l.t(
                            "Nur Abweichungen und offene Felder",
                            "Solo differenze e dati da verificare",
                        )
                    } else {
                        l.t("Alle verglichenen Felder", "Tutti i campi confrontati")
                    },
                )
            {
                selected.show_all = !selected.show_all;
                selected.page = 0;
            }
            if (rep.roundtrip.as_ref().is_some_and(|q| q.costs.is_some())
                || rep.rows.iter().any(|r| kh::exchange::cost_field(&r.xlsm)))
                && ui
                    .checkbox(
                        &mut selected.only_costs,
                        l.t("Nur Wirtschaftlichkeit", "Solo analisi economica"),
                    )
                    .changed()
            {
                selected.page = 0;
            }
            let filter = selected.filter.trim().to_lowercase();
            let items: Vec<_> = match (&rep.roundtrip, view) {
                (Some(full), 5) => full
                    .replay
                    .iter()
                    .flat_map(|r| &r.adjustments)
                    .filter(|a| !self.control.more || !a.in_preview)
                    .filter_map(|a| a.field(&full.fields).map(|f| Entry::Replay(a, f)))
                    .collect(),
                (Some(full), 6) => full
                    .replay
                    .iter()
                    .flat_map(|r| full.results.iter().zip(&r.readings))
                    .map(|(r, q)| Entry::Trial(r, q))
                    .collect(),
                (Some(full), 3) => full
                    .preview
                    .as_ref()
                    .and_then(|p| p.stages.last())
                    .map(|s| {
                        full.results
                            .iter()
                            .zip(&s.readings)
                            .map(|(r, q)| Entry::Trial(r, q))
                            .collect()
                    })
                    .unwrap_or_default(),
                (Some(full), 4) => full
                    .preview
                    .iter()
                    .flat_map(|p| p.changes.iter())
                    .map(Entry::Added)
                    .collect(),
                (Some(full), 1) => full.fields.iter().map(Entry::Field).collect(),
                (Some(full), 2) => full.results.iter().map(Entry::Result).collect(),
                _ => rep.rows.iter().map(Entry::Export).collect(),
            };
            let items: Vec<_> = items
                .into_iter()
                .filter(|v| selected.show_all || v.attention())
                .filter(|v| !selected.only_costs || v.is_cost())
                .filter(|v| filter.is_empty() || v.includes(&filter, l))
                .collect();
            let count = items.len();
            let first = selected.first(ui, l, count);
            for v in items.into_iter().skip(first).take(PAGE_SIZE) {
                v.show(ui, l);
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
            text(
                ui,
                &format!(
                    "XLSX · SHA-256   {}\nXLSM · SHA-256   {}",
                    rep.export_sha256, rep.import_sha256
                ),
            );
            if let Some(audit) = &rep.roundtrip {
                text(
                    ui,
                    &format!(
                        "{} · SHA-256   {}",
                        l.t("Original", "Originale"),
                        audit.original_sha256
                    ),
                );
            }
            return true;
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        false
    }
    pub(super) fn offer(&mut self, ui: &mut Ui, l: Lang) -> bool {
        if row(
            ui,
            "kh-137-export-proof",
            "FileSpreadsheet",
            l.t(
                "XLSX mit Projektstand vergleichen",
                "Confronta XLSX e dati applicati",
            ),
        ) {
            self.sent.open = true;
            ui.ctx().request_repaint();
        }
        self.sent.open
    }

    pub(super) fn actions(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        s: &Study,
        t: &Arc<Template>,
        run: &Arc<Run>,
    ) {
        let ready = || {
            run.result
                .exports
                .iter()
                .filter(|item| item.issue.is_none() && item.different == 0)
        };
        if ready().next().is_none() {
            return;
        }
        text(ui, l.t(
            "Nach dem Speichern die empfangene XLSM mit dem zugeordneten Export vergleichen.",
            "Dopo il salvataggio confrontare il file XLSM di destinazione con l’esportazione associata.",
        ));
        let original = self.reference(ui, l, s, t, run);
        #[cfg(not(windows))]
        field(
            ui,
            l.t(
                "Pfad zur eingelesenen XLSM",
                "Percorso del file XLSM importato",
            ),
            &mut self.location,
        );
        for item in ready() {
            if item.layout == kh::exchange::Layout::Launcher {
                note(
                    ui,
                    &format!("{} · {}", item.label(l), item.layout.import_guide(l)),
                    true,
                );
            }
            let label = if item.phase == "doc-04" {
                l.t("Import prüfen · Antrag", "Verifica importazione · domanda")
            } else {
                l.t("Import prüfen · Endstand", "Verifica importazione · finale")
            };
            if row(
                ui,
                &format!("import-{}-{}", item.phase, item.sha256),
                "FileSpreadsheet",
                label,
            ) {
                #[cfg(windows)]
                let path = rfd::FileDialog::new()
                    .add_filter("ProCasaClima", &["xlsm"])
                    .pick_file();
                #[cfg(not(windows))]
                let path = Some(self.location.trim().trim_matches('"'))
                    .filter(|f| !f.is_empty() && !f.starts_with("//") && !f.contains("://"))
                    .map(PathBuf::from);
                let Some(path) = path else { return };
                let cfg = Settings::for_case(&s.project, s.case());
                let source = cfg
                    .audit
                    .evidence
                    .get(&item.phase)
                    .and_then(|files| {
                        files
                            .iter()
                            .find(|f| f.scope == run.result.review.scope && f.sha256 == item.sha256)
                    })
                    .cloned();
                let Some(source) = source else {
                    self.error = l.t("Beleg prüfen", "Verificare il documento").into();
                    return;
                };
                self.launch(
                    path,
                    t.clone(),
                    Export::Attached(source),
                    original,
                    item.label(l),
                    run.result.model_sha256.clone(),
                );
                ui.ctx().request_repaint();
                return;
            }
        }
    }
    pub(super) fn launch(
        &mut self,
        path: PathBuf,
        t: Arc<Template>,
        source: Export,
        original: Option<kh::saved::Saved>,
        phase: String,
        stamp: String,
    ) {
        self.file = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        self.phase = phase;
        self.stamp = stamp;
        self.error.clear();
        match work(move || {
            let file = match &source {
                Export::Attached(record) => record.file()?,
                Export::File { path, .. } => path.clone(),
            };
            let mut files = None;
            let result = if let Some(reference) = original {
                let origin = reference.path()?;
                let report = imported::compare_with(&t, Some(&origin), &file, &path)?;
                files = Some(imported::reconcile::Files {
                    original: origin,
                    export: file.clone(),
                    imported: path.clone(),
                });
                anyhow::ensure!(
                    report
                        .roundtrip
                        .as_ref()
                        .is_some_and(|v| v.original_sha256 == reference.sha256),
                    "Original · SHA-256"
                );
                report
            } else {
                imported::compare(&t, &file, &path)?
            };
            match source {
                Export::Attached(record) => {
                    anyhow::ensure!(record.sha256 == result.export_sha256, "XLSX · SHA-256")
                }
                Export::File { expected, .. } => anyhow::ensure!(
                    result.project == expected,
                    "Projekt oder Variante des Exports prüfen / Verificare progetto o variante dell’esportazione · E13"
                ),
            }
            Ok((result, files))
        }) {
            Ok(j) => self.job = Some(j),
            Err(e) => self.error = e,
        }
    }
}
