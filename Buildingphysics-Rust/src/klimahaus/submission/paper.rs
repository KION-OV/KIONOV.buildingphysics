use super::*;
pub(crate) const WIDTH: f64 = 594.;
pub(crate) const HEIGHT: f64 = 420.;

#[derive(Clone, Copy, Serialize)]
pub(crate) enum Ink {
    Main,
    Secondary,
    Rule,
    Soft,
    Paper,
    Accent,
    Sky,
    Clay,
    Blue,
    Sea,
    Green,
    Gold,
    Lilac,
    Light,
    Glass,
    Cold,
    Roof,
    Face,
    Keep,
    Remove,
    Build,
    RemoveFill,
    BuildFill,
}
impl Ink {
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Main => [18, 36, 55],
            Self::Secondary => [73, 96, 116],
            Self::Rule => [182, 199, 210],
            Self::Soft => [241, 246, 249],
            Self::Paper => [255, 255, 255],
            Self::Accent => [0, 103, 116],
            Self::Sky => [0, 119, 155],
            Self::Clay => [170, 70, 21],
            Self::Blue => [54, 82, 125],
            Self::Sea => [179, 226, 223],
            Self::Green => [196, 225, 199],
            Self::Gold => [249, 224, 171],
            Self::Lilac => [214, 208, 235],
            Self::Light => [220, 241, 245],
            Self::Glass => [126, 205, 235],
            Self::Cold => [253, 220, 204],
            Self::Roof => [170, 205, 226],
            Self::Face => [215, 229, 236],
            Self::Keep => [20, 20, 20],
            Self::Remove => [241, 183, 0],
            Self::Build => [214, 14, 15],
            Self::RemoveFill => [255, 224, 26],
            Self::BuildFill => [255, 194, 189],
        }
    }
    pub(super) fn family(i: usize) -> Self {
        [
            Self::Sea,
            Self::Gold,
            Self::Lilac,
            Self::Green,
            Self::Roof,
            Self::Cold,
        ][i % 6]
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Box2 {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
impl Box2 {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
    pub fn centre(self) -> DVec2 {
        DVec2::new(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
    pub fn corners(self) -> Vec<Pt> {
        [(0., 0.), (self.w, 0.), (self.w, self.h), (0., self.h)]
            .map(|(x, y)| Pt {
                x: self.x + x,
                y: self.y + y,
            })
            .to_vec()
    }
    pub fn bounds(iter: impl Iterator<Item = DVec2>) -> Option<Self> {
        let mut a = DVec2::splat(f64::INFINITY);
        let mut b = DVec2::splat(f64::NEG_INFINITY);
        for p in iter {
            a = a.min(p);
            b = b.max(p);
        }
        (a.is_finite() && b.is_finite()).then_some(Self::new(a.x, a.y, b.x - a.x, b.y - a.y))
    }
    pub fn inside(self, b: Self) -> bool {
        self.x >= b.x
            && self.y >= b.y
            && self.x + self.w <= b.x + b.w
            && self.y + self.h <= b.y + b.h
    }
    fn overlaps(self, b: Self) -> bool {
        self.x < b.x + b.w && b.x < self.x + self.w && self.y < b.y + b.h && b.y < self.y + self.h
    }
}

#[derive(Serialize)]
pub(crate) struct PathItem {
    pub key: String,
    pub layer: &'static str,
    pub ink: Ink,
    pub fill: Option<Ink>,
    pub stroke: f64,
    pub points: Vec<Pt>,
    pub closed: bool,
}

#[derive(Serialize)]
pub(crate) struct Caption {
    pub key: String,
    pub at: Pt,
    pub text: String,
    pub size: f64,
    pub width: f64,
    pub centre: bool,
    pub bold: bool,
    pub ink: Ink,
    pub mask: bool,
    pub cad: bool,
}
impl Caption {
    fn bounds(&self) -> Box2 {
        Box2::new(
            self.at.x - if self.centre { self.width / 2. } else { 0. },
            self.at.y - self.size * 0.65,
            self.width,
            self.size * 1.3,
        )
    }
}

#[derive(Serialize)]
pub(crate) struct Link {
    pub code: String,
    pub rect_mm: [f64; 4],
    pub title: String,
}

#[derive(Serialize)]
pub(crate) struct Page {
    pub code: String,
    pub scale: usize,
    pub size_mm: [f64; 2],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub timber: Vec<timber::Panel>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<components::Panel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<phases::Panel>,
    pub floors: Vec<usize>,
    pub decks: Vec<Deck>,
    pub views: Vec<String>,
    pub links: Vec<Link>,
    pub paths: Vec<PathItem>,
    pub captions: Vec<Caption>,
    pub notices: Vec<String>,
}
impl Page {
    pub(super) fn new(index: usize, scale: usize) -> Self {
        Self {
            code: format!("KH-00-{:02}", index + 1),
            scale,
            size_mm: [WIDTH, HEIGHT],
            timber: vec![],
            components: vec![],
            phase: None,
            floors: vec![],
            decks: vec![],
            views: vec![],
            links: vec![],
            paths: vec![],
            captions: vec![],
            notices: vec![],
        }
    }
    pub fn name(&self, l: Lang) -> String {
        if let Some(panel) = &self.phase {
            return format!("{} · 1 : {}", panel.title, self.scale);
        }
        if let Some(panel) = self.components.first() {
            let code = |v: &components::Panel| {
                let id = v.product.as_str();
                if v.start == 0 {
                    id.to_owned()
                } else {
                    format!("{id} ({}–{})", v.start + 1, v.end)
                }
            };
            let first = code(panel);
            let ids = if let Some(other) = self.components.last().filter(|v| v.index != panel.index)
            {
                format!("{first} / {}", code(other))
            } else {
                first
            };
            return format!(
                "{} {ids} · 1 : {}",
                l.t("Aufbauten", "Stratigrafie"),
                self.scale
            );
        }
        if !self.timber.is_empty() {
            return format!("{} · 1 : {}", l.t("Holzbau", "Legno"), self.scale);
        }
        let floors = self
            .floors
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(" / ");
        if floors.is_empty() {
            format!("{} · 1 : {}", l.t("Ansichten", "Prospetti"), self.scale)
        } else {
            format!("{} {floors} · 1 : {}", l.t("Geschoss", "Piano"), self.scale)
        }
    }
    pub(super) fn link(&mut self, b: Box2, code: &str, title: &str) {
        self.links.push(Link {
            rect_mm: [b.x, b.y, b.w, b.h],
            code: code.to_owned(),
            title: title.to_owned(),
        });
    }
    pub(super) fn notice(&mut self, s: &str) {
        if !self.notices.iter().any(|v| v == s) {
            self.notices.push(s.to_string());
        }
    }
    pub(super) fn rect(&mut self, b: Box2, ink: Ink, fill: Option<Ink>, width: f64) {
        self.paths.push(PathItem {
            key: self.code.clone(),
            layer: "KH-FRAME",
            ink,
            fill,
            stroke: width,
            closed: true,
            points: b.corners(),
        });
    }
    pub(super) fn line(&mut self, a: DVec2, b: DVec2, ink: Ink, width: f64) {
        self.paths.push(PathItem {
            key: self.code.clone(),
            layer: "KH-FRAME",
            ink,
            fill: None,
            stroke: width,
            closed: false,
            points: vec![a.into(), b.into()],
        });
    }
    pub(super) fn label(
        &mut self,
        key: &str,
        x: f64,
        y: f64,
        width: f64,
        size: f64,
        text: impl Into<String>,
        ink: Ink,
        bold: bool,
        centre: bool,
        cad: bool,
    ) {
        self.captions.push(Caption {
            key: key.to_owned(),
            at: Pt { x, y },
            width,
            size,
            text: text.into(),
            ink,
            bold,
            centre,
            mask: false,
            cad,
        });
    }
    pub(super) fn tag(&mut self, key: &str, at: DVec2, id: &str, panel: Box2, ink: Ink) {
        let size = 2.65;
        let width = (id.chars().count() as f64 * 0.68 + 0.9) * size;
        let mut label = Caption {
            key: key.to_string(),
            at: at.into(),
            text: id.to_string(),
            size,
            width,
            bold: true,
            centre: true,
            ink,
            mask: true,
            cad: true,
        };
        for r in [0., 4.7, 9.4, 14.1, 18.8, 23.5] {
            for delta in [
                DVec2::Y,
                -DVec2::Y,
                DVec2::X,
                -DVec2::X,
                DVec2::ONE,
                -DVec2::ONE,
                DVec2::new(-1., 1.),
                DVec2::new(1., -1.),
            ] {
                let p = at + delta * r;
                label.at = p.into();
                let b = label.bounds();
                if b.inside(panel)
                    && self
                        .captions
                        .iter()
                        .all(|other| !b.overlaps(other.bounds()))
                {
                    if r > 0. {
                        self.paths.push(PathItem {
                            key: key.to_string(),
                            layer: "KH-LEADER",
                            ink,
                            fill: None,
                            stroke: 0.14,
                            closed: false,
                            points: vec![at.into(), p.into()],
                        });
                    }
                    self.captions.push(label);
                    return;
                }
                if r == 0. {
                    break;
                }
            }
        }
        self.notice("labels");
    }
}

/// World coordinates for one panel before it is placed on the sheet.
#[derive(Default)]
pub(super) struct Sketch {
    pub paths: Vec<PathItem>,
    pub tags: Vec<(String, DVec2, String, Ink)>,
}
impl Sketch {
    pub fn path(
        &mut self,
        key: &str,
        layer: &'static str,
        points: Vec<Pt>,
        closed: bool,
        ink: Ink,
        fill: Option<Ink>,
        stroke: f64,
    ) {
        if points.len() >= 2 && points.iter().all(|p| p.v().is_finite()) {
            self.paths.push(PathItem {
                key: key.to_owned(),
                layer,
                points,
                closed,
                ink,
                fill,
                stroke,
            });
        }
    }
    pub fn shape(&mut self, sh: &Shape, ink: Ink, fill: Option<Ink>, stroke: f64) {
        self.path(
            &sh.key,
            sh.layer,
            sh.points.clone(),
            sh.closed,
            ink,
            fill,
            stroke,
        );
    }
    pub fn tag(&mut self, key: &str, p: Pt, id: &str, ink: Ink) {
        if !id.is_empty() && p.v().is_finite() {
            self.tags.push((key.to_owned(), p.v(), id.to_owned(), ink));
        }
    }
    pub fn bounds(&self) -> Option<Box2> {
        Box2::bounds(
            self.paths
                .iter()
                .flat_map(|s| s.points.iter().map(|p| p.v())),
        )
    }
    pub fn need(&self, b: Box2) -> f64 {
        self.bounds()
            .map_or(0., |s| 1000. * (s.w / (b.w - 4.)).max(s.h / (b.h - 5.)))
    }
    pub fn place(self, page: &mut Page, b: Box2) {
        let Some(world) = self.bounds() else { return };
        self.place_window(page, b, world);
    }
    pub fn place_window(self, page: &mut Page, b: Box2, world: Box2) {
        let k = 1000. / page.scale as f64;
        let map = |v: DVec2| b.centre() + (v - world.centre()) * DVec2::new(k, -k);
        for mut path in self.paths {
            for p in &mut path.points {
                *p = map(p.v()).into();
            }
            page.paths.push(path);
        }
        for (key, at, id, ink) in self.tags {
            page.tag(&key, map(at), &id, b, ink);
        }
    }
}
