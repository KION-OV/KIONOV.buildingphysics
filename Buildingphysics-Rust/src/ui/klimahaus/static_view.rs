use super::{App, Command, PathBuf, Year, store};
use crate::{
    klimahaus::static137::{self as kh, Input, OBJECT, Run, Settings, Template},
    model::Lang,
    ui::{
        pages::{empty, n, opt, summary, table},
        style::*,
    },
};
use egui::{ComboBox, Rect, ScrollArea, Ui};
use std::{sync::Arc, thread::JoinHandle};
mod annual;
mod application;
mod atria;
mod cladding;
mod compare;
mod environment;
mod guide;
mod handover;
use kh::services;
mod district;
mod dormers;
mod economics;
mod formulas;
mod inputs;
mod materials;
mod neighbours;
mod overview;
mod pending;
mod production;
mod products;
mod renewables;
mod review;
mod rooms;
mod shafts;
mod solar;
mod stock;
mod workbook;
pub(super) use review::Attachment;

pub(super) type Job<T> = JoinHandle<Result<T, String>>;
pub(super) fn work<T: Send + 'static>(
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Result<Job<T>, String> {
    std::thread::Builder::new()
        .name("klimahaus-137".into())
        .stack_size(96 * 1024 * 1024)
        .spawn(move || f().map_err(|e| format!("{e:#}")))
        .map_err(|e| e.to_string())
}
pub(super) fn poll<T>(ui: &Ui, job: &mut Option<Job<T>>) -> Option<Result<T, String>> {
    if !job.as_ref()?.is_finished() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
        return None;
    }
    Some(
        job.take()?
            .join()
            .unwrap_or_else(|_| Err("Rechenfehler / Errore di calcolo".into())),
    )
}

struct Export {
    project: String,
    dir: PathBuf,
    manifest: Option<String>,
}

#[derive(Default)]
pub(super) struct State {
    #[cfg(not(windows))]
    template_text: String,
    book: Option<Arc<Template>>,
    path: Option<PathBuf>,
    job: Option<Job<Answer>>,
    stamp: String,
    error: Option<String>,
    ready: Option<Arc<Run>>,
    project_hash: String,
    pub(super) page: usize,
    guide: guide::Guide,
    atria: atria::Editor,
    neighbours: neighbours::Editor,
    dormers: dormers::Editor,
    stock: stock::Editor,
    application: application::Editor,
    district: district::Editor,
    renewables: renewables::Editor,
    solar: solar::Editor,
    production: production::View,
    economics: economics::View,
    materials: materials::View,
    claims: products::Editor,
    layers: cladding::Editor,
    editor: inputs::Editor,
    products: environment::Products,
    rules: review::Drafts,
    checks: compare::Verify,
    overview: overview::Overview,
    handover: handover::Handover,
    workbook: workbook::View,
    files: handover::ReturnFiles,
    exporting: Option<Job<Export>>,
    checking_index: Option<Job<PathBuf>>,
    reveal_export: bool,
    #[cfg(test)]
    opened_index: Option<PathBuf>,
    omit_references: bool,
    last: Option<Export>,
    export_error: Option<String>,
}
struct Answer {
    stamp: String,
    project_hash: String,
    book: Arc<Template>,
    run: Result<Run, String>,
}
impl State {
    pub(super) fn cancel_overlay(&mut self) -> bool {
        if self.page == 37 {
            if !self.files.back() {
                self.page = 0;
            }
            return true;
        }
        if self.page == 36 {
            if !self.workbook.back() {
                self.page = 0;
            }
            return true;
        }
        self.page == 5 && self.editor.close_finder() || self.escape_handover()
    }

    fn select(&mut self, path: Option<PathBuf>) {
        self.path = path;
        self.book = None;
        self.stamp.clear();
        self.ready = None;
        self.error = None;
        self.editor.invalidate();
        self.guide = Default::default();
        self.checks = Default::default();
        self.handover = Default::default();
        self.workbook = Default::default();
        self.overview.invalidate();
    }
}

fn display(l: Lang, r: &kh::ResultSet, id: &str) -> String {
    match r.values.get(id) {
        Some(Input::Number(x)) => l.num(*x, if id == "mean_u" { 3 } else { 2 }),
        Some(Input::Flag(x)) => if *x {
            l.t("Ja", "Sì")
        } else {
            l.t("Nein", "No")
        }
        .into(),
        Some(Input::Text(v)) if !v.is_empty() => match v.as_str() {
            "Non soddisfatto" => l.t("nicht erfüllt", "Non soddisfatto").into(),
            "Soddisfatto" => l.t("erfüllt", "Soddisfatto").into(),
            _ => v.clone(),
        },
        _ => "–".into(),
    }
}
fn rating_summary(l: Lang, r: &kh::ResultSet) -> String {
    let overall = display(l, r, "rating");
    let winter = display(l, r, "winter_class");
    if overall == winter || winter == "–" || overall == "–" {
        return overall;
    }
    format!("{overall} · {} {winter}", l.t("Winter", "Inverno"))
}

fn reference(y: &Year, id: &str) -> Option<f64> {
    Some(match id {
        "heat" => y.heat,
        "cool" => y.cool,
        "hot_water" => y.hot_water,
        "primary" => y.primary,
        "nonrenewable" => y.nonrenewable,
        "renewable" => y.renewable,
        "co2" => y.co2,
        _ => return None,
    })
}
use kh::issue;

impl App {
    pub(crate) fn for_start(
        ctx: &egui::Context,
        study: crate::study::Study,
        path: Option<PathBuf>,
        view: Option<crate::entry::ReturnView>,
    ) -> Self {
        let mut app = Self::new(ctx, study, path);
        if let Some(view) = view {
            app.go(crate::ui::Page::Climate);
            app.climate.initialized = true;
            app.climate.view = 5;
            app.climate.local.page = 37;
            app.climate.local.files.init(view);
        } else if app.study.project.component {
            app.go(crate::ui::Page::Materials);
        }
        app
    }
    pub(crate) fn comparing_project_files(&self) -> bool {
        self.page == crate::ui::Page::Climate
            && self.climate.view == 5
            && self.climate.local.page == 37
    }
    pub(crate) fn waiting_for_static(&self) -> bool {
        if self.comparing_project_files() {
            return self.climate.local.files.working();
        }
        self.page == crate::ui::Page::Climate
            && matches!(self.climate.view, 0 | 5)
            && (self.climate.local.job.is_some()
                || self.climate.local.checks.working()
                || self.climate.view == 5
                    && self.climate.local.page == 12
                    && self.climate.local.handover.working()
                || self.climate.view == 5
                    && self.climate.local.page == 36
                    && self.climate.local.workbook.working()
                || self.climate.view == 0 && self.climate.local.overview.working()
                || self.climate.view == 5
                    && self.climate.local.guide.working()
                    && services::guided(self.climate.local.page))
    }

    #[cfg(all(target_os = "linux", not(feature = "native")))]
    pub(crate) fn check_static_frame(&self, out: &egui::FullOutput) -> anyhow::Result<()> {
        // A direct file comparison can receive its own --kh-template path.
        if self.comparing_project_files() {
            return self.climate.local.files.check_frame(out);
        }
        if self.page != crate::ui::Page::Climate || std::env::var_os("KIONOV_KH_TEMPLATE").is_none()
        {
            return Ok(());
        }
        let run = self
            .climate
            .local
            .ready
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("KlimaHaus {:?}", self.climate.local.error))?;
        let a = &run.result;
        anyhow::ensure!(
            a.current(&self.study.project, self.study.case()),
            "KlimaHaus"
        );
        fn contains(s: &egui::Shape, text: &str) -> bool {
            match s {
                egui::Shape::Text(t) => t.galley.text() == text,
                egui::Shape::Vec(shapes) => shapes.iter().any(|v| contains(v, text)),
                _ => false,
            }
        }
        for id in ["heat", "cool", "primary"] {
            let value = display(self.lang(), a, id);
            anyhow::ensure!(
                a.num(id).is_some() && out.shapes.iter().any(|s| contains(&s.shape, &value)),
                "KlimaHaus {id}"
            );
        }
        println!(
            "BP-STATIC-SCREEN {} {} {} {}",
            a.variant,
            a.string("heat"),
            a.string("cool"),
            a.string("primary")
        );
        Ok(())
    }

    fn sync_static(&mut self, ui: &Ui) {
        let l = self.lang();
        let s = &mut self.climate.local;
        if s.page == 37 && s.job.is_none() {
            return;
        }
        if let Some(res) = poll(ui, &mut s.checking_index) {
            match res {
                Ok(file)
                    if s.exporting.is_none()
                        && s.last.as_ref().is_some_and(|x| {
                            Some(x.dir.as_path()) == file.parent()
                                && x.project == store::fingerprint(&self.study.project)
                        }) =>
                {
                    #[cfg(not(test))]
                    {
                        s.export_error = super::drawings::open_location(&file).err();
                    }
                    #[cfg(test)]
                    {
                        s.opened_index = Some(file);
                    }
                }
                Ok(_) => {
                    s.export_error = Some(
                        self.study
                            .lang
                            .t(
                                "Projekt seit der Ausgabe geändert. Projektmappe neu erstellen.",
                                "Progetto modificato dopo l’esportazione. Ricreare il dossier.",
                            )
                            .into(),
                    );
                }
                Err(e) => s.export_error = Some(e),
            }
        }
        if let Some(res) = poll(ui, &mut s.exporting) {
            match res {
                Ok(export) => {
                    #[cfg(not(test))]
                    open_dir(&export.dir);
                    s.reveal_export = true;
                    s.last = Some(export);
                }
                Err(e) => {
                    s.reveal_export = true;
                    s.export_error = Some(e);
                }
            }
        }
        let p = &self.study.project;
        let c = self.study.case();
        let settings = Settings::for_case(p, c);
        let stamp = kh::stamp(p, c, &settings);
        let hold = s.checks.pinning() && s.transfer_draft(&self.study, l).is_some();
        if let Some(record) = s.checks.take_saved(ui, &stamp, hold) {
            let mut next = settings;
            next.reference = Some(record);
            self.save_settings(next);
            ui.ctx().request_repaint();
            return;
        }
        s.checks.poll(ui, &stamp);
        if let Some(res) = poll(ui, &mut s.job) {
            match res {
                Err(e) => s.error = Some(e),
                Ok(ans) => {
                    s.book = Some(ans.book);
                    if ans.stamp == s.stamp && ans.stamp == stamp {
                        s.project_hash = ans.project_hash;
                        match ans.run {
                            Ok(run) => s.ready = Some(Arc::new(run)),
                            Err(e) => s.error = Some(e),
                        }
                    } else {
                        s.stamp.clear();
                    }
                }
            }
        }
        if s.stamp == stamp {
            if let (Some(t), Some(run)) = (&s.book, &s.ready) {
                s.checks.restore(ui, &settings, t, run);
            }
            return;
        }
        s.ready = None;
        s.error = None;
        s.project_hash.clear();
        if s.job.is_some() {
            return;
        }
        s.stamp = stamp.clone();
        s.editor.invalidate();
        s.guide.bind(&self.study, &stamp);
        s.products = Default::default();
        s.rules.current(&self.study).synchronize(&stamp);
        let book = s.book.clone();
        let path = s.path.clone();
        let p = p.clone();
        let i = self.study.selected;
        match work(move || {
            let book = if let Some(b) = book {
                b
            } else {
                Template::load(path.as_deref())?
            };
            let run = kh::calculate(&book, &p, &p.cases[i], &settings, true)
                .map_err(|e| format!("{e:#}"));
            Ok(Answer {
                stamp,
                project_hash: store::fingerprint(&p),
                book,
                run,
            })
        }) {
            Ok(job) => {
                s.job = Some(job);
                ui.ctx().request_repaint();
            }
            Err(e) => s.error = Some(e),
        }
    }
    pub(super) fn save_settings(&mut self, input: Settings) {
        let i = self.study.selected;
        let c = &mut self.study.project.cases[i];
        if c.kh_static.as_ref() != Some(&input) {
            c.kh_static = Some(input);
            self.dirty = true;
            self.invalidate_local();
        }
    }
    pub(super) fn invalidate_local(&mut self) {
        self.climate.local.ready = None;
        self.climate.local.stamp.clear();
        self.climate.local.project_hash.clear();
        self.climate.local.last = None;
    }
    pub(crate) fn detached_workbook(&self) -> bool {
        self.climate.view == 5
            && (self.climate.local.page == 37
                || self.climate.local.page == 36 && self.climate.local.book.is_some())
    }
    pub(super) fn static_page(&mut self, ui: &mut Ui, mut r: Rect) {
        self.sync_static(ui);
        let l = self.lang();
        let s = &mut self.climate.local;
        let pages = [
            l.t("Jahresbilanz", "Bilancio annuale"),
            l.t("Gebäude und Lasten", "Edificio e carichi"),
            l.t("Nature und DLH", "Nature e DPP"),
            l.t("Wirtschaftlichkeit", "Analisi economica"),
            l.t("Monatswerte", "Valori mensili"),
            l.t("Klimastandort und Nutzung", "Località climatica e uso"),
            l.t("Eingabefelder", "Campi di input"),
            l.t("Modell und Hinweise", "Modello e avvisi"),
            l.t("Rechenprotokoll", "Registro di calcolo"),
            l.t("Excel-Abgleich", "Confronto Excel"),
            l.t("Anforderungen", "Requisiti"),
            l.t("Umweltdaten der Produkte", "Dati ambientali prodotti"),
            l.t("ProCasaClima und XLSX", "ProCasaClima e XLSX"),
            l.t("Anlagentechnik", "Impianti tecnici"),
            l.t("Kosten ansetzen", "Inserimento costi"),
            l.t("Grundstück und Wasser", "Lotto e acqua"),
            l.t("Erdreich im Detail", "Scambio con il terreno"),
            l.t("Raumklima", "Clima interno"),
            l.t("Eigene Klimadaten", "Dati climatici utente"),
            l.t("Anlagenprüfung", "Verifica impianti"),
            l.t("Hilfsenergie", "Energia ausiliaria"),
            l.t("Gebäudeautomation", "Automazione edificio"),
            l.t("Mobilität", "Mobilità"),
            l.t("Lufträume", "Doppie altezze"),
            l.t("Nebenräume", "Locali adiacenti"),
            l.t("Dachgauben", "Abbaini"),
            l.t("Bauteilkennwerte", "Valori termici"),
            l.t("Ansuchen", "Domanda"),
            l.t("Fernwärmenetze", "Reti di teleriscaldamento"),
            l.t("Erneuerbare Energien", "Fonti rinnovabili"),
            l.t("Solaranlagen", "Impianti solari"),
            l.t("Licht, KWK und Kälte", "Luce, cogenerazione e freddo"),
            l.t("Kosten im Detail", "Dettaglio costi"),
            l.t("Ökobilanz im Detail", "Bilancio ambientale"),
            l.t("Nature-Produkte", "Prodotti Nature"),
            l.t("Hinterlüftung", "Strati ventilati"),
            l.t("XLSM nachrechnen", "Ricalcola XLSM"),
            l.t("Rückimport prüfen", "Verifica reimportazione"),
        ];
        let strip = boxat(r.left(), r.top(), r.width(), 38.);
        let mut u = sub(ui, strip, "kh-137-toolbar");
        u.horizontal_centered(|ui| {
            ui.spacing_mut().interact_size.y = 30.;
            let w = (ui.available_width() * 0.49).clamp(145., 255.);
            let screen = ui.ctx().screen_rect();
            let available = (screen.right() - strip.left() - 32.).max(216.);
            let count = if available >= 681. {
                3
            } else if available >= 452. {
                2
            } else {
                1
            };
            let menu_width = (count as f32 * 250.).min(available);
            ComboBox::from_id_salt("kh-137-pages")
                .selected_text(pages[s.page])
                .truncate()
                .height((screen.bottom() - strip.bottom() - 26.).clamp(175., 575.))
                .width(w)
                .show_ui(ui, |ui| {
                    let groups = [
                        (
                            l.t("Standort und Nutzung", "Località e uso"),
                            &[5, 17, 18, 15, 22][..],
                        ),
                        (
                            l.t("Gebäudehülle", "Involucro"),
                            &[26, 35, 16, 23, 24, 25, 11][..],
                        ),
                        (
                            l.t("Anlagen", "Impianti"),
                            &[13, 20, 21, 28, 30, 31, 19][..],
                        ),
                        (l.t("Planung", "Progettazione"), &[6, 34, 14, 29, 10][..]),
                        (l.t("Ergebnisse", "Risultati"), &[0, 4, 1, 2, 33, 3, 32][..]),
                        (
                            l.t("Prüfung und Übergabe", "Verifica e consegna"),
                            &[7, 8, 9, 36, 12, 37, 27][..],
                        ),
                    ];
                    ui.set_width(menu_width);
                    // Keep the destinations of each desktop column
                    // inside the default popup area, including both headings.
                    ui.spacing_mut().item_spacing = egui::vec2(8., 2.);
                    ui.spacing_mut().button_padding.y = 4.;
                    ui.spacing_mut().interact_size.y = 26.;
                    ui.columns(count, |cols| {
                        for (col, sections) in cols.iter_mut().zip(groups.chunks(6 / count)) {
                            for (idx, (caption, ids)) in sections.iter().enumerate() {
                                if idx != 0 {
                                    col.add_space(7.);
                                }
                                tag(col, caption);
                                for &i in *ids {
                                    col.selectable_value(&mut s.page, i, pages[i]);
                                }
                            }
                        }
                    })
                });
            if matches!(s.page, 36 | 37) {
                let b = ui.available_rect_before_wrap();
                let w = b.width().min(192.);
                let back = boxat(b.right() - w, b.center().y - 16., w, 32.);
                if btn(
                    ui,
                    back,
                    "kh-xlsm-exit",
                    l.t("Zurück zum Modell", "Torna al modello"),
                    "back",
                    false,
                ) {
                    s.page = 0;
                }
            } else if ui.available_width() > 205. {
                let b = ui.available_rect_before_wrap();
                let a = boxat(b.right() - 212., b.center().y - 16., 104., 32.);
                if btn(
                    ui,
                    a,
                    "kh-137-result",
                    l.t("Ergebnis", "Risultati"),
                    "Table2",
                    false,
                ) {
                    s.page = 0;
                }
                if btn(
                    ui,
                    a.translate(egui::vec2(108., 0.)),
                    "kh-137-edit",
                    l.t("Eingaben", "Dati"),
                    "Pencil",
                    false,
                ) {
                    s.page = 6;
                }
            }
        });
        r.min.y += 48.;
        if s.page == 37 {
            s.files.show(ui, r, l, s.book.as_ref());
            return;
        }
        if s.page == 36
            && let Some(book) = s.book.clone()
        {
            s.workbook.page(ui, r, l, &book);
            return;
        }
        if s.page == 34
            && let Some(run) = s.ready.clone()
        {
            if let Some(action) = s.claims.page(ui, r, l, &self.study, &run) {
                match action {
                    products::Action::Save(next) => self.save_settings(next),
                    products::Action::Amounts => s.page = 33,
                    products::Action::Concrete => {
                        s.application.concrete(&self.study);
                        s.page = 27;
                    }
                    products::Action::Factors(key) => {
                        if let Some(slot) = run.plan.products.iter().find(|q| q.key == key) {
                            let settings =
                                Settings::for_case(&self.study.project, self.study.case());
                            s.products.select(slot, &settings, &run);
                            s.page = 11;
                        }
                    }
                }
                ui.ctx().request_repaint();
            }
            return;
        }
        if s.page == 33
            && let Some(run) = s.ready.clone()
        {
            if let Some(action) = s.materials.page(ui, r, l, &run) {
                match action {
                    materials::Action::Input(key) => {
                        if let Some(slot) = run.plan.products.iter().find(|q| q.key == key) {
                            let settings =
                                Settings::for_case(&self.study.project, self.study.case());
                            s.products.select(slot, &settings, &run);
                            s.page = 11;
                        }
                    }
                    materials::Action::Proof(key) => {
                        s.claims.product(&self.study, &key);
                        s.page = 34;
                    }
                    materials::Action::Products => {
                        s.products = Default::default();
                        s.page = 11;
                    }
                    materials::Action::Overview => s.page = 2,
                }
                ui.ctx().request_repaint();
            }
            return;
        }
        if s.page == 32
            && let (Some(t), Some(run)) = (s.book.clone(), s.ready.clone())
        {
            if s.economics.comparing() {
                let sources = s.checks.sources(&self.study, &t, None);
                s.overview.sync(
                    ui,
                    &self.study,
                    t.clone(),
                    sources,
                    s.ready.as_ref(),
                    &s.project_hash,
                );
            }
            if let Some(action) =
                s.economics
                    .page(ui, l, r, &self.study, &run, &s.overview, s.guide.changed())
            {
                match action {
                    economics::Action::Edit(form, row) => {
                        s.guide.cost_section(form, row);
                        s.page = services::BUDGET;
                    }
                    economics::Action::Apply(next) => self.save_settings(next),
                    economics::Action::Overview => s.page = 3,
                }
                ui.ctx().request_repaint();
            }
            return;
        }
        if s.page == 31 {
            if let Some((sheet, addr)) =
                s.production
                    .page(ui, l, r, s.ready.as_deref(), &self.study.case().name)
            {
                s.guide.plant_section(sheet, addr, l);
                s.page = services::PLANT;
                ui.ctx().request_repaint();
            }
            return;
        }
        if s.page == 35 {
            if let Some(next) = s.layers.page(ui, r, l, &self.study, s.ready.as_deref()) {
                self.save_settings(next);
                ui.ctx().request_repaint();
            }
            return;
        }
        if s.page == 30 {
            if let Some(next) = s.solar.page(ui, r, l, &self.study, s.ready.as_deref()) {
                self.save_settings(next);
                ui.ctx().request_repaint();
            }
            return;
        }
        if s.page == 29 {
            if let Some(next) = s.renewables.page(ui, r, l, &self.study, s.ready.as_deref()) {
                self.save_settings(next);
                ui.ctx().request_repaint();
            }
            return;
        }
        if s.page == 28 {
            let mut refresh = false;
            let next = s
                .district
                .page(ui, r, l, &self.study, s.ready.as_deref(), &mut refresh);
            if refresh {
                s.stamp.clear();
                s.ready = None;
                s.last = None;
            }
            if let Some(next) = next {
                self.save_settings(next);
                ui.ctx().request_repaint();
            }
            return;
        }
        if s.page == 26 {
            if let Some(next) = s.stock.page(ui, r, l, &self.study, s.ready.as_deref()) {
                let index = self.study.selected;
                if index > 0 {
                    self.study.project.cases[index] = next;
                    self.dirty = true;
                    self.layer = 0;
                    s.stamp.clear();
                    s.ready = None;
                    s.last = None;
                    self.notice(
                        l.t(
                            "Bauteile der Variante aktualisiert · Projekt speichern",
                            "Elementi della variante aggiornati · Salvare il progetto",
                        ),
                        false,
                    );
                    ui.ctx().request_repaint();
                }
            }
            return;
        }
        if s.page == 25 {
            if let Some(next) = s.dormers.page(ui, r, l, &self.study, s.ready.as_deref()) {
                self.save_settings(next);
            }
            return;
        }
        if s.page == 24 {
            if let Some(next) = s.neighbours.page(ui, r, l, &self.study, s.ready.as_deref()) {
                self.save_settings(next);
            }
            return;
        }
        if s.page == 23 {
            if let Some(next) = s.atria.page(ui, r, l, &self.study) {
                self.save_settings(next);
            }
            return;
        }
        let run = s.ready.clone();
        if s.page == 27
            && let Some(ref run) = run
        {
            if let Some(next) = s.application.page(ui, r, l, &self.study, run) {
                self.save_settings(next);
                ui.ctx().request_repaint();
            }
            return;
        }
        if let Some(book) = s.book.clone() {
            if services::guided(s.page) && s.job.is_none() {
                if let Some(next) =
                    s.guide
                        .show(ui, r, l, book, run.as_deref(), s.page, &self.study)
                {
                    self.save_settings(next);
                }
                return;
            }
            let pending = if matches!(s.page, 9 | 12) && run.is_some() {
                s.transfer_draft(&self.study, l)
            } else {
                None
            };
            if let Some(page) = pending
                && s.transfer_notice(ui, &mut r, l, &self.study, page, pages[page])
            {
                return;
            }
            if s.page == 12
                && let Some(ref run) = run
            {
                if let Some(next) = s.handover.page(
                    ui,
                    r,
                    l,
                    &self.study,
                    book.clone(),
                    run.clone(),
                    pending.is_some(),
                ) {
                    self.save_settings(next);
                }
                return;
            }
            if s.page == 11 {
                if let Some(ref run) = run {
                    let settings = Settings::for_case(&self.study.project, self.study.case());
                    if let Some(next) = s.products.page(ui, r, l, settings, run) {
                        self.save_settings(next);
                    }
                    return;
                }
            }
            if matches!(s.page, 10 | 19 | 22) {
                if let Some(ref run) = run {
                    if let Some(next) = s.rules.current(&self.study).page(
                        ui,
                        r,
                        l,
                        &self.study,
                        run,
                        &mut s.page,
                        &s.stamp,
                    ) {
                        self.save_settings(next);
                    }
                    return;
                }
            }
            if s.page == 9 {
                if let Some(run) = run.clone() {
                    if let Some(next) =
                        s.checks
                            .page(ui, r, l, &self.study, book.clone(), run, pending.is_some())
                    {
                        self.save_settings(next);
                    }
                    return;
                }
            }
            if matches!(s.page, 5..=7) && s.job.is_none() {
                let settings = Settings::for_case(&self.study.project, self.study.case());
                if let Some(updated) = s.editor.show(
                    ui,
                    r,
                    l,
                    book,
                    run.as_deref(),
                    settings,
                    s.page,
                    &self.study,
                ) {
                    self.save_settings(updated);
                }
                return;
            }
        }
        let Some(run) = run else {
            if let Some(e) = &s.error {
                empty(
                    ui,
                    r,
                    "CircleAlert",
                    l.t("Eingaben prüfen", "Verificare dati"),
                    e,
                );
            } else {
                empty(
                    ui,
                    r,
                    "Clock",
                    l.t("Statische Berechnung läuft", "Calcolo statico in corso"),
                    l.t(
                        "Gebäude, Anlagen und Monatswerte werden lokal berechnet.",
                        "Edificio, impianti e valori mensili vengono calcolati in locale.",
                    ),
                );
            }
            return;
        };
        let a = &run.result;
        if s.page == 4 {
            let cols = [
                (l.t("Monat", "Mese"), 0.14),
                ("Qh", 0.15),
                ("Qc", 0.15),
                ("Qh ref", 0.15),
                ("Qc ref", 0.15),
                (l.t("WW", "ACS"), 0.14),
                ("PV", 0.12),
            ];
            let rows = a
                .months
                .iter()
                .map(|m| {
                    let mut row = vec![format!("{:02}", m.month)];
                    for v in [
                        m.heating,
                        m.cooling,
                        m.heating_ref,
                        m.cooling_ref,
                        m.hot_water,
                        m.pv,
                    ] {
                        row.push(opt(l, v, 1, ""));
                    }
                    row
                })
                .collect::<Vec<_>>();
            table(ui, r, "kh-137-months", &cols, &rows, None);
            return;
        }
        if s.page == 8 {
            let rows = a
                .sections
                .iter()
                .map(|x| {
                    vec![
                        x.sheet.clone(),
                        x.formulas.to_string(),
                        x.numeric.to_string(),
                        x.unavailable.to_string(),
                        x.engine_errors.to_string(),
                    ]
                })
                .collect::<Vec<_>>();
            table(
                ui,
                r,
                "kh-137-log",
                &[
                    (l.t("Bereich", "Area"), 0.39),
                    (l.t("Formeln", "Formule"), 0.16),
                    (l.t("Zahlen", "Numeri"), 0.15),
                    (l.t("Fehlwert", "Mancante"), 0.15),
                    (l.t("Fehler", "Errori"), 0.15),
                ],
                &rows,
                None,
            );
            return;
        }
        let official = self
            .climate
            .annual
            .as_ref()
            .filter(|(h, _, _)| h == &s.project_hash)
            .and_then(|(_, v, _)| v.results.get(self.study.selected))
            .filter(|y| y.variant == a.variant);
        if s.page == 0 {
            summary(
                ui,
                &mut r,
                &[
                    (
                        l.t("Heizwärme", "Riscaldamento"),
                        opt(l, a.num("heat"), 0, "kWh/a"),
                    ),
                    (
                        l.t("Sensible Kühlung", "Raffrescamento"),
                        opt(l, a.num("cool"), 0, "kWh/a"),
                    ),
                    (
                        l.t("Rechenklasse", "Classe di calcolo"),
                        rating_summary(l, a),
                    ),
                ],
            );
        }
        if s.page == 2 {
            let mut u = sub(ui, boxat(r.left(), r.top(), r.width(), 34.), "kh-env-top");
            if row(
                &mut u,
                "kh-env-jump",
                "Layers",
                l.t("Ökobilanz im Detail", "Bilancio ambientale"),
            ) {
                s.page = 33;
            }
            r.min.y += 40.;
        }
        if s.page == 3 {
            let complete = a.review.economics.as_ref().is_some_and(|q| q.complete());
            let title = if complete {
                l.t("Kosten im Detail", "Dettaglio costi")
            } else {
                l.t(
                    "Unvollständige Kosten prüfen",
                    "Verificare i costi incompleti",
                )
            };
            let mut u = sub(ui, boxat(r.left(), r.top(), r.width(), 34.), "kh-cost-top");
            if row(&mut u, "kh-cost-jump", "Table2", title) {
                s.page = 32;
            }
            r.min.y += 40.;
        }
        let verified = s.checks.active(&a.model_sha256);
        let compare =
            (verified.is_some() || (official.is_some() && s.page == 0)) && r.width() >= 485.;
        let mut rows = Vec::new();
        for m in kh::Metric::for_page(s.page) {
            let mut row = vec![
                m.label(l).to_owned(),
                display(l, a, m.id),
                m.unit.to_owned(),
            ];
            if compare && let Some(data) = verified {
                if let Some(val) = data.results.iter().find(|v| v.id == m.id) {
                    let label = if val.equal {
                        display(l, a, m.id)
                    } else {
                        val.reference
                            .number()
                            .map(|x| l.num(x, 3))
                            .unwrap_or_else(|| val.reference.display())
                    };
                    row.extend([
                        label,
                        if val.equal {
                            "=".into()
                        } else {
                            opt(l, val.difference, 4, "")
                        },
                    ]);
                } else {
                    row.extend(["–".into(), "–".into()]);
                }
            } else if compare {
                let y = official.unwrap();
                let v = reference(y, m.id);
                let check = match m.id {
                    "rating" => y.rating.clone(),
                    "summer" => {
                        if y.summer == a.string(m.id) {
                            display(l, a, m.id)
                        } else {
                            y.summer.clone()
                        }
                    }
                    _ => opt(l, v, 2, ""),
                };
                row.extend([check, opt(l, a.num(m.id).zip(v).map(|(x, y)| x - y), 2, "")]);
            } else {
                row.push(m.addr());
            }
            rows.push(row);
        }
        let key = l.t("Kennwert", "Indicatore");
        let unit = l.t("Einheit", "Unità");
        let page = s.page;
        let draw = |ui: &mut Ui, r: Rect| {
            if compare {
                table(
                    ui,
                    r,
                    "kh-137-diff",
                    &[
                        (key, 0.30),
                        ("KIONOV", 0.19),
                        (unit, 0.14),
                        ("ProCasaClima", 0.23),
                        ("Δ", 0.14),
                    ],
                    &rows,
                    None,
                );
            } else {
                table(
                    ui,
                    r,
                    &format!("kh-137-{}", page),
                    &[
                        (key, 0.33),
                        ("KIONOV", 0.23),
                        (unit, 0.14),
                        (l.t("Quelle", "Origine"), 0.30),
                    ],
                    &rows,
                    None,
                );
            }
        };
        if page == 0 {
            annual::page(ui, r, s, &self.study, a, l, rows.len(), draw);
        } else {
            draw(ui, r);
        }
    }
    pub(super) fn static_panel(&mut self, ui: &mut Ui) {
        self.sync_static(ui);
        let l = self.lang();
        let s = &mut self.climate.local;
        if s.page == 37 {
            s.files.panel(ui, l);
            return;
        }
        if s.page == 36 && s.book.is_some() {
            s.workbook.panel(ui, l);
            return;
        }
        let application = s.page == 27;
        heading(
            ui,
            if application {
                l.t("Ansuchen in Südtirol", "Domanda in Alto Adige")
            } else {
                l.t("Statische Berechnung", "Calcolo statico")
            },
        );
        if matches!(s.page, 9 | 12)
            && s.book.is_some()
            && row(
                ui,
                "kh-open-workbook",
                "FileSpreadsheet",
                l.t("XLSM nachrechnen", "Ricalcola XLSM"),
            )
        {
            s.page = 36;
            ui.ctx().request_repaint();
            return;
        }
        if matches!(s.page, 9 | 12)
            && row(
                ui,
                "kh-three-files",
                "FileSpreadsheet",
                l.t("Rückimport prüfen", "Verifica reimportazione"),
            )
        {
            s.page = 37;
            ui.ctx().request_repaint();
            return;
        }
        let forms_pending = s.guide.owners(&self.study);
        let geometry = s.geometry_draft(&self.study, l);
        let network_pending = !s.district.pending(&self.study).is_empty();
        let fer_pending = s.renewables.pending(&self.study);
        let solar_pending = s.solar.pending(&self.study);
        let product_pending = s.claims.pending(&self.study);
        let layer_pending = s.layers.pending(&self.study);
        let (input_pending, input_page) = s.editor.pending(&self.study);
        let (rule_pending, local_review) = s.rules.pending(&self.study);
        let pending = !rule_pending.is_empty()
            || !input_pending.is_empty()
            || !layer_pending.is_empty()
            || !product_pending.is_empty()
            || !solar_pending.is_empty()
            || !fer_pending.is_empty()
            || network_pending
            || geometry.is_some()
            || !s.application.pending(&self.study).is_empty();
        if !rule_pending.is_empty() {
            note(
                ui,
                &format!(
                    "{} · {}. {}",
                    l.t("Anforderungen", "Requisiti"),
                    rule_pending,
                    l.t(
                        "Der Entwurf ist noch nicht übernommen. Berechnung und Datei enthalten den letzten übernommenen Stand.",
                        "Modifiche in sospeso. Calcolo e file riportano gli ultimi dati applicati."
                    )
                ),
                true,
            );
            if local_review
                && row(
                    ui,
                    "rules-return",
                    "Pencil",
                    l.t("Zum Entwurf", "Vai alla bozza"),
                )
                && let Some(page) = s.rules.current(&self.study).resume()
            {
                s.page = page;
                ui.ctx().request_repaint();
            }
        } else if !input_pending.is_empty() {
            note(
                ui,
                &format!(
                    "{} · {}. {}",
                    l.t("Modell und Standort", "Modello e località"),
                    input_pending,
                    l.t(
                        "Eingaben vor dem Export übernehmen oder verwerfen.",
                        "Applicare o annullare i dati prima dell’esportazione."
                    )
                ),
                true,
            );
            if let Some(page) = input_page.filter(|p| *p != s.page)
                && row(
                    ui,
                    "kh-input-return",
                    "Pencil",
                    l.t("Entwurf prüfen", "Verifica bozza"),
                )
            {
                s.page = page;
            }
        } else if let Some(g) = geometry {
            note(
                ui,
                &format!(
                    "{} · {}. {}",
                    g.label,
                    g.owners,
                    l.t(
                        "Änderungen vor dem Export übernehmen oder verwerfen.",
                        "Applicare o annullare le modifiche prima di esportare."
                    )
                ),
                true,
            );
            if g.owners.here
                && (s.page != g.page || g.page == 24)
                && row(
                    ui,
                    "geometry-return",
                    "Pencil",
                    l.t("Entwurf prüfen", "Verifica bozza"),
                )
            {
                s.resume_transfer_draft(&self.study, g.page);
                ui.ctx().request_repaint();
            }
        } else if !layer_pending.is_empty() {
            note(
                ui,
                &format!(
                    "{}   ·   {}. {}",
                    l.t("Hinterlüftung", "Strati ventilati"),
                    layer_pending,
                    l.t(
                        "Entwurf vor dem Export übernehmen oder verwerfen.",
                        "Applicare o annullare la bozza prima di esportare."
                    )
                ),
                true,
            );
            if layer_pending.here
                && s.page != 35
                && row(
                    ui,
                    "layers-return",
                    "Pencil",
                    l.t("Entwurf prüfen", "Verifica bozza"),
                )
            {
                s.page = 35;
            }
        } else if !product_pending.is_empty() {
            note(
                ui,
                &format!(
                    "{}   ·   {}. {}",
                    l.t("Nature-Produkte", "Prodotti Nature"),
                    product_pending,
                    l.t(
                        "Entwurf vor dem Export übernehmen oder verwerfen.",
                        "Applicare o annullare la bozza prima di esportare."
                    )
                ),
                true,
            );
            if product_pending.here
                && s.page != 34
                && row(
                    ui,
                    "product-return",
                    "Pencil",
                    l.t("Produktentwurf prüfen", "Verifica la bozza dei prodotti"),
                )
            {
                s.page = 34;
            }
        } else if !solar_pending.is_empty() {
            note(
                ui,
                &format!(
                    "{}   ·   {}. {}",
                    l.t("Solaranlagen", "Impianti solari"),
                    solar_pending,
                    l.t(
                        "Entwurf vor dem Export übernehmen oder verwerfen.",
                        "Applicare o annullare la bozza prima di esportare."
                    )
                ),
                true,
            );
        } else if !fer_pending.is_empty() {
            note(
                ui,
                &format!(
                    "{}   ·   {}. {}",
                    l.t("Erneuerbare Energien", "Fonti rinnovabili"),
                    fer_pending,
                    l.t(
                        "Entwurf vor dem Export übernehmen oder verwerfen.",
                        "Applicare o annullare la bozza prima di esportare."
                    )
                ),
                true,
            );
        } else if network_pending {
            note(
                ui,
                l.t(
                    "Offene Netzänderung. Vor dem Export übernehmen oder verwerfen.",
                    "Modifiche della rete in sospeso. Applicare o annullare prima di esportare.",
                ),
                true,
            );
        } else if pending {
            note(ui,l.t("Offenes Ansuchen. Vor dem Export die Änderungen in der betreffenden Variante übernehmen oder verwerfen.","Domanda in sospeso. Applicare o annullare le modifiche nella variante prima dell’esportazione."),true);
        } else if !forms_pending.is_empty() {
            note(ui,&format!("{} · {}. {}",l.t("Formular","Modulo"),forms_pending,l.t(
                "Vor dem Export die Änderungen in der jeweiligen Variante übernehmen oder verwerfen.",
                "Prima di esportare applicare o annullare le modifiche nella variante indicata.")),true);
        } else if s.job.is_none() {
            if !application
                && action(
                    ui,
                    "kh-137-start",
                    l.t("Neu berechnen", "Ricalcola"),
                    "play",
                    true,
                )
            {
                s.stamp.clear();
                ui.ctx().request_repaint();
            }
        } else {
            text(ui, l.t("Berechnung läuft …", "Calcolo in corso …"));
        }
        // Keep the result and file checks in reach on long inspectors.
        if std::mem::take(&mut s.reveal_export) {
            ui.scroll_to_cursor(Some(egui::Align::Min));
        }
        if let Some(e) = &s.export_error {
            note(ui, e, true);
        }
        if let Some(export) = &s.last {
            if let Some(digest) = &export.manifest {
                if s.checking_index.is_some() {
                    text(
                        ui,
                        l.t(
                            "Projektmappe wird geprüft …",
                            "Verifica del dossier in corso …",
                        ),
                    );
                } else if s.exporting.is_none()
                    && row(
                        ui,
                        "kh-137-index",
                        "ClipboardList",
                        l.t("Prüfstand öffnen", "Apri riepilogo"),
                    )
                {
                    if export.project != store::fingerprint(&self.study.project) {
                        s.export_error = Some(
                            l.t(
                                "Projekt seit der Ausgabe geändert. Projektmappe neu erstellen.",
                                "Progetto modificato dopo l’esportazione. Ricreare il dossier.",
                            )
                            .into(),
                        );
                    } else {
                        let path = export.dir.clone();
                        let pin = digest.clone();
                        s.export_error = None;
                        match work(move || kh::dossier::checked_index(&path, &pin)) {
                            Ok(task) => {
                                s.checking_index = Some(task);
                                ui.ctx().request_repaint();
                            }
                            Err(e) => s.export_error = Some(e),
                        }
                    }
                }
            }
            if row(
                ui,
                "kh-137-dir",
                "Folder",
                l.t("Ausgabe öffnen", "Apri risultati"),
            ) {
                open_dir(&export.dir);
            }
        }
        if let Some(run) = &s.ready {
            let a = &run.result;
            let site_label = if input_page.is_some() {
                l.t("Ort der Berechnung", "Località del calcolo")
            } else {
                l.t("Standort", "Località")
            };
            pair(ui, site_label, a.climate_label());
            pair(
                ui,
                l.t("Klimazone", "Zona climatica"),
                display(l, a, "zone"),
            );
            if a.example {
                note(ui,l.t("Beispiel mit angenommenen Anlagendaten. Kein Nachweis.","Esempio con dati impiantistici ipotizzati. Non valido per la certificazione."),true);
            }
            if s.page == 11
                && row(
                    ui,
                    "env-balance-go",
                    "Table2",
                    l.t("Ökobilanz im Detail", "Bilancio ambientale"),
                )
            {
                s.page = 33;
            }
            if s.page == 33 {
                if let Some(b) = &a.review.materials {
                    pair(
                        ui,
                        l.t("Flächen", "Superfici"),
                        b.surfaces.len().to_string(),
                    );
                    pair(ui, l.t("Positionen", "Voci"), b.entries.len().to_string());
                    pair(
                        ui,
                        l.t("Fehlende Datensätze", "Dati mancanti"),
                        b.missing().len().to_string(),
                    );
                }
                if row(
                    ui,
                    "env-detail-go",
                    "Layers",
                    l.t("Umweltdaten der Produkte", "Dati ambientali prodotti"),
                ) {
                    s.page = 11;
                }
                if row(
                    ui,
                    "env-nature-go",
                    "back",
                    l.t("Nature und DLH", "Nature e DPP"),
                ) {
                    s.page = 2;
                }
            }
            if matches!(s.page, 2 | 11 | 33)
                && row(
                    ui,
                    "product-check",
                    "ClipboardList",
                    l.t("Nature-Produkte", "Prodotti Nature"),
                )
            {
                s.page = 34;
            }
            if s.page == 34 {
                if let Some(summary) = &a.review.products {
                    let (done, total) = summary.evidence();
                    pair(
                        ui,
                        l.t("Zuordnungen", "Associazioni"),
                        summary.positions.len().to_string(),
                    );
                    pair(
                        ui,
                        l.t("Mit Bonus", "Con bonus"),
                        summary.applied().to_string(),
                    );
                    pair(ui, l.t("Belege", "Allegati"), format!("{done} / {total}"));
                }
                if row(
                    ui,
                    "product-balance",
                    "Table2",
                    l.t("Ökobilanz im Detail", "Bilancio ambientale"),
                ) {
                    s.page = 33;
                }
                if row(
                    ui,
                    "product-review",
                    "back",
                    l.t("Nature und DLH", "Nature e DPP"),
                ) {
                    s.page = 2;
                }
            }
            if matches!(s.page, 7 | 11 | 26 | 33 | 34)
                && row(
                    ui,
                    "cladding-edit",
                    "Layers",
                    l.t("Hinterlüftung", "Strati ventilati"),
                )
            {
                s.page = 35;
            }
            if s.page == 35 {
                if let Some(b) = &a.review.cladding {
                    pair(
                        ui,
                        l.t("U-Werte gleich", "Trasmittanze uguali"),
                        format!("{} / {}", b.count(), b.rows.len()),
                    );
                    pair(
                        ui,
                        l.t("Hinterlüftete Bauteile", "Elementi ventilati"),
                        b.rows.iter().filter(|v| v.active()).count().to_string(),
                    );
                    if !b.verified() {
                        note(
                            ui,
                            l.t(
                                "Hüllfläche, Bauteiltyp und Markierungen prüfen.",
                                "Verificare involucro, tipologia e caselle.",
                            ),
                            true,
                        );
                    }
                }
                if row(
                    ui,
                    "cladding-pos",
                    "Table2",
                    l.t("Ökobilanz im Detail", "Bilancio ambientale"),
                ) {
                    s.page = 33;
                }
                if row(
                    ui,
                    "cladding-env",
                    "Layers",
                    l.t("Umweltdaten der Produkte", "Dati ambientali prodotti"),
                ) {
                    s.page = 11;
                }
            }
            if s.page != 9 && !s.checks.message().is_empty() {
                note(ui, s.checks.message(), true);
            }
            if s.page == 0
                && let Some(w) = &a.weather
            {
                pair(
                    ui,
                    l.t("Wetterstation", "Stazione meteo"),
                    &w.source.station,
                );
            }
            if !a.annual_complete() {
                note(
                    ui,
                    &issue(
                        l,
                        if a.issues.iter().any(|m| m == "ground-water") {
                            "ground-water"
                        } else if a.issues.iter().any(|m| m == "heat-emission") {
                            "heat-emission"
                        } else {
                            "annual-incomplete"
                        },
                    ),
                    true,
                );
            }
            if (matches!(
                s.page,
                services::PLANT | 19 | services::AUXILIARY | services::AUTOMATION
            ) || s.page == 0 && a.review.district.is_some())
                && row(
                    ui,
                    "kh-plant-district",
                    "Layers",
                    l.t("Fernwärmenetze", "Reti di teleriscaldamento"),
                )
            {
                s.page = 28;
            }
            if (s.page == services::BUDGET
                || s.page == 0 && a.review.economics.as_ref().is_some_and(|b| b.entered()))
                && row(
                    ui,
                    "kh-cost-detail",
                    "Table2",
                    l.t("Kosten im Detail", "Dettaglio costi"),
                )
            {
                s.page = 32;
            }
            if matches!(s.page, services::PLANT | 19 | 29)
                && row(
                    ui,
                    "kh-plant-solar",
                    "Layers",
                    l.t("Solaranlagen", "Impianti solari"),
                )
            {
                s.page = 30;
            }
            if matches!(s.page, services::PLANT | 19 | 30 | services::AUXILIARY | 3)
                && row(
                    ui,
                    "kh-plant-production",
                    "Layers",
                    l.t("Licht, KWK und Kälte", "Luce, cogenerazione e freddo"),
                )
            {
                s.page = 31;
            }
            if s.page != 27
                && row(
                    ui,
                    "kh-137-application",
                    "ClipboardList",
                    l.t("Ansuchen", "Domanda"),
                )
            {
                s.page = 27;
            }
            if s.page == 27 {
                let cfg = Settings::for_case(&self.study.project, self.study.case());
                if let Some(code) = cfg.application.code {
                    pair(ui, l.t("Kodex", "Codice"), code.id());
                    pair(
                        ui,
                        l.t("Tabelle 2", "Tabella 2"),
                        code.letters()
                            .chars()
                            .map(|q| q.to_string())
                            .collect::<Vec<_>>()
                            .join(", "),
                    );
                }
                for k in cfg.application.sheets.keys() {
                    pair(ui, l.t("Zusatzblatt", "Modulo"), k.name(l));
                }
                if let Some(path) = s
                    .last
                    .as_ref()
                    .map(|export| {
                        export.dir.join("Belege")
                            .join(format!("V{:02}", self.study.selected + 1))
                            .join("Ansuchen")
                    })
                    .filter(|p| p.is_dir())
                {
                    if row(
                        ui,
                        "kh-137-application-folder",
                        "Folder",
                        l.t("Ansuchen öffnen", "Apri domanda"),
                    ) {
                        open_dir(&path);
                    }
                }
            }
            if !application {
                if matches!(s.page, 2 | 10 | 19 | 28 | 30)
                    && row(
                        ui,
                        "kh-fer",
                        "ClipboardList",
                        l.t("Erneuerbare Energien", "Fonti rinnovabili"),
                    )
                {
                    s.page = 29;
                }
                if matches!(s.page, 10 | 19)
                    && row(
                        ui,
                        "kh-mobility",
                        "ClipboardList",
                        l.t("Mobilität", "Mobilità"),
                    )
                {
                    s.page = 22;
                }
                if matches!(s.page, services::PLANT | 19 | services::AUTOMATION)
                    && row(
                        ui,
                        "kh-aux-link",
                        "Pencil",
                        l.t("Hilfsenergie", "Energia ausiliaria"),
                    )
                {
                    s.page = services::AUXILIARY;
                }
                if matches!(s.page, services::PLANT | 19 | services::AUXILIARY)
                    && row(
                        ui,
                        "kh-automation-link",
                        "Pencil",
                        l.t("Gebäudeautomation", "Automazione edificio"),
                    )
                {
                    s.page = services::AUTOMATION;
                }
                if matches!(
                    s.page,
                    10 | 28 | services::PLANT | services::AUXILIARY | services::AUTOMATION
                ) && row(
                    ui,
                    "kh-plant-review",
                    "ClipboardList",
                    l.t("Anlagenprüfung", "Verifica impianti"),
                ) {
                    s.page = 19;
                }
                let link = match s.page {
                    19 | 28 | 30 | 31 | services::AUXILIARY | services::AUTOMATION => {
                        Some((services::PLANT, l.t("Anlagentechnik", "Impianti tecnici")))
                    }
                    2 | 11 => Some((
                        services::WATER,
                        l.t("Grundstück und Wasser", "Lotto e acqua"),
                    )),
                    3 | 32 => Some((
                        services::BUDGET,
                        l.t("Kosten ansetzen", "Inserimento costi"),
                    )),
                    1 | 7 => Some((
                        services::EARTH,
                        l.t("Erdreich im Detail", "Scambio con il terreno"),
                    )),
                    5 => Some((services::SETUP, l.t("Raumklima", "Clima interno"))),
                    services::PLANT => Some((
                        services::BUDGET,
                        l.t("Kosten ansetzen", "Inserimento costi"),
                    )),
                    services::BUDGET => Some((3, l.t("Wirtschaftlichkeit", "Analisi economica"))),
                    services::WATER => Some((2, l.t("Nature und DLH", "Nature e DPP"))),
                    services::EARTH => Some((1, l.t("Gebäude und Lasten", "Edificio e carichi"))),
                    services::SETUP | services::CUSTOM => Some((
                        5,
                        l.t("Klimastandort und Nutzung", "Località climatica e uso"),
                    )),
                    _ => None,
                };
                if let Some((id, name)) = link
                    && row(ui, "kh-form-link", "Pencil", name)
                {
                    s.page = id;
                }
                if matches!(s.page, 5 | services::SETUP)
                    && row(
                        ui,
                        "kh-form-user-site",
                        "globe",
                        l.t("Eigene Klimadaten", "Dati climatici utente"),
                    )
                {
                    s.page = services::CUSTOM;
                }
                if s.page == 2
                    && row(
                        ui,
                        "kh-env-link",
                        "Layers",
                        l.t("Umweltdaten der Produkte", "Dati ambientali prodotti"),
                    )
                {
                    s.page = 11;
                }
                if s.page == 4 {
                    text(ui,l.t("Alle Monatswerte in kWh. Heiz- und Kühlperiode für die Jahressummen beachten.","Valori mensili in kWh. I totali annui seguono i periodi di riscaldamento e raffrescamento."));
                } else if s.page == 8 {
                    text(ui,l.t("Fehlwerte umfassen leere oder nicht anwendbare Zweige mit Tabellenfehlern. Fehler bezeichnen nicht ausgewertete Funktionen.","Valori mancanti per rami vuoti o non applicabili. Gli errori indicano funzioni non calcolate."));
                    pair(ui, l.t("Ausgewertet", "Calcolate"), a.evaluated.to_string());
                }
                let count = a.issues.iter().filter(|v| *v != "example").count();
                if s.page != 7
                    && count > 0
                    && row(
                        ui,
                        "kh-137-issues",
                        "CircleAlert",
                        &format!("{} · {count}", l.t("Modellhinweise", "Avvisi modello")),
                    )
                {
                    s.page = 7;
                }
                let envelope = matches!(s.page, 0 | 1 | 7 | 11 | 23..=26 | services::EARTH);
                if envelope
                    && s.page != 26
                    && row(
                        ui,
                        "kh-137-stock",
                        "Layers",
                        l.t("Bauteilkennwerte", "Valori termici"),
                    )
                {
                    s.page = 26;
                }
                if envelope
                    && s.page != 23
                    && row(
                        ui,
                        "kh-137-voids",
                        "Layers",
                        l.t("Lufträume", "Doppie altezze"),
                    )
                {
                    s.page = 23;
                }
                if envelope
                    && s.page != 24
                    && row(
                        ui,
                        "kh-137-neighbours",
                        "Layers",
                        l.t("Nebenräume", "Locali adiacenti"),
                    )
                {
                    s.page = 24;
                }
                if envelope
                    && s.page != 25
                    && (self
                        .study
                        .case()
                        .model
                        .shell
                        .boundary
                        .insulated_roof
                        .is_some()
                        || a.review.dormers.is_some())
                    && row(ui, "kh-137-dormers", "Layers", l.t("Dachgauben", "Abbaini"))
                {
                    s.page = 25;
                }
            }
        }
        if s.book.is_some() {
            if !application {
                if s.page != 10
                    && row(
                        ui,
                        "kh-137-rules",
                        "ClipboardList",
                        l.t("Anforderungen", "Requisiti"),
                    )
                {
                    s.page = 10;
                }
                if s.page == 10 {
                    note(ui,l.t("Fachliche Vorprüfung. Ein Beleg und eine genehmigte Ausnahme sind getrennt zu prüfen.","Verifica preliminare. Controllare separatamente allegato e approvazione della deroga."),false);
                }
                if row(
                    ui,
                    "kh-137-transfer",
                    "FileSpreadsheet",
                    l.t("ProCasaClima und XLSX", "ProCasaClima e XLSX"),
                ) {
                    s.page = 12;
                }
                if row(
                    ui,
                    "kh-137-excel",
                    "FileSpreadsheet",
                    l.t("Excel-Abgleich", "Confronto Excel"),
                ) {
                    s.page = 9;
                }
                if row(
                    ui,
                    "kh-137-site",
                    "globe",
                    l.t("Klimastandort und Nutzung", "Località climatica e uso"),
                ) {
                    s.page = 5;
                }
                if row(
                    ui,
                    "kh-137-inputs",
                    "Pencil",
                    l.t("Eingabefelder", "Campi di input"),
                ) {
                    s.page = 6;
                }
                if s.page != 7
                    && row(
                        ui,
                        "kh-137-config",
                        "Layers",
                        l.t("Modell und Hinweise", "Modello e avvisi"),
                    )
                {
                    s.page = 7;
                }
                if row(
                    ui,
                    "kh-137-m",
                    "Calendar",
                    l.t("Monatswerte", "Valori mensili"),
                ) {
                    s.page = 4;
                }
            }
            if let Some(t) = &s.book {
                if s.exporting.is_none() {
                    let annual = self
                        .climate
                        .annual
                        .as_ref()
                        .filter(|(h, _, _)| h == &s.project_hash)
                        .map(|(_, y, _)| y);
                    let sources = s.checks.sources(&self.study, t, annual);
                    if sources.len() > 0 {
                        let label = if s.omit_references {
                            l.t("Ohne Abgleich", "Senza confronto")
                        } else {
                            l.t("Mit Abgleich", "Con confronto")
                        };
                        if row(
                            ui,
                            "kh-137-xlsx-include",
                            "compare",
                            &format!("{} · {}", label, sources.len()),
                        ) {
                            s.omit_references = !s.omit_references;
                        }
                    }
                    let data = !application
                        && !pending
                        && forms_pending.is_empty()
                        && row(
                            ui,
                            "kh-137-export",
                            "Download",
                            l.t("Berechnungen exportieren", "Esporta calcoli"),
                        );
                    let dossier = if application {
                        !pending
                            && forms_pending.is_empty()
                            && self.study.case().kh_static.as_ref().is_some_and(|cfg| {
                                cfg.application.code.is_some() || !cfg.application.sheets.is_empty()
                            })
                            && action(
                                ui,
                                "kh-137-dossier",
                                l.t("Projektmappe erstellen", "Crea dossier"),
                                "Folder",
                                true,
                            )
                    } else {
                        !pending
                            && forms_pending.is_empty()
                            && row(
                                ui,
                                "kh-137-dossier",
                                "Folder",
                                l.t("Projektmappe mit Belegen", "Dossier con allegati"),
                            )
                    };
                    if data || dossier {
                        let omit = s.omit_references;
                        let study = self.study.clone();
                        let t = t.clone();
                        s.export_error = None;
                        match work(move || {
                            let prefix = if dossier { "Dossier" } else { "Statik" };
                            let dir = store::local()
                                .join("KlimaHaus")
                                .join(format!("{prefix}-{}", store::unique()));
                            let refs = if omit {
                                Default::default()
                            } else {
                                sources.paths()?
                            };
                            let manifest = if dossier {
                                kh::dossier::export(&study, &t, &dir, l, &refs)?;
                                Some(kh::dossier::manifest_digest(&dir)?)
                            } else {
                                kh::export_checked(&study, &t, &dir, l, &refs)?;
                                None
                            };
                            Ok(Export { dir, manifest, project: store::fingerprint(&study.project) })
                        }) {
                            Ok(task) => {
                                s.exporting = Some(task);
                                ui.ctx().request_repaint();
                            }
                            Err(e) => s.export_error = Some(e),
                        }
                    }
                } else {
                    text(ui, l.t("Export läuft …", "Esportazione in corso …"));
                }

            }
        }
        if application {
            text(ui,l.t("Die Mappe umfasst alle Varianten und zugeordneten Dateien. Im Ordner Belege stehen die Prüfliste und die Formularentwürfe.","Il dossier include tutte le varianti e i documenti associati. La lista di controllo e le bozze dei moduli sono nella cartella Belege."));
            if row(
                ui,
                "kh-137-application-docs",
                "FileSpreadsheet",
                l.t("ProCasaClima und XLSX", "ProCasaClima e XLSX"),
            ) {
                s.page = 12;
            }
            if row(
                ui,
                "kh-137-application-rules",
                "ClipboardList",
                l.t("Anforderungen", "Requisiti"),
            ) {
                s.page = 10;
            }
            return;
        }
        if s.job.is_none() && !s.checks.working() {
            #[cfg(not(windows))]
            field(
                ui,
                l.t("Pfad zur Vorlage (.xlsm)", "Percorso modello (.xlsm)"),
                &mut s.template_text,
            );
            if row(
                ui,
                "kh-137-template",
                "FileSpreadsheet",
                l.t("Vorlage 1.3.7 wählen", "Seleziona modello 1.3.7"),
            ) {
                #[cfg(windows)]
                let selected = rfd::FileDialog::new()
                    .add_filter("ProCasaClima", &["xlsm"])
                    .pick_file();
                #[cfg(not(windows))]
                let selected = Some(s.template_text.trim().trim_matches('"'))
                    .filter(|p| !p.is_empty() && !p.contains("://") && !p.starts_with("//"))
                    .map(PathBuf::from);
                if let Some(file) = selected {
                    s.select(Some(file));
                    ui.ctx().request_repaint();
                }
            }
            if s.book.is_none() {
                note(ui,l.t("Lokale, leere Originalvorlage von ProCasaClima 1.3.7 wählen. Die App öffnet sie schreibgeschützt und führt keine Makros aus.","Scegliere il modello originale vuoto di ProCasaClima 1.3.7. Apertura in sola lettura senza eseguire macro."),false);
            }
        }
    }
}
fn open_dir(p: &std::path::Path) {
    let _ = Command::new(if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    })
    .arg(p)
    .spawn();
}

#[cfg(test)]
impl App {
    pub(crate) fn test_dossier_dir(&self) -> Option<&std::path::Path> {
        self.climate
            .local
            .last
            .as_ref()
            .map(|export| export.dir.as_path())
    }

    pub(crate) fn test_dossier_opened(&mut self) -> bool {
        self.climate.local.opened_index.take().is_some()
    }

    pub(crate) fn test_dossier_error(&self) -> Option<&str> {
        self.climate.local.export_error.as_deref()
    }

    pub(crate) fn test_import_view(&mut self, path: PathBuf) -> anyhow::Result<()> {
        let state = &mut self.climate.local;
        let run = state.ready.as_ref().unwrap();
        let t = state.book.as_ref().unwrap();
        let settings = Settings::for_case(&self.study.project, self.study.case());
        let source = settings.audit.evidence["doc-04"]
            .iter()
            .find(|f| f.scope == run.result.review.scope)
            .unwrap()
            .clone();
        state.handover.test_import(
            path,
            t.clone(),
            source,
            settings.reference,
            run.result.model_sha256.clone(),
        );
        Ok(())
    }
}
