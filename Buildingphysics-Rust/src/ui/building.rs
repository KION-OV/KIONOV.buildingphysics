//! Interactive, scale-aware axonometric view and floor plans built from the same
//! walls and openings that drive the simulations.
use super::style::*;
use crate::{model::*, study::Study};
use egui::*;
use glam::DVec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Opening(u32),
    Wall(u32),
    Room(usize),
    Roof,
}
mod raum;
pub(super) fn modell(ui:&mut Ui,r:Rect,s:&Study,view:&mut View)->Option<Pick>{
    if view.tab==0 {
        raum::zeichnen(ui,r,s,view)
    }else{
        draw(ui,r,s,view)
    }
}
pub struct View {
    raum: raum::Raum,
    pub yaw: f64,
    pub elevation: f64,
    pub zoom: f32,
    pub tab: usize,
    pub floor: usize,
    pub pick: Pick,
}
impl View {
    pub fn new(s: &Study) -> Self {
        Self {
            raum: raum::Raum::neu(s),
            yaw: 0.54,
            elevation: 0.43,
            zoom: 1.,
            tab: 0,
            floor: s.case().model.zones[s.zone].floor,
            pick: s.opening.map(Pick::Opening).unwrap_or(Pick::Room(s.zone)),
        }
    }
    pub fn fit(&mut self) {
        self.raum.fit();
        self.yaw = 0.54;
        self.elevation = 0.43;
        self.zoom = 1.
    }
    pub fn choose(&mut self, s: &mut Study, target: Pick) {
        self.pick = target;
        match target {
            Pick::Opening(id) => {
                if let Some((f, _)) = s.case().model.opening(id) {
                    let i = f.from;
                    s.zone = i;
                    s.opening = Some(id)
                }
            }
            Pick::Wall(id) => {
                if let Some(f) = s.case().model.faces.iter().find(|f| f.wall == id) {
                    s.zone = f.from
                }
            }
            Pick::Room(i) if i < s.case().model.zones.len() => s.zone = i,
            _ => {}
        }
        self.floor = s.case().model.zones[s.zone].floor
    }
}
fn polygon_contains(p: &[Pos2], mouse: Pos2) -> bool {
    let mut b = false;
    for i in 0..p.len() {
        let a = p[i];
        let c = p[(i + 1) % p.len()];
        if (a.y > mouse.y) != (c.y > mouse.y)
            && mouse.x < (c.x - a.x) * (mouse.y - a.y) / (c.y - a.y) + a.x
        {
            b = !b
        }
    }
    b
}
fn poly(p: &Painter, q: &[Pos2], fill: Color32, border: Color32) {
    p.add(Shape::convex_polygon(
        q.to_vec(),
        fill,
        Stroke::new(0.9_f32, border),
    ));
}
// Ear clipping for concave rooms. Order of points may be clockwise or anticlockwise.
pub(super) fn outline(p: &Painter, points: &[Pos2], fill: Color32) {
    if points.len() < 3 || points.len() > 1500 {
        return;
    }
    let cross = |v: Vec2, w: Vec2| v.x * w.y - v.y * w.x;
    let a = (0..points.len())
        .map(|i| {
            cross(
                points[i].to_vec2(),
                points[(i + 1) % points.len()].to_vec2(),
            )
        })
        .sum::<f32>()
        .signum();
    let mut ring = points.to_vec();
    let mut mesh = Mesh::default();
    for _ in 0..points.len() {
        if ring.len() < 3 {
            break;
        }
        let n = ring.len();
        let mut cut = false;
        for i in 0..n {
            let u = ring[(i + n - 1) % n];
            let v = ring[i];
            let w = ring[(i + 1) % n];
            let signed = a * cross(v - u, w - u);
            if signed.abs() < 0.0001 {
                ring.remove(i);
                cut = true;
                break;
            }
            if signed < 0. {
                continue;
            }
            if ring.iter().any(|&q| {
                q != u
                    && q != v
                    && q != w
                    && a * cross(v - u, q - u) >= 0.
                    && a * cross(w - v, q - v) >= 0.
                    && a * cross(u - w, q - w) >= 0.
            }) {
                continue;
            }
            let b = mesh.vertices.len() as u32;
            for x in [u, v, w] {
                mesh.colored_vertex(x, fill)
            }
            mesh.add_triangle(b, b + 1, b + 2);
            ring.remove(i);
            cut = true;
            break;
        }
        if !cut {
            break;
        }
    }
    if !mesh.vertices.is_empty() {
        p.add(Shape::mesh(mesh));
    }
}
pub fn grid(p: &Painter, r: Rect) {
    let spacing = 22.;
    for col in 0..(r.width() / spacing) as i32 + 1 {
        for row in 0..(r.height() / spacing) as i32 + 1 {
            let pt = r.min + vec2(spacing * col as f32 + 10., spacing * row as f32 + 10.);
            p.circle_filled(pt, 0.95, rgb(218, 226, 233));
        }
    }
}
fn bounds(m: &Model) -> (DVec2, DVec2, f64) {
    let mut lo = DVec2::splat(f64::INFINITY);
    let mut hi = -lo;
    let mut z = 0f64;
    for room in &m.zones {
        let (a, b) = room.bounds();
        lo = lo.min(a);
        hi = hi.max(b);
        z = z.max(room.z + room.height)
    }
    (lo, hi, z.max(1.))
}
pub fn label(p: &Painter, target: Pos2, at: Pos2, name: &str, on: bool) -> Rect {
    let g = p.layout_no_wrap(name.into(), bold(12.5), if on { WHITE } else { INK });
    let r = Rect::from_center_size(at, vec2(g.size().x + 22., 30.));
    let col = if on { PET } else { DIM };
    stroke(p, target, r.center(), 1.15, col);
    p.circle(target, 5., col, Stroke::new(2_f32, WHITE));
    p.rect_filled(r, 6, if on { PET } else { WHITE });
    if !on {
        edge(p, r, 6, LINE)
    }
    p.galley(r.center() - g.size() * 0.5, g, col);
    r
}
pub fn draw(ui: &Ui, r: Rect, s: &Study, view: &mut View) -> Option<Pick> {
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let lang = s.lang;
    let m = &s.case().model;
    let response = ui.interact(r, ui.id().with("building-view"), Sense::click_and_drag());
    if response.dragged() && view.tab == 0 {
        let d = ui.input(|i| i.pointer.delta());
        view.yaw += d.x as f64 * 0.008;
        view.elevation = (view.elevation + d.y as f64 * 0.006).clamp(0.08, 1.35)
    }
    if response.double_clicked() {
        view.fit()
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        view.zoom = (view.zoom * (scroll * 0.002).exp()).clamp(0.5, 2.1);
        ui.ctx().set_cursor_icon(if view.tab == 0 {
            CursorIcon::Grab
        } else {
            CursorIcon::PointingHand
        })
    }
    let mouse = response.hover_pos().unwrap_or(Pos2::new(-10000., -10000.));
    let mut hover = None;
    let (lo, hi, height) = bounds(m);
    if view.tab > 0 {
        let size = hi - lo;
        let k = (((r.width() - 82.).max(40.) / size.x as f32)
            .min((r.height() - 54.).max(40.) / size.y as f32))
            * view.zoom;
        let xy = |x: DVec2| {
            let v = x - (lo + hi) * 0.5;
            r.center() + vec2(v.x as f32, -v.y as f32) * k
        };
        for (i, z) in m
            .zones
            .iter()
            .enumerate()
            .filter(|(_, z)| z.floor == view.floor)
        {
            let pts: Vec<_> = z.outline().iter().map(|x| xy(x.v())).collect();
            let hit = polygon_contains(&pts, mouse);
            if hit {
                hover = Some(Pick::Room(i))
            }
            let color = if hit || i == s.zone {
                rgb(185, 234, 240)
            } else if view.tab == 2 {
                [
                    rgb(240, 230, 206),
                    rgb(208, 227, 240),
                    rgb(205, 228, 209),
                    rgb(223, 223, 248),
                    rgb(239, 215, 196),
                ][i % 5]
            } else {
                WHITE
            };
            outline(&p, &pts, color);
            // Use an interior label anchor even for L-shaped rooms.
            let (lo, hi) = z.bounds();
            let (a, b) = (xy(lo), xy(hi));
            let bounds = Rect::from_two_pos(a, b);
            let mut pos = xy(z.center());
            let mut best = 0.;
            for ix in 1..12 {
                for iy in 1..12 {
                    let q = bounds.lerp_inside(vec2(ix as f32 / 12., iy as f32 / 12.));
                    if !polygon_contains(&pts, q) {
                        continue;
                    }
                    let mut clearance = f32::MAX;
                    for (p1, p2) in pts.iter().zip(pts.iter().cycle().skip(1)) {
                        let d = *p2 - *p1;
                        let t = ((q - *p1).dot(d) / d.length_sq().max(0.001)).clamp(0., 1.);
                        clearance = clearance.min(q.distance(*p1 + d * t));
                    }
                    let score = clearance - 0.08 * q.distance(bounds.center());
                    if score > best {
                        best = score;
                        pos = q;
                    }
                }
            }
            let mut name = z.name.clone();
            if lang == Lang::It {
                for (a, b) in [
                    ("Gästezimmer", "Camera ospiti"),
                    ("Arbeitszimmer", "Studio"),
                    ("Schlafzimmer", "Camera"),
                    ("Kinderzimmer", "Camera bambini"),
                    ("Wohnen und Essen", "Soggiorno"),
                    ("Galerie", "Galleria"),
                    ("Bad", "Bagno"),
                ] {
                    name = name.replace(a, b)
                }
            }
            if k < 38.
                || z.area < 7.
                || p.layout_no_wrap(name.clone(), bold(12.5), INK).size().x > 2. * best - 8.
            {
                name = name.split('·').next().unwrap_or("").trim().to_string()
            }
            if best < 26. {
                if best > 12. {
                    middle(&p, pos, name, bold(11.), INK);
                }
                continue;
            }
            middle(&p, pos - vec2(0., 9.), name, bold(12.5), INK);
            middle(
                &p,
                pos + vec2(0., 10.),
                format!("{} m²", lang.num(z.area, 2)),
                font(12.),
                DIM,
            );
        }
        for f in m
            .faces
            .iter()
            .filter(|f| m.zones[f.from].floor == view.floor)
        {
            let a = xy(f.a.v());
            let b = xy(f.b.v());
            let w = (f.thickness as f32 * k).max(4.);
            let how = |a: Pos2, b: Pos2| {
                let v = (b - a).normalized();
                let t = (mouse - a).dot(v);
                t >= 0. && t <= a.distance(b) && ((mouse - a) - v * t).length() <= w * 0.75 + 2.
            };
            if how(a, b) {
                hover = Some(Pick::Wall(f.wall))
            }
            stroke(
                &p,
                a,
                b,
                w,
                if view.pick == Pick::Wall(f.wall) {
                    PET
                } else {
                    rgb(54, 73, 89)
                },
            );
            for o in &f.openings {
                let l = xy(o.a.v());
                let h = xy(o.b.v());
                let active = view.pick == Pick::Opening(o.id);
                if how(l, h) {
                    hover = Some(Pick::Opening(o.id))
                }
                stroke(
                    &p,
                    l,
                    h,
                    w + 1.,
                    if active { rgb(114, 222, 235) } else { WHITE },
                );
                if o.window() {
                    stroke(&p, l, h, 2., if active { PET } else { rgb(113, 169, 186) })
                }
                if active {
                    let d = (l - h).normalized().rot90();
                    label(
                        &p,
                        l.lerp(h, 0.5),
                        l.lerp(h, 0.5) + d * 30.,
                        &format!("F-{}", o.id),
                        true,
                    );
                }
            }
        }
        return hover.filter(|_| response.clicked());
    }
    let center = (hi + lo) * 0.5;
    let (sn, cs) = view.yaw.sin_cos();
    let (se, ce) = view.elevation.sin_cos();
    let span = hi - lo;
    let w = (cs.abs() * span.x + sn.abs() * span.y) as f32;
    let h = (se * (sn.abs() * span.x + cs.abs() * span.y) + ce * height) as f32;
    let padding = if r.width() > 650. { 0.83 } else { 0.87 };
    let scale = (r.width() * padding / w.max(0.01)).min(r.height() * 0.78 / h.max(0.1)) * view.zoom;
    let origin = r.center() + vec2(0., (ce * height * 0.5) as f32 * scale);
    let project = |pt: DVec2, z: f64| {
        let d = pt - center;
        origin
            + vec2(
                (cs * d.x - sn * d.y) as f32,
                (se * (sn * d.x + cs * d.y) - ce * z) as f32,
            ) * scale
    };
    let forward = DVec2::new(sn, cs);
    let step = (span.max_element() / 12.).max(0.5);
    for i in -8..=8 {
        let a = i as f64 * step;
        let len = step * 8.;
        for v in [DVec2::X, DVec2::Y] {
            let x = center + v * a;
            let d = v.perp() * len;
            stroke(
                &p,
                project(x - d, 0.),
                project(x + d, 0.),
                0.7,
                rgb(225, 232, 238),
            );
        }
    }
    for k in (1..=16).rev() {
        let amount = k as f32 / 16.;
        for z in m.zones.iter().filter(|z| z.floor == 0) {
            let pts = z
                .outline()
                .iter()
                .map(|q| project(q.v(), 0.) + vec2(48., 6.) * amount)
                .collect::<Vec<_>>();
            outline(&p, &pts, Color32::from_rgba_unmultiplied(25, 60, 78, 4))
        }
    }
    let mut walls: Vec<_> = m
        .faces
        .iter()
        .filter(|f| f.outside() && f.outward.v().dot(forward) > 0.001)
        .collect();
    walls.sort_by(|x, y| {
        let depth = |f: &Face| forward.dot((f.a.v() + f.b.v()) * 0.5) + m.zones[f.from].z * 10.;
        depth(x).total_cmp(&depth(y))
    });
    let mut targets = Vec::new();
    let mut wall_tag = None;
    let mut window_tag = None;
    let dark = rgb(76, 99, 112);
    let mut roof = None;
    for f in walls {
        let z = &m.zones[f.from];
        let l = z.z;
        let top = l + z.height;
        let outline = [
            project(f.a.v(), l),
            project(f.b.v(), l),
            project(f.b.v(), top),
            project(f.a.v(), top),
        ];
        let active = view.pick == Pick::Wall(f.wall);
        let sunlit = f.outward.v().dot(DVec2::new(-cs, sn)) > -0.1;
        let bg = if active {
            rgb(181, 225, 230)
        } else if z.floor == 0 {
            if sunlit {
                rgb(241, 241, 231)
            } else {
                rgb(187, 203, 209)
            }
        } else if sunlit {
            rgb(206, 168, 132)
        } else {
            rgb(161, 134, 108)
        };
        poly(&p, &outline, bg, bg);
        if polygon_contains(&outline, mouse) {
            hover = Some(Pick::Wall(f.wall))
        }
        let count = ((f.length() * scale as f64) / if z.floor == 0 { 8. } else { 4. })
            .clamp(1., 500.) as usize;
        for j in 1..count {
            let a = f.a.v().lerp(f.b.v(), j as f64 / count as f64);
            if z.floor > 0 {
                stroke(
                    &p,
                    project(a, l),
                    project(a, top),
                    0.8,
                    Color32::from_black_alpha(50),
                );
                stroke(
                    &p,
                    project(a, l) + vec2(1., 0.),
                    project(a, top) + vec2(1., 0.),
                    0.75,
                    Color32::from_white_alpha(62),
                )
            } else {
                for t in 0..13 {
                    let a = project(
                        a,
                        l + z.height * ((t as f64 + ((j * 71 + t * 53) % 47) as f64 / 47.) / 13.),
                    );
                    p.circle_filled(a, 0.7, Color32::from_black_alpha(15));
                }
            }
        }
        for (a, b) in [(0, 1), (2, 3)] {
            stroke(&p, outline[a], outline[b], 1., dark)
        }
        for q in [f.a.v(), f.b.v()] {
            if (q.x - lo.x).abs() < 0.01 || (q.x - hi.x).abs() < 0.01 {
                stroke(&p, project(q, l), project(q, top), 1., dark)
            }
        }
        if z.floor > 0 {
            let edgeplate = [
                project(f.a.v(), l - 0.33),
                project(f.b.v(), l - 0.33),
                outline[1],
                outline[0],
            ];
            poly(&p, &edgeplate, rgb(219, 225, 226), dark);
            stroke(
                &p,
                outline[0] + vec2(0., 2.),
                outline[1] + vec2(0., 2.),
                1.8,
                WHITE,
            )
        }
        if f.wall == 5 || active {
            wall_tag = Some((
                Pick::Wall(f.wall),
                project(f.a.v().lerp(f.b.v(), 0.05), l + 0.8),
                format!("W-{:02}", f.wall),
                vec2(14., 88.),
            ))
        }
        for o in &f.openings {
            let id = Pick::Opening(o.id);
            let hot = id == view.pick;
            let base = l + o.sill;
            let high = base + o.height;
            let pts = [
                project(o.a.v(), base),
                project(o.b.v(), base),
                project(o.b.v(), high),
                project(o.a.v(), high),
            ];
            let col = if hot { PET } else { rgb(65, 84, 93) };
            if polygon_contains(&pts, mouse) {
                hover = Some(id)
            }
            let shade = if hot {
                rgb(57, 188, 203)
            } else if o.window() {
                if sunlit {
                    rgb(164, 189, 198)
                } else {
                    rgb(135, 163, 175)
                }
            } else {
                rgb(120, 105, 91)
            };
            poly(&p, &pts, shade, col);
            if o.window() {
                let mid = o.a.v().lerp(o.b.v(), 0.5);
                let q = [
                    pts[0],
                    pts[1],
                    pts[1].lerp(pts[2], 0.46),
                    pts[0].lerp(pts[3], 0.36),
                ];
                let glow = if hot {
                    rgb(100, 205, 217)
                } else if sunlit {
                    rgb(197, 215, 220)
                } else {
                    rgb(163, 188, 198)
                };
                poly(&p, &q, glow, Color32::TRANSPARENT);
                let far = if hot {
                    rgb(124, 220, 229)
                } else if sunlit {
                    rgb(215, 228, 231)
                } else {
                    rgb(188, 209, 214)
                };
                let echo = [
                    pts[0].lerp(pts[3], 0.13),
                    pts[1].lerp(pts[2], 0.18),
                    pts[1].lerp(pts[2], 0.34),
                    pts[0].lerp(pts[3], 0.21),
                ];
                poly(&p, &echo, far, Color32::TRANSPARENT);
                let reveal = vec2(if sunlit { 3. } else { -3. }, 4.);
                stroke(
                    &p,
                    pts[3] + reveal,
                    pts[0] + vec2(reveal.x, 0.),
                    2.1,
                    Color32::from_black_alpha(65),
                );
                if hot {
                    stroke(
                        &p,
                        pts[0].lerp(pts[3], 0.94),
                        pts[1].lerp(pts[2], 0.94),
                        1.2,
                        ICE,
                    )
                }
                let divisions = if o.width() > 2.7 {
                    3
                } else if o.width() > 0.95 {
                    2
                } else {
                    1
                };
                for k in 1..divisions {
                    let m = o.a.v().lerp(o.b.v(), k as f64 / divisions as f64);
                    stroke(&p, project(m, base), project(m, high), 2.3, col)
                }
                if hot || o.id == 21 || window_tag.is_none() {
                    if hot
                        || window_tag
                            .as_ref()
                            .is_none_or(|(q, _, _, _): &(Pick, Pos2, String, Vec2)| *q != view.pick)
                    {
                        window_tag = Some((
                            id,
                            project(mid, base + o.height * 0.5),
                            format!("F-{}", o.id),
                            vec2(-62., 84.),
                        ))
                    }
                }
            }
            for k in 0..4 {
                stroke(
                    &p,
                    pts[k],
                    pts[(k + 1) % 4],
                    if hot { 3. } else { 1.8 },
                    col,
                )
            }
            stroke(
                &p,
                pts[2] + vec2(0., 4.),
                pts[3] + vec2(0., 4.),
                4.,
                Color32::from_black_alpha(42),
            );
            stroke(&p, pts[0] - vec2(0., 2.), pts[1] - vec2(0., 2.), 1.7, WHITE);
            stroke(
                &p,
                pts[0] + vec2(0., 2.),
                pts[1] + vec2(0., 2.),
                1.2,
                Color32::from_black_alpha(43),
            );
        }
    }
    for (i, z) in m.zones.iter().enumerate() {
        let top = z.z + z.height;
        if top < height - 0.001
            && m.horizontal
                .iter()
                .any(|d| d.from == i && d.to.is_some() && d.top)
        {
            continue;
        }
        let pts = z
            .outline()
            .iter()
            .map(|q| project(q.v(), top + 0.02))
            .collect::<Vec<_>>();
        outline(
            &p,
            &pts,
            if view.pick == Pick::Roof {
                rgb(160, 218, 222)
            } else {
                rgb(210, 220, 218)
            },
        );
        let (a, b) = z.bounds();
        if view.pick != Pick::Roof {
            let step = (0.19f64).max((b - a).max_element() / 94.);
            let mut seed = 1209u32.wrapping_add(i as u32 * 197);
            let mut rnd = || {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                seed as f64 / u32::MAX as f64
            };
            if z.outline().len() < 128 {
                let mut x = a.x;
                while x < b.x {
                    let mut y = a.y;
                    while y < b.y {
                        let pt = DVec2::new(x + rnd() * step, y + rnd() * step);
                        if z.contains(pt) {
                            p.circle_filled(
                                project(pt, top + 0.02),
                                (0.32 + rnd() * 0.42) as f32,
                                if rnd() > 0.51 {
                                    Color32::from_black_alpha(17)
                                } else {
                                    Color32::from_white_alpha(24)
                                },
                            );
                        }
                        y += step
                    }
                    x += step
                }
                let spacing = (span.x / 10.).max(0.65);
                let mut x = lo.x + spacing;
                while x < hi.x {
                    let mut ys = Vec::new();
                    let contour = z.outline();
                    for j in 0..contour.len() {
                        let v = contour[j];
                        let w = contour[(j + 1) % contour.len()];
                        if (v.x <= x) != (w.x <= x) {
                            ys.push(v.y + (w.y - v.y) * (x - v.x) / (w.x - v.x))
                        }
                    }
                    ys.sort_by(f64::total_cmp);
                    for pair in ys.chunks_exact(2) {
                        let from = project(DVec2::new(x, pair[0]), top + 0.02);
                        let to = project(DVec2::new(x, pair[1]), top + 0.02);
                        stroke(&p, from, to, 0.8, Color32::from_black_alpha(35));
                        stroke(
                            &p,
                            from + vec2(1., 0.),
                            to + vec2(1., 0.),
                            1.,
                            Color32::from_white_alpha(48),
                        )
                    }
                    x += spacing
                }
            }
        }
        if polygon_contains(&pts, mouse) {
            hover = Some(Pick::Roof)
        }
        for f in m.faces.iter().filter(|f| f.outside() && f.from == i) {
            let a = project(f.a.v(), top + 0.02);
            let b = project(f.b.v(), top + 0.02);
            stroke(&p, a, b, 5., dark);
            stroke(&p, a, b, 3.2, WHITE);
        }
        if roof.is_none() || i == s.zone {
            roof = Some(project(z.center(), top + 0.02))
        }
    }
    let mark = |t: Pick| t == view.pick;
    if let Some(t) = window_tag {
        targets.push(t)
    }
    if let Some(t) = wall_tag {
        targets.push(t)
    }
    if let Some(pt) = roof {
        targets.push((
            Pick::Roof,
            pt,
            lang.t("Dach", "Tetto").to_string(),
            vec2(75., -108.),
        ))
    }
    if r.width() > 610. && r.height() > 378. {
        let base = project(DVec2::new((lo.x + hi.x) / 2., hi.y), 0.);
        let end = project(DVec2::new(hi.x, (hi.y + lo.y) / 2.), 0.);
        for (pt, v) in [(base, span.x), (end, span.y)] {
            let at = pt + vec2(0., 24.);
            if r.shrink(18.).contains(at) {
                middle(&p, at, format!("{} m", lang.num(v, 2)), font(11.5), DIM)
            }
        }
    }
    for (id, pt, text, off) in targets {
        if !r.contains(pt) {
            continue;
        }
        let at = r
            .shrink2(vec2(38., 19.))
            .clamp(pt + off * (r.width() / 800.).clamp(0.6, 1.25));
        let tag = label(&p, pt, at, &text, mark(id));
        if tag.contains(mouse) {
            hover = Some(id)
        }
    }
    if hover.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand)
    }
    hover.filter(|_| response.clicked())
}
