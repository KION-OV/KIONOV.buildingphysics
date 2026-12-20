//! Native shortcuts to the physical detail, points and balances.
use super::*;
use egui::{Align2, FontId, Stroke, pos2};
use std::path::PathBuf;

fn example_file(filename: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors()
        .skip(1)
        .take(3)
        .map(|dir| dir.join("Balkenkopf").join(filename))
        .find(|f| f.is_file())
}
impl Studio {
    pub(super) fn detail_menu(&mut self, ui: &mut Ui) {
        let mut open = None;
        let mut result = None;
        ui.menu_button("Balkenkopf", |ui| {
            ui.set_min_width(265.);
            ui.small("Aufbau in eigenem Fenster öffnen");
            ui.separator();
            ui.menu_button("Berechnete Felder · 96 h",|ui|{
                ui.set_min_width(245.);
                ui.set_max_width(320.);
                ui.add(egui::Label::new(egui::RichText::new(
                    "Stündliche Messstellen und 12-Stunden-Felder. Start aus den Projektwerten, ohne Vorlauf. Die Langzeitprüfung steht im Bericht."
                ).small()).wrap());
                for (title, items) in [
                    ("DTU · Südwest G4",&[("Balken 2D","G4-2d"),("Detail 3D","G4-3d")][..]),
                    ("DTU · Nordost G13",&[("Balken 2D","G13-2d"),("Detail 3D","G13-3d")][..]),
                    ("Venedig Lido · Szenario 2024",&[("Südwest 3D","SW-3d"),("Nordost 3D","NE-3d")][..])
                ]{
                    ui.separator();
                    ui.strong(title);
                    ui.horizontal_wrapped(|ui|{
                        for &(label,key) in items{
                            let filename=format!("Ansicht-{key}.json");
                            let file=example_file(&filename);
                            if ui.add_enabled(file.is_some(),egui::Button::new(label))
                                .on_hover_text(&filename)
                                .on_disabled_hover_text("Ergebnisdatei ist in diesem Ordner nicht verfügbar")
                                .clicked(){
                                    result=file;
                                    ui.close_menu();
                                }
                        }
                    });
                }
            });
            ui.separator();
            for group in crate::collection::GROUPS {
                ui.menu_button(group.title, |ui| {
                    ui.set_min_width(310.);
                    ui.set_max_width(365.);
                    ui.add(egui::Label::new(egui::RichText::new(group.note).small()).wrap());
                    for row in group.rows {
                        ui.separator();
                        ui.strong(row.title);
                        ui.horizontal_wrapped(|ui| {
                            for &(label, key, _) in row.items {
                                let path = example_file(&format!("{key}.hygro.json"));
                                if ui
                                    .add_enabled(path.is_some(), egui::Button::new(label))
                                    .on_hover_text(format!("{} h · {key}.hygro.json", row.hours))
                                    .on_disabled_hover_text(
                                        "Projekt fehlt am Speicherort der Anwendung",
                                    )
                                    .clicked()
                                {
                                    open = path;
                                    ui.close_menu();
                                }
                            }
                        });
                    }
                });
            }
            ui.separator();
            ui.small("Lange Zeitreihen lassen sich unter Klima eingrenzen.");
        });
        if let Some(file) = result {
            let launch = || -> Result<()> {
                std::process::Command::new(std::env::current_exe()?)
                    .arg("--open-result")
                    .arg(file)
                    .spawn()?;
                Ok(())
            };
            if let Err(e) = launch() {
                self.report(
                    format!("Ergebnis konnte nicht geöffnet werden · {e:#}"),
                    true,
                );
            }
        }
        if let Some(file) = open {
            let launch = || -> Result<()> {
                Project::read(&file)?;
                std::process::Command::new(std::env::current_exe()?)
                    .arg(file)
                    .spawn()?;
                Ok(())
            };
            if let Err(e) = launch() {
                self.report(
                    format!("Projekt konnte nicht geöffnet werden · {e:#}"),
                    true,
                );
            }
        }
    }
    pub(super) fn pick_probe(&mut self, index: usize) {
        let Some(p) = self.p.probes.get(index) else {
            self.marker = None;
            return;
        };
        let ijk: [usize; 3] = std::array::from_fn(|a| {
            self.p.axes[a]
                .partition_point(|x| *x <= p.xyz[a])
                .saturating_sub(1)
                .min(self.p.axes[a].len() - 2)
        });
        self.z = ijk[2];
        let z = &self.p.axes[2];
        self.fraction = ((p.xyz[2] - z[self.z]) / (z[self.z + 1] - z[self.z])).clamp(0., 0.99999);
        self.cell = crate::project::cell_index(self.p.shape(), ijk);
        self.brush = Brush::Select;
        self.marker = Some(index);
        self.view3 = false;
        self.cut = true;
    }
    pub(super) fn probe_bar(&mut self, ui: &mut Ui) {
        if self.p.probes.is_empty() {
            return;
        }
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(self.marker.is_none(), "Zelle")
                .clicked()
            {
                self.marker = None;
            }
            for (i, p) in self.p.probes.iter().enumerate() {
                if ui
                    .selectable_label(self.marker == Some(i), &p.name)
                    .on_hover_text(format!(
                        "Schnitt bei x {:.1} · y {:.1} · z {:.1} mm",
                        1000. * p.xyz[0],
                        1000. * p.xyz[1],
                        1000. * p.xyz[2]
                    ))
                    .clicked()
                {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            self.pick_probe(i);
        }
        if let Some(p) = self.marker.and_then(|i| self.p.probes.get(i)) {
            let label = if let Some(axis) = p.cylinder_axis {
                format!("{} · Bohrkern {}", p.name, ["X", "Y", "Z"][axis])
            } else {
                p.name.clone()
            };
            ui.small(format!(
                "{} · Mitte {:.1} / {:.1} / {:.1} mm · Messvolumen {:.1} × {:.1} × {:.1} mm",
                label,
                p.xyz[0] * 1000.,
                p.xyz[1] * 1000.,
                p.xyz[2] * 1000.,
                p.size[0] * 1000.,
                p.size[1] * 1000.,
                p.size[2] * 1000.
            ));
        }
    }
    pub(super) fn check_bridges(&mut self, ui: &mut Ui) {
        if !ui.button("Vier Wärmebrücken nach ISO 10211").clicked() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.report("Stationäre Wärmebrücken auf mehreren Netzen", false);
        std::thread::spawn(move || {
            let report = crate::validation::bridges::all().map(|value| {
                let mut out = serde_json::Map::new();
                for v in value["cases"].as_array().unwrap() {
                    let mut row = v.clone();
                    let last = v["meshes"].as_array().unwrap().last().unwrap();
                    let dt = last["max_abs_error_k"].as_f64().unwrap_or_else(|| {
                        (last["exterior_max_c"].as_f64().unwrap()
                            - v["reference_c"].as_f64().unwrap())
                        .abs()
                    });
                    let dq = last["max_relative_error"].as_f64().or_else(|| {
                        last["heat_flow_w"]
                            .as_f64()
                            .map(|q| (q / v["reference_w"].as_f64().unwrap() - 1.).abs())
                    });
                    let detail =
                        dq.map_or_else(String::new, |v| format!(" · Wärmestrom {:.4} %", 100. * v));
                    row["summary"] =
                        serde_json::json!(format!("Feinstes Netz · ΔT {dt:.4} K{detail}"));
                    out.insert(v["name"].as_str().unwrap().into(), row);
                }
                serde_json::Value::Object(out)
            });
            let _ = tx.send(Job::Verified(report));
        });
    }
}

pub(super) fn trace_plot(ui: &mut Ui, o: &Outcome, marker: usize, field: FieldView, frame: usize) {
    let series = &o.readings;
    if series.len() < 2 || marker >= o.project.probes.len() {
        return;
    }
    let n = series.len();
    let q = match field {
        FieldView::Temperature => 0,
        FieldView::Water => 2,
        _ => 1,
    };
    let axis = |i: usize| series[i].values[marker][q];
    let (lo, hi) = (0..n)
        .map(axis)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
            (a.min(x), b.max(x))
        });
    let range = (hi - lo).max(0.01);
    let label = &o.project.probes[marker].name;
    ui.label(format!("{label} · {} · Stundenwerte", field.label()));
    let (r, p) = ui.allocate_painter(vec2(ui.available_width(), 128.), egui::Sense::hover());
    let rect = egui::Rect::from_min_max(r.rect.min + vec2(60., 9.), r.rect.max - vec2(12., 28.));
    if rect.width() < 16. {
        return;
    }
    let text = |pos, align, v: String| p.text(pos, align, v, FontId::proportional(11.), view::DARK);
    let x = |i: usize| rect.left() + rect.width() * i as f32 / (n - 1) as f32;
    let y = |v: f64| rect.bottom() - rect.height() * ((v - lo) / range) as f32;
    for z in [lo, lo + range * 0.5, lo + range] {
        let yp = y(z);
        p.line_segment(
            [pos2(rect.left(), yp), pos2(rect.right(), yp)],
            Stroke::new(1_f32, Color32::from_gray(211)),
        );
        text(
            pos2(rect.left() - 6., yp),
            Align2::RIGHT_CENTER,
            format!("{z:.2}"),
        );
    }
    // Preserve extrema and chronological order even in a 30-year series.
    let stride = n.div_ceil(rect.width() as usize);
    let mut line = vec![];
    for first in (0..n).step_by(stride) {
        let last = (first + stride).min(n);
        let (mut min, mut max) = (first, first);
        for j in first + 1..last {
            if axis(j) < axis(min) {
                min = j;
            }
            if axis(j) > axis(max) {
                max = j;
            }
        }
        let mut order = [first, min, max, last - 1];
        order.sort_unstable();
        let mut prior = None;
        for i in order {
            if prior != Some(i) {
                line.push(pos2(x(i), y(axis(i))));
            }
            prior = Some(i);
        }
    }
    p.add(egui::Shape::line(line, Stroke::new(1.45_f32, TEAL)));
    for (i, align) in [(0, Align2::LEFT_TOP), (n - 1, Align2::RIGHT_TOP)] {
        text(
            pos2(x(i), rect.bottom() + 6.),
            align,
            series[i].end.format("%d.%m.%Y %H h").to_string(),
        );
    }
    let index = if let Some(cursor) = r.hover_pos() {
        (((cursor.x - rect.left()) / rect.width()).clamp(0., 1.) * (n - 1) as f32).round() as usize
    } else {
        series
            .partition_point(|s| s.end < o.frames[frame].time)
            .min(n - 1)
    };
    let pos = pos2(x(index), y(axis(index)));
    p.line_segment(
        [pos2(pos.x, rect.top()), pos2(pos.x, rect.bottom())],
        Stroke::new(1_f32, view::DARK),
    );
    p.circle_filled(pos, 3.8, view::DARK);
    ui.small(format!(
        "{} UTC · {:.3} {}",
        series[index].end.format("%d.%m.%Y %H:%M"),
        axis(index),
        field.unit()
    ));
}
