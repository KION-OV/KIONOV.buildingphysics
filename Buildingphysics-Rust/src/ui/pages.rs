use super::{
    building::{self, Pick},
    frame::{App, Page},
    plots::*,
    style::*,
};
use crate::{engine::light::Map, model::*, study::*};
use egui::*;

pub(super) fn n(l: Lang, q: f64, d: usize, u: &str) -> String {
    format!("{} {u}", l.num(q, d)).trim_end().to_owned()
}
pub(super) fn opt(l: Lang, q: Option<f64>, d: usize, u: &str) -> String {
    q.map(|v| n(l, v, d, u)).unwrap_or_else(|| "–".into())
}
pub(super) fn floor(l: Lang, shell: &crate::library::joints::Shell, i: usize) -> String {
    let g = shell.ground;
    let (standard, name) = match i.cmp(&g) {
        std::cmp::Ordering::Less => (
            format!("{}. UG", g - i),
            format!("{} {}", l.t("Untergeschoss", "Interrato"), g - i),
        ),
        std::cmp::Ordering::Equal => ("EG".to_owned(), l.t("Erdgeschoss", "Piano terra").to_owned()),
        std::cmp::Ordering::Greater => (
            format!("{}. OG", i - g),
            format!("{} {}", l.t("Obergeschoss", "Piano"), i - g),
        ),
    };
    match shell.levels.get(i).map(|v| v.name.trim()) {
        Some(label) if !label.is_empty() && label != standard => label.to_owned(),
        _ => name,
    }
}
pub(super) fn band(ui: &Ui, r: &mut Rect, id: &str, labels: &[&str], idx: &mut usize) {
    let b = boxat(r.left(), r.top(), r.width().min(740.), 37.);
    if let Some(i) = tabs(ui, b, id, labels, *idx) {
        *idx = i
    }
    r.min.y += 50.;
}
pub(super) fn summary(ui: &Ui, r: &mut Rect, pairs: &[(&str, String)]) {
    let p = ui.painter();
    let k = pairs.len() as f32;
    let w = r.width() / k;
    if r.height() < 324. {
        return;
    }
    let strip = boxat(r.left(), r.top(), r.width(), 64.);
    p.rect_filled(strip, 9, WHITE);
    line(p, strip, strip.bottom());
    p.rect_filled(boxat(strip.left(), strip.top() + 8., 3., 48.), 2, PET);
    for (i, (key, value)) in pairs.iter().enumerate() {
        if i > 0 {
            let x = r.left() + w * i as f32;
            stroke(p, pos2(x, r.top() + 10.), pos2(x, r.top() + 54.), 1., LINE);
        }
        stat(
            p,
            boxat(r.left() + i as f32 * w, r.top(), w, 64.),
            key,
            value,
            i == 0,
        )
    }
    r.min.y += 78.;
}
pub(super) fn empty(ui: &Ui, r: Rect, ico: &str, label: &str, message: &str) {
    let p = ui.painter();
    panel(p, r);
    let pt = r.center() - vec2(0., 39.);
    p.circle_filled(pt, 25., MINT);
    icon(p, pt, ico, 24., PET);
    middle(p, pt + vec2(0., 51.), label, title(18.), INK);
    let g = p.layout(message.into(), font(13.), DIM, (r.width() - 46.).min(410.));
    p.galley(pt + vec2(-g.size().x * 0.5, 73.), g, DIM);
}
pub(super) fn table(
    ui: &mut Ui,
    r: Rect,
    key: &str,
    cols: &[(&str, f32)],
    data: &[Vec<String>],
    selected: Option<usize>,
) -> Option<usize> {
    panel(ui.painter(), r);
    let w = r.width() - 28.;
    let x = r.left() + 14.;
    let y = r.top();
    let mut result = None;
    let cells = |p: &Painter, y: f32, values: &[&str], header: bool, active: bool| {
        let mut start = x;
        for (j, ((_, ratio), val)) in cols.iter().zip(values.iter()).enumerate() {
            let width = w * ratio;
            let rect = boxat(start + 5., y, width - 8., 35.);
            let f = if header {
                bold(11.5)
            } else if j == 0 || active {
                bold(14.)
            } else {
                font(14.)
            };
            let color = if header {
                DIM
            } else if active && j == 0 {
                PET
            } else {
                INK
            };
            let numeric = (key == "compare" || key == "kh-energy") && j >= 2 || key == "kh-totals" && j >= 1;
            if numeric {
                right(p, rect.right(), rect.center().y, val, f, color);
            } else {
                fit(p, rect, val, f, color);
            }
            start += width;
        }
    };
    cells(
        ui.painter(),
        y + 5.,
        &cols.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        true,
        false,
    );
    line(ui.painter(), r, y + 43.);
    let area = Rect::from_min_max(
        pos2(r.left() + 4., y + 44.),
        r.right_bottom() - vec2(4., 5.),
    );
    let mut b = sub(ui, area, key);
    let spacing = b.spacing().item_spacing.y;
    ScrollArea::vertical()
        .id_salt(key)
        .auto_shrink([false, false])
        .show_rows(&mut b, 39. - spacing, data.len(), |ui, range| {
            for i in range {
                let row = &data[i];
                let (r, _) = ui.allocate_exact_size(
                    vec2(ui.available_width() - 1., 39. - spacing),
                    Sense::hover(),
                );
                let r = r
                    .expand2(vec2(0., spacing * 0.5))
                    .translate(vec2(0., spacing * 0.5));
                let resp = hit(ui, r, (key, i), &row.join("  "));
                let selected = selected == Some(i);
                if selected || resp.hovered() {
                    ui.painter()
                        .rect_filled(r, 6, if selected { MINT } else { PAPER });
                }
                if selected {
                    ui.painter().rect_filled(
                        boxat(r.left(), r.top() + 4., 3., r.height() - 8.),
                        3,
                        PET,
                    );
                }
                cells(
                    ui.painter(),
                    r.top() + 2.,
                    &row.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
                    false,
                    selected,
                );
                if resp.clicked() {
                    result = Some(i)
                }
                resp.on_hover_text(row.join("   ·   "));
                line(ui.painter(), r.shrink(8.), r.bottom());
            }
        });
    result
}

pub(super) fn split_layer(s: &str, l: Lang) -> &str {
    let mut p = s.split(" / ");
    let a = p.next().unwrap_or(s);
    l.t(a, p.next().unwrap_or(a))
}
pub(super) fn layers(ui: &Ui, r: Rect, c: &Case, l: Lang, index: &mut usize, temp: Option<&[f64]>) {
    let f = &c.fabric;
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    panel(&p, r);
    let a = Rect::from_min_max(r.min + vec2(60., 54.), r.max - vec2(60., 46.));
    let total = f.layers.iter().map(|d| d.mm).sum::<f64>();
    let mut x = a.left();
    txt(
        &p,
        r.left() + 21.,
        r.top() + 25.,
        l.t("Außen", "Esterno"),
        bold(13.),
        DIM,
    );
    right(
        &p,
        r.right() - 21.,
        r.top() + 25.,
        l.t("Innen", "Interno"),
        bold(13.),
        DIM,
    );
    middle(
        &p,
        pos2(a.center().x, r.top() + 25.),
        n(l, total, 1, "mm"),
        bold(13.),
        INK,
    );
    let mut xs = vec![x];
    let colors = [
        rgb(231, 188, 155),
        rgb(184, 216, 212),
        rgb(217, 222, 230),
        rgb(240, 219, 168),
    ];
    for (i, d) in f.layers.iter().enumerate() {
        let w = (d.mm / total) as f32 * a.width();
        let rect = boxat(x, a.top(), w, a.height());
        let col = colors[i % 4];
        p.rect_filled(rect, 1, col);
        let clip = p.with_clip_rect(p.clip_rect().intersect(rect));
        let soft = Color32::from_black_alpha(42);
        if d.density > 1000. {
            for j in 0..(rect.height() / 19.) as i32 + 1 {
                let y = a.top() + j as f32 * 19.;
                stroke(&clip, pos2(x, y), pos2(x + w, y), 1., soft);
                for k in 0..(w / 48.) as i32 + 1 {
                    let xx = x + k as f32 * 48. + if j % 2 == 0 { 0. } else { 24. };
                    stroke(&clip, pos2(xx, y), pos2(xx, y + 19.), 1., soft)
                }
            }
        } else {
            for j in 0..((w + a.height()) / 10.) as i32 + 1 {
                let start = rect.left_top() + vec2(0., j as f32 * 10.);
                stroke(&clip, start, start + vec2(w, -w), 1., soft)
            }
        }
        let label = split_layer(&d.name, l);
        let resp = hit(ui, rect, ("layer", i), label)
            .on_hover_text(format!("{label} · {} mm", l.num(d.mm, 1)));
        if resp.clicked() {
            *index = i
        }
        if resp.hovered() || *index == i {
            p.rect_stroke(rect, 0, Stroke::new(2_f32, PET), StrokeKind::Inside);
        } else {
            edge(&p, rect, 0, DIM)
        }
        if let Some(s) = f.strip_at(i) {
            let h = a.height() * s.fraction as f32;
            let stripe = boxat(x, a.center().y - h * 0.5, w, h);
            p.rect_filled(stripe, 0, rgb(185, 141, 96));
            edge(&p, stripe, 0, rgb(134, 94, 58))
        }
        if w > 40. {
            middle(
                &p,
                pos2(rect.center().x, rect.bottom() + 19.),
                format!("{} mm", l.num(d.mm, 1)),
                font(11.5),
                DIM,
            )
        }
        if w > 77. && a.height() > 115. {
            fit(
                &p,
                rect.shrink(8.).with_max_y(rect.top() + 33.),
                label,
                bold(12.),
                INK,
            )
        }
        x += w;
        xs.push(x);
    }
    if let Some(ts) = temp {
        let lo = f.outside.min(f.inside) - 4.;
        let hi = f.inside.max(f.outside) + 4.;
        let y = |v: f64| a.bottom() - a.height() * ((v - lo) / (hi - lo)) as f32;
        let points: Vec<_> = xs
            .into_iter()
            .zip(ts)
            .map(|(x, t)| pos2(x, y(*t)))
            .collect();
        p.add(Shape::line(points.clone(), Stroke::new(5.5_f32, WHITE)));
        p.add(Shape::line(points.clone(), Stroke::new(2.5_f32, PET)));
        for (i, (pt, t)) in points.iter().zip(ts).enumerate() {
            p.circle(*pt, 4., PET, Stroke::new(1.7_f32, WHITE));
            if i == 0
                || i + 1 == ts.len()
                || (*index == i && points[i - 1].x < pt.x - 64. && pt.x < a.right() - 52.)
            {
                let label = n(l, *t, 1, "°C");
                let b = Rect::from_center_size(
                    *pt + vec2(0., if pt.y < a.top() + 30. { 19. } else { -18. }),
                    vec2(65., 24.),
                );
                p.rect_filled(b, 6, WHITE);
                middle(&p, b.center(), label, bold(11.5), PET);
            }
        }
    }
}
impl App {
    pub(super) fn main_area(&mut self, ui: &mut Ui, r: Rect) {
        if self.study.project.component && matches!(self.page, Page::Model | Page::Parts) {
            self.heat(ui, r);
            return;
        }
        if self.study.project.component
            && matches!(
                self.page,
                Page::Rooms | Page::Light | Page::Energy | Page::Sound | Page::Air
            )
        {
            let l = self.lang();
            empty(
                ui,
                r,
                "Layers",
                l.t("Einzelbauteil", "Elemento singolo"),
                l.t(
                    "Diese Untersuchung erfordert ein Raum- oder Gebäudemodell.",
                    "Questa analisi richiede il modello di un locale o edificio.",
                ),
            );
            return;
        }
        match self.page {
            Page::Model => self.building_view(ui, r),
            Page::Parts => self.parts(ui, r),
            Page::Rooms => self.rooms(ui, r),
            Page::Site => self.site(ui, r),
            Page::Heat | Page::Materials => self.heat(ui, r),
            Page::Weather => self.weather(ui, r),
            Page::Compare => self.compare(ui, r),
            Page::Rules => self.rules(ui, r),
            Page::Review => self.review(ui, r),
            Page::Report => self.report(ui, r),
            Page::Climate => self.year_page(ui,r),
            _ => self.science(ui, r),
        }
    }
    fn building_view(&mut self, ui: &mut Ui, r: Rect) {
        let l = self.lang();
        let draw = r.with_max_y(r.bottom() - 59.);
        if let Some(pick) = building::modell(ui, draw, &self.study, &mut self.view) {
            self.view.choose(&mut self.study, pick)
        }
        let bottom = r.bottom() - 42.;
        let labels = [
            l.t("Modell", "Modello"),
            l.t("Grundriss", "Pianta"),
            l.t("Zonen", "Zone"),
        ];
        let tab = boxat(r.left(), bottom, 242., 38.);
        if let Some(i) = tabs(ui, tab, "view", &labels, self.view.tab) {
            self.view.tab = i;
            self.view.fit()
        }
        let controls = boxat(r.right() - 133., bottom, 133., 38.);
        ui.painter().rect_filled(controls, 9, WHITE);
        edge(ui.painter(), controls, 9, LINE);
        if icon_btn(
            ui,
            boxat(controls.left(), bottom, 36., 38.),
            l.t("Verkleinern", "Riduci"),
            "minus",
        ) {
            self.view.zoom = (self.view.zoom - 0.1).max(0.5)
        }
        if icon_btn(
            ui,
            boxat(controls.right() - 36., bottom, 36., 38.),
            l.t("Vergrößern", "Ingrandisci"),
            "Plus",
        ) {
            self.view.zoom = (self.view.zoom + 0.1).min(2.1)
        }
        let scale = controls.shrink2(vec2(36., 0.));
        middle(
            ui.painter(),
            scale.center(),
            format!("{:.0} %", self.view.zoom * 100.),
            bold(12.5),
            INK,
        );
        if hit(ui, scale, "fit", l.t("Einpassen", "Adatta")).clicked() {
            self.view.fit()
        }
        let m = &self.study.case().model;
        let space = controls.left() - tab.right();
        if space > 115. {
            let s = if self.view.tab == 0 {
                let count = m.openings().filter(|(_, o)| o.window()).count();
                format!(
                    "{} {} · {} {}",
                    m.zones.iter().map(|a| a.floor).max().unwrap_or(0) + 1,
                    l.t("Geschosse", "piani"),
                    count,
                    l.t("Fenster", "finestre")
                )
            } else {
                floor(l, &m.shell, self.view.floor)
            };
            let x = tab.right() + 14.;
            if space > 192. {
                icon(ui.painter(), pos2(x + 10., bottom + 19.), "cube", 18., DIM)
            }
            fit(
                ui.painter(),
                boxat(
                    x + if space > 192. { 26. } else { 0. },
                    bottom,
                    space - 42.,
                    38.,
                ),
                &s,
                font(12.),
                DIM,
            )
        }
    }
    fn parts(&mut self, ui: &mut Ui, mut r: Rect) {
        let l = self.lang();
        let c = self.study.case();
        let m = &c.model;
        band(
            ui,
            &mut r,
            "parts",
            &[
                l.t("Wände", "Pareti"),
                l.t("Fenster und Türen", "Finestre e porte"),
                l.t("Decken und Dächer", "Solai e tetti"),
                l.t("Schallwerte", "Dati acustici"),
            ],
            &mut self.subtab,
        );
        if self.subtab == 3 {
            use crate::library::components::Kind;
            let labels = BANDS.map(|f| format!("{f} Hz"));
            band(
                ui,
                &mut r,
                "part-band",
                &labels.each_ref().map(String::as_str),
                &mut self.band,
            );
            let i = self.band;
            let slots = m.slots();
            let decks = m.deck_labels();
            let rows = slots
                .iter()
                .map(|slot| {
                    let p = c.parts.get(&slot.key);
                    let label = decks
                        .get(&slot.key)
                        .cloned()
                        .unwrap_or_else(|| slot.display_id());
                    let name = if matches!(slot.kind, Kind::Slab | Kind::Roof | Kind::Floor) {
                        slot.kind.name(l == Lang::It).to_owned()
                    } else {
                        slot.label.clone()
                    };
                    let r = p.and_then(|e| e.part.r_db);
                    let ln = p.and_then(|e| e.part.ln_db);
                    let [alpha, other] = p.map_or([None, None], |e| e.absorption_sides());
                    let value = |v: Option<[f64; 7]>, d| {
                        v.map_or_else(|| "–".to_owned(), |v| l.num(v[i], d))
                    };
                    vec![
                        format!("{label} · {name}"),
                        p.map_or("–".to_owned(), |e| e.part.code()),
                        value(r, 1),
                        value(ln, 1),
                        value(alpha, 2),
                        value(other, 2),
                    ]
                })
                .collect::<Vec<_>>();
            if self.part >= slots.len() {
                self.part = 0;
            }
            if let Some(k) = table(
                ui,
                r,
                "acoustic-elements",
                &[
                    (l.t("Bauteil", "Elemento"), 0.31),
                    (l.t("Aufbau", "Tipo"), 0.17),
                    ("R · dB", 0.13),
                    ("Ln · dB", 0.13),
                    ("α", 0.10),
                    (l.t("α Rückseite", "α retro"), 0.16),
                ],
                &rows,
                Some(self.part),
            ) {
                self.part = k;
                let slot = &slots[k];
                let pick = if slot.kind.wall() {
                    slot.key[2..].parse().ok().map(Pick::Wall)
                } else if matches!(slot.kind, Kind::Window | Kind::Door) {
                    slot.key[2..].parse().ok().map(Pick::Opening)
                } else {
                    m.horizontal
                        .iter()
                        .find(|d| !d.junction && m.slab_key(d) == slot.key)
                        .map(|d| Pick::Room(d.from))
                };
                if let Some(pick) = pick {
                    self.view.choose(&mut self.study, pick)
                }
            }
            return;
        }
        let mut rows = Vec::new();
        let mut picks = Vec::new();
        let assigned = |k: &str| {
            c.parts.get(k).map(|p| p.part.code()).unwrap_or_else(|| {
                if k.starts_with("W-") && c.assigned_walls() {
                    l.t("Fehlt", "Manca").into()
                } else {
                    l.t("Vorgabe", "Base").into()
                }
            })
        };
        let cols = match self.subtab {
            0 => {
                use crate::library::components::wall;
                let inv = m.inventory();
                let segments = m.wall_rows();
                for ((id, outside), (gross, rooms)) in segments {
                    let key = wall(id, outside);
                    let slot = &inv.0[&key];
                    let label = if rooms.len() > 1 {
                        format!("{} {}", rooms.len(), l.t("Räume", "locali"))
                    } else {
                        slot.label.clone()
                    };
                    rows.push(vec![
                        slot.display_id(),
                        label,
                        if outside {
                            l.t("Außen", "Esterna").into()
                        } else {
                            l.t("Innen", "Interna").into()
                        },
                        l.num(gross, 2),
                        l.num(slot.area, 2),
                        assigned(&key),
                    ]);
                    picks.push(Pick::Wall(id));
                }
                [
                    (l.t("Wand", "Parete"), 0.12),
                    (l.t("Raum", "Locale"), 0.2),
                    (l.t("Lage", "Posizione"), 0.2),
                    (l.t("Brutto m²", "Lordo m²"), 0.15),
                    (l.t("Netto m²", "Netto m²"), 0.15),
                    (l.t("Aufbau", "Tipo"), 0.18),
                ]
            }
            1 => {
                let inventory = m.inventory();
                let mut seen = std::collections::BTreeSet::new();
                for (f, o) in m.openings() {
                    if !seen.insert(o.id) {
                        continue;
                    }
                    let key = if o.window() {
                        crate::library::components::window(o.id)
                    } else {
                        crate::library::components::door(o.id)
                    };
                    let slot = &inventory.0[&key];
                    rows.push(vec![
                        slot.display_id(),
                        slot.label.clone(),
                        inventory
                            .0
                            .get(&crate::library::components::wall(f.wall, f.outside()))
                            .map(|t| t.display_id())
                            .unwrap_or_default(),
                        l.num(slot.size.map_or(o.width(), |s| s.0) * 1000., 0),
                        l.num(slot.area, 2),
                        if o.window() {
                            assigned(&crate::library::components::window(o.id))
                        } else {
                            assigned(&crate::library::components::door(o.id))
                        },
                    ]);
                    picks.push(Pick::Opening(o.id))
                }
                [
                    ("ID", 0.12),
                    (l.t("Raum", "Locale"), 0.23),
                    (l.t("Wand", "Parete"), 0.13),
                    (l.t("Breite mm", "Larghezza mm"), 0.18),
                    (l.t("Fläche m²", "Area m²"), 0.16),
                    (l.t("Typ", "Tipo"), 0.18),
                ]
            }
            _ => {
                let inventory = m.inventory();
                for (i, d) in m.deck_rows().into_iter().enumerate() {
                    let key = m.slab_key(d);
                    let s = &inventory.0[&key];
                    rows.push(vec![
                        format!("D-{:02}", i + 1),
                        m.zones[d.from].name.clone(),
                        d.to.map(|j| m.zones[j].name.clone()).unwrap_or_else(|| {
                            if d.top {
                                l.t("Außen", "Esterno").into()
                            } else {
                                l.t("Erdreich", "Terreno").into()
                            }
                        }),
                        s.kind.name(l == Lang::It).into(),
                        l.num(s.area, 2),
                        assigned(&key),
                    ]);
                    picks.push(Pick::Room(d.from))
                }
                [
                    ("ID", 0.12),
                    (l.t("Raum", "Locale"), 0.19),
                    (l.t("Nachbar", "Adiacente"), 0.2),
                    (l.t("Bauteil", "Elemento"), 0.16),
                    (l.t("Fläche m²", "Area m²"), 0.15),
                    (l.t("Aufbau", "Tipo"), 0.18),
                ]
            }
        };
        if picks.get(self.part) != Some(&self.view.pick) {
            self.part = picks
                .iter()
                .position(|k| *k == self.view.pick)
                .unwrap_or_default();
            if let Some(&first) = picks.get(self.part) {
                self.view.pick = first;
            }
        }
        if let Some(i) = table(
            ui,
            r,
            "part-table",
            &cols,
            &rows,
            if picks.get(self.part) == Some(&self.view.pick) {
                Some(self.part)
            } else {
                picks.iter().position(|k| *k == self.view.pick)
            },
        ) {
            self.part = i;
            self.view.choose(&mut self.study, picks[i])
        }
    }
    fn rooms(&mut self, ui: &mut Ui, r: Rect) {
        let l = self.lang();
        let wall = r.with_max_y(r.top() + r.height() * 0.54);
        panel(ui.painter(), wall);
        let orig = self.view.tab;
        self.view.tab = 2;
        if let Some(pick) = building::draw(ui, wall.shrink(8.), &self.study, &mut self.view) {
            self.view.choose(&mut self.study, pick)
        }
        self.view.tab = orig;
        let rows = self
            .study
            .case()
            .model
            .zones
            .iter()
            .map(|z| {
                vec![
                    z.name.clone(),
                    floor(l, &self.study.case().model.shell, z.floor),
                    n(l, z.area, 2, "m²"),
                    n(l, z.height, 2, "m"),
                    n(l, z.volume, 1, "m³"),
                ]
            })
            .collect::<Vec<_>>();
        if let Some(i) = table(
            ui,
            r.with_min_y(wall.bottom() + 12.),
            "zonen",
            &[
                (l.t("Raum", "Locale"), 0.28),
                (l.t("Geschoss", "Piano"), 0.24),
                (l.t("Fläche", "Area"), 0.16),
                (l.t("Höhe", "Altezza"), 0.14),
                (l.t("Volumen", "Volume"), 0.18),
            ],
            &rows,
            Some(self.study.zone),
        ) {
            self.view.choose(&mut self.study, Pick::Room(i));
            self.per_zone = self
                .study
                .case()
                .per_zone
                .contains_key(&self.study.case().model.zones[i].id)
        }
    }
    fn heat(&mut self, ui: &mut Ui, mut r: Rect) {
        let l = self.lang();
        let c = self.study.case();
        let f = &c.fabric;
        let heat = if let Some(Output::Heat(h)) = self.study.output(Method::Heat) {
            Some(h)
        } else {
            None
        };
        let detail = self.page == Page::Materials;
        if detail {
            band(
                ui,
                &mut r,
                "mat-curve",
                &[
                    l.t("Aufbau", "Strati"),
                    l.t("Retention", "Ritenzione"),
                    l.t("Flüssigtransport", "Acqua liquida"),
                    l.t("Dampf", "Vapore"),
                    l.t("Gutachten","Perizia"),
                ],
                &mut self.subtab,
            );
            if self.subtab==4 {self.expertise_view(ui,r);return;}
            if self.subtab > 0 {
                let d = &f.layers[self.layer.min(f.layers.len() - 1)];
                material_curve(ui, r, l, split_layer(&d.name, l), crate::engine::hygro::curve_for(d), self.subtab);
                return;
            }
        }
        if !self.study.project.component && !detail && !c.parts.is_empty() && self.subtab == 0 {
            summary(
                ui,
                &mut r,
                &[
                    (
                        l.t("U Ø · Außenwände", "U media · pareti"),
                        opt(l, heat.map(|h| h.u), 3, "W/(m²K)"),
                    ),
                    (
                        l.t("Hüllfläche", "Superficie disperdente"),
                        opt(l, heat.map(|h| h.envelope), 2, "m²"),
                    ),
                    (
                        l.t("Hülle H", "Involucro H"),
                        opt(l, heat.map(|h| h.h), 2, "W/K"),
                    ),
                ],
            );
        } else if !detail {
            summary(
                ui,
                &mut r,
                &[
                    (
                        if c.assigned_walls() {
                            l.t("U · Wand im Detail", "U · dettaglio")
                        } else {
                            l.t("U · Außenwand", "U · Parete")
                        },
                        n(l, f.u(), 3, "W/(m²K)"),
                    ),
                    (
                        if c.assigned_walls() {
                            l.t("Wärmestrom · Detail", "Flusso · dettaglio")
                        } else {
                            l.t("Wärmestromdichte", "Flusso termico")
                        },
                        opt(l, heat.map(|h| h.flux), 2, "W/m²"),
                    ),
                    (
                        l.t("Hülle H", "Involucro H"),
                        opt(l, heat.map(|h| h.h), 1, "W/K"),
                    ),
                ],
            );
        }
        if !self.study.project.component && !detail && !c.parts.is_empty() {
            band(
                ui,
                &mut r,
                "thermal-parts",
                &[
                    l.t("Gebäudehülle", "Involucro"),
                    l.t("Wand im Detail", "Parete in dettaglio"),
                ],
                &mut self.subtab,
            );
            if self.subtab == 0 {
                let Some(h) = heat else {
                    let missing = c.parts.missing_walls(&c.model.inventory()).len();
                    empty(
                        ui,
                        r,
                        "Layers",
                        if missing > 0 {
                            l.t("Aufbauten ergänzen", "Completa le stratigrafie")
                        } else {
                            l.t("Berechnung ausstehend", "Calcolo in attesa")
                        },
                        if missing > 0 {
                            l.t(
                                "Allen Außenwänden einen Aufbau aus der Bibliothek zuordnen.",
                                "Assegna una stratigrafia a tutte le pareti esterne.",
                            )
                        } else {
                            l.t(
                                "Berechnen zeigt die Wärmeverluste je Bauteil.",
                                "Calcola per vedere le dispersioni per elemento.",
                            )
                        },
                    );
                    return;
                };
                let inv = c.model.inventory();
                let mut entries = h.components.iter().collect::<Vec<_>>();
                entries.sort_by(|a, b| b.h.total_cmp(&a.h));
                let mut rows = entries
                    .iter()
                    .map(|d| {
                        let name = inv
                            .0
                            .get(&d.key)
                            .map(|s| {
                                if s.key.starts_with("R-") || s.key.starts_with("B-") {
                                    format!("{} · {}", s.kind.name(l == Lang::It), s.label)
                                } else {
                                    format!("{} · {}", s.display_id(), s.label)
                                }
                            })
                            .unwrap_or_else(|| d.key.clone());
                        let label = c
                            .parts
                            .get(&d.key)
                            .map(|e| e.part.code())
                            .unwrap_or_else(|| l.t("Vorgabe", "Base").into());
                        vec![name, label, l.num(d.area, 2), l.num(d.u, 3), l.num(d.h, 2)]
                    })
                    .collect::<Vec<_>>();
                let other = c.bridge_h().unwrap_or(f64::NAN);
                if other != 0. {
                    rows.push(vec![
                        l.t("Wärmebrücken", "Ponti termici").into(),
                        "ψ × L + χ".into(),
                        "–".into(),
                        "–".into(),
                        l.num(other, 2),
                    ]);
                }
                let click = table(
                    ui,
                    r,
                    "transmission",
                    &[
                        (l.t("Bauteil", "Elemento"), 0.33),
                        (l.t("Aufbau", "Tipo"), 0.19),
                        ("A · m²", 0.14),
                        ("U · W/(m²K)", 0.2),
                        ("H · W/K", 0.14),
                    ],
                    &rows,
                    None,
                );
                let focus = click
                    .and_then(|i| entries.get(i))
                    .map(|d| d.key.clone())
                    .filter(|k| inv.0.contains_key(k));
                if let Some(key) = focus {
                    self.open_components(Some(&key))
                }
                return;
            }
        }
        let cut = r.height() * if detail { 0.45 } else { 0.59 };
        layers(
            ui,
            r.with_max_y(r.top() + cut),
            c,
            l,
            &mut self.layer,
            heat.map(|h| h.interfaces.as_slice()),
        );
        let rows = f
            .layers
            .iter()
            .enumerate()
            .map(|(i, d)| {
                vec![
                    format!("{:02}   {}", i + 1, split_layer(&d.name, l)),
                    l.num(d.mm, 1),
                    l.num(d.conductivity, 4),
                    l.num(d.mm / 1000. / d.conductivity, 3),
                    l.num(d.mu, 1),
                ]
            })
            .collect::<Vec<_>>();
        if let Some(i) = table(
            ui,
            r.with_min_y(r.top() + cut + 12.),
            "layers",
            &[
                (l.t("Außen → innen", "Esterno → interno"), 0.34),
                ("d · mm", 0.14),
                ("λ · W/(mK)", 0.2),
                ("R · m²K/W", 0.2),
                ("μ", 0.12),
            ],
            &rows,
            Some(self.layer),
        ) {
            self.layer = i
        }
    }

    fn site(&mut self, ui: &mut Ui, mut r: Rect) {
        let l = self.lang();
        let s = &self.site_edit;
        let linked = self.study.project.check_weather().is_ok();
        let same = self.study.project.site.country == s.country
            && self.study.project.site.lat == s.lat
            && self.study.project.site.lon == s.lon
            && self.study.project.site.city == s.city;
        summary(
            ui,
            &mut r,
            &[
                (
                    l.t("Standort", "Sito"),
                    format!("{} · {}", s.country, s.city),
                ),
                (
                    l.t("Plan-Nord", "Nord del progetto"),
                    if s.oriented {
                        n(l, s.north, 1, "°")
                    } else {
                        l.t("Offen", "Aperto").into()
                    },
                ),
                (
                    l.t("Wetterdaten", "Dati meteo"),
                    if linked && same {
                        l.t("Zugeordnet", "Associati")
                    } else {
                        l.t("Offen", "Aperto")
                    }
                    .into(),
                ),
            ],
        );
        let t = r.with_max_y(r.top() + r.height() * 0.55);
        let p = ui.painter();
        panel(p, t);
        let pt = pos2(t.left() + t.width() * 0.27, t.center().y);
        let radius = (t.height() * 0.37).min(t.width() * 0.2);
        let compass = |a: f64, k: f32| {
            pt + vec2(a.to_radians().sin() as f32, -a.to_radians().cos() as f32) * (k * radius)
        };
        p.circle(pt, radius, PAPER, Stroke::new(1_f32, LINE));
        for (i, key) in ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
            .iter()
            .enumerate()
        {
            let v = i as f64 * 45.;
            stroke(p, pt, compass(v, 1.), 1., LINE);
            middle(p, compass(v, 1.14), key, bold(11.), DIM)
        }
        let f = self
            .study
            .case()
            .model
            .faces
            .iter()
            .find(|f| f.from == self.study.zone && f.outside());
        let az = f
            .map(|f| f.bearing(s.north))
            .unwrap_or(self.study.case().moisture.azimuth);
        let axis = vec2(az.to_radians().cos() as f32, az.to_radians().sin() as f32) * radius * 0.52;
        stroke(p, pt - axis, pt + axis, 5., INK);
        p.arrow(pt, compass(az, 0.84) - pt, Stroke::new(3_f32, PET));
        p.circle_filled(pt, 4., INK);
        let x = t.center().x + 14.;
        let y = t.center().y;
        let width = t.right() - x - 14.;
        fit(
            p,
            boxat(x, y - 75., width, 22.),
            l.t("FASSADENAUSRICHTUNG", "ORIENTAMENTO FACCIATA"),
            bold(11.),
            PET,
        );
        fit(
            p,
            boxat(x, y - 45., width, 31.),
            &format!(
                "{} · {}",
                f.map_or_else(
                    || l.t("Bewitterung", "Esposizione").into(),
                    |f| format!("W-{:02}", f.wall)
                ),
                n(l, az, 1, "°")
            ),
            title(22.),
            INK,
        );
        para(p,boxat(x,y,width,t.bottom()-y-5.),l.t("Azimut im Uhrzeigersinn ab Nord. Im Plan hinterlegte Richtungen haben Vorrang. Die Bewitterung ist separat einstellbar.","Azimut in senso orario da nord. Le direzioni del disegno hanno precedenza. L’esposizione alla pioggia si imposta a parte."),font(13.),DIM);
        let m = &self.study.case().model;
        let rows = m
            .zones
            .iter()
            .map(|z| {
                let a = self.study.case().usage_for(z);
                vec![
                    z.name.clone(),
                    format!("{}–{} h", a.start_hour, a.end_hour),
                    n(l, a.heat, 1, "°C"),
                    n(l, a.cool, 1, "°C"),
                    n(l, a.air_change, 2, "1/h"),
                ]
            })
            .collect::<Vec<_>>();
        if let Some(i) = table(
            ui,
            r.with_min_y(t.bottom() + 12.),
            "site",
            &[
                (l.t("Zone", "Zona"), 0.25),
                (l.t("Nutzung", "Utilizzo"), 0.19),
                (l.t("Heizen", "Caldo"), 0.18),
                (l.t("Kühlen", "Freddo"), 0.18),
                (l.t("Luftwechsel", "Ricambio"), 0.2),
            ],
            &rows,
            Some(self.study.zone),
        ) {
            self.view.choose(&mut self.study, Pick::Room(i));
            self.go(Page::Rooms)
        }
    }
    fn weather(&mut self, ui: &mut Ui, mut r: Rect) {
        let l = self.lang();
        let w = &self.study.project.weather;
        let m = &self.study.case().moisture;
        if w.hours.is_empty() {
            empty(ui,r,"ChartSpline",l.t("Noch keine Wetterdaten","Nessun dato meteo"),l.t("Stündliche Wetterdaten als CSV öffnen oder hierher ziehen. Beginn und Ende werden aus der Zeitreihe gelesen.","Aprire un file CSV di dati orari o trascinarlo qui. Il periodo viene letto dalla serie temporale."));
            return;
        }
        let key = crate::store::fingerprint(&(
            &w.digest,
            m.azimuth,
            m.exposure,
            m.deposition,
            m.retained,
        ));
        if self.months.as_ref().is_none_or(|v| v.0 != key) {
            self.months = Some((key, w.aggregate(m), w.hours.iter().all(|h| h.ghi.is_none())))
        }
        let (_, months, no_radiation) = self.months.as_ref().unwrap();
        let rain = months.iter().map(|a| a.rain).sum::<f64>();
        let drive = months.iter().map(|a| a.driving).sum::<f64>();
        summary(
            ui,
            &mut r,
            &[
                (
                    l.t("Wetterreihe", "Serie meteo"),
                    format!("{} h", w.hours.len()),
                ),
                (l.t("Regen", "Pioggia"), n(l, rain, 1, "mm")),
                (
                    l.t("Schlagregen", "Pioggia battente"),
                    n(l, drive, 1, "kg/m²"),
                ),
            ],
        );
        band(
            ui,
            &mut r,
            "weather",
            &[
                l.t("Niederschlag", "Precipitazioni"),
                l.t("Temperatur", "Temperatura"),
                l.t("Feuchte", "Umidità"),
                l.t("Wind", "Vento"),
                l.t("Strahlung", "Radiazione"),
            ],
            &mut self.subtab,
        );
        let mut labels = Vec::new();
        let mut x = Vec::new();
        let mut y = Vec::new();
        let hourly = self.year == 1 || w.hours.len() < 96 || self.subtab == 3;
        let start = if hourly {
            (self.hour.min(w.hours.len() - 1) / 168) * 168
        } else {
            0
        };
        if hourly {
            for h in w.hours.iter().skip(start).take(168) {
                labels.push(if w.hours.len() <= 24 {
                    h.time.format("%H h").to_string()
                } else {
                    h.time.format("%d.%m %H").to_string()
                });
                x.push(match self.subtab {
                    0 => h.rain,
                    1 => h.t,
                    2 => h.rh,
                    3 => h.wind,
                    _ => h.ghi.unwrap_or(f64::NAN),
                });
                y.push(h.rain_load(m.azimuth, m.exposure, m.deposition));
            }
        } else {
            for a in months {
                labels.push(format!("{:02}/{}", a.month, a.year % 100));
                x.push(match self.subtab {
                    0 => a.rain,
                    1 => a.temp,
                    2 => a.humidity,
                    _ => a.solar,
                });
                y.push(a.driving)
            }
        }
        let title = [
            l.t("Regen und Fassadenlast", "Pioggia e carico sulla facciata"),
            l.t("Außentemperatur", "Temperatura esterna"),
            l.t("Relative Luftfeuchte", "Umidità relativa"),
            l.t("Windgeschwindigkeit", "Velocità del vento"),
            l.t("Globalstrahlung", "Radiazione globale"),
        ][self.subtab];
        let units = [
            "mm",
            "°C",
            "%",
            "m/s",
            if hourly { "W/m²" } else { "kWh/m²" },
        ];
        let mut series = vec![(
            if self.subtab == 0 {
                l.t("Regen", "Pioggia")
            } else {
                title
            },
            x.as_slice(),
            if self.subtab == 0 { SEL } else { PET },
        )];
        if self.subtab == 0 {
            series.push((l.t("Schlagregen", "Pioggia battente"), y.as_slice(), CYAN))
        }
        let rr = r.with_max_y(r.bottom() - 49.);
        if self.subtab == 4 && *no_radiation {
            empty(
                ui,
                rr,
                "sun",
                l.t("Strahlung fehlt", "Radiazione mancante"),
                l.t(
                    "Die Wetterreihe enthält keine Globalstrahlung.",
                    "La serie non contiene radiazione globale.",
                ),
            )
        } else if let Some(i) = graph(
            ui,
            rr,
            l,
            title,
            units[self.subtab],
            &series,
            &labels,
            Some(if hourly {
                self.hour.saturating_sub(start)
            } else {
                self.chart
            }),
            matches!(self.subtab, 0 | 4),
            "climate",
        ) {
            if hourly {
                self.hour = start + i
            } else {
                self.chart = i;
                self.hour = months[..i].iter().map(|q| q.count).sum()
            }
        }
        let b = boxat(r.left(), r.bottom() - 35., 183., 35.);
        if let Some(i) = tabs(
            ui,
            b,
            "window",
            &[l.t("Monate", "Mesi"), l.t("Stunden", "Ore")],
            hourly as usize,
        ) {
            self.year = i
        }
        let mut controls = sub(
            ui,
            boxat(b.right() + 14., b.top(), r.right() - b.right() - 14., 35.),
            "weather-time",
        );
        timeline(&mut controls, &mut self.hour, w.hours.len(), |i| {
            w.hours[i].time.format("%d.%m.%Y  %H UTC").to_string()
        });
    }
    fn science(&mut self, ui: &mut Ui, mut r: Rect) {
        if self.page==Page::Hygro && self.moisture_switch(ui,&mut r){return;}
        if self.page==Page::Bridge&&self.joint_page(ui,&mut r){return;}
        let l = self.lang();
        let method = self.page.method().unwrap();
        let out = self.study.output(method);
        let project = &self.study.project;
        if self.page == Page::Hygro {
            let run = if self.show_archive {
                self.archive.as_ref()
            } else if let Some(Output::Hygro(v)) = out {
                Some(v)
            } else {
                None
            };
            if let Some(run) = run {
                let res = &run.result;
                let [nx, ny, nz] = res.shape();
                self.frame = self.frame.min(res.frames.len() - 1);
                let frame = &res.frames[self.frame];
                let total = res.frames.len();
                let time = frame.time.format("%d.%m.%Y · %H h").to_string();
                summary(
                    ui,
                    &mut r,
                    &[
                        (
                            if self.show_archive {
                                l.t("Archiv · UTC", "Archivio · UTC")
                            } else {
                                l.t("Zeit · UTC", "Ora · UTC")
                            },
                            time,
                        ),
                        (
                            l.t("Wasser im Bauteil", "Acqua nell’elemento"),
                            n(l, frame.water_kg, 4, "kg"),
                        ),
                        (l.t("Raster", "Griglia"), format!("{nx} × {ny} × {nz}")),
                    ],
                );
                band(
                    ui,
                    &mut r,
                    "field",
                    &[
                        l.t("Temperatur", "Temperatura"),
                        l.t("Relative Feuchte", "Umidità relativa"),
                        l.t("Wassergehalt", "Contenuto d’acqua"),
                        l.t("Verlauf", "Andamento"),
                    ],
                    &mut self.variable,
                );
                let rr = r.with_max_y(r.bottom() - 49.);
                let axes: [Vec<f64>; 3] = std::array::from_fn(|i| {
                    res.project["axes"][i]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_f64().unwrap_or_default())
                        .collect()
                });
                if self.variable == 3 {
                    let xs = res.frames.iter().map(|q| q.water_kg).collect::<Vec<_>>();
                    let ts = res
                        .frames
                        .iter()
                        .map(|q| q.time.format("%d. %Hh").to_string())
                        .collect::<Vec<_>>();
                    if let Some(i) = graph(
                        ui,
                        rr,
                        l,
                        l.t("Wassermasse im Bauteil", "Massa d’acqua nell’elemento"),
                        "kg",
                        &[("Σ", &xs, PET)],
                        &ts,
                        Some(self.frame),
                        false,
                        "water",
                    ) {
                        self.frame = i
                    }
                } else {
                    let v = self.variable;
                    let read = |i: usize| frame.fields[i].as_ref().map(|q| [q.t, q.rh, q.water][v]);
                    let label = if self.show_archive {
                        l.t(
                            "Archiv · getrennt vom Projekt",
                            "Archivio · separato dal progetto",
                        )
                    } else {
                        l.t("Bauteil", "Elemento")
                    };
                    let unit = ["°C", "%", "kg/m³"][v];
                    if self.chart == 3 {
                        super::volume::draw(
                            ui,
                            rr,
                            l,
                            &axes,
                            &mut self.slice,
                            &mut self.cell,
                            &mut self.yaw,
                            read,
                            label,
                            unit,
                            1,
                        )
                    } else {
                        section(
                            ui,
                            rr,
                            l,
                            &axes,
                            &mut self.slice,
                            &mut self.cell,
                            self.chart,
                            read,
                            label,
                            unit,
                            1,
                            self.isolines,
                        );
                    }
                }
                let mut controls = sub(ui, r.with_min_y(r.bottom() - 37.), "frame");
                timeline(&mut controls, &mut self.frame, total, |i| {
                    res.frames[i].time.format("%d.%m.%Y · %H UTC").to_string()
                });
            } else {
                let m = &self.study.case().moisture;
                summary(
                    ui,
                    &mut r,
                    &[
                        (l.t("Rechenzeitraum", "Periodo"), format!("{} h", m.hours)),
                        (
                            l.t("Zielraster", "Griglia richiesta"),
                            format!("{} × {} × {}", m.nx, m.ny, if m.three_d { m.nz } else { 1 }),
                        ),
                        (
                            l.t("Zeitschritt bis", "Passo massimo"),
                            n(l, m.step_min, 1, "min"),
                        ),
                    ],
                );
                let graphic = r.with_max_y(r.bottom() - 109.);
                layers(ui, graphic, self.study.case(), l, &mut self.layer, None);
                let mut u = sub(ui, r.with_min_y(graphic.bottom() + 12.), "hint");
                if let Err(e) = project.check_weather() {
                    note(&mut u, &e.to_string(), true)
                } else {
                    note(&mut u,l.t("„Simulation starten“ berechnet Wärme und Feuchte lokal mit den Materialkurven und dem gewählten Wetter.","«Avvia simulazione» calcola calore e umidità in locale con le curve dei materiali e i dati climatici selezionati."),false)
                }
            }
            return;
        }
        let Some(out) = out else {
            let problem = self.study.case().model.ready().err().or_else(|| {
                if method == Method::Energy {
                    project.check_weather().err()
                } else {
                    None
                }
            });
            let reason=problem.map(|e|e.to_string()).unwrap_or_else(||l.t("Eingaben prüfen und die Berechnung starten. Nach einer Änderung bleiben frühere Ergebnisse aus der aktuellen Auswertung ausgeschlossen.","Controllare i dati e avviare il calcolo. Dopo una modifica, i risultati precedenti sono esclusi dalla valutazione corrente.").into());
            empty(
                ui,
                r,
                self.page.icon(),
                l.t("Berechnung ausstehend", "Calcolo in attesa"),
                &reason,
            );
            return;
        };
        match out {
            Output::Bridge(b) => {
                let f = &b.field;
                summary(
                    ui,
                    &mut r,
                    &[
                        ("ψ", n(l, b.psi, 4, "W/(mK)")),
                        ("χ", opt(l, b.chi, 4, "W/K")),
                        (
                            l.t("Innen · Minimum", "Interno · Minimo"),
                            n(l, f.surface_min, 2, "°C"),
                        ),
                    ],
                );
                band(
                    ui,
                    &mut r,
                    "plane",
                    &["XY", "XZ", "YZ", "3D"],
                    &mut self.chart,
                );
                let quantity = self.variable;
                let fabric = &self.study.case().fabric;
                let label = [
                    l.t("Temperatur im Anschluss", "Temperatura nel nodo"),
                    l.t("Wärmeleitfähigkeit", "Conduttività termica"),
                    l.t(
                        "Wärmestromdichte nach außen",
                        "Flusso termico verso l’esterno",
                    ),
                ][quantity];
                let unit = ["°C", "W/(mK)", "W/m²"][quantity];
                let digits = if quantity == 1 { 3 } else { 2 };
                let read = |i: usize| {
                    Some(match quantity {
                        0 => f.t[i],
                        1 => f.conductivity[i],
                        _ => f.flux(i, 0, fabric.inside, fabric.outside, fabric.rsi, fabric.rse),
                    })
                };
                if self.chart == 3 {
                    super::volume::draw(
                        ui,
                        r,
                        l,
                        &f.axes,
                        &mut self.slice,
                        &mut self.cell,
                        &mut self.yaw,
                        read,
                        label,
                        unit,
                        digits,
                    )
                } else {
                    section(
                        ui,
                        r,
                        l,
                        &f.axes,
                        &mut self.slice,
                        &mut self.cell,
                        self.chart,
                        read,
                        label,
                        unit,
                        digits,
                        self.isolines && quantity == 0,
                    );
                }
            }
            Output::Energy(e) => {
                let z = &e.zones[self.study.zone];
                let hours = e.hours;
                self.hour = self.hour.min(hours - 1);
                if self.page == Page::Energy {
                    summary(
                        ui,
                        &mut r,
                        &[
                            (l.t("Heizwärme", "Riscaldamento"), n(l, e.heat, 1, "kWh")),
                            (l.t("Kühlenergie", "Raffrescamento"), n(l, e.cool, 1, "kWh")),
                            (
                                l.t("Heizspitze", "Picco termico"),
                                n(l, e.peak_heat, 2, "kW"),
                            ),
                        ],
                    );
                    band(
                        ui,
                        &mut r,
                        "energy",
                        &[
                            l.t("Gebäude · Monate", "Edificio · Mesi"),
                            l.t("Raum · Stunden", "Locale · Ore"),
                        ],
                        &mut self.subtab,
                    );
                    if self.subtab == 0 {
                        let names = e
                            .monthly
                            .iter()
                            .map(|q| format!("{:02}/{}", q.month, q.year % 100))
                            .collect::<Vec<_>>();
                        let a = e.monthly.iter().map(|m| m.heat).collect::<Vec<_>>();
                        let b = e.monthly.iter().map(|m| m.cool).collect::<Vec<_>>();
                        let c = e.monthly.iter().map(|m| m.solar).collect::<Vec<_>>();
                        if let Some(i) = graph(
                            ui,
                            r,
                            l,
                            l.t(
                                "Energiebilanz im Wetterzeitraum",
                                "Bilancio nel periodo meteo",
                            ),
                            "kWh",
                            &[
                                (l.t("Heizen", "Caldo"), &a, WARM),
                                (l.t("Kühlen", "Freddo"), &b, PET),
                                (l.t("Solar", "Solare"), &c, SEL),
                            ],
                            &names,
                            Some(self.chart),
                            true,
                            "monthly",
                        ) {
                            self.chart = i;
                            self.hour = e.monthly[..i].iter().map(|m| m.hours as usize).sum()
                        }
                        return;
                    }
                } else {
                    let a = &z[self.hour];
                    summary(
                        ui,
                        &mut r,
                        &[
                            (l.t("Operativ", "Operante"), n(l, a.operative, 1, "°C")),
                            ("CO₂", n(l, a.co2, 0, "ppm")),
                            (
                                l.t("Relative Feuchte", "Umidità relativa"),
                                n(l, a.rh, 1, "%"),
                            ),
                        ],
                    );
                    band(
                        ui,
                        &mut r,
                        "air",
                        &[
                            l.t("Temperatur", "Temperatura"),
                            "CO₂",
                            l.t("Feuchte", "Umidità"),
                            l.t("Kondensat", "Condensa"),
                        ],
                        &mut self.subtab,
                    );
                }
                let start = self.hour / 168 * 168;
                let slice = &z[start..hours.min(start + 168)];
                let labels = (0..slice.len())
                    .map(|i| {
                        (e.start + chrono::Duration::hours((start + i) as i64))
                            .format(if hours > 24 { "%d. %Hh" } else { "%H h" })
                            .to_string()
                    })
                    .collect::<Vec<_>>();
                let mut a = Vec::new();
                let mut b = Vec::new();
                let mut surface = Vec::new();
                let energy = self.page == Page::Energy;
                for t in slice {
                    if energy {
                        a.push(t.heat);
                        b.push(t.cool)
                    } else {
                        a.push([t.air, t.co2, t.rh, t.condensate_g][self.subtab]);
                        if self.subtab == 0 {
                            b.push(t.operative);
                            surface.push(t.surface)
                        }
                    }
                }
                let mut series = vec![(
                    if energy {
                        l.t("Heizen", "Caldo")
                    } else {
                        [
                            l.t("Luft", "Aria"),
                            "CO₂",
                            "RH",
                            l.t("Kondensat", "Condensa"),
                        ][self.subtab]
                    },
                    a.as_slice(),
                    if energy { WARM } else { PET },
                )];
                if !b.is_empty() {
                    series.push((
                        if energy {
                            l.t("Kühlen", "Freddo")
                        } else {
                            l.t("Operativ", "Operante")
                        },
                        b.as_slice(),
                        if energy { PET } else { WARM },
                    ))
                }
                if !surface.is_empty() {
                    series.push((l.t("Oberfläche", "Superficie"), surface.as_slice(), SEL))
                }
                let rr = r.with_max_y(r.bottom() - 48.);
                if let Some(i) = graph(
                    ui,
                    rr,
                    l,
                    &self.study.case().model.zones[self.study.zone].name,
                    if energy {
                        "kW"
                    } else {
                        ["°C", "ppm", "%", "g"][self.subtab]
                    },
                    &series,
                    &labels,
                    Some(self.hour - start),
                    false,
                    "hours",
                ) {
                    self.hour = start + i
                }
                let mut u = sub(ui, r.with_min_y(r.bottom() - 36.), "time-energy");
                timeline(&mut u, &mut self.hour, hours, |i| {
                    (e.start + chrono::Duration::hours(i as i64))
                        .format("%d.%m.%Y · %H UTC")
                        .to_string()
                });
            }

            Output::Light(d) => {
                let m = [&d.total, &d.direct, &d.diffuse, &d.reflected][self.variable.min(3)];
                let (a, b, c) = m.stats();
                summary(
                    ui,
                    &mut r,
                    &[
                        (l.t("Mittelwert", "Media"), n(l, b, 0, "lx")),
                        (l.t("Minimum", "Minimo"), n(l, a, 0, "lx")),
                        (l.t("Maximum", "Massimo"), n(l, c, 0, "lx")),
                    ],
                );
                band(
                    ui,
                    &mut r,
                    "light",
                    &[
                        l.t("Gesamt", "Totale"),
                        l.t("Direkt", "Diretta"),
                        l.t("Diffus", "Diffusa"),
                        l.t("Reflektiert", "Riflessa"),
                    ],
                    &mut self.variable,
                );
                let m = [&d.total, &d.direct, &d.diffuse, &d.reflected][self.variable];
                let room = &self.study.case().model.zones[self.study.zone];
                if !m.values.get(self.cell).is_some_and(Option::is_some) {
                    self.cell = m
                        .values
                        .iter()
                        .position(Option::is_some)
                        .unwrap_or_default()
                }
                heatmap(
                    ui,
                    r,
                    m,
                    &mut self.cell,
                    l,
                    &format!(
                        "{} · {} m",
                        room.name,
                        l.num(self.study.case().optics.workplane, 2)
                    ),
                    "lx",
                    0,
                    "daylight",
                    None,
                );
            }
            Output::Sound(sound) => {
                let choices = [
                    l.t("Raum", "Ambiente"),
                    l.t("Luftschall", "Aereo"),
                    l.t("Trittschall", "Calpestio"),
                    l.t("Anlagen", "Impianti"),
                    l.t("Außen", "Esterno"),
                    l.t("Fenster", "Finestre"),
                ];
                let prev = self.sound_case;
                band(ui, &mut r, "acoustics", &choices, &mut self.sound_case);
                if prev != self.sound_case {
                    self.subtab = 0
                }
                let i = self.sound_case;
                let band_data = &sound.bands[self.band];
                let value = sound_value(band_data, i);
                let unit = if i == 0 { "s" } else { "dB" };
                let key = if i == 0 {
                    "T₃₀"
                } else {
                    ["", "D", "L", "Lp", l.t("L innen", "L interno"), "R"][i]
                };
                let val = opt(l, value, if i == 0 { 3 } else { 1 }, unit);
                if i != 0 {
                    summary(
                        ui,
                        &mut r,
                        &[
                            (&format!("{key} · {} Hz", band_data.hz), val),
                            (
                                l.t("Absorptionsfläche", "Area assorbente"),
                                n(l, band_data.area, 2, "m²"),
                            ),
                            (l.t("Volumen", "Volume"), n(l, sound.volume, 1, "m³")),
                        ],
                    );
                }
                if i == 0 || i == 3 {
                    band(
                        ui,
                        &mut r,
                        "ac-graphic",
                        &[
                            l.t("Oktavbänder", "Ottave"),
                            l.t("Abklingen", "Decadimento"),
                            l.t("Schallfeld", "Campo sonoro"),
                            l.t("Schallwege", "Percorsi"),
                        ],
                        &mut self.subtab,
                    )
                }
                let labels = BANDS.iter().map(|n| n.to_string()).collect::<Vec<_>>();
                match self.subtab {
                    1 => {
                        let end = band_data
                            .decay
                            .iter()
                            .position(|v| *v < -58.)
                            .unwrap_or(band_data.decay.len() - 1)
                            + 1;
                        let values = &band_data.decay[..end];
                        let ts = (0..end)
                            .map(|j| format!("{} ms", 10 * j))
                            .collect::<Vec<_>>();
                        graph(
                            ui,
                            r,
                            l,
                            &format!(
                                "{}  ·  {} Hz",
                                l.t("Energieabfall", "Decadimento energetico"),
                                band_data.hz
                            ),
                            "dB",
                            &[("L", values, PET)],
                            &ts,
                            None,
                            false,
                            "decay",
                        );
                    }
                    2 => heatmap(
                        ui,
                        r,
                        &sound.map,
                        &mut self.cell,
                        l,
                        if self.study.case().sound.present[3] {
                            l.t(
                                "Schalldruckpegel · 500 Hz · ohne Dämpfer",
                                "Livello di pressione · 500 Hz · senza silenziatore",
                            )
                        } else {
                            l.t(
                                "Raumübertragung · 500 Hz · Lw = 0 dB",
                                "Trasferimento · 500 Hz · Lw = 0 dB",
                            )
                        },
                        "dB",
                        1,
                        "pressure",
                        None,
                    ),
                    3 => paths(ui, r, sound, self.study.case(), self.study.zone, l),
                    _ => {
                        let values = sound
                            .bands
                            .iter()
                            .map(|a| sound_value(a, i).unwrap_or(f64::NAN))
                            .collect::<Vec<_>>();
                        if values.iter().all(|v| v.is_nan()) {
                            if !self.study.case().parts.is_empty()
                                && (i == 1 && sound.adjacent.is_some()
                                    || i == 2 && sound.above.is_some()
                                    || i == 4 && sound.facade_area > 0.
                                    || i == 5 && sound.window_area > 0.)
                            {
                                empty(ui,r,"sound",l.t("Übertragungsweg offen","Percorso incompleto"),l.t("Oktavdaten der Bauteile, Türen, Flanken und Quellen prüfen.","Verifica i dati in ottave di elementi, porte, percorsi laterali e sorgenti."));
                                return;
                            }
                            if !self.study.case().sound.source_present(i) {
                                empty(ui,r,"sound",l.t("Prüfdaten fehlen","Dati mancanti"),l.t("Vollständige Oktavbänder für diesen Übertragungsweg laden.","Caricare le ottave complete per questo percorso."));
                                return;
                            }
                            empty(ui,r,"sound",l.t("Kein auswertbarer Weg","Nessun percorso valutabile"),match i{1=>l.t("Eine gemeinsame Trennwand mit einer benachbarten Zone fehlt.","Manca una parete divisoria con una zona adiacente."),2=>l.t("Über diesem Raum liegt keine zugeordnete Zone.","Nessuna zona è collegata sopra il locale."),0=>l.t("Kein stabiler Abfall um 30 dB. Absorption und Strahlzahl prüfen.","Decadimento di 30 dB non rilevato. Verificare assorbimento e raggi."),_=>l.t("Eine passende Außenfläche fehlt.","Manca una superficie esterna adatta.")});
                        } else {
                            let b = if i == 0 {
                                sound.bands.iter().map(|q| q.diffuse_s).collect::<Vec<_>>()
                            } else if i == 5 {
                                sound
                                    .bands
                                    .iter()
                                    .map(|q| q.composite.unwrap_or(f64::NAN))
                                    .collect()
                            } else {
                                vec![]
                            };
                            let mut series = vec![(key, values.as_slice(), PET)];
                            if !b.is_empty() {
                                series.push((
                                    if i == 0 {
                                        l.t("Sabine · Vergleich", "Sabine · confronto")
                                    } else {
                                        l.t("Fassade", "Facciata")
                                    },
                                    b.as_slice(),
                                    WARM,
                                ))
                            }
                            if let Some(ix) = graph(
                                ui,
                                r,
                                l,
                                &format!("{} · Hz", l.pair(SUBJECTS[7 + i])),
                                unit,
                                &series,
                                &labels,
                                Some(self.band),
                                false,
                                "octaves",
                            ) {
                                self.band = ix
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    fn compare(&mut self, ui: &mut Ui, mut r: Rect) {
        let l = self.lang();
        let a = &self.study;
        let i = if a.selected == 0 { 1 } else { a.selected };
        let base = crate::report::metrics(a, 0, l);
        let target = crate::report::metrics(a, i, l);
        let name = &a.project.cases[i].name;
        let zone = &a.project.cases[0].model.zones[a.zone];
        let caption = format!(
            "{}   ·   {}   /   Δ = {} − A",
            zone.name,
            l.t("Vergleich mit A", "Confronto con A"),
            name
        );
        fit(
            ui.painter(),
            boxat(r.left(), r.top(), r.width(), 24.),
            &caption,
            font(13.),
            DIM,
        );
        r.min.y += 34.;
        let mut rows = Vec::new();
        for (q, t) in base.iter().zip(&target) {
            let diff = crate::report::delta(a, i, t, q);
            let delta = if let Some(v) = diff {
                format!(
                    "{}{}",
                    if v > 0.5 * 10f64.powi(-(q.precision as i32)) {
                        "+"
                    } else {
                        ""
                    },
                    l.num(v, q.precision)
                )
            } else {
                "–".into()
            };
            rows.push(vec![
                q.name.clone(),
                q.unit.into(),
                q.formatted(l),
                t.formatted(l),
                delta,
            ])
        }
        if let Some(j) = table(
            ui,
            r,
            "compare",
            &[
                (l.t("Kennwert", "Grandezza"), 0.35),
                (l.t("Einheit", "Unità"), 0.16),
                ("A", 0.16),
                (name, 0.16),
                ("Δ", 0.17),
            ],
            &rows,
            None,
        ) {
            self.choose_case(i);
            if let Some(k) = base[j].subject {
                self.open_subject(k)
            } else {
                self.go(Page::Model)
            }
        }
    }
    pub(super) fn open_subject(&mut self, i: usize) {
        self.subject = i;
        self.go(Page::subject(i));
        if i >= 7 {
            self.subtab = 0;
            self.sound_case = i - 7
        }
        if i == 5 {
            self.subtab = 1
        }
    }
    fn review(&mut self, ui: &mut Ui, mut r: Rect) {
        let l = self.lang();
        let a = &self.study;
        let p = &a.project;
        let methods = Method::ALL
            .into_iter()
            .filter(|m| m.applies(p))
            .collect::<Vec<_>>();
        let all = methods
            .iter()
            .copied()
            .map(|method| {
                let record = a.active(method, a.selected, a.zone);
                let old = a.records.iter().any(|rec| {
                    rec.case == a.selected
                        && rec.zone == method.zone(a.zone)
                        && rec.result.method() == method
                });
                vec![
                    method.name(l).into(),
                    if record.is_some() {
                        l.t("Aktuell", "Attuale")
                    } else if old {
                        l.t("Geändert", "Modificato")
                    } else {
                        l.t("Offen", "Aperto")
                    }
                    .into(),
                    record
                        .map(|q| format!("{} ms", q.elapsed_ms))
                        .unwrap_or_else(|| "–".into()),
                    record
                        .map(|q| q.stamp.chars().take(12).collect())
                        .unwrap_or_default(),
                ]
            })
            .collect::<Vec<_>>();
        let fresh = methods.iter().filter(|&&m| a.output(m).is_some()).count();
        summary(
            ui,
            &mut r,
            &[
                (
                    l.t("Aktuelle Läufe", "Calcoli attuali"),
                    format!("{} / {}", fresh, methods.len()),
                ),
                (
                    l.t("Offene Planstellen", "Questioni del piano"),
                    (a.case().model.gaps.len() + a.case().model.questions.len()).to_string(),
                ),
                (
                    l.t("Fachlich freigegeben", "Metodi approvati"),
                    "0 / 13".into(),
                ),
            ],
        );
        let first = (r.height() * 0.65).min(291.);
        let choice = table(
            ui,
            r.with_max_y(r.top() + first),
            "review",
            &[
                (l.t("Verfahren", "Metodo"), 0.32),
                (l.t("Eingaben", "Dati"), 0.23),
                (l.t("Laufzeit", "Durata"), 0.18),
                ("SHA-256", 0.27),
            ],
            &all,
            None,
        );
        let mut u = sub(ui, r.with_min_y(r.top() + first + 13.), "check-content");
        ScrollArea::vertical().id_salt("notices").show(&mut u, |u| {
            let model = &a.case().model;
            if !model.questions.is_empty() || !model.gaps.is_empty() {
                heading(u, l.t("Angaben aus dem Plan", "Dati della pianta"));
                for q in &model.questions {
                    text(u, crate::model::question_text(q, l))
                }
                for gap in &model.gaps {
                    text(u, &gap.to_string())
                }
                u.add_space(4.);
            }
            for message in crate::report::calculation_checks(a, l, false) {
                note(u, &message, true)
            }
            text(u, &format!("{} · {}", p.sheet, p.uid));
        });
        if let Some(i) = choice {
            self.open_subject([0, 1, 3, 6, 7, 2][methods[i].index()])
        }
    }
    fn rules(&mut self, ui: &mut Ui, mut r: Rect) {
        let l = self.lang();
        let a = &self.study;
        let s = &a.project.site;
        let notes = a.project.notes.get(&s.key());
        let names = crate::rules::all(l);
        summary(
            ui,
            &mut r,
            &[
                (
                    l.t("Geltungsbereich", "Ambito"),
                    format!("{} · {}", s.country, s.city),
                ),
                (l.t("Stichtag", "Data"), s.date.clone()),
                (l.t("Geprüfte Themen", "Temi verificati"), "0 / 13".into()),
            ],
        );
        let mut mode = self.matrix as usize;
        band(
            ui,
            &mut r,
            "scope-view",
            &[
                l.t("Prüfplan", "Piano delle verifiche"),
                l.t("Ländervergleich", "Confronto paesi"),
            ],
            &mut mode,
        );
        self.matrix = mode == 1;
        if !self.matrix {
            let pack = crate::rules::pack(s);
            let rows = SUBJECTS
                .iter()
                .enumerate()
                .map(|(i, &t)| {
                    let item = notes.and_then(|m| m.get(&i));
                    let source = item
                        .map(|v| v.source.trim())
                        .filter(|v| !v.is_empty())
                        .unwrap_or(l.t("Offen", "Da definire"));
                    vec![
                        l.pair(t).to_owned(),
                        source.to_owned(),
                        crate::rules::state(pack, s, i, item).name(l).to_owned(),
                    ]
                })
                .collect::<Vec<_>>();
            if let Some(i) = table(
                ui,
                r,
                "plan",
                &[
                    (l.t("Prüfthema", "Tema"), 0.44),
                    (l.t("Quelle", "Fonte"), 0.24),
                    (l.t("Prüfstand", "Stato"), 0.32),
                ],
                &rows,
                Some(self.subject),
            ) {
                self.subject = i
            }
            return;
        }
        let cols = [
            (l.t("Prüfthema", "Tema"), 0.4),
            ("DE", 0.2),
            ("AT", 0.2),
            ("IT", 0.2),
        ];
        let rows = SUBJECTS
            .iter()
            .enumerate()
            .map(|(i, &t)| {
                let mut row = vec![l.pair(t).into()];
                for pack in names {
                    let status = if pack.code == s.country {
                        crate::rules::state(pack, s, i, notes.and_then(|m| m.get(&i)))
                    } else {
                        crate::rules::State::Unreviewed
                    };
                    row.push(status.name(l).into())
                }
                row
            })
            .collect::<Vec<_>>();
        if let Some(i) = table(ui, r, "rules", &cols, &rows, Some(self.subject)) {
            self.subject = i
        }
    }
    fn report(&mut self, ui: &mut Ui, r: Rect) {
        let l = self.language_report;
        let s = &self.study;
        let a = &s.project;
        let p = ui.painter();
        let rect = r.shrink2(vec2((r.width() * 0.06).min(45.), 1.));
        panel(p, rect);
        let rect = rect.shrink2(vec2(26., 22.));
        p.image(
            self.logo.id(),
            boxat(rect.left(), rect.top(), 110., 24.4),
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            WHITE,
        );
        right(
            p,
            rect.right(),
            rect.top() + 13.,
            l.t("ARBEITSBERICHT", "RELAZIONE DI LAVORO"),
            bold(11.),
            PET,
        );
        line(p, rect, rect.top() + 41.);
        fit(
            p,
            boxat(rect.left(), rect.top() + 56., rect.width(), 31.),
            &a.name,
            title(23.),
            INK,
        );
        fit(
            p,
            boxat(rect.left(), rect.top() + 90., rect.width(), 22.),
            &format!(
                "{} · {} · {} · {} · {}",
                a.site.country,
                a.site.city,
                a.site.date,
                a.sheet,
                s.case().name
            ),
            font(13.),
            DIM,
        );
        fit(
            p,
            boxat(rect.left(), rect.top() + 121., rect.width(), 22.),
            l.t(
                "Entwicklungsstand · kein formeller Nachweis",
                "In sviluppo · non è una verifica formale",
            ),
            bold(13.),
            WARN,
        );
        let mut preview = sub(ui, rect.with_min_y(rect.top() + 161.), "preview");
        ScrollArea::vertical()
            .id_salt("summary")
            .show(&mut preview, |u| {
                for q in crate::report::metrics(s, s.selected, l) {
                    pair(u, &q.name, opt(l, q.value, q.precision, q.unit))
                }
                for text_ in crate::report::checks(s, l) {
                    note(u, &text_, true)
                }
            });
    }
}
pub(super) fn sound_value(b: &crate::engine::acoustic::Band, k: usize) -> Option<f64> {
    [b.rt, b.air, b.impact, b.plant, b.outdoor, b.glass][k]
}
fn timeline(ui: &mut Ui, idx: &mut usize, len: usize, label: impl Fn(usize) -> String) {
    if len == 0 {
        return;
    }
    *idx = (*idx).min(len - 1);
    let w = ui.available_width();
    ui.horizontal(|u| {
        u.spacing_mut().slider_width = (w - 168.).max(40.);
        u.add(
            Slider::new(idx, 0..=len - 1)
                .show_value(false)
                .trailing_fill(true),
        );
        u.label(RichText::new(label(*idx)).font(bold(12.5)).color(INK));
    });
}
pub(super) fn indices(plane: usize) -> [usize; 3] {
    [[0, 1, 2], [0, 2, 1], [1, 2, 0], [0, 1, 2]][plane.min(3)]
}
pub(super) fn point_index(shape: [usize; 3], plane: usize, level: usize, cell: usize) -> usize {
    let [x, y, z] = indices(plane);
    let mut j = [0; 3];
    j[x] = cell % shape[x];
    j[y] = (cell / shape[x]).min(shape[y] - 1);
    j[z] = level.min(shape[z] - 1);
    (j[2] * shape[1] + j[1]) * shape[0] + j[0]
}
fn section(
    ui: &Ui,
    r: Rect,
    l: Lang,
    axes: &[Vec<f64>; 3],
    level: &mut usize,
    cell: &mut usize,
    plane: usize,
    value: impl Fn(usize) -> Option<f64>,
    label: &str,
    unit: &str,
    digits: usize,
    iso: bool,
) {
    let sh = axes.each_ref().map(|q| q.len() - 1);
    let [x, y, z] = indices(plane);
    let cols = sh[x];
    let rows = sh[y];
    if *level >= sh[z] {
        *level = sh[z] / 2
    }
    if *cell >= cols * rows {
        *cell = cols * rows / 2
    }
    let values = (0..cols * rows)
        .map(|j| value(point_index(sh, plane, *level, j)))
        .collect();
    let map = Map { cols, rows, values };
    let name = format!(
        "{label} · {} {} / {}",
        ["X", "Y", "Z"][z],
        *level + 1,
        sh[z]
    );
    heatmap(
        ui,
        r,
        &map,
        cell,
        l,
        &name,
        unit,
        digits,
        "section",
        Some((&axes[x], &axes[y], iso)),
    );
}
fn paths(ui: &Ui, r: Rect, d: &crate::engine::acoustic::Sound, c: &Case, zidx: usize, l: Lang) {
    let zone = &c.model.zones[zidx];
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    panel(&p, r);
    fit(
        &p,
        boxat(r.left() + 18., r.top() + 11., r.width() - 36., 24.),
        l.t(
            "Direktweg und erste Reflexionen · 500 Hz",
            "Percorso diretto e prime riflessioni · 500 Hz",
        ),
        bold(14.),
        INK,
    );
    let (lo, hi) = zone.bounds();
    let size = hi - lo;
    let h = zone.height;
    let (w, b) = (size.x as f32, size.y as f32);
    let scale = ((r.width() - 96.) / (w + 0.52 * b))
        .min((r.height() - 131.) / (0.45 * b + 0.82 * h as f32));
    let project = |v: [f64; 3]| {
        r.center()
            + vec2(0., 15.)
            + vec2(
                (v[0] - lo.x) as f32 - w / 2. + 0.52 * ((v[1] - lo.y) as f32 - b / 2.),
                -0.45 * ((v[1] - lo.y) as f32 - b / 2.) - 0.82 * (v[2] - h / 2.) as f32,
            ) * scale
    };
    let quad = |pts: [Pos2; 4], col: Color32, border: Color32| {
        p.add(Shape::convex_polygon(
            pts.to_vec(),
            col,
            Stroke::new(1.05_f32, border),
        ));
    };
    let contour = zone.outline();
    let base = contour
        .iter()
        .map(|pt| project([pt.x, pt.y, 0.]))
        .collect::<Vec<_>>();
    let mut rear = Vec::new();
    let mut front = Vec::new();
    for face in c.model.faces.iter().filter(|v| v.contains_zone(zidx)) {
        let n = if face.from == zidx {
            face.outward.v()
        } else {
            -face.outward.v()
        };
        if n.x * 0.52 - n.y < 0. {
            rear.push(face)
        } else {
            front.push(face)
        }
    }
    super::building::outline(&p, &base, rgb(237, 226, 209));
    let mut x = lo.x + 0.22;
    while x < hi.x {
        let mut cuts = Vec::new();
        for j in 0..contour.len() {
            let a = contour[j];
            let b = contour[(j + 1) % contour.len()];
            if (a.x <= x) != (b.x <= x) {
                cuts.push(a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x))
            }
        }
        cuts.sort_by(f64::total_cmp);
        for pair in cuts.chunks_exact(2) {
            stroke(
                &p,
                project([x, pair[0], 0.]),
                project([x, pair[1], 0.]),
                0.75,
                rgb(211, 194, 171),
            )
        }
        x += 0.22
    }
    for f in &front {
        let a = project([f.a.x, f.a.y, 0.]);
        let b = project([f.b.x, f.b.y, 0.]);
        quad(
            [a, b, b + vec2(0., 8.), a + vec2(0., 8.)],
            rgb(185, 201, 204),
            DIM,
        );
    }
    for face in rear {
        let xy = |p: Pt, z: f64| project([p.x, p.y, z]);
        let wall = [xy(face.a, 0.), xy(face.b, 0.), xy(face.b, h), xy(face.a, h)];
        quad(
            wall,
            if (face.a.x - face.b.x).abs() < 0.001 {
                rgb(213, 226, 231)
            } else {
                rgb(237, 240, 243)
            },
            rgb(129, 150, 166),
        );
        stroke(
            &p,
            wall[0] - vec2(0., 2.),
            wall[1] - vec2(0., 2.),
            4.,
            rgb(136, 157, 167),
        );
        for o in &face.openings {
            let pts = [
                xy(o.a, o.sill),
                xy(o.b, o.sill),
                xy(o.b, o.sill + o.height),
                xy(o.a, o.sill + o.height),
            ];
            if o.window() {
                quad(pts, rgb(198, 226, 234), DIM);
                let stripe = [
                    pts[0].lerp(pts[3], 0.12),
                    pts[1].lerp(pts[2], 0.36),
                    pts[1].lerp(pts[2], 0.5),
                    pts[0].lerp(pts[3], 0.24),
                ];
                quad(stripe, rgb(225, 242, 246), Color32::TRANSPARENT);
                for j in 0..4 {
                    stroke(&p, pts[j], pts[(j + 1) % 4], 2.7, rgb(86, 114, 128))
                }
                stroke(
                    &p,
                    pts[0].lerp(pts[1], 0.5),
                    pts[2].lerp(pts[3], 0.5),
                    2.2,
                    DIM,
                )
            } else {
                quad(pts, rgb(213, 181, 144), DIM);
                p.circle_filled(
                    pts[0].lerp(pts[1], 0.18) - vec2(0., 0.35 * (pts[1] - pts[2]).length()),
                    2.8,
                    DIM,
                );
            }
        }
    }
    let n_panels = (3. * c.sound.ceiling_fraction).ceil() as usize;
    let bg = rgb(163, 188, 198);
    for i in 0..contour.len() {
        let a = contour[i];
        let b = contour[(i + 1) % contour.len()];
        let a0 = project([a.x, a.y, 0.]);
        let at = project([a.x, a.y, h]);
        let bt = project([b.x, b.y, h]);
        for q in Shape::dashed_line(&[a0, at, bt], Stroke::new(0.9_f32, bg), 5., 5.) {
            p.add(q);
        }
    }
    if n_panels > 0 {
        let frac = (c.sound.ceiling_fraction.min(0.9) / 0.88).sqrt().min(0.96);
        for j in 0..n_panels {
            let a = lo.x + size.x * (j as f64 + (1. - 0.88 * frac) / 2.) / n_panels as f64;
            let b = a + size.x * 0.88 * frac / n_panels as f64;
            let c = lo.y + size.y * (1. - frac) / 2.;
            let e = c + size.y * frac;
            let inner = |x, y| zone.contains(glam::DVec2::new(x, y));
            if ![(a, c), (b, c), (b, e), (a, e)]
                .iter()
                .all(|(x, y)| inner(*x, *y))
            {
                continue;
            }
            let q = [
                project([a, c, h]),
                project([b, c, h]),
                project([b, e, h]),
                project([a, e, h]),
            ];
            quad(q.map(|pt| pt + vec2(0., 4.)), rgb(68, 139, 145), PET);
            quad(q, rgb(154, 212, 210), PET);
            for xi in 1..10 {
                for yi in 1..10 {
                    let u = xi as f32 / 10.;
                    let v = yi as f32 / 10.;
                    let dot = q[0] + (q[1] - q[0]) * u + (q[3] - q[0]) * v;
                    p.circle_filled(dot, 0.65, PET);
                }
            }
        }
    }
    let a = project(d.source);
    let b = project(d.receiver);
    let mut direct = false;
    for (i, path) in d.paths.iter().enumerate() {
        if let Some(v) = path.via {
            let pt = project(v);
            let response = ui.interact(
                Rect::from_center_size(pt, vec2(23., 23.)),
                ui.id().with(("bounce", i)),
                Sense::hover(),
            );
            let col = if response.hovered() { INK } else { WARM };
            for q in Shape::dashed_line(
                &[a, pt, b],
                Stroke::new(
                    if response.hovered() {
                        2.6_f32
                    } else {
                        1.35_f32
                    },
                    col,
                ),
                6.,
                4.,
            ) {
                p.add(q);
            }
            p.circle(pt, 3.8, col, Stroke::new(1.4_f32, WHITE));
            response.on_hover_text(format!(
                "{} m · {} ms · {} dB",
                l.num(path.length, 3),
                l.num(path.arrival_ms, 2),
                l.num(path.strength_db, 1)
            ));
        } else {
            direct = true
        }
    }
    if direct {
        stroke(&p, a, b, 4., WHITE);
        stroke(&p, a, b, 2.7, PET)
    }
    for (pt, s, col, dir) in [
        (a, l.t("Quelle", "Sorgente"), PET, -1.),
        (b, l.t("Empfänger", "Ricevitore"), INK, 1.),
    ] {
        p.circle(pt, 6., col, Stroke::new(2_f32, WHITE));
        let at = pos2(
            (pt.x + dir * 94.).clamp(r.left() + 45., r.right() - 45.),
            (pt.y + 36.).min(r.bottom() - 41.),
        );
        stroke(&p, pt, at, 1., col);
        let label = Rect::from_center_size(at, vec2(86., 23.));
        p.rect_filled(label, 6, col);
        middle(&p, label.center(), s, bold(11.), WHITE)
    }
    let y = r.bottom() - 17.;
    let x = r.left() + 19.;
    stroke(&p, pos2(x, y), pos2(x + 20., y), 2., PET);
    txt(
        &p,
        x + 27.,
        y,
        l.t("Direktweg", "Via diretta"),
        font(11.),
        DIM,
    );
    for q in Shape::dashed_line(
        &[pos2(x + 112., y), pos2(x + 135., y)],
        Stroke::new(1.5_f32, WARM),
        5.,
        3.,
    ) {
        p.add(q);
    }
    txt(
        &p,
        x + 142.,
        y,
        l.t("Reflexionen", "Riflessioni"),
        font(11.),
        DIM,
    );
    if r.width() > 480. {
        right(
            &p,
            r.right() - 18.,
            y,
            format!(
                "{} · {} %",
                l.t("Deckenabsorber", "Assorbitore"),
                l.num(c.sound.ceiling_fraction * 100., 0)
            ),
            font(11.),
            DIM,
        )
    }
}
