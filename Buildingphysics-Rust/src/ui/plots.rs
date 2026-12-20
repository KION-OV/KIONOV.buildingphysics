//! Plots share real quantities and units with the corresponding exports.
use super::style::*;
use crate::{engine::light::Map, model::Lang};
use egui::*;

pub fn graph(
    ui: &Ui,
    r: Rect,
    language: Lang,
    header: &str,
    unit: &str,
    series: &[(&str, &[f64], Color32)],
    labels: &[String],
    mark: Option<usize>,
    bars: bool,
    key: &str,
) -> Option<usize> {
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    panel(&p, r);
    fit(
        &p,
        boxat(r.left() + 18., r.top() + 10., r.width() - 100., 24.),
        header,
        bold(14.),
        INK,
    );
    right(&p, r.right() - 18., r.top() + 22., unit, font(12.), DIM);
    let mut x = r.left() + 20.;
    if series.len() > 1 {
        for (label, _, col) in series {
            p.circle_filled(pos2(x, r.top() + 50.), 4., *col);
            txt(&p, x + 9., r.top() + 50., label, font(11.5), DIM);
            x += label.chars().count() as f32 * 6.9 + 33.
        }
    }
    let maxn = series.iter().map(|(_, a, _)| a.len()).max().unwrap_or(0);
    if maxn == 0 {
        return None;
    }
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for (_, values, _) in series {
        for &v in values.iter() {
            if v.is_finite() {
                min = min.min(v);
                max = max.max(v)
            }
        }
    }
    if !min.is_finite() {
        return None;
    }
    if bars {
        min = min.min(0.);
        max = max.max(0.)
    }
    if (max - min).abs() < 1e-8 {
        min -= 0.5;
        max += 0.5
    }
    let span = max - min;
    if !bars {
        min -= 0.08 * span;
        max += 0.08 * span
    }
    let top = if series.len() > 1 { 74. } else { 51. };
    let rect = Rect::from_min_max(r.min + vec2(65., top), r.max - vec2(24., 38.));
    if rect.height() < 20. || rect.width() < 36. {
        return None;
    }
    let step = rect.width() / maxn as f32;
    let at = |i: usize, v: f64| {
        pos2(
            rect.left() + (i as f32 + 0.5) * step,
            rect.bottom() - rect.height() * ((v - min) / (max - min)) as f32,
        )
    };
    let ticks = (rect.height() / 45.).round().clamp(2., 5.) as usize;
    for i in 0..=ticks {
        let v = min + (max - min) * i as f64 / ticks as f64;
        let y = at(0, v).y;
        line(&p, rect, y);
        right(
            &p,
            rect.left() - 9.,
            y,
            language.num(
                v,
                if span > 20. {
                    0
                } else if span < 2. {
                    2
                } else {
                    1
                },
            ),
            font(11.),
            DIM,
        )
    }
    let response = ui
        .interact(rect, ui.id().with(key), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Crosshair);
    let ind = response
        .hover_pos()
        .or(response.interact_pointer_pos())
        .map(|pt| (((pt.x - rect.left()) / step) as usize).min(maxn - 1));
    let selected = ind.or(mark.filter(|i| *i < maxn));
    if let Some(k) = selected {
        let x = at(k, min).x;
        stroke(&p, pos2(x, rect.top()), pos2(x, rect.bottom()), 1.2, DIM)
    }
    let many = series.len();
    for (index, (_, values, col)) in series.iter().enumerate() {
        if bars {
            let w = (step * 0.68 / many as f32).min(60.);
            for (i, &v) in values.iter().enumerate().filter(|(_, v)| v.is_finite()) {
                let a = at(i, v) + vec2((index as f32 - many as f32 * 0.5) * w, 0.);
                let b = pos2(a.x + w - 1., at(i, 0.).y);
                p.rect_filled(Rect::from_two_pos(a, b), 3, *col);
            }
        } else {
            let points: Vec<_> = values
                .iter()
                .enumerate()
                .filter(|(_, v)| v.is_finite())
                .map(|(i, &v)| at(i, v))
                .collect();
            if points.len() > 1 {
                p.add(Shape::line(points.clone(), Stroke::new(2_f32, *col)));
            }
            if points.len() <= 16 {
                for pt in points {
                    p.circle(pt, 3.8, WHITE, Stroke::new(1.7_f32, *col));
                }
            }
        }
        if let Some(k) = selected {
            if let Some(&v) = values.get(k) {
                if v.is_finite() {
                    let a = at(k, v);
                    p.circle(a, 4., *col, Stroke::new(1.5_f32, WHITE));
                }
            }
        }
    }
    let label_width = if key=="ham-cell" {106.}else{52.};
    let stride = maxn.div_ceil((rect.width() / label_width).max(1.) as usize);
    for i in (0..maxn).step_by(stride) {
        let s = labels
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("{}", i + 1));
        middle(&p, at(i, min) + vec2(0., 19.), s, font(11.), DIM)
    }
    if let Some(k) = ind {
        let s = labels
            .get(k)
            .cloned()
            .unwrap_or_else(|| format!("{}", k + 1));
        response.clone().on_hover_ui(|ui| {
            ui.strong(s);
            for (legend, v, col) in series {
                if let Some(&y) = v.get(k) {
                    ui.colored_label(*col, format!("{legend}  {} {unit}", language.num(y, 2)));
                }
            }
        });
    }
    if response.dragged() || response.clicked() {
        ind
    } else {
        None
    }
}

pub fn scale(t: f64) -> Color32 {
    let c = [
        [29., 60., 108.],
        [18., 126., 153.],
        [91., 193., 191.],
        [239., 218., 138.],
        [231., 140., 69.],
        [167., 56., 42.],
    ];
    let f = (t.clamp(0., 1.) * 5.).min(4.999999);
    let i = f as usize;
    let v = |k: usize| (c[i][k] + (c[i + 1][k] - c[i][k]) * (f - i as f64)) as u8;
    rgb(v(0), v(1), v(2))
}
pub fn heatmap(
    ui: &Ui,
    r: Rect,
    map: &Map,
    selected: &mut usize,
    lang: Lang,
    label: &str,
    unit: &str,
    fmt: usize,
    key: &str,
    axes: Option<(&[f64], &[f64], bool)>,
) {
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    panel(&p, r);
    let (lo, _, hi) = map.stats();
    if map.cols == 0 || map.rows == 0 || map.values.is_empty() {
        return;
    }
    let cell = (*selected).min(map.values.len() - 1);
    let range = (hi - lo).max(1e-8);
    fit(
        &p,
        boxat(r.left() + 18., r.top() + 12., r.width() - 150., 25.),
        label,
        bold(14.),
        INK,
    );
    right(
        &p,
        r.right() - 17.,
        r.top() + 24.,
        map.values[cell]
            .map(|v| format!("{} {unit}", lang.num(v, fmt)))
            .unwrap_or_else(|| "–".into()),
        bold(16.),
        PET,
    );
    let rect = Rect::from_min_max(r.min + vec2(21., 52.), r.max - vec2(21., 48.));
    if rect.width() < 12. || rect.height() < 12. {
        return;
    }
    let legend_area=rect;
    let rect=if key=="joint-section" && let Some((x,y,_))=axes {
        let span=vec2((x[x.len()-1]-x[0]) as f32,(y[y.len()-1]-y[0]) as f32);
        Rect::from_center_size(rect.center(),span*(rect.width()/span.x).min(rect.height()/span.y))
    }else{rect};
    let pos = |n: usize, steps: usize, x: bool| -> f32 {
        if let Some((a, b, _)) = axes {
            let v = if x { a } else { b };
            if v.len() > steps {
                return ((v[n] - v[0]) / (v[steps] - v[0])) as f32;
            }
        }
        n as f32 / steps as f32
    };
    let pt = |i: usize, j: usize| {
        pos2(
            rect.left() + rect.width() * pos(i, map.cols, true),
            rect.bottom() - rect.height() * pos(j, map.rows, false),
        )
    };
    let res = ui
        .interact(rect, ui.id().with(key), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Crosshair);
    let m = res.hover_pos().or(res.interact_pointer_pos());
    let mut labels = Vec::new();
    let mut selbox = None;
    let mut hover = None;
    for (i, n) in map.values.iter().enumerate() {
        let col = i % map.cols;
        let row = i / map.cols;
        let b = Rect::from_two_pos(pt(col, row), pt(col + 1, row + 1));
        if let Some(value) = n {
            let f = if hi - lo <= 1e-8 {
                0.5
            } else {
                (value - lo) / range
            };
            p.rect_filled(
                b.shrink(if b.width().min(b.height()) > 12. {
                    0.55
                } else {
                    0.
                }),
                if b.width() > 12. { 2 } else { 0 },
                scale(f),
            );
            if b.width() > 51. && b.height() > 24. && map.cols <= 12 {
                labels.push((b.center(), *value, f));
            }
            if i == cell {
                selbox = Some(b)
            }
            if m.is_some_and(|q| b.contains(q)) {
                hover = Some((i, b, *value))
            }
        } else {
            p.rect_filled(b, 0, PALE);
        }
    }
    if let Some((x, y, true)) = axes {
        super::volume::isolines(ui, r, map, x, y);
    }
    for (center, value, f) in labels {
        let label = lang.num(value, fmt);
        if matches!(axes, Some((_, _, true))) {
            let size = p.layout_no_wrap(label.clone(), font(12.), INK).size();
            p.rect_filled(
                Rect::from_center_size(center, size + vec2(4., 2.)),
                2,
                scale(f),
            );
        }
        middle(
            &p,
            center,
            label,
            font(12.),
            if f < 0.24 || f > 0.85 { WHITE } else { INK },
        )
    }
    if let Some(b) = selbox {
        p.rect_stroke(b, 2, Stroke::new(3_f32, WHITE), StrokeKind::Inside);
        p.rect_stroke(b, 2, Stroke::new(1.25_f32, INK), StrokeKind::Inside);
        if b.width() > 24. && b.height() > 22. {
            p.circle(
                b.left_top() + vec2(7., 7.),
                3.,
                WHITE,
                Stroke::new(1_f32, INK),
            );
        }
    }
    if let Some((i, b, v)) = hover {
        edge(&p, b, 1, WHITE);
        if res.clicked() || res.dragged() {
            *selected = i
        }
        res.on_hover_text(format!(
            "X {}   Y {}  ·  {} {unit}",
            i % map.cols + 1,
            i / map.cols + 1,
            lang.num(v, fmt)
        ));
    }
    let y = r.bottom() - 24.;
    txt(&p, r.left() + 21., y, lang.num(lo, fmt), font(12.), DIM);
    right(&p, r.right() - 21., y, lang.num(hi, fmt), font(12.), DIM);
    let w = (legend_area.width() - 110.) / 100.;
    if w > 0. {
        for i in 0..100 {
            p.rect_filled(
                boxat(legend_area.left() + 55. + i as f32 * w, y - 3., w + 0.65, 7.),
                0,
                scale(i as f64 / 99.),
            );
        }
    }
}
pub fn stat(p: &Painter, r: Rect, label: &str, value: &str, accent: bool) {
    fit(
        p,
        boxat(r.left() + 13., r.top() + 8., r.width() - 26., 17.),
        label,
        font(12.),
        DIM,
    );
    fit(
        p,
        boxat(r.left() + 13., r.top() + 26., r.width() - 26., 30.),
        value,
        title(18.),
        if accent { PET } else { INK },
    );
}

/// Plot original material knots on their individual pressure / moisture axes.
pub fn material_curve(ui: &Ui, r: Rect, l: Lang, name: &str, index: Option<usize>, tab: usize) {
    let curves=&crate::engine::hygro::CURVES;
    let p = &ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    panel(p, r);
    let m = index.and_then(|i| curves.get(i));
    let key = ["", "retention", "liquid", "vapor"][tab];
    let pairs = m
        .and_then(|v| v.get(key))
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|q| Some([q.get(0)?.as_f64()?, q.get(1)?.as_f64()?]))
        .collect::<Vec<_>>();
    let margin = r.shrink(18.);
    fit(
        p,
        margin.with_max_y(margin.top() + 21.),
        name,
        title(17.),
        INK,
    );
    if pairs.len() < 2 {
        let message = if tab == 3 && m.is_some() {
            l.t(
                "Keine eigene Dampfkurve hinterlegt. Für dieses Material liegt ein μ-Wert vor.",
                "Non è presente una curva del vapore separata. Il materiale ha un valore μ.",
            )
        } else {
            l.t("Für diese Schicht fehlt die Kennlinie. In der Materialbibliothek einen passenden Datensatz wählen.","Lo strato non ha una curva. Scegliere una voce del catalogo materiali.")
        };
        para(
            p,
            margin.with_min_y(margin.top() + 45.),
            message,
            font(14.),
            WARN,
        );
        return;
    }
    let unit = if tab == 1 {
        "kg/m³"
    } else if tab == 2 {
        "log₁₀(K)"
    } else {
        "log₁₀(δ)"
    };
    let xunit = if tab == 1 {
        "log₁₀(1 + p / Pa)"
    } else {
        "kg/m³"
    };
    fit(
        p,
        boxat(margin.left(), margin.top() + 27., margin.width(), 21.),
        &format!(
            "{unit}    ·    {} {}",
            pairs.len(),
            l.t("Stützstellen", "punti")
        ),
        bold(12.),
        PET,
    );
    let a = Rect::from_min_max(
        pos2(margin.left() + 62., margin.top() + 67.),
        pos2(margin.right() - 20., margin.bottom() - 72.),
    );
    if !a.is_positive() {
        return;
    }
    let lim = |i: usize| {
        pairs
            .iter()
            .map(|q| q[i])
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), v| {
                (min.min(v), max.max(v))
            })
    };
    let (x0, x1) = lim(0);
    let (y0, y1) = lim(1);
    let dx = (x1 - x0).max(1e-12);
    let dy = (y1 - y0).max(1e-12);
    let point = |q: &[f64; 2]| {
        pos2(
            a.left() + a.width() * ((q[0] - x0) / dx) as f32,
            a.bottom() - a.height() * ((q[1] - y0) / dy) as f32,
        )
    };
    let n = if a.height() < 120. { 2 } else { 4 };
    for i in 0..=n {
        let k = i as f64 / n as f64;
        let y = point(&[x0, y0 + dy * k]).y;
        stroke(p, pos2(a.left(), y), pos2(a.right(), y), 1., PALE);
        right(
            p,
            a.left() - 12.,
            y,
            l.num(y0 + dy * k, if dy > 100. { 1 } else { 2 }),
            font(11.),
            DIM,
        );
    }
    let n = if a.width() > 525. { 6 } else { 3 };
    for i in 0..=n {
        let x = x0 + dx * i as f64 / n as f64;
        let at = point(&[x, y0]);
        middle(
            p,
            at + vec2(0., 15.),
            l.num(x, if dx > 100. { 0 } else { 2 }),
            font(11.),
            DIM,
        )
    }
    middle(
        p,
        pos2(a.center().x, a.bottom() + 36.),
        xunit,
        bold(12.),
        INK,
    );
    p.add(Shape::line(
        pairs.iter().map(point).collect(),
        Stroke::new(2_f32, PET),
    ));
    for q in &pairs {
        p.circle_filled(point(q), if pairs.len() > 150 { 1.45 } else { 2.6 }, PET);
    }
    let h = ui.interact(a, ui.id().with(("curves", index, tab)), Sense::hover());
    if let Some(at) = h.hover_pos() {
        if let Some(q) = pairs.iter().min_by(|a, b| {
            point(a)
                .distance_sq(at)
                .total_cmp(&point(b).distance_sq(at))
        }) {
            p.circle(point(q), 5., WHITE, Stroke::new(2_f32, PET));
            h.on_hover_text(format!(
                "{} {xunit}  ·  {} {unit}",
                l.num(q[0], 5),
                l.num(q[1], 5)
            ));
        }
    }
    let source = m.and_then(|v| v["source"].as_str()).unwrap_or("Hygro3D");
    let short = if source.contains("OpenHAM") {
        "OpenHAM"
    } else {
        "Hygro3D"
    };
    let foot = margin.with_min_y(margin.bottom() - 20.);
    fit(
        p,
        foot,
        &format!(
            "{short}   ·   {}   ·   {}",
            m.and_then(|v| v["name"].as_str()).unwrap_or(name),
            l.t("Entwicklungsdaten", "Dati di sviluppo")
        ),
        font(11.5),
        DIM,
    );
    ui.interact(foot, ui.id().with("curve-source"), Sense::hover())
        .on_hover_text(source);
}
