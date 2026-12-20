use super::*;
use egui::{Align2, Color32, Pos2, Stroke, vec2};
#[derive(Clone, Copy)]
struct Frame {
    center: Pt,
    w: f64,
    h: f64,
}
impl Frame {
    fn fit(plot: &Plot, rings: &[Vec<Pt>]) -> Self {
        let mut min = Pt {
            x: f64::INFINITY,
            y: f64::INFINITY,
        };
        let mut max = Pt {
            x: f64::NEG_INFINITY,
            y: f64::NEG_INFINITY,
        };
        for p in rings
            .iter()
            .flatten()
            .chain(&plot.boundary)
            .chain(plot.areas.iter().flat_map(|a| &a.ring))
        {
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
        }
        let margin = if plot.boundary.len() < 3 { 2.25 } else { 1.18 };
        Self {
            center: Pt {
                x: (min.x + max.x) * 0.5,
                y: (min.y + max.y) * 0.5,
            },
            w: ((max.x - min.x) * margin).max(1.),
            h: ((max.y - min.y) * margin).max(1.),
        }
    }
    fn transform(&self, r: Rect) -> Transform {
        Transform {
            origin: r.center(),
            center: self.center,
            scale: (f64::from(r.width()) / self.w).min(f64::from(r.height()) / self.h),
        }
    }
}
#[derive(Clone, Copy)]
struct Transform {
    origin: Pos2,
    center: Pt,
    scale: f64,
}
impl Transform {
    fn at(&self, p: Pt) -> Pos2 {
        self.origin
            + vec2(
                ((p.x - self.center.x) * self.scale) as f32,
                ((self.center.y - p.y) * self.scale) as f32,
            )
    }
    fn point(&self, u: Pos2) -> Pt {
        let d = u - self.origin;
        let snap = |v: f64| (v * 1000.).round() / 1000.;
        Pt {
            x: snap(self.center.x + f64::from(d.x) / self.scale),
            y: snap(self.center.y - f64::from(d.y) / self.scale),
        }
    }
}
#[derive(Default)]
pub(super) struct Map {
    frame: Option<Frame>,
    drag: Option<(usize, Transform)>,
    adding: bool,
}
fn fill(role: kh::parcel::Role, s: Option<Spec>) -> Color32 {
    use kh::parcel::Role::*;
    match (role, s.map(|s| s.kind)) {
        (Excluded, _) => PALE,
        (_, Some(8..=13)) => rgb(191, 227, 202),
        (_, Some(14)) => rgb(231, 243, 224),
        (Projection | Roof, _) => rgb(201, 235, 240),
        _ => rgb(250, 229, 199),
    }
}
impl Map {
    pub(super) fn clear_drag(&mut self) {
        self.drag = None;
        self.adding = false;
    }
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        p: &mut Plot,
        rings: &[Vec<Pt>],
        layout: Option<&Layout>,
        sel: usize,
    ) -> bool {
        let mut changed = false;
        let w = ui.available_width();
        let height = (ui.clip_rect().height() * 0.49).clamp(154., 332.);
        let (r, response) = ui.allocate_exact_size(vec2(w, height), egui::Sense::click_and_drag());
        let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        painter.rect_filled(r, 8, PAPER);
        let frame = self.frame.get_or_insert_with(|| Frame::fit(p, rings));
        let z = frame.transform(r.shrink(8.));
        let poly = |v: &[Pt], colour: Color32, width: f32, fill: Option<Color32>| {
            let pts = v.iter().map(|q| z.at(*q)).collect::<Vec<_>>();
            if pts.len() > 2 {
                if let Some(c) = fill {
                    crate::ui::building::outline(&painter, &pts, c)
                }
                painter.add(egui::Shape::closed_line(pts, Stroke::new(width, colour)));
            } else if pts.len() == 2 {
                painter.line_segment([pts[0], pts[1]], Stroke::new(width, colour));
            }
        };
        if let Some(layout) = layout {
            let mut list = layout.parts.iter().collect::<Vec<_>>();
            let envelope = |shape: &kh::parcel::Part| {
                let v = &shape.geometry.outer;
                v.iter()
                    .zip(v.iter().cycle().skip(1))
                    .map(|(a, b)| a.x * b.y - a.y * b.x)
                    .sum::<f64>()
                    .abs()
            };
            list.sort_by(|a, b| envelope(b).total_cmp(&envelope(a)));
            for a in &list {
                poly(&a.geometry.outer, DIM, 1., Some(fill(a.role, a.spec)))
            }
            let mut labels: Vec<Rect> = Vec::new();
            for a in list {
                let center = z.at(a.geometry.center);
                let label = Rect::from_center_size(center, vec2(40., 18.));
                if !labels.iter().any(|q| q.intersects(label)) && r.contains_rect(label) {
                    painter.rect_filled(label, 3, WHITE);
                    painter.text(center, Align2::CENTER_CENTER, &a.id, bold(11.), INK);
                    labels.push(label);
                }
            }
        } else {
            for a in &p.areas {
                poly(&a.ring, WARM, 1.3, None)
            }
        }
        for ring in rings {
            poly(ring, PET, 1.5, None)
        }
        poly(&p.boundary, INK, 1.5, None);
        let ring = controls::ring(p, sel);
        poly(ring, PET, 2.4, None);
        let mut nearby = None;
        let pos = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos());
        if let Some(u) = pos {
            nearby = ring
                .iter()
                .enumerate()
                .map(|(i, q)| (i, z.at(*q).distance(u)))
                .filter(|(_, d)| *d < 10.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i);
        }
        for (i, q) in ring.iter().enumerate() {
            let at = z.at(*q);
            let active = nearby == Some(i) || self.drag.is_some_and(|(v, _)| v == i);
            painter.circle(
                at,
                if active { 6.5 } else { 4.5 },
                if active { ICE } else { WHITE },
                Stroke::new(1.8_f32, PET),
            );
            if ring.len() <= 12 || active {
                painter.text(
                    at + vec2(7., -4.),
                    Align2::LEFT_BOTTOM,
                    format!("{}", i + 1),
                    font(11.),
                    INK,
                );
            }
        }
        edge(&painter, r, 8, LINE);
        let add = self.adding || ring.len() < 3;
        if response.drag_started() {
            let at = ui.input(|i| i.pointer.press_origin()).or(pos);
            self.drag = at.and_then(|a| {
                ring.iter()
                    .enumerate()
                    .map(|(i, q)| (i, z.at(*q).distance(a)))
                    .filter(|(_, d)| *d < 11.)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(n, _)| (n, z))
            });
        }
        if response.dragged()
            && let Some((i, t)) = self.drag
            && let Some(u) = pos
            && let Some(q) = ring.get_mut(i)
        {
            let pt = t.point(u);
            changed |= *q != pt;
            *q = pt;
        }
        if response.dragged() && self.drag.is_none() && !add {
            let delta = response.drag_delta();
            frame.center.x -= f64::from(delta.x) / z.scale;
            frame.center.y += f64::from(delta.y) / z.scale;
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if !response.dragged() {
            self.drag = None
        }
        if response.hovered() {
            if nearby.is_some() || self.drag.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab)
            } else if add {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair)
            }
            if let Some(u) = pos {
                let q = z.point(u);
                let s = format!("X {}   Y {} m", l.num(q.x, 3), l.num(q.y, 3));
                let at = r.left_bottom() + vec2(6., -3.);
                painter.rect_filled(
                    Rect::from_min_size(at - vec2(2., 16.), vec2(190., 17.)),
                    3,
                    WHITE,
                );
                painter.text(at, Align2::LEFT_BOTTOM, s, font(11.), DIM);
            }
        }
        if response.clicked()
            && nearby.is_none()
            && add
            && ring.len() < 128
            && let Some(u) = pos
        {
            ring.push(z.point(u));
            changed = true;
            self.adding = true;
        }
        let mut fit = false;
        ui.horizontal_wrapped(|ui| {
            if ring.len() >= 3 {
                ui.checkbox(&mut self.adding, l.t("Punkte setzen", "Aggiungi vertici"));
            } else {
                ui.label(l.t("Punkte setzen", "Aggiungi vertici"));
            }
            if !ring.is_empty() && ui.button(l.t("Letzter zurück", "Annulla ultimo")).clicked() {
                ring.pop();
                changed = true
            }
            fit = ui.button(l.t("Einpassen", "Adatta")).clicked();
            if ui
                .button("+")
                .on_hover_text(l.t("Vergrößern", "Ingrandisci"))
                .clicked()
                && z.scale < 5000.
            {
                frame.w /= 1.6;
                frame.h /= 1.6;
            }
            if ui
                .button("−")
                .on_hover_text(l.t("Verkleinern", "Riduci"))
                .clicked()
                && frame.w < 4e7
            {
                frame.w *= 1.6;
                frame.h *= 1.6;
            }
        });
        text(ui,l.t("Eckpunkte ziehen oder unter Punkte in Metern eingeben. Auf freier Fläche den Plan verschieben.",
            "Trascina i vertici o inseriscili in metri in Vertici. Trascina lo sfondo per spostare la pianta."));
        if fit {
            self.frame = None
        }
        changed
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metres_and_screen_axes_agree_after_resizing() {
        let frame = Frame {
            center: Pt { x: 1234., y: -323. },
            w: 27.,
            h: 13.,
        };
        for (w, h) in [(281., 207.), (742., 332.)] {
            let z = frame.transform(Rect::from_min_size(egui::pos2(35., 132.), vec2(w, h)));
            let p = Pt {
                x: 1231.528,
                y: -319.372,
            };
            assert!(z.at(p).y < z.origin.y);
            assert!(z.at(p).x < z.origin.x);
            assert_eq!(z.point(z.at(p)), p);
        }
    }
}
