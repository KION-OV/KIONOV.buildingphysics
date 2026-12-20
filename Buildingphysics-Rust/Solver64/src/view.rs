use crate::{
    geometry::{Part, Point, bounds},
    project::{Project, cell_index, coordinates},
    solver::Frame,
};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

pub const DARK: Color32 = Color32::from_rgb(25, 47, 51);
pub const TEAL: Color32 = Color32::from_rgb(13, 111, 102);
pub const GRID: Color32 = Color32::from_rgb(209, 224, 220);

#[derive(Clone, Copy, PartialEq)]
pub enum FieldView {
    Material,
    Temperature,
    Humidity,
    Water,
    Mobile,
    Bound,
}
pub fn has_dual(p: &Project, i: usize) -> bool {
    p.cells[i].is_some_and(|id| p.materials[id].has_pools())
}

impl FieldView {
    pub fn split(self) -> bool {
        matches!(self, Self::Mobile | Self::Bound)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Material => "Material",
            Self::Temperature => "Temperatur",
            Self::Humidity => "Relative Feuchte",
            Self::Water => "Wasser gesamt",
            Self::Mobile => "Mobil",
            Self::Bound => "Gebunden",
        }
    }
    pub fn unit(self) -> &'static str {
        match self {
            Self::Material => "",
            Self::Temperature => "°C",
            Self::Humidity => "%",
            Self::Water | Self::Mobile | Self::Bound => "kg/m³",
        }
    }
    pub fn get(self, f: crate::solver::Field) -> f64 {
        match self {
            Self::Temperature => f.t,
            Self::Humidity => f.rh,
            Self::Water => f.water,
            Self::Mobile => f.water - f.bound,
            Self::Bound => f.bound,
            _ => 0.,
        }
    }
}
pub fn material_color(i: usize) -> Color32 {
    const COLORS: [[u8; 3]; 8] = [
        [188, 109, 82],
        [115, 164, 154],
        [200, 166, 99],
        [121, 147, 182],
        [146, 125, 170],
        [197, 148, 139],
        [149, 164, 100],
        [85, 158, 179],
    ];
    let [r, g, b] = COLORS[i % COLORS.len()];
    Color32::from_rgb(r, g, b)
}
pub fn color(field: FieldView, ch: f64, [min, max]: [f64; 2]) -> Color32 {
    let v = ((ch - min) / (max - min).max(0.001)).clamp(0., 1.) as f32;
    let stops = match field {
        FieldView::Temperature => [
            [38., 70., 122.],
            [87., 155., 174.],
            [240., 204., 115.],
            [183., 64., 47.],
        ],
        _ => [
            [227., 236., 216.],
            [122., 187., 154.],
            [28., 132., 126.],
            [22., 64., 102.],
        ],
    };
    let position = v * 3.;
    let i = (position as usize).min(2);
    let mix = position - i as f32;
    let [r, g, b] =
        std::array::from_fn(|j| (stops[i][j] + mix * (stops[i + 1][j] - stops[i][j])) as u8);
    Color32::from_rgb(r, g, b)
}

#[derive(Clone)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: -0.68,
            pitch: 0.36,
            zoom: 1.,
        }
    }
}
impl Camera {
    fn orientation(&self, p: Point) -> [f32; 3] {
        let [x, y, z] = p.map(|v| v as f32);
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let h = x * cy - z * sy;
        let d = x * sy + z * cy;
        [h, y * cp - d * sp, y * sp + d * cp]
    }
    fn projector<'a>(&'a self, rect: Rect, b: [Point; 2]) -> impl Fn(Point) -> (Pos2, f32) + 'a {
        let midpoint: Point = std::array::from_fn(|i| (b[0][i] + b[1][i]) / 2.);
        let span = (0..3)
            .map(|i| (b[1][i] - b[0][i]).powi(2))
            .sum::<f64>()
            .sqrt()
            .max(0.001);
        let factor = (rect.width().min(rect.height()) - 56.).max(60.) * self.zoom / span as f32;
        move |p| {
            let [x, y, z] = self.orientation(std::array::from_fn(|i| p[i] - midpoint[i]));
            (rect.center() + vec2(x * factor, -y * factor), z)
        }
    }
    pub fn update(&mut self, ui: &egui::Ui, response: &egui::Response) {
        if response.dragged() {
            let delta = ui.input(|i| i.pointer.delta());
            self.yaw += delta.x * 0.008;
            self.pitch = (self.pitch + delta.y * 0.008).clamp(-1.48, 1.48);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            self.zoom = (self.zoom * (scroll * 0.002).exp()).clamp(0.35, 6.);
        }
    }
}

fn model_canvas(ui: &mut egui::Ui, size: Vec2, sense: egui::Sense) -> (egui::Response, Painter) {
    let (response, painter) = ui.allocate_painter(size, sense);
    painter.rect_filled(response.rect, 10., Color32::from_rgb(235, 242, 241));
    let rect = response.rect;
    let stroke = Stroke::new(1.0f32, Color32::from_rgb(224, 234, 232));
    for x in (0..(rect.width() / 28.) as usize + 1).map(|i| rect.left() + i as f32 * 28.) {
        painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], stroke);
    }
    for y in (0..(rect.height() / 28.) as usize + 1).map(|i| rect.top() + i as f32 * 28.) {
        painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], stroke);
    }
    (response, painter)
}
#[derive(Clone)]
pub struct Scene<'a> {
    pub model: &'a Project,
    pub frame: Option<&'a Frame>,
    pub field: FieldView,
    pub range: [f64; 2],
    pub selected: usize,
    pub probe:Option<&'a crate::project::Probe>,
}
impl Scene<'_> {
    fn tint(&self, i: usize) -> Color32 {
        if let Some(value) = self
            .frame
            .and_then(|f| f.fields[i])
            .filter(|_| self.field != FieldView::Material)
        {
            if self.field.split() && !has_dual(self.model, i) {
                return Color32::from_gray(200);
            }
            color(self.field, self.field.get(value), self.range)
        } else {
            self.model.cells[i].map_or(Color32::from_rgb(245, 248, 247), material_color)
        }
    }
    pub fn slice(
        &self,
        ui: &mut egui::Ui,
        size: Vec2,
        z: usize,
        leaves: &[crate::tree::Leaf],
        fraction: f64,
    ) -> Option<usize> {
        let (response, p) = model_canvas(ui, size, egui::Sense::click_and_drag());
        let [nx, ny, _] = self.model.shape();
        let [x, y, _] = &self.model.axes;
        let length = (x[nx] - x[0]) as f32;
        let height = (y[ny] - y[0]) as f32;
        let factor = ((size.x - 88.) / length)
            .min((size.y - 63.) / height)
            .max(1.);
        let middle = response.rect.center();
        let make = |xx: f64, yy: f64| {
            pos2(
                middle.x - length * factor / 2. + (xx - x[0]) as f32 * factor,
                middle.y + height * factor / 2. - (yy - y[0]) as f32 * factor,
            )
        };
        let mut clicked = None;
        for row in 0..ny {
            for col in 0..nx {
                let i = cell_index(self.model.shape(), [col, row, z]);
                let rect = Rect::from_two_pos(make(x[col], y[row]), make(x[col + 1], y[row + 1]));
                p.rect_filled(rect, 0., self.tint(i));
                p.rect_stroke(
                    rect,
                    0.,
                    Stroke::new(
                        if self.selected == i { 2. } else { 0.6_f32 },
                        if self.selected == i {
                            DARK
                        } else {
                            Color32::from_black_alpha(65)
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                if self.model.cells[i].is_some() && self.field == FieldView::Material {
                    let v = rect;
                    let sides = [
                        [v.left_top(), v.left_bottom()],
                        [v.right_top(), v.right_bottom()],
                        [v.left_bottom(), v.right_bottom()],
                        [v.left_top(), v.right_top()],
                    ];
                    for (f, line) in sides.into_iter().enumerate() {
                        if !self.model.free(i, f) {
                            continue;
                        }
                        let b = self.model.overrides.get(&(6 * i + f)).or_else(|| {
                            self.model
                                .adjacent(i, f)
                                .is_none()
                                .then_some(&self.model.boundaries[f])
                        });
                        match b.map(|b| b.kind) {
                            Some(crate::project::Kind::Outdoor) => p.line_segment(
                                line,
                                Stroke::new(2.6f32, Color32::from_rgb(29, 107, 148)),
                            ),
                            Some(crate::project::Kind::Indoor) => p.line_segment(
                                line,
                                Stroke::new(2.6f32, Color32::from_rgb(161, 82, 47)),
                            ),
                            _ => continue,
                        };
                    }
                }
                if (response.clicked() || response.dragged())
                    && response
                        .interact_pointer_pos()
                        .is_some_and(|point| rect.contains(point))
                {
                    clicked = Some(i);
                }
            }
        }
        let axis = &self.model.axes[2];
        let plane = axis[z] + fraction * (axis[z + 1] - axis[z]);
        for (j, v) in leaves.iter().enumerate() {
            if v.level == 0 || plane < v.lo[2] || plane >= v.hi[2] {
                continue;
            }
            let r = Rect::from_two_pos(make(v.lo[0], v.lo[1]), make(v.hi[0], v.hi[1]));
            if let Some(f) = self.frame.and_then(|f| f.local.get(j)) {
                let dual = has_dual(self.model, v.root);
                if self.field != FieldView::Material && (!self.field.split() || dual) {
                    p.rect_filled(r, 0., color(self.field, self.field.get(*f), self.range));
                }
                if response.hover_pos().is_some_and(|pos| r.contains(pos)) {
                    let mut details = format!(
                        "Stufe {} · {:.3} × {:.3} mm · {:.3} °C · {:.3} % · {:.3} kg/m³",
                        v.level,
                        v.width(0) * 1000.,
                        v.width(1) * 1000.,
                        f.t,
                        f.rh,
                        f.water
                    );
                    if dual {
                        details.push_str(&format!(
                            "\nMobil {:.3} · Gebunden {:.3} kg/m³",
                            f.water - f.bound,
                            f.bound
                        ));
                    }
                    response.clone().on_hover_text(details);
                }
            }
            p.rect_stroke(
                r,
                0.,
                Stroke::new(0.45_f32, Color32::from_black_alpha(95)),
                egui::StrokeKind::Inside,
            );
        }
        if let Some(q)=self.probe{
            draw_footprint(&p,q,&make);
            let target=make(q.xyz[0],q.xyz[1]);
            marker(&p,target,&q.name);
        }
        let font = egui::FontId::proportional(13.);
        p.text(
            make((x[0] + x[nx]) / 2., y[0]) + vec2(0., 16.),
            egui::Align2::CENTER_CENTER,
            format!("{length:.3} m · X"),
            font.clone(),
            DARK,
        );
        p.text(
            make(x[nx], y[ny]) + vec2(10., -5.),
            egui::Align2::LEFT_CENTER,
            format!("{height:.3} m · Y"),
            font,
            DARK,
        );
        clicked
    }
    pub fn volume(
        &self,
        ui: &mut egui::Ui,
        size: Vec2,
        camera: &mut Camera,
        section: Option<usize>,
    ) {
        let (response, p) = model_canvas(ui, size, egui::Sense::drag());
        camera.update(ui, &response);
        let axes = &self.model.axes;
        let project = camera.projector(
            response.rect,
            std::array::from_fn(|i| {
                std::array::from_fn(|axis| {
                    if i == 0 {
                        axes[axis][0]
                    } else {
                        *axes[axis].last().unwrap()
                    }
                })
            }),
        );
        let mut faces = Vec::new();
        for (i, key) in self.model.cells.iter().enumerate() {
            if key.is_none() {
                continue;
            }
            let xyz = coordinates(self.model.shape(), i);
            if section.is_some_and(|z| xyz[2] > z) {
                continue;
            }
            for face in 0..6 {
                let adjacent = self.model.adjacent(i, face);
                let clipped = section.is_some_and(|z| face == 5 && xyz[2] == z);
                if !clipped && adjacent.is_some_and(|j| self.model.cells[j].is_some()) {
                    continue;
                }
                let axis = face / 2;
                let side = face % 2;
                let mut normal = [0.; 3];
                normal[axis] = if side == 0 { -1. } else { 1. };
                if camera.orientation(normal)[2] >= 0. {
                    continue;
                }
                let a = (axis + 1) % 3;
                let b = (axis + 2) % 3;
                let mut points = Vec::new();
                let mut depth = 0.;
                for [i, j] in [[0, 0], [1, 0], [1, 1], [0, 1]] {
                    let mut point = xyz;
                    point[axis] += side;
                    point[a] += i;
                    point[b] += j;
                    let (p, z) = project(std::array::from_fn(|a| axes[a][point[a]]));
                    points.push(p);
                    depth += z;
                }
                let base = self.tint(i);
                let shade = if axis == 1 {
                    1.04
                } else if axis == 0 {
                    0.78
                } else {
                    0.91
                };
                faces.push((
                    depth,
                    points,
                    base.gamma_multiply(shade),
                    self.selected == i,
                ));
            }
        }
        faces.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, points, tint, selected) in faces {
            p.add(Shape::convex_polygon(
                points,
                tint,
                Stroke::new(
                    if selected { 1.7 } else { 0.7_f32 },
                    if selected {
                        DARK
                    } else {
                        Color32::from_black_alpha(77)
                    },
                ),
            ));
        }
        if let (Some(q),Some(z))=(self.probe,section){
            if axes[2][z]<=q.xyz[2] && q.xyz[2]<=axes[2][z+1]{
                draw_footprint(&p,q,|x,y|project([x,y,axes[2][z+1]]).0);
                let (target,_)=project([q.xyz[0],q.xyz[1],axes[2][z+1]]);
                marker(&p,target,&q.name);
            }
        }
        p.text(
            response.rect.left_bottom() + vec2(15., -15.),
            egui::Align2::LEFT_BOTTOM,
            "Ziehen zum Drehen · Mausrad zum Zoomen",
            egui::FontId::proportional(12.),
            DARK,
        );
    }
}
fn draw_footprint(p:&Painter,q:&crate::project::Probe,make:impl Fn(f64,f64)->Pos2){
    if q.size[0]<=0. || q.size[1]<=0. {return;}
    let [x,y,_]=q.xyz;
    let (a,b)=(0.5*q.size[0],0.5*q.size[1]);
    let points=if q.cylinder_axis==Some(2){
        (0..48).map(|i|{
            let phi=i as f64*std::f64::consts::TAU/48.;
            make(x+a*phi.cos(),y+b*phi.sin())
        }).collect()
    }else{vec![make(x-a,y-b),make(x+a,y-b),make(x+a,y+b),make(x-a,y+b)]};
    p.add(egui::Shape::closed_line(points.clone(),Stroke::new(4.0_f32,Color32::WHITE)));
    p.add(egui::Shape::closed_line(points,Stroke::new(1.7_f32,DARK)));
}
fn marker(p:&Painter,target:Pos2,text:&str){
    let label=target+vec2(23.,-21.);
    p.line_segment([target,label],Stroke::new(3_f32,Color32::WHITE));
    p.line_segment([target,label],Stroke::new(1.3_f32,DARK));
    p.circle_filled(target,6.3,Color32::WHITE);
    p.circle_filled(target,4.4,DARK);
    p.circle_filled(target,2.4,Color32::from_rgb(255,195,73));
    let name:String=text.chars().take(17).collect();
    let msg=p.layout_no_wrap(name,egui::FontId::proportional(13.),Color32::WHITE);
    let rect=Rect::from_center_size(label+vec2(msg.size().x/2.,0.),msg.size());
    p.rect_filled(rect.expand2(vec2(6.,3.)),5.,DARK);
    p.galley(rect.min,msg,Color32::WHITE);
}
pub fn cad_view(
    ui: &mut egui::Ui,
    size: Vec2,
    camera: &mut Camera,
    part: &Part,
    limits: Option<[Point; 2]>,
) {
    let (response, p) = model_canvas(ui, size, egui::Sense::drag());
    if let Some(b) = bounds(part.points()) {
        camera.update(ui, &response);
        let b = bounds(b.into_iter().chain(limits.into_iter().flatten())).unwrap();
        let project = camera.projector(response.rect, b);
        let mut faces = part
            .triangles
            .iter()
            .take(40000)
            .map(|tri| {
                let points = tri.map(&project);
                (points.iter().map(|p| p.1).sum::<f32>(), points.map(|p| p.0))
            })
            .collect::<Vec<_>>();
        faces.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, tri) in faces {
            p.add(Shape::convex_polygon(
                tri.to_vec(),
                Color32::from_rgb(130, 179, 174),
                Stroke::new(0.8f32, TEAL),
            ));
        }
        for line in part.lines.iter().take(20000) {
            p.line_segment(line.map(|p| project(p).0), Stroke::new(1.5f32, TEAL));
        }
        if !part.outline.is_empty() {
            let points = part
                .outline
                .iter()
                .map(|p| project([p[0], p[1], 0.]).0)
                .collect();
            p.add(Shape::closed_line(points, Stroke::new(2.0f32, TEAL)));
        }
        if let Some(bb) = limits {
            let corner = |i: usize| project(std::array::from_fn(|a| bb[(i >> a) & 1][a])).0;
            for i in 0..8 {
                for bit in [1, 2, 4] {
                    if i & bit == 0 {
                        p.line_segment(
                            [corner(i), corner(i | bit)],
                            Stroke::new(2.4_f32, Color32::from_rgb(232, 99, 31)),
                        );
                    }
                }
            }
        }
    }
}
pub fn plot(ui: &mut egui::Ui, frames: &[Frame], idx: usize, field: FieldView, active: usize) {
    let values = frames
        .iter()
        .filter_map(|f| f.fields[idx].map(|v| field.get(v)))
        .collect::<Vec<_>>();
    if values.len() != frames.len() || values.len() < 2 {
        return;
    }
    let (r, p) = ui.allocate_painter(vec2(ui.available_width(), 118.), egui::Sense::hover());
    let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let datum = (frames.last().unwrap().time - frames[0].time)
        .num_seconds()
        .max(1) as f32;
    let chart = r.rect.shrink2(vec2(35., 16.));
    let x = |i: usize| {
        chart.left()
            + chart.width() * (frames[i].time - frames[0].time).num_seconds() as f32 / datum
    };
    let points = values
        .iter()
        .enumerate()
        .map(|(i, y)| {
            pos2(
                x(i),
                chart.bottom() - chart.height() * ((y - lo) / (hi - lo).max(0.00001)) as f32,
            )
        })
        .collect();
    p.hline(chart.x_range(), chart.bottom(), Stroke::new(1.0f32, GRID));
    p.vline(
        x(active),
        chart.y_range(),
        Stroke::new(1.5f32, Color32::from_rgb(188, 109, 82)),
    );
    p.add(Shape::line(points, Stroke::new(2.0f32, TEAL)));
    p.text(
        chart.left_top(),
        egui::Align2::RIGHT_CENTER,
        format!("{hi:.1} "),
        egui::FontId::proportional(11.),
        DARK,
    );
    p.text(
        chart.left_bottom(),
        egui::Align2::RIGHT_CENTER,
        format!("{lo:.1} "),
        egui::FontId::proportional(11.),
        DARK,
    );
}

// Orthographic projection for picking limits in model coordinates.
pub fn select_box(
    ui: &mut egui::Ui,
    size: Vec2,
    import: &crate::geometry::Import,
    map: &[Option<usize>],
    bb: [Point; 2],
    region: &mut crate::geometry::Region,
    volume: bool,
    projection: usize,
) {
    let [a, b, _] = crate::geometry::Region {
        normal: projection,
        ..Default::default()
    }
    .order(false);
    let extent = |i: usize| bb[1][i] - bb[0][i];
    if extent(a) <= 1e-8 || extent(b) <= 1e-8 {
        ui.label("Flaches Profil · XY wählen");
        return;
    }
    let (response, p) = model_canvas(ui, size, egui::Sense::click_and_drag());
    let scale = ((size.x - 64.) / extent(a) as f32)
        .min((size.y - 64.) / extent(b) as f32)
        .max(0.001);
    let rect = Rect::from_center_size(
        response.rect.center(),
        vec2(extent(a) as f32, extent(b) as f32) * scale,
    );
    let project = |v: Point| {
        pos2(
            rect.left() + (v[a] - bb[0][a]) as f32 * scale,
            rect.bottom() - (v[b] - bb[0][b]) as f32 * scale,
        )
    };
    let frac = |v: Pos2| {
        [
            ((v.x - rect.left()) / rect.width()).clamp(0., 1.) as f64,
            ((rect.bottom() - v.y) / rect.height()).clamp(0., 1.) as f64,
        ]
    };
    for (part, m) in import.parts.iter().zip(map) {
        if m.is_none() {
            continue;
        }
        for tri in part.triangles.iter().take(40000) {
            p.add(Shape::convex_polygon(
                tri.map(project).to_vec(),
                Color32::from_rgb(181, 212, 207),
                Stroke::new(0.75_f32, TEAL),
            ));
        }
        if !part.outline.is_empty() {
            p.add(Shape::closed_line(
                part.outline
                    .iter()
                    .map(|q| project([q[0], q[1], 0.]))
                    .collect(),
                Stroke::new(2.0_f32, TEAL),
            ));
        }
    }
    if response.dragged() || response.drag_stopped() || response.clicked() {
        if let Some(end) = response.interact_pointer_pos() {
            let start = ui.input(|s| s.pointer.press_origin()).unwrap_or(end);
            let u = frac(start);
            let v = frac(end);
            for (j, axis) in [a, b].into_iter().enumerate() {
                if !volume && axis == region.normal {
                    region.slice = v[j].clamp(0.000001, 0.999999);
                } else if (u[j] - v[j]).abs() * [rect.width(), rect.height()][j] as f64 > 3. {
                    region.fractions[0][axis] = u[j].min(v[j]);
                    region.fractions[1][axis] = u[j].max(v[j]);
                }
            }
        }
    }
    let [low, high] = region.limits(bb, volume);
    let area = Rect::from_two_pos(project(low), project(high));
    let orange = Color32::from_rgb(220, 81, 12);
    p.rect_filled(area, 0., Color32::from_rgba_unmultiplied(240, 128, 20, 38));
    p.rect_stroke(
        area.expand(0.5),
        0.,
        Stroke::new(2.5_f32, orange),
        egui::StrokeKind::Middle,
    );
    p.text(
        rect.left_top() - vec2(0., 8.),
        egui::Align2::LEFT_BOTTOM,
        format!(
            "{} × {}     {:.2} × {:.2} mm",
            ["X", "Y", "Z"][a],
            ["X", "Y", "Z"][b],
            1000. * (high[a] - low[a]),
            1000. * (high[b] - low[b])
        ),
        egui::FontId::proportional(14.),
        DARK,
    );
}
