use egui::*;
use std::collections::BTreeMap;
use std::sync::OnceLock;
pub const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
pub const INK: Color32 = rgb(17, 32, 51);
pub const NAV: Color32 = rgb(16, 27, 44);
pub const SEL: Color32 = rgb(34, 56, 80);
pub const PET: Color32 = rgb(0, 120, 140);
pub const ICE: Color32 = rgb(67, 213, 230);
pub const CYAN: Color32 = rgb(0, 178, 204);
pub const DIM: Color32 = rgb(82, 98, 120);
pub const LINE: Color32 = rgb(215, 223, 232);
pub const PALE: Color32 = rgb(235, 241, 245);
pub const PAPER: Color32 = rgb(247, 248, 250);
pub const MINT: Color32 = rgb(231, 244, 246);
pub const WHITE: Color32 = Color32::WHITE;
pub const WARN: Color32 = rgb(145, 71, 7);
pub const WARM: Color32 = rgb(203, 109, 33);
pub const GREEN: Color32 = rgb(8, 121, 83);
pub const RED: Color32 = rgb(180, 35, 24);
pub fn boxat(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(0.), h.max(0.)))
}
pub fn font(s: f32) -> FontId {
    FontId::proportional(s)
}
pub fn bold(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("Semi".into()))
}
pub fn title(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("Title".into()))
}
pub fn brand(ctx: &Context) {
    let mut def = FontDefinitions::default();
    let regular = include_bytes!("../../assets/Inter-Regular.ttf");
    def.font_data
        .insert("Inter".into(), FontData::from_static(regular).into());
    def.families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "Inter".into());
    for (name, bytes) in [
        (
            "Brand",
            include_bytes!("../../assets/Montserrat-Regular.ttf").as_slice(),
        ),
        (
            "Semi",
            include_bytes!("../../assets/Inter-SemiBold.ttf").as_slice(),
        ),
        (
            "Title",
            include_bytes!("../../assets/Montserrat-SemiBold.ttf").as_slice(),
        ),
    ] {
        def.font_data
            .insert(name.into(), FontData::from_static(bytes).into());
        let mut list = def.families[&FontFamily::Proportional].clone();
        list.insert(0, name.into());
        def.families.insert(FontFamily::Name(name.into()), list);
    }
    ctx.set_fonts(def);
    let mut s = Style {
        visuals: Visuals::light(),
        ..Default::default()
    };
    s.visuals.override_text_color = Some(INK);
    s.visuals.panel_fill = WHITE;
    s.visuals.window_fill = WHITE;
    s.visuals.extreme_bg_color = PAPER;
    s.visuals.window_corner_radius = 18.into();
    s.visuals.window_stroke = Stroke::new(1_f32, LINE);
    s.visuals.selection.bg_fill = rgb(190, 230, 238);
    s.visuals.selection.stroke = Stroke::new(1.5_f32, PET);
    s.visuals.hyperlink_color = PET;
    s.visuals.widgets.inactive.weak_bg_fill = PALE;
    s.visuals.widgets.inactive.bg_fill = rgb(219, 228, 237);
    s.visuals.widgets.hovered.weak_bg_fill = MINT;
    s.visuals.widgets.hovered.bg_stroke = Stroke::new(1_f32, PET);
    s.visuals.widgets.active.bg_fill = PET;
    s.visuals.widgets.inactive.corner_radius = 7.into();
    s.visuals.widgets.hovered.corner_radius = 7.into();
    s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, LINE);
    s.spacing.item_spacing = vec2(8., 8.);
    s.spacing.button_padding = vec2(10., 7.);
    s.spacing.interact_size.y = 30.;
    s.spacing.combo_width = 100.;
    s.spacing.slider_width = 128.;
    s.text_styles.insert(TextStyle::Small, font(13.));
    s.text_styles.insert(TextStyle::Body, font(14.));
    s.text_styles.insert(TextStyle::Button, bold(13.));
    s.text_styles.insert(TextStyle::Heading, title(21.));
    s.animation_time = if std::env::var_os("KIONOV_REDUCE_MOTION").is_some() {
        0.
    } else {
        0.14
    };
    ctx.set_style(s);
}
pub fn png(bytes: &[u8]) -> ColorImage {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = d.read_info().unwrap();
    let mut b = vec![0; reader.output_buffer_size().unwrap()];
    let i = reader.next_frame(&mut b).unwrap();
    let dims = [i.width as usize, i.height as usize];
    match i.color_type {
        png::ColorType::Rgb => ColorImage::from_rgb(dims, &b[..i.buffer_size()]),
        png::ColorType::Rgba => ColorImage::from_rgba_unmultiplied(dims, &b[..i.buffer_size()]),
        _ => unreachable!(),
    }
}
/// Beim Start kann egui zunächst nur 2048 Pixel melden. Die Bilddatei
/// und das Seitenverhältnis bleiben erhalten. Nur die Textur wird angepasst.
pub(super) fn fensterbild(c: &Context, bytes: &[u8]) -> ColorImage {
    let bild = png(bytes);
    let limit = c.input(|i| i.max_texture_side).max(1);
    let [w, h] = bild.size;
    let seite = w.max(h);
    if seite <= limit {
        return bild;
    }
    let mass = |n: usize| ((n * limit + seite / 2) / seite).max(1) as u32;
    let rgba = bild.pixels.iter().flat_map(|p| p.to_array()).collect();
    let daten = image::RgbaImage::from_raw(w as u32, h as u32, rgba).expect("RGBA");
    let klein = image::imageops::resize(
        &daten,
        mass(w),
        mass(h),
        image::imageops::FilterType::Triangle,
    );
    ColorImage::from_rgba_premultiplied(
        [klein.width() as usize, klein.height() as usize],
        klein.as_raw(),
    )
}
pub fn stroke(p: &Painter, a: Pos2, b: Pos2, w: f32, col: Color32) {
    p.line_segment([a, b], Stroke::new(w, col));
}
pub fn edge(p: &Painter, r: Rect, rad: u8, color: Color32) {
    p.rect_stroke(r, rad, Stroke::new(1_f32, color), StrokeKind::Inside);
}
pub fn panel(p: &Painter, r: Rect) {
    p.rect_filled(r, 14, WHITE);
    edge(p, r, 14, LINE)
}
pub fn line(p: &Painter, r: Rect, y: f32) {
    stroke(p, pos2(r.left(), y), pos2(r.right(), y), 1., LINE)
}
pub fn write(p: &Painter, at: Pos2, align: Align2, s: impl AsRef<str>, ft: FontId, col: Color32) {
    p.text(at, align, s.as_ref(), ft, col);
}
pub fn txt(p: &Painter, x: f32, y: f32, s: impl AsRef<str>, ft: FontId, col: Color32) {
    write(p, pos2(x, y), Align2::LEFT_CENTER, s, ft, col)
}
pub fn right(p: &Painter, x: f32, y: f32, s: impl AsRef<str>, ft: FontId, col: Color32) {
    write(p, pos2(x, y), Align2::RIGHT_CENTER, s, ft, col)
}
pub fn middle(p: &Painter, at: Pos2, s: impl AsRef<str>, ft: FontId, col: Color32) {
    write(p, at, Align2::CENTER_CENTER, s, ft, col)
}
pub fn fit(p: &Painter, r: Rect, s: &str, f: FontId, col: Color32) {
    if r.width() < 4. {
        return;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(s.into(), f, col);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width());
    let g = p.layout_job(job);
    let pt = pos2(r.min.x, r.center().y - g.size().y * 0.5);
    p.galley(pt, g, col);
}
pub fn para(p: &Painter, r: Rect, s: impl Into<String>, f: FontId, col: Color32) -> f32 {
    let g = p.layout(s.into(), f, col, r.width().max(20.));
    let h = g.size().y;
    p.with_clip_rect(p.clip_rect().intersect(r))
        .galley(r.min, g, col);
    h
}
pub fn icon(p: &Painter, at: Pos2, name: &str, size: f32, col: Color32) {
    type Paths = BTreeMap<String, Vec<Vec<[f32; 2]>>>;
    static DB: OnceLock<Paths> = OnceLock::new();
    if let Some(paths) = DB
        .get_or_init(|| serde_json::from_str(include_str!("../../assets/icons.json")).unwrap())
        .get(name)
    {
        for points in paths {
            let pts = points
                .iter()
                .map(|&[x, y]| at + vec2(x - 12., y - 12.) * (size / 24.))
                .collect();
            p.add(Shape::line(pts, Stroke::new((size / 13.).max(1.25), col)));
        }
    }
}
pub fn hit(ui: &Ui, r: Rect, key: impl std::hash::Hash, label: &str) -> Response {
    let resp = ui
        .interact(r, ui.id().with(key), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    if resp.has_focus() {
        let p = ui.painter();
        p.rect_stroke(
            r.expand(1.),
            9,
            Stroke::new(2_f32, rgb(0, 127, 150)),
            StrokeKind::Outside,
        );
    }
    resp
}
pub fn btn(
    ui: &Ui,
    r: Rect,
    key: impl std::hash::Hash,
    name: &str,
    ico: &str,
    primary: bool,
) -> bool {
    let resp = hit(ui, r, key, name);
    let p = ui.painter();
    let color = if primary {
        WHITE
    } else if resp.hovered() {
        PET
    } else {
        INK
    };
    let bg = if primary {
        if resp.hovered() { SEL } else { INK }
    } else if resp.hovered() {
        MINT
    } else {
        WHITE
    };
    p.rect_filled(r, 9, bg);
    if !primary {
        edge(p, r, 9, LINE)
    }
    if ico.is_empty() {
        middle(p, r.center(), name, bold(13.), color)
    } else {
        let galley = p.layout_no_wrap(name.into(), bold(13.), color);
        let width = (galley.size().x + 26.).min(r.width() - 14.);
        let left = r.center().x - width * 0.5;
        icon(p, pos2(left + 8., r.center().y), ico, 17., color);
        fit(
            p,
            boxat(left + 24., r.top(), r.right() - left - 28., r.height()),
            name,
            bold(13.),
            color,
        );
    }
    resp.clicked()
}
pub fn icon_btn(ui: &Ui, r: Rect, s: &str, ico: &str) -> bool {
    let res = hit(ui, r, (s, ico), s).on_hover_text(s);
    if res.hovered() {
        ui.painter().rect_filled(r, 8, MINT);
    }
    icon(
        ui.painter(),
        r.center(),
        ico,
        18.,
        if res.hovered() { PET } else { INK },
    );
    res.clicked()
}
pub fn tabs(ui: &Ui, r: Rect, id: &str, labels: &[&str], sel: usize) -> Option<usize> {
    let p = ui.painter();
    p.rect_filled(r, 9, PALE);
    edge(p, r, 9, LINE);
    let mut next = None;
    let w = (r.width() - 6.) / labels.len() as f32;
    for (i, &label) in labels.iter().enumerate() {
        let b = boxat(
            r.left() + 3. + w * i as f32,
            r.top() + 3.,
            w,
            r.height() - 6.,
        );
        let res = hit(ui, b, (id, i), label);
        if i == sel {
            p.rect_filled(b.translate(vec2(0., 1.)), 6, Color32::from_black_alpha(20));
            p.rect_filled(b, 6, WHITE);
        } else if res.hovered() {
            p.rect_filled(b, 6, rgb(218, 231, 236));
        }
        let col = if i == sel { INK } else { DIM };
        let approx = b.width() / ((label.chars().count().max(1) as f32) * 0.57 + 0.6);
        let size = approx.clamp(10., 12.5);
        let clip = p.with_clip_rect(b.intersect(p.clip_rect()));
        middle(
            &clip,
            b.center(),
            label,
            if i == sel { bold(size) } else { font(size) },
            col,
        );
        if res.clicked() {
            next = Some(i)
        }
    }
    next
}
pub fn sub(ui: &mut Ui, r: Rect, id: impl std::hash::Hash) -> Ui {
    let mut b = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    );
    b.set_clip_rect(r.intersect(ui.clip_rect()));
    b
}
pub fn heading(ui: &mut Ui, label: &str) {
    ui.add_space(4.);
    ui.label(RichText::new(label).font(bold(14.)).color(INK));
    ui.add_space(2.);
}
pub fn text(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).font(font(13.)).color(DIM));
}
pub fn tag(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s.to_uppercase()).font(bold(11.)).color(PET));
}
pub fn note(ui: &mut Ui, s: &str, warn: bool) {
    egui::Frame::new()
        .fill(if warn { rgb(255, 244, 228) } else { MINT })
        .corner_radius(8)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new(s)
                    .font(font(12.5))
                    .color(if warn { WARN } else { INK }),
            );
        });
}
pub fn pair(ui: &mut Ui, label: &str, value: impl AsRef<str>) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 27.), Sense::hover());
    let p = ui.painter();
    let b = p.layout_no_wrap(value.as_ref().into(), bold(13.), INK);
    let cut = (w - b.size().x - 12.).max(w * 0.34);
    fit(p, boxat(r.left(), r.top(), cut, 27.), label, font(13.), DIM);
    let pr =
        p.with_clip_rect(
            p.clip_rect()
                .intersect(boxat(r.left() + cut, r.top(), w - cut, 27.)),
        );
    right(&pr, r.right(), r.center().y, value, bold(13.), INK);
    line(p, r, r.bottom() + 3.);
}
pub fn row(ui: &mut Ui, id: &str, ico: &str, label: &str) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 31.), Sense::hover());
    let p = ui.painter();
    let resp = hit(ui, r, id, label);
    if resp.hovered() {
        p.rect_filled(r, 7, MINT);
    }
    icon(p, r.left_center() + vec2(11., 0.), ico, 17., PET);
    icon(p, r.right_center() - vec2(10., 0.), "ArrowRight", 15., DIM);
    fit(p, r.shrink2(vec2(32., 0.)), label, font(14.), INK);
    resp.clicked()
}
pub fn action(ui: &mut Ui, id: &str, name: &str, ico: &str, primary: bool) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 37.), Sense::hover());
    btn(ui, r, id, name, ico, primary)
}
pub fn val(ui: &mut Ui, n: &str, v: &mut f64, lo: f64, hi: f64, step: f64, unit: &str) -> bool {
    let w = ui.available_width();
    let width = if unit.chars().count() >= 5 {
        150.
    } else if unit.chars().count() >= 3 || v.abs() > 1000. {
        128.
    } else {
        110.
    };
    ui.horizontal(|ui| {
        ui.add_sized(
            [(w - width - 11.).max(40.), 29.],
            Label::new(RichText::new(n).font(font(13.)).color(DIM))
                .halign(Align::LEFT)
                .truncate(),
        )
        .on_hover_text(n);
        ui.add_sized(
            [width, 29.],
            DragValue::new(v)
                .speed(step)
                .range(lo..=hi)
                .clamp_existing_to_range(false)
                .max_decimals(5)
                .suffix(format!(" {unit}"))
                .custom_formatter(|x, range| {
                    let max = *range.end();
                    let min = *range.start();
                    let mut s = format!("{x:.max$}");
                    if s.contains('.') {
                        while s.ends_with('0') && s.split('.').nth(1).unwrap_or("").len() > min {
                            s.pop();
                        }
                        if s.ends_with('.') {
                            s.pop();
                        }
                    }
                    s.replace('.', ",")
                })
                .custom_parser(|x| {
                    x.trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                }),
        )
        .changed()
    })
    .inner
}
pub fn uint(ui: &mut Ui, n: &str, v: &mut usize, lo: usize, hi: usize, unit: &str) -> bool {
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.add_sized(
            [w - 120., 29.],
            Label::new(RichText::new(n).font(font(13.)).color(DIM))
                .halign(Align::LEFT)
                .truncate(),
        )
        .on_hover_text(n);
        ui.add_sized(
            [110., 29.],
            DragValue::new(v)
                .speed(0.15)
                .range(lo..=hi)
                .clamp_existing_to_range(false)
                .suffix(format!(" {unit}")),
        )
        .changed()
    })
    .inner
}
pub fn field(ui: &mut Ui, n: &str, v: &mut String) -> bool {
    text(ui, n);
    ui.add(
        TextEdit::singleline(v)
            .desired_width(f32::INFINITY)
            .margin(vec2(9., 6.)),
    )
    .changed()
}
pub fn chip(ui: &mut Ui, labels: &[&str], selected: &mut usize, id: &str) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
    if let Some(i) = tabs(ui, r, id, labels, *selected) {
        let changed = *selected != i;
        *selected = i;
        changed
    } else {
        false
    }
}
