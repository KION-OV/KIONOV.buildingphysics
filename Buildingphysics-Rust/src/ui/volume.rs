//! Orthographic cutaway from actual cell boundaries. Only exposed faces are
//! emitted. The time stamp, material grid and slice refer to one result.
use super::{plots::scale, style::*};
use crate::model::Lang;
use egui::*;
use std::f32::consts::TAU;

pub fn draw(
    ui: &Ui,
    r: Rect,
    l: Lang,
    axes: &[Vec<f64>; 3],
    level: &mut usize,
    cell: &mut usize,
    yaw: &mut f32,
    value: impl Fn(usize) -> Option<f64>,
    name: &str,
    unit: &str,
    digits: usize,
) {
    let sh = axes.each_ref().map(|q| q.len() - 1);
    let [nx, ny, nz] = sh;
    *level = (*level).min(nz - 1);
    let cut = *level + 1;
    *cell = (*cell).min(nx * ny - 1);
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    panel(&p, r);
    let idx = |i: usize, j: usize, k: usize| i + nx * (j + ny * k);
    let arr: Vec<_> = (0..nx * ny * nz).map(value).collect();
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for &v in arr.iter().flatten() {
        lo = lo.min(v);
        hi = hi.max(v)
    }
    if !lo.is_finite() {
        return;
    }
    let title = format!("{} · Z {} / {}", name, cut, nz);
    fit(
        &p,
        boxat(r.left() + 18., r.top() + 10., r.width() - 170., 24.),
        &title,
        bold(14.),
        INK,
    );
    if let Some(v) = arr[*cell + nx * ny * (*level)] {
        right(
            &p,
            r.right() - 18.,
            r.top() + 23.,
            format!("{} {}", l.num(v, digits), unit),
            bold(15.),
            PET,
        )
    }
    let area = Rect::from_min_max(r.min + vec2(15., 43.), r.max - vec2(15., 50.));
    let drag = ui
        .interact(area, ui.id().with("volume"), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Grab);
    if drag.dragged() {
        *yaw = (*yaw + ui.input(|e| e.pointer.delta().x) * 0.01).rem_euclid(TAU)
    }
    if drag.double_clicked() {
        *yaw = 0.58
    }
    let (sn, cs) = yaw.sin_cos();
    let el = 0.56f32;
    let size: [f32; 3] = std::array::from_fn(|i| (axes[i][sh[i]] - axes[i][0]) as f32);
    let w = cs.abs() * size[0] + sn.abs() * size[1];
    let d = sn.abs() * size[0] + cs.abs() * size[1];
    let factor = ((area.width() - 71.).max(60.) / w)
        .min((area.height() - 26.).max(40.) / (el.sin() * d + size[2] * el.cos()));
    let pos = |x: usize, y: usize, z: usize| {
        let [u, v, w]: [f32; 3] =
            std::array::from_fn(|i| (axes[i][[x, y, z][i]] - axes[i][0]) as f32 - size[i] * 0.5);
        area.center() + vec2(cs * u - sn * v, el.sin() * (sn * u + cs * v) - el.cos() * w) * factor
    };
    let mouse = drag.hover_pos();
    let mut hovered = None;
    let mut face = |q: [Pos2; 4], k: usize, exposure: f32, top: bool| {
        let color = arr[k]
            .map_or(PALE, |v| {
                scale(if hi - lo > 1e-10 {
                    (v - lo) / (hi - lo)
                } else {
                    0.5
                })
            })
            .gamma_multiply(exposure);
        p.add(Shape::convex_polygon(
            q.to_vec(),
            color,
            Stroke::new(0.55_f32, Color32::from_white_alpha(92)),
        ));
        if top {
            let i = k % (nx * ny);
            let x = q[1] - q[0];
            let y = q[3] - q[0];
            let det = x.x * y.y - x.y * y.x;
            if let Some(pt) = mouse {
                let b = pt - q[0];
                let u = (b.x * y.y - b.y * y.x) / det;
                let v = (b.y * x.x - b.x * x.y) / det;
                if (0.0..=1.).contains(&u) && (0.0..=1.).contains(&v) {
                    hovered = Some((i, arr[k]));
                    if drag.clicked() {
                        *cell = i
                    }
                }
            }
            if i == *cell {
                p.add(Shape::closed_line(q.to_vec(), Stroke::new(1.7_f32, WHITE)));
                p.circle(q[0] + (x + y) * 0.5, 4., INK, Stroke::new(2_f32, WHITE));
            }
        }
    };
    let xf = if sn >= 0. { nx } else { 0 };
    let yf = if cs >= 0. { ny } else { 0 };
    for z in 0..cut {
        for x in 0..nx {
            face(
                [
                    pos(x, yf, z),
                    pos(x + 1, yf, z),
                    pos(x + 1, yf, z + 1),
                    pos(x, yf, z + 1),
                ],
                idx(x, yf.min(ny - 1), z),
                0.9,
                false,
            )
        }
        for y in 0..ny {
            face(
                [
                    pos(xf, y, z),
                    pos(xf, y + 1, z),
                    pos(xf, y + 1, z + 1),
                    pos(xf, y, z + 1),
                ],
                idx(xf.min(nx - 1), y, z),
                0.78,
                false,
            )
        }
    }
    for y in 0..ny {
        for x in 0..nx {
            face(
                [
                    pos(x, y, cut),
                    pos(x + 1, y, cut),
                    pos(x + 1, y + 1, cut),
                    pos(x, y + 1, cut),
                ],
                idx(x, y, cut - 1),
                1.,
                true,
            )
        }
    }
    if cut < nz {
        let c = Color32::from_rgba_unmultiplied(66, 86, 111, 135);
        for x in [0, nx] {
            for y in [0, ny] {
                stroke(&p, pos(x, y, cut), pos(x, y, nz), 1., c)
            }
            stroke(&p, pos(x, 0, nz), pos(x, ny, nz), 1., c)
        }
        for y in [0, ny] {
            stroke(&p, pos(0, y, nz), pos(nx, y, nz), 1., c)
        }
    }
    if let Some((i, Some(v))) = hovered {
        drag.on_hover_text(format!(
            "X {} · Y {} · Z {}   {} {unit}",
            i % nx + 1,
            i / nx + 1,
            cut,
            l.num(v, digits)
        ));
    }
    let y = r.bottom() - 24.;
    txt(&p, r.left() + 21., y, l.num(lo, digits), font(12.), DIM);
    right(&p, r.right() - 21., y, l.num(hi, digits), font(12.), DIM);
    let w = (r.width() - 158.) / 100.;
    for i in 0..100 {
        p.rect_filled(
            boxat(r.left() + 79. + i as f32 * w, y - 3., w + 0.65, 7.),
            0,
            scale(i as f64 / 99.),
        );
    }
    let _ = l;
}
/// Marching squares on the actual (possibly locally refined) cell centres.
pub fn isolines(ui: &Ui, r: Rect, map: &crate::engine::light::Map, a: &[f64], b: &[f64]) {
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let rect = Rect::from_min_max(r.min + vec2(21., 52.), r.max - vec2(21., 48.));
    if map.cols < 2 || map.rows < 2 || !rect.is_positive() {
        return;
    }
    let (lo, _, hi) = map.stats();
    if hi - lo < 1e-8 {
        return;
    }
    let pos = |x: usize, y: usize| {
        let avg = |s: &[f64], i: usize| {
            ((0.5 * (s[i] + s[i + 1]) - s[0]) / (s[s.len() - 1] - s[0])) as f32
        };
        pos2(
            rect.left() + rect.width() * avg(a, x),
            rect.bottom() - rect.height() * avg(b, y),
        )
    };
    for i in 1..=6 {
        let target = lo + i as f64 * (hi - lo) / 7.;
        for y in 0..map.rows - 1 {
            for x in 0..map.cols - 1 {
                let mut cross = Vec::with_capacity(4);
                let points = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
                for j in 0..4 {
                    let (a, b) = points[j];
                    let (c, d) = points[(j + 1) % 4];
                    let (Some(u), Some(v)) =
                        (map.values[a + map.cols * b], map.values[c + map.cols * d])
                    else {
                        continue;
                    };
                    if (u <= target) != (v <= target) {
                        cross.push(
                            pos(a, b) + (pos(c, d) - pos(a, b)) * ((target - u) / (v - u)) as f32,
                        )
                    }
                }
                for q in cross.chunks_exact(2) {
                    stroke(&p, q[0], q[1], 1.9, Color32::from_black_alpha(80));
                    stroke(&p, q[0], q[1], 1., WHITE)
                }
            }
        }
    }
}
