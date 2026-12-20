//! Model space in metres. Only rigid translations are applied to the
//! original projections. The window and its host wall move as one tile.
use super::*;
use glam::DVec2;

#[derive(Serialize)]
pub(super) struct Trace {
    pub key: String,
    pub layer: String,
    pub source: String,
    pub area_m2: f64,
    pub sign: i8,
}
pub(crate) struct Caption {
    pub key: String,
    pub layer: String,
    pub text: String,
    pub at: Pt,
    pub height: f64,
}
pub(crate) struct Page {
    pub code: String,
    pub title: String,
    pub floor: usize,
    pub vertical: bool,
    pub shapes: Vec<Shape>,
    pub(super) traces: Vec<Trace>,
    pub(crate) captions: Vec<Caption>,
    pub(crate) size: DVec2,
}
impl Page {
    pub(crate) fn shows(&self, id: &str) -> bool {
        self.traces.iter().any(|r| r.source == id && r.sign > 0)
    }
    pub(crate) fn preview(&self) -> Vec<Shape> {
        let mut v = self.shapes.clone();
        let legend = labels::fixed_layers(Lang::De)[10];
        let key = labels::fixed_layers(Lang::It)[10];
        for cap in &self.captions {
            if cap.layer != legend && cap.layer != key {
                continue;
            }
            let caption = if self.vertical {
                let fields = cap.text.split(" / ").collect::<Vec<_>>();
                if let [id, _, layer, dir, _] = &fields[..] {
                    format!("{id} · {layer} · {dir}")
                } else {
                    cap.text.clone()
                }
            } else {
                cap.text
                    .replace(" / ", " · ")
                    .replace("m2", "m²")
                    .replace('.', ",")
            };
            v.push(Shape {
                floor: self.floor,
                layer: "KH-AID",
                points: Vec::new(),
                closed: false,
                anchor: cap.at,
                label: caption,
                key: cap.key.clone(),
            })
        }
        v
    }
}
#[derive(Default)]
struct Tile {
    name: String,
    paths: Vec<(Shape, Trace)>,
    captions: Vec<Caption>,
}
impl Tile {
    fn new(name: String) -> Self {
        Self {
            name,
            ..Self::default()
        }
    }
    fn polygon(
        &mut self,
        pts: &[Pt],
        style: &'static str,
        layer: &str,
        source: &str,
        sign: i8,
        caption: &str,
    ) {
        if pts.len() < 3 || !pts.iter().all(|v| v.v().is_finite()) || area(pts) <= 1e-10 {
            return;
        }
        let (lo, hi) = bounds(pts.iter().map(|p| p.v()));
        let mut anchor: Pt = ((lo + hi) * 0.5).into();
        if matches!(style, "KH-AREA" | "KH-CHECK") && (5..=128).contains(&pts.len()) {
            anchor = geometry::atria::polygon::point(pts)
        }
        let trace = Trace {
            source: source.into(),
            key: String::new(),
            layer: layer.into(),
            area_m2: area(pts),
            sign,
        };
        let shape = Shape {
            floor: 0,
            layer: style,
            points: pts.to_vec(),
            closed: true,
            anchor,
            label: caption.into(),
            key: String::new(),
        };
        self.paths.push((shape, trace));
    }
    fn caption(&mut self, id: &str, label: &str, layer: &str, point: Pt, height: f64) {
        self.captions.push(Caption {
            key: id.into(),
            layer: layer.into(),
            text: label.into(),
            at: point,
            height,
        });
    }
    fn sizes(&self) -> (DVec2, DVec2) {
        bounds(
            self.paths
                .iter()
                .flat_map(|(s, _)| s.points.iter().map(|p| p.v())),
        )
    }
    fn sum(&self) -> f64 {
        self.paths
            .iter()
            .map(|(_, r)| f64::from(r.sign) * r.area_m2)
            .sum()
    }
}
fn bounds(points: impl Iterator<Item = DVec2>) -> (DVec2, DVec2) {
    points.fold(
        (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
        |(lo, hi), v| (lo.min(v), hi.max(v)),
    )
}

impl Page {
    fn arrange(
        tiles: Vec<Tile>,
        title: String,
        code: String,
        floor: usize,
        vertical: bool,
        l: Lang,
    ) -> Self {
        let mut page = Self {
            code,
            title,
            floor,
            vertical,
            shapes: vec![],
            traces: vec![],
            captions: vec![],
            size: DVec2::ZERO,
        };
        let tiles = tiles
            .into_iter()
            .filter(|v| !v.paths.is_empty())
            .collect::<Vec<_>>();
        let mut box_size = DVec2::new(4.5, 2.);
        for t in &tiles {
            let (lo, hi) = t.sizes();
            box_size = box_size
                .max(hi - lo)
                .max(DVec2::new(t.name.chars().count() as f64 * 0.19, 0.));
        }
        let columns = if vertical {
            ((tiles.len() as f64).sqrt().ceil() as usize).clamp(1, 4)
        } else {
            tiles.len().clamp(1, 2)
        };
        let rows = tiles.len().div_ceil(columns);
        let step = box_size + DVec2::new(1.6, 1.9);
        page.size = step * DVec2::new(columns as f64, rows as f64);
        for (i, t) in tiles.into_iter().enumerate() {
            let (lo, hi) = t.sizes();
            let origin = step * DVec2::new((i % columns) as f64, (rows - 1 - i / columns) as f64)
                + DVec2::splat(0.35);
            let d = origin - lo + (box_size - (hi - lo)) * 0.5;
            let at = origin + DVec2::new(box_size.x * 0.5, box_size.y + 0.6);
            page.captions.push(Caption {
                key: format!("{}/tile/{}", page.code, i + 1),
                layer: labels::fixed_layers(l)[10].into(),
                text: t.name,
                at: at.into(),
                height: 0.22,
            });
            for mut cap in t.captions {
                cap.at = (cap.at.v() + d).into();
                page.captions.push(cap);
            }
            for (mut sh, mut path) in t.paths {
                let key = format!("{}/{}", page.code, page.shapes.len() + 1);
                sh.key = key.clone();
                path.key = key;
                sh.floor = floor;
                for p in &mut sh.points {
                    *p = (p.v() + d).into()
                }
                sh.anchor = (sh.anchor.v() + d).into();
                page.shapes.push(sh);
                page.traces.push(path);
            }
        }
        page
    }
}
struct RoomWithStair {
    room: usize,
    ring: Vec<Pt>,
    cut: String,
    cut_m2: f64,
}

struct PlanTiles {
    tiles: Vec<Tile>,
    gross: f64,
    net: f64,
    stairs: Vec<RoomWithStair>,
}

/// Drawn net polygons are independently recovered from the room faces.
/// A missing contour is left open in the schedule, never resized to fit.
fn plan_tiles(c: &Case, inv: &Inventory, f: &takeoff::Floor, l: Lang) -> PlanTiles {
    let mut stairs = Vec::new();
    let layers = labels::fixed_layers(l);
    let mut gross = Tile::new(format!("{} / {:.3} m2", l.t("BGF", "SLR"), f.model_m2));
    let mut net = Tile::new(format!("{} / {:.3} m2", l.t("NGF", "SNR"), f.net_m2));
    for part in &f.pieces {
        gross.polygon(
            &part.strip.outline(),
            "KH-AREA",
            layers[0],
            &part.id,
            1,
            &part.id,
        );
    }
    for cell in inv.cells.iter().filter(|cell| cell.floor == f.floor) {
        if inv
            .adjacent
            .iter()
            .any(|a| a.id == cell.key && a.excluded_gross_m2 > 1e-8)
        {
            continue;
        }
        if let Some(pts) = cell
            .net_ring
            .clone()
            .or_else(|| takeoff::volume::net_contour(&c.model, cell.index))
        {
            let source = format!("R{}", cell.index + 1);
            net.polygon(&pts, "KH-AREA", layers[1], &cell.key, 1, &source);
            continue;
        }
        let room = cell.index + 1;
        let mut candidates = inv
            .openings
            .rows
            .iter()
            .filter(|r| r.stair && r.floor == f.floor && r.upper == Some(room));
        if let Some(cut) = candidates.next()
            && candidates.next().is_none()
            && cut.net_deduction_m2 == 0.
            && close(cut.projection_m2, area(&cut.points))
            && let Some(ring) = takeoff::volume::before_stair(&c.model, cell.index, &cut.points)
        {
            net.polygon(
                &ring,
                "KH-AREA",
                layers[1],
                &cell.key,
                1,
                &format!("R{room}"),
            );
            net.polygon(&cut.points, "KH-VOID", "KH-CUT-NET", &cut.id, -1, &cut.id);
            stairs.push(RoomWithStair {
                room,
                ring,
                cut: cut.id.clone(),
                cut_m2: cut.projection_m2,
            });
        }
    }
    for gap in inv.openings.rows.iter().filter(|r| r.floor == f.floor) {
        if let Some(sh) = inv
            .shapes
            .iter()
            .find(|s| s.floor == f.floor && s.layer == "KH-VOID" && s.label == gap.id)
        {
            if gap.net_deduction_m2 > 1e-8 && close(area(&sh.points), gap.net_deduction_m2) {
                net.polygon(&sh.points, "KH-VOID", "KH-CUT-NET", &gap.id, -1, &gap.id);
            }
            if gap.gross_deduction_m2 > 1e-8 && close(area(&sh.points), gap.gross_deduction_m2) {
                gross.polygon(&sh.points, "KH-VOID", "KH-CUT-GROSS", &gap.id, -1, &gap.id);
            }
        }
    }
    let n = net.sum();
    let g = gross.sum();
    PlanTiles {
        tiles: vec![gross, net],
        gross: g,
        net: n,
        stairs,
    }
}

fn wall_tile(e: &Element, v: &takeoff::envelope::Facet, l: Lang) -> Tile {
    let dir = static137::review::sun::compass(e.azimuth.map(static137::review::sun::direction), l);
    let no = e
        .layer
        .map(|x| format!("{x:02}"))
        .unwrap_or_else(|| "?".into());
    let mut tile = Tile::new(format!(
        "{} / {} / {no} / {dir} / {:.3} m2",
        e.id, e.surface, e.gross_m2
    ));
    let layers = labels::fixed_layers(l);
    let assigned = e
        .layer
        .map(|n| labels::layer(n, l))
        .unwrap_or_else(|| "KH-CHECK".into());
    for (i, s) in v.shapes.iter().enumerate() {
        if i == 0 {
            tile.polygon(
                &s.points,
                "KH-WALL",
                &assigned,
                &e.id,
                1,
                &format!("{} / {no}", e.id),
            );
        } else {
            let window = s.layer == "KH-WINDOW";
            tile.polygon(
                &s.points,
                s.layer,
                layers[if window { 3 } else { 4 }],
                &s.label,
                -1,
                &s.label,
            );
            let id = s.label.strip_prefix("F-").unwrap_or(&s.label);
            let (lo, hi) = bounds(s.points.iter().map(|p| p.v()));
            let w = (hi.x - lo.x) / (id.len().max(1) as f64 * 1.1);
            let h = (hi.y - lo.y) * 0.45;
            if w.min(h) > 0.025 {
                tile.caption(
                    &s.label,
                    id,
                    layers[if window { 2 } else { 6 }],
                    ((lo + hi) * 0.5).into(),
                    w.min(h).min(0.20),
                );
            }
        }
    }
    tile
}

impl Aid {
    pub(super) fn levels_and_drawings(&mut self, c: &Case, inv: &Inventory, q: &Sheets) {
        let l = self.language;
        let layers = labels::fixed_layers(l);
        for f in &q.floors {
            let floor = f.floor;
            let name = labels::storey(floor, c.model.shell.ground, l);
            let floor_id = name.clone().unwrap_or_else(|| format!("#{floor}"));
            let PlanTiles {
                tiles: mut panels,
                gross: drawn_gross_m2,
                net: drawn_net_m2,
                stairs,
            } = plan_tiles(c, inv, f, l);
            let volume = q.volumes.iter().find(|v| v.floor == floor);
            let equivalent_height_m =
                (f.model_m2 > 0. && f.model_m3 > 0.).then(|| f.model_m3 / f.model_m2);
            let same_height = volume.zip(equivalent_height_m).is_some_and(|(v, h)| {
                !v.parts.is_empty()
                    && v.parts
                        .iter()
                        .all(|p| p.height_m.iter().all(|&x| close(x, h)))
            });
            let checked = f.equal
                && volume.is_some_and(|v| v.volume_equal)
                && equivalent_height_m.is_some_and(f64::is_finite);
            self.levels.push(Level {
                floor,
                row: self.levels.len() + 2,
                name,
                exterior: f.exterior,
                confirmed: f.confirmed,
                gross_m2: f.model_m2,
                contour_m2: f.projection_m2,
                deductions_m2: f.deductions.iter().map(|r| r.m2).sum(),
                net_m2: f.net_m2,
                drawn_net_m2,
                drawn_gross_m2,
                volume_m3: f.model_m3,
                equivalent_height_m,
                weighted: !same_height,
                checked,
            });
            let mut reason = |message: &str| self.warnings.push(format!("{floor_id} · {message}"));
            if floor_id.starts_with('#') {
                reason(l.t(
                    "Geschossbezeichnung in der Liste fehlt",
                    "Il piano manca nell’elenco",
                ))
            }
            if !f.exterior || !f.confirmed {
                reason(f.source(l))
            }
            if !checked {
                reason(l.t(
                    "Fläche oder Volumen prüfen",
                    "Verificare superficie o volume",
                ))
            }
            if !same_height {
                reason(l.t(
                    "Rechnerische Höhe aus Volumen und BGF. Schnitt prüfen.",
                    "Altezza equivalente da volume e SLR. Controllare la sezione.",
                ));
            }
            if !close(drawn_gross_m2, f.model_m2) {
                reason(l.t(
                    "Abzüge der Bruttokontur auf KH-03 prüfen",
                    "Verificare le detrazioni della superficie lorda in KH-03",
                ));
            }
            if !close(drawn_net_m2, f.net_m2) {
                reason(l.t("Nettokonturen unvollständig", "Contorni netti incompleti"));
            }
            if let Some(v) = volume {
                let projections = takeoff::volume::projections(inv, v);
                for downward in [true, false] {
                    let mut tile = Tile::new(
                        if downward {
                            l.t("Boden", "Pavimento")
                        } else {
                            l.t("Decke / Dach", "Solaio / Tetto")
                        }
                        .to_owned(),
                    );
                    for e in self
                        .horizontal
                        .iter_mut()
                        .filter(|e| e.floor == floor && e.downward == downward)
                    {
                        let Some(p) = projections.get(&e.surface) else {
                            // A legacy room-based panel can carry the already reduced
                            // NGF. Show the complete inside boundary on a review layer.
                            // Neither the thermal model nor the roof gets another cut.
                            if !f.exterior
                                && !downward
                                && e.checked
                                && e.slope_deg.abs() < 1e-8
                                && let Some(row) = v
                                    .decks
                                    .iter()
                                    .find(|r| r.id == e.surface && r.source == e.source)
                                && row.shaft_m2.abs() < 1e-8
                                && row.share.is_none_or(|x| close(x, 1.))
                                && let Some(st) = stairs.iter().find(|s| Some(s.room) == row.room)
                                && let Some(calc) = e.projected_m2
                                && close(area(&st.ring) - st.cut_m2, calc)
                            {
                                let reference_m2 = area(&st.ring);
                                tile.polygon(
                                    &st.ring,
                                    "KH-CHECK",
                                    "KH-CHECK",
                                    &e.id,
                                    1,
                                    &format!("{} / {}", e.id, l.t("PRUEFEN", "VERIFICA")),
                                );
                                if let Some((shape, _)) = tile.paths.last() {
                                    tile.caption(
                                        &e.id,
                                        &format!(
                                            "{} / {} {} m2",
                                            e.id,
                                            l.t("Pruefkontur", "Verifica"),
                                            l.num(reference_m2, 4)
                                        ),
                                        "KH-CHECK",
                                        geometry::atria::polygon::point(&shape.points),
                                        0.14,
                                    );
                                }
                                e.stair_check = Some(StairCheck {
                                    room: st.room,
                                    cut: st.cut.clone(),
                                    cut_m2: st.cut_m2,
                                    reference_m2,
                                });
                                self.warnings.push(format!("{} · {} {} m² · {} {} m² · {} {} m². {}",e.id,
                                    l.t("Innenkontur","Contorno interno"),l.num(reference_m2,4),
                                    st.cut,l.num(st.cut_m2,4),
                                    l.t("Rechenfläche","Superficie di calcolo"),l.num(calc,4),
                                    l.t("Der Treppenabzug stammt aus der Raumfläche. Die Decke bleibt geschlossen. Außenmaße prüfen.","La superficie del locale è già al netto della scala. Il solaio rimane continuo. Verificare le misure esterne.")));
                                continue;
                            }
                            self.warnings.push(format!(
                                "{} · {}",
                                e.id,
                                l.t(
                                    "Anteil ohne eindeutige Kontur",
                                    "Quota senza contorno univoco"
                                )
                            ));
                            continue;
                        };
                        let layer = e
                            .layer
                            .map(|n| labels::layer(n, l))
                            .unwrap_or_else(|| "KH-CHECK".into());
                        let label = format!(
                            "{} / {}",
                            e.id,
                            e.layer.map(|n| n.to_string()).unwrap_or_else(|| "?".into())
                        );
                        let largest = p
                            .parts
                            .iter()
                            .enumerate()
                            .max_by(|(_, a), (_, b)| area(a).total_cmp(&area(b)))
                            .map(|(i, _)| i);
                        let begin = tile.paths.len();
                        for (i, pts) in p.parts.iter().enumerate() {
                            let main = Some(i) == largest;
                            tile.polygon(
                                pts,
                                "KH-AREA",
                                &layer,
                                &e.id,
                                1,
                                if main { &label } else { "" },
                            );
                            if main && let Some((shape, _)) = tile.paths.last() {
                                let at = shape.anchor;
                                let (lo, hi) = bounds(pts.iter().map(|p| p.v()));
                                let width = (hi.x - lo.x) / (label.len().max(1) as f64);
                                let height = 0.20_f64.min(width).min((hi.y - lo.y) * 0.30);
                                if height >= 0.025 {
                                    tile.caption(&e.id, &label, layers[5], at, height)
                                }
                            }
                        }
                        for pts in &p.holes {
                            tile.polygon(pts, "KH-VOID", "KH-CUT-DECK", &e.id, -1, "");
                        }
                        let sum = tile.paths[begin..]
                            .iter()
                            .map(|(_, x)| f64::from(x.sign) * x.area_m2)
                            .sum();
                        e.drawn = e.projected_m2.is_some_and(|expected| close(sum, expected));
                    }
                    if !tile.paths.is_empty() {
                        panels.push(tile)
                    }
                }
            }
            let top = Page::arrange(
                panels,
                format!("{floor_id} · {}", l.t("Grundflächen", "Superfici")),
                format!("{CODE}G-{floor}"),
                floor,
                false,
                l,
            );
            if !top.shapes.is_empty() {
                self.pages.push(top)
            }
            let walls = self
                .vertical
                .iter()
                .zip(inv.facets.iter())
                .filter(|(r, _)| r.floor == floor && r.drawn)
                .map(|(r, facet)| wall_tile(r, facet, l))
                .collect::<Vec<_>>();
            let mut tiles = walls.into_iter();
            for next in 1.. {
                let chunk = tiles.by_ref().take(12).collect::<Vec<_>>();
                if chunk.is_empty() {
                    break;
                }
                self.pages.push(Page::arrange(
                    chunk,
                    format!("{floor_id} · {} {next}", l.t("Wandabschnitte", "Pareti")),
                    format!("{CODE}V-{floor}-{next}"),
                    floor,
                    true,
                    l,
                ));
            }
        }
    }
}
