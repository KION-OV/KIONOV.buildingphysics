use super::{
    building::{self, Pick, View},
    style::*,
};
use crate::{
    engine::{Cancel, hygro},
    model::*,
    store,
    study::*,
};
use anyhow::Result;
use egui::*;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Model,
    Parts,
    Materials,
    Rooms,
    Site,
    Heat,
    Bridge,
    Weather,
    Hygro,
    Energy,
    Air,
    Light,
    Sound,
    Compare,
    Review,
    Rules,
    Report,
    Climate,
}
impl Page {
    pub const ALL: [Self; 18] = [
        Self::Model,
        Self::Parts,
        Self::Materials,
        Self::Rooms,
        Self::Site,
        Self::Heat,
        Self::Bridge,
        Self::Weather,
        Self::Hygro,
        Self::Energy,
        Self::Air,
        Self::Light,
        Self::Sound,
        Self::Compare,
        Self::Review,
        Self::Rules,
        Self::Report,
        Self::Climate,
    ];
    pub fn name(self, l: Lang) -> &'static str {
        l.pair(
            [
                ("Gebäude", "Edificio"),
                ("Bauteile", "Elementi"),
                ("Materialien", "Materiali"),
                ("Räume und Zonen", "Locali e zone"),
                ("Standort und Nutzung", "Sito e utilizzo"),
                SUBJECTS[0],
                SUBJECTS[1],
                ("Wetter und Klima", "Dati climatici"),
                ("Hygrothermik", "Igrotermia"),
                ("Energie", "Energia"),
                ("Raumklima", "Clima interno"),
                SUBJECTS[6],
                ("Akustik", "Acustica"),
                ("Varianten", "Varianti"),
                ("Prüfstand", "Controlli"),
                ("Nachweise", "Verifiche"),
                ("Bericht", "Relazione"),
                ("KlimaHaus", "CasaClima"),
            ][self as usize],
        )
    }
    pub fn icon(self) -> &'static str {
        [
            "Folder",
            "Layers",
            "book",
            "room",
            "globe",
            "insulation",
            "thermometer",
            "ChartSpline",
            "FlaskConical",
            "bolt",
            "wind",
            "sun",
            "LayoutGrid",
            "compare",
            "ClipboardList",
            "FileSpreadsheet",
            "FileText",
            "FileSpreadsheet",
        ][self as usize]
    }
    pub fn method(self) -> Option<Method> {
        Some(match self {
            Self::Heat => Method::Heat,
            Self::Bridge => Method::Bridge,
            Self::Hygro => Method::Hygro,
            Self::Energy | Self::Air => Method::Energy,
            Self::Light => Method::Light,
            Self::Sound => Method::Sound,
            _ => return None,
        })
    }
    pub fn subject(i: usize) -> Self {
        [
            Self::Heat,
            Self::Bridge,
            Self::Hygro,
            Self::Energy,
            Self::Air,
            Self::Air,
            Self::Light,
            Self::Sound,
            Self::Sound,
            Self::Sound,
            Self::Sound,
            Self::Sound,
            Self::Sound,
        ][i.min(12)]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dialog {
    Search,
    Project,
    ClimateSamples,
    New,
    Edit,
    Save,
    Import,
    Weather,
    Acoustic,
    Archive,
    Export,
    Replace,
    Close,
    Help,
    Confirm,
    Options,
}
enum Update {
    Record(Method, Result<Record, String>),
    Progress(usize, usize),
    Survey(Result<crate::engine::joint_hygro::Survey, String>),
}
pub(super) struct Job {
    progress: Option<(usize, usize)>,
    pub cancel: Cancel,
    start: Instant,
    pub method: Method,
    rx: Receiver<Update>,
    remaining: usize,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.stop();
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}
#[derive(Clone, Copy)]
struct Position {
    tab: usize,
    variable: usize,
    slice: usize,
    cell: usize,
    chart: usize,
    frame: usize,
    sound: usize,
    band: usize,
}
pub struct App {
    pub(super) climate: super::klimahaus::Transfer,
    pub(super) joint: super::joints::Navigator,
    pub(super) dossier:super::expertise::Panel,
    pub(super) moisture_joints: super::moisture_joints::Panel,
    positions: std::collections::HashMap<(usize, Page), Position>,
    pub(super) before_edit: Option<usize>,
    pub(super) search_count: usize,
    pub(super) return_focus: Option<Id>,
    desktop_compact: bool,
    pub(super) matrix: bool,
    pub study: Study,
    pub page: Page,
    pub view: View,
    pub compact: bool,
    pub narrow: bool,
    pub show_details: bool,
    pub(super) dialog: Option<Dialog>,
    pub(super) parts_ui: Option<crate::library::picker::Picker>,
    pub(super) fresh: bool,
    pub(super) query: String,
    pub(super) choice: usize,
    pub(super) path: Option<PathBuf>,
    pub(super) filename: String,
    pub(super) newname: String,
    pub(super) dims: [f64; 3],
    pub(super) grid: [usize; 2],
    pub(super) edit: [f64; 5],
    pub(super) add_window: Option<(usize, u32)>,
    pub(super) note: Option<(String, Instant, bool)>,
    pub(super) problem: String,
    plan_check: Instant,
    pub(crate) dirty: bool,
    pub(super) job: Option<Job>,
    pub(super) logo: TextureHandle,
    pub(super) icon: TextureHandle,
    pub(super) pending: Option<(Study, Option<PathBuf>, Page)>,
    pub(super) house_picker: super::dialogs::HousePicker,
    pub(super) close: bool,
    pub layer: usize,
    pub part: usize,
    pub sound_case: usize,
    pub band: usize,
    pub hour: usize,
    pub cell: usize,
    pub slice: usize,
    pub frame: usize,
    pub yaw: f32,
    pub isolines: bool,
    pub subject: usize,
    pub variable: usize,
    pub subtab: usize,
    pub year: usize,
    pub chart: usize,
    pub show_archive: bool,
    pub(super) months: Option<(String, Vec<crate::weather::Month>, bool)>,
    pub(super) archive: Option<hygro::Run>,
    pub(super) language_report: Lang,
    pub(super) individual: bool,
    pub(super) compact_override: Option<bool>,
    pub(super) country: usize,
    pub(super) site_edit: Site,
    pub(super) per_zone: bool,
}
impl App {
    pub fn new(ctx: &Context, study: Study, path: Option<PathBuf>) -> Self {
        brand(ctx);
        let view = View::new(&study);
        let lang = study.lang;
        let expertise = std::env::args_os().any(|a| a=="--expertise") || !study.dossiers.is_empty() && !std::env::args_os().any(|a|a.to_string_lossy().starts_with("--") && a!="--it" && a!="--de");
        let logo = ctx.load_texture(
            "KIONOV",
            fensterbild(ctx, include_bytes!("../../assets/Logo.png")),
            TextureOptions::LINEAR,
        );
        let icon = ctx.load_texture(
            "Sign",
            fensterbild(ctx, include_bytes!("../../assets/Icon.png")),
            TextureOptions::LINEAR,
        );
        let site_edit = study.project.site.clone();
        let country = COUNTRIES
            .iter()
            .position(|k| *k == site_edit.country)
            .unwrap_or(0);
        let dirty = path.is_none() && !study.project.sample
            || study.link.as_ref().is_some_and(|l| l.changed);
        Self {
            plan_check: Instant::now(),
            positions: Default::default(),
            before_edit: None,
            search_count: 0,
            return_focus: None,
            matrix: false,
            desktop_compact: std::fs::read(store::local().join("navigation"))
                .is_ok_and(|v| v == b"compact"),
            study,
            joint: Default::default(),
            dossier: Default::default(),
            moisture_joints: Default::default(),
            page: if expertise{Page::Materials}else if std::env::args_os().any(|a| a == "--klimahaus") {
                Page::Climate
            } else if std::env::args_os().any(|a| a == "--moisture" || a == "--joint-hygro" || a == "--glaser") {
                Page::Hygro
            } else if std::env::args_os().any(|a| a == "--junctions") {
                Page::Bridge
            } else if std::env::args_os().any(|a| a == "--components") {
                Page::Parts
            } else {
                Page::Model
            },
            view,
            compact: false,
            narrow: false,
            show_details: false,
            dialog: None,
            parts_ui: None,
            fresh: false,
            query: String::new(),
            choice: 0,
            path,
            filename: String::new(),
            newname: lang.t("Neues Projekt", "Nuovo progetto").into(),
            dims: [5., 4., 3.],
            grid: [1, 1],
            edit: [0.; 5],
            add_window: None,
            note: None,
            problem: String::new(),
            dirty,
            job: None,
            climate: Default::default(),
            logo,
            icon,
            pending: None,
            house_picker: Default::default(),
            close: false,
            yaw: 0.58,
            isolines: true,
            layer: 0,
            part: 0,
            sound_case: 0,
            band: 3,
            hour: 12,
            cell: 0,
            slice: 0,
            frame: 0,
            subject: 0,
            variable: 0,
            subtab: if expertise{4}else{0},
            year: 0,
            chart: 0,
            show_archive: false,
            archive: None,
            months: None,
            language_report: lang,
            individual: false,
            compact_override: None,
            country,
            site_edit,
            per_zone: false,
        }
    }
    #[cfg(any(
        target_os = "windows",
        all(target_os = "linux", not(feature = "native"))
    ))]
    pub(crate) fn can_quit(&self) -> bool {
        !self.dirty && self.job.is_none() && !self.dossier.running() && self.parts_ui.is_none()
    }
    #[cfg(any(
        target_os = "windows",
        all(target_os = "linux", not(feature = "native"))
    ))]
    pub(crate) fn computing(&self) -> bool {
        self.job.is_some() || self.dossier.running()
    }
    #[cfg(any(
        target_os = "windows",
        all(target_os = "linux", not(feature = "native"))
    ))]
    pub(crate) fn exit_requested(&self) -> bool {
        self.close
    }
    #[cfg(any(
        target_os = "windows",
        all(target_os = "linux", not(feature = "native"))
    ))]
    pub(crate) fn ask_close(&mut self) {
        if let Some(editor) = &mut self.parts_ui {
            editor.error = self
                .study
                .lang
                .t(
                    "Zuerst die Bibliothek schließen.",
                    "Chiudi prima la libreria.",
                )
                .into();
            return;
        }
        self.show(Dialog::Close)
    }
    pub fn lang(&self) -> Lang {
        self.study.lang
    }
    fn remember(&mut self) {
        self.positions.insert(
            (self.study.selected, self.page),
            Position {
                tab: self.subtab,
                variable: self.variable,
                slice: self.slice,
                cell: self.cell,
                chart: self.chart,
                frame: self.frame,
                sound: self.sound_case,
                band: self.band,
            },
        );
    }
    fn restore(&mut self) {
        let pos = self
            .positions
            .get(&(self.study.selected, self.page))
            .copied()
            .unwrap_or(Position {
                tab: 0,
                variable: 0,
                slice: usize::MAX,
                cell: if matches!(self.page, Page::Bridge | Page::Hygro | Page::Light) {
                    usize::MAX
                } else {
                    0
                },
                chart: 0,
                frame: usize::MAX,
                sound: 0,
                band: 3,
            });
        self.subtab = pos.tab;
        self.variable = pos.variable;
        self.slice = pos.slice;
        self.cell = pos.cell;
        self.chart = pos.chart;
        if self.page == Page::Hygro {
            self.frame = pos.frame;
        }
        if self.page == Page::Sound {
            self.sound_case = pos.sound;
            self.band = pos.band;
        }
    }
    pub fn go(&mut self, page: Page) {
        self.remember();
        self.dialog = None;
        self.page = page;
        self.restore();
        self.show_details = false;
        self.per_zone = false;
        self.problem.clear();
        if page == Page::Site {
            self.site_edit = self.study.project.site.clone()
        }
        self.show_archive = false;
        if self.narrow {
            self.compact = true;
            self.compact_override = Some(true)
        }
    }
    pub(super) fn choose_case(&mut self, i: usize) {
        if i >= self.study.project.cases.len() {
            return;
        }
        self.remember();
        let keep=self.page==Page::Materials && self.subtab==4;
        self.study.selected = i;
        self.restore();
        if keep{self.subtab=4;}
        self.layer = 0;
        if self.study.zone >= self.study.case().model.zones.len() {
            self.study.zone = 0
        }
        if self
            .study
            .opening
            .is_some_and(|id| self.study.case().model.opening(id).is_none())
        {
            self.study.opening = None;
            self.view.pick = Pick::Room(self.study.zone)
        }
        self.view.floor = self.study.case().model.zones[self.study.zone].floor;
    }
    pub(super) fn notice(&mut self, s: impl Into<String>, warn: bool) {
        self.note = Some((s.into(), Instant::now(), warn))
    }
    pub(super) fn warn(&mut self, s: impl Into<String>) {
        let t = s.into();
        self.problem = t.clone();
        self.notice(t, true)
    }
    pub(super) fn show(&mut self, d: Dialog) {
        self.dialog = Some(d);
        self.fresh = true;
        self.query.clear();
        self.choice = 0;
        self.search_count = 0;
        self.problem.clear();
        if matches!(d, Dialog::Edit) {
            self.before_edit = Some(self.study.selected);
            self.add_window = None;
            if self.study.selected == 0 {
                self.choose_case(1)
            }
            if let Some((f, o)) = self
                .study
                .opening
                .and_then(|id| self.study.case().model.opening(id))
            {
                self.edit = [
                    o.width() * 1000.,
                    o.sill * 1000.,
                    self.study.case().fabric.uw,
                    o.height * 1000.,
                    f.offset(o) * 1000.,
                ]
            }
        }
        let path = store::local().join("Projekte");
        let slug = self
            .study
            .project
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>();
        self.filename = match d {
            Dialog::Save => self
                .path
                .clone()
                .unwrap_or_else(|| path.join(format!("{slug}.kionovbp")))
                .display()
                .to_string(),
            Dialog::Export => store::local()
                .join("Berichte")
                .join(format!("{slug}-{}", store::unique()))
                .display()
                .to_string(),
            _ => String::new(),
        };
    }
    pub(super) fn add_to_wall(&mut self, wall: u32) {
        let l = self.lang();
        let original = self.study.selected;
        let c = &self.study.project.cases[original.max(1)];
        let option = c
            .model
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| f.wall == wall && f.outside())
            .filter_map(|(i, f)| f.window_gap(c.model.zones[f.from].height).map(|g| (i, g)))
            .max_by(|a, b| a.1.width.total_cmp(&b.1.width));
        let Some((i, g)) = option else {
            self.warn(l.t(
                "Kein freier Außenwandabschnitt",
                "Nessun tratto libero di parete esterna",
            ));
            return;
        };
        let Some(id) = self
            .study
            .project
            .cases
            .iter()
            .flat_map(|c| c.model.openings().map(|(_, o)| o.id))
            .max()
            .unwrap_or(0)
            .checked_add(1)
        else {
            self.warn("ID");
            return;
        };
        let edit = [
            g.width * 1000.,
            g.sill * 1000.,
            c.fabric.uw,
            g.height * 1000.,
            g.offset * 1000.,
        ];
        self.show(Dialog::Edit);
        self.before_edit = Some(original);
        self.add_window = Some((i, id));
        self.edit = edit
    }
    pub fn start_jobs(&mut self, methods: Vec<(usize, Method)>) {
        if let Err(e) = self.study.linked_ok() {
            self.warn(e.to_string());
            return;
        }
        let methods = methods
            .into_iter()
            .filter(|(_, m)| m.applies(&self.study.project))
            .collect::<Vec<_>>();
        if self.job.is_some() || methods.is_empty() {
            return;
        }
        self.problem.clear();
        let p = self.study.project.clone();
        let z = self.study.zone;
        let cancel = Cancel::default();
        let stop = cancel.clone();
        let (tx, rx) = mpsc::channel();
        let first = methods[0].1;
        let remaining = methods.len();
        let thread = std::thread::spawn(move || {
            for (i, m) in methods {
                let res = calculate(&p, i, z, m, &store::local().join("Laeufe"), &stop)
                    .map_err(|e| format!("{e:#}"));
                if tx.send(Update::Record(m, res)).is_err() || stop.stopped() {
                    break;
                }
            }
        });
        self.job = Some(Job {
            progress: None,
            method: first,
            cancel,
            start: Instant::now(),
            rx,
            remaining,
            thread: Some(thread),
        });
    }
    pub(super) fn run_joints(&mut self, i: usize) {
        self.run_selection(i, None)
    }
    pub(super) fn run_selection(&mut self, i: usize, only: Option<usize>) {
        if self.job.is_some() || self.study.project.component {
            return;
        }
        if let Err(e) = self.study.linked_ok() {
            self.warn(e.to_string());
            return;
        }
        self.problem.clear();
        let p = self.study.project.clone();
        let cancel = Cancel::default();
        let stop = cancel.clone();
        let (tx, rx) = mpsc::channel();
        let previous = self.study.joint_runs.iter().find(|q| q.case == i).cloned();
        let thread = std::thread::spawn(move || {
            let result = crate::engine::joint_hygro::calculate_selected(
                &p,
                i,
                &store::local().join("Laeufe"),
                &stop,
                previous.as_ref(),
                only,
                |n, total| {
                    let _ = tx.send(Update::Progress(n, total));
                },
            )
            .map_err(|e| format!("{e:#}"));
            let _ = tx.send(Update::Survey(result));
        });
        self.job = Some(Job {
            progress: Some((0, 0)),
            method: Method::Hygro,
            cancel,
            start: Instant::now(),
            rx,
            remaining: 1,
            thread: Some(thread),
        });
    }
    pub(super) fn run_page(&mut self) {
        if self.in_joint_hygro() {
            self.run_joints(self.study.selected);
            return;
        }
        if let Some(m) = self.page.method() {
            self.show_archive = false;
            self.start_jobs(vec![(self.study.selected, m)])
        }
    }
    pub(super) fn poll(&mut self, ctx: &Context) {
        let Some(job) = self.job.as_mut() else { return };
        let l = self.study.lang;
        let mut done = false;
        loop {
            match job.rx.try_recv() {
                Ok(Update::Progress(n, total)) => job.progress = Some((n, total)),
                Ok(Update::Survey(result)) => {
                    job.remaining = 0;
                    if !job.cancel.stopped() {
                        match result.and_then(|s| {
                            let count = s.count();
                            let failures = s
                                .rows
                                .iter()
                                .filter(|r| {
                                    matches!(
                                        r.status,
                                        crate::engine::joint_hygro::Status::Failed(_)
                                    )
                                })
                                .count();
                            self.study.accept_survey(s).map_err(|e| e.to_string())?;
                            Ok((count, failures))
                        }) {
                            Ok((count, failures)) => {
                                self.dirty = true;
                                self.moisture_joints.filter = 0;
                                if failures > 0 {
                                    self.problem = format!(
                                        "{} · {failures}",
                                        l.t("Fehler bei Anschlüssen", "Errori nei nodi")
                                    )
                                } else if count == 0 {
                                    self.problem = l
                                        .t(
                                            "Kein Anschluss berechenbar · Details prüfen",
                                            "Nessun nodo calcolabile · Verifica dettagli",
                                        )
                                        .into()
                                }
                            }
                            Err(e) => self.problem = e,
                        }
                    }
                }
                Ok(Update::Record(method, value)) => {
                    job.method = method;
                    job.remaining = job.remaining.saturating_sub(1);
                    match value {
                        Ok(record) if !job.cancel.stopped() => {
                            if self.study.insert(record) {
                                self.dirty = true;
                                if method == Method::Hygro {
                                    self.frame = usize::MAX
                                }
                            } else {
                                self.problem = l
                                    .t(
                                        "Eingaben seit Laufstart geändert",
                                        "Dati modificati durante il calcolo",
                                    )
                                    .into()
                            }
                        }
                        Err(e) => {
                            if !job.cancel.stopped() {
                                self.problem = format!("{} · {e}", method.name(l))
                            }
                        }
                        _ => {}
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    done = true;
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
        if done {
            let stopped = job.cancel.stopped();
            let missing = job.remaining;
            self.job = None;
            if stopped {
                self.notice(l.t("Lauf abgebrochen", "Calcolo interrotto"), true)
            } else if !self.problem.is_empty() {
                self.notice(self.problem.clone(), true)
            } else if missing > 0 {
                self.warn(l.t("Lauf unterbrochen", "Calcolo interrotto"))
            } else {
                self.notice(
                    l.t(
                        "Berechnung abgeschlossen · Entwicklungsstand",
                        "Calcolo concluso · Versione di sviluppo",
                    ),
                    false,
                )
            }
        } else {
            ctx.request_repaint_after(Duration::from_millis(100))
        }
    }
    pub(super) fn save(&mut self, path: PathBuf) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?
        }
        self.study.save(&path)?;
        self.path = Some(path);
        self.dirty = false;
        if let Some(link) = &mut self.study.link {
            link.changed = false;
        }
        self.dialog = None;
        self.notice(
            self.lang().t("Projekt gespeichert", "Progetto salvato"),
            false,
        );
        Ok(())
    }
    pub(super) fn replace(&mut self, new: Study, path: Option<PathBuf>) {
        self.replace_into(new, path, Page::Model)
    }
    pub(super) fn replace_into(&mut self, new: Study, path: Option<PathBuf>, page: Page) {
        if self.job.is_some() {
            self.warn(self.lang().t("Lauf zuerst beenden", "Terminare il calcolo"));
            return;
        }
        if self.dirty {
            self.pending = Some((new, path, page));
            self.show(Dialog::Replace);
            return;
        }
        self.months = None;
        self.dirty = path.is_none() && (!new.project.sample || new.project.uid.starts_with("BP-"));
        self.dirty |= new.link.as_ref().is_some_and(|l| l.changed);
        self.dossier = Default::default();
        self.moisture_joints = Default::default();
        self.study = new;
        self.climate = Default::default();
        self.positions.clear();
        self.page = Page::Model;
        self.restore();
        self.matrix = false;
        self.before_edit = None;
        self.view = View::new(&self.study);
        self.path = path;
        self.site_edit = self.study.project.site.clone();
        self.country = COUNTRIES
            .iter()
            .position(|v| *v == self.site_edit.country)
            .unwrap_or(0);
        self.language_report = self.lang();
        self.archive = None;
        self.show_archive = false;
        self.individual = false;
        self.frame = 0;
        self.year = 0;
        self.part = 0;
        self.layer = 0;
        self.hour = 12;
        if !self.study.dossiers.is_empty(){self.go(Page::Materials);self.subtab=4;return;}
        self.go(if self.study.project.component {
            Page::Materials
        } else {
            page
        })
    }
    fn keys(&mut self, ctx: &Context) {
        if self.dialog.is_some() || self.parts_ui.is_some() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            self.show(Dialog::Search)
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
            self.show(Dialog::Project)
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::N)) {
            self.show(Dialog::New)
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
            if let Some(path) = self.path.clone() {
                if let Err(e) = self.save(path) {
                    self.warn(e.to_string())
                }
            } else {
                self.show(Dialog::Save)
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
            self.show(Dialog::Help)
        }
        if self.page == Page::Climate && ctx.memory(|m| m.any_popup_open()) {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if self.page == Page::Climate && self.climate.escape() {
                return;
            }
            if self.narrow && !self.compact {
                self.compact = true;
                self.compact_override = Some(true)
            } else if self.show_details {
                self.show_details = false
            } else if self.show_archive {
                self.show_archive = false
            }
        }
    }
    fn header(&mut self, ui: &Ui, r: Rect) {
        let l = self.lang();
        let w = r.width();
        let p = ui.painter();
        p.rect_filled(r, 0, WHITE);
        line(p, r, r.bottom() - 0.5);
        if icon_btn(
            ui,
            boxat(16., 12., 36., 36.),
            l.t("Menü umschalten", "Mostra o nascondi menu"),
            "PanelLeft",
        ) {
            self.compact = !self.compact;
            self.compact_override = Some(self.compact);
            if !self.narrow {
                self.desktop_compact = self.compact;
                let dir = store::local();
                if std::fs::create_dir_all(&dir)
                    .and_then(|_| {
                        std::fs::write(
                            dir.join("navigation"),
                            if self.compact { "compact" } else { "full" },
                        )
                    })
                    .is_err()
                {
                    self.warn(l.t(
                        "Menüauswahl nicht gespeichert",
                        "Preferenza menu non salvata",
                    ))
                }
            }
        }
        let word = w >= 885.;
        // In a Grat session the system bar owns the wordmark and app mark.
        let grat = cfg!(target_os = "linux")
            && std::env::var_os("XDG_SESSION_DESKTOP").is_some_and(|s| s == "grat");
        let x = if grat {
            txt(
                p,
                64.,
                30.,
                "buildingphysics",
                if word { font(19.) } else { font(16.) },
                INK,
            );
            if word { 233. } else { 205. }
        } else if word {
            let bx = boxat(70., 16., 123., 27.33);
            p.image(
                self.logo.id(),
                bx,
                Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                WHITE,
            );
            txt(
                p,
                194.,
                31.,
                ".buildingphysics",
                FontId::new(19., FontFamily::Name("Brand".into())),
                INK,
            );
            366.
        } else {
            p.image(
                self.icon.id(),
                boxat(61., 15., 30., 30.),
                Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                WHITE,
            );
            109.
        };
        let large = w >= 1190.;
        let comparing = self.comparing_project_files();
        let right = w - 20.;
        let mut base = right;
        for (key, ico, title_, dlg) in [
            (
                "save",
                "Download",
                if comparing {
                    l.t("Studie speichern", "Salva studio")
                } else {
                    l.t("Speichern", "Salva")
                },
                Dialog::Save,
            ),
            (
                "file",
                "Folder",
                if comparing {
                    l.t("Studie öffnen", "Apri studio")
                } else {
                    l.t("Öffnen", "Apri")
                },
                Dialog::Project,
            ),
        ] {
            let width = if large && comparing {
                if key == "save" { 151. } else { 134. }
            } else if large {
                if key == "save" { 109. } else { 92. }
            } else {
                38.
            };
            base -= width + 7.;
            let r = boxat(base, 12., width, 36.);
            let resp = hit(ui, r, key, title_).on_hover_text(title_);
            if resp.hovered() {
                p.rect_filled(r, 8, MINT);
            }
            icon(p, r.left_center() + vec2(18., 0.), ico, 17., INK);
            if large {
                txt(p, r.left() + 34., 30., title_, bold(12.5), INK)
            }
            if resp.clicked() {
                self.show(dlg)
            }
        }
        base -= 103.;
        if let Some(i) = tabs(
            ui,
            boxat(base, 11., 94., 38.),
            "lang",
            &["DE", "IT"],
            if l == Lang::De { 0 } else { 1 },
        ) {
            self.study.lang = if i == 0 { Lang::De } else { Lang::It };
            self.language_report = self.lang()
        }
        let search = boxat(
            x,
            12.,
            (base - x - 20.).clamp(36., (w * 0.38).min(600.)),
            36.,
        );
        let label = l.t("Projekt oder Bereich suchen", "Cerca progetto o sezione");
        let resp = hit(ui, search, "search", label);
        edge(p, search, 9, if resp.hovered() { PET } else { LINE });
        icon(p, pos2(x + 20., 30.), "Search", 17., DIM);
        if search.width() > 135. {
            let kw = if search.width() > 320. { 63. } else { 10. };
            let area = boxat(x + 39., 12., search.width() - 39. - kw, 36.);
            let short = p.layout_no_wrap(label.into(), font(13.), DIM).size().x > area.width();
            let hint = if short { l.t("Suchen", "Cerca") } else { label };
            fit(p, area, hint, font(13.), DIM);
            if short {
                resp.clone().on_hover_text(label);
            }
            if kw > 15. {
                let r = boxat(search.right() - 54., 20., 42., 20.);
                edge(p, r, 5, LINE);
                middle(p, r.center(), "Ctrl K", font(11.), DIM)
            }
        }
        if resp.clicked() {
            self.show(Dialog::Search)
        }
    }
    fn nav(&mut self, ui: &Ui, r: Rect) {
        let l = self.lang();
        let p = ui.painter();
        let small = self.compact;
        p.rect_filled(r, 0, NAV);
        let h = r.height();
        let gap = if small {
            8.
        } else {
            (h * 0.042).clamp(25., 39.)
        };
        let step = ((h - 59. - gap * 3. - 8.) / Page::ALL.len() as f32).min(46.);
        let mut y = r.top() + 3.;
        for (i, page) in Page::ALL.into_iter().enumerate() {
            if i == 0 || i == 5 || i == 13 {
                y += gap;
                if !small {
                    let name = if i == 0 {
                        l.t("PROJEKT", "PROGETTO")
                    } else if i == 5 {
                        l.t("BAUPHYSIK", "FISICA EDILIZIA")
                    } else {
                        l.t("AUSWERTUNG", "RISULTATI")
                    };
                    txt(
                        p,
                        r.left() + 25.,
                        y - 12.,
                        name,
                        bold(10.5),
                        rgb(167, 186, 205),
                    )
                } else if i != 0 {
                    line(p, r.shrink(16.), y - gap * 0.5)
                }
            }
            let rr = boxat(r.left() + 12., y, r.width() - 24., step - 2.);
            let mut resp = hit(ui, rr, ("nav", i), page.name(l));
            let current = self.page == page;
            resp.widget_info(|| {
                WidgetInfo::selected(WidgetType::SelectableLabel, true, current, page.name(l))
            });
            if current || resp.hovered() {
                p.rect_filled(rr, 9, if current { SEL } else { rgb(28, 48, 70) });
            }
            if current {
                p.rect_filled(
                    boxat(rr.left(), rr.top() + 3., 3., rr.height() - 6.),
                    3,
                    ICE,
                );
            }
            if resp.has_focus() {
                p.rect_stroke(
                    rr.expand(1.),
                    9,
                    Stroke::new(1.7_f32, ICE),
                    StrokeKind::Outside,
                );
            }
            let pt = if small {
                rr.center()
            } else {
                rr.left_center() + vec2(22., 0.)
            };
            icon(
                p,
                pt,
                page.icon(),
                18.,
                if current { ICE } else { rgb(171, 191, 211) },
            );
            if small {
                if resp.has_focus() {
                    resp.show_tooltip_text(page.name(l));
                }
                resp = resp.on_hover_text(page.name(l))
            } else {
                txt(
                    p,
                    rr.left() + 43.,
                    rr.center().y,
                    page.name(l),
                    if current { bold(13.5) } else { font(13.5) },
                    if current { WHITE } else { rgb(228, 235, 244) },
                )
            }
            if resp.clicked() {
                self.go(page)
            }
            y += step;
        }
        let help = boxat(r.left() + 12., r.bottom() - 47., r.width() - 24., 40.);
        stroke(
            p,
            help.min - vec2(0., 4.),
            help.right_top() - vec2(0., 4.),
            1.,
            rgb(54, 73, 93),
        );
        let name = l.t("Quellen und Hilfe", "Fonti e aiuto");
        let resp = hit(ui, help, "help", name).on_hover_text("F1");
        icon(
            p,
            help.left_center() + vec2(23., 0.),
            "info",
            17.,
            if resp.hovered() {
                ICE
            } else {
                rgb(183, 201, 218)
            },
        );
        if !small {
            txt(
                p,
                help.left() + 43.,
                help.center().y,
                name,
                font(13.),
                WHITE,
            )
        }
        if resp.clicked() {
            self.show(Dialog::Help)
        }
    }
    fn status(&mut self, ui: &Ui, r: Rect) {
        let l = self.lang();
        let p = ui.painter();
        p.rect_filled(r, 0, WHITE);
        line(p, r, r.top());
        let mut text = if self.study.project.sample {
            l.t("Beispielprojekt", "Progetto di esempio")
        } else {
            l.t("Arbeitsstand", "Bozza di lavoro")
        }
        .to_string();
        text.push_str(l.t("  ·  nicht validiert", "  ·  non validato"));
        if let Some(link) = &self.study.link {
            text = if let Some(reason) = &link.issue {
                format!("Plan · {} · {reason}", l.t("gesperrt", "bloccato"))
            } else {
                format!(
                    "KIONOV.plan · R{} · {}",
                    link.revision,
                    l.t("verknüpft · nicht validiert", "collegato · non validato")
                )
            };
        }
        let comparing = self.comparing_project_files();
        if comparing {
            text = l.t("Dateivergleich  ·  Quellen werden nur gelesen", "Confronto file  ·  sorgenti in sola lettura").into();
        }
        let mut is_job = false;
        if let Some(job) = &self.job {
            is_job = true;
            text = format!(
                "{}   ·   {:.1} s   ·   {}",
                job.method.name(l),
                job.start.elapsed().as_secs_f32(),
                job.progress
                    .map(|(n, total)| format!("{} {n}/{total}", l.t("Anschlüsse", "Nodi")))
                    .unwrap_or_else(|| l.t("Rechnung läuft", "Calcolo in corso").to_string())
            );
            if btn(
                ui,
                boxat(r.right() - 137., r.top() + 3., 120., 28.),
                "stop",
                l.t("Abbrechen", "Interrompi"),
                "stop",
                false,
            ) {
                job.cancel.stop()
            }
        }
        let y = r.center().y;
        let available = if r.width() > 740. {
            r.width() * 0.49
        } else {
            r.width() - 155.
        };
        fit(
            p,
            boxat(r.left() + 22., r.top(), available, r.height()),
            &text,
            bold(11.5),
            if !comparing && self.study.link.as_ref().is_some_and(|v| v.issue.is_some()) {
                WARM
            } else if is_job {
                PET
            } else {
                DIM
            },
        );
        if !is_job {
            let label = if self.dirty {
                l.t("Geändert", "Modificato")
            } else {
                l.t("Lokal", "Locale")
            };
            let x = r.right() - 103.;
            p.circle_filled(pos2(x, y), 3.3, if self.dirty { WARM } else { GREEN });
            txt(p, x + 11., y, label, font(11.5), DIM);
            if comparing && r.width() > 740. {
                right(
                    p,
                    x - 20.,
                    y,
                    l.t("Getrennt von der Studie", "Separato dallo studio"),
                    font(11.5),
                    DIM,
                );
            } else if r.width() > 740. {
                let proj = &self.study.project;
                let tail = format!(
                    " / {} · Rev. {} · {}",
                    proj.sheet,
                    self.study.case().model.revision,
                    self.study.case().name
                );
                let limit = x - 20.;
                let start = r.left() + available + 32.;
                let width = limit - start;
                let suffix = p.layout_no_wrap(tail.clone(), font(11.5), DIM).size().x;
                if suffix + 48. < width {
                    let name = p
                        .layout_no_wrap(proj.name.clone(), font(11.5), DIM)
                        .size()
                        .x;
                    let space = (width - suffix - 4.).min(name.ceil() + 2.);
                    fit(
                        p,
                        boxat(limit - suffix - space - 2., r.top(), space, r.height()),
                        &proj.name,
                        font(11.5),
                        DIM,
                    );
                    right(p, limit, y, tail, font(11.5), DIM);
                } else {
                    fit(
                        p,
                        boxat(start, r.top(), width, r.height()),
                        tail.trim_start_matches(" / "),
                        font(11.5),
                        DIM,
                    );
                }
            }
        }
    }
    fn inspector_panel(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(r, 0, WHITE);
        stroke(&p, r.left_top(), r.left_bottom(), 1., LINE);
        let separate = self.page == Page::Climate && self.detached_workbook() && self.job.is_none();
        let cut = if separate { r.bottom() } else { r.bottom() - 73. };
        if !separate {
            line(&p, r, cut);
        }
        let area = Rect::from_min_max(r.min + vec2(21., 18.), pos2(r.right() - 14., cut - 8.));
        let mut b = sub(ui, area, "inspector");
        ScrollArea::vertical()
            .id_salt(("side", self.page))
            .auto_shrink([false, false])
            .show(&mut b, |b| {
                b.set_width((area.width() - 8.).max(40.));
                self.inspector(b);
                if !self.problem.is_empty() {
                    note(b, &self.problem, true)
                }
                b.add_space(12.);
            });
        if !separate {
            self.primary(ui, boxat(r.left() + 23., cut + 14., r.width() - 46., 44.));
        }
    }
    fn stage(&mut self, ui: &mut Ui, r: Rect) {
        let l = self.lang();
        let p = ui.painter().clone();
        let pad = if r.width() < 640. { 18. } else { 28. };
        let top = if r.height() < 680. { 20. } else { 30. };
        let content = r.shrink2(vec2(pad, 0.));
        if self.page == Page::Model {
            building::grid(&p, r)
        }
        let title_ = if self.page == Page::Model {
            &self.study.project.name
        } else {
            self.page.name(l)
        };
        let comparing = self.comparing_project_files();
        let tag = if comparing {
            l.t(
                "PROCASACLIMA 1.3.7    /    DATEIVERGLEICH",
                "PROCASACLIMA 1.3.7    /    CONFRONTO FILE",
            )
            .to_owned()
        } else if self.page == Page::Model {
            format!(
                "{}    /    {} {}",
                self.study.project.sheet,
                if self.study.selected == 0 {
                    l.t("REVISION", "REVISIONE")
                } else {
                    l.t("ENTWURF", "PROPOSTA")
                },
                self.study.case().name
            )
        } else {
            format!(
                "{}    /    {}    ·    {}",
                self.study.project.name.to_uppercase(),
                self.study.project.sheet,
                self.study.case().name
            )
        };
        let ww = if comparing {
            0.
        } else if self.study.project.cases.len() > 2 {
            229.
        } else if l == Lang::It {
            205.
        } else {
            178.
        };
        let avail = (content.width() - ww - 16.).max(90.);
        fit(
            &p,
            boxat(content.left(), r.top() + top - 5., avail, 17.),
            &tag,
            bold(11.),
            DIM,
        );
        fit(
            &p,
            boxat(content.left(), r.top() + top + 13., avail, 40.),
            title_,
            title(if r.width() < 680. { 25. } else { 30. }),
            INK,
        );
        let rr = boxat(content.right() - ww, r.top() + top + 7., ww, 38.);
        if !comparing {
            if self.study.project.cases.len() > 2 {
                let mut b = sub(ui, rr, "variants");
                let mut curr = self.study.selected;
                ComboBox::from_id_salt("variants")
                    .width(ww - 6.)
                    .selected_text(format!(
                        "{} {}",
                        l.t("Variante", "Variante"),
                        self.study.case().name
                    ))
                    .show_ui(&mut b, |b| {
                        for (i, c) in self.study.project.cases.iter().enumerate() {
                            b.selectable_value(&mut curr, i, &c.name);
                        }
                    });
                if curr != self.study.selected {
                    self.choose_case(curr)
                }
            } else if let Some(i) = tabs(
                ui,
                rr,
                "ab",
                &[
                    l.t("A · Plan", "A · Disegno"),
                    l.t("B · Entwurf", "B · Proposta"),
                ],
                self.study.selected,
            ) {
                self.choose_case(i)
            }
        }
        let work = Rect::from_min_max(
            pos2(content.left(), r.top() + top + 66.),
            pos2(content.right(), r.bottom() - 18.),
        );
        let mut pane = sub(ui, work, ("work", self.page));
        if work.height() < 410. && !matches!(self.page, Page::Model) {
            ScrollArea::vertical()
                .id_salt(("small-work", self.page))
                .show(&mut pane, |ui| {
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(
                            ui.available_width() - 6.,
                            if self.page == Page::Sound && self.sound_case == 0 && self.subtab == 3
                            {
                                work.height().max(376.)
                            } else {
                                500.
                            },
                        ),
                        Sense::hover(),
                    );
                    let mut content = sub(ui, rect, "scroll-content");
                    self.main_area(&mut content, rect);
                });
        } else {
            self.main_area(&mut pane, work)
        }
    }
    pub fn paint(&mut self, ctx: &Context) {
        if self.dialog.is_none() && self.parts_ui.is_none() {
            self.return_focus = ctx.memory(|m| m.focused());
        }
        self.keys(ctx);
        self.poll(ctx);
        self.poll_expertise(ctx);
        if self.study.link.is_some() {
            ctx.request_repaint_after(Duration::from_secs(2));
            if self.dialog.is_none()
                && self.parts_ui.is_none()
                && self.job.is_none()
                && (self.page != Page::Site
                    || store::fingerprint(&self.site_edit)
                        == store::fingerprint(&self.study.project.site))
                && self.plan_check.elapsed() >= Duration::from_secs(2)
                && !ctx.input(|i| i.pointer.any_down())
            {
                self.plan_check = Instant::now();
                let link = self.study.link.as_ref().unwrap();
                if crate::link::metadata(&link.path) != link.stamp {
                    if let Ok(true) = self.study.refresh() {
                        if let Some(i) = self.moisture_joints.follow {
                            self.run_joints(i);
                        }
                        self.dirty = true;
                        self.positions.clear();
                        self.months = None;
                        self.view = View::new(&self.study);
                        self.site_edit = self.study.project.site.clone();
                        self.go(self.page);
                        self.notice(
                            self.lang().t(
                                "Plan aktualisiert · Rechenstände geprüft",
                                "Piano aggiornato · Risultati verificati",
                            ),
                            false,
                        )
                    }
                }
            }
        }
        if let Some(file) = ctx
            .input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            .filter(|_| self.parts_ui.is_none())
        {
            self.receive(file)
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.close && self.parts_ui.is_some() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if let Some(editor) = &mut self.parts_ui {
                editor.error = self
                    .study
                    .lang
                    .t(
                        "Zuerst die Bibliothek schließen.",
                        "Chiudi prima la libreria.",
                    )
                    .into();
            }
        } else if ctx.input(|i| i.viewport().close_requested())
            && !self.close
            && (self.dirty || self.job.is_some() || self.dossier.running())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.show(Dialog::Close)
        }
        CentralPanel::default()
            .frame(egui::Frame::new().fill(PAPER))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let w = screen.width();
                let h = screen.height();
                let narrow = w < 1160.;
                if self.narrow != narrow {
                    self.compact_override = None;
                    self.narrow = narrow
                }
                self.compact = self
                    .compact_override
                    .unwrap_or(narrow || self.desktop_compact);
                let left = if self.compact || narrow { 72. } else { 224. };
                let side = (w * 0.25).clamp(340., 440.);
                let body = boxat(left, 60., w - left, h - 94.);
                let full = w - left > side + 527.;
                let drawer = narrow && !self.compact;
                let mut page = sub(ui, body, "frame");
                if drawer {
                    page.disable()
                }
                if full {
                    let rect = boxat(body.left(), body.top(), body.width() - side, body.height());
                    let mut c = sub(&mut page, rect, "middle");
                    self.stage(&mut c, rect);
                    let right = boxat(rect.right(), body.top(), side, body.height());
                    let mut side_ui = sub(&mut page, right, "right");
                    self.inspector_panel(&mut side_ui, right);
                } else {
                    let tabbar = boxat(body.left() + 16., body.top() + 9., body.width() - 32., 35.);
                    let l = self.lang();
                    if let Some(i) = tabs(
                        &page,
                        tabbar,
                        "which",
                        &[
                            l.t("Arbeitsbereich", "Area di lavoro"),
                            l.t("Eigenschaften", "Proprietà"),
                        ],
                        self.show_details as usize,
                    ) {
                        self.show_details = i == 1
                    }
                    let rect = boxat(
                        body.left(),
                        body.top() + 50.,
                        body.width(),
                        body.height() - 50.,
                    );
                    let mut c = sub(&mut page, rect, "narrow");
                    if self.show_details {
                        self.inspector_panel(&mut c, rect)
                    } else {
                        self.stage(&mut c, rect)
                    }
                }
                self.status(ui, boxat(left, h - 34., w - left, 34.));
                self.header(ui, boxat(0., 0., w, 60.));
                if drawer {
                    let bg = boxat(224., 60., w - 224., h - 60.);
                    ui.painter()
                        .rect_filled(bg, 0, Color32::from_black_alpha(32));
                    if ui
                        .interact(bg, ui.id().with("shade"), Sense::click())
                        .clicked()
                    {
                        self.compact = true;
                        self.compact_override = Some(true)
                    }
                }
                self.nav(
                    ui,
                    boxat(0., 60., if drawer { 224. } else { left }, h - 60.),
                );
                if let Some((message, since, warn)) = &self.note {
                    if since.elapsed() < Duration::from_secs(5) {
                        let p = ui.painter();
                        let width = (screen.width() - 110.).min(530.);
                        let g = p.layout(message.clone(), font(13.), WHITE, width - 32.);
                        let r = Rect::from_center_size(
                            pos2(screen.center().x, h - 63. - g.size().y * 0.5),
                            vec2(width, g.size().y + 22.),
                        );
                        p.rect_filled(r, 10, if *warn { WARN } else { INK });
                        p.galley(r.center() - g.size() * 0.5, g, WHITE);
                        ctx.request_repaint_after(Duration::from_millis(200));
                    }
                }
            });
        if self.dialog.is_some() {
            self.dialog_ui(ctx)
        } else {
            self.dialog_components(ctx)
        }
    }
}
#[cfg(feature = "native")]
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.paint(ctx)
    }
}
