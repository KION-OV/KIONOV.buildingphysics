//! The preview and the exported drawings share the same model-space shapes.
//! A working drawing always goes to its own directory, outside the dossier.
use super::{
    static_view::{Job, poll, work},
    store,
};
use crate::{
    klimahaus::{self as kh, cad, details, static137::Settings},
    model::Lang,
    study::Study,
    ui::{
        pages::{empty, n},
        style::*,
    },
};
use egui::{ComboBox, Rect, Ui, Vec2};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};
mod aid;
mod areas;
mod incoming;
mod measurements;
mod preview;
mod storeys;
mod submission;
mod wb;

#[derive(Default)]
pub(super) struct State {
    cache: Option<(String, Lang, Result<Arc<Book>, String>)>,
    group: usize,
    page: [usize; 10],
    zoom: f32,
    pan: Vec2,
    back: Vec<Location>,
    task: Option<Job<Finished>>,
    inbound: incoming::Incoming,
    file: Option<PathBuf>,
    picture: Option<String>,
    copies: Option<(usize, String)>,
    wb: wb::Panel,
    error: String,
    storeys: storeys::Storeys,
    measurements: measurements::Inspection,
    kit: aid::Registration,
}
struct Location {
    group: usize,
    index: usize,
    zoom: f32,
    pan: Vec2,
}

enum Export {
    All,
    Copies(cad::series::Format),
    PlanningAid,
    Sheet(String),
    Picture(Arc<Book>, usize, wb::Request),
}
enum Open {
    Plan,
    Copies(usize, String),
    Directory,
    Picture(String),
}
struct Finished {
    path: PathBuf,
    key: String,
    open: Open,
}
struct Book {
    drawings: [Vec<Sheet>; 10],
    nature: Vec<kh::nature::Sheet>,
    schedule: details::Schedule,
    submission: kh::submission::Set,
    aid: kh::aid::Aid,
    areas: Vec<kh::takeoff::Floor>,
    volumes: Vec<kh::takeoff::volume::Sheet>,
    walls: Vec<kh::takeoff::envelope::Page>,
    envelope: kh::takeoff::envelope::Schedule,
    multi: bool,
    rooms: usize,
    net: f64,
    openings: kh::geometry::atria::Schedule,
}
struct Sheet {
    code: String,
    name: String,
    shapes: Vec<kh::Shape>,
    ref_idx: usize,
}
impl Book {
    fn new(s: &Study, l: Lang) -> anyhow::Result<Self> {
        let c = s.case();
        let inv = kh::derive(&s.project, c)?;
        let schedule = details::derive(s, s.selected, &inv, l);
        let mut drawings: [Vec<Sheet>; 10] = Default::default();
        let mut nature = kh::nature::derive(&s.project, c, &inv, l)?;
        let settings = Settings::for_case(&s.project, c);
        let takeoff = kh::takeoff::Sheets::new(&inv, settings.surfaces_confirmed)?;
        let submission =
            kh::submission::Set::new(&inv, &takeoff, &s.project.name, l, &settings, c, &nature);
        let aid = kh::aid::Aid::derive(&s.project, c, &settings, &inv, &takeoff, l);
        for (i, p) in aid.pages.iter().enumerate() {
            drawings[9].push(Sheet {
                code: p.code.clone(),
                name: p.title.clone(),
                shapes: p.preview(),
                ref_idx: i,
            });
        }
        for (i, sheet) in nature.iter_mut().enumerate() {
            drawings[if sheet.subject == kh::nature::Subject::Openings {
                6
            } else {
                5
            }]
            .push(Sheet {
                code: sheet.code.clone(),
                name: sheet.title.clone(),
                shapes: std::mem::take(&mut sheet.shapes),
                ref_idx: i,
            });
        }
        for &floor in inv.floors.keys() {
            let ground = c.model.shell.ground;
            let name = if floor == ground {
                l.t("Erdgeschoss", "Piano terra").into()
            } else if floor > ground {
                format!("{} {}", l.t("Obergeschoss", "Piano"), floor - ground)
            } else {
                format!("{} {}", l.t("Untergeschoss", "Interrato"), ground - floor)
            };
            drawings[0].push(Sheet {
                code: format!("KH-02-{floor}"),
                name,
                ref_idx: floor,
                shapes: inv
                    .shapes
                    .iter()
                    .filter(|v| v.floor == floor)
                    .cloned()
                    .collect(),
            });
        }
        for (i, p) in submission.pages.iter().enumerate() {
            drawings[8].push(Sheet {
                code: p.code.clone(),
                name: p.name(l),
                ref_idx: i,
                shapes: vec![],
            });
        }
        let kh::takeoff::Sheets {
            floors: mut areas,
            mut volumes,
            shell: envelope,
            pages: mut walls,
        } = takeoff;
        for (i, t) in areas.iter_mut().enumerate() {
            drawings[7].push(Sheet {
                code: t.code.clone(),
                name: t.title(l),
                ref_idx: i,
                shapes: std::mem::take(&mut t.shapes),
            });
        }
        for (i, t) in walls.iter_mut().enumerate() {
            drawings[7].push(Sheet {
                code: t.code.clone(),
                name: t.title(l),
                ref_idx: i,
                shapes: std::mem::take(&mut t.shapes),
            });
        }
        for (i, t) in volumes.iter_mut().enumerate() {
            if !t.shapes.is_empty() {
                drawings[7].push(Sheet {
                    code: t.code.clone(),
                    name: t.title(l),
                    ref_idx: i,
                    shapes: std::mem::take(&mut t.shapes),
                });
            }
        }
        for (i, v) in inv.views.into_iter().enumerate() {
            let code = v.code;
            let (g, name) = if let Some(angle) = v.plan_angle_deg {
                (
                    2,
                    format!("{} · {}°", l.t("Fassade", "Facciata"), l.num(angle, 1)),
                )
            } else {
                let tag = code.rsplit('-').next().unwrap_or("A");
                (1, format!("{} {tag}–{tag}", l.t("Schnitt", "Sezione")))
            };
            drawings[g].push(Sheet {
                code,
                name,
                shapes: v.shapes,
                ref_idx: i,
            });
        }
        for (i, v) in schedule.positions.iter().enumerate() {
            drawings[3].push(Sheet {
                code: v.code.clone(),
                name: v.name.clone(),
                shapes: v.shapes.clone(),
                ref_idx: i,
            });
        }
        for (i, v) in schedule.details.iter().enumerate() {
            drawings[4].push(Sheet {
                code: v.code.clone(),
                name: v.name.clone(),
                shapes: v.shapes.clone(),
                ref_idx: i,
            });
        }
        Ok(Self {
            drawings,
            aid,
            submission,
            areas,
            volumes,
            walls,
            envelope,
            nature,
            schedule,
            multi: inv.cad_source.is_some(),
            rooms: c.model.zones.len(),
            net: inv.totals.net_m2,
            openings: inv.openings,
        })
    }
}
fn key(s: &Study) -> String {
    let c = s.case();
    let cfg = Settings::for_case(&s.project, c);
    store::fingerprint(&(
        kh::static137::review::scope(&s.project, c, &cfg),
        &c.ham_details,
        s.selected,
        s.joint_runs.iter().map(|q| &q.stamp).collect::<Vec<_>>(),
    ))
}
fn output_key(s: &Study, open: &Open) -> String {
    if matches!(open, Open::Copies(..)) {
        // The folder includes every variant. A change to another case
        // while it is being written also invalidates the displayed result.
        store::fingerprint(&(&s.project, key(s)))
    } else {
        key(s)
    }
}
fn open_index(dir: &Path, digest: &str, l: Lang) -> Result<(), String> {
    let path = dir.join("Planverzeichnis.html");
    if dir.is_symlink()
        || path.is_symlink()
        || !matches!(store::read(&path, 16), Ok(data) if store::hash(&data) == digest)
    {
        return Err(l
            .t(
                "Planverzeichnis fehlt oder wurde geändert. Die Arbeitskopien erneut erstellen.",
                "Elenco tavole mancante o modificato. Ricreare le copie di lavoro.",
            )
            .into());
    }
    open_location(&path)
}

fn directory(p: &Path) -> Result<(), String> {
    let d = if p.is_dir() {
        p
    } else {
        p.parent().unwrap_or(p)
    };
    open_location(d)
}
pub(super) fn open_location(d: &Path) -> Result<(), String> {
    Command::new(if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    })
    .arg(d)
    .spawn()
    .map(|_| ())
    .map_err(|e| format!("{e} · {}", d.display()))
}
fn program() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KIONOV_PLAN_EXE").map(PathBuf::from) {
        return (p.is_absolute() && p.is_file()).then_some(p);
    }
    let exe = std::env::current_exe().ok()?;
    let root = exe.parent()?;
    #[cfg(windows)]
    let choices = [
        "KIONOV-plan.exe",
        "../Plan-Rust/KIONOV-plan-0.9.9-Anschluesse.exe",
        "../Plan-Rust/KIONOV-plan.exe",
    ];
    #[cfg(not(windows))]
    let choices = [
        "KIONOV-plan",
        "../Plan-Rust/KIONOV-plan",
        "../Plan-Rust/Linux/KIONOV-plan",
    ];
    choices
        .iter()
        .map(|p| root.join(p))
        .find(|p| p.is_file())
        .and_then(|p| p.canonicalize().ok())
}
impl State {
    fn reset(&mut self) {
        self.measurements.clear();
        self.pan = Vec2::ZERO;
        self.zoom = 1.;
    }
    fn sync(&mut self, s: &Study, l: Lang) -> Result<Arc<Book>, String> {
        let current = key(s);
        let changed = self.cache.as_ref().is_none_or(|(k, _, _)| *k != current);
        if changed || self.cache.as_ref().is_some_and(|(_, prev, _)| *prev != l) {
            let next = Book::new(s, l).map(Arc::new).map_err(|e| format!("{e:#}"));
            self.cache = Some((current, l, next));
        }
        if changed {
            self.reset();
            self.back.clear();
            self.file = None;
            self.wb = wb::Panel::default();
            self.picture = None;
            self.copies = None;
            self.inbound.reset();
        }
        let b = self.cache.as_ref().unwrap().2.clone()?;
        if self.group >= 5 && b.drawings[self.group].is_empty() {
            self.group = 0;
        }
        for (j, group) in b.drawings.iter().enumerate() {
            self.page[j] = self.page[j].min(group.len().saturating_sub(1));
        }
        Ok(b)
    }
    fn current<'a>(&self, b: &'a Book) -> Option<&'a Sheet> {
        b.drawings[self.group].get(self.page[self.group])
    }
    fn remember(&mut self) {
        self.back.push(Location {
            group: self.group,
            index: self.page[self.group],
            zoom: self.zoom,
            pan: self.pan,
        });
    }
    fn return_to_sheet(&mut self) -> bool {
        let Some(previous) = self.back.pop() else {
            return false;
        };
        self.measurements.clear();
        self.group = previous.group;
        self.page[self.group] = previous.index;
        self.zoom = previous.zoom;
        self.pan = previous.pan;
        true
    }
    fn detail(&mut self, b: &Book, code: &str) {
        if let Some(i) = b.drawings[4].iter().position(|v| v.code == code) {
            self.remember();
            self.group = 4;
            self.page[4] = i;
            self.reset();
        }
    }
    fn start(&mut self, s: &Study, l: Lang, export: Export) {
        if self.task.is_some() {
            return;
        }
        self.error.clear();
        self.picture = None;
        self.copies = None;
        let root = store::local()
            .join("KlimaHaus")
            .join("Plaene")
            .join(store::unique());
        let study = s.clone();
        match work(move || {
            let (path, open) = match export {
                Export::Sheet(code) => (cad::working(&study, &code, &root, l)?, Open::Plan),
                Export::PlanningAid => {
                    kh::aid::export(&study, &root, l)?;
                    (root, Open::Directory)
                }
                Export::Copies(format) => {
                    let count = cad::series::export(&study, &root, l, format)?;
                    let digest = store::file_hash(&root.join("Planverzeichnis.html"))?;
                    (root, Open::Copies(count, digest))
                }
                Export::All => {
                    kh::export(&study, &root, l)?;
                    (root, Open::Directory)
                }
                Export::Picture(b, _, wb::Request::Variant) => {
                    study.linked_ok()?;
                    details::wb::variant(&root, &b.schedule, study.project.sample, l)?;
                    (
                        root,
                        Open::Picture(format!("{}   ·   WB-Liste.csv", b.schedule.variant)),
                    )
                }
                Export::Picture(b, i, wb::Request::One(choice)) => {
                    study.linked_ok()?;
                    details::wb::selected(&root, &b.schedule, study.project.sample, i, choice, l)?;
                    let d = &b.schedule.details[i];
                    (
                        root,
                        Open::Picture(format!("{}   ·   {}", d.code, choice.filename(d))),
                    )
                }
            };
            Ok(Finished {
                path,
                key: output_key(&study, &open),
                open,
            })
        }) {
            Ok(task) => self.task = Some(task),
            Err(e) => self.error = e,
        }
    }
    pub(super) fn cancel(&mut self) -> bool {
        self.storeys.cancel()
            || self.inbound.cancel()
            || self.measurements.clear()
            || self.return_to_sheet()
    }

    pub(super) fn take_plan(&mut self) -> Option<cad::handback::Draft> {
        self.inbound.take()
    }

    #[cfg(test)]
    pub(super) fn import_test(&mut self, s: &Study, file: PathBuf) {
        self.inbound.start(s, file);
    }

    #[cfg(test)]
    pub(super) fn storeys_test(&mut self, s: &Study, file: PathBuf) {
        self.storeys.start(s, file);
    }

    pub(super) fn completed(&mut self, ui: &Ui, s: &Study, l: Lang) {
        self.inbound.poll(ui, s, l);
        self.storeys.poll(ui, s, l);
        if let Some(done) = poll(ui, &mut self.task) {
            self.error = done
                .and_then(|out| {
                    if out.key != output_key(s, &out.open) {
                        return Err(l
                            .t(
                                "Pläne gehören zum vorigen Stand.",
                                "Tavole della revisione precedente.",
                            )
                            .to_owned());
                    }
                    self.file = Some(out.path.clone());
                    if let Open::Copies(count, digest) = out.open {
                        self.copies = Some((count, digest));
                        return Ok(());
                    }
                    if let Open::Picture(saved) = out.open {
                        self.picture = Some(saved);
                        return Ok(());
                    }
                    if matches!(out.open, Open::Plan)
                        && let Some(p) = program()
                    {
                        let mut cmd = Command::new(&p);
                        if let Some(dir) = p.parent() {
                            cmd.current_dir(dir);
                        }
                        cmd.arg(&out.path)
                            .spawn()
                            .map_err(|e| format!("KIONOV.plan · {e}"))?;
                        Ok(())
                    } else {
                        directory(&out.path)
                    }
                })
                .err()
                .unwrap_or_default();
        }
    }
    pub(super) fn page(&mut self, ui: &mut Ui, mut r: Rect, s: &Study, l: Lang) {
        let b = match self.sync(s, l) {
            Ok(b) => b,
            Err(e) => {
                empty(
                    ui,
                    r,
                    "Layers",
                    l.t("Planstand prüfen", "Verificare il modello"),
                    &e,
                );
                return;
            }
        };
        if self.inbound.page(ui, r, l) {
            return;
        }
        // Very small windows place the general work area in a scrolling
        // container. Fit the drawing into its visible part, keeping both
        // the section links and the navigation hint above the status bar.
        let visible = ui.clip_rect().bottom() - r.top();
        if visible >= 245. {
            r.max.y = r.max.y.min(ui.clip_rect().bottom() - 2.);
        }
        let extra = b
            .nature
            .iter()
            .filter(|v| v.subject != kh::nature::Subject::Openings)
            .collect::<Vec<_>>();
        let names = [
            l.t("Grundriss", "Pianta"),
            l.t("Schnitt", "Sezione"),
            l.t("Fassade", "Facciata"),
            l.t("Positionen", "Posizioni"),
            l.t("Details", "Dettagli"),
            if extra
                .iter()
                .all(|q| q.subject == kh::nature::Subject::Pressure)
            {
                "BDT"
            } else if extra.iter().all(|q| q.subject == kh::nature::Subject::Sun) {
                l.t("Sonne", "Sole")
            } else if extra.iter().all(|q| q.subject == kh::nature::Subject::Slab) {
                l.t("Erdreich", "Terreno")
            } else if extra
                .iter()
                .all(|q| q.subject == kh::nature::Subject::Collectors)
            {
                l.t("Solaranlagen", "Impianti solari")
            } else if extra
                .iter()
                .all(|q| q.subject == kh::nature::Subject::Parcel)
            {
                l.t("Grundstück", "Lotto")
            } else if extra
                .iter()
                .all(|q| q.subject == kh::nature::Subject::Voids)
            {
                l.t("Lufträume", "Doppie altezze")
            } else if extra
                .iter()
                .all(|q| q.subject == kh::nature::Subject::Adjacent)
            {
                l.t("Nebenräume", "Locali adiacenti")
            } else if extra.iter().all(|q| {
                matches!(
                    q.subject,
                    kh::nature::Subject::Phases | kh::nature::Subject::Facade
                )
            }) {
                l.t("Bauphasen", "Fasi")
            } else if extra.iter().any(|q| {
                matches!(
                    q.subject,
                    kh::nature::Subject::Pressure
                        | kh::nature::Subject::Sun
                        | kh::nature::Subject::Slab
                        | kh::nature::Subject::Voids
                        | kh::nature::Subject::Adjacent
                        | kh::nature::Subject::Shaft
                        | kh::nature::Subject::Dormer
                        | kh::nature::Subject::Collectors
                        | kh::nature::Subject::Parcel
                        | kh::nature::Subject::Phases
                        | kh::nature::Subject::Facade
                )
            }) {
                l.t("Prüfpläne", "Verifiche")
            } else {
                "Nature"
            },
            l.t("Öffnungen", "Aperture"),
            l.t("Flächen", "Superfici"),
            l.t("Einreichplan", "Tavola"),
            l.t("DXF-Hilfe", "Guida DXF"),
        ];
        let ids = [0, 8, 7, 9, 1, 2, 3, 4, 5, 6]
            .into_iter()
            .filter(|&i| i < 5 || !b.drawings[i].is_empty())
            .collect::<Vec<_>>();
        let names = ids.iter().map(|&i| names[i]).collect::<Vec<_>>();
        let active = ids
            .iter()
            .position(|&i| i == self.group)
            .unwrap_or_default();
        let head = boxat(
            r.left(),
            r.top(),
            r.width().min(122. * names.len() as f32),
            35.,
        );
        // The labels depend on the language and the active evidence types.
        // Measure the selected (bold) label before committing to one row.
        let width = (head.width() - 6.) / names.len() as f32;
        let wrap = names.len() > 5
            && names.iter().any(|label| {
                ui.painter()
                    .layout_no_wrap((*label).to_owned(), bold(10.5), INK)
                    .size()
                    .x
                    + 7.
                    > width
            });
        let choice = if wrap {
            let at = names.len().div_ceil(2);
            let first = tabs(ui, head, "kh-plan-group", &names[..at], active);
            let next = head.translate(Vec2::new(0., 38.));
            let second = tabs(
                ui,
                next,
                "kh-plan-more",
                &names[at..],
                active.checked_sub(at).unwrap_or(usize::MAX),
            );
            r.min.y += 38.;
            first.or_else(|| second.map(|i| i + at))
        } else {
            tabs(ui, head, "kh-plan-group", &names, active)
        };
        if let Some(i) = choice {
            self.group = ids[i];
            self.back.clear();
            self.reset();
        }
        r.min.y += 46.;
        let choices = &b.drawings[self.group];
        let current = self.page[self.group];
        let Some(sheet) = choices.get(current) else {
            empty(
                ui,
                r,
                "Layers",
                l.t("Keine Geometrie", "Geometria assente"),
                l.t(
                    "Hülle und Anschlüsse des Modells prüfen.",
                    "Verificare involucro e nodi.",
                ),
            );
            return;
        };
        let w = (r.width() - 110.).max(100.);
        let mut line = sub(ui, boxat(r.left(), r.top(), w, 35.), "kh-sheet-selection");
        let label = |v: &Sheet| format!("{}   ·   {}", v.code, v.name);
        ComboBox::from_id_salt(("kh-sheet", self.group))
            .width(w - 8.)
            .height((r.height() - 65.).clamp(140., 385.))
            .selected_text(label(sheet))
            .show_ui(&mut line, |ui| {
                for (i, v) in choices.iter().enumerate() {
                    ui.selectable_value(&mut self.page[self.group], i, label(v));
                }
            });
        if current != self.page[self.group] {
            self.reset();
        }
        let target = &choices[self.page[self.group]];
        for (i, ico, title) in [
            (0, "minus", l.t("Verkleinern", "Riduci")),
            (1, "Plus", l.t("Vergrößern", "Ingrandisci")),
            (2, "fit", l.t("Einpassen", "Adatta")),
        ] {
            if icon_btn(
                ui,
                boxat(r.right() - 100. + 34. * i as f32, r.top(), 31., 31.),
                title,
                ico,
            ) {
                if i == 2 {
                    self.reset()
                } else {
                    self.zoom = (self.zoom * if i == 0 { 0.8 } else { 1.25 }).clamp(0.5, 12.);
                }
            }
        }
        r.min.y += 40.;
        panel(ui.painter(), r);
        let canvas = r.shrink(8.);
        let caption = boxat(canvas.left(), canvas.bottom() - 24., canvas.width(), 24.);
        let mut area = canvas;
        area.max.y -= 30.;
        let overview = b
            .submission
            .pages
            .get(target.ref_idx)
            .filter(|v| v.code == target.code);
        let hover = preview::show(
            ui,
            area,
            l,
            s,
            target,
            &b.openings,
            overview,
            b.volumes
                .get(target.ref_idx)
                .filter(|v| v.code == target.code),
            if self.group == 4 {
                b.schedule.details.get(target.ref_idx)
            } else {
                None
            },
            &mut self.pan,
            &mut self.zoom,
            &mut self.measurements,
        );
        let status = hover
            .as_ref()
            .map(|h| h.0.clone())
            .or_else(|| {
                self.measurements
                    .selected(target)
                    .map(|sh| measurements::info(sh, l))
            })
            .unwrap_or_else(|| {
                let label = match self.group {
                    3 => l.t(
                        "Positionsnummer für das Detail wählen",
                        "Scegli una posizione per il dettaglio",
                    ),
                    4 => l.t(
                        "Schicht auswählen, um den Aufbau zu prüfen",
                        "Punta gli strati per vedere i materiali",
                    ),
                    8 if overview.is_some_and(|p| !p.components.is_empty()) => {
                        if self.zoom <= 1.01 {
                            l.t(
                                "Schnitt oder Tabelle zum Vergrößern anklicken",
                                "Fai clic su sezione o tabella per ingrandire",
                            )
                        } else {
                            l.t(
                                "Ziehen zum Verschieben · Doppelklick für das ganze Blatt",
                                "Trascina per spostare · Doppio clic per la tavola intera",
                            )
                        }
                    }
                    8 => l.t(
                        "Planfeld öffnet das Einzelblatt · Scrollen zum Zoomen",
                        "Seleziona un riquadro per aprire il dettaglio · Rotella per lo zoom",
                    ),
                    _ => l.t(
                        "Ziehen zum Verschieben · Doppelklick zum Einpassen",
                        "Trascina per spostare · Doppio clic per adattare",
                    ),
                };
                format!(
                    "{}/{}   ·   {label}",
                    self.page[self.group] + 1,
                    choices.len()
                )
            });
        fit(ui.painter(), caption, &status, font(12.), DIM);
        if let Some((_, Some(code))) = hover {
            if self.group == 8 {
                if let Some((group, i)) = b.drawings.iter().enumerate().find_map(|(g, v)| {
                    v.iter()
                        .position(|sheet| sheet.code == code)
                        .map(|p| (g, p))
                }) {
                    self.remember();
                    self.group = group;
                    self.page[group] = i;
                    self.reset();
                }
            } else {
                self.detail(&b, &code);
            }
        }
    }
    pub(super) fn panel(
        &mut self,
        ui: &mut Ui,
        s: &Study,
        l: Lang,
        pending: bool,
    ) -> Option<Settings> {
        let current = self.sync(s, l);
        if self.inbound.side(ui, l) {
            return None;
        }
        let cfg = Settings::for_case(&s.project, s.case());
        if self.storeys.active() {
            return self.storeys.panel(ui, s, l, cfg);
        }
        if let Ok(b) = current {
            if let Some(sheet) = self.current(&b) {
                heading(ui, &sheet.code);
                text(ui, &sheet.name);
                ui.add_space(6.);
                if self.measurements.show(ui, l, sheet) {
                    return None;
                }
                if self.group == 4
                    && let Some(d) = b.schedule.details.get(sheet.ref_idx)
                    && let Some(span) = &d.span
                {
                    let [a, z] = span.range_m;
                    pair(
                        ui,
                        l.t("Höhenbereich", "Quote del tratto"),
                        format!("{} – {} m", l.num(a, 3), l.num(z, 3)),
                    );
                    pair(
                        ui,
                        l.t("Abschnittslänge", "Lunghezza del tratto"),
                        n(l, z - a, 3, "m"),
                    );
                    pair(
                        ui,
                        l.t("Modelllänge", "Lunghezza nel modello"),
                        n(l, d.length, 3, "m"),
                    );
                    let title = if span.with_partition {
                        l.t("Ohne Innenwand", "Senza tramezzo")
                    } else {
                        l.t("Mit Innenwand", "Con tramezzo")
                    };
                    if let Some(q) = b.schedule.lines.iter().find(|q| q.id == span.peer)
                        && row(
                            ui,
                            "kh-height-peer",
                            "right",
                            &format!("{title} · {}", q.id),
                        )
                    {
                        if self.back.last().is_some_and(|p| {
                            p.group == 4
                                && b.drawings[4]
                                    .get(p.index)
                                    .is_some_and(|v| v.code == q.detail)
                        }) {
                            self.return_to_sheet();
                        } else {
                            self.detail(&b, &q.detail);
                        }
                        return None;
                    }
                    ui.add_space(6.);
                }
                if self.task.is_none() {
                    if let (Some((count, digest)), Some(dir)) = (&self.copies, &self.file) {
                        if row(
                            ui,
                            "kh-copies-index",
                            "FileText",
                            l.t("Planverzeichnis öffnen", "Apri elenco tavole"),
                        ) {
                            self.error = open_index(dir, digest, l).err().unwrap_or_default();
                        }
                        let label = match l {
                            Lang::De => format!("Ordner mit {count} Kopien öffnen"),
                            Lang::It => format!("Apri cartella con {count} copie"),
                        };
                        if row(ui, "kh-copies-dir", "Folder", &label) {
                            self.error = directory(dir).err().unwrap_or_default();
                        }
                    }
                    let title = if program().is_some() {
                        l.t("In KIONOV.plan öffnen", "Apri in KIONOV.plan")
                    } else {
                        l.t("Arbeitskopie erstellen", "Crea copia di lavoro")
                    };
                    if (self.group == 8 || !sheet.shapes.is_empty())
                        && action(ui, "kh-one-plan", title, "Pencil", true)
                    {
                        self.start(s, l, Export::Sheet(sheet.code.clone()));
                    }
                    if self.group == 4
                        && let (Some(saved), Some(path)) = (&self.picture, &self.file)
                    {
                        if row(
                            ui,
                            "kh-plan-folder",
                            "Folder",
                            l.t(
                                "JPG gespeichert · Ordner öffnen",
                                "JPG salvato · Apri cartella",
                            ),
                        ) {
                            self.error = directory(path).err().unwrap_or_default();
                        }
                        text(ui, saved);
                    }
                    if self.group == 4
                        && !sheet.shapes.is_empty()
                        && let Some(d) = b.schedule.details.get(sheet.ref_idx)
                        && let Some(choice) = self.wb.show(ui, d, l, pending)
                    {
                        self.start(s, l, Export::Picture(b.clone(), sheet.ref_idx, choice));
                    }
                    if let Some(first) = sheet.shapes.iter().find(|q| q.layer == "KH-CHAIN")
                        && row(
                            ui,
                            "kh-measures",
                            "Table2",
                            l.t("Maßketten prüfen", "Verifica quote"),
                        )
                    {
                        self.measurements.select(sheet, first);
                        ui.ctx().request_repaint();
                        return None;
                    }
                    if self.group == 9
                        && row(
                            ui,
                            "kh-export-aid",
                            "Download",
                            l.t(
                                "DXF und Tabellen für alle Varianten",
                                "DXF e tabelle di tutte le varianti",
                            ),
                        )
                    {
                        self.start(s, l, Export::PlanningAid);
                    }
                    if self.group == 0 || sheet.code.starts_with("KH-30-") {
                        if sheet.code.starts_with("KH-30-") {
                            text(ui,l.t("Grenze und Teilflächen in der Arbeitskopie verschieben. Alle Kanten müssen geschlossen bleiben.","Sposta il confine e le superfici nella copia di lavoro. Mantieni chiusi i contorni."));
                        }
                        self.inbound.pick(ui, s, l, self.file.as_deref());
                    }
                    let format = cad::series::preferred();
                    if row(
                        ui,
                        "kh-work-plans",
                        "Pencil",
                        match format {
                            cad::series::Format::Native if pending => {
                                l.t("Übernommenen Stand als .kplan", "Dati applicati in .kplan")
                            }
                            cad::series::Format::Json if pending => {
                                l.t("Kopien vom übernommenen Stand", "Copie dei dati applicati")
                            }
                            cad::series::Format::Native => l.t(
                                "Alle Pläne als .kplan speichern",
                                "Salva tutte le tavole in .kplan",
                            ),
                            cad::series::Format::Json => l.t(
                                "Alle für KIONOV.plan speichern",
                                "Salva tutto per KIONOV.plan",
                            ),
                        },
                    ) {
                        self.start(s, l, Export::Copies(format));
                    }
                    if row(
                        ui,
                        "kh-all-plans",
                        "Download",
                        if pending {
                            l.t("Übernommenen Stand exportieren", "Esporta i dati applicati")
                        } else {
                            l.t("Alle Pläne exportieren", "Esporta tutte le tavole")
                        },
                    ) {
                        self.start(s, l, Export::All);
                    }
                } else {
                    text(ui, l.t("Pläne werden erstellt …", "Preparazione tavole …"));
                    ui.ctx().request_repaint();
                }
                if let Some(p) = &self.file
                    && self.copies.is_none()
                    && (self.picture.is_none() || self.group != 4)
                    && row(
                        ui,
                        "kh-plan-folder",
                        "Folder",
                        l.t("Letzten Ordner öffnen", "Apri ultima cartella"),
                    )
                {
                    self.error = directory(p).err().unwrap_or_default();
                }
                if let Some(previous) = self.back.last() {
                    if row(
                        ui,
                        "kh-plan-back",
                        "back",
                        if previous.group == 8 {
                            l.t("Zum Einreichplan", "Torna alla tavola")
                        } else if previous.group == 3 {
                            l.t("Zur Position", "Torna alla posizione")
                        } else {
                            l.t("Zum vorigen Blatt", "Torna al foglio precedente")
                        },
                    ) {
                        self.return_to_sheet();
                        return None;
                    }
                }
                ui.add_space(8.);
                if self.group == 4
                    && let Some(d) = b.schedule.details.get(sheet.ref_idx)
                {
                    if d.span.is_none() {
                        pair(ui, l.t("Anzahl", "Numero"), d.count.to_string());
                        pair(
                            ui,
                            l.t("Gesamtlänge", "Lunghezza totale"),
                            n(l, d.length, 2, "m"),
                        );
                    }
                    pair(
                        ui,
                        "ψ",
                        d.psi
                            .map(|v| n(l, v, 3, "W/(mK)"))
                            .unwrap_or_else(|| "–".into()),
                    );
                    if !d.limits.is_empty() {
                        heading(ui, l.t("Thermische Grenze", "Limite termico"));
                        for q in &d.limits {
                            pair(
                                ui,
                                &format!("{} · {}", q.arm, q.key),
                                n(l, q.u, 3, "W/(m²K)"),
                            );
                            pair(ui, l.t("Thermisch", "Termico"), n(l, q.thermal_mm, 2, "mm"));
                            pair(ui, l.t("Außerhalb", "Esterno"), n(l, q.outside_mm, 2, "mm"));
                            if q.added_mm > 0. {
                                pair(
                                    ui,
                                    l.t("Davon ergänzt", "Di cui aggiunti"),
                                    n(l, q.added_mm, 2, "mm"),
                                );
                            }
                        }
                    }
                    if !d.references.is_empty() {
                        heading(ui, l.t("Hinterlegte Nachweise", "Verifiche indicate"));
                        for q in &d.references {
                            let (name, source) = q.lines(l);
                            text(ui, &name);
                            text(ui, &source);
                        }
                    }
                    for msg in &d.note {
                        note(ui, msg, true);
                    }
                    if !d.layers.is_empty() {
                        heading(ui, l.t("Schichtaufbau", "Stratigrafia"));
                    }
                    for t in &d.layers {
                        pair(ui, &t.caption(l), n(l, t.mm, 2, "mm"));
                    }
                    if d.example {
                        note(
                            ui,
                            l.t(
                                "Beispielaufbau. Anschluss fachlich bestätigen.",
                                "Esempio. Verificare tecnicamente il nodo.",
                            ),
                            true,
                        );
                    }
                } else if self.group == 7 {
                    if sheet.code.starts_with("KH-06-") {
                        if let Some(page) = b.walls.get(sheet.ref_idx)
                            && let Some(summary) =
                                b.envelope.floors.iter().find(|f| f.floor == page.floor)
                        {
                            areas::walls(ui, l, page, summary);
                        }
                    } else if sheet.code.starts_with("KH-03-V") {
                        if let Some(v) = b.volumes.get(sheet.ref_idx) {
                            areas::volume(ui, l, v);
                        }
                    } else if let Some(s) = b.areas.get(sheet.ref_idx) {
                        areas::panel(ui, l, s);
                    }
                } else if self.group == 8 {
                    if let Some(page) = b.submission.pages.get(sheet.ref_idx) {
                        submission::panel(ui, l, &b.submission, page);
                    }
                } else if self.group == 9 {
                    if self.kit.show(ui, l, &b.aid) {
                        if let Some((hash, _, _)) = &mut self.cache {
                            hash.clear();
                        }
                        self.error.clear();
                        ui.ctx().request_repaint();
                        return None;
                    }
                    if let Some(page) = b.aid.pages.get(sheet.ref_idx)
                        && let Some(i) = aid::panel(ui, l, &b, page)
                    {
                        self.remember();
                        self.group = 7;
                        self.page[7] = i;
                        self.reset();
                        ui.ctx().request_repaint();
                        return None;
                    }
                } else if self.group >= 5 {
                    if let Some(view) = b.nature.get(sheet.ref_idx) {
                        heading(ui, view.subject.title(l));
                        text(ui, &view.legend);
                        for v in &view.info {
                            ui.add_space(5.);
                            text(ui, v);
                        }
                        if !view.rows.is_empty() {
                            ui.add_space(8.);
                            text(ui, &view.header.join("  ·  "));
                            for q in &view.rows {
                                ui.separator();
                                text(ui, &q.join("  ·  "));
                            }
                        }
                    }
                } else if self.group == 3 {
                    heading(ui, l.t("Anschlüsse", "Nodi"));
                    if let Some(loc) = b.schedule.positions.get(sheet.ref_idx) {
                        for id in &loc.ids {
                            if let Some(pos) = b.schedule.lines.iter().find(|q| q.id == *id)
                                && row(
                                    ui,
                                    &format!("kh-position-{id}"),
                                    "right",
                                    &format!("{id}  ·  {}", pos.detail),
                                )
                            {
                                self.detail(&b, &pos.detail);
                            }
                        }
                    }
                } else if self.group <= 2 {
                    pair(ui, l.t("Räume", "Locali"), b.rooms.to_string());
                    pair(
                        ui,
                        l.t("Beheizt netto", "Netta riscaldata"),
                        n(l, b.net, 2, "m²"),
                    );
                    let count = b.schedule.lines.len();
                    if count > 0
                        && row(
                            ui,
                            "kh-positions",
                            "Layers",
                            &format!("{} · {count}", l.t("Anschlüsse", "Nodi")),
                        )
                    {
                        self.remember();
                        self.group = 3;
                        self.reset();
                        self.page[3] = b
                            .schedule
                            .positions
                            .iter()
                            .position(|v| v.floor == sheet.ref_idx)
                            .unwrap_or(0);
                    }
                    text(
                        ui,
                        if b.multi {
                            l.t(
                                "Geschosse in KIONOV.plan verknüpft.",
                                "Piani collegati in KIONOV.plan.",
                            )
                        } else {
                            l.t("Einzelzeichnung je Geschoss.", "Disegno singolo per piano.")
                        },
                    );
                }
            }
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        ui.add_space(10.);
        self.storeys.panel(ui, s, l, cfg)
    }
}
