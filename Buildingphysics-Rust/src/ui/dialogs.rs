use super::{
    building::Pick,
    frame::{App, Dialog, Page},
    style::*,
};
use crate::{engine::hygro, model::*, store, study::*, weather::Weather};
use anyhow::{Context as _, Result, ensure};
use egui::*;
use std::path::{Path, PathBuf};

mod samples;
pub(super) use samples::HousePicker;

fn button(ui: &mut Ui, name: &str, id: &str, ico: &str) -> bool {
    ui.add_space(5.);
    action(ui, id, name, ico, true)
}
fn local_path(s: &str) -> Result<PathBuf> {
    let s = s.trim().trim_matches('"');
    ensure!(
        !s.is_empty() && !s.starts_with(r"\\") && !s.starts_with("//") && !s.contains("://"),
        "Lokaler Pfad / Percorso locale"
    );
    let p = PathBuf::from(s);
    if p.is_relative() {
        Ok(std::env::current_dir()?.join(p))
    } else {
        Ok(p)
    }
}
fn is_project(file: &Path) -> bool {
    file.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("kionovbp"))
}
fn local_projects() -> Vec<PathBuf> {
    let dir = store::local().join("Projekte");
    let mut list = Vec::new();
    if let Ok(files) = dir.read_dir() {
        for f in files.flatten() {
            let path = f.path();
            if is_project(&path) && path.is_file() {
                list.push(path)
            }
        }
    }
    list.sort_by_key(|p| std::cmp::Reverse(p.metadata().ok().and_then(|m| m.modified().ok())));
    list.truncate(30);
    list
}
#[cfg(target_os = "windows")]
fn browse(kind: Dialog, default: &str, l: Lang) -> Option<PathBuf> {
    let f = rfd::FileDialog::new();
    match kind {
        Dialog::Save => f
            .add_filter("KIONOV.buildingphysics", &["kionovbp"])
            .set_file_name(Path::new(default).file_name()?.to_str()?)
            .save_file(),
        Dialog::Export => f
            .set_title(l.t(
                "Zielordner für neuen Unterordner",
                "Cartella di destinazione",
            ))
            .pick_folder()
            .map(|p| p.join(format!("KIONOV-{}", store::unique()))),
        Dialog::Weather | Dialog::Acoustic => f.add_filter("CSV", &["csv"]).pick_file(),
        Dialog::Archive => f.add_filter("Hygro3D", &["json"]).pick_file(),
        _ => f
            .add_filter("KIONOV", &["kionovbp", "kplan", "json"])
            .pick_file(),
    }
}
impl App {
    pub(super) fn receive(&mut self, file: PathBuf) {
        if self.dialog.is_some()
            && !matches!(
                self.dialog,
                Some(Dialog::Import | Dialog::Weather | Dialog::Acoustic | Dialog::Archive)
            )
        {
            return;
        }
        let mode = if matches!(
            self.dialog,
            Some(Dialog::Archive | Dialog::Weather | Dialog::Acoustic)
        ) {
            self.dialog.unwrap()
        } else if file
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("csv"))
        {
            if self.page == Page::Sound {
                Dialog::Acoustic
            } else {
                Dialog::Weather
            }
        } else if file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
            .contains("result")
        {
            Dialog::Archive
        } else {
            Dialog::Import
        };
        self.show(mode);
        self.filename = file.display().to_string();
        if let Err(e) = self.load_local(mode) {
            self.problem = format!("{e:#}")
        }
    }
    fn load_local(&mut self, d: Dialog) -> Result<()> {
        let l = self.lang();
        let file = local_path(&self.filename)?;
        match d {
            Dialog::Import => {
                let mut study = Study::open(&file)?;
                let path = is_project(&file).then_some(file);
                if path.is_none() {
                    study.lang = l
                }
                self.replace(study, path)
            }
            Dialog::Archive => {
                self.archive = Some(hygro::Outcome::open(&file)?);
                self.go(Page::Hygro);
                self.show_archive = true;
                self.frame = usize::MAX;
            }
            Dialog::Acoustic => {
                let bytes = store::read(&file, 1)?;
                let ix = self.study.selected.max(1);
                self.study.project.cases[ix].sound.import_bands(&bytes)?;
                self.choose_case(ix);
                self.dirty = true;
                self.go(Page::Sound);
                self.notice(
                    l.t(
                        "Prüfdaten in Entwurf eingelesen",
                        "Dati di prova importati nella variante",
                    ),
                    false,
                );
            }
            Dialog::Weather => {
                let bytes = store::read(&file, 256)?;
                let label = file
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let w = Weather::from_csv(&label, &bytes)?;
                let len = w.hours.len();
                self.study.project.weather = w;
                self.study.project.weather_site.clear();
                for c in &mut self.study.project.cases {
                    c.moisture.period_start = 0;
                    c.moisture.hours = c.moisture.hours.clamp(1, len);
                    c.moisture.output_hours = c.moisture.output_hours.clamp(1, c.moisture.hours)
                }
                self.hour = 0;
                self.year = 0;
                self.dirty = true;
                self.go(Page::Weather);
                self.notice(
                    l.t(
                        "Wetter eingelesen · Ort bestätigen",
                        "Dati letti · Confermare la località",
                    ),
                    false,
                );
            }
            Dialog::Export => {
                crate::report::export(&self.study, &file, self.language_report)?;
                self.dialog = None;
                self.notice(
                    format!(
                        "{} · {}",
                        l.t("Bericht gespeichert", "Relazione salvata"),
                        file.display()
                    ),
                    false,
                );
            }
            Dialog::Save | Dialog::Confirm => {
                let mut file = file;
                if file.extension().is_none() {
                    file.set_extension("kionovbp");
                }
                ensure!(is_project(&file), ".kionovbp");
                if file.exists() && self.path.as_ref() != Some(&file) && d == Dialog::Save {
                    self.dialog = Some(Dialog::Confirm);
                    self.filename = file.display().to_string();
                    return Ok(());
                }
                self.save(file)?
            }
            _ => {}
        }
        Ok(())
    }
    pub(super) fn dialog_ui(&mut self, ctx: &Context) {
        let Some(dialog) = self.dialog else { return };
        let l = self.lang();
        let width = (ctx.screen_rect().width() - 110.).clamp(320., 520.);
        // Keep the entire back button visible with six examples at 660 × 540.
        let reserve = if dialog == Dialog::ClimateSamples {
            134.
        } else {
            170.
        };
        let h = (ctx.screen_rect().height() - reserve).max(230.);
        let label = match dialog {
            Dialog::Search => l.t("Suche", "Cerca"),
            Dialog::Project => l.t("Projekt öffnen", "Apri progetto"),
            Dialog::ClimateSamples => l.t("KlimaHaus-Beispiele", "Esempi CasaClima"),
            Dialog::New => l.t("Neues Projekt", "Nuovo progetto"),
            Dialog::Edit => {
                if self.add_window.is_some() {
                    l.t("Fenster einsetzen", "Aggiungi finestra")
                } else {
                    l.t("Öffnung ändern", "Modifica apertura")
                }
            }
            Dialog::Import => l.t("Projekt oder Plan laden", "Carica progetto o disegno"),
            Dialog::Acoustic => l.t("Akustikdaten laden", "Carica dati acustici"),
            Dialog::Weather => l.t("Wetterdaten laden", "Carica dati meteo"),
            Dialog::Save => l.t("Projekt speichern", "Salva progetto"),
            Dialog::Archive => l.t("Hygro3D-Ergebnis öffnen", "Apri risultato Hygro3D"),
            Dialog::Export => l.t("Arbeitsbericht ausgeben", "Esporta relazione di lavoro"),
            Dialog::Help => l.t("Quellen und Hilfe", "Fonti e aiuto"),
            Dialog::Replace => l.t("Projekt wechseln", "Cambia progetto"),
            Dialog::Close => l.t("Anwendung schließen", "Chiudi applicazione"),
            Dialog::Confirm => l.t("Datei ersetzen", "Sostituisci file"),
            Dialog::Options => l.t("Projektangaben", "Dati di progetto"),
        };
        let fresh = std::mem::take(&mut self.fresh);
        let frame = egui::Frame::window(&ctx.style())
            .fill(WHITE)
            .inner_margin(24)
            .corner_radius(17);
        let resp = Modal::new(Id::new(("bp-dialog", dialog as usize)))
            .frame(frame)
            .backdrop_color(Color32::from_rgba_unmultiplied(14, 29, 47, 83))
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.set_max_height(h + 64.);
                let (r, _) = ui.allocate_exact_size(vec2(width, 34.), Sense::hover());
                fit(
                    ui.painter(),
                    r.with_max_x(r.right() - 45.),
                    label,
                    title(22.),
                    INK,
                );
                if icon_btn(
                    ui,
                    r.with_min_x(r.right() - 35.),
                    l.t("Schließen", "Chiudi"),
                    "X",
                ) {
                    self.dialog = None
                }
                ui.add_space(10.);
                ScrollArea::vertical()
                    .id_salt(("dialog-scrolling", dialog as usize))
                    .auto_shrink([false, dialog != Dialog::Search])
                    .max_height(h)
                    .show(ui, |ui| {
                        ui.set_width(width - 9.);
                        if let Err(e) = self.dialog_body(ui, dialog, fresh) {
                            self.problem = format!("{e:#}")
                        }
                        if !self.problem.is_empty() {
                            note(ui, &self.problem, true)
                        }
                        ui.add_space(3.);
                    });
            });
        if resp.should_close() && self.dialog == Some(dialog) {
            self.dialog = None
        }
        if dialog == Dialog::ClimateSamples && self.dialog != Some(dialog) {
            self.house_picker = Default::default();
        }
        if self.dialog.is_none() {
            self.problem.clear();
            self.pending = None;
            if dialog == Dialog::Edit {
                if let Some(i) = self.before_edit.take() {
                    self.choose_case(i);
                }
            }
            if let Some(id) = self.return_focus.take() {
                ctx.memory_mut(|m| m.request_focus(id));
            }
        }
    }
    fn dialog_body(&mut self, ui: &mut Ui, d: Dialog, fresh: bool) -> Result<()> {
        let l = self.lang();
        match d {
            Dialog::Search => {
                let resp = ui.add(
                    TextEdit::singleline(&mut self.query)
                        .desired_width(f32::INFINITY)
                        .margin(vec2(12., 9.))
                        .hint_text(l.t(
                            "Bereich, Raum, Bauteil oder Projekt",
                            "Sezione, locale, elemento o progetto",
                        )),
                );
                if fresh {
                    resp.request_focus()
                }
                let q = self.query.to_lowercase();
                let q = q.trim();
                let mut found = false;
                let enter = ui.input(|i| i.key_pressed(Key::Enter));
                let down = ui.input(|i| i.key_pressed(Key::ArrowDown));
                let up = ui.input(|i| i.key_pressed(Key::ArrowUp));
                if resp.changed() {
                    self.choice = 0;
                }
                let count = self.search_count.max(1);
                if down {
                    self.choice = (self.choice + 1) % count;
                }
                if up {
                    self.choice = (self.choice + count - 1) % count;
                }
                let selected = self.choice;
                let mut index = 0;
                let mut accept =
                    |ui: &mut Ui, key: &str, ico: &str, label: &str, found: &mut bool| -> bool {
                        let active = selected == index;
                        index += 1;
                        *found = true;
                        let top = ui.cursor().min;
                        let rect = Rect::from_min_size(top, vec2(ui.available_width(), 31.));
                        if active {
                            ui.painter().rect_filled(rect, 7, MINT);
                            edge(ui.painter(), rect, 7, PET);
                            if up || down || resp.changed() {
                                ui.scroll_to_rect(rect, None);
                            }
                        }
                        row(ui, key, ico, label) || (active && enter)
                    };
                for p in Page::ALL {
                    if (p.name(Lang::De).to_lowercase().contains(q)
                        || p.name(Lang::It).to_lowercase().contains(q))
                        && accept(ui, &format!("page{p:?}"), p.icon(), p.name(l), &mut found)
                    {
                        self.go(p);
                        return Ok(());
                    }
                }
                if ("bauteilbibliothek aufbau dächer decken fenster türen schichten".contains(q)
                    || "libreria elementi stratigrafia coperture solai finestre porte".contains(q))
                    && accept(
                        ui,
                        "library-search",
                        "book",
                        l.t("Bauteilbibliothek", "Libreria elementi"),
                        &mut found,
                    )
                {
                    self.dialog = None;
                    self.open_components(None);
                    return Ok(());
                }
                if !q.is_empty() && !self.study.case().parts.is_empty() {
                    let c = self.study.case();
                    for t in c.model.inventory().0.values() {
                        let Some(e) = c.parts.get(&t.key) else {
                            continue;
                        };
                        let name = if matches!(
                            t.kind,
                            crate::library::components::Kind::Slab
                                | crate::library::components::Kind::Roof
                                | crate::library::components::Kind::Floor
                        ) {
                            t.kind.name(l == Lang::It).to_owned()
                        } else {
                            t.display_id()
                        };
                        let label = format!("{} · {} · {}", name, e.part.code(), t.label);
                        if (label.to_lowercase().contains(q)
                            || t.key.to_lowercase().contains(q)
                            || e.part.key().to_lowercase().contains(q)
                            || e.part.name.to_lowercase().contains(q))
                            && accept(
                                ui,
                                &format!("assembly{}", t.key),
                                "Layers",
                                &label,
                                &mut found,
                            )
                        {
                            self.dialog = None;
                            self.open_components(Some(&t.key));
                            return Ok(());
                        }
                    }
                }
                for (i, &subj) in SUBJECTS.iter().enumerate().skip(7) {
                    if (subj.0.to_lowercase().contains(q) || subj.1.to_lowercase().contains(q))
                        && accept(ui, &format!("subj{i}"), "sound", l.pair(subj), &mut found)
                    {
                        self.open_subject(i);
                        return Ok(());
                    }
                }
                let m = &self.study.case().model;
                let mut pick = None;
                for (i, z) in m.zones.iter().enumerate() {
                    let label = format!("{} · {}", z.name, z.id);
                    if label.to_lowercase().contains(q)
                        && accept(ui, &format!("room{i}"), "room", &label, &mut found)
                    {
                        pick = Some(Pick::Room(i));
                        break;
                    }
                }
                if pick.is_none() {
                    for (f, o) in m.openings() {
                        let label = format!(
                            "{}-{:02}   ·   W-{:02}   ·   {}",
                            if o.window() { "F" } else { l.t("T", "P") },
                            o.id,
                            f.wall,
                            m.zones[f.from].name
                        );
                        if label.to_lowercase().contains(q)
                            && accept(
                                ui,
                                &format!("opening{}-{}", o.id, f.from),
                                "Layers",
                                &label,
                                &mut found,
                            )
                        {
                            pick = Some(Pick::Opening(o.id));
                            break;
                        }
                    }
                }
                if let Some(pick) = pick {
                    self.view.choose(&mut self.study, pick);
                    self.view.tab = if matches!(pick, Pick::Room(_)) { 2 } else { 0 };
                    self.go(Page::Model);
                    return Ok(());
                }
                for path in local_projects() {
                    let label = path.file_stem().unwrap_or_default().to_string_lossy();
                    if label.to_lowercase().contains(q)
                        && accept(ui, &path.to_string_lossy(), "Folder", &label, &mut found)
                    {
                        self.filename = path.display().to_string();
                        self.load_local(Dialog::Import)?;
                        return Ok(());
                    }
                }
                self.search_count = index;
                if !found {
                    text(
                        ui,
                        l.t(
                            "Kein Treffer. Suchbegriff kürzen oder F-21 eingeben.",
                            "Nessun risultato. Abbrevia la ricerca o digita F-21.",
                        ),
                    )
                }
            }
            Dialog::ClimateSamples => self.house_examples(ui, fresh)?,
            Dialog::Project => {
                if action(
                    ui,
                    "open-project",
                    l.t(
                        "Projektdatei oder Planexport wählen",
                        "Scegli file di progetto o disegno",
                    ),
                    "Folder",
                    true,
                ) {
                    self.show(Dialog::Import)
                }
                if row(
                    ui,
                    "new-project",
                    "Plus",
                    l.t("Neues Projekt oder Bauteil", "Nuovo progetto o elemento"),
                ) {
                    self.show(Dialog::New)
                }
                if row(
                    ui,
                    "open-kh-examples",
                    Page::Climate.icon(),
                    l.t("KlimaHaus-Beispiele", "Esempi CasaClima"),
                ) {
                    self.show(Dialog::ClimateSamples)
                }
                if row(
                    ui,
                    "open-hof",
                    "cube",
                    l.t(
                        "Haus am Hof · Beispiel öffnen",
                        "Haus am Hof · Apri esempio",
                    ),
                ) {
                    let mut s = Study::sample();
                    s.lang = l;
                    s.preset()?;
                    self.replace(s, None)
                }
                if row(
                    ui,
                    "rename",
                    "Pencil",
                    l.t("Projektnamen ändern", "Rinomina progetto"),
                ) {
                    self.newname = self.study.project.name.clone();
                    self.show(Dialog::Options)
                }
                let files = local_projects();
                if !files.is_empty() {
                    heading(ui, l.t("Lokale Projekte", "Progetti locali"))
                }
                for path in files {
                    let name = path.file_stem().unwrap_or_default().to_string_lossy();
                    if row(ui, &path.to_string_lossy(), "FileText", &name) {
                        self.filename = path.display().to_string();
                        self.load_local(Dialog::Import)?;
                        break;
                    }
                }
                ui.separator();
                text(ui,l.t("Dateien lassen sich auch direkt auf das Anwendungsfenster ziehen. Der importierte Plan bleibt unverändert.","È anche possibile trascinare i file nella finestra. Il disegno importato rimane invariato."));
            }
            Dialog::New => {
                let mut selection = self.individual as usize;
                chip(
                    ui,
                    &[
                        l.t("Gebäude", "Edificio"),
                        l.t("Einzelbauteil", "Elemento singolo"),
                    ],
                    &mut selection,
                    "type",
                );
                self.individual = selection == 1;
                field(ui, l.t("Projektname", "Nome progetto"), &mut self.newname);
                chip(ui, &COUNTRIES, &mut self.country, "site");
                if !self.individual {
                    for (i, name) in [
                        l.t("Breite", "Larghezza"),
                        l.t("Tiefe", "Profondità"),
                        l.t("Höhe", "Altezza"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        val(ui, name, &mut self.dims[i], 1., 100., 0.05, "m");
                    }
                    uint(
                        ui,
                        l.t("Räume nebeneinander", "Locali affiancati"),
                        &mut self.grid[0],
                        1,
                        16,
                        "",
                    );
                    uint(ui, l.t("Geschosse", "Piani"), &mut self.grid[1], 1, 24, "");
                    let [columns, floors] = self.grid;
                    pair(
                        ui,
                        l.t("Zonen · Fläche", "Zone · area"),
                        format!(
                            "{} · {} m²",
                            columns * floors,
                            l.num(self.dims[0] * self.dims[1] * (columns * floors) as f64, 1)
                        ),
                    );
                    text(ui,l.t("Maße je Raum. Jede Zone erhält ein Fenster. Für freie Grundrisse einen Analyseexport aus KIONOV.plan öffnen.","Dimensioni per locale. Ogni zona ha una finestra. Per piante libere aprire un’esportazione di analisi da KIONOV.plan."));
                } else {
                    text(ui,l.t("Freier Schichtaufbau mit 1 m² Bezugsfläche. Gebäude- und Raumwerte bleiben ausgeschlossen.","Stratigrafia libera con superficie di riferimento di 1 m². I risultati dell’edificio e del locale sono esclusi."))
                }
                if button(ui, l.t("Projekt anlegen", "Crea progetto"), "new", "Plus")
                    || (!ui.ctx().wants_keyboard_input() && ui.input(|i| i.key_pressed(Key::Enter)))
                {
                    ensure!(!self.newname.trim().is_empty(), "Projektname / Nome");
                    let [w, b, h] = self.dims;
                    let mut project = if self.individual {
                        Project::new_detail(self.newname.trim())?
                    } else {
                        Project::new_block(
                            self.newname.trim(),
                            w,
                            b,
                            h,
                            self.grid[0],
                            self.grid[1],
                        )?
                    };
                    project.site = Site::preset(COUNTRIES[self.country]);
                    let mut s = Study::new(project);
                    s.lang = l;
                    s.selected = 1;
                    self.replace(s, None);
                }
            }
            Dialog::Options => {
                field(ui, l.t("Projektname", "Nome progetto"), &mut self.newname);
                if button(ui, l.t("Übernehmen", "Applica"), "rename", "Check") {
                    ensure!(!self.newname.trim().is_empty(), "Projektname / Nome");
                    self.study.project.name = self.newname.trim().into();
                    self.dirty = true;
                    self.dialog = None
                }
            }
            Dialog::Edit => {
                let c = &mut self.study.project.cases[self.study.selected];
                let (id, f, is_window, old_area) = if let Some((ix, id)) = self.add_window {
                    (
                        id,
                        c.model.faces.get(ix).context("Wand / parete")?,
                        true,
                        0.,
                    )
                } else {
                    let id = self.study.opening.context("ID")?;
                    let (f, o) = c.model.opening(id).context("Öffnung / Apertura")?;
                    (id, f, o.window(), o.area)
                };
                tag(
                    ui,
                    &format!(
                        "{} {} · W-{:02} · {}-{:02}",
                        l.t("Entwurf", "Proposta"),
                        c.name,
                        f.wall,
                        if is_window { "F" } else { l.t("T", "P") },
                        id
                    ),
                );
                val(
                    ui,
                    l.t("Breite", "Larghezza"),
                    &mut self.edit[0],
                    50.,
                    100000.,
                    1.,
                    "mm",
                );
                val(
                    ui,
                    l.t("Brüstung", "Davanzale"),
                    &mut self.edit[1],
                    0.,
                    100000.,
                    1.,
                    "mm",
                );
                val(
                    ui,
                    l.t("Höhe", "Altezza"),
                    &mut self.edit[3],
                    50.,
                    100000.,
                    1.,
                    "mm",
                );
                val(
                    ui,
                    l.t(
                        "Abstand ab Abschnittsanfang",
                        "Distanza dall’inizio del tratto",
                    ),
                    &mut self.edit[4],
                    0.,
                    1000000.,
                    1.,
                    "mm",
                );
                let a = f.start();
                text(
                    ui,
                    &format!(
                        "{}   ({}, {}) m    ·    {}   {} m",
                        l.t("Anfang", "Inizio"),
                        l.num(a.x, 2),
                        l.num(a.y, 2),
                        l.t("Länge", "Lunghezza"),
                        l.num(f.length(), 2)
                    ),
                );
                let assigned = c.parts.get(&crate::library::components::window(id));
                if let Some(e) = assigned {
                    let w = e.part.window.as_ref().context("Fenster / Finestra")?;
                    let u = w
                        .pane(self.edit[0] / 1000., self.edit[3] / 1000.)
                        .map(|p| super::pages::n(l, p.uw, 3, "W/(m²K)"))
                        .unwrap_or_else(|e| e);
                    pair(ui, &format!("{} · Uw", e.part.id), u);
                } else if is_window {
                    val(
                        ui,
                        l.t("Uw · freie Fenster", "Uw · finestre non assegnate"),
                        &mut self.edit[2],
                        0.01,
                        20.,
                        0.01,
                        "W/(m²K)",
                    );
                }
                if !is_window {
                    pair(ui, "Ud", super::pages::n(l, c.door_u(id), 3, "W/(m²K)"));
                }
                let area = self.edit[0] * self.edit[3] / 1e6;
                pair(
                    ui,
                    l.t("Neue Fläche", "Nuova area"),
                    format!("{} m²", l.num(area, 2)),
                );
                if f.outside() {
                    pair(
                        ui,
                        l.t("Verbleibende Wand", "Parete residua"),
                        format!(
                            "{} m²",
                            l.num(c.model.wall_stats(f.wall).1 + old_area - area, 2)
                        ),
                    )
                }
                note(ui,l.t("Die Referenz A bleibt erhalten. Betroffene Läufe müssen nach der Änderung neu berechnet werden.","Il riferimento A rimane invariato. Dopo la modifica occorre ripetere i calcoli interessati."),false);
                if button(
                    ui,
                    l.t("Änderung übernehmen", "Applica modifica"),
                    "apply",
                    "Check",
                ) {
                    ensure!(self.study.selected != 0, "A");
                    let g = OpeningSize {
                        offset: self.edit[4] / 1000.,
                        width: self.edit[0] / 1000.,
                        height: self.edit[3] / 1000.,
                        sill: self.edit[1] / 1000.,
                    };
                    if let Some(e) = assigned {
                        e.part
                            .window
                            .as_ref()
                            .context("Fenster / Finestra")?
                            .pane(g.width, g.height)
                            .map_err(anyhow::Error::msg)?;
                    }
                    if let Some((index, _)) = self.add_window {
                        c.model.new_window(index, id, g)?
                    } else {
                        c.model.change_opening(id, g)?
                    }
                    if is_window && assigned.is_none() {
                        c.fabric.uw = self.edit[2]
                    }
                    self.view.choose(&mut self.study, Pick::Opening(id));
                    self.dirty = true;
                    self.before_edit = None;
                    self.dialog = None;
                    self.add_window = None;
                }
            }

            Dialog::Import
            | Dialog::Weather
            | Dialog::Acoustic
            | Dialog::Save
            | Dialog::Archive
            | Dialog::Export
            | Dialog::Confirm => {
                let (tip,label)=match d{
     Dialog::Import=>(l.t("Verknüpft .kplan automatisch. Unterstützt .kionovbp, KIONOV.plan Studie 1 und die bisherigen Pilotdateien als JSON. Importierte Dateien bleiben unverändert.","Collegamento automatico con .kplan. Sono supportati .kionovbp, KIONOV.plan Studie 1 e i file pilota JSON. I dati originali restano invariati."),l.t("Öffnen","Apri")),
     Dialog::Acoustic=>(l.t("Prüfdaten-Akustik.csv als Vorlage nutzen. Vollständige Oktavbänder von 63 bis 4000 Hz mit gemeinsamer Quelle. Leere Messreihen sperren den jeweiligen Weg. Vorhandene Bandwerte und Verbesserungsmaße im Entwurf werden ersetzt.","Usare il modello Prüfdaten-Akustik.csv. Inserire le ottave da 63 a 4000 Hz con fonte comune. Le serie vuote escludono il percorso corrispondente. I dati e le correzioni della variante saranno sostituiti."),l.t("In Entwurf übernehmen","Applica alla variante")),
     Dialog::Weather=>(l.t("CSV mit stündlichen Daten in UTC. Pflichtfelder sind Zeit, Temperatur, relative Feuchte, Niederschlag, Windgeschwindigkeit und Windrichtung.","CSV con dati orari UTC. Sono richiesti ora, temperatura, umidità relativa, precipitazioni, velocità e direzione del vento."),l.t("Wetter übernehmen","Carica meteo")),
     Dialog::Archive=>(l.t("Lokales Hygro3D-Ergebnis als JSON auf einem festen Raster. Das Archiv bleibt vom Projekt getrennt.","Risultato locale Hygro3D in JSON su griglia fissa. L’archivio rimane separato dal progetto."),l.t("Ergebnis öffnen","Apri risultato")),
     Dialog::Export=>(l.t("Neuer lokaler Ordner für PDF, CSV und JSON. Die Dateien enthalten auch die Projektdaten und verwendeten Quellen.","Nuova cartella locale per PDF, CSV e JSON. I file includono i dati del progetto e le fonti utilizzate."),l.t("Dateien schreiben","Scrivi file")),
     Dialog::Confirm=>(l.t("Die gewählte Projektdatei ist bereits vorhanden. Ersetzen überschreibt ihren bisherigen Inhalt.","Il file selezionato esiste già. La sostituzione sovrascrive i contenuti precedenti."),l.t("Projektdatei ersetzen","Sostituisci file")),
     _=>(l.t("Projekt, Wetterreihe, Varianten und Ergebnisse in einer lokalen .kionovbp-Datei speichern.","Salvare progetto, serie meteo, varianti e risultati in un file locale .kionovbp."),l.t("Speichern","Salva")),
    };
                if d == Dialog::Confirm {
                    note(ui, tip, true);
                    text(ui, &self.filename)
                } else {
                    text(ui, tip);
                    let input = ui.add(
                        TextEdit::singleline(&mut self.filename)
                            .desired_width(f32::INFINITY)
                            .margin(vec2(9., 8.))
                            .hint_text(l.t("Lokaler Pfad", "Percorso locale")),
                    );
                    if fresh {
                        input.request_focus()
                    }
                    #[cfg(target_os = "windows")]
                    if action(
                        ui,
                        "browse",
                        l.t("Durchsuchen …", "Sfoglia …"),
                        "Folder",
                        false,
                    ) {
                        if let Some(file) = browse(d, &self.filename, l) {
                            self.filename = file.display().to_string()
                        }
                    }
                    #[cfg(not(target_os = "windows"))]
                    text(
                        ui,
                        l.t(
                            "Lokalen Pfad eingeben oder Datei aus dem Dateimanager hereinziehen.",
                            "Inserire il percorso locale o trascinare il file dal gestore file.",
                        ),
                    );
                }
                if button(
                    ui,
                    label,
                    "accept",
                    if d == Dialog::Export || d == Dialog::Save {
                        "Download"
                    } else {
                        "Check"
                    },
                ) || d != Dialog::Confirm && ui.input(|i| i.key_pressed(Key::Enter))
                {
                    self.load_local(d)?
                }
            }
            Dialog::Replace | Dialog::Close => {
                if self.job.is_some() {
                    note(
                        ui,
                        l.t(
                            "Ein Rechenlauf ist aktiv. Beim Schließen wird er abgebrochen.",
                            "È in corso un calcolo. Chiudendo verrà interrotto.",
                        ),
                        true,
                    )
                }
                if self.dirty {
                    note(
                        ui,
                        l.t(
                            "Es gibt ungespeicherte Änderungen.",
                            "Ci sono modifiche non salvate.",
                        ),
                        true,
                    );
                    if action(
                        ui,
                        "save-first",
                        l.t("Zurück zum Speichern", "Torna al salvataggio"),
                        "Download",
                        true,
                    ) {
                        self.show(Dialog::Save);
                        return Ok(());
                    }
                }
                if action(
                    ui,
                    "discard",
                    if d == Dialog::Close {
                        l.t("Ohne Speichern schließen", "Chiudi senza salvare")
                    } else {
                        l.t("Änderungen verwerfen und öffnen", "Scarta modifiche e apri")
                    },
                    "ArrowRight",
                    false,
                ) {
                    if d == Dialog::Close {
                        if let Some(job) = &self.job {
                            job.cancel.stop()
                        }
                        self.close = true;
                        self.dialog = None;
                        ui.ctx().send_viewport_cmd(ViewportCommand::Close)
                    } else if let Some((study, path, page)) = self.pending.take() {
                        self.dirty = false;
                        self.replace_into(study, path, page)
                    }
                }
                if action(ui, "stay", l.t("Abbrechen", "Annulla"), "X", false) {
                    self.dialog = None;
                    self.pending = None
                }
            }
            Dialog::Help => {
                tag(ui, &format!("KIONOV.buildingphysics · {RELEASE}"));
                let mut reduce = ui.ctx().style().animation_time == 0.;
                if ui
                    .checkbox(&mut reduce, l.t("Bewegung reduzieren", "Riduci movimento"))
                    .changed()
                {
                    ui.ctx()
                        .style_mut(|s| s.animation_time = if reduce { 0. } else { 0.14 })
                }
                text(ui,l.t("A ist der eingefrorene Ausgangsstand. In B ändern Sie Bauteile, Material- und Nutzungswerte. Weitere Varianten lassen sich aus jedem Stand erzeugen.","A è il riferimento iniziale. Nella variante B si modificano elementi, materiali e profili d’uso. Ogni variante può essere duplicata."));
                for (cmd, action) in [
                    ("Ctrl K", l.t("Suche", "Cerca")),
                    ("Ctrl N", l.t("Projekt anlegen", "Crea progetto")),
                    ("Ctrl O", l.t("Öffnen", "Apri")),
                    ("Ctrl S", l.t("Speichern", "Salva")),
                    ("Esc", l.t("Zurück", "Indietro")),
                ] {
                    pair(ui, cmd, action)
                }
                ui.collapsing(
                    l.t("Lokale Pfade und Datenquellen", "Percorsi locali e fonti"),
                    |ui| {
                        text(ui, &store::local().display().to_string());
                        let solver = hygro::Solver::local();
                        text(ui, solver.label(l == Lang::It));
                        text(ui, &solver.path.display().to_string());
                        text(ui, &format!("SHA-256 · {}", solver.digest));
                        if !self.study.project.source.is_empty() {
                            text(ui, &format!("Plan · {}", self.study.project.source))
                        }
                        text(
                            ui,
                            &format!(
                                "{} · {}",
                                self.study.project.weather.source,
                                self.study.project.weather.digest
                            ),
                        );
                    },
                );
                heading(ui, l.t("Lizenz und Quellcode", "Licenza e codice sorgente"));
                text(
                    ui,
                    &format!("© 2026 KIONOV · {}", env!("CARGO_PKG_LICENSE")),
                );
                text(
                    ui,
                    l.t(
                        "Weitergabe gemäß LICENSE. Ohne Gewähr. Im Download finden Sie den Verweis auf den Quellcode in SOURCE.txt.",
                        "Distribuzione secondo LICENSE. Senza garanzia. Il file SOURCE.txt nel pacchetto contiene il link al codice sorgente.",
                    ),
                );
                note(ui,l.t("Die interne Berechnung, die Hygro3D-Anbindung und die drei Länderpakete sind noch nicht fachlich freigegeben. Grenzen und Referenztests stehen in der lokalen Dokumentation.","I calcoli interni, l’integrazione di Hygro3D e i tre pacchetti nazionali non sono approvati. Limiti e test sono riportati nella documentazione locale."),true);
                if action(
                    ui,
                    "help-review",
                    l.t("Prüfstand öffnen", "Apri controlli"),
                    "ClipboardList",
                    false,
                ) {
                    self.go(Page::Review)
                }
            }
        }
        Ok(())
    }
}
