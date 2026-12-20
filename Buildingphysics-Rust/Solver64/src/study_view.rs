//! Desktop preview, background runner and local profile differences.
use super::*;
use crate::solver::convergence::{self as cv, Plan, Request, Scope, Study};
use egui::{Align2, FontId, Stroke, pos2};

pub(super) struct Browser {
    hours: usize,
    sync: bool,
    request: Option<Request>,
    focus: usize,
    radius: f64,
    preview: Option<Plan>,
    result: Option<Study>,
    open: bool,
    sensor: usize,
    channel: usize,
    row: usize,
}
impl Default for Browser {
    fn default() -> Self {
        Self {
            hours: 96,
            sync: false,
            request: None,
            focus: 0,
            radius: 100.,
            preview: None,
            result: None,
            open: false,
            sensor: 0,
            channel: 1,
            row: 0,
        }
    }
}
impl Browser {
    pub(super) fn invalidate(&mut self) {
        self.preview = None;
        self.result = None;
        self.open = false;
    }
}
const AMBER: Color32 = Color32::from_rgb(157, 74, 25);
fn status(ok: bool) -> Color32 {
    if ok { TEAL } else { AMBER }
}
impl Studio {
    pub(super) fn study_menu(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.strong("Genügt das Netz?");
        if self.p.probes.is_empty() {
            ui.small("Im Aufbau eine Messstelle setzen. Sie bleibt in allen sieben Rechnungen am selben Ort.");
            if ui.button("Zum Aufbau").clicked() {
                self.tab = 0;
            }
            return;
        }
        let mut changed = false;
        let s = &mut self.study;
        let marker = self.marker.unwrap_or(0).min(self.p.probes.len() - 1);
        let scope = if self.p.moving_front.is_some() {
            ui.label("Mitwandernde Front · drei Zielweiten");
            Scope::Front
        } else {
            let mut list = vec![("Gesamtes Netz", Scope::Whole)];
            if !self.p.zones.is_empty() {
                list.push(("Bestehende Bereiche", Scope::Zones));
            }
            if self.p.split_dimensions() == 1 {
                list.push((
                    "Streifen durch Messstelle",
                    Scope::Strip {
                        index: marker,
                        margin_mm: s.radius,
                    },
                ));
            }
            s.focus = s.focus.min(list.len() - 1);
            changed |= egui::ComboBox::from_id_salt("study-region")
                .selected_text(list[s.focus].0)
                .show_index(ui, &mut s.focus, list.len(), |i| list[i].0)
                .changed();
            match list[s.focus].1 {
                Scope::Strip { .. } => {
                    let label = &self.p.probes[marker].name;
                    ui.label(format!("{} · Ganze Tiefe", label));
                    changed |= num(ui, "Überstand in mm", &mut s.radius, 0.0..=10000., 1.);
                    Scope::Strip {
                        index: marker,
                        margin_mm: s.radius,
                    }
                }
                q => q,
            }
        };
        let axes: String = "XYZ"
            .chars()
            .take(if self.p.is_3d { 3 } else { 2 })
            .enumerate()
            .filter_map(|(i, c)| self.p.refinement_axes[i].then_some(c))
            .collect();
        ui.small(format!("Teilung in {axes} · Änderung unter Aufbau"));
        ui.horizontal_wrapped(|ui| {
            ui.label("Stunden");
            changed |= ui
                .add(egui::DragValue::new(&mut s.hours).range(1..=1_000_000))
                .changed();
            for n in [24, 96, 168] {
                if ui.selectable_label(s.hours == n, n.to_string()).clicked() {
                    changed |= s.hours != n;
                    s.hours = n;
                }
            }
        });
        if self.p.time_control.is_none() && self.p.moving_front.is_none() {
            changed |= ui
                .checkbox(&mut s.sync, "Zeitpunkte der Netze abgleichen")
                .changed();
            if s.sync {
                ui.small("Bei unterschiedlichen Zeitfolgen die sechs Vergleichsfälle mit gemeinsamen Teilungen wiederholen. Bis zu sechs zusätzliche Runden. Das Ausgangsprojekt bleibt unverändert.");
            }
        } else {
            s.sync = false;
        }
        let req = Request {
            hours: s.hours,
            scope,
        };
        if changed || s.request.is_some_and(|r| r != req) {
            s.invalidate();
        }
        s.request = Some(req);
        ui.small("Ab Beginn des Klimafensters mit eingestelltem Vorlauf. Die sieben Rechnungen bleiben getrennt vom Projektergebnis.");
        if ui.button("Aufwand prüfen").clicked() {
            match cv::preview(&self.p, req) {
                Ok(q) => s.preview = Some(q),
                Err(e) => {
                    s.invalidate();
                    self.report(format!("{e:#}"), true);
                    return;
                }
            }
        }
        if let Some(v) = &s.preview {
            egui::Grid::new("steps-preview")
                .num_columns(4)
                .spacing(vec2(12., 4.))
                .show(ui, |ui| {
                    ui.small("Stufe");
                    ui.small("Zellen");
                    ui.small("Zeit · s");
                    ui.small(if v.target_mm[0].is_some() {
                        "Ziel · mm"
                    } else {
                        "Regen · s"
                    });
                    ui.end_row();
                    for i in 0..3 {
                        ui.label(i.to_string());
                        ui.label(v.cells[i].to_string());
                        ui.label(format!("{:.2}", v.dt_s[i]));
                        ui.label(
                            v.target_mm[i]
                                .map(|w| format!("{w:.3}"))
                                .or_else(|| v.rain_s[i].map(|r| format!("{r:.2}")))
                                .unwrap_or_else(|| "–".into()),
                        );
                        ui.end_row();
                    }
                });
            ui.small(format!(
                "Vorlauf {} h · mindestens {:.2} Mio. Zellschritte",
                v.warmup,
                v.minimum_cell_steps as f64 / 1e6
            ));
            if v.target_mm[0].is_some() {
                ui.small("Zellzahlen gelten vor dem ersten Netzwechsel.");
            }
            if ui
                .button(if s.sync {
                    "Netzprüfung mit Zeitabgleich starten"
                } else {
                    "Sieben Rechnungen starten"
                })
                .clicked()
            {
                self.begin_study(req);
                return;
            }
        }
        if let Some(q) = &s.result {
            ui.colored_label(
                status(q.isolated_test_passed),
                if q.isolated_test_passed {
                    "Feinste Paare innerhalb der Grenzen"
                } else {
                    "Auflösung nicht nachgewiesen"
                },
            );
            ui.small(format!(
                "Maximal {:.3} Pp. im Netzvergleich und {:.3} Pp. im Zeitvergleich",
                q.space.fine.peak(1).abs,
                q.time.fine.peak(1).abs
            ));
            if ui.button("Abweichungen untersuchen").clicked() {
                s.open = true;
            }
        }
        ui.separator();
    }
    fn begin_study(&mut self, req: Request) {
        let coordinate = self.study.sync;
        let project = self.p.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.cancel = Some(cancel);
        self.study.result = None;
        self.study.open = false;
        self.progress = 0.;
        self.report("Zeit- und Netzprüfung vorbereiten", false);
        std::thread::spawn(move || {
            let run = if coordinate { cv::aligned } else { cv::analyze };
            let out = run(project, req, &|msg, q| {
                if flag.load(Ordering::Relaxed) {
                    bail!("Abgebrochen");
                }
                let _ = tx.send(Job::Progress(msg, q));
                Ok(())
            });
            let _ = tx.send(Job::Study(Box::new(out)));
        });
    }
    pub(super) fn complete_study(&mut self, result: Result<Study>) {
        self.cancel = None;
        self.rx = None;
        match result {
            Ok(q) => {
                self.study.sensor = q.space.fine.worst[1];
                self.study.row = 0;
                self.study.channel = 1;
                self.study.result = Some(q);
                self.study.open = true;
                self.report(
                    "Sieben Rechnungen abgeschlossen · Netz und Zeit vergleichen",
                    false,
                );
            }
            Err(e) => self.report(format!("{e:#}"), e.to_string() != "Abgebrochen"),
        }
    }
    pub(super) fn study_window(&mut self, ctx: &Context) {
        let s = &mut self.study;
        if !s.open {
            return;
        }
        let Some(q) = &s.result else {
            return;
        };
        let mut save = None;
        let mut select = None;
        egui::Window::new("Netz und Zeit · Auflösung prüfen")
            .default_size(vec2(720.,620.)).min_width(460.).open(&mut s.open)
            .collapsible(false).vscroll(true).show(ctx,|ui|{
                ui.small(format!("{} · {} h ab {} UTC · Teilung in {} · Vorlauf {} h",q.project.name,
                  q.request.hours,q.cases[0].start.format("%d.%m.%Y um %H:%M"),q.plan.axes,q.plan.warmup));
                ui.add_space(6.);
                ui.label(RichText::new(if q.isolated_test_passed{
                    "Feinste Stufen innerhalb der Prüfgrenzen"
                }else if q.final_pairs_in_limits{"Ein vollständiger Nachweis fehlt"}
                else{"Feinste Stufen weichen zu stark voneinander ab"}).strong().color(status(q.isolated_test_passed)).size(18.));
                if let Some(a)=&q.alignment {
                    ui.colored_label(status(a.synchronized),if a.synchronized{"Zeitpunkte aller Vergleichsnetze stimmen überein"}else{"Zeitabgleich unvollständig"});
                    ui.collapsing("Erste Prüfung und Wiederholungen",|ui|{
                        for (i,r) in a.rounds.iter().enumerate(){
                            let name=if i==0{"Original".into()}else{format!("Wiederholung {i}")};
                            ui.small(format!("{name} · {} angepasste Abschnitte · Raum {:.3} K / {:.3} Pp. · Zeit {:.3} K / {:.3} Pp. · {:.1} s",r.segments,r.largest_space[0],r.largest_space[1],r.largest_time[0],r.largest_time[1],r.seconds));
                        }
                    });
                }
                ui.label(if q.baseline_in_limits{
                    "Das Ausgangsprojekt liegt im direkten Vergleich innerhalb der Grenzen."
                }else{"Für das Ausgangsprojekt reicht der direkte Vergleich mit der feinsten Rechnung nicht aus."});
                ui.small("Interner Netztest · Spitzen über alle Messstellen · 0,1 K und 0,5 Prozentpunkte · Wasseraufnahme 1 % oder 0,01 g/m² bei sehr kleiner Aufnahme. Eine Übereinstimmung mit Messdaten wird hier nicht geprüft.");
                ui.separator();
                let options=[
                    ("Netz · fein",&q.space.fine,3,6),("Zeit · fein",&q.time.fine,5,6),
                    ("Ausgang → fein",&q.actual,0,6),("Netz · grob",&q.space.coarse,1,3),
                    ("Zeit · grob",&q.time.coarse,4,5)];
                egui::Grid::new("study-peaks").striped(true).spacing(vec2(16.,6.)).show(ui,|ui|{
                    for key in ["Vergleich","Stufen","ΔT · K","Δr. F. · Pp.","Δw · kg/m³","Aufnahme"]{ui.small(key);}
                    ui.end_row();
                    for (n,(title,d,_,_))in options.iter().enumerate(){
                        if ui.selectable_label(s.row==n,*title).clicked(){
                            s.row=n;s.sensor=d.worst[s.channel];
                        }
                        ui.label(format!("{} / {}",d.from,d.to));
                        for j in 0..3{
                            let m=d.peak(j);
                            let name=&q.project.probes[d.worst[j]].name;
                            let text=format!("{:.4}",m.abs);
                            let col=match j{0=>status(m.abs<=0.1),1=>status(m.abs<=0.5),_=>view::DARK};
                            if ui.link(RichText::new(text).color(col)).on_hover_text(
                                format!("{} · Stunde {} · RMSE {:.4}",name,m.hour,m.rms)).clicked(){
                                s.row=n;s.sensor=d.worst[j];s.channel=j;
                            }
                        }
                        let v=if d.uptake_abs_kg_m2==0.{"gleich".into()}
                            else{d.uptake_relative.map(|r|format!("{:.3} %",100.*r)).unwrap_or_else(||"–".into())};
                        ui.colored_label(status(d.uptake_ok),v).on_hover_text(format!("{:.5} g/m²",d.uptake_abs_kg_m2*1e3));
                        ui.end_row();
                    }
                });
                ui.small("Einen Spitzenwert anklicken, um den zugehörigen Verlauf zu sehen.");
                let (title,d,a,b)=options[s.row];
                ui.add_space(7.);
                ui.horizontal_wrapped(|ui|{
                    ui.strong(title);
                    egui::ComboBox::from_id_salt("study-point").width(145.)
                        .show_index(ui,&mut s.sensor,q.project.probes.len(),|k|&q.project.probes[k].name);
                    for (j,key)in ["Temperatur","Relative Feuchte","Wasser"].iter().enumerate(){
                        ui.selectable_value(&mut s.channel,j,*key);
                    }
                });
                differences(ui,q,d,a,b,s.sensor,s.channel);
                if ui.small_button("Messstelle im Bauteil zeigen").clicked(){select=Some(s.sensor);}
                ui.separator();
                let inter=q.mixed;
                ui.label(format!("Wechselwirkung von Netz und Zeit · {:.4} K  /  {:.4} Pp.  /  {:.4} kg/m³",
                    inter[0].peak,inter[1].peak,inter[2].peak));
                for z in &q.diagnostic{ui.colored_label(AMBER,z);}
                ui.collapsing("Schritte und Bilanzfehler",|ui|{
                    ui.small("Zeitweiten einschließlich Vorlauf. Die Bilanzen zeigen den jeweils größten Betrag im gleitenden 24-Stunden-Fenster und im Vorlauf.");
                    egui::Grid::new("study-results").striped(true).spacing(vec2(12.,5.)).show(ui,|ui|{
                        for x in ["Stufe","Zellen","Schritte","Min. / Max. s","kg/m²","J/m²","Dauer · s"]{ui.small(x);}
                        ui.end_row();
                        for c in &q.cases{
                            ui.label(&c.id);
                            ui.label(c.max_cells.to_string());ui.label((c.steps+c.antecedent).to_string());
                            ui.label(format!("{:.2} / {:.2}",c.min_dt_s,c.max_dt_s));
                            let v=&c.ledger;
                            ui.colored_label(status(v.mass_peak_kg_m2<=1e-5),format!("{:.2e}",v.mass_peak_kg_m2));
                            ui.colored_label(status(v.heat_peak_j_m2<=2.),format!("{:.2e}",v.heat_peak_j_m2));
                            ui.label(format!("{:.2}",c.seconds));ui.end_row();
                        }
                    });
                });
                ui.separator();
                ui.horizontal_wrapped(|ui|{
                    for (i,key) in ["Prüfbericht · JSON","Spitzen · CSV","Stundenwerte · CSV"].iter().enumerate(){
                        if ui.button(*key).clicked(){save=Some(i);}
                    }
                });
            });
        if let Some(i) = save
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name(["Netzpruefung.json", "Spitzen.csv", "Stundenvergleich.csv"][i])
                .save_file()
        {
            let result = match i {
                1 => q.report_csv(&path),
                2 => q.series_csv(&path),
                _ => q.save(&path),
            };
            match result {
                Ok(()) => self.report(format!("Ergebnis gespeichert · {}", path.display()), false),
                Err(e) => self.report(format!("Neue Datei wählen · {e:#}"), true),
            }
        }
        if let Some(i) = select {
            self.study.open = false;
            self.pick_probe(i);
        }
    }
}
fn differences(
    ui: &mut Ui,
    q: &Study,
    pair: &cv::Pair,
    a: usize,
    b: usize,
    sensor: usize,
    column: usize,
) {
    let high = &pair.by_probe[sensor][column];
    let unit = ["K", "Pp.", "kg/m³"][column];
    let threshold = [Some(0.1_f64), Some(0.5), None][column];
    ui.small(format!(
        "{} minus {} · maximale Differenz {:.5} {} in Stunde {} · RMSE {:.5} {}",
        pair.to, pair.from, high.abs, unit, high.hour, high.rms, unit
    ));
    let n = q.request.hours;
    let (response, paint) =
        ui.allocate_painter(vec2(ui.available_width(), 169.), egui::Sense::hover());
    let plot = egui::Rect::from_min_max(
        response.rect.min + vec2(71., 11.),
        response.rect.max - vec2(16., 28.),
    );
    if plot.width() < 64. {
        return;
    }
    let extent = high.abs.max(threshold.unwrap_or(0.) * 0.1).max(0.00001) * 1.1;
    let x = |i: usize| plot.left() + plot.width() * ((i as f32 + 0.5) / n as f32);
    let y = |v: f64| plot.center().y - 0.5 * plot.height() * (v / extent) as f32;
    let delta = |i| q.cases[b].value(sensor, column, i) - q.cases[a].value(sensor, column, i);
    let line = |v, color| {
        paint.line_segment(
            [pos2(plot.left(), y(v)), pos2(plot.right(), y(v))],
            Stroke::new(1_f32, color),
        );
    };
    paint.rect_filled(plot, 2., Color32::from_rgb(245, 248, 247));
    for v in [-extent, 0., extent] {
        line(v, view::GRID);
        paint.text(
            pos2(plot.left() - 6., y(v)),
            Align2::RIGHT_CENTER,
            if v.abs() < 0.001 && v != 0. {
                format!("{v:.1e}")
            } else {
                format!("{v:.3}")
            },
            FontId::monospace(11.),
            view::DARK,
        );
    }
    if let Some(t) = threshold.filter(|v| *v <= extent) {
        for v in [-t, t] {
            line(v, AMBER);
        }
    }
    let stride = n.div_ceil((plot.width() as usize).max(1));
    let mut previous = None;
    for start in (0..n).step_by(stride) {
        let end = (start + stride).min(n);
        let mut low = (start, delta(start));
        let mut top = low;
        for i in start + 1..end {
            let d = delta(i);
            if d < low.1 {
                low = (i, d);
            }
            if d > top.1 {
                top = (i, d);
            }
        }
        if low.0 > top.0 {
            std::mem::swap(&mut low, &mut top);
        }
        for (i, d) in [low, top] {
            let here = pos2(x(i), y(d));
            if let Some(last) = previous {
                paint.line_segment([last, here], Stroke::new(1.6_f32, TEAL));
            }
            previous = Some(here);
        }
    }
    let ix = response
        .hover_pos()
        .map(|pos| (((pos.x - plot.left()) / plot.width()).clamp(0., 1.) * n as f32) as usize)
        .unwrap_or(high.hour - 1)
        .min(n - 1);
    let pick = pos2(x(ix), y(delta(ix)));
    paint.line_segment(
        [pos2(pick.x, plot.top()), pos2(pick.x, plot.bottom())],
        Stroke::new(1_f32, view::DARK),
    );
    paint.circle_filled(pick, 4., view::DARK);
    let stamp = |i: usize| q.cases[b].start + chrono::Duration::hours(i as i64 + 1);
    for (i, align) in [(0, Align2::LEFT_TOP), (n - 1, Align2::RIGHT_TOP)] {
        if n > 1 || i == 0 && align == Align2::LEFT_TOP {
            paint.text(
                pos2(x(i), plot.bottom() + 6.),
                align,
                stamp(i).format("%d.%m.%Y %H:%M").to_string(),
                FontId::proportional(11.),
                view::DARK,
            );
        }
    }
    ui.label(format!(
        "{} UTC · {:.5} → {:.5} {} · Δ {:+.5} {}",
        stamp(ix).format("%d.%m.%Y %H:%M"),
        q.cases[a].value(sensor, column, ix),
        q.cases[b].value(sensor, column, ix),
        ["°C", "%", "kg/m³"][column],
        delta(ix),
        unit
    ));
}
