use super::{frame::App, style::*};
use crate::{engine::hygro::CURVES, expertise::*, model::Lang};
use egui::{Rect, RichText, Sense, Ui, vec2};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
struct Job {
    cancel: Arc<AtomicBool>,
    index: usize,
    handle: std::thread::JoinHandle<anyhow::Result<Vec<Run>>>,
}
impl Drop for Panel {
    fn drop(&mut self) {
        if let Some(j) = &self.job {
            j.cancel.store(true, Ordering::Relaxed)
        }
    }
}
#[derive(Default)]
pub(super) struct Panel {
    tab: usize,
    layer: usize,
    depth: bool,
    rib: bool,
    search: String,
    drag: Option<usize>,
    job: Option<Job>,
    path: Option<std::path::PathBuf>,
    json: String,
    issue: String,
    check_hours: usize,
}
impl Panel {
    pub(super) fn running(&self) -> bool {
        self.job.is_some()
    }
}
impl App {
    pub(super) fn poll_expertise(&mut self, ctx: &egui::Context) {
        let Some(j) = &self.dossier.job else { return };
        ctx.request_repaint_after(std::time::Duration::from_millis(300));
        if !j.handle.is_finished() {
            return;
        }
        let j = self.dossier.job.take().unwrap();
        let l = self.lang();
        match j
            .handle
            .join()
            .unwrap_or_else(|_| Err(anyhow::anyhow!("Solver")))
        {
            Ok(r) => {
                if let Some(f) = self.study.dossiers.get_mut(j.index) {
                    if r.len() == f.scenarios.len()
                        && r.iter()
                            .zip(&f.scenarios)
                            .all(|(r, s)| r.key == stamp(&(&f.assembly, s)))
                    {
                        f.runs = r;
                        self.dirty = true;
                        self.notice(l.t("Berechnung abgeschlossen", "Calcolo completato"), false);
                        return;
                    }
                }
                self.warn(l.t(
                    "Eingaben geändert. Lauf verworfen.",
                    "Dati modificati. Calcolo scartato.",
                ))
            }
            Err(e) => self.warn(format!("{e:#}")),
        }
    }
    fn init_file(&mut self) {
        while self.study.dossiers.len() <= self.study.selected {
            let i = self.study.dossiers.len();
            self.study.dossiers.push(File::new(
                &self.study.project.cases[i],
                &self.study.project.name,
            ));
        }
    }
    pub(super) fn export_expertise(&mut self) {
        self.init_file();
        let f = &self.study.dossiers[self.study.selected];
        let dir = crate::store::local()
            .join("Gutachten")
            .join(crate::store::unique());
        if let Err(e) = std::fs::create_dir_all(&dir)
            .map_err(anyhow::Error::from)
            .and_then(|_| f.export(&dir))
        {
            self.warn(format!("{e:#}"));
            return;
        }
        self.dossier.path = Some(dir.clone());
        self.dossier.tab = 3;
        self.notice(dir.display().to_string(), false)
    }
    pub(super) fn expertise_panel(&mut self, ui: &mut Ui) {
        self.init_file();
        let l = self.lang();
        let d = &mut self.dossier;
        let f = &mut self.study.dossiers[self.study.selected];
        let before = stamp(&(&f.assembly, &f.library));
        let a = &mut f.assembly;
        if a.layers.is_empty() {
            a.layers.push(Ply::membrane())
        }
        d.layer = d.layer.min(a.layers.len() - 1);
        let p = &mut a.layers[d.layer];
        tag(
            ui,
            &format!("{} {:02}", l.t("Schicht", "Strato"), d.layer + 1),
        );
        text(ui, l.t("Name DE / IT", "Nome DE / IT"));
        ui.text_edit_singleline(&mut p.mat.name);
        text(ui, l.t("Quelle", "Fonte"));
        ui.text_edit_singleline(&mut p.mat.source);
        if let Some(sd) = &mut p.sd {
            val(ui, "sd", sd, 0.0001, 100000., 0.01, "m");
            let mut var = !p.points.is_empty();
            if ui
                .checkbox(&mut var, l.t("Feuchtevariabel", "Igrovariabile"))
                .changed()
            {
                p.points = if var {
                    vec![[30., *sd], [80., 0.5]]
                } else {
                    vec![]
                }
            }
            if var {
                note(
                    ui,
                    l.t(
                        "Nur Glaser. Stützstellen nach Feuchte aufsteigend.",
                        "Solo Glaser. Punti in ordine di umidità crescente.",
                    ),
                    true,
                );
                let mut del = None;
                for (i, pair) in p.points.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut pair[0])
                                .range(0.0..=100.)
                                .suffix(" %"),
                        );
                        ui.add(egui::DragValue::new(&mut pair[1]).speed(0.01).suffix(" m"));
                        if ui.button("−").clicked() {
                            del = Some(i)
                        }
                    });
                }
                if let Some(i) = del {
                    p.points.remove(i);
                }
                if ui.button("+ sd").clicked() {
                    p.points.push([100., 0.1]);
                }
            }
        } else {
            val(
                ui,
                l.t("Dicke", "Spessore"),
                &mut p.mm,
                0.001,
                5000.,
                0.5,
                "mm",
            );
            val(ui, "λ", &mut p.mat.lambda, 0.001, 500., 0.001, "W/mK");
            val(ui, "μ", &mut p.mat.mu, 0.1, 1000000., 0.1, "");
            val(ui, "ρ", &mut p.mat.density, 0.1, 30000., 1., "kg/m³");
            val(ui, "c", &mut p.mat.capacity, 1., 10000., 1., "J/kgK");
            note(
                ui,
                if p.mat.matching() {
                    l.t("Kennlinie zugeordnet", "Curva associata")
                } else {
                    l.t("Kennlinie für Dynamik fehlt", "Manca la curva dinamica")
                },
                !p.mat.matching(),
            );
            let mut rib = p.rib.is_some();
            if ui
                .checkbox(&mut rib, l.t("Parallelpfad", "Percorso parallelo"))
                .changed()
            {
                p.rib = if rib {
                    Some(
                        CURVES
                            .iter()
                            .map(Material::from_curve)
                            .find(|m| m.name.to_lowercase().contains("fichte"))
                            .unwrap_or_else(|| p.mat.clone()),
                    )
                } else {
                    None
                }
            }
            if let Some(r) = &mut p.rib {
                text(ui, r.title(l));
                val(
                    ui,
                    l.t("Breite", "Larghezza"),
                    &mut a.width,
                    1.,
                    9999.,
                    1.,
                    "mm",
                );
                val(
                    ui,
                    l.t("Achsmaß", "Interasse"),
                    &mut a.pitch,
                    1.,
                    10000.,
                    1.,
                    "mm",
                );
            }
            heading(ui, l.t("Materialbibliothek", "Libreria materiali"));
            if ui
                .button(l.t("Im Bauteil speichern", "Salva nell’elemento"))
                .clicked()
                && p.mat.valid()
            {
                f.library.push(p.mat.clone())
            }
            ui.text_edit_singleline(&mut d.search);
            let q = d.search.to_lowercase();
            egui::ScrollArea::vertical()
                .id_salt("mats")
                .max_height(160.)
                .show(ui, |ui| {
                    for mat in f
                        .library
                        .iter()
                        .cloned()
                        .chain(CURVES.iter().map(Material::from_curve))
                        .filter(|m| m.name.to_lowercase().contains(&q))
                    {
                        ui.horizontal(|ui| {
                            if p.rib.is_some()
                                && ui
                                    .small_button("Ⅱ")
                                    .on_hover_text(l.t(
                                        "Parallelpfad zuweisen",
                                        "Assegna al percorso parallelo",
                                    ))
                                    .clicked()
                            {
                                p.rib = Some(mat.clone())
                            }
                            if ui
                                .selectable_label(false, mat.title(l))
                                .on_hover_text(&mat.source)
                                .clicked()
                            {
                                p.mat = mat
                            }
                        });
                    }
                });
            ui.collapsing(l.t("Eigene Kennlinie", "Curva personalizzata"), |ui| {
                if ui.button(l.t("Vorlage laden", "Carica modello")).clicked() {
                    d.json =
                        serde_json::to_string_pretty(p.mat.curve.as_ref().unwrap_or(&CURVES[0]))
                            .unwrap()
                }
                ui.add(
                    egui::TextEdit::multiline(&mut d.json)
                        .code_editor()
                        .desired_rows(5),
                );
                if ui.button(l.t("JSON übernehmen", "Applica JSON")).clicked() {
                    let mat = serde_json::from_str(&d.json)
                        .ok()
                        .map(|v| Material::from_curve(&v));
                    if let Some(m) = mat.filter(Material::valid) {
                        p.mat = m;
                        d.issue.clear()
                    } else {
                        d.issue = "JSON · λ / μ / ρ / c".into()
                    }
                }
                note(ui, &d.issue, true)
            });
        }
        if before != stamp(&(&f.assembly, &f.library)) {
            self.dirty = true;
            d.path = None;
        }
    }
    pub(super) fn expertise_view(&mut self, ui: &mut Ui, r: Rect) {
        self.init_file();
        let l = self.lang();
        let i = self.study.selected;
        let d = &mut self.dossier;
        let mut area = sub(ui, r, "expert");
        let src = File::new(self.study.case(), &self.study.project.name);
        let mut copy = false;
        let mut export = false;
        let mut change = None;
        let mut compare = vec![];
        for (n, v) in self.study.dossiers.iter().enumerate() {
            compare.push((
                n,
                v.revision.clone(),
                v.assembly.u(),
                v.current()
                    .then(|| v.runs.iter().map(|r| r.peak).fold(0., f64::max)),
            ))
        }
        let f = &mut self.study.dossiers[i];
        let before = stamp(f);
        let slot = d.tab;
        let show = |ui: &mut Ui| {
            ui.horizontal_wrapped(|ui| {
                for (j, name) in [
                    l.t("Aufbau", "Strati"),
                    l.t("Klima & Simulation", "Clima e calcolo"),
                    l.t("Varianten", "Varianti"),
                    l.t("Gutachtentext", "Testo perizia"),
                ]
                .iter()
                .enumerate()
                {
                    ui.selectable_value(&mut d.tab, j, *name);
                }
            });
            ui.add_space(8.);
            let a = &mut f.assembly;
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(
                        f.title
                            .split_once(" / ")
                            .map_or(f.title.as_str(), |v| l.pair(v)),
                    )
                    .font(bold(17.))
                    .color(INK),
                );
                if a.validate().is_ok() {
                    ui.label(
                        RichText::new(format!(" U ≈ {:.3} W/(m²K)", a.u()))
                            .color(PET)
                            .font(bold(16.)),
                    );
                }
            });
            if let Err(e) = a.validate() {
                note(ui, &e.to_string(), true)
            }
            match d.tab {
                0 => {
                    ui.horizontal_wrapped(|ui| {
                        text(
                            ui,
                            l.t(
                                "Eigener Stand · außen → innen",
                                "Copia autonoma · esterno → interno",
                            ),
                        );
                        if !f.source.is_empty() && src.source != f.source {
                            note(ui, l.t("Projekt geändert", "Progetto modificato"), true)
                        }
                        if ui
                            .button(l.t("Aufbau aus Projekt ersetzen", "Sostituisci dal progetto"))
                            .clicked()
                        {
                            *a = src.assembly;
                            f.source = src.source;
                            d.layer = 0;
                        }
                    });
                    if a.layers.is_empty() {
                        a.layers.push(Ply::membrane())
                    }
                    d.layer = d.layer.min(a.layers.len() - 1);
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 74.), Sense::hover());
                    let mut x = rect.left();
                    let min = (rect.width() / a.layers.len() as f32).min(9.);
                    let sum = a
                        .layers
                        .iter()
                        .map(|p| p.mm.max(0.) as f32)
                        .sum::<f32>()
                        .max(0.01);
                    let mut moved = None;
                    for (k, p) in a.layers.iter().enumerate() {
                        let w = min
                            + (rect.width() - min * a.layers.len() as f32) * p.mm.max(0.) as f32
                                / sum;
                        let boxr = boxat(x, rect.top() + 6., w - 1., 62.);
                        ui.painter().rect_filled(
                            boxr,
                            1.,
                            if p.sd.is_some() {
                                PET
                            } else {
                                [LINE, rgb(217, 186, 148), MINT][k % 3]
                            },
                        );
                        if p.rib.is_some() {
                            ui.painter().rect_filled(
                                boxat(
                                    x,
                                    boxr.top(),
                                    w - 1.,
                                    62. * a.fraction().clamp(0., 1.) as f32,
                                ),
                                0.,
                                rgb(167, 116, 76),
                            );
                        }
                        if k == d.layer {
                            ui.painter().rect_stroke(
                                boxr,
                                1.,
                                egui::Stroke::new(2_f32, CYAN),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if w > 30. {
                            ui.painter().text(
                                boxr.center(),
                                egui::Align2::CENTER_CENTER,
                                (k + 1).to_string(),
                                bold(14.),
                                INK,
                            );
                        }
                        let resp = ui
                            .interact(boxr, ui.id().with(("ply", k)), Sense::click_and_drag())
                            .on_hover_text(p.mat.title(l));
                        if resp.clicked() {
                            d.layer = k
                        }
                        if resp.drag_started() {
                            d.drag = Some(k)
                        }
                        if resp.contains_pointer() && ui.input(|s| s.pointer.any_released()) {
                            moved = d.drag.take().map(|j| (j, k))
                        }
                        x += w;
                    }
                    if ui.input(|s| s.pointer.any_released()) {
                        d.drag = None
                    }
                    for (k, p) in a.layers.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(
                                    k == d.layer,
                                    format!("{:02}   {}", k + 1, p.mat.title(l)),
                                )
                                .clicked()
                            {
                                d.layer = k
                            }
                            if let Some(q) = &p.rib {
                                text(ui, &format!("+ {}", q.title(l)))
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    text(
                                        ui,
                                        &if p.sd.is_some() {
                                            format!(
                                                "sd {:.3} m{}",
                                                p.vapor(false, 50.),
                                                if p.points.is_empty() { "" } else { " @ 50 %" }
                                            )
                                        } else {
                                            format!(
                                                "{:.1} mm    ·    λ {:.3}    ·    μ {:.1}",
                                                p.mm, p.mat.lambda, p.mat.mu
                                            )
                                        },
                                    );
                                },
                            );
                        });
                    }
                    ui.horizontal_wrapped(|ui| {
                        let k = d.layer;
                        if a.layers.len() < 32 {
                            if ui.button(l.t("+ Schicht", "+ Strato")).clicked() {
                                let p = Ply {
                                    mat: Material::from_curve(&CURVES[0]),
                                    mm: 20.,
                                    sd: None,
                                    rib: None,
                                    points: vec![],
                                };
                                a.layers.insert(k + 1, p);
                                d.layer += 1
                            }
                            if ui.button(l.t("+ Bahn", "+ Membrana")).clicked() {
                                a.layers.insert(k + 1, Ply::membrane());
                                d.layer += 1
                            }
                            if ui.button(l.t("Duplizieren", "Duplica")).clicked() {
                                a.layers.insert(k + 1, a.layers[k].clone());
                                d.layer += 1
                            }
                        }
                        if ui.button("↑").clicked() && k > 0 {
                            moved = Some((k, k - 1))
                        }
                        if ui.button("↓").clicked() && k + 1 < a.layers.len() {
                            moved = Some((k, k + 1))
                        }
                        if ui.button(l.t("Entfernen", "Rimuovi")).clicked() && a.layers.len() > 1 {
                            a.layers.remove(k);
                            d.layer = k.min(a.layers.len() - 1)
                        }
                    });
                    if let Some((j, k)) =
                        moved.filter(|(j, k)| *j < a.layers.len() && *k < a.layers.len())
                    {
                        let p = a.layers.remove(j);
                        a.layers.insert(k, p);
                        d.layer = k;
                    }
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        heading(ui, "Glaser");
                        if a.fraction() > 0. {
                            ui.checkbox(&mut d.rib, l.t("Parallelpfad", "Percorso parallelo"));
                        }
                    });
                    if let Ok((s, m)) = a.profile(a.climate, a.month, d.rib) {
                        text(
                            ui,
                            &format!(
                                "{} {:02}   ·   {:.1} °C / {:.0} %   →   {:.1} °C / {:.0} %     ·     {:.3} g/m²",
                                l.t("Monat", "Mese"),
                                a.month,
                                a.climate.te,
                                a.climate.rh_e,
                                a.climate.ti,
                                a.climate.rh_i,
                                m.total
                            ),
                        );
                        super::glaser::pressure(ui, l, &s, &m, &mut d.depth);
                    }
                }
                1 => climate(ui, l, f, d, i),
                2 => {
                    heading(ui, l.t("Bauteilvarianten", "Varianti dell’elemento"));
                    for (n, name, u, peak) in compare {
                        ui.horizontal(|ui| {
                            if ui.selectable_label(n == i, name).clicked() {
                                change = Some(n)
                            }
                            text(
                                ui,
                                &format!(
                                    "U ≈ {u:.3} W/(m²K)   ·   Max {}",
                                    peak.map_or("–".into(), |x| format!("{x:.3} %"))
                                ),
                            );
                        });
                    }
                    if i == 0
                        && ui
                            .button(l.t(
                                "B durch Kopie von A ersetzen",
                                "Sostituisci B con una copia di A",
                            ))
                            .clicked()
                    {
                        copy = true
                    }
                    heading(
                        ui,
                        l.t(
                            "Innere Bahn · Sensitivität im Einzelmonat",
                            "Membrana interna · Sensibilità mensile",
                        ),
                    );
                    if let Some(k) = a
                        .layers
                        .iter()
                        .rposition(|p| p.sd.is_some() && p.points.is_empty())
                        .filter(|k| *k > 0)
                    {
                        text(
                            ui,
                            l.t(
                                "Gefach · trockener Start · zur Vorauswahl",
                                "Tra i travetti · stato asciutto · preselezione",
                            ),
                        );
                        for v in [2., 5., 10., 20., 50., 100.] {
                            let mut b = a.clone();
                            b.layers[k].sd = Some(v);
                            if let Ok((_, m)) = b.profile(a.climate, a.month, false) {
                                ui.horizontal(|ui| {
                                    if ui
                                        .selectable_label(
                                            a.layers[k].sd == Some(v),
                                            format!("sd {v} m"),
                                        )
                                        .clicked()
                                    {
                                        a.layers[k].sd = Some(v)
                                    }
                                    text(ui, &format!("{:.3} g/m²", m.total));
                                });
                            }
                        }
                    } else {
                        text(
                            ui,
                            l.t(
                                "Innere Bahn mit festem sd ergänzen",
                                "Inserire una membrana interna con sd fisso",
                            ),
                        )
                    }
                }
                _ => {
                    for (label, v) in [
                        (l.t("Bauteil", "Elemento"), &mut f.title),
                        (l.t("Ort", "Luogo"), &mut f.site),
                        (l.t("Auftraggeber", "Committente"), &mut f.client),
                        (l.t("Verfasser", "Redazione"), &mut f.author),
                        (l.t("Datum", "Data"), &mut f.date),
                        (l.t("Revision", "Revisione"), &mut f.revision),
                    ] {
                        ui.horizontal(|ui| {
                            ui.add_sized([138., 24.], egui::Label::new(label));
                            ui.text_edit_singleline(v);
                        });
                    }
                    for (j, name) in ["Beurteilung · DE", "Valutazione · IT"].iter().enumerate() {
                        heading(ui, name);
                        ui.add(
                            egui::TextEdit::multiline(&mut f.comments[j])
                                .desired_width(f32::INFINITY)
                                .desired_rows(4),
                        );
                    }
                    note(ui,l.t("Zwei PDF-Entwürfe mit Schichtaufbau, Glaserdiagramm und Bewertung zur fachlichen Prüfung.","Due bozze PDF con stratigrafia, diagramma di Glaser e valutazione per il riesame tecnico."),false);
                    if ui
                        .button(l.t("Beide PDF erstellen", "Genera entrambi i PDF"))
                        .clicked()
                    {
                        export = true
                    }
                    if let Some(path) = &d.path {
                        text(ui, &path.display().to_string());
                        if ui.button(l.t("Ordner öffnen", "Apri cartella")).clicked() {
                            let _ = std::process::Command::new(if cfg!(windows) {
                                "explorer.exe"
                            } else if cfg!(target_os = "macos") {
                                "open"
                            } else {
                                "xdg-open"
                            })
                            .arg(path)
                            .spawn();
                        }
                    }
                }
            }
            if !f.scenarios.is_empty() && !f.current() {
                note(
                    ui,
                    l.t(
                        "Für den Bericht alle Szenarien neu berechnen.",
                        "Ricalcolare tutti gli scenari per la relazione.",
                    ),
                    true,
                )
            }
        };
        egui::ScrollArea::vertical()
            .id_salt(("expertise", slot))
            .show(&mut area, show);
        if before != stamp(f) {
            self.dirty = true;
            d.path = None
        }
        if copy && self.study.project.cases.len() > 1 {
            let mut b = f.clone();
            b.revision = "B".into();
            if self.study.dossiers.len() == 1 {
                self.study.dossiers.push(b)
            } else {
                self.study.dossiers[1] = b
            }
            self.dirty = true;
            change = Some(1)
        }
        if let Some(j) = change {
            self.choose_case(j)
        }
        if export {
            self.export_expertise()
        }
    }
}
fn climate(ui: &mut Ui, l: Lang, f: &mut File, d: &mut Panel, index: usize) {
    let a = &mut f.assembly;
    heading(ui, l.t("Einzelmonat · Glaser", "Mese singolo · Glaser"));
    ui.horizontal(|ui| {
        text(ui, l.t("Monat", "Mese"));
        ui.add(egui::DragValue::new(&mut a.month).range(1..=12));
    });
    ui.columns(2, |u| {
        val(
            &mut u[0],
            l.t("Außen", "Esterno"),
            &mut a.climate.te,
            -80.,
            70.,
            0.1,
            "°C",
        );
        val(&mut u[0], "RH", &mut a.climate.rh_e, 0., 100., 0.1, "%");
        val(
            &mut u[1],
            l.t("Innen", "Interno"),
            &mut a.climate.ti,
            -50.,
            70.,
            0.1,
            "°C",
        );
        val(&mut u[1], "RH", &mut a.climate.rh_i, 0., 100., 0.1, "%");
        val(&mut u[0], "Rse", &mut a.rse, 0.001, 2., 0.001, "m²K/W");
        val(&mut u[1], "Rsi", &mut a.rsi, 0.001, 2., 0.001, "m²K/W");
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut a.ventilated, l.t("Hinterlüftet", "Ventilato"));
        text(ui, l.t("Deckung", "Manto"));
        ui.text_edit_singleline(&mut a.cover);
    });
    text(ui,l.t("Deckung und Luftweg über Randwerte abbilden. Keine explizite Strömung.","Rappresentare manto e ventilazione tramite condizioni al contorno. Nessun flusso d’aria esplicito."));
    val(
        ui,
        l.t("Startfeuchte", "Umidità iniziale"),
        &mut a.initial_rh,
        0.1,
        99.99,
        0.5,
        "%",
    );
    heading(ui, l.t("Stündliche Simulation", "Simulazione oraria"));
    let mut remove = None;
    for (k, s) in f.scenarios.iter_mut().enumerate() {
        egui::CollapsingHeader::new(&s.name)
            .id_salt(("scenario", k))
            .default_open(s.weather.is_empty())
            .show(ui, |ui| {
                ui.text_edit_singleline(&mut s.name);
                for (label, path) in [
                    (l.t("Außen", "Esterno"), &mut s.weather),
                    (l.t("Innen", "Interno"), &mut s.inside),
                ] {
                    ui.horizontal(|ui| {
                        text(ui, label);
                        #[cfg(windows)]
                        if ui.button("CSV…").clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("CSV", &["csv"])
                                .pick_file()
                            {
                                *path = p.display().to_string()
                            }
                        }
                        ui.add(egui::TextEdit::singleline(path).desired_width(f32::INFINITY));
                    });
                }
                ui.checkbox(
                    &mut s.bilateral,
                    l.t(
                        "Materialgrenzen beidseitig verfeinern",
                        "Raffina entrambi i lati delle interfacce",
                    ),
                );
                ui.checkbox(
                    &mut s.adaptive,
                    l.t(
                        "Adaptive Zeitschritte · längere Rechenzeit",
                        "Passi adattivi · calcolo più lungo",
                    ),
                );
                if s.adaptive {s.sdirk2=false;}
                ui.add_enabled(!s.adaptive,egui::Checkbox::new(&mut s.sdirk2,"SDIRK2 · 30 min"));
                let mut equivalent=s.equivalent_h.is_some();
                if ui.checkbox(&mut equivalent,l.t("Strahlung als äquivalente Temperatur","Radiazione come temperatura equivalente")).changed(){
                    s.equivalent_h=equivalent.then_some(13.4);
                }
                if let Some(h)=&mut s.equivalent_h{
                    val(ui,l.t("Gesamtübergang außen","Scambio totale esterno"),h,0.01,1000.,0.1," W/(m² K)");
                    text(ui,l.t("Vergleich mit Stundenendwerten. Ersetzt außen 1/Rse für diesen Lauf.","Confronto con valori di fine ora. Sostituisce 1/Rse in questa simulazione."));
                }
                ui.add(
                    egui::DragValue::new(&mut s.hours)
                        .range(1..=440000)
                        .suffix(" h"),
                );
                ui.columns(2, |u| {
                    val(
                        &mut u[0],
                        l.t("Breitengrad", "Latitudine"),
                        &mut s.lat,
                        -90.,
                        90.,
                        0.001,
                        "°",
                    );
                    val(
                        &mut u[1],
                        l.t("Längengrad", "Longitudine"),
                        &mut s.lon,
                        -180.,
                        180.,
                        0.001,
                        "°",
                    );
                    val(
                        &mut u[0],
                        l.t("Neigung", "Pendenza"),
                        &mut s.tilt,
                        0.,
                        180.,
                        1.,
                        "°",
                    );
                    val(
                        &mut u[1],
                        l.t("Azimut", "Azimut"),
                        &mut s.azimuth,
                        0.,
                        360.,
                        1.,
                        "°",
                    );
                    val(&mut u[0], "α", &mut s.absorption, 0., 1., 0.01, "");
                    val(&mut u[1], "ε", &mut s.emissivity, 0., 1., 0.01, "");
                    val(
                        &mut u[0],
                        l.t("Regenanteil", "Quota pioggia"),
                        &mut s.rain,
                        0.,
                        1.,
                        0.01,
                        "",
                    );
                });
                if ui
                    .button(l.t("Szenario löschen", "Elimina scenario"))
                    .clicked()
                {
                    remove = Some(k)
                }
            });
    }
    if let Some(k) = remove {
        f.scenarios.remove(k);
        if f.scenarios.is_empty() {
            f.runs.clear()
        }
    }
    if ui.button(l.t("+ Szenario", "+ Scenario")).clicked() {
        f.scenarios.push(Scenario {
            name: format!("{:02}", f.scenarios.len() + 1),
            ..Default::default()
        })
    }
    if let Some(j) = &d.job {
        ui.horizontal(|ui| {
            ui.spinner();
            if ui.button(l.t("Abbrechen", "Annulla")).clicked() {
                j.cancel.store(true, Ordering::Relaxed)
            }
        });
    } else if !f.scenarios.is_empty()
        && ui
            .button(l.t("Alle Szenarien berechnen", "Calcola tutti gli scenari"))
            .clicked()
    {
        let cancel = Arc::new(AtomicBool::new(false));
        let c = cancel.clone();
        let a = a.clone();
        let ss = f.scenarios.clone();
        d.job = Some(Job {
            cancel,
            index,
            handle: std::thread::spawn(move || {
                ss.iter().map(|s| dynamic::solve(&a, s, &c)).collect()
            }),
        })
    }
    if f.current() {
        if d.check_hours == 0 {
            d.check_hours = 2904;
        }
        ui.separator();
        heading(
            ui,
            l.t(
                "Konvergenz der Außenschicht",
                "Convergenza dello strato esterno",
            ),
        );
        text(ui,l.t("Prüfzeit ab Beginn je Szenario, höchstens die gesamte Laufzeit. Vier Gitterstufen und 60 / 30 / 15 Minuten.","Durata dall’inizio di ogni scenario, entro il periodo simulato. Quattro griglie e 60 / 30 / 15 minuti."));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::DragValue::new(&mut d.check_hours)
                    .range(1..=440000)
                    .suffix(" h"),
            );
            if ui.button(l.t("Gesamtdauer", "Intero periodo")).clicked() {
                d.check_hours = f.scenarios.iter().map(|s| s.hours).max().unwrap_or(1)
            }
            if d.job.is_none()
                && ui
                    .button(l.t("Konvergenz prüfen", "Verifica convergenza"))
                    .clicked()
            {
                let cancel = Arc::new(AtomicBool::new(false));
                let c = cancel.clone();
                let a = f.assembly.clone();
                let ss = f.scenarios.clone();
                let runs = f.runs.clone();
                let hours = d.check_hours;
                d.job = Some(Job {
                    cancel,
                    index,
                    handle: std::thread::spawn(move || {
                        ss.iter()
                            .zip(runs)
                            .map(|(s, r)| dynamic::check(&a, s, r, hours, &c))
                            .collect()
                    }),
                });
            }
        });
        for r in &f.runs {
            if let Some(c) = &r.control {
                text(
                    ui,
                    &format!(
                        "{} · {} {} · Δt {:.4}–{:.1} s",
                        r.name,
                        c.steps,
                        l.t("Schritte", "passi"),
                        c.min_s,
                        c.max_s
                    ),
                );
            }
            if let Some(q) = &r.refinement {
                text(ui, &r.name);
                note(ui, &q.summary(l), !q.stable());
                text(ui, &q.details(l));
                if q.hours < r.hours {
                    note(
                        ui,
                        l.t(
                            "Teilzeitraum. Keine Aussage über die gesamte Laufzeit.",
                            "Periodo parziale. Nessuna conclusione per l’intera simulazione.",
                        ),
                        true,
                    );
                }
            }
        }
        heading(
            ui,
            l.t(
                "Erste massive Schicht · Masseprozent",
                "Primo strato solido · percentuale in massa",
            ),
        );
        for r in &f.runs {
            text(
                ui,
                &format!(
                    "{}   ·   {} h   ·   Ø {:.3} %   ·   Max {:.3} %   ·   30 d {}   ·   >95 % {} h",
                    r.name,
                    r.hours,
                    r.mean,
                    r.peak,
                    r.rolling.map_or("–".into(), |x| format!("{x:.3} %")),
                    r.h95.map_or("–".into(), |n| n.to_string())
                ),
            );
        }
    }
}
