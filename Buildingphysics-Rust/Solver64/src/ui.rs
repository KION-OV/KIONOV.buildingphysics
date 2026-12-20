use crate::{
    geometry::{self, Import},
    material::{Material, read_material},
    project::{Boundary, FACE_LABELS, Kind, Layer, Project, WeatherMode, coordinates},
    solver::{Outcome, run},
    view::{self, Camera, FieldView, Scene, TEAL},
    weather::Weather,
};
use anyhow::{Result, bail};
use eframe::egui::{self, Color32, Context, RichText, Ui, vec2};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

#[path="study_view.rs"]
mod study_view;
#[path="front_view.rs"]
mod front_view;
#[path="resolution_view.rs"]
mod resolution_view;
#[path="inspection.rs"]
mod inspection;
#[path="window_form.rs"]
mod window_form;
#[path="detail_view.rs"]
mod detail_view;
const TABS: [&str; 6] = [
    "Aufbau",
    "Materialien",
    "Randbedingungen",
    "Klima",
    "CAD / BIM",
    "Validierung",
];
#[derive(Clone, Copy, PartialEq)]
enum Brush {
    Select,
    Erase,
    Paint(usize),
}
enum Job {
    Progress(String, f32),
    Complete(Box<Result<Outcome>>),
    Import(Result<Import>),
    ClimateInfo(Box<Result<crate::time_window::Overview>>),
    Verified(Result<serde_json::Value>),
    Study(Box<Result<crate::solver::convergence::Study>>),
}

pub struct Studio {
    p: Project,
    out: Option<Outcome>,
    tab: usize,
    zone_edit: Option<Vec<crate::tree::Zone>>,
    local_depth: u8,
    fraction: f64,
    preview: Vec<crate::tree::Leaf>,
    view3: bool,
    marker: Option<usize>,
    field: FieldView,
    frame: usize,
    z: usize,
    cell: usize,
    camera: Camera,
    cad_camera: Camera,
    cut: bool,
    brush: Brush,
    face: usize,
    single_face: bool,
    build3: bool,
    height: f64,
    depth: f64,
    ny: usize,
    nz: usize,
    nodes: [String; 3],
    confirm: Option<&'static str>,
    mat: usize,
    mat_draft: Option<Material>,
    dual_enabled: bool,
    mat_curves: [String; 10],
    mat_source: String,
    cad: Option<Import>,
    part: usize,
    map: Vec<Option<usize>>,
    scale: f64,
    zup: bool,
    counts: [usize; 3],
    region: geometry::Region,
    projection: usize,
    adaptive: bool,
    rh_jump: f64,
    t_jump: f64,
    refine_axis: usize,
    edge_mm: f64,
    max_mm: f64,
    import3: bool,
    scale_option: usize,
    scale_cells: usize,
    mesh_rounds: usize,
    mesh_budget: usize,
    experiment: crate::solver::Experiment,
    mesh_info:Option<serde_json::Value>,
    study:study_view::Browser,
    verification: Option<serde_json::Value>,
    climate_info:Option<crate::time_window::Overview>,
    rx: Option<mpsc::Receiver<Job>>,
    cancel: Option<Arc<AtomicBool>>,
    status: String,
    error: bool,
    progress: f32,
}
impl Studio {
    pub fn new(ctx: &Context, p: Project) -> Self {
        let mut v = egui::Visuals::light();
        v.panel_fill = Color32::from_rgb(248, 251, 250);
        v.window_fill = Color32::WHITE;
        v.extreme_bg_color = Color32::WHITE;
        v.override_text_color = Some(view::DARK);
        v.selection.bg_fill = Color32::from_rgb(207, 233, 225);
        v.widgets.inactive.bg_fill = Color32::from_rgb(236, 245, 242);
        v.widgets.inactive.bg_stroke.color = view::GRID;
        v.widgets.hovered.bg_fill = Color32::from_rgb(215, 235, 229);
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.spacing.item_spacing = vec2(8., 8.);
            s.spacing.button_padding = vec2(10., 6.);
        });
        let mut app = Self {
            p,
            out: None,
            tab: 0,
            zone_edit: None,
            local_depth: 2,
            fraction: 0.5,
            preview: vec![],
            view3: true,
            marker:None,
            field: FieldView::Material,
            frame: 0,
            z: 0,
            cell: 0,
            camera: Camera::default(),
            cad_camera: Camera::default(),
            cut: false,
            brush: Brush::Select,
            face: 0,
            single_face: false,
            build3: true,
            height: 0.6,
            depth: 0.5,
            ny: 6,
            nz: 5,
            nodes: Default::default(),
            confirm: None,
            mat: 0,
            mat_draft: None,
            dual_enabled: false,
            mat_curves: Default::default(),
            mat_source: String::new(),
            cad: None,
            part: 0,
            map: vec![],
            scale: 0.,
            zup: true,
            counts: [18, 18, 8],
            region: Default::default(),
            projection: 3,
            adaptive: true,
            rh_jump: 5.,
            t_jump: 2.,
            refine_axis: 0,
            edge_mm: 0.5,
            max_mm: 35.,
            import3: true,
            scale_option: 0,
            scale_cells: 40,
            mesh_rounds: 2,
            mesh_budget: 12000,
            experiment: serde_json::from_str(include_str!("../Labor/Frost.json"))
                .expect("Frostversuch"),
            mesh_info:None,
            study:Default::default(),
            verification: None,
            climate_info:None,
            rx: None,
            cancel: None,
            status: "Bereit".into(),
            error: false,
            progress: 0.,
        };
        app.reset_net();
        app
    }
    pub fn load_outcome(&mut self, out: Outcome) -> Result<()> {
        // All foreign results pass through Outcome::open_file and its field audit.
        self.p = out.project.clone();
        self.mat = 0;
        self.brush = Brush::Select;
        self.cad = None;
        self.mat_draft = None;
        self.reset_net();
        self.frame = out.frames.len() - 1;
        self.out = Some(out);
        self.field = FieldView::Humidity;
        if self.out.as_ref().is_some_and(|o| !o.adaptation.is_empty()) {
            self.focus_zone();
        }
        self.report("Ergebnis geöffnet", false);
        Ok(())
    }
    fn report(&mut self, s: impl Into<String>, error: bool) {
        self.status = s.into();
        self.error = error;
    }
    fn clear(&mut self) {
        self.mesh_info=None;
        self.study.invalidate();
        self.out = None;
        self.field = FieldView::Material;
        self.frame = 0;
    }
    fn reset_net(&mut self) {
        self.climate_info=None;
        self.clear();
        self.z = 0;
        self.marker=None;
        self.cell = self.p.cells.iter().position(Option::is_some).unwrap_or(0);
        self.zone_edit = None;
        self.preview.clear();
        self.view3 = self.p.is_3d;
        if !self.p.zones.is_empty() {
            match crate::tree::Mesh::build(&self.p) {
                Ok(m) => {
                    self.preview = m.leaves;
                    self.focus_zone();
                }
                Err(e) => self.report(e.to_string(), true),
            }
        }
        self.build3 = self.p.is_3d;
        let s = self.p.shape();
        self.ny = s[1];
        self.nz = s[2].max(1);
        self.height = self.p.axes[1][s[1]] - self.p.axes[1][0];
        self.depth = self.p.axes[2][s[2]] - self.p.axes[2][0];
        self.nodes = std::array::from_fn(|i| {
            self.p.axes[i]
                .iter()
                .map(|x| format!("{x:.8}"))
                .collect::<Vec<_>>()
                .join(" ")
        });
    }
    pub fn example_cut(&mut self, import: Import) {
        self.tab = 4;
        self.map = vec![None; import.parts.len()];
        self.part = import
            .parts
            .iter()
            .position(|p| p.name.contains("Wall for Test Example"))
            .unwrap_or(0);
        self.map[self.part] = Some(0);
        self.region = geometry::Region {
            fractions: [[1. / 6., 0.125, 1. / 6.], [0.5, 0.625, 5. / 6.]],
            ..Default::default()
        };
        self.counts = [32, 32, 8];
        self.projection = 2;
        self.cad = Some(import);
        self.report(
            "IFC-Beispiel · Ziegel als Platzhalter · orange Box anpassen",
            false,
        );
    }
    fn begin_run(&mut self, refine: bool) {
        let (rounds, cap) = (self.mesh_rounds, self.mesh_budget);
        if let Err(e) = self.p.validate() {
            self.report(format!("{e:#}"), true);
            return;
        }
        let p = self.p.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.cancel = Some(cancel);
        self.progress = 0.;
        self.report("Simulation vorbereiten", false);
        std::thread::spawn(move || {
            let progress = |s, p| {
                if flag.load(Ordering::Relaxed) {
                    bail!("Abgebrochen");
                }
                let _ = tx.send(Job::Progress(s, p));
                Ok(())
            };
            let result = (|| {
                let w = Weather::load(&p.climate, &progress)?;
                if refine {
                    crate::solver::run_adaptive(p, w, rounds, cap, &progress)
                } else {
                    run(p, w, &progress)
                }
            })();
            let _ = tx.send(Job::Complete(Box::new(result)));
        });
    }
    fn receive(&mut self, ctx: &Context) {
        while let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(Job::Progress(s, p)) => {
                    self.progress = p;
                    self.report(s, false);
                }
                Ok(Job::Complete(out)) => {
                    self.rx = None;
                    self.cancel = None;
                    match *out {
                        Ok(o) => {
                            let status = if let Some(view)=&o.movement {
                                format!("{} Netzwechsel · bis {} Zellen · kleinste Weite {:.3} mm",view.changes,view.max_cells,view.min_width_mm)
                            } else if let Some(row) = o.adaptation.last() {
                                self.p = o.project.clone();
                                self.reset_net();
                                self.focus_zone();
                                format!("{} Rechenzellen · {}", row.cells, row.status)
                            } else {
                                "Simulation abgeschlossen".to_owned()
                            };
                            self.frame = o.frames.len() - 1;
                            self.out = Some(o);
                            self.field = FieldView::Humidity;
                            self.report(status, false);
                        }
                        Err(e) => self.report(format!("{e:#}"), e.to_string() != "Abgebrochen"),
                    }
                }
                Ok(Job::ClimateInfo(info))=>self.show_weather(*info),
                Ok(Job::Import(cad)) => {
                    self.rx = None;
                    match cad {
                        Ok(c) => {
                            self.map = vec![None; c.parts.len()];
                            self.part = 0;
                            self.region = Default::default();
                            self.cad = Some(c);
                            self.report("CAD/BIM eingelesen", false);
                        }
                        Err(e) => self.report(format!("{e:#}"), true),
                    }
                }
                Ok(Job::Study(v))=>self.complete_study(*v),
                Ok(Job::Verified(v)) => {
                    self.rx = None;
                    match v {
                        Ok(v) => {
                            self.verification = Some(v);
                            self.report("Prüfbericht verfügbar", false);
                        }
                        Err(e) => self.report(format!("{e:#}"), true),
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.rx = None;
                    self.cancel = None;
                    self.report("Hintergrundprozess beendet", true);
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                    break;
                }
            }
        }
    }
    fn toolbar(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("bar").show(ctx, |ui| {
            ui.add_space(6.);
            ui.horizontal(|ui| {
                ui.label(RichText::new("◈").size(30.).color(TEAL));
                ui.vertical(|ui| {
                    ui.label(RichText::new("Hygro3D").size(26.).strong());
                    ui.label(
                        RichText::new("Wärme und Feuchte in Bauteilen")
                            .size(12.)
                            .color(TEAL),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.rx.is_none() {
                        let action = egui::Button::new(
                            RichText::new("Simulation starten")
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(TEAL);
                        if ui.add(action).clicked() {
                            self.begin_run(false);
                        }
                        if ui.button("Speichern").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_file_name("Bauteil.hygro.json")
                                .save_file()
                            {
                                match self.p.save(&path) {
                                    Ok(()) => self.report("Projekt gespeichert", false),
                                    Err(e) => self.report(format!("{e:#}"), true),
                                }
                            }
                        }
                        if ui.button("Ergebnis öffnen").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Hygro3D-Ergebnis", &["json"])
                                .pick_file()
                            {
                                let result = Outcome::open_file(&path);
                                if let Err(e) = result.and_then(|out| self.load_outcome(out)) {
                                    self.report(format!("{e:#}"), true);
                                }
                            }
                        }
                        if ui.button("Öffnen").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Hygro3D", &["json"])
                                .pick_file()
                            {
                                match Project::read(&path) {
                                    Ok(p) => {
                                        self.p = p;
                                        self.mat = 0;
                                        self.brush = Brush::Select;
                                        self.cad = None;
                                        self.mat_draft = None;
                                        self.reset_net();
                                        self.report("Projekt geöffnet", false);
                                    }
                                    Err(e) => self.report(format!("{e:#}"), true),
                                }
                            }
                        }
                    } else if let Some(flag) = &self.cancel {
                        if ui.button("Abbrechen").clicked() {
                            flag.store(true, Ordering::Relaxed);
                        }
                    }
                });
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                for (i, &label) in TABS.iter().enumerate() {
                    ui.selectable_value(&mut self.tab, i, label);
                }
                ui.separator();
                self.detail_menu(ui);
            });
            ui.add_space(4.);
        });
    }
    fn focus_zone(&mut self) {
        self.view3 = false;
        self.brush = Brush::Select;
        if let Some(z) = self.p.zones.iter().max_by_key(|z| z.depth) {
            let axis = &self.p.axes[2];
            let pos = (z.lo[2] + z.hi[2]) * 0.5;
            self.z = axis
                .partition_point(|&x| x <= pos)
                .saturating_sub(1)
                .min(axis.len() - 2);
            self.fraction =
                ((pos - axis[self.z]) / (axis[self.z + 1] - axis[self.z])).clamp(0., 0.99999);
        }
    }
    fn apply_zones(&mut self, zones: Vec<crate::tree::Zone>) {
        let mut p = self.p.clone();
        p.zones = zones;
        match crate::tree::Mesh::build(&p) {
            Ok(m) => {
                self.zone_edit = None;
                self.p = p;
                self.preview = if self.p.zones.is_empty() {
                    vec![]
                } else {
                    m.leaves
                };
                self.clear();
                self.focus_zone();
                self.report("Netz aktualisiert. Bitte neu berechnen.", false);
            }
            Err(e) => self.report(e.to_string(), true),
        }
    }
    fn setup(&mut self, ui: &mut Ui) {
        ui.heading("Lokale Verfeinerung");
        let mut cuts=self.p.refinement_axes;
        ui.horizontal_wrapped(|ui|{
            ui.label("Teilung entlang");
            for (i,key) in ["X","Y","Z"].iter().enumerate().take(if self.p.is_3d {3}else{2}){
                ui.checkbox(&mut cuts[i],*key);
            }
        });
        if cuts!=self.p.refinement_axes {
            let mut p=self.p.clone();
            p.refinement_axes=cuts;
            match crate::tree::Mesh::build(&p) {
                Ok(m)=>{
                    self.p.refinement_axes=cuts;
                    self.preview=if self.p.zones.is_empty(){vec![]}else{m.leaves};
                    self.clear();
                    self.report("Teilungsrichtungen geändert.",false);
                }
                Err(e)=>self.report(e.to_string(),true),
            }
        }
        ui.small("In allen lokalen Bereichen werden nur die gewählten Achsen halbiert. Bei einer ebenen Regenfront genügt für die Tiefe oft X. Die seitlichen Auflösungen müssen getrennt geprüft werden.");
        if ui.add_enabled(!self.p.probes.is_empty() || !self.p.flux_probes.is_empty(),
            egui::Button::new("Netz an Messflächen ausrichten"))
            .on_hover_text("Fügt auf den gewählten Achsen Rasterebenen an den Rändern aller Messvolumina und Flussmessflächen ein. Schichten und vorhandene Zellgrenzen bleiben erhalten.")
            .clicked(){
            match self.p.align_gauges(){
                Ok(p) if p.axes==self.p.axes=>self.report("Keine weiteren Messebenen nötig.",false),
                Ok(p)=>{
                    self.p=p;
                    self.reset_net();
                    self.report(format!("Messflächen ausgerichtet · {} Rasterzellen",self.p.cells.len()),false);
                },
                Err(e)=>self.report(format!("{e:#}"),true),
            }
        }
        if self.p.split_dimensions()==1 || self.p.storage_trace {
            if ui.checkbox(&mut self.p.storage_trace,"Gemeinsame Flussfläche am Netzsprung")
                .on_hover_text("Experimentell · An einer groben Zelle die beiden feineren Wasser- und Wärmespeicher erst zusammenfassen und dann den Fluss berechnen. Getrennt auf räumliche Konvergenz prüfen.").changed(){self.clear();}
            if self.p.storage_trace{ui.small("Quer zur Teilungsrichtung gilt ein gemeinsamer Fluss je Grobfläche. Zwei Teilflächen können dort keine gegenläufigen Ströme auflösen.");}
        }
        self.inspect_resolution(ui);
        self.front_options(ui);
        let mut zones = self.p.zones.clone();
        let active = self.p.cells.iter().flatten().count();
        if !self.preview.is_empty() {
            let dim = if self.p.is_3d { 3 } else { 2 };
            let min = self
                .preview
                .iter()
                .flat_map(|v| (0..dim).map(move |a| v.width(a)))
                .fold(f64::INFINITY, f64::min);
            ui.strong(format!(
                "{} Rechenzellen aus {active} · min. {:.3} mm",
                self.preview.len(),
                min * 1000.
            ));
            ui.label("Schnitt zeigt Rechenzellen. 3D und Messzelle zeigen Volumenmittel.");
        } else {
            ui.label(format!("{active} aktive Grundzellen"));
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Im Schnitt wählen").clicked() {
                self.view3 = false;
                self.brush = Brush::Select;
            }
            ui.add(egui::Slider::new(&mut self.local_depth, 1..=8).text("Stufen"));
            if ui
                .add_enabled(
                    self.p.cells[self.cell].is_some(),
                    egui::Button::new("Gewählte Grundzelle teilen"),
                )
                .clicked()
            {
                let idx = coordinates(self.p.shape(), self.cell);
                let bounds = |d: usize| std::array::from_fn(|a| self.p.axes[a][idx[a] + d]);
                zones.push(crate::tree::Zone {
                    lo: bounds(0),
                    hi: bounds(1),
                    depth: self.local_depth,
                });
                self.apply_zones(zones.clone());
            }
        });
        ui.separator();
        if self.p.moving_front.is_none(){
        ui.strong("Automatisch nach Transport verfeinern");
        ui.small("Wasser, Wärme, Dampfdruck und Regen in jedem akzeptierten Schritt. Jede Runde berechnet den gesamten Zeitraum erneut.");
        ui.add(egui::Slider::new(&mut self.mesh_rounds, 1..=8).text("Zusatzrunden"));
        ui.horizontal(|ui| {
            ui.label("Max. Rechenzellen");
            ui.add(
                egui::DragValue::new(&mut self.mesh_budget)
                    .range(1..=crate::project::MAX_CELLS)
                    .speed(25.),
            );
        });
        let fits = active.max(self.preview.len()) <= self.mesh_budget;
        if !fits {
            ui.label("Startnetz zu groß. Zellgrenze erhöhen.");
        }
        if ui
            .add_enabled(
                fits,
                egui::Button::new(
                    RichText::new("Mit Netzverfeinerung rechnen").color(Color32::WHITE),
                )
                .fill(TEAL),
            )
            .clicked()
        {
            self.begin_run(true);
        }
        if let Some(o) = &self.out
            && let Some(last) = o.adaptation.last()
        {
            ui.label(RichText::new(&last.status).strong().color(TEAL));
            egui::Grid::new("transport-history")
                .striped(true)
                .show(ui, |ui| {
                    for label in ["Zellen", "min. mm", "Spitze", "geteilt"] {
                        ui.small(label);
                    }
                    ui.end_row();
                    for r in &o.adaptation {
                        ui.label(r.cells.to_string());
                        ui.label(format!("{:.3}", r.min_mm));
                        ui.label(format!("{:.2}", r.peak));
                        ui.label(r.marked.to_string());
                        ui.end_row();
                    }
                });
            ui.small(format!("{} Zellen ab Schwelle 1. Der Indikator dient der Auswahl und ist keine Fehlergrenze.",last.above));
        }
        ui.separator();
        if ui.add_enabled(self.out.is_some(),egui::Button::new("Nach T und r. F. verfeinern")).on_hover_text("Bis zu zwölf Zellen mit größten Sprüngen über alle gespeicherten Zeiten. 1 K oder 2 Prozentpunkte. Ergebnis wird zurückgesetzt.").clicked(){
match crate::tree::mark(self.out.as_ref().unwrap()){Ok(extra)=>{zones.extend(extra);self.apply_zones(zones.clone());},Err(e)=>self.report(e.to_string(),true)}
}
        }
        if !zones.is_empty() {
            ui.collapsing(format!("{} Bereiche bearbeiten · m", zones.len()), |ui| {
                let edit = self.zone_edit.get_or_insert_with(|| self.p.zones.clone());
                for (id, z) in edit.iter_mut().enumerate() {
                    ui.push_id(id, |ui| {
                        ui.add(
                            egui::Slider::new(&mut z.depth, 1..=8)
                                .text(format!("Bereich {}", id + 1)),
                        );
                        for a in 0..if self.p.is_3d { 3 } else { 2 } {
                            ui.horizontal(|ui| {
                                ui.label(["X", "Y", "Z"][a]);
                                ui.add(egui::DragValue::new(&mut z.lo[a]).speed(0.0001));
                                ui.label("bis");
                                ui.add(egui::DragValue::new(&mut z.hi[a]).speed(0.0001));
                            });
                        }
                    });
                }
                if ui.button("Grenzen übernehmen").clicked() {
                    let updated = edit.clone();
                    self.apply_zones(updated);
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Letzten entfernen").clicked() {
                    zones.pop();
                    self.apply_zones(zones);
                }
                if ui.button("Grundnetz").clicked() {
                    self.apply_zones(vec![]);
                }
            });
        }
        ui.separator();
        if self.p.layers.is_empty()
            && self
                .p
                .boundaries
                .iter()
                .chain(self.p.overrides.values())
                .all(|b| b.kind == Kind::Sealed)
        {
            ui.colored_label(
                Color32::DARK_RED,
                "Alle Flächen geschlossen. Randbedingungen vor der Simulation prüfen.",
            );
        }
        ui.heading("Schichtaufbau");
        ui.text_edit_singleline(&mut self.p.name);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.build3, false, "2D");
            ui.selectable_value(&mut self.build3, true, "3D");
        });
        ui.label("Schichten von X− nach X+");
        let (mut remove, mut order) = (None, None);
        for (i, layer) in self.p.layers.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(view::material_color(layer.material), "■");
                    ui.add_sized([142., 22.], egui::TextEdit::singleline(&mut layer.name));
                    if ui.small_button("↑").clicked() && i > 0 {
                        order = Some((i, i - 1));
                    }
                    if ui.small_button("↓").clicked() {
                        order = Some((i, i + 1));
                    }
                    if ui
                        .small_button("×")
                        .on_hover_text("Schicht entfernen")
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
                material_combo(ui, "layer", &self.p.materials, &mut layer.material);
                ui.horizontal(|ui| {
                    num(ui, "Dicke · mm", &mut layer.mm, 0.01..=100_000., 0.5);
                    count(ui, "Zellen", &mut layer.cells);
                });
                let mut enabled = layer.start.is_some();
                if ui
                    .checkbox(&mut enabled, "Eigener Anfangszustand")
                    .changed()
                {
                    layer.start = enabled.then_some(crate::project::LayerStart {
                        t: self.p.initial_t,
                        rh: self.p.initial_rh,
                        kg_m2: None,
                    });
                }
                if let Some(c) = &mut layer.start {
                    num(ui, "Temperatur · °C", &mut c.t, -65. ..=85., 0.1);
                    let mut mass = c.kg_m2.is_some();
                    if ui.checkbox(&mut mass, "Wassermasse vorgeben").changed() {
                        c.kg_m2 = if mass { Some(0.01) } else { None };
                    }
                    if let Some(v) = &mut c.kg_m2 {
                        num(ui, "Wasser · kg/m²", v, 0. ..=100000., 0.0001);
                        ui.small(format!(
                            "{:.3} kg/m³ · gleichmäßig über die Schicht",
                            1000. * *v / layer.mm.max(0.01)
                        ));
                    } else {
                        num(ui, "Relative Feuchte · %", &mut c.rh, 0.01..=100., 0.1);
                    }
                }
                ui.separator();
            });
        }
        if let Some(i) = remove {
            self.p.layers.remove(i);
        }
        if let Some((i, j)) = order.filter(|&(_, j)| j < self.p.layers.len()) {
            self.p.layers.swap(i, j);
        }
        if ui.button("+ Schicht").clicked() {
            self.p.layers.push(Layer {
                start: None,
                name: "Neue Schicht".into(),
                material: 0,
                mm: 30.,
                cells: 3,
            });
        }
        num(ui, "Höhe Y · m", &mut self.height, 0.001..=100., 0.025);
        count(ui, "Zellen Y", &mut self.ny);
        if self.build3 {
            num(ui, "Tiefe Z · m", &mut self.depth, 0.001..=100., 0.025);
            count(ui, "Zellen Z", &mut self.nz);
        }
        if ui.button("Schichtnetz erzeugen").clicked() {
            self.confirm = Some("layers");
        }
        ui.separator();
        ui.heading("Bestehendes Netz verfeinern");
        ui.label(format!("{} / 120.000 Rasterzellen", self.p.cells.len()));
        if !self.p.is_3d && self.refine_axis == 2 {
            self.refine_axis = 0;
        }
        ui.horizontal(|ui| {
            for i in 0..if self.p.is_3d { 3 } else { 2 } {
                ui.selectable_value(&mut self.refine_axis, i, ["X", "Y", "Z"][i]);
            }
        });
        let widths = self.p.axes[self.refine_axis]
            .windows(2)
            .map(|w| 1000. * (w[1] - w[0]));
        ui.label(format!(
            "Aktuell {:.3} bis {:.3} mm",
            widths.clone().fold(f64::INFINITY, f64::min),
            widths.fold(0., f64::max)
        ));
        num(
            ui,
            "Randzelle · mm",
            &mut self.edge_mm,
            0.01..=100000.,
            0.05,
        );
        num(ui, "Maximal · mm", &mut self.max_mm, 0.01..=100000., 0.5);
        ui.checkbox(
            &mut self.adaptive,
            "Auch Schichtwechsel und Öffnungen verfeinern",
        );
        if self.adaptive && self.out.is_some() {
            ui.label("Zusätzlich Sprünge in gespeicherten Zeitschritten auswerten");
            num(
                ui,
                "Δ relative Feuchte · %-Punkte",
                &mut self.rh_jump,
                0.01..=100.,
                0.1,
            );
            num(ui, "Δ Temperatur · K", &mut self.t_jump, 0.01..=200., 0.1);
        }
        ui.label("Beidseitige Abstufung. Material, Leerraum und Randflächen bleiben erhalten. Ergebnisse werden zurückgesetzt.");
        let single = ui.button("Gewählte Achse verfeinern").clicked();
        let all = ui.button("Alle Achsen verfeinern").clicked();
        if single || all {
            let next = if all {
                self.p.all_axes(
                    self.edge_mm,
                    self.max_mm,
                    self.adaptive,
                    self.out.as_ref().map(|o| o.frames.as_slice()),
                    self.rh_jump,
                    self.t_jump,
                )
            } else {
                self.p.adapt(
                    self.refine_axis,
                    self.edge_mm,
                    self.max_mm,
                    self.adaptive,
                    self.out.as_ref().map(|o| o.frames.as_slice()),
                    self.rh_jump,
                    self.t_jump,
                )
            };
            match next {
                Ok(p) => {
                    self.p = p;
                    self.reset_net();
                    self.report(
                        format!("Netz verfeinert · {} Rasterzellen", self.p.cells.len()),
                        false,
                    );
                }
                Err(e) => self.report(format!("{e:#}"), true),
            }
        }
        ui.collapsing("Netzknoten in Metern", |ui| {
            for i in 0..if self.p.is_3d { 3 } else { 2 } {
                ui.label(["X", "Y", "Z"][i]);
                ui.add(egui::TextEdit::multiline(&mut self.nodes[i]).desired_rows(2));
            }
            if ui.button("Knoten auf Zellraster anwenden").clicked() {
                let next = (|| -> Result<Project> {
                    let mut p = self.p.clone();
                    for i in 0..if p.is_3d { 3 } else { 2 } {
                        p.axes[i] = self.nodes[i]
                            .split_whitespace()
                            .map(|s| s.replace(',', ".").parse::<f64>())
                            .collect::<std::result::Result<_, _>>()?;
                    }
                    p.validate()?;
                    Ok(p)
                })();
                match next {
                    Ok(p) => {
                        self.p = p;
                        self.reset_net();
                        self.report("Netzknoten übernommen", false);
                    }
                    Err(e) => self.report(format!("{e:#}"), true),
                }
            }
        });
    }
    fn materials(&mut self, ui: &mut Ui) {
        ui.heading("Materialdaten");
        let previous = self.mat;
        material_combo(ui, "materials", &self.p.materials, &mut self.mat);
        if self.mat != previous {
            self.mat_draft = None;
        }
        let m = &self.p.materials[self.mat];
        ui.label(format!(
            "ρ {:.1} kg/m³ · λ {:.3} W/(m K)",
            m.density, m.lambda_dry
        ));
        for text in &m.import_notes { ui.small(text); }
        if !m.lambda_curves.empty(){ui.small("Tabellierte Wärmeleitfähigkeit aktiv.");}
        if m.source.starts_with("https://") {
            let url=m.source.split_whitespace().next().unwrap_or(&m.source);
            ui.hyperlink_to("Materialquelle",url);
        } else {
            ui.label(&m.source);
        }
        ui.label("Quellennachweis für importierte M6-Datei");
        ui.text_edit_singleline(&mut self.mat_source);
        ui.horizontal_wrapped(|ui| {
            if ui.button("M6 / JSON öffnen").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Material", &["m6", "json"])
                    .pick_file()
                {
                    match read_material(&path, &self.mat_source) {
                        Ok(m) => {
                            self.p.materials.push(m);
                            self.mat = self.p.materials.len() - 1;
                            self.mat_draft = None;
                            self.clear();
                            self.report("Material importiert", false);
                        }
                        Err(e) => self.report(format!("{e:#}"), true),
                    }
                }
            }
            for (label, variant) in [("Mineralwolle · Sorption bei 50 und 97 %",5),("Becherversuch · effektiver Dampf", 3),("Becherversuch · mit Flüssigfilm",4),("Versuch · Porenverschluss", 2),("KU Leuven · Zweiporenmodell", 1), ("KU Leuven · Dynamische Retention", 0)] {
                if ui.button(label).on_hover_text("Fügt CS, MW und WF als neue Materialien hinzu. Bestehende Zuweisungen bleiben erhalten.").clicked(){
                    let series=if variant==5{crate::validation::scale_materials()}else if variant==3 || variant==4 {crate::validation::cup_materials(if variant==3 {75}else{71})}else if variant==2 {crate::validation::lock_materials()}else if variant==1 {crate::validation::pore_materials()} else {crate::validation::dynamic_materials()};
                    match series {
                        Ok(ms)=>{
                            self.mat=self.p.materials.len();
                            self.p.materials.extend(ms);
                            self.mat_draft=None;
                            self.clear();
                            self.report("CS, MW und WF hinzugefügt. Versuchsmaterialien mit geschätzten Parametern.",false);
                        }
                        Err(e)=>self.report(e.to_string(),true)
                    }
                }
            }
            if ui.button("+ Geschlossener Luftspalt").on_hover_text("Ruhende Luft mit Wasserdampf, Kondensat und Strahlung zwischen parallelen Flächen.").clicked() {
                self.p.materials.push(Material::still_air(0,12.5));
                self.mat=self.p.materials.len()-1;
                self.mat_draft=Some(self.p.materials[self.mat].clone());
                self.clear();
                self.report("Luftspalt ergänzt. Lichte Weite und Normale passend zur Geometrie einstellen.",false);
            }
            if ui.button("Kennwerte bearbeiten").clicked() {
                let m = self.p.materials[self.mat].clone();
                self.mat_curves = [
                    curve_text(&m.retention),
                    curve_text(&m.liquid),
                    curve_text(m.vapor.as_deref().unwrap_or(&[])),
                    curve_text(&m.adsorption),curve_text(&m.redistribution),curve_text(&m.drying),curve_text(&m.adsorption_tau),
                    m.pore_lock.as_ref().map(|l|curve_text(&l.fill)).unwrap_or_default(),
                    curve_text(&m.lambda_curves.water),curve_text(&m.lambda_curves.temperature),
                ];
                self.dual_enabled=m.dual.is_some();
                self.mat_draft = Some(m);
            }
        });
        let mut action = None;
        if let Some(m) = &mut self.mat_draft {
            ui.separator();
            ui.label("Materialname");
            ui.text_edit_singleline(&mut m.name);
            ui.label("Quelle");
            ui.text_edit_singleline(&mut m.source);
            if let Some(gap)=&mut m.air_gap {
                ui.label("Die lichte Weite bezeichnet den Abstand zwischen den gegenüberliegenden Oberflächen. Bei einer Netzverfeinerung bleibt sie gleich.");
                ui.horizontal(|ui|{
                    ui.label("Normale");
                    for (i,key) in ["X","Y","Z"].iter().enumerate().take(if self.p.is_3d {3}else{2}) {
                        ui.selectable_value(&mut gap.normal,i,*key);
                    }
                });
                num(ui,"Lichte Weite · mm",&mut gap.thickness_mm,0.01..=300.,0.1);
                num(ui,"Emission · Fläche 1",&mut gap.emissivities[0],0. ..=1.,0.01);
                num(ui,"Emission · Fläche 2",&mut gap.emissivities[1],0. ..=1.,0.01);
                num(ui,"Luftdichte · kg/m³",&mut m.density,0.1..=5.,0.001);
                num(ui,"Wärmekapazität · J/(kg K)",&mut m.heat_capacity,100. ..=3000.,1.);
                num(ui,"Wärmeleitung bei 20 °C · W/(m K)",&mut m.lambda_dry,0.001..=0.5,0.0001);
                num(ui,"Temperaturkoeffizient · W/(m K²)",&mut m.lambda_temperature_slope,-0.001..=0.001,0.000001);
                ui.small("Kondensat bleibt im Luftvolumen. Frost und Ablauf werden im Spalt nicht berechnet. Strahlung, Strömung und Raumanschlüsse lassen sich unter Randbedingungen einstellen.");
            } else {
            if let Some(table) = &mut m.thermal_table {
                ui.checkbox(
                    &mut m.lambda_by_rh,
                    "λ nach relativer Feuchte interpolieren · Gl. 5.1",
                );
                if !m.lambda_by_rh {
                    ui.small("Interpolation nach Wassergehalt, lineare Zuschläge oberhalb der Messgrenze.");
                }
                num(
                    ui,
                    "w bei 97 % · kg/m³",
                    &mut table.w97,
                    0.0001..=1000.,
                    0.01,
                );
                for (title, rows) in [("Trocken", &mut table.dry), ("Bei 97 %", &mut table.wet)] {
                    ui.label(title);
                    for row in rows {
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut row[0]).speed(0.1).suffix(" °C"));
                            ui.add(
                                egui::DragValue::new(&mut row[1])
                                    .speed(0.00001)
                                    .suffix(" W/(m K)"),
                            );
                        });
                    }
                }
                if ui.button("Auf lineare λ-Funktion zurückstellen").clicked() {
                    m.thermal_table = None;
                }
            }
            if m.thermal_table.is_none() && m.lambda_rh.is_empty() {
                egui::CollapsingHeader::new("Wärmeleitfähigkeit aus Kennlinien")
                .default_open(!m.lambda_curves.empty())
                .show(ui,|ui|{
                    ui.small("Eine Tabelle liefert λ direkt in W/(m K). Zwei Tabellen enthalten Multiplikatoren zu λ trocken, normiert auf 1 bei 0 kg/m³ und 20 °C. Die linearen Zuschläge entfallen bei aktiver Tabelle.");
                    for (i,key) in [(8,"Wassergehalt in kg/m³ und λ oder Faktor"),(9,"Temperatur in °C und λ oder Faktor")]{
                        ui.label(key);
                        ui.add(egui::TextEdit::multiline(&mut self.mat_curves[i]).desired_rows(3).font(egui::TextStyle::Monospace));
                    }
                });
            }
            num(ui, "Dichte · kg/m³", &mut m.density, 0.01..=10_000., 1.);
            num(
                ui,
                "Wärmekapazität · J/(kg K)",
                &mut m.heat_capacity,
                0.01..=10_000.,
                1.,
            );
            num(
                ui,
                "λ trocken · W/(m K)",
                &mut m.lambda_dry,
                0.00001..=200.,
                0.001,
            );
            num(
                ui,
                "λ-Zuschlag je kg/m³ Wasser",
                &mut m.lambda_slope,
                0. ..=10.,
                0.00001,
            );
            num(
                ui,
                "λ-Zuschlag je K (ab 20 °C)",
                &mut m.lambda_temperature_slope,
                -0.5..=0.5,
                0.00001,
            );
            num(
                ui,
                "Dampfdiffusionswiderstand μ",
                &mut m.mu,
                0.01..=1e9,
                0.1,
            );
            ui.separator();
            ui.strong("Feuchtespeicherung");
            if let Some(lock) = &mut m.pore_lock {
                ui.label("Porenverschluss · experimentell");
                ui.small("Der eingeschlossene Anteil hängt von der höchsten vorausgegangenen Feuchte ab. Die primäre Retention beschreibt den ersten Anstieg. Massen je Bauteilvolumen.");
                num(
                    ui,
                    "Vollständig entleert · kg/m³",
                    &mut lock.empty,
                    0. ..=1000.,
                    0.005,
                );
                num(
                    ui,
                    "Beginn der Entleerung bei Vollbelegung · kg/m³",
                    &mut lock.release,
                    0. ..=1000.,
                    0.005,
                );
                num(
                    ui,
                    "Aktivierungszeit · h (0 = sofort)",
                    &mut lock.activation_h,
                    0. ..=1e6,
                    0.2,
                );
                ui.label(
                    "Primärwasser und eingeschlossenes Wasser in kg/m³, je Zeile ein Wertepaar",
                );
                ui.add(egui::TextEdit::multiline(&mut self.mat_curves[7]).desired_rows(3));
                if ui.button("Porenverschluss im Entwurf entfernen").clicked() {
                    m.pore_lock = None;
                }
            } else {
                if ui
                    .checkbox(&mut self.dual_enabled, "Zweiporenmodell")
                    .changed()
                    && self.dual_enabled
                    && m.dual.is_none()
                {
                    m.dual = Some(crate::material::DualPore::example(m));
                }
                if self.dual_enabled {
                    ui.small("Nur mobiles Wasser wird zwischen Zellen transportiert. Gebundenes Wasser tauscht Feuchte lokal mit dem mobilen Anteil aus. Die Vorgaben sind Versuchsparameter.");
                    if m.dynamic_tau.is_some()
                        || !self.mat_curves[6].trim().is_empty()
                        || m.slow_fraction > 0.
                    {
                        ui.colored_label(Color32::DARK_RED,"Beim Speichern ersetzt das Zweiporenmodell die verzögerte Sorption und die dynamischen Druckkorrekturen. Ausschalten stellt die bisherigen Einstellungen im Entwurf wieder her.");
                    }
                    if let Some(d) = &mut m.dual {
                        num(
                            ui,
                            "Anteil bei geringer Feuchte",
                            &mut d.fraction,
                            0.001..=0.95,
                            0.01,
                        );
                        num(ui, "Kennwert k · kg/m³", &mut d.knee, 0.001..=1000., 0.05);
                        num(ui, "Aufnahmezeit · h", &mut d.uptake_h, 0.001..=1e6, 0.5);
                        num(ui, "Abgabezeit · h", &mut d.release_h, 0.001..=1e6, 0.5);
                    }
                } else {
                    ui.label(
                "Verzögerte Sorption · experimentell bis w97. Anteil 0 deaktiviert die Funktion.",
            );
                    num(
                        ui,
                        "Langsamer Anteil",
                        &mut m.slow_fraction,
                        0. ..=0.95,
                        0.01,
                    );
                    if m.slow_fraction > 0. {
                        num(
                            ui,
                            "Zeitkonstante · h",
                            &mut m.relaxation_h,
                            0.001..=1e6,
                            1.,
                        );
                    }
                    let mut enabled = m.dynamic_tau.is_some();
                    if ui
                        .checkbox(&mut enabled, "Dynamische Desorption · τ(S)")
                        .changed()
                    {
                        m.dynamic_tau = enabled.then_some([11.6, 0.021]);
                    }
                    if let Some(v) = m.dynamic_tau.as_mut() {
                        num(ui, "Vorfaktor a", &mut v[0], 0. ..=18., 0.01);
                        num(ui, "Exponent b", &mut v[1], 0. ..=0.25, 0.001);
                        ui.small(
                        "Vorgaben aus einem anderen Kalziumsilikat. Langsamen Anteil auf 0 setzen.",
                    );
                    }
                }
            }
            ui.separator();
            ui.label("Prozessabhängige und richtungsabhängige Kennlinien benötigen die gekoppelte Flächenbilanz. Bei fehlender Trocknungskurve gilt die Umverteilung, sonst die Aufnahme.");
            for (axis, v) in ["Faktor K · X", "Faktor K · Y", "Faktor K · Z"]
                .iter()
                .zip(&mut m.liquid_axes)
            {
                num(ui, axis, v, 0.00001..=100000., 0.01);
            }
            for (name,factors) in [("Wärme λ",&mut m.thermal_axes),("Dampf δ",&mut m.vapor_axes)] {
                for (i,axis) in ["X","Y","Z"].iter().enumerate() {
                    num(ui,&format!("Faktor {name} · {axis}"),&mut factors[i],0.00001..=100000.,0.01);
                }
            }
            if m.pore_lock.is_none() {
                ui.label("Hysterese optional · Adsorption leer lassen für eine einzige Kennlinie. Bei zwei Kurven ist die Retention die Desorption.");
                num(ui, "Scanweite · kg/m³", &mut m.scan_span, 0.0..=1000., 0.1);
            }
            for (i, label) in [
                "Retention · log₁₀(1+p / Pa) | kg/m³",
                "Wasseraufnahme · kg/m³ | log₁₀(K)",
                "Dampftransport · kg/m³ | log₁₀(δ)",
                "Adsorption · log₁₀(1+p / Pa) | kg/m³",
                "Umverteilung · kg/m³ | log₁₀(K)",
                "Austrocknung · kg/m³ | log₁₀(K)",
                "Dynamische Adsorption · kg/m³ | log₁₀(τ / Pa s)",
            ]
            .into_iter()
            .enumerate()
            {
                if (i == 6 && self.dual_enabled) || (m.pore_lock.is_some() && matches!(i, 3 | 6)) {
                    continue;
                }
                ui.collapsing(label, |ui| {
                    ui.label("Je Zeile zwei Werte mit Leerzeichen.");
                    egui::ScrollArea::vertical()
                        .id_salt(label)
                        .max_height(220.)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut self.mat_curves[i])
                                    .font(egui::TextStyle::Monospace)
                                    .desired_rows(5),
                            );
                        });
                });
            }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Als Material speichern").clicked() {
                    action = Some(false);
                }
                if ui.button("Auswahl aktualisieren").clicked() {
                    action = Some(true);
                }
            });
        }
        if let Some(replace) = action {
            let result = (|| -> Result<Material> {
                let mut m = self.mat_draft.clone().unwrap();
                if m.air_gap.is_some() { m.validate()?;return Ok(m); }
                m.lambda_curves.water=parse_curve(&self.mat_curves[8])?;
                m.lambda_curves.temperature=parse_curve(&self.mat_curves[9])?;
                m.retention = parse_curve(&self.mat_curves[0])?;
                m.liquid = parse_curve(&self.mat_curves[1])?;
                let vapor = parse_curve(&self.mat_curves[2])?;
                m.vapor = (!vapor.is_empty()).then_some(vapor);
                m.adsorption = parse_curve(&self.mat_curves[3])?;
                m.redistribution = parse_curve(&self.mat_curves[4])?;
                m.drying = parse_curve(&self.mat_curves[5])?;
                if self.dual_enabled {
                    m.slow_fraction = 0.;
                    m.dynamic_tau = None;
                    m.adsorption_tau.clear();
                } else {
                    m.dual = None;
                    m.adsorption_tau = parse_curve(&self.mat_curves[6])?;
                }
                if let Some(l) = &mut m.pore_lock {
                    l.fill = parse_curve(&self.mat_curves[7])?;
                }
                m.validate()?;
                Ok(m)
            })();
            match result {
                Ok(m) => {
                    if replace {
                        self.p.materials[self.mat] = m;
                    } else {
                        self.p.materials.push(m);
                        self.mat = self.p.materials.len() - 1;
                    }
                    self.mat_draft = None;
                    self.clear();
                    self.report("Kennwerte übernommen", false);
                }
                Err(e) => self.report(format!("{e:#}"), true),
            }
        }
    }
    fn boundary(&mut self, ui: &mut Ui) {
        ui.heading("Randbedingungen");
        ui.collapsing("Kontaktwiderstände zwischen Materialien", |ui| {
            ui.label("Wirkt an jeder gemeinsamen Fläche des Paars. Null bedeutet idealen Kontakt.");
            let mut del = None;
            let mut changed = false;
            for (i, c) in self.p.contacts.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    let old = c.pair;
                    material_combo(ui, "Kontakt A", &self.p.materials, &mut c.pair[0]);
                    material_combo(ui, "Kontakt B", &self.p.materials, &mut c.pair[1]);
                    changed |= old != c.pair;
                    changed |= num(ui, "Wärme · m² K/W", &mut c.thermal, 0.0..=1e6, 0.001);
                    changed |= num(ui, "Dampf · m² s Pa/kg", &mut c.vapor, 0.0..=1e30, 1e6);
                    changed |= num(ui, "Flüssig · m² s Pa/kg", &mut c.liquid, 0.0..=1e40, 1e10);
                    if ui.small_button("Kontakt entfernen").clicked() {
                        del = Some(i);
                    }
                });
                ui.separator();
            }
            if let Some(i) = del {
                self.p.contacts.remove(i);
                changed = true;
            }
            if self.p.materials.len() > 1 && ui.button("+ Materialpaar").clicked() {
                self.p.contacts.push(crate::project::Contact {
                    pair: [0, 1],
                    thermal: 0.,
                    vapor: 0.,
                    liquid: 0.,
                });
                changed = true;
            }
            if changed {
                self.clear();
            }
        });
        ui.checkbox(&mut self.single_face, "Einzelne Zellfläche bearbeiten");
        if !self.p.is_3d {
            self.face = self.face.min(3);
        }
        egui::ComboBox::from_id_salt("face")
            .selected_text(FACE_LABELS[self.face])
            .show_ui(ui, |ui| {
                for (i, &n) in FACE_LABELS
                    .iter()
                    .enumerate()
                    .take(if self.p.is_3d { 6 } else { 4 })
                {
                    ui.selectable_value(&mut self.face, i, n);
                }
            });
        let mut changed = false;
        if self.single_face {
            if self.p.cells[self.cell].is_none() || !self.p.free(self.cell, self.face) {
                ui.label("Im Schnitt eine frei liegende Zelle wählen.");
            } else {
                let key = self.cell * 6 + self.face;
                if self.p.overrides.contains_key(&key) {
                    if ui.button("Standardrand verwenden").clicked() {
                        self.p.overrides.remove(&key);
                        changed = true;
                    }
                    if let Some(b) = self.p.overrides.get_mut(&key) {
                        changed |= boundary_form(ui, b);
                    }
                } else if ui.button("Eigenen Rand anlegen").clicked() {
                    let b = if self.p.adjacent(self.cell, self.face).is_none() {
                        self.p.boundaries[self.face].clone()
                    } else {
                        Boundary::new(Kind::Sealed)
                    };
                    self.p.overrides.insert(key, b);
                    changed = true;
                }
            }
        } else {
            changed |= boundary_form(ui, &mut self.p.boundaries[self.face]);
        }
        ui.separator();
        changed |= num(
            ui,
            "Anfangstemperatur · °C",
            &mut self.p.initial_t,
            -65. ..=85.,
            0.2,
        );
        changed |= num(
            ui,
            "Anfangsfeuchte · %",
            &mut self.p.initial_rh,
            0.01..=100.,
            0.2,
        );
        changed |= ui
            .checkbox(&mut self.p.gravity, "Schwerkraft entlang Y−")
            .changed();
        ui.separator();
        ui.heading("Transportmodell");
        changed |= ui
            .checkbox(
                &mut self.p.physics.faces,
                "Phasenwechsel an Oberflächen und Materialübergängen",
            )
            .changed();
        if self.p.darcy_vertical && (!self.p.gravity || !self.p.physics.faces) {
            self.p.darcy_vertical=false;
            changed=true;
        }
        let press=ui.checkbox(&mut self.p.mixed_pressure,"Flüssigwasserdruck bei Sättigung")
            .on_hover_text("Bei voller Sättigung bestimmt der Druck die Weiterleitung. Der Wassergehalt bleibt auf der Speichergrenze. Erfordert eindeutige Materialkurven ohne Hysterese, Luftspalt oder Poreneis.");
        if press.changed(){
            if self.p.mixed_pressure {self.p.physics.faces=true;}
            changed=true;
        }
        let flux=ui.checkbox(&mut self.p.darcy_vertical,"Vertikaler Darcy-Fluss")
            .on_hover_text("Integriert die Schwerkraft entlang der Flüssigkennlinie im Material und an Übergängen. Bei Hysterese oder mehreren Transportkurven bleibt die lokale Näherung aktiv. Aktiviert Schwerkraft und gekoppelte Flächen.");
        if flux.changed() {
            if self.p.darcy_vertical {
                self.p.gravity=true;
                self.p.physics.faces=true;
            }
            changed=true;
        }
        changed |= ui
            .checkbox(
                &mut self.p.physics.thermal,
                "Temperaturabhängige Dampf- und Flüssigleitfähigkeit",
            )
            .changed();
        changed |= ui
            .checkbox(
                &mut self.p.physics.kelvin,
                "Kelvin-Gleichung mit lokaler Temperatur",
            )
            .changed();
        changed |= ui.checkbox(&mut self.p.pore_ice, "Poreneis im Gleichgewicht").changed();
        if self.p.circulation || self.p.gap_radiation || !self.p.air_ports.is_empty() || self.p.materials.iter().any(|m|m.air_gap.is_some()) {
            changed |= ui.checkbox(&mut self.p.gap_radiation, "Strahlung direkt zwischen den Spaltflächen")
                .on_hover_text("Parallele graue Flächen mit Sichtfaktor 1. Die Luft bleibt für Wärmestrahlung durchlässig. Ohne Gegenfläche am Knick entfällt dieser Austausch. Die Ersatzleitfähigkeit wird abgeschaltet.").changed();
            changed |= ui.checkbox(&mut self.p.circulation, "Luftströmung im Spalt")
                .on_hover_text("Experimentell · Auftrieb durch Temperatur und Feuchte. Luftwechsel mit dem Raum über optionale Druckanschlüsse.").changed();
            if self.p.circulation {
                changed|=ui.checkbox(&mut self.p.momentum,"Konvektive Trägheit im Luftspalt")
                    .on_hover_text("Stationäre laminare Impulsbilanz. Ohne Häkchen gilt das Stokes-Modell.").changed();
                changed|=ui.checkbox(&mut self.p.coupled_air,"Auftrieb im Newton-Schritt koppeln")
                    .on_hover_text("Berechnet die Änderung der Luftströmung gleichzeitig mit Temperatur und Wassergehalt. Sinnvoll bei offenen Fugen.").changed();
            }else if self.p.momentum||self.p.coupled_air{self.p.momentum=false;self.p.coupled_air=false;changed=true;}
            if self.p.coupled_air{
                changed|=ui.checkbox(&mut self.p.air_predictor,"Luftströmung aus dem Newton-Schritt vorhersagen")
                    .on_hover_text("Die vorhergesagte Strömung ist ein Startwert. Die nichtlineare Impulsgleichung wird in jedem Versuch erneut geprüft.").changed();
                changed|=ui.add(egui::Slider::new(&mut self.p.air_inner_max,0.0..=0.05)
                    .text("GMRES · variable Toleranz").logarithmic(true).smallest_positive(1e-8))
                    .on_hover_text("0 hält die relative Toleranz bei 10⁻⁸. Positive Werte erlauben am Anfang eine gröbere Suchrichtung. Der vollständige Wärme- und Feuchtefehler wird bei jeder Iteration geprüft.").changed();
            }else if self.p.air_inner_max!=0.||self.p.air_predictor{self.p.air_inner_max=0.;self.p.air_predictor=false;changed=true;}
            if self.p.circulation || !self.p.air_ports.is_empty(){changed|=self.air_ports(ui);}
            if !self.p.air_ports.is_empty() && !self.p.circulation {ui.small("Vor der Rechnung die Strömung aktivieren oder alle Anschlüsse entfernen.");}
        }
        if self.p.pore_ice {
            ui.small("Experimentell für einfache Retentionskurven. Mit Gefrierwärme im Bauteil. Niederschlag und Oberflächenfilm bleiben flüssig.");
        }
        changed |= ui.checkbox(&mut self.p.hydraulic_newton,"Zusätzliche Newton-Schritte für Feuchtefronten")
            .on_hover_text("Optionaler Suchweg über die integrierte Flüssigleitfähigkeit. Verändert die Schrittfolge. Die Genauigkeit in der Zeit separat prüfen.").changed();
        changed |= ui.checkbox(&mut self.p.reuse_tangent, "Linearisierung über Zeitschritte wiederverwenden")
            .on_hover_text("Optional für große Netze mit Film und eindeutigen Kennlinien. Die vollständige nichtlineare Bilanz bleibt maßgebend.").changed();
        changed |= ui.add(egui::Slider::new(&mut self.p.ilu_compensation,0.0..=1.0)
            .text("ILU-Kompensation").fixed_decimals(2))
            .on_hover_text("Für die lineare Vorkonditionierung. 0 nutzt ILU(0). Bei 1 bleiben die mit dem Zellvolumen gewichteten Spaltensummen erhalten. Das kann bei starken Kontrasten helfen oder die Iteration erschweren. Die Bilanzgleichungen bleiben unverändert.").changed();
        if !self.p.physics.faces {
            ui.label("Vereinfachte Flächenbilanz. Bei expliziter Wärmestrahlung bleibt der Außenknoten gekoppelt.");
        }
        if changed {
            self.climate_info=None;
            self.clear();
        }
    }
    fn climate(&mut self, ui: &mut Ui) {
        ui.heading("Stundenklima");
        let c = &mut self.p.climate;
        let mut changed = false;
        let mut scan=false;
        ui.horizontal(|ui| {
            for (v, s) in [
                (WeatherMode::Era5, "ERA5"),
                (WeatherMode::Csv, "CSV"),
                (WeatherMode::Constant, "Konstant"),
            ] {
                changed |= ui.selectable_value(&mut c.mode, v, s).changed();
            }
        });
        if c.mode != WeatherMode::Constant {
            changed |= num(ui, "Breite · °", &mut c.lat, -90. ..=90., 0.005);
            changed |= num(ui, "Länge · °", &mut c.lon, -180. ..=180., 0.005);
        }
        match c.mode {
            WeatherMode::Era5 => {
                ui.label("Erster Tag · UTC");
                changed |= ui.text_edit_singleline(&mut c.first).changed();
                ui.label("Letzter Tag · UTC");
                changed |= ui.text_edit_singleline(&mut c.last).changed();
                ui.hyperlink_to(
                    "Historische Wetterdaten",
                    "https://open-meteo.com/en/docs/historical-weather-api",
                );
            }
            WeatherMode::Csv => {
                if ui.button("Wetter-CSV auswählen").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Stundenwerte", &["csv"])
                        .pick_file()
                    {
                        c.csv = path.display().to_string();
                        c.csv_text = None;
                        c.csv_range=None;
                        self.climate_info=None;
                        scan=true;
                        changed = true;
                    }
                }
                ui.label(if c.csv.is_empty() {
                    "Stundenende in UTC"
                } else {
                    &c.csv
                });
                if !c.csv.is_empty() || c.csv_text.is_some(){
                    let (edited,refresh)=window_form::form(ui,c,self.climate_info.as_ref());
                    scan|=refresh;
                    changed|=edited;
                }
            }
            WeatherMode::Constant => {
                changed |= num(ui, "Außenluft · °C", &mut c.constant_t, -90. ..=70., 0.2);
                changed |= num(
                    ui,
                    "Relative Feuchte · %",
                    &mut c.constant_rh,
                    0. ..=100.,
                    0.2,
                );
                changed |= count(ui, "Dauer · Stunden", &mut c.hours);
            }
        }
        if c.mode!=WeatherMode::Constant {
            changed|=air_timing(ui,&mut c.air_timing,"clock_project");
            if c.mode==WeatherMode::Csv{rain_hint(ui,&c.csv);}
        }
        ui.separator();
        changed |= num(
            ui,
            "Max. Zeitschritt · min",
            &mut self.p.step_minutes,
            0.01..=60.,
            0.25,
        );
        changed|=ui.checkbox(&mut self.p.component_balance,"Wärme und Wasser je Rand bilanzieren")
            .on_hover_text("Erfasst stündlich die Speicheranteile im Bauteil und alle Beiträge am Außenrand, Innenrand und an Festwerten. Erfordert gekoppelte Flächen.")
            .changed();
        let mut rain=self.p.rain_time.is_some();
        if ui.checkbox(&mut rain,"Bei Schlagregen kürzere Schritte verwenden").changed(){
            self.p.rain_time=rain.then(Default::default);
            changed=true;
        }
        if let Some(q)=&mut self.p.rain_time {
            changed|=num(ui,"Regen an der Fläche · mm/h",&mut q.threshold_mm,0. ..=1000.,0.01);
            changed|=num(ui,"Zeitschritt bei Regen · min",&mut q.minutes,0.01..=60.,0.05);
            ui.horizontal(|ui|{
                ui.label("Nachlauf · Stunden");
                changed|=ui.add(egui::DragValue::new(&mut q.after_hours).range(0..=8760)).changed();
            });
            ui.small("Der Grenzwert gilt vor der Wasseraufnahme. Jeder Treffer verlängert den Nachlauf. Die kleinere Schrittweite gilt für das ganze Bauteil.");
        }
        let mut automatic=self.p.time_control.is_some();
        if ui.add_enabled(!automatic,egui::Checkbox::new(&mut self.p.sdirk2,"Zeitintegration zweiter Ordnung · SDIRK2"))
            .on_hover_text("Zwei implizite Stufen für Wasser und Enthalpie. Nur bei eindeutigen Speicherkennlinien ohne Luftspalt oder Poreneis. Bei unzulässigen Zwischenwerten folgen zwei halbe Euler-Schritte.")
            .changed(){changed=true;}
        if self.p.sdirk2 {
            ui.small("Der Zeitschritt bleibt vorgegeben. Gegenprobe mit halber Schrittweite durchführen. Die Ergebnisansicht zeigt die Anzahl der Umschaltungen auf Euler.");
        }
        if ui.add_enabled(!self.p.sdirk2,egui::Checkbox::new(&mut automatic, "Zeitfehler in jeder Zelle prüfen")).changed() {
            self.p.time_control=automatic.then(Default::default);
            changed=true;
        }
        if let Some(q)=&mut self.p.time_control {
            ui.small("Ein ganzer und zwei halbe Schritte verwenden jeweils das Klima der Intervallmitte. Die Prüfung umfasst den Verlauf bis zur Mitte und den Endwert.");
            ui.collapsing("Lokale Fehlertoleranzen", |ui|{
                changed|=num(ui,"Temperatur · K",&mut q.temperature_k,0.00001..=10.,0.001);
                changed|=num(ui,"Relative Feuchte · Prozentpunkte",&mut q.humidity_pp,0.00001..=50.,0.005);
                changed|=num(ui,"Wasser · kg/m³",&mut q.water_kg_m3,0.000001..=50.,0.001);
                changed|=num(ui,"Oberflächenfilm · kg/m²",&mut q.film_kg_m2,0.0000001..=1.,0.00001);
                changed|=num(ui,"Relativer Anteil · 0 bis 1",&mut q.water_relative,0.0..=1.,0.0001);
                ui.small("Bei Wasser und Film kommt der relative Anteil am aktuellen Inhalt zur absoluten Grenze hinzu. Das prüft einzelne Schritte. Für den Gesamtfehler bleiben Vergleichsläufe nötig.");
            });
        } else if !self.p.sdirk2 {
            ui.small("Bei getrennten Prozesskennlinien gilt zusätzlich die bestehende Zeitprüfung für Temperatur und Wasserspeicher.");
        }
        changed |= count(ui, "Ausgabeintervall · h", &mut self.p.output_hours);
        if self.gauges(ui){self.climate_info=None;changed=true;}
        if changed {
            self.clear();
        }
        if scan{self.scan_weather();}
    }
    fn cad(&mut self, ui: &mut Ui) {
        ui.heading("CAD und BIM");
        num(
            ui,
            "m pro Zeichnungseinheit (0 = Datei)",
            &mut self.scale,
            0. ..=1000.,
            0.001,
        );
        ui.checkbox(&mut self.zup, "DWG-/DXF-Körper mit Z nach oben");
        if ui.button("IFC / DWG / DXF öffnen").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("CAD und BIM", &["ifc", "dwg", "dxf"])
                .pick_file()
            {
                let (tx, rx) = mpsc::channel();
                self.rx = Some(rx);
                let scale = self.scale;
                let zup = self.zup;
                self.report("CAD/BIM wird eingelesen", false);
                std::thread::spawn(move || {
                    let _ = tx.send(Job::Import(geometry::read(&path, scale, zup)));
                });
            }
        }
        let Some(cad) = &self.cad else {
            return;
        };
        ui.label(&cad.source);
        for line in &cad.messages {
            ui.label(line);
        }
        egui::ComboBox::from_id_salt("cad_part")
            .width(275.)
            .selected_text(&cad.parts[self.part].name)
            .show_ui(ui, |ui| {
                for (i, p) in cad.parts.iter().enumerate() {
                    ui.selectable_value(&mut self.part, i, &p.name);
                }
            });
        let part = &cad.parts[self.part];
        ui.label(format!(
            "{} Dreiecke · {} Konturpunkte",
            part.triangles.len(),
            part.outline.len()
        ));
        let mut material = self.map[self.part].unwrap_or(usize::MAX);
        egui::ComboBox::from_id_salt("mapping")
            .width(275.)
            .selected_text(
                self.p
                    .materials
                    .get(material)
                    .map_or("Material zuweisen", |m| m.name.as_str()),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut material, usize::MAX, "Objekt auslassen");
                for (i, m) in self.p.materials.iter().enumerate() {
                    ui.selectable_value(&mut material, i, &m.name);
                }
            });
        let next = (material != usize::MAX).then_some(material);
        if self.map[self.part] != next {
            self.map[self.part] = next;
            self.region = Default::default();
        }
        if !part.layers.is_empty() {
            ui.collapsing("IFC-Schichtliste", |ui| {
                for (name, t) in &part.layers {
                    ui.label(format!("{name} · {:.2} mm", 1000. * t));
                }
                if ui.button("Schichten in den Editor übernehmen").clicked() {
                    self.p.layers = part
                        .layers
                        .iter()
                        .map(|(name, t)| Layer {
                            start: None,
                            name: name.clone(),
                            material: usize::MAX,
                            mm: 1000. * t,
                            cells: 3,
                        })
                        .collect();
                    self.tab = 0;
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.import3, false, "2D-Schnitt");
            ui.selectable_value(&mut self.import3, true, "3D-Volumen");
        });
        ui.horizontal(|ui| {
            for (i, &axis) in self
                .region
                .order(self.import3)
                .iter()
                .take(if self.import3 { 3 } else { 2 })
                .enumerate()
            {
                count(ui, ["X", "Y", "Z"][axis], &mut self.counts[i]);
            }
        });
        let planar = cad
            .parts
            .iter()
            .zip(&self.map)
            .filter(|(_, m)| m.is_some())
            .all(|(p, _)| !p.outline.is_empty());
        if planar {
            self.region.normal = 2;
        }
        if self.import3 && planar {
            num(ui, "Profiltiefe · m", &mut self.depth, 0.001..=100., 0.05);
        }
        if let Some([lo, hi]) = geometry::selected(cad, &self.map) {
            ui.heading("Ausschnitt");
            if ui.button("Gesamte Auswahl").clicked() {
                self.region = Default::default();
            }
            if !self.import3 && !planar {
                ui.horizontal(|ui| {
                    for (n, title) in [(2, "XY"), (0, "ZY"), (1, "XZ")] {
                        ui.selectable_value(&mut self.region.normal, n, title);
                    }
                });
            }
            ui.label(
                "Min / Max in m ab Untergrenze der zugewiesenen Objekte. Orange zeigt den Schnitt.",
            );
            let order = self.region.order(self.import3);
            let mut widths = Vec::new();
            for a in 0..if planar { 2 } else { 3 } {
                let d = hi[a] - lo[a];
                if d <= 0. {
                    continue;
                }
                let label = ["X", "Y", "Z"][a];
                if !self.import3 && a == self.region.normal {
                    let mut v = d * self.region.slice;
                    if num(
                        ui,
                        &format!("Schnitt {label} · m"),
                        &mut v,
                        0.000001 * d..=0.999999 * d,
                        d / 500.,
                    ) {
                        self.region.slice = v / d;
                    }
                } else {
                    ui.push_id(a, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(label);
                            for j in 0..2 {
                                let mut v = d * self.region.fractions[j][a];
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut v)
                                            .range(0.0..=d)
                                            .speed(d / 500.)
                                            .fixed_decimals(5),
                                    )
                                    .changed()
                                {
                                    self.region.fractions[j][a] = (v / d).clamp(0., 1.);
                                }
                            }
                        })
                    });
                }
            }
            let [low, high] = self.region.limits([lo, hi], self.import3);
            for (i, &a) in order
                .iter()
                .take(if self.import3 { 3 } else { 2 })
                .enumerate()
            {
                let size = if planar && a == 2 {
                    self.depth
                } else {
                    high[a] - low[a]
                };
                widths.push(format!("{:.2}", size * 1000. / self.counts[i] as f64));
            }
            ui.label(format!("Zellweite {} mm", widths.join(" × ")));
            ui.label("Nach Import sind alle Seiten geschlossen. Außen- und Innenflächen unter Randbedingungen zuweisen.");
        }
        ui.label(format!(
            "{} Objekte zur Vernetzung ausgewählt",
            self.map.iter().flatten().count()
        ));
        let total = self.counts[0] * self.counts[1] * if self.import3 { self.counts[2] } else { 1 };
        let fits = total <= crate::project::MAX_CELLS;
        ui.colored_label(
            if fits { TEAL } else { Color32::DARK_RED },
            format!("{total} / 120.000 Rasterzellen"),
        );
        if ui
            .add_enabled(
                fits && self.map.iter().any(Option::is_some),
                egui::Button::new("Auswahl vernetzen"),
            )
            .clicked()
        {
            self.confirm = Some("cad");
        }
    }
    fn confirmation(&mut self, ctx: &Context) {
        let Some(action) = self.confirm else {
            return;
        };
        egui::Window::new("Bauteilnetz ersetzen")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Das neue Netz ersetzt die bisherigen Zell- und Einzelrandzuweisungen.");
                ui.horizontal(|ui| {
                    if ui.button("Netz ersetzen").clicked() {
                        let mut p = self.p.clone();
                        let result = if action == "layers" {
                            p.is_3d = self.build3;
                            p.rebuild_layers(self.height, self.ny, self.depth, self.nz)
                                .map(|_| p.cells.len())
                        } else if let Some(cad) = &self.cad {
                            geometry::region_mesh(
                                &mut p,
                                cad,
                                &self.map,
                                self.counts,
                                self.depth,
                                self.import3,
                                self.region,
                            )
                        } else {
                            Err(anyhow::anyhow!("Keine CAD-Datei geladen."))
                        };
                        match result.and_then(|n| {
                            p.validate()?;
                            Ok(n)
                        }) {
                            Ok(n) => {
                                self.p = p;
                                self.reset_net();
                                self.tab = 0;
                                self.report(
                                    if action == "cad" {
                                        format!("{n} Materialzellen · Randbedingungen zuweisen")
                                    } else {
                                        format!("{n} Materialzellen erzeugt")
                                    },
                                    false,
                                );
                            }
                            Err(e) => self.report(format!("{e:#}"), true),
                        }
                        self.confirm = None;
                    }
                    if ui.button("Zurück").clicked() {
                        self.confirm = None;
                    }
                });
            });
    }
    fn climate_panel(&mut self, ui: &mut Ui) {
        ui.small("Eigenständiger Versuch mit einer Schicht. Die Werte für Druck und Permeabilität sind Beispiele. Das offene Projekt bleibt unverändert.");
        let v = &mut self.experiment;
        ui.horizontal_wrapped(|ui| {
            for (id, title) in [
                ("WF", "Holzfaser"),
                ("CS", "Kalziumsilikat"),
                ("MW", "Mineralwolle"),
            ] {
                ui.selectable_value(&mut v.material, id.to_string(), title);
            }
        });
        let mut mm = v.thickness_m * 1000.;
        let mut perm = v.permeability_m2 * 1e12;
        egui::Grid::new("labor-start")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Dicke");
                if ui
                    .add(
                        egui::DragValue::new(&mut mm)
                            .range(5.0..=1000.)
                            .suffix(" mm"),
                    )
                    .changed()
                {
                    v.thickness_m = mm * 0.001;
                }
                ui.end_row();
                ui.label("Zellen");
                ui.add(egui::DragValue::new(&mut v.cells).range(1..=240));
                ui.end_row();
                ui.label("Schritte pro Stunde");
                ui.add(egui::DragValue::new(&mut v.steps_per_hour).range(1..=120));
                ui.end_row();
                ui.label("Starttemperatur");
                ui.add(
                    egui::DragValue::new(&mut v.initial_c)
                        .speed(0.1)
                        .range(-40.0..=50.)
                        .suffix(" °C"),
                );
                ui.end_row();
                ui.label("Gesamtwasser");
                ui.add(
                    egui::DragValue::new(&mut v.initial_kg_m3)
                        .speed(0.1)
                        .range(0.0..=1000.)
                        .suffix(" kg/m³"),
                );
                ui.end_row();
                ui.label("Permeabilität");
                if ui
                    .add(
                        egui::DragValue::new(&mut perm)
                            .range(0.0..=10000.)
                            .speed(0.01)
                            .suffix(" × 10^(-12) m²"),
                    )
                    .changed()
                {
                    v.permeability_m2 = perm * 1e-12;
                }
                ui.end_row();
            });
        ui.checkbox(&mut v.ice, "Gefrieren und Schmelzen");
        ui.small("Positiver Differenzdruck treibt Luft von links nach rechts. Bei 0 Pa ruht die Luft. Relative Feuchte über Wasser.");
        for (i, s) in v.stages.iter_mut().enumerate() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.strong(format!("Phase {}", i + 1));
                    ui.add(
                        egui::DragValue::new(&mut s.hours)
                            .range(1..=8760)
                            .suffix(" h"),
                    );
                    ui.add(
                        egui::DragValue::new(&mut s.pressure_pa)
                            .range(-500.0..=500.)
                            .suffix(" Pa"),
                    );
                });
                for (side, t, r) in [
                    ("Links", &mut s.left_c, &mut s.left_rh_pct),
                    ("Rechts", &mut s.right_c, &mut s.right_rh_pct),
                ] {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(side);
                        ui.add(
                            egui::DragValue::new(t)
                                .speed(0.1)
                                .range(-40.0..=50.)
                                .suffix(" °C"),
                        );
                        ui.add(
                            egui::DragValue::new(r)
                                .speed(0.1)
                                .range(0.01..=100.)
                                .suffix(" %"),
                        );
                    });
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if v.stages.len() < 100 && ui.button("+ Phase").clicked() {
                v.stages.push(v.stages.last().unwrap().clone());
            }
            if v.stages.len() > 1 && ui.button("Letzte entfernen").clicked() {
                v.stages.pop();
            }
            if ui.button("Beispiel laden").clicked() {
                *v = serde_json::from_str(include_str!("../Labor/Frost.json")).unwrap();
            }
        });
        if ui.button("Versuch rechnen").clicked() {
            let input = v.clone();
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);
            self.report("Laborversuch läuft", false);
            std::thread::spawn(move || {
                let report=crate::solver::experiment(input).map(|mut x|{
                    x["passed"]=x["balance_ok"].clone();
                    x["summary"]=serde_json::json!(format!("Maximale Eismasse {:.4} kg/m², am Ende {:.4} kg/m². Bilanzfehler {:.2e} kg/m² und {:.2e} J/m². Die Prüfung umfasst nur die Erhaltung von Masse und Energie.",x["peak_hourly_ice_kg_m2"].as_f64().unwrap(),x["final_ice_kg_m2"].as_f64().unwrap(),x["max_mass_defect_kg_m2"].as_f64().unwrap(),x["max_heat_defect_J_m2"].as_f64().unwrap()));
                    serde_json::json!({"Bilanz · Luft und Eis":x})
                });
                let _ = tx.send(Job::Verified(report));
            });
        }
        if let Some(report) = &self.verification
            && let Some(r) = report.get("Bilanz · Luft und Eis")
        {
            ui.label(r["summary"].as_str().unwrap_or(""));
            if ui.button("Stundenprofile speichern").clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .set_file_name("Luft-und-Eis.json")
                    .save_file()
            {
                match crate::validation::write(&p, r) {
                    Ok(()) => self.report("Profile gespeichert", false),
                    Err(e) => self.report(e.to_string(), true),
                }
            }
        }
    }

    fn validation(&mut self, ui: &mut Ui) {
        ui.heading("Validierung und Modellqualität");
        ui.colored_label(Color32::from_rgb(146,74,26),"Forschungsstand · keine Freigabe für Feuchtenachweise");
        ui.small("DTU-Balkenkopf unter Schlagregen. G4 Südwest und G13 Nordost, anschließend Venedig Lido als Klimaszenario.");
        self.study_menu(ui);
        self.check_bridges(ui);
        if ui.button("Numerische Referenzen rechnen").clicked() {
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);
            self.report("Numerische Referenzen werden gerechnet", false);
            std::thread::spawn(move || {
                let _ = tx.send(Job::Verified(crate::validation::suite()));
            });
        }

        ui.label("Ein bestandener Rechentest belegt noch keine Übereinstimmung mit realen Feuchtemessungen.");
        ui.separator();
        ui.label("Entwicklung und Validierung");
        ui.small("Fünf Arbeitspakete, Messreihen und unabhängige Referenzen. Lufttransport und Eisbildung sind Laborfunktionen.");
        for (caption, file) in [
            ("Balkenkopf · Messung und Rechnung", "Balkenkopf.html"),
            ("Versuchsplan · Wasserströme", "Balkenkopf/Laborplan.html"),
            ("Inverse Schätzung · vier Wände", "Invers.html"),
            ("Kammern · Wasser und Wärme", "Kammer.html"),
            ("Transportmechanismen · vier Wände", "Struktur.html"),
            ("Transportnetz und Außenbilanz", "Transportnetz.html"),
            ("Roadmap und Schichtbilanzen", "Roadmap.html"),
            ("Materiallabor öffnen", "Materiallabor/Tampere/index.html"),
        ] {
            if ui.button(caption).clicked() {
                if let Some(path) = std::env::current_exe().ok().and_then(|exe| {
                    exe.ancestors()
                        .skip(1)
                        .take(2)
                        .map(|p| p.join(file))
                        .find(|p| p.is_file())
                }) {
                    #[cfg(target_os = "windows")]
                    if let Err(e) = std::process::Command::new("explorer.exe")
                        .arg(&path)
                        .spawn()
                    {
                        self.report(format!("Bericht konnte nicht geöffnet werden. {e}"), true);
                    }
                    #[cfg(not(target_os = "windows"))]
                    ui.ctx()
                        .open_url(egui::OpenUrl::new_tab(format!("file://{}", path.display())));
                } else {
                    self.report(format!("{file} fehlt neben der Anwendung."), true);
                }
            }
        }
        ui.separator();
        ui.collapsing("1D-Labor · Luft und Eis", |ui| self.climate_panel(ui));
        ui.separator();
        ui.label("3D-Versuch · Platte und XPS-Rahmen");
        ui.small("Viertelmodell mit zwei Symmetrieebenen. Die Randbedingungen des Laborversuchs lassen sich mit --frame-case nachrechnen. Die normale Projektberechnung verwendet ein Ersatzklima.");
        if ui.button("Rahmen und Messdaten vergleichen").clicked() {
            if let Some(path) = std::env::current_exe().ok().and_then(|exe| {
                exe.ancestors()
                    .skip(1)
                    .take(2)
                    .map(|p| p.join("Rahmenbericht.html"))
                    .find(|p| p.is_file())
            }) {
                #[cfg(target_os = "windows")]
                if let Err(e) = std::process::Command::new("explorer.exe")
                    .arg(&path)
                    .spawn()
                {
                    self.report(format!("Bericht konnte nicht geöffnet werden. {e}"), true);
                }
                #[cfg(not(target_os = "windows"))]
                ui.ctx()
                    .open_url(egui::OpenUrl::new_tab(format!("file://{}", path.display())));
            } else {
                self.report(
                    "Rahmenbericht.html fehlt neben der Anwendung.".to_string(),
                    true,
                );
            }
        }
        ui.separator();
        ui.label("Feuchtegeschichte und Anfangswasser");
        ui.small("Messdaten zur Anfangsfeuchte, Folienwiderstand und Bindungswärme. Bei 3D-Laborergebnissen beginnt die Versuchszeit am 01.01.1970.");
        if ui.button("Anfangswasser vergleichen").clicked() {
            if let Some(path) = std::env::current_exe().ok().and_then(|exe| {
                exe.ancestors()
                    .skip(1)
                    .take(2)
                    .map(|p| p.join("Startbericht.html"))
                    .find(|p| p.is_file())
            }) {
                #[cfg(target_os = "windows")]
                if let Err(e) = std::process::Command::new("explorer.exe")
                    .arg(&path)
                    .spawn()
                {
                    self.report(format!("Bericht konnte nicht geöffnet werden. {e}"), true);
                }
                #[cfg(not(target_os = "windows"))]
                ui.ctx()
                    .open_url(egui::OpenUrl::new_tab(format!("file://{}", path.display())));
            } else {
                self.report(
                    "Startbericht.html fehlt neben der Anwendung.".to_string(),
                    true,
                );
            }
        }
        ui.separator();
        ui.label("Entnahme und Wägung · Versuch");
        ui.small("Drei Einzelplatten bei 20 °C Raumtemperatur. Entnahmedauer und Raumfeuchte sind Annahmen. Die Wandwertung verwendet die eingebauten Schichten.");
        let choices = crate::validation::SCALE_OPTIONS;
        egui::ComboBox::from_id_salt("weighing-condition")
            .selected_text(choices[self.scale_option].1)
            .show_ui(ui, |ui| {
                for (j, (_, label)) in choices.iter().enumerate() {
                    ui.selectable_value(&mut self.scale_option, j, *label);
                }
            });
        ui.horizontal_wrapped(|ui| {
            ui.label("Zellen je Schicht");
            for n in [40, 80, 160] {
                ui.selectable_value(&mut self.scale_cells, n, n.to_string());
            }
        });
        if ui.button("Entnahme prüfen · WA1 bis WA4").clicked() {
            let kind = choices[self.scale_option].0;
            let cells = self.scale_cells;
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);
            self.report("Wände und Einzelplatten werden getrennt berechnet", false);
            std::thread::spawn(move || {
                let run = || -> Result<serde_json::Value> {
                    let mut out = serde_json::json!({});
                    for i in 1..=4 {
                        let mut v = crate::validation::scale_case(i, cells, 4, kind)?;
                        let seconds = v["duration_s"].as_u64().unwrap().max(1);
                        let minutes = if seconds == 1 { 15 } else { seconds / 60 };
                        let sample = match minutes {
                            5 => 1,
                            30 => 3,
                            _ => 2,
                        };
                        let rh = v["room_rh_pct"].as_u64().unwrap();
                        let branch = match rh {
                            35 => 0,
                            65 => 1,
                            _ => 2,
                        };
                        let mut sum = 0.;
                        let mut max = 0_f64;
                        for e in v["weighing"].as_array().unwrap() {
                            let l = e["layers"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .find(|l| l["material"] == "MW")
                                .unwrap();
                            let change = 1000.
                                * (l["traces"][branch]["samples"][sample]["stored"]
                                    .as_f64()
                                    .unwrap()
                                    - l["before"].as_f64().unwrap());
                            max = max.max(change.abs());
                            sum += change;
                        }
                        v["summary"] = serde_json::json!(format!(
                            "{} · {cells} Zellen · MW nach {minutes} min bei {rh} % im Mittel {:+.2} g/m², größte absolute Änderung {:.2} g/m²",
                            v["summary"].as_str().unwrap(),
                            sum / 6.,
                            max
                        ));
                        out[format!("Entnahme · WA{i}")] = v;
                    }
                    Ok(out)
                };
                let _ = tx.send(Job::Verified(run()));
            });
        }
        ui.label("Neuer Forschungszweig · Becherversuch");
        ui.small("Beide Aufteilungen des Transports treffen die Laborintervalle. Die Folie bleibt dampfdurchlässig. Die Messwerte an der Holzfasergrenze werden nur im separaten Teilversuch vorgegeben.");
        if ui.button("Becherversuch prüfen · WA1 bis WA4").clicked() {
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);
            self.report("Becherversuch und Referenzmodelle werden geprüft", false);
            std::thread::spawn(move || {
                let run = || -> Result<serde_json::Value> {
                    let mut out = serde_json::json!({});
                    for i in 1..=4 {
                        out[format!("Becherversuch · WA{i}")] = crate::validation::cup_chamber(i)?;
                    }
                    Ok(out)
                };
                let _ = tx.send(Job::Verified(run()));
            });
        }
        ui.label("Vergleich · Porenverschluss");
        ui.small("Der Vergleich nutzt feste Laborparameter. Die Messreihen der Wände bleiben von der Bestimmung der Speicherparameter getrennt.");
        if ui.button("Porenverschluss prüfen · WA1 bis WA4").clicked() {
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);
            self.report("Porenverschluss und Referenzmodelle werden geprüft", false);
            std::thread::spawn(move || {
                let run = || -> Result<serde_json::Value> {
                    let mut out = serde_json::json!({});
                    for i in 1..=4 {
                        out[format!("Porenverschluss · WA{i}")] =
                            crate::validation::memory_chamber(i)?;
                    }
                    Ok(out)
                };
                let _ = tx.send(Job::Verified(run()));
            });
        }
        if ui.button("Laborvergleich WA1 bis WA4 · 60 Tage").clicked() {
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);
            self.report("Messdaten, Zeitschritt und Netz werden geprüft", false);
            std::thread::spawn(move || {
                let _ = tx.send(Job::Verified(
                    crate::validation::chamber(1).and_then(|v| Ok(serde_json::json!({"KU Leuven · WA1":v,"KU Leuven · WA2":crate::validation::chamber(2)?,"KU Leuven WA3":crate::validation::chamber(3)?,"KU Leuven WA4":crate::validation::chamber(4)?}))),
                ));
            });
        }
        if let Some(report) = &self.verification {
            if let Some(tests) = report.as_object() {
                for (name, check) in tests {
                    let passed = check["passed"].as_bool().unwrap_or(false);
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            if passed { TEAL } else { Color32::DARK_RED },
                            if passed { "✓" } else { "!" },
                        );
                        ui.label(name);
                    });
                    if let Some(summary) = check["summary"].as_str() {
                        ui.label(summary);
                    }
                    if let Some(metrics) = check["metrics"].as_object() {
                        ui.label(check["case"].as_str().unwrap_or(""));
                        if name.ends_with("WA2") {
                            ui.label("RH2 nur 642 verfügbare Stunden von 1.440.");
                        }
                        if name.ends_with("WA4") {
                            ui.label("T2 nur 1.097 verfügbare Stunden von 1.440.");
                        }
                        for (name, k) in [
                            ("Feines Randnetz · 40 Zellen je Schicht", "graded40"),
                            ("Vorversion · Porenverschluss", "prior"),
                            ("Becherversuch · Flüssigfilm", "film"),
                            ("Dampfdichte Folie", "ideal_foil"),
                            ("Sensitivität · μ = 1,2", "mw_sensitivity"),
                            ("Sensitivität · thermischer Kontakt", "thermal_gap"),
                            ("Referenz · Zweiporenmodell", "dual_model"),
                            ("Primäre Adsorption allein", "primary"),
                            ("Statische Füllkurve", "table"),
                            ("Mit Aktivierungszeit", "timed"),
                            ("Porenverschluss und μ = 1,2", "mw_joint"),
                            ("Vorversion · Dynamische Retention", "legacy"),
                            ("Nur Zweiporenmodell für CS", "cs_only"),
                            ("Nur Mineralwolle geändert", "mw_only"),
                            ("Langsamere Abgabe", "slow"),
                            ("Schneller Austausch", "fast"),
                            ("λ nach relativer Feuchte", "lambda_only"),
                            ("MW · untere Streuung", "mw_low"),
                            ("MW · obere Streuung", "mw_high"),
                            ("CS · 62 h als Sensitivität", "sample"),
                            ("Automatische Zeitfehlerkontrolle", "controlled"),
                        ] {
                            if let Some(h) = check[k]["summary"].as_str() {
                                ui.label(format!("{name} · {h}"));
                            }
                        }
                        ui.label("RMSE je Messreihe · Ausgangsnetz → feineres Netz mit halbem Zeitschritt");
                        for (k, v) in metrics {
                            let ok = v["within_study_targets"] == true;
                            let unit = if k.starts_with("RH") {
                                "%-Punkte"
                            } else if k.starts_with("HF") {
                                "W/m²"
                            } else if k.starts_with("T") {
                                "K"
                            } else {
                                "kg/m²"
                            };
                            let val =
                                |v: &serde_json::Value| v["rmse"].as_f64().unwrap_or(f64::NAN);
                            ui.colored_label(
                                if ok { TEAL } else { Color32::DARK_RED },
                                format!(
                                    "{k}   {:.4} → {:.4} {unit}",
                                    val(v),
                                    val(&check["half_step_and_cell"]["metrics"][k])
                                ),
                            );
                        }
                        ui.label("Grün bei NRMSE < 0,10 und r > 0,50 im Ausgangsnetz. MM ohne vorgegebenen Startwert. Strahlung mit angenommenen Emissionsgraden. HF nur Wärmeleitung. Kammerversuch ohne Schlagregen.");
                    }
                    ui.separator();
                }
            }
        } else {
            ui.label(
                "EN 15026 · analytische 2D-/3D-Transportfälle · Schichtwiderstände · Schlagregen",
            );
        }
    }
    fn viewport(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if self.tab == 4 && self.cad.is_some() {
                ui.heading("Geometrie und Ausschnitt");
                return;
            }
            ui.heading(&self.p.name);
            let [x, y, z] = self.p.shape();
            ui.label(RichText::new(format!("{x} × {y} × {z}")).color(TEAL));
        });
        if self.tab == 4 {
            if let Some(c) = &self.cad {
                ui.label(format!(
                    "Vorschau Einzelobjekt · {}",
                    &c.parts[self.part].name
                ));
                ui.horizontal_wrapped(|ui| {
                    for (n, title) in [(3, "Drehen"), (2, "XY"), (0, "ZY"), (1, "XZ")] {
                        ui.selectable_value(&mut self.projection, n, title);
                    }
                    ui.label("Rechteck ziehen · Klick setzt Schnittlage in einer Seitenansicht");
                });
                if self.projection != 3 {
                    if let Some(bb) = geometry::selected(c, &self.map) {
                        view::select_box(
                            ui,
                            vec2(
                                ui.available_width(),
                                (ui.available_height() - 18.).max(230.),
                            ),
                            c,
                            &self.map,
                            bb,
                            &mut self.region,
                            self.import3,
                            self.projection,
                        );
                    } else {
                        ui.label("Zuerst Material zuweisen.");
                    }
                    return;
                }
                view::cad_view(
                    ui,
                    vec2(
                        ui.available_width(),
                        (ui.available_height() - 18.).max(250.),
                    ),
                    &mut self.cad_camera,
                    &c.parts[self.part],
                    geometry::selected(c, &self.map).map(|bb| self.region.limits(bb, self.import3)),
                );
                return;
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.view3, false, "Schnitt");
            if self.p.is_3d {
                ui.selectable_value(&mut self.view3, true, "3D");
            }
            ui.separator();
            let dual = self.out.is_some()
                && self
                    .p
                    .cells
                    .iter()
                    .flatten()
                    .any(|id| self.p.materials[*id].has_pools());
            for f in [
                FieldView::Material,
                FieldView::Temperature,
                FieldView::Humidity,
                FieldView::Water,
                FieldView::Mobile,
                FieldView::Bound,
            ] {
                if f.split() && !dual {
                    continue;
                }
                ui.add_enabled_ui(self.out.is_some() || f == FieldView::Material, |ui| {
                    ui.selectable_value(&mut self.field, f, f.label());
                });
            }
        });
        self.probe_bar(ui);
        let shape = self.p.shape();
        self.z = self.z.min(shape[2] - 1);
        ui.horizontal_wrapped(|ui| {
            if self.p.is_3d {
                if self.view3 {
                    ui.checkbox(&mut self.cut, "3D-Schnitt");
                }
                if !self.view3 || self.cut {
                    if ui.add(egui::Slider::new(&mut self.z, 0..=shape[2] - 1).text("Z-Ebene (ab 0)")).changed(){self.marker=None;}
                }
            }
            if (!self.preview.is_empty()||self.p.moving_front.is_some()) && !self.view3 && self.p.is_3d {
                ui.add(
                    egui::Slider::new(&mut self.fraction, 0.0..=0.99999).text("Anteil in Z-Ebene"),
                );
            }
            if !self.view3 && self.field == FieldView::Material && self.p.zones.is_empty() {
                egui::ComboBox::from_id_salt("brush")
                    .selected_text(match self.brush {
                        Brush::Select => "Zelle wählen",
                        Brush::Erase => "Leerraum",
                        Brush::Paint(i) => self.p.materials[i].name.as_str(),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.brush, Brush::Select, "Zelle wählen");
                        ui.selectable_value(&mut self.brush, Brush::Erase, "Leerraum zeichnen");
                        for (i, m) in self.p.materials.iter().enumerate() {
                            ui.selectable_value(&mut self.brush, Brush::Paint(i), &m.name);
                        }
                    });
            }
        });
        let frame = self.out.as_ref().map(|o| &o.frames[self.frame]);
        let active_leaves=frame.map(|f|&f.moving_leaves).filter(|v|!v.is_empty()).unwrap_or(&self.preview);
        let range = match self.field {
            FieldView::Humidity => [0., 100.],
            FieldView::Material => [0., 1.],
            _ => frame.map_or([0., 1.], |frame| {
                frame
                    .fields
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !self.field.split() || view::has_dual(&self.p, *i))
                    .filter_map(|(_, item)| item.as_ref())
                    .chain(
                        frame
                            .local
                            .iter()
                            .zip(active_leaves)
                            .filter(|(_, leaf)| {
                                !self.field.split() || view::has_dual(&self.p, leaf.root)
                            })
                            .map(|(value, _)| value),
                    )
                    .map(|f| self.field.get(*f))
                    .fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], v| {
                        [a.min(v), b.max(v)]
                    })
            }),
        };
        let scene = Scene {
            model: &self.p,
            frame,
            field: self.field,
            range,
            selected: self.cell,
            probe:self.marker.and_then(|m|self.p.probes.get(m)),
        };
        let reserve = if frame.is_some() { 248. } else { 80. };
        let size = vec2(
            ui.available_width(),
            (ui.available_height() - reserve).max(270.),
        );
        if self.view3 {
            scene.volume(ui, size, &mut self.camera, self.cut.then_some(self.z));
        } else if let Some(i) = scene.slice(ui, size, self.z, active_leaves, self.fraction) {
            self.marker=None;
            self.cell = i;
            if self.rx.is_none()
                && self.field == FieldView::Material
                && self.p.zones.is_empty()
                && self.brush != Brush::Select
            {
                let value = match self.brush {
                    Brush::Paint(i) => Some(i),
                    _ => None,
                };
                if self.p.cells[i] != value {
                    self.p.cells[i] = value;
                    self.p.cleanup_faces();
                    self.clear();
                }
            }
        }
        if self.field == FieldView::Material {
            ui.horizontal_wrapped(|ui| {
                for i in self
                    .p
                    .cells
                    .iter()
                    .flatten()
                    .copied()
                    .collect::<std::collections::BTreeSet<_>>()
                {
                    ui.colored_label(view::material_color(i), "■");
                    ui.label(&self.p.materials[i].name);
                }
            });
        } else {
            ui.horizontal(|ui| {
                ui.label(format!("{:.2} {}", range[0], self.field.unit()));
                let (r, p) = ui.allocate_painter(vec2(165., 12.), egui::Sense::hover());
                for i in 0..36 {
                    let x = |i: f32| r.rect.left() + r.rect.width() * i / 36.;
                    p.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(x(i as f32), r.rect.top()),
                            egui::pos2(x(i as f32 + 1.), r.rect.bottom()),
                        ),
                        0.,
                        view::color(
                            self.field,
                            range[0] + (range[1] - range[0]) * i as f64 / 35.,
                            range,
                        ),
                    );
                }
                ui.label(format!("{:.2} {}", range[1], self.field.unit()));
            });
            if self.field.split() {
                ui.small("Grau markiert Materialien ohne getrennte Wasserspeicher.");
            }
        }
        let [x, y, z] = coordinates(shape, self.cell);
        let mat =
            self.p.cells[self.cell].map_or("Leerraum", |id| self.p.materials[id].name.as_str());
        ui.label(format!(
            "Messzelle ({}, {}, {}) · {mat}",
            x + 1,
            y + 1,
            z + 1
        ));
        self.results(ui);
    }

    fn results(&mut self, ui: &mut Ui) {
        let Some(result) = &self.out else { return };
        let f = &result.frames[self.frame];
        if let Some(v) = f.fields[self.cell] {
            if self.marker.is_some(){ui.small("Zellwert am Mittelpunkt · Messvolumen und Verlauf unten");}
            ui.label(format!(
                "{:.2} °C · {:.2} % r. F. · {:.3} kg/m³",
                v.t, v.rh, v.water
            ));
            if view::has_dual(&self.p, self.cell) {
                ui.label(format!(
                    "Mobil {:.3} kg/m³ · Gebunden {:.3} kg/m³",
                    v.water - v.bound,
                    v.bound
                ));
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::Slider::new(&mut self.frame, 0..=result.frames.len() - 1)
                    .show_value(false)
                    .text("Zeit"),
            );
            ui.strong(f.time.format("%d.%m.%Y %H:%M UTC").to_string());
            if !f.moving_leaves.is_empty(){
                ui.label(format!("{} Zellen · {}",f.moving_leaves.len(),if self.view3{"3D mit Mittelwerten je Grundzelle"}else{"aktuelle Teilung im Schnitt"}));
            }
            if !f.local.is_empty() && ui.button("Rechenzellen CSV").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("Rechenzellen.csv")
                    .save_file()
                {
                    let save = || -> std::io::Result<()> {
                        use std::io::Write;
                        let mut w = std::io::BufWriter::new(std::fs::File::create(path)?);
                        let dual = result
                            .project
                            .cells
                            .iter()
                            .flatten()
                            .any(|id| result.project.materials[*id].has_pools());
                        writeln!(
                            w,
                            "UTC,root,level,x0_m,y0_m,z0_m,x1_m,y1_m,z1_m,T_C,RH_pct,w_kg_m3{}",
                            if dual {
                                ",mobile_kg_m3,bound_kg_m3"
                            } else {
                                ""
                            }
                        )?;
                        let grid=if f.moving_leaves.is_empty(){&result.leaves}else{&f.moving_leaves};
                        for (v, a) in grid.iter().zip(&f.local) {
                            write!(
                                w,
                                "{},{},{},{},{},{},{},{},{},{},{},{}",
                                f.time,
                                v.root,
                                v.level,
                                v.lo[0],
                                v.lo[1],
                                v.lo[2],
                                v.hi[0],
                                v.hi[1],
                                v.hi[2],
                                a.t,
                                a.rh,
                                a.water
                            )?;
                            if dual {
                                if view::has_dual(&result.project, v.root) {
                                    write!(w, ",{},{}", a.water - a.bound, a.bound)?;
                                } else {
                                    write!(w, ",,")?;
                                }
                            }
                            writeln!(w)?;
                        }
                        w.flush()
                    };
                    self.status =
                        save().map_or_else(|e| e.to_string(), |_| "Rechenzellen exportiert".into());
                }
            }
            if ui.button("Zelle als CSV").clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .set_file_name("Messzelle.csv")
                    .save_file()
                {
                    self.status = result
                        .point_csv(&p, self.cell)
                        .map_or_else(|e| e.to_string(), |_| "Messzelle exportiert".into());
                }
            }
            if ui.button("Ergebnis JSON").clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .set_file_name("Hygro3D-Ergebnis.json")
                    .save_file()
                {
                    self.status = (|| -> Result<()> {
                        serde_json::to_writer(std::fs::File::create(p)?, result)?;
                        Ok(())
                    })()
                    .map_or_else(|e| e.to_string(), |_| "Ergebnis exportiert".into());
                }
            }
        });
        ui.label(format!(
            "{} Stunden · Schlagregen {:.2} kg · Aufnahme {:.2} kg · Bilanz Δ {:.2e} kg",
            result.weather_hours,
            result.boundary_totals.rain_incident,
            result.boundary_totals.rain_in,
            result.water_balance_kg
        ));
        ui.label(format!(
            "Ablauf {:.5} kg · Filmänderung {:+.5} kg · Energierest {:.2e} J",
            result.boundary_totals.runoff,result.boundary_totals.film_change,result.heat_balance_j
        ));
        if let Some(w)=&result.warmup{
            ui.small(format!("Vorlauf ab {} · {} h · Speicher zum Auswertungsbeginn {:.4} kg im Bauteil und {:.4} kg im Film",
                crate::time_window::label(w.from),w.hours,w.final_water_kg,w.final_film_kg))
                .on_hover_text(format!("Vorheriger Schlagregen {:.4} kg · Wasserrest {:.2e} kg · Energierest {:.2e} J · {} Schritte",
                    w.balance.rain_incident,w.mass_error_kg+w.film_error_kg,w.energy_error_j,w.accepted_steps));
        }
        let s=&result.iterations;
        if let Some(c)=s.controller {
            ui.small(format!("Angenommen {:.3} bis {:.3} s · {} Schrittpaare wegen Zeitfehler verworfen · max. {:.1} % der lokalen Grenze",
                c.min_accepted_dt_s,c.max_accepted_dt_s,c.rejected_accuracy,100.*c.max_accepted_fraction))
                .on_hover_text(format!("Maximaler lokaler Unterschied bei Temperatur {:.4} K, Wasser {:.5} kg/m³ und Film {:.6} kg/m². {}",
                    c.peak_temperature_k,c.peak_water_kg_m3,c.peak_film_kg_m2,
                    if result.project.time_control.is_some(){format!("Relative Feuchte {:.4} Prozentpunkte.",c.peak_humidity_pp)}else{String::new()}));
        }
        if result.project.rain_time.is_some() {
            ui.small(format!("Regen über dem Grenzwert · {} h, engeres Zeitraster mit Nachlauf · {} h",s.rain_triggered_hours,s.rain_limited_hours));
        }
        if s.air_corrections+s.air_linear_fallbacks>0 {
            ui.small(format!("Luftbewegung · {} gekoppelte Korrekturen · {} vereinfachte Suchrichtungen",
                s.air_corrections,s.air_linear_fallbacks+s.air_search_fallbacks))
                .on_hover_text(format!("{} Matrixprodukte in {} GMRES-Zyklen. Größtes nachgerechnetes Residuum der gekoppelten Korrekturen {:.3} % der linearen Grenze. Die nichtlineare Bilanzprüfung bleibt aktiv.",
                    s.air_krylov_products,s.air_krylov_cycles,100.*s.air_max_residual_over_tolerance));
        }
        if result.project.sdirk2 {
            let count=s.sdirk_fallback_film+s.sdirk_fallback_bounds+s.sdirk_fallback_nonlinear;
            ui.small(format!("SDIRK2 · {} Schritte · {} Intervalle mit Euler-Ersatzschritten",s.sdirk_steps,count))
                .on_hover_text(format!("{} wegen Filmgrenzen, {} wegen Speichergrenzen oder Flüssigwasserdruck, {} wegen Iterationsfehlern. {} zusätzliche Iterationen zur Einhaltung der Bilanzgrenze.",
                 s.sdirk_fallback_film,s.sdirk_fallback_bounds,s.sdirk_fallback_nonlinear,s.sdirk_additional_iterations));
        }
        if s.rain_profiled_hours>0{
            ui.small(format!("Regenverteilung · {} Stunden mit {} zusätzlichen Intervallgrenzen",s.rain_profiled_hours,s.rain_breakpoints));
        }
        if s.hydraulic_trials>0 {
            ui.small(format!("Über die Flüssigleitfähigkeit korrigiert · {} von {} Suchschritten",s.hydraulic_updates,s.hydraulic_trials));
        }
        if s.attempts>0 {
            ui.small(format!("{} Schritte   ·   {} nicht konvergierte Versuche   ·   kürzester konvergierter Schritt {:.3} s",
                result.accepted_steps,s.nonlinear_failures,s.converged_min_dt_s.unwrap_or_default()))
                .on_hover_text(format!("{} Matrixaufbauten, {} Übernahmen aus dem vorigen Schritt, {} Rückfälle auf eine neue Matrix. Größtes skaliertes Residuum der konvergierten Versuche {:.2e}.",
                   s.matrix_builds,s.reused_steps,s.fallback_to_newton,s.worst_converged_residual));
            let a=s.transport_linear;
            if a.checks>0 {
                ui.small(format!("Transport · {} lineare Prüfungen · {} Neustarts · höchstens {:.2} % der Toleranz",
                    a.checks,a.restarts,100.*a.worst_ratio))
                    .on_hover_text(format!("{} Matrixprodukte, {} verworfene Korrekturen bei der Nachprüfung, {} GMRES-Versuche. Angezeigt wird der größte direkt berechnete relative Anteil an der Toleranz für akzeptierte lineare Lösungen, einschließlich später verworfener Zeitschritte.",a.products,a.drift,a.gmres));
            }
        }
        if result.iterations.air_relaxed>0{
            let s=&result.iterations;
            ui.small(format!("Luft · {} variable Korrekturen · maximal {:.2e} · {} strengere Wiederholungen",
                s.air_relaxed,s.air_largest_forcing,s.air_strict_retries));
        }
        if let Some(coverage)=&result.radiation_coverage{
            ui.small(format!("Luftspalt · {} Flächenpaare auf {:.5} m²",coverage.pairs,coverage.paired_m2));
            if coverage.unmatched_m2>1e-10{
                ui.colored_label(Color32::from_rgb(151,82,17),format!("Direkte Strahlung entfällt auf {:.5} m² ohne Gegenfläche.",coverage.unmatched_m2));
            }
        }
        inspection::traces(ui,result,self.frame,&mut self.status);
        if result.curve_overshoot_kg_m3 > 0.01 {
            ui.colored_label(
                Color32::DARK_RED,
                format!(
                    "Materialkurve um {:.3} kg/m³ überschritten.",
                    result.curve_overshoot_kg_m3
                ),
            );
        }
        let field = if self.field == FieldView::Material {
            FieldView::Humidity
        } else {
            self.field
        };
        if field.split() && !view::has_dual(&self.p, self.cell) {
            ui.small("Für die Zeitreihe eine Zelle mit getrennten Wasserspeichern auswählen.");
        } else if let Some(i)=self.marker.filter(|&i| i<self.p.probes.len() && !field.split() && result.readings.len()>1){
            detail_view::trace_plot(ui,result,i,field,self.frame);
        } else {
            view::plot(ui, &result.frames, self.cell, field, self.frame);
        }
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.receive(ctx);
        self.toolbar(ctx);
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(
                    if self.error { Color32::DARK_RED } else { TEAL },
                    &self.status,
                );
                if self.rx.is_some() {
                    ui.add(egui::ProgressBar::new(self.progress).desired_width(135.));
                }
            });
        });
        egui::SidePanel::right("inputs")
            .default_width(345.)
            .min_width(315.)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_enabled_ui(self.rx.is_none(), |ui| match self.tab {
                            0 => self.setup(ui),
                            1 => self.materials(ui),
                            2 => self.boundary(ui),
                            3 => self.climate(ui),
                            4 => self.cad(ui),
                            _ => self.validation(ui),
                        });
                    });
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| self.viewport(ui));
        });
        self.study_window(ctx);
        self.confirmation(ctx);
    }
}
fn num(
    ui: &mut Ui,
    label: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
) -> bool {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(
            egui::DragValue::new(value)
                .range(range)
                .speed(step)
                .max_decimals(12),
        )
        .changed()
    })
    .inner
}
fn count(ui: &mut Ui, label: &str, value: &mut usize) -> bool {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(value).range(1..=120_000))
            .changed()
    })
    .inner
}
fn material_combo(ui: &mut Ui, id: &str, materials: &[Material], selected: &mut usize) {
    let label = |i: usize, m: &Material| {
        let suffix = if m.pore_lock.is_some() {
            " · Porenverschluss"
        } else if m.dual.is_some() {
            " · Zweiporenmodell"
        } else if m.dynamic_tau.is_some() {
            " · Dynamische Retention"
        } else {
            ""
        };
        format!("{} · {}{}", i + 1, m.name, suffix)
    };
    egui::ComboBox::from_id_salt(id)
        .width(260.)
        .selected_text(
            materials
                .get(*selected)
                .map_or_else(|| "Material zuweisen".to_owned(), |m| label(*selected, m)),
        )
        .show_ui(ui, |ui| {
            for (i, m) in materials.iter().enumerate() {
                ui.selectable_value(selected, i, label(i, m));
            }
        });
}
fn air_timing(ui:&mut Ui, mode:&mut crate::project::AirTiming, id:&str)->bool{
    use crate::project::AirTiming::*;
    let text=|m|match m{
        End=>"Messpunkt am Stundenende",
        Mean=>"Stundenmittel · konstant",
        LimitedMean=>"Stundenmittel · linear begrenzt",
    };
    let mut changed=false;
    ui.label("Temperatur und relative Feuchte");
    egui::ComboBox::from_id_salt(id).selected_text(text(*mode)).show_ui(ui,|ui|{
        for m in [End,Mean,LimitedMean]{
            changed|=ui.selectable_value(mode,m,text(m)).changed();
        }
    });
    ui.small(match mode {
        End=>"Die Werte gelten zur angegebenen Uhrzeit. Zwischen zwei Zeitpunkten wird linear interpoliert.",
        Mean=>"Beide Mittelwerte gelten während der gesamten vorangehenden Stunde.",
        LimitedMean=>"Der Verlauf innerhalb der Stunde folgt dem Trend der Nachbarstunden. Der Mittelwert bleibt erhalten. An Spitzen und an Dateirändern bleibt der Wert konstant.",
    });
    changed
}
fn rain_hint(ui:&mut Ui,file:&str){
    if file.is_empty(){return}
    if file.to_ascii_lowercase().contains("wdr-237-"){
        ui.colored_label(Color32::from_rgb(146,69,18),"Fester Schlagregen für eine senkrechte Fassade mit 237° am Lido. Bei anderer Ausrichtung die Ortsklimadatei ohne WDR wählen.");
    } else {
        ui.small("Ist wdr_mm angegeben, gilt der Schlagregen direkt für die Fläche. Allein eine andere Ausrichtung ändert diesen Wert nicht.");
    }
}
fn boundary_form(ui: &mut Ui, b: &mut Boundary) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt("kind")
        .selected_text(b.kind.label())
        .show_ui(ui, |ui| {
            for kind in [Kind::Sealed, Kind::Indoor, Kind::Outdoor, Kind::Fixed] {
                if ui.selectable_label(b.kind == kind, kind.label()).clicked() && b.kind!=kind {
                    *b = Boundary::new(kind);
                    changed = true;
                }
            }
        });
    if b.kind == Kind::Sealed {
        return changed;
    }
    if b.kind == Kind::Outdoor {
        changed |= ui
            .checkbox(&mut b.weather, "Stundenklima anwenden")
            .changed();
        if !b.weather && b.profile_csv.is_empty() && b.rain_panel.is_some(){
            ui.small("Das Fassadenmodell benötigt eine Wetterreihe.");
            if ui.button("Fassadenmodell entfernen").clicked(){b.rain_panel=None;changed=true;}
        }
    }
    if b.kind != Kind::Outdoor || !b.weather {
        changed |= num(ui, "Temperatur · °C", &mut b.t, -90. ..=90., 0.2);
        if b.kind==Kind::Fixed{
            changed|=num(ui,"Wassersäule · mm",&mut b.head_mm,0. ..=10000.,0.1);
            if b.head_mm>0.{
                if b.rh!=100.{b.rh=100.;changed=true;}
                ui.small(format!("Satt bei 100 % · {:.2} Pa Überdruck. Flüssigwasserdruck im Rechenmodell aktivieren.",9.81*b.head_mm));
            }
        }
        if b.kind!=Kind::Fixed||b.head_mm==0. {
            changed |= num(ui, "Relative Feuchte · %", &mut b.rh, 0.01..=100., 0.2);
        }
    }
    if b.kind != Kind::Fixed {
        changed |= num(
            ui,
            "Wärmeübergang α · W/(m² K)",
            &mut b.h,
            0.01..=1000.,
            0.2,
        );
        changed |= num(
            ui,
            "Dampfübergang β · kg/(m² s Pa)",
            &mut b.beta,
            (if b.kind==Kind::Indoor {0.}else{1e-14})..=1e-3,
            1e-9,
        );
    }
    if b.kind != Kind::Fixed {
        changed |= num(
            ui,
            "Emissionsgrad · 0 = aus",
            &mut b.emissivity,
            0. ..=1.,
            0.01,
        );
        if b.kind==Kind::Indoor && b.beta>0.{
            changed|=num(ui,"Beschichtung innen · sd in m",&mut b.coating_sd_m,0. ..=1e6,0.001);
            if b.coating_sd_m>0.{
                ui.small("Dampfdiffusion ohne Wärmewiderstand, Speicher oder Kapillartransport in der Beschichtung. Kondensat läuft sofort ab. Feuchte der Fläche auf der Raumseite.");
            }
        } else if b.kind==Kind::Indoor && b.coating_sd_m>0. {
            ui.small("Für eine Beschichtung mit sd-Wert ist β > 0 erforderlich.");
            if ui.button("Beschichtung entfernen").clicked(){b.coating_sd_m=0.;changed=true;}
        }
        if b.emissivity > 0. {
            changed |= num(
                ui,
                "Strahlungstemperatur minus Luft · K",
                &mut b.radiant_offset,
                -80. ..=80.,
                0.5,
            );
            ui.label("Nur konvektives α verwenden. Ein expliziter langwelliger Verlust aus der Wetterdatei hat Vorrang.");
        }
    }
    if b.kind == Kind::Outdoor && (b.weather || !b.profile_csv.is_empty()) {
        changed |= num(ui, "Azimut ab Nord · °", &mut b.azimuth, 0. ..=360., 1.);
        changed |= num(
            ui,
            "Neigung ab Horizontale · °",
            &mut b.tilt,
            0. ..=180.,
            1.,
        );
        changed |= num(ui, "Exposition", &mut b.exposure, 0. ..=10., 0.01);
        changed |= num(ui, "Deposition", &mut b.deposition, 0. ..=10., 0.01);
        let mut panel=b.rain_panel.is_some();
        if ui.checkbox(&mut panel,"Fassadenposition und Tropfenspektrum · Versuch").changed(){
            b.rain_panel=panel.then(Default::default);
            changed=true;
        }
        if let Some(q)=&mut b.rain_panel{
            ui.small("Nur senkrechte, frei angeströmte Fassaden. Deposition ist hier ein zusätzlicher Faktor. Für das unveränderte Modell Exposition und Deposition auf 1 setzen.");
            if ui.button("Beide Faktoren auf 1 setzen").clicked(){b.exposure=1.;b.deposition=1.;changed=true;}
            changed|=num(ui,"Fassadenbreite · m",&mut q.width_m,0.05..=1000.,0.1);
            changed|=num(ui,"Fassadenhöhe · m",&mut q.height_m,0.05..=1000.,0.1);
            changed|=num(ui,"Bezugspunkt von links · m",&mut q.from_left_m,0. ..=q.width_m,0.01);
            changed|=num(ui,"Über Gelände · m",&mut q.above_ground_m,0. ..=q.height_m,0.01);
            changed|=num(ui,"Höhe der Windmessung · m",&mut q.anemometer_m,0.05..=500.,0.1);
            changed|=num(ui,"Rauigkeitslänge · m",&mut q.roughness_m,0. ..=5.,0.001);
            changed|=ui.checkbox(&mut q.per_face,"Regen an jeder Außenfläche berechnen").changed();
            if q.per_face{
                changed|=ui.checkbox(&mut q.reverse_horizontal,"Seitliche Modellachse umkehren").changed();
                ui.small("Bezugspunkt ist die Mitte des Ausschnitts. Y zeigt nach oben, bei X-Flächen zeigt Z nach rechts, bei Z-Flächen X. In 2D variiert nur die Höhe.");
            }else{
                ui.small("Alle Zellen dieser Randbedingung erhalten den Wert am Bezugspunkt.");
            }
            ui.small("Blick von außen. Rauigkeitslänge 0 für gleichförmigen Wind. Ohne Nachbarbebauung, Dachüberstand oder Turbulenzmodell.");
        }else{
            changed |= ui.checkbox(&mut b.intensity_drf,"Tropfengröße aus Regenintensität").changed();
        }
        ui.small("Vorgegebener Schlagregen in wdr_mm ersetzt die Berechnung aus Wind und Niederschlag.");
        changed |= num(
            ui,
            "Anhaftender Regenanteil",
            &mut b.retained,
            0. ..=1.,
            0.01,
        );
        changed |= num(ui,"Filmspeicher · kg/m²",&mut b.film_capacity,0. ..=10.,0.005);
        changed |= num(ui,"Windzuschlag h · W/(m² K)/(m/s)",&mut b.wind_h,0. ..=50.,0.1);
        changed |= num(ui, "Solare Absorption", &mut b.absorptivity, 0. ..=1., 0.01);
        changed |= num(ui, "Albedo des Bodens", &mut b.albedo, 0. ..=1., 0.01);
        use crate::project::SolarModel::*;
        let label=|m|match m{
            Legacy=>"Isotrop · Stundenmitte (bisher)",
            Isotropic=>"Isotrop · Stundenintegral",
            HayDavies=>"Hay–Davies · Stundenintegral",
            PerezDriesse=>"Perez–Driesse · Stundenintegral",
        };
        egui::ComboBox::from_id_salt("solar_model")
            .selected_text(label(b.solar)).show_ui(ui,|ui|{
            for m in [Legacy,Isotropic,HayDavies,PerezDriesse]{
                changed|=ui.selectable_value(&mut b.solar,m,label(m)).changed();
            }
        });
        ui.small("Stundenintegral für die Direktstrahlung. Freie Sicht zum Himmel. Messwerte in facade_shortwave_wm2 haben Vorrang. ground_shortwave_wm2 ersetzt die Bodenreflexion aus der Albedo.");
    }
    if matches!(b.kind,Kind::Indoor|Kind::Outdoor){
        ui.label("Eigenes Stundenklima dieser Fläche · leeres Feld nutzt Projektvorgabe");
        changed |= ui.text_edit_singleline(&mut b.profile_csv).changed();
        if ui.button("Flächenklima laden …").clicked() && let Some(path)=rfd::FileDialog::new().add_filter("Stundenklima",&["csv"]).pick_file(){
            b.profile_csv=path.display().to_string();
            changed=true;
        }
        if b.kind==Kind::Outdoor && (b.weather || !b.profile_csv.is_empty() || !b.rain_distribution_csv.is_empty()){
            ui.collapsing("Schauer innerhalb einer Stunde",|ui|{
                ui.small("Zusätzliche CSV folgt der stündlichen Fassadenlast. Leere Stunden bleiben gleichmäßig verteilt. Die Stundenmenge bleibt immer erhalten.");
                changed|=ui.text_edit_singleline(&mut b.rain_distribution_csv).changed();
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Verteilung laden …").clicked() && let Some(path)=rfd::FileDialog::new()
                        .add_filter("Anteile am Schlagregen",&["csv"]).pick_file(){
                        b.rain_distribution_csv=path.display().to_string();
                        changed=true;
                    }
                    if !b.rain_distribution_csv.is_empty() && ui.button("Zurücksetzen").clicked(){
                        b.rain_distribution_csv.clear();
                        changed=true;
                    }
                });
                ui.small("Spalten hour_end_utc, from_s, to_s, fraction. Pro Stunde alle Intervalle von 0 bis 3600 s in Reihenfolge angeben. Anteile zusammen 1.");
            });
        }
        if !b.profile_csv.is_empty(){
            changed|=air_timing(ui,&mut b.profile_timing,"clock_profile");
            if b.kind==Kind::Outdoor {rain_hint(ui,&b.profile_csv);}
        }
    }
    changed
}

fn curve_text(c: &[[f64; 2]]) -> String {
    c.iter()
        .map(|[a, b]| format!("{a} {b}"))
        .collect::<Vec<_>>()
        .join("\n")
}
fn parse_curve(text: &str) -> Result<Vec<[f64; 2]>> {
    text.lines()
        .filter(|s| !s.trim().is_empty())
        .map(|line| {
            let values = line
                .split_whitespace()
                .map(|x| x.replace(',', ".").parse::<f64>())
                .collect::<std::result::Result<Vec<_>, _>>()?;
            values
                .try_into()
                .map_err(|_| anyhow::anyhow!("Jede Kennlinienzeile braucht zwei Spalten."))
        })
        .collect()
}
