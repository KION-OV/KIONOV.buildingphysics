//! Separate 1:100 sheets supplement the ordinary thermal overview.
//! Every panel has its own metre-to-paper transform in the CAD/PDF index.
use super::*;
use static137::review::timber::Summary;
mod tiles;

#[derive(Serialize)]
pub(crate) struct Panel {
    pub code: String,
    pub floor: Option<usize>,
    /// View-local coordinates, lower left + size in metres.
    pub window_m: [f64; 4],
    /// In millimetres from the upper left on paper.
    pub frame_mm: [f64; 4],
    pub column: usize,
    pub row: usize,
    pub columns: usize,
    pub rows: usize,
    pub overlap_m: f64,
    pub omitted: bool,
}

struct Drawing {
    title: String,
    hint: String,
    code: String,
    floor: Option<usize>,
    data: Sketch,
    planes: Vec<(String, Box2)>,
}

const SCALE: usize = 100;
fn frame(i: usize, cols: usize, rows: usize) -> Box2 {
    let w = 574. / cols as f64;
    let h = 327. / rows as f64;
    Box2::new(
        12. + (i % cols) as f64 * w,
        48. + (i / cols) as f64 * h,
        w - 4.,
        h - 4.,
    )
}
fn body(b: Box2) -> Box2 {
    Box2::new(b.x + 4., b.y + 13., b.w - 8., b.h - 25.)
}

fn page(no: usize, data: &Summary, l: Lang) -> Page {
    let mut p = Page::new(no, SCALE);
    let code = p.code.clone();
    let area = |v: Option<f64>| {
        v.map(|a| format!("{} m²", l.num(a, 2)))
            .unwrap_or_else(|| "–".into())
    };
    let left = format!(
        "{}   {}    /    {}   {}    /    Δ   {}",
        l.t("Oberirdisch im Modell", "Fuori terra nel modello"),
        area(data.above_m2),
        l.t("Eingabe", "Dato"),
        area(data.entered_m2),
        area(data.difference_m2)
    );
    p.label(
        &code,
        12.,
        380.,
        345.,
        3.45,
        left,
        Ink::Accent,
        true,
        false,
        true,
    );
    let open = data.open > 0 || data.above_m2.is_none();
    if open {
        p.notice("levels");
    }
    if !data.comparable() || data.difference_m2.is_none_or(|v| v.abs() > 0.005 + 1e-9) {
        p.notice("timber-area")
    }
    let action = if open {
        l.t("Geschosse zuordnen", "Classificare i piani")
    } else if !p.notices.is_empty() {
        l.t(
            "Bezugsfläche prüfen",
            "Verificare la superficie di riferimento",
        )
    } else {
        l.t("Flächen abgeglichen", "Superfici confrontate")
    };
    p.label(
        &code,
        366.,
        380.,
        215.,
        3.45,
        action,
        if p.notices.is_empty() {
            Ink::Accent
        } else {
            Ink::Clay
        },
        true,
        false,
        true,
    );
    p.label(&code,12.,389.,568.,3.05,
        l.t("Energieflächen laut Modell. Untergeschosse und Keller für den Holzbonus ausnehmen. Gelände, Bauteilaufbauten und CO₂-Tool Wood gesondert prüfen.",
            "Superfici energetiche del modello. Escludere interrati e cantine per il bonus legno. Verificare a parte terreno, stratigrafie e CO₂-Tool Wood."),
        Ink::Secondary,false,false,true);
    p
}

impl Drawing {
    fn paint(&self, p: &mut Page, b: Box2, clip: Option<Box2>, tile: [usize; 4], l: Lang) {
        let [col, row, nx, ny] = tile;
        let tiled = nx > 1 || ny > 1;
        let omitted = clip.is_none();
        let scene = clip.unwrap_or_else(|| Box2::new(0., 0., 0., 0.));
        let panel = body(b);
        let at = &self.code;
        let mut register = |id: &str, area: Box2, crop: Box2, target: Box2| {
            p.timber.push(Panel {
                code: id.to_owned(),
                floor: self.floor,
                window_m: [crop.x, crop.y, crop.w, crop.h],
                frame_mm: [area.x, area.y, area.w, area.h],
                column: col + 1,
                row: row + 1,
                columns: nx,
                rows: ny,
                overlap_m: if tiled { tiles::OVERLAP } else { 0. },
                omitted,
            });
            if let Some(level) = self.floor {
                if !p.floors.contains(&level) {
                    p.floors.push(level)
                }
            } else {
                p.views.push(id.to_owned());
            }
            p.link(target, id, &self.title);
        };
        let mut head = at.clone();
        if self.planes.is_empty() {
            register(at, panel, scene, b);
        } else {
            let mut ids = Vec::new();
            for (id, span) in &self.planes {
                let x = panel.centre().x + (span.x - scene.centre().x) * 10.;
                let w = span.w * 10.;
                register(
                    id,
                    Box2::new(x, panel.y, w, panel.h),
                    Box2::new(span.x, scene.y, span.w, scene.h),
                    Box2::new(x, b.y, w, b.h),
                );
                ids.push(id.strip_prefix("KH-05-").unwrap_or(id));
            }
            head = format!("KH-05-{}", ids.join(" / "));
        }
        p.rect(b, Ink::Rule, None, 0.2);
        p.rect(
            Box2::new(b.x, b.y, b.w, 10.),
            Ink::Soft,
            Some(Ink::Soft),
            0.,
        );
        p.label(
            at,
            b.x + 4.,
            b.y + 5.,
            b.w - 54.,
            3.55,
            &self.title,
            Ink::Main,
            true,
            false,
            true,
        );
        p.label(
            at,
            b.x + b.w - 45.,
            b.y + 5.,
            42.,
            3.2,
            head,
            Ink::Accent,
            true,
            false,
            true,
        );
        let hint = if tiled {
            format!(
                "{}   /   {} {}/{}   ·   {} {}/{}   ·   {} 1 m",
                self.hint,
                l.t("Spalte", "Colonna"),
                col + 1,
                nx,
                l.t("Zeile", "Riga"),
                row + 1,
                ny,
                l.t("Überlappung", "Sovrapposizione")
            )
        } else {
            self.hint.clone()
        };
        p.label(
            at,
            b.x + 4.,
            b.y + b.h - 5.,
            b.w - 8.,
            3.05,
            hint,
            Ink::Secondary,
            false,
            false,
            true,
        );
        if omitted {
            p.notice("view");
            p.label(
                at,
                b.centre().x,
                b.centre().y,
                b.w - 12.,
                4.2,
                l.t(
                    "Ansicht fehlt. Geometrie und Ausdehnung prüfen.",
                    "Vista assente. Verificare geometria ed estensione.",
                ),
                Ink::Clay,
                true,
                true,
                true,
            );
            return;
        }
        let visible = tiles::cropped(&self.data, scene, tiled);
        visible.place_window(p, panel, scene);
    }
}

// Prefer placing both panels of the same storey next to each other.
// Sections and facades may use a three-column grid.
fn draw_set(pages: &mut Vec<Page>, items: &[Drawing], summary: &Summary, l: Lang, floors: bool) {
    let mut remaining = items;
    while let Some((first, tail)) = remaining.split_first() {
        let mut best: Option<(usize, usize)> = None;
        let mut best_n = 0;
        for (cols, rows) in [(2, 2), (3, 2), (2, 1), (3, 1), (1, 2), (1, 1)] {
            if floors && cols == 3 {
                continue;
            }
            let b = body(frame(0, cols, rows));
            let n = remaining
                .iter()
                .take(cols * rows)
                .take_while(|d| d.data.bounds().is_some() && d.data.need(b) <= SCALE as f64)
                .count();
            let n = if floors && n > 1 && n % 2 == 1 {
                n - 1
            } else {
                n
            };
            if n > best_n || n > 0 && n == best_n && best.is_some_and(|(x, y)| cols * rows < x * y)
            {
                best = Some((cols, rows));
                best_n = n;
            }
        }
        if let Some((cols, rows)) = best {
            let mut p = page(pages.len(), summary, l);
            for (i, d) in remaining.iter().take(best_n).enumerate() {
                d.paint(
                    &mut p,
                    frame(i, cols, rows),
                    d.data.bounds(),
                    [0, 0, 1, 1],
                    l,
                );
            }
            pages.push(p);
            remaining = &remaining[best_n..];
        } else {
            let b = frame(0, 1, 1);
            let area = body(b);
            let cap = DVec2::new(area.w - 4., area.h - 5.) * (SCALE as f64 / 1000.);
            let mut visible = false;
            if let Some(world) = first.data.bounds() {
                let nx = tiles::count(world.w, cap.x);
                let ny = tiles::count(world.h, cap.y);
                // Malformed coordinates must not trigger unbounded allocations.
                if nx.saturating_mul(ny) <= 512 {
                    for row in 0..ny {
                        for col in 0..nx {
                            let clip = tiles::tile(world, cap, col, row, nx, ny);
                            let mut p = page(pages.len(), summary, l);
                            first.paint(&mut p, b, Some(clip), [col, row, nx, ny], l);
                            pages.push(p);
                            visible = true;
                        }
                    }
                }
            }
            if !visible {
                let mut p = page(pages.len(), summary, l);
                first.paint(&mut p, b, None, [0, 0, 1, 1], l);
                pages.push(p);
            }
            remaining = tail;
        }
    }
}

// Elevations use the same local axis in metres for parallel walls. Combine
// adjacent ranges only. Overlapping planes (courtyards, returns) stay separate.
// No wall is added or hidden and every plane keeps its own linked detail.
impl Drawing {
    fn append(&mut self, other: &mut Self) -> bool {
        let (Some(a), Some(b)) = (self.data.bounds(), other.data.bounds()) else {
            return false;
        };
        if a.w <= 1e-8
            || b.w <= 1e-8
            || ((a.x + a.w - b.x).abs() > 1e-8 && (b.x + b.w - a.x).abs() > 1e-8)
        {
            return false;
        }
        let max = body(frame(0, 1, 1));
        if (a.w + b.w) * 10. > max.w - 4.
            || ((a.y + a.h).max(b.y + b.h) - a.y.min(b.y)) * 10. > max.h - 5.
        {
            return false;
        }
        if self.planes.is_empty() {
            self.planes.push((self.code.clone(), a));
        }
        if other.planes.is_empty() {
            self.planes.push((other.code.clone(), b));
        } else {
            self.planes.append(&mut other.planes);
        }
        self.planes.sort_by(|x, y| x.1.x.total_cmp(&y.1.x));
        self.data.paths.append(&mut other.data.paths);
        self.data.tags.append(&mut other.data.tags);
        true
    }
}

fn elevations(inv: &Inventory, l: Lang) -> Vec<Drawing> {
    let mut list = Vec::<(Option<f64>, Drawing)>::new();
    for s in &inv.views {
        let mut data = geometry::view(s);
        for shape in &s.shapes {
            match shape.layer {
                "KH-DOOR" | "KH-WINDOW" | "KH-ZONE" | "KH-COLD" => {
                    let label = shape.label.split_whitespace().next().unwrap_or("");
                    data.tag(&shape.key, shape.anchor, label, Ink::Main);
                }
                _ => (),
            }
        }
        let mut item = Drawing {
            title: layout::view_title(s, inv, l),
            hint: String::new(),
            code: s.code.clone(),
            planes: vec![],
            floor: None,
            data,
        };
        if let Some(angle) = s.plan_angle_deg {
            // A recess may lie between two previously seen planes.
            loop {
                let Some(i) = list
                    .iter_mut()
                    .position(|(a, d)| *a == Some(angle) && item.append(d))
                else {
                    break;
                };
                list.remove(i);
            }
        }
        list.push((s.plan_angle_deg, item));
    }
    list.into_iter()
        .map(|(_, mut item)| {
            let dims = item
                .data
                .bounds()
                .map(|b| format!("{} × {} m    /    ", l.num(b.w, 2), l.num(b.h, 2)))
                .unwrap_or_default();
            item.hint = format!(
                "{}{}",
                dims,
                l.t(
                    "Modellansicht · Gelände ergänzen",
                    "Vista del modello · integrare il terreno"
                )
            );
            item
        })
        .collect()
}

pub(super) fn pages(
    pages: &mut Vec<Page>,
    inv: &Inventory,
    docs: &Sheets,
    summary: &Summary,
    l: Lang,
) {
    let mut floors = Vec::new();
    for f in &docs.floors {
        let floor = f.floor;
        let assignment = summary.floors.iter().find(|r| r.floor == floor);
        let class = if assignment.is_some_and(|r| r.outdated) {
            l.t("Zuordnung veraltet", "Classificazione da aggiornare")
        } else {
            assignment
                .and_then(|r| r.kind)
                .map_or(l.t("Zuordnung offen", "Da classificare"), |v| v.label(l))
        };
        let level = format!("{} {floor}", l.t("Geschoss", "Piano"));
        let area = format!("{} m²", l.num(f.model_m2, 2));
        floors.push(Drawing {
            title: format!("{level}   /   {}   ·   {class}", l.t("Grundriss", "Pianta")),
            hint: format!(
                "{}  {area}     ·     {}",
                l.t("Bruttogeschossfläche", "Superficie lorda"),
                l.t("Maße in m", "Quote in m")
            ),
            code: format!("KH-02-{floor}"),
            floor: Some(floor),
            planes: vec![],
            data: geometry::plan(inv, floor, l),
        });
        floors.push(Drawing {
            title: format!(
                "{level}   /   {}   ·   {area}",
                l.t("Bruttogeschossfläche", "Superficie lorda")
            ),
            hint: format!(
                "{class}     ·     {}  {} m²",
                l.t("Abzüge", "Detrazioni"),
                l.num(f.deductions.iter().map(|d| d.m2).sum(), 2)
            ),
            code: f.code.clone(),
            floor: Some(floor),
            planes: vec![],
            data: geometry::gross(inv, f),
        });
    }
    draw_set(pages, &floors, summary, l, true);
    let views = elevations(inv, l);
    draw_set(pages, &views, summary, l, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn elevation(id: &str, x: f64, w: f64) -> Drawing {
        let mut data = Sketch::default();
        data.path(
            id,
            "KH-WALL",
            Box2::new(x, 0., w, 6.).corners(),
            true,
            Ink::Main,
            None,
            0.2,
        );
        Drawing {
            title: String::new(),
            hint: String::new(),
            code: id.to_owned(),
            floor: None,
            data,
            planes: vec![],
        }
    }
    #[test]
    fn only_touching_facade_intervals_share_a_panel() {
        let mut mid = elevation("c", 2., 3.);
        let mut courtyard = elevation("d", 2.5, 1.);
        assert!(!mid.append(&mut courtyard));
        assert_eq!(courtyard.data.paths.len(), 1);
        assert!(mid.planes.is_empty());
        let mut far = elevation("e", 5.2, 2.);
        assert!(!mid.append(&mut far));
        let mut first = elevation("a", -2., 2.);
        let mut second = elevation("b", 0., 2.);
        assert!(first.append(&mut second));
        assert!(mid.append(&mut first));
        assert_eq!(mid.data.paths.len(), 3);
        assert_eq!(
            mid.planes
                .iter()
                .map(|(k, _)| k.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert!(!mid.append(&mut elevation("too wide", 5., 60.)));
    }
}
