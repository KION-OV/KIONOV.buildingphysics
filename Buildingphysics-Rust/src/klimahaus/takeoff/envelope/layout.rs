//! Place complete wall groups without stretching the underlying geometry.
//! Sizes are in metres, gaps and offsets in printer points.
use super::*;
use glam::DVec2;
const WIDTH: f64 = 498.;
const HEIGHT: f64 = 414.;
const DX: f64 = 53.;
// Room for two lines of captions between wall rows, including the compact preview.
const DY: f64 = 74.;
const LIMIT: usize = 6;

#[derive(Serialize)]
pub(crate) struct Page {
    pub code: String,
    pub floor: usize,
    pub scale: f64,
    pub index: usize,
    pub count: usize,
    pub items: Vec<Wall>,
    pub shapes: Vec<Shape>,
}

#[derive(Serialize)]
pub(crate) struct Wall {
    pub id: String,
    pub key: String,
    pub gross_m2: f64,
    pub opaque_m2: f64,
    pub openings_m2: f64,
    pub openings: Vec<String>,
    pub projected_m2: Option<f64>,
    pub checked: bool,
    pub width_m: f64,
    pub height_m: f64,
    pub azimuth: Option<f64>,
}

impl Page {
    pub fn title(&self, l: Lang) -> String {
        let mut s = format!(
            "{} · {} {}",
            l.t("Hüllflächen", "Involucro"),
            l.t("Geschoss", "Piano"),
            self.floor
        );
        if self.count > 1 {
            s.push_str(&format!(" · {}/{}", self.index + 1, self.count))
        }
        s
    }
    pub fn drawing(&self, dir: &Path) -> Result<()> {
        views::files(dir, &self.code, &self.shapes.iter().collect::<Vec<_>>())
    }
    pub fn unit(&self) -> f64 {
        self.scale * 25.4 / 72000.
    }
}
struct Group<'a> {
    label: &'a str,
    key: &'a str,
    rows: Vec<&'a Row>,
    raw: Vec<&'a Shape>,
    lo: DVec2,
    hi: DVec2,
}
impl Group<'_> {
    fn size(&self) -> DVec2 {
        self.hi - self.lo
    }
    fn insert(&self, p: &mut Page, origin: DVec2) {
        let size = self.size();
        let delta = origin - self.lo;
        let u = p.unit();
        let mut first = true;
        for shape in &self.raw {
            let mut q = (*shape).clone();
            for point in &mut q.points {
                *point = (point.v() + delta).into()
            }
            q.anchor = (q.anchor.v() + delta).into();
            if q.layer == "KH-WALL" {
                if first {
                    q.anchor = (origin + DVec2::new(size.x / 2., size.y + 10. * u)).into();
                    first = false;
                } else {
                    q.label.clear()
                }
            }
            p.shapes.push(q);
        }
        let number = |f: fn(&Row) -> f64| {
            self.rows
                .iter()
                .filter(|v| v.kind == Kind::Wall)
                .map(|r| f(r))
                .sum::<f64>()
        };
        let openings = self
            .rows
            .iter()
            .filter(|v| v.host.is_some())
            .map(|r| r.id.clone())
            .collect();
        let projected_m2 = self
            .rows
            .iter()
            .filter(|r| r.kind == Kind::Wall)
            .map(|v| v.drawn_m2)
            .sum();
        p.items.push(Wall {
            id: self.label.into(),
            key: self.key.into(),
            gross_m2: number(|r| r.gross_m2),
            opaque_m2: number(|r| r.area_m2),
            openings_m2: number(|r| r.openings_m2),
            openings,
            projected_m2,
            checked: self.rows.iter().all(|r| r.checked()),
            width_m: size.x,
            height_m: size.y,
            azimuth: self.rows[0].azimuth,
        });
        annotations::chain::wall(
            &mut p.shapes,
            p.floor,
            origin,
            origin + size,
            u,
            self.key,
            self.label,
        );
    }
}

struct Grid {
    widths: Vec<f64>,
    heights: Vec<f64>,
    cells: Vec<(usize, usize)>,
    need: f64,
}
impl Grid {
    fn candidate(walls: &[Group<'_>], cols: usize, by_col: bool) -> Self {
        let rows = walls.len().div_ceil(cols);
        let mut widths = vec![0_f64; cols];
        let mut heights = vec![0_f64; rows];
        let mut cells = vec![];
        for (i, w) in walls.iter().enumerate() {
            let (x, y) = if by_col {
                (i / rows, i % rows)
            } else {
                (i % cols, i / cols)
            };
            widths[x] = widths[x].max(w.size().x);
            heights[y] = heights[y].max(w.size().y);
            cells.push((x, y));
        }
        let need = (widths.iter().sum::<f64>() / (WIDTH - DX * cols as f64))
            .max(heights.iter().sum::<f64>() / (HEIGHT - DY * rows as f64).max(0.))
            * 72000.
            / 25.4;
        Self {
            widths,
            heights,
            cells,
            need,
        }
    }
    fn fit(walls: &[Group<'_>]) -> Self {
        let mut best = Self::candidate(walls, 1, false);
        for col in 2..=3.min(walls.len()) {
            for order in [false, true] {
                let trial = Self::candidate(walls, col, order);
                if trial.need < best.need {
                    best = trial
                }
            }
        }
        best
    }
    fn origin(&self, w: &Group<'_>, index: usize, u: f64) -> DVec2 {
        let (x, y) = self.cells[index];
        DVec2::new(
            self.widths[..x].iter().sum::<f64>()
                + x as f64 * DX * u
                + (self.widths[x] - w.size().x) * 0.5,
            self.heights[y + 1..].iter().sum::<f64>()
                + (self.heights.len() - y - 1) as f64 * DY * u,
        )
    }
}
pub(crate) fn pages(inv: &Inventory, schedule: &Schedule) -> Vec<Page> {
    let mut groups: BTreeMap<(usize, String), Group<'_>> = BTreeMap::new();
    for f in &inv.facets {
        if f.shapes.is_empty() {
            continue;
        }
        let rows = &schedule.rows[f.first..f.first + f.count];
        let wall = &rows[0];
        let g = groups
            .entry((wall.floor, f.key.clone()))
            .or_insert_with(|| Group {
                key: &f.key,
                label: &wall.id,
                rows: vec![],
                raw: vec![],
                lo: DVec2::splat(f64::INFINITY),
                hi: DVec2::splat(f64::NEG_INFINITY),
            });
        g.rows.extend(rows);
        for sh in &f.shapes {
            if sh.layer == "KH-WALL" {
                for point in &sh.points {
                    g.lo = g.lo.min(point.v());
                    g.hi = g.hi.max(point.v());
                }
            }
            g.raw.push(sh);
        }
    }
    let mut by_floor: BTreeMap<usize, Vec<Group<'_>>> = BTreeMap::new();
    for ((floor, _), g) in groups {
        if g.size().min_element() > 1e-8 {
            by_floor.entry(floor).or_default().push(g)
        }
    }
    let mut out = vec![];
    for (floor, mut list) in by_floor {
        list.sort_by_key(|g| {
            g.label
                .strip_prefix("W-")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(u32::MAX)
        });
        let count = list.len().div_ceil(LIMIT);
        for (index, walls) in list.chunks(LIMIT).enumerate() {
            let grid = Grid::fit(walls);
            let scale = annotations::scale(grid.need, false);
            let mut code = format!("KH-06-{floor}");
            if index > 0 {
                code.push_str(&format!("-{:02}", index + 1))
            }
            let mut page = Page {
                code,
                floor,
                scale,
                index,
                count,
                items: vec![],
                shapes: vec![],
            };
            for (i, wall) in walls.iter().enumerate() {
                let pos = grid.origin(wall, i, page.unit());
                wall.insert(&mut page, pos);
            }
            out.push(page);
        }
    }
    out
}
