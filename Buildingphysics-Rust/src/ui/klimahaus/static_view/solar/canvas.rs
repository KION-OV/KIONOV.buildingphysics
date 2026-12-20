use super::*;
use egui::{Align2, Sense, Stroke, pos2};
use glam::DVec2;

pub(super) fn roof(
    ui: &mut Ui,
    l: Lang,
    q: &Roof,
    layout: Option<&Layout>,
    index: usize,
    move_center: bool,
) -> Option<Pt> {
    let (r, response) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            (ui.available_width() * 0.49).clamp(
                194.,
                (ui.ctx().screen_rect().height() - 512.).clamp(194., 370.),
            ),
        ),
        if move_center {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let g = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
    panel(&g, r);
    let lo = q
        .rings
        .iter()
        .flatten()
        .map(|p| p.v())
        .fold(DVec2::splat(f64::INFINITY), DVec2::min);
    let hi = q
        .rings
        .iter()
        .flatten()
        .map(|p| p.v())
        .fold(DVec2::splat(f64::NEG_INFINITY), DVec2::max);
    let center = (lo + hi) * 0.5;
    let scene = r.shrink2(vec2(21., 34.)).translate(vec2(0., 6.));
    let size = hi - lo;
    let scale =
        (scene.width() / size.x.max(1e-6) as f32).min(scene.height() / size.y.max(1e-6) as f32);
    let at =
        |p: Pt| scene.center() + vec2((p.x - center.x) as f32, (center.y - p.y) as f32) * scale;
    let line = |pts: &[Pt], color, width: f32| {
        g.add(egui::Shape::closed_line(
            pts.iter().copied().map(at).collect(),
            Stroke::new(width, color),
        ));
    };
    for ring in &q.rings {
        line(ring, INK, 1.8);
    }
    for p in &q.dormers {
        line(p, DIM, 2.4);
    }
    for side in &q.ridges {
        let n = DVec2::from_array(side.normal);
        let mut cuts = Vec::new();
        for ring in &q.rings {
            for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                let (p, u) = (a.v(), b.v());
                let (x, y) = (p.dot(n) - side.ridge, u.dot(n) - side.ridge);
                if (x < 0.) != (y < 0.) {
                    cuts.push(p.lerp(u, x / (x - y)));
                }
            }
        }
        cuts.sort_by(|p, q| p.dot(n.perp()).total_cmp(&q.dot(n.perp())));
        for pair in cuts.chunks_exact(2) {
            let points = [at(pair[0].into()), at(pair[1].into())];
            if points[0].distance(points[1]) > 1e-4 {
                g.extend(egui::Shape::dashed_line(
                    &points,
                    Stroke::new(1.45_f32, DIM),
                    6.,
                    4.,
                ));
            }
        }
    }
    if let Some(layout) = layout {
        for f in &layout.fields {
            let (color, fill) = if f.kind == Kind::Pv {
                (PET, MINT)
            } else {
                (WARM, rgb(255, 241, 222))
            };
            for a in f.modules(q.pitched()) {
                g.add(egui::Shape::convex_polygon(
                    a.into_iter().map(at).collect(),
                    fill,
                    Stroke::new(1.0_f32, color),
                ));
            }
            if f.index == index {
                line(&f.points, color, 2.5);
            }
            let p = at(f.center);
            g.rect_filled(
                Rect::from_center_size(p, vec2(48., 19.)),
                4.,
                if f.index == index { INK } else { WHITE },
            );
            g.text(
                p,
                Align2::CENTER_CENTER,
                &f.id,
                bold(11.),
                if f.index == index { WHITE } else { INK },
            );
        }
    }
    g.text(
        r.min + vec2(13., 12.),
        Align2::LEFT_TOP,
        "PV",
        bold(12.),
        PET,
    );
    g.text(
        r.min + vec2(50., 12.),
        Align2::LEFT_TOP,
        "ST",
        bold(12.),
        WARN,
    );
    if q.pitched() {
        g.text(
            r.min + vec2(86., 12.),
            Align2::LEFT_TOP,
            l.t("First gestrichelt", "Colmo tratteggiato"),
            font(12.),
            DIM,
        );
    }
    if let Some(a) = q.north {
        let p = pos2(r.right() - 34., r.top() + 25.);
        let (x, y) = a.to_radians().sin_cos();
        let d = vec2(x as f32, -(y as f32));
        g.arrow(p - d * 9., d * 18., Stroke::new(1.8_f32, INK));
        g.text(
            p + vec2(16., 0.),
            Align2::CENTER_CENTER,
            "N",
            bold(11.),
            INK,
        );
    }
    if move_center
        && response.clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        let v = (p - scene.center()) / scale;
        let c = center + DVec2::new(v.x as f64, -v.y as f64);
        return Some(((c * 1000.).round() / 1000.).into());
    }
    None
}

pub(super) fn months(ui: &mut Ui, l: Lang, b: &Balance, selected: &mut usize) {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 192.), Sense::click());
    let g = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
    panel(&g, r);
    let area = boxat(
        r.left() + 9.,
        r.top() + 39.,
        r.width() - 18.,
        r.height() - 68.,
    );
    let dx = area.width() / 12.;
    let values = |m: &kh::solar::Month| {
        if b.pv {
            [m.generated, m.direct(), m.demand]
        } else {
            [m.potential, m.thermal_used(), m.thermal_load()]
        }
    };
    let max = b
        .months
        .iter()
        .flat_map(values)
        .flatten()
        .fold(0.01, f64::max);
    let at = |v: f64| area.bottom() - area.height() * (v / max).clamp(0., 1.) as f32;
    if response.clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        *selected = (((p.x - area.left()) / dx) as usize).min(11);
    }
    let mut demand: Option<egui::Pos2> = None;
    for (i, m) in b.months.iter().enumerate() {
        let [total, used, need] = values(m);
        let x = area.left() + (i as f32 + 0.5) * dx;
        if i == *selected {
            g.rect_filled(
                boxat(
                    x - dx * 0.49,
                    area.top() - 6.,
                    dx * 0.98,
                    area.height() + 28.,
                ),
                4.,
                PAPER,
            );
        }
        for (v, c) in [(total, rgb(172, 218, 224)), (used, PET)] {
            if let Some(y) = v.map(at) {
                g.rect_filled(boxat(x - dx * 0.29, y, dx * 0.58, area.bottom() - y), 2., c);
            }
        }
        g.text(
            pos2(x, area.bottom() + 12.),
            Align2::CENTER_CENTER,
            m.month.to_string(),
            bold(12.),
            if i == *selected { PET } else { INK },
        );
        if let Some(q) = need {
            let p = pos2(x, at(q));
            if let Some(last) = demand {
                g.line_segment([last, p], Stroke::new(1.5_f32, WARM));
            }
            g.circle_filled(p, 2.9, WARN);
            demand = Some(p);
        } else {
            demand = None;
        }
    }
    g.text(
        r.min + vec2(12., 9.),
        Align2::LEFT_TOP,
        format!("{} kWh", l.num(max, 1)),
        bold(12.),
        DIM,
    );
    g.text(
        pos2(r.right() - 12., r.top() + 9.),
        Align2::RIGHT_TOP,
        l.t("Bedarf", "Fabbisogno"),
        bold(12.),
        WARN,
    );
}
