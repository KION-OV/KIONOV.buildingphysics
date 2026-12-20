use super::*;
use egui::{Align2, DragValue, Pos2, Stroke, StrokeKind, pos2};
use glam::DVec2;

pub(super) fn draw(ui: &Ui, r: Rect, l: Lang, m: &Model, a: usize, b: usize, d: &mut Draft) {
    let hi = &m.zones[b];
    let mut dashed = d
        .stairs
        .rows
        .iter()
        .filter(|o| o.floor == hi.floor)
        .map(|v| v.points.clone())
        .collect::<Vec<_>>();
    dashed.extend(
        d.cuts
            .iter()
            .enumerate()
            .filter(|(i, c)| *i != d.selected && c.upper == hi.id)
            .map(|(_, c)| c.points.clone()),
    );
    let legend = if d.cuts.is_empty() {
        l.t("Treppe", "Scala")
    } else {
        l.t("Öffnung", "Foro")
    };
    let mut state = Plane {
        point: d.point,
        drag: d.drag,
    };
    state.draw(
        ui,
        r,
        l,
        m,
        a,
        b,
        d.selected,
        legend,
        &dashed,
        &[],
        d.cuts.get_mut(d.selected).map(|c| &mut c.points),
    );
    d.point = state.point;
    d.drag = state.drag;
}
#[derive(Default)]
pub(in super::super) struct Plane {
    pub point: usize,
    drag: Option<usize>,
}
impl Plane {
    pub(in super::super) fn draw(
        &mut self,
        ui: &Ui,
        r: Rect,
        l: Lang,
        m: &Model,
        a: usize,
        b: usize,
        index: usize,
        legend: &str,
        dashed: &[Vec<Pt>],
        fixed: &[Pt],
        points: Option<&mut Vec<Pt>>,
    ) {
        let d = self;
        let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        panel(&painter, r);
        let lo = &m.zones[a];
        let hi = &m.zones[b];
        let (a0, a1) = lo.bounds();
        let (b0, b1) = hi.bounds();
        let (min, max) = (a0.min(b0), a1.max(b1));
        let delta = (max - min).max(DVec2::splat(1e-4));
        let scene = boxat(
            r.left() + 21.,
            r.top() + 46.,
            (r.width() - 42.).max(20.),
            (r.height() - 94.).max(20.),
        );
        let factor = (scene.width() / delta.x as f32).min(scene.height() / delta.y as f32);
        let center = (max + min) * 0.5;
        let at = |q: Pt| {
            let p = (q.v() - center) * factor as f64;
            scene.center() + vec2(p.x as f32, -p.y as f32)
        };
        let point = |u: Pos2| {
            let v = u - scene.center();
            let p = center + DVec2::new(v.x as f64, -v.y as f64) / factor as f64;
            Pt::from((p * 1000.).round() / 1000.)
        };
        let top = |x, color, text: &str| {
            let y = r.top() + 19.;
            stroke(&painter, pos2(x, y), pos2(x + 16., y), 2., color);
            txt(&painter, x + 23., y, text, font(12.), INK);
        };
        if a == b {
            top(r.left() + 14., SEL, &format!("R{}", a + 1));
            top(r.left() + 92., WARM, legend);
            if fixed.len() == 2 && r.width() > 298. {
                top(r.left() + 210., PET, l.t("First", "Colmo"));
            }
        } else {
            top(
                r.left() + 14.,
                PET,
                &format!("R{} {}", a + 1, l.t("unten", "sotto")),
            );
            top(
                r.left() + 117.,
                SEL,
                &format!("R{} {}", b + 1, l.t("oben", "sopra")),
            );
            if r.width() > 310. {
                top(r.left() + 218., WARM, legend);
            }
        }
        let g = painter.with_clip_rect(r.shrink(5.).intersect(ui.clip_rect()));
        let line = |pts: &[Pt], color, width: f32, dashed: bool| {
            if pts.len() < 2 {
                return;
            }
            let mut path = pts.iter().copied().map(at).collect::<Vec<_>>();
            let pen = Stroke::new(width, color);
            if dashed {
                if path.len() > 2 {
                    path.push(path[0]);
                }
                g.extend(egui::Shape::dashed_line(&path, pen, 6., 4.));
            } else {
                g.add(egui::Shape::closed_line(path, pen));
            }
        };
        line(&hi.contour, SEL, 2., false);
        if a != b {
            line(&lo.contour, PET, 1.8, true);
        }
        for pts in dashed {
            line(pts, WARM, 1.4, true)
        }
        if a == b && fixed.len() == 2 {
            line(fixed, PET, 1.8, true);
        } else if !fixed.is_empty() {
            line(fixed, WARM, 2.4, false)
        }
        let Some(points) = points else {
            middle(
                &painter,
                pos2(r.center().x, r.bottom() - 18.),
                if a == b {
                    l.t("Dachfläche", "Falda")
                } else {
                    l.t("Gemeinsame Decke", "Solaio in comune")
                },
                font(13.),
                DIM,
            );
            return;
        };
        line(points, WARM, 2.4, false);
        let label = l.t(
            "Ecke ziehen oder freie Stelle anklicken",
            "Trascinare un vertice o fare clic per inserirlo",
        );
        fit(
            &painter,
            boxat(r.left() + 10., r.bottom() - 32., r.width() - 20., 25.),
            label,
            font(12.),
            DIM,
        );
        let touch = Rect::from_min_max(
            pos2(r.left() + 4., r.top() + 32.),
            pos2(r.right() - 4., r.bottom() - 32.),
        );
        let response = ui.interact(
            touch,
            ui.id().with(("kh-void-plane", index)),
            Sense::click_and_drag(),
        );
        let closest = |p: Pos2| {
            points
                .iter()
                .enumerate()
                .map(|(i, &q)| (i, p.distance(at(q))))
                .filter(|&(_, dist)| dist < 14.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        };
        if response.drag_started() {
            d.drag = ui.input(|i| i.pointer.press_origin()).and_then(closest);
        }
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            if let Some(i) = closest(p) {
                d.point = i;
            } else if points.len() < 128 {
                d.point = (d.point + 1).min(points.len());
                points.insert(d.point, point(p));
            }
        } else if response.dragged()
            && let Some(i) = d.drag
            && i < points.len()
            && let Some(p) = response.interact_pointer_pos()
        {
            d.point = i;
            points[i] = point(touch.clamp(p));
        }
        if !response.dragged() {
            d.drag = None;
        }
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(if response.dragged() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Crosshair
            });
        }
        for (i, &p) in points.iter().enumerate() {
            let q = at(p);
            if !touch.contains(q) {
                continue;
            }
            let selected = i == d.point;
            let pen = if selected { WARM } else { INK };
            g.circle(
                q,
                if selected { 6. } else { 4. },
                WHITE,
                Stroke::new(2_f32, pen),
            );
            let pt = q + vec2(8., -10.);
            let txt = (i + 1).to_string();
            let label = Rect::from_center_size(
                pt + vec2(5., -1.),
                vec2(if i < 9 { 14. } else { 24. }, 14.),
            );
            g.rect(label, 2, WHITE, Stroke::NONE, StrokeKind::Inside);
            write(
                &g,
                label.center(),
                Align2::CENTER_CENTER,
                &txt,
                bold(10.5),
                pen,
            );
        }
    }
}
pub(super) fn coordinates(ui: &mut Ui, l: Lang, cut: &mut Cut, sel: &mut usize) {
    values(ui, l, &mut cut.points, sel);
    ui.add_space(5.);
    text(ui, l.t("Planbezug oder Notiz", "Riferimento o nota"));
    ui.add(
        egui::TextEdit::singleline(&mut cut.note)
            .char_limit(240)
            .desired_width(ui.available_width()),
    )
    .on_hover_text(&cut.note);
    ui.add_space(5.);
    text(ui,l.t("Beide Räume müssen beheizt sein. Der Ausschnitt muss in beiden Räumen innerhalb der Wände liegen.","Entrambi i locali devono essere riscaldati. Il foro deve restare entro le pareti di entrambi i locali."));
}

pub(in super::super) fn values(ui: &mut Ui, l: Lang, points: &mut Vec<Pt>, sel: &mut usize) {
    let count = points.len();
    *sel = (*sel).min(count.saturating_sub(1));
    ui.horizontal_wrapped(|ui| {
        ui.label(l.t("Ecke", "Vertice"));
        if count > 0 {
            ComboBox::from_id_salt("kh-void-point")
                .width(79.)
                .selected_text(format!("{} / {}", *sel + 1, count))
                .show_ui(ui, |ui| {
                    for i in 0..count {
                        ui.selectable_value(sel, i, (i + 1).to_string());
                    }
                });
        }
        if ui
            .add_enabled(count < 128, egui::Button::new("+"))
            .on_hover_text(l.t(
                "Nach der gewählten Ecke einfügen",
                "Inserire dopo il vertice selezionato",
            ))
            .clicked()
        {
            let p = if count == 0 {
                Pt::default()
            } else {
                Pt::from((points[*sel].v() + points[(*sel + 1) % count].v()) * 0.5)
            };
            *sel = (*sel + 1).min(count);
            points.insert(*sel, p);
        }
        if ui
            .add_enabled(count > 0, egui::Button::new("−"))
            .on_hover_text(l.t("Ecke löschen", "Eliminare vertice"))
            .clicked()
        {
            points.remove(*sel);
            *sel = (*sel).min(points.len().saturating_sub(1));
        }
    });
    if let Some(q) = points.get_mut(*sel) {
        ui.horizontal_wrapped(|ui| {
            let coord = |ui: &mut Ui, s, v: &mut f64| {
                ui.add(
                    DragValue::new(v)
                        .speed(0.005)
                        .prefix(s)
                        .min_decimals(3)
                        .max_decimals(6)
                        .suffix(" m")
                        .range(-1e7..=1e7),
                );
            };
            coord(ui, "X  ", &mut q.x);
            coord(ui, "Y  ", &mut q.y);
        });
    } else {
        text(
            ui,
            l.t(
                "Mindestens drei Punkte im Plan setzen.",
                "Posizionare almeno tre vertici nella pianta.",
            ),
        );
    }
}
