use super::*;
fn plot(ui: &mut Ui, l: Lang, max: f64, unit: &str) -> (Rect, egui::Response) {
    let w = ui.available_width();
    let h = (w * 0.32).clamp(
        168.,
        (ui.ctx().screen_rect().height() - 505.).clamp(168., 255.),
    );
    let (r, response) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
    let area = boxat(r.left() + 11., r.top() + 37., w - 22., h - 65.);
    let p = ui.painter();
    p.rect_filled(r, 6., WHITE);
    for n in 0..=4 {
        let y = area.top() + area.height() * n as f32 / 4.;
        p.line_segment(
            [pos2(area.left(), y), pos2(area.right(), y)],
            Stroke::new(1.0_f32, if n != 4 { PALE } else { LINE }),
        );
    }
    p.text(
        r.min + vec2(12., 9.),
        Align2::LEFT_TOP,
        format!("{} {unit}", l.num(max, 2)),
        bold(12.),
        DIM,
    );
    (area, response)
}
pub(super) fn bars(
    ui: &mut Ui,
    l: Lang,
    idx: &mut usize,
    data: impl Fn(usize) -> [Option<f64>; 3],
) {
    let series = (0..12).map(data).collect::<Vec<_>>();
    let max = series
        .iter()
        .map(|row| row.iter().flatten().copied().sum::<f64>())
        .fold(0., f64::max);
    let (area, r) = plot(ui, l, max, "kWh");
    let dx = area.width() / 12.;
    if (r.clicked() || r.dragged())
        && let Some(p) = r.interact_pointer_pos()
    {
        *idx = (((p.x - area.left()) / dx) as usize).min(11);
    }
    let g = ui.painter();
    for (i, row) in series.iter().enumerate() {
        let x = area.left() + (i as f32 + 0.5) * dx;
        if i == *idx {
            g.rect_filled(
                boxat(
                    x - 0.48 * dx,
                    area.top() - 6.,
                    0.96 * dx,
                    area.height() + 30.,
                ),
                5.,
                MINT,
            );
        }
        let mut y = area.bottom();
        for (&q, c) in row.iter().zip([PET, SEL, WARM]) {
            if let Some(q) = q.filter(|q| *q > 1e-8) {
                let dh = (q / max.max(1e-9)) as f32 * area.height();
                y -= dh;
                g.rect_filled(boxat(x - 0.31 * dx, y, 0.62 * dx, dh.max(1.)), 2., c);
            }
        }
        g.text(
            pos2(x, area.bottom() + 13.),
            Align2::CENTER_CENTER,
            format!("{:02}", i + 1),
            bold(12.),
            if i == *idx { PET } else { INK },
        );
    }
}
pub(super) fn lines(
    ui: &mut Ui,
    l: Lang,
    b: &Balance,
    [x, y, z]: [char; 3],
    selected: &mut Option<usize>,
) {
    let series = plant::CURVE
        .rev()
        .filter_map(|i| Some((i, b.point(x, i)?, b.point(y, i)?, b.point(z, i)?)))
        .collect::<Vec<_>>();
    if series.len() != 49 {
        text(ui, l.t("Lastkurve unvollständig", "Curva incompleta"));
        return;
    }
    let t = series.iter().map(|p| p.2).fold(0., f64::max);
    let max = series.iter().map(|p| p.1.max(p.3)).fold(0., f64::max);
    let (area, r) = plot(ui, l, max, "kW");
    let xy = |hour: f64, power: f64| {
        pos2(
            area.left() + area.width() * (hour / t.max(1e-9)) as f32,
            area.bottom() - area.height() * (power / max.max(1e-9)) as f32,
        )
    };
    let g = ui.painter();
    if (r.clicked() || r.dragged())
        && let Some(p) = r.interact_pointer_pos()
    {
        *selected = series
            .iter()
            .min_by(|a, b| {
                (xy(a.2, 0.).x - p.x)
                    .abs()
                    .total_cmp(&(xy(b.2, 0.).x - p.x).abs())
            })
            .map(|t| t.0);
    }
    for i in 0..=4 {
        let h = t * i as f64 / 4.;
        g.text(
            xy(h, 0.) + vec2(0., 12.),
            match i {
                0 => Align2::LEFT_CENTER,
                4 => Align2::RIGHT_CENTER,
                _ => Align2::CENTER_CENTER,
            },
            format!("{} h", l.num(h, 0)),
            font(12.),
            DIM,
        );
    }
    for c in series.windows(2) {
        let (a, d) = (&c[0], &c[1]);
        g.line_segment([xy(a.2, a.1), xy(d.2, d.1)], Stroke::new(2.0_f32, INK));
        g.line_segment([xy(a.2, a.3), xy(d.2, d.3)], Stroke::new(2.0_f32, PET));
    }
    if let Some(q) = series.iter().find(|t| t.0 == selected.unwrap_or(35)) {
        let a = xy(q.2, q.1);
        let k = xy(q.2, q.3);
        g.line_segment(
            [pos2(a.x, area.top()), pos2(a.x, area.bottom())],
            Stroke::new(1.0_f32, DIM),
        );
        for (p, c) in [(a, INK), (k, PET)] {
            g.circle_filled(p, 5., WHITE);
            g.circle_filled(p, 3.8, c);
        }
        g.text(
            pos2(area.right(), area.top() - 28.),
            Align2::RIGHT_TOP,
            format!(
                "{} h   ·   {} kW   /   {} kW",
                l.num(q.2, 1),
                l.num(q.1, 2),
                l.num(q.3, 2)
            ),
            bold(12.),
            INK,
        );
    }
}
