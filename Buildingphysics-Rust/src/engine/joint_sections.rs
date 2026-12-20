//! Additional idealised 2D sections. All lengths in metres, Y up.
use super::*;
#[derive(Deserialize)]
pub struct Product {
    pub id: String,
    pub affected: Vec<Kind>,
    pub name: String,
    pub url: String,
    pub values: Vec<(String, String, f64, String)>,
    de: String,
    it: String,
}
impl Product {
    pub fn description(&self, l: Lang) -> String {
        let values = self
            .values
            .iter()
            .map(|(key, op, x, u)| {
                format!(
                    "{key} {op} {} {u}",
                    l.num(*x, if x.fract() == 0. { 0 } else { 2 })
                )
            })
            .collect::<Vec<_>>()
            .join(" · ");
        format!("{} · {values} · {}", self.name, l.t(&self.de, &self.it))
    }
}
pub static PRODUCTS: std::sync::LazyLock<[Product; 3]> = std::sync::LazyLock::new(|| {
    serde_json::from_slice(include_bytes!("../../fixtures/Produkte.json")).unwrap()
});

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub windows: bool,
    pub doors: bool,
    pub products: Vec<String>,
    pub offset: f64,
    pub depth: f64,
    pub sight: f64,
    pub frame: usize,
    pub gap_curve: Option<usize>,
    pub seal_curve: Option<usize>,
    pub base: bool,
    pub ground_t: f64,
    pub ground_rh: f64,
    pub cantilever: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            windows: false,
            doors: false,
            products: vec![],
            offset: 0.1,
            depth: 0.08,
            sight: 0.075,
            frame: 999,
            gap_curve: None,
            seal_curve: None,
            base: false,
            ground_t: 10.,
            ground_rh: 90.,
            cantilever: false,
        }
    }
}
#[derive(Clone, Serialize)]
pub(super) enum Shape {
    Frame {
        offset: f64,
    },
    Installed {
        offset: f64,
        gap: f64,
        sight: f64,
        cover: f64,
        coat: f64,
        lining: f64,
        joint: usize,
        seal: usize,
    },
    Return,
    Threshold {
        floor: Arm,
        offset: f64,
        t: f64,
        rh: f64,
    },
    Base {
        t: f64,
        rh: f64,
    },
    Balcony {
        length: f64,
    },
}
pub(super) fn profile(c: &Case, q: &Line, a: &Arm, mats: &[Value]) -> Result<(Arm, Shape)> {
    use Kind::*;
    let s = c
        .ham_details
        .as_ref()
        .context("Detailannahmen fehlen / Specificare i dettagli")?;
    for id in &s.products {
        let item = PRODUCTS
            .iter()
            .find(|v| v.id == *id)
            .context("Produkt unbekannt / Prodotto sconosciuto")?;
        if item.affected.contains(&q.kind) {
            bail!("{} · {} / {}", item.name, item.de, item.it)
        }
    }
    match q.kind {
        Jamb | Head | Sill | DoorHead | DoorJamb | Threshold => {
            let door = matches!(q.kind, DoorHead | DoorJamb | Threshold);
            ensure!(
                if door { s.doors } else { s.windows },
                "Rahmen festlegen / Definire telaio"
            );
            let key = q.parts[1]
                .strip_prefix(if door { "T-" } else { "F-" })
                .context("Fenster / Finestra")?
                .parse::<u32>()?;
            let (_, o) = c.model.opening(key).context("Fenster / Finestra")?;
            let width: f64 = c
                .model
                .openings()
                .filter(|(_, v)| v.id == key)
                .map(|(_, v)| v.width())
                .sum();
            if !door && let Some(spec) = c.model.window_details.get(&key) {
                let offset = spec.recess / 1000.;
                let depth = spec.frame / 1000.;
                let gap = spec.gap / 1000.;
                let overlap = spec.overlap / 1000.;
                let sight = c
                    .parts
                    .get(&q.parts[1])
                    .and_then(|spec| spec.part.window.as_ref())
                    .map_or(s.sight, |win| win.frame_mm / 1000.);
                ensure!(
                    o.window()
                        && (0.06..=0.125).contains(&depth)
                        && offset >= 0.02
                        && offset + depth + 0.01 <= a.d + 1e-8
                        && (0.005..=0.03).contains(&gap)
                        && (0.0..=0.055).contains(&overlap)
                        && sight > overlap
                        && (0.015..=0.4).contains(&sight)
                        && 2. * (gap + sight) < width.min(o.height),
                    "Einbau prüfen / Verificare posa"
                );
                let dims = [spec.outside, spec.insulation, spec.core, spec.inside];
                ensure!(
                    !a.standard
                        && a.bands.len() == 4
                        && a.bands
                            .iter()
                            .zip(dims)
                            .all(|((w, _), mm)| (w * 1000. - mm).abs() <= 0.5),
                    "Planlagen abgleichen · Putz, Dämmung, Kern, Putz / Confrontare strati · intonaco, isolante, nucleo, intonaco"
                );
                let joint = s
                    .gap_curve
                    .filter(|i| *i < mats.len())
                    .context("Kennlinie Montagefuge fehlt / Curva giunto mancante")?;
                let seal = s
                    .seal_curve
                    .filter(|i| *i < mats.len())
                    .context("Kennlinie Dichtband fehlt / Curva nastro mancante")?;
                ensure!(s.frame < mats.len(), "Rahmenmaterial / Materiale telaio");
                // Plan D02/D03 (schichten.rs). D01 sill retains the mounting gap
                // but no reveal return. Hardware and sill flashing are excluded.
                let cover = if q.kind == Sill { 0. } else { gap + overlap };
                let coat = a.bands[0].0.min(cover * 0.46).min(0.009);
                let lining = if q.kind == Sill {
                    0.
                } else {
                    a.bands[3].0.min(gap + 0.010)
                };
                return Ok((
                    Arm {
                        d: depth,
                        bands: vec![(depth, s.frame)],
                        standard: false,
                    },
                    Shape::Installed {
                        offset,
                        gap,
                        sight,
                        cover,
                        coat,
                        lining,
                        joint,
                        seal,
                    },
                ));
            }
            ensure!(
                o.window() != door
                    && s.frame < mats.len()
                    && (0.02..=0.4).contains(&s.depth)
                    && (0.015..=0.4).contains(&s.sight)
                    && s.offset >= 0.
                    && s.offset + s.depth <= a.d + 1e-9
                    && 2. * s.sight < width.min(o.height),
                "Rahmenmaße prüfen / Verificare misure telaio"
            );
            Ok((
                Arm {
                    d: s.depth,
                    bands: vec![(s.depth, s.frame)],
                    standard: false,
                },
                if q.kind == Threshold {
                    ensure!(
                        s.base
                            && q.zones.len() == 1
                            && o.sill.abs() < 1e-6
                            && q.floor <= c.model.shell.ground
                            && (-30.0..=50.).contains(&s.ground_t)
                            && (1.0..=100.).contains(&s.ground_rh),
                        "Bodengleiche Schwelle mit Erdrand erforderlich / Serve soglia a filo su terreno"
                    );
                    let zone = q.zones[0];
                    let deck = c
                        .model
                        .deck_rows()
                        .into_iter()
                        .find(|r| r.from == zone && !r.top && r.to.is_none())
                        .context("Bodenplatte / Pavimento")?;
                    let floor = Arm::make(c, &c.model.slab_key(deck), mats, true)?;
                    Shape::Threshold {
                        floor,
                        offset: s.offset,
                        t: s.ground_t,
                        rh: s.ground_rh,
                    }
                } else {
                    Shape::Frame { offset: s.offset }
                },
            ))
        }
        Ground => {
            ensure!(
                s.base
                    && (-30.0..=50.).contains(&s.ground_t)
                    && (1.0..=100.).contains(&s.ground_rh),
                "Bodenrand festlegen / Definire il contatto col terreno"
            );
            ensure!(
                q.parts[1].starts_with("B-")
                    && !c
                        .model
                        .shell
                        .boundary
                        .buried
                        .iter()
                        .any(|id| q.parts[0] == format!("W-{id}")),
                "Erdberührte Wand / Parete interrata"
            );
            // Plan stores ground layers soil to room. Local depth runs downward.
            let b = Arm::make(c, &q.parts[1], mats, true)?;
            Ok((
                b,
                Shape::Base {
                    t: s.ground_t,
                    rh: s.ground_rh,
                },
            ))
        }
        Balcony => {
            ensure!(
                s.cantilever && q.parts.len() == 4 && q.parts[1].starts_with("D-"),
                "Durchgehende Platte bestätigen / Confermare soletta continua"
            );
            let b = Arm::make(c, &q.parts[1], mats, false)?;
            let plate = c
                .model
                .shell
                .bodies
                .iter()
                .find(|p| q.parts[3] == format!("P-{}", p.id) && p.kind == "slab")
                .context("Platte / Soletta")?;
            ensure!(
                (plate.depth - b.d).abs() < 0.00051
                    && plate.holes.is_empty()
                    && plate.pitch.abs() < 1e-6,
                "Plattendicke oder Aussparung prüfen / Verificare spessore o fori"
            );
            let f = c
                .model
                .faces
                .iter()
                .find(|f| f.outside() && q.parts[0] == format!("W-{}", f.wall))
                .context("Wand")?;
            let normal = f.outward.v().normalize();
            let p = glam::DVec2::new(q.a[0], q.a[1]);
            let v = glam::DVec2::new(q.b[0], q.b[1]) - p;
            // Intersect three outward rays with the actual Plan perimeter. Reject tapering slabs.
            let ray = |t: f64| -> Result<f64> {
                let start = p + t * v;
                let mut hits = vec![];
                for i in 0..plate.ring.len() {
                    let u = glam::DVec2::from(plate.ring[i]);
                    let edge = glam::DVec2::from(plate.ring[(i + 1) % plate.ring.len()]) - u;
                    let det = normal.perp_dot(edge);
                    if det.abs() < 1e-10 {
                        continue;
                    }
                    let k = (u - start).perp_dot(edge) / det;
                    let h = (u - start).perp_dot(normal) / det;
                    if k > 0. && (0.0..1.).contains(&h) {
                        hits.push(k)
                    }
                }
                ensure!(hits.len() == 1, "Plattenkontur / Profilo soletta");
                Ok(hits[0] - a.d / 2.)
            };
            let length = ray(0.5)?;
            ensure!(
                (0.05..=5.).contains(&length)
                    && (ray(0.01)? - length).abs() < 0.001
                    && (ray(0.99)? - length).abs() < 0.001,
                "Auskragung prüfen / Verificare aggetto"
            );
            Ok((b, Shape::Balcony { length }))
        }
        _ => bail!("Detail"),
    }
}
#[derive(Clone, Copy)]
enum Side {
    Room,
    Air(f64),
    ReturnAir,
    Soil(f64, f64),
}
pub(super) fn section(
    p: &Project,
    c: &Case,
    d: &Detail,
    mats: &[Value],
    shape: &Shape,
) -> Result<(Value, Vec<usize>)> {
    use Side::*;
    let a = &d.a;
    let b = &d.b;
    let m = &c.moisture;
    let step = (1. / m.nx as f64).clamp(0.02, 0.10);
    let mut xx = vec![0.];
    let mut edge = 0.;
    for (w, _) in &a.bands {
        edge += w;
        xx.push(edge);
    }
    let top = matches!(d.kind, Kind::Head | Kind::DoorHead);
    let mut yy = vec![0.];
    match *shape {
        Shape::Return => {
            // x from inside W1 to outside, y from exterior W2 into the room.
            xx = xx.into_iter().map(|x| a.d - x).collect();
            yy.extend([-1., a.d + 1.]);
            xx.push(a.d + 1.);
            let mut u = (a.d - b.d) * 0.5;
            xx.push(u);
            for (w, _) in &b.bands {
                u += w;
                xx.push(u);
            }
            let mut v = 0.;
            for (w, _) in &a.bands {
                v += w;
                yy.push(v);
            }
        }
        Shape::Threshold {
            ref floor, offset, ..
        } => {
            xx.extend([offset, offset + b.d, a.d + 1.]);
            yy.push(c.ham_details.as_ref().unwrap().sight);
            let mut y = 0.;
            for (w, _) in &floor.bands {
                y -= w;
                yy.push(y);
            }
        }
        Shape::Installed {
            offset,
            gap,
            sight,
            cover,
            coat,
            lining,
            ..
        } => {
            xx.extend([offset, offset + b.d]);
            if cover > 0. {
                xx.push(offset - 0.003);
            }
            let sign = if top { -1. } else { 1. };
            yy.extend([
                -sign,
                sign * gap,
                sign * (gap + sight),
                sign * cover,
                sign * (cover - coat),
                sign * lining,
            ]);
        }
        Shape::Frame { offset } => {
            xx.extend([offset, offset + b.d]);
            let sight = c.ham_details.as_ref().unwrap().sight;
            yy.extend(if top { [-sight, 1.] } else { [-1., sight] });
        }
        Shape::Base { .. } | Shape::Balcony { .. } => {
            xx.push(a.d + 1.);
            let mut y = 0.;
            for (w, _) in &b.bands {
                y -= w;
                yy.push(y)
            }
            yy.push(1.);
            if let Shape::Balcony { length } = *shape {
                xx.push(-length);
                yy.push(-b.d - 1.);
            }
        }
    }
    let axis = |v: Vec<f64>| super::super::thermal::subdivide(v, step);
    let mut x = axis(xx);
    let mut y = axis(yy);
    let nx = x.len() - 1;
    let ny = y.len() - 1;
    ensure!(
        nx * ny
            * (1 + m
                .hours
                .div_ceil(hygro::output_stride(m.hours, m.output_hours, nx * ny)))
            <= 2_000_000,
        "Ausgabe zu groß / Output troppo grande"
    );
    let mut cells = vec![None; nx * ny];
    let mut sides = vec![];
    let eq = |u: f64, v: f64| (u - v).abs() < 1e-8;
    for (j, ys) in y.windows(2).enumerate() {
        let cy = (ys[0] + ys[1]) * 0.5;
        for (i, xs) in x.windows(2).enumerate() {
            let cx = (xs[0] + xs[1]) * 0.5;
            let id = j * nx + i;
            let mut side = |f: usize, s: Side| sides.push((id, f, s));
            match *shape {
                Shape::Return => {
                    let left = (a.d - b.d) * 0.5;
                    let right = left + b.d;
                    if cy < a.d && (cx < a.d || cy > 0.) {
                        cells[id] = Some(a.at(if cy < 0. || (cx < a.d && a.d - cx < cy) {
                            a.d - cx
                        } else {
                            cy
                        }));
                        if i == 0 {
                            side(0, Room)
                        }
                        if cy < 0. && eq(xs[1], a.d) {
                            side(1, Air(90.))
                        }
                        if cx > a.d && eq(ys[0], 0.) {
                            side(2, ReturnAir)
                        }
                        if eq(ys[1], a.d) && (cx < left || cx > right) {
                            side(3, Room)
                        }
                    } else if cy > a.d && cx > left && cx < right {
                        cells[id] = Some(b.at(cx - left));
                        if eq(xs[0], left) {
                            side(0, Room)
                        }
                        if eq(xs[1], right) {
                            side(1, Room)
                        }
                    }
                }
                Shape::Threshold {
                    ref floor,
                    offset,
                    t,
                    rh,
                } => {
                    let end = offset + b.d;
                    if cy < 0. {
                        cells[id] = Some(floor.at(-cy));
                        if j == 0 {
                            side(2, Soil(t, rh))
                        }
                        if i == 0 {
                            side(0, Soil(t, rh))
                        }
                        if eq(ys[1], 0.) {
                            if cx < offset {
                                side(3, Air(0.))
                            } else if cx > end {
                                side(3, Room)
                            }
                        }
                    } else if cx > offset && cx < end {
                        cells[id] = Some(b.at(cx - offset));
                        if eq(xs[0], offset) {
                            side(0, Air(90.))
                        }
                        if eq(xs[1], end) {
                            side(1, Room)
                        }
                    }
                }
                Shape::Installed {
                    offset,
                    gap,
                    cover,
                    coat,
                    lining,
                    joint,
                    seal,
                    ..
                } => {
                    let end = offset + b.d;
                    let w = if top { -cy } else { cy };
                    let f = if top { 2 } else { 3 };
                    let edge = if top { -ys[0] } else { ys[1] };
                    let tilt = match d.kind {
                        Kind::Head => 180.,
                        Kind::Sill => 0.,
                        _ => 90.,
                    };
                    if w < 0. {
                        cells[id] = Some(a.at(cx));
                        if i == 0 {
                            side(0, Air(90.))
                        }
                        if i + 1 == nx {
                            side(1, Room)
                        }
                        if eq(edge, 0.) && cover == 0. && cx < offset {
                            side(f, Air(tilt))
                        }
                        if eq(edge, 0.) && lining == 0. && cx > end {
                            side(f, Room)
                        }
                    } else if cx < offset && w < cover {
                        cells[id] = Some(if cx > offset - 0.003 {
                            seal
                        } else if w > cover - coat {
                            a.bands[0].1
                        } else {
                            a.bands[1].1
                        });
                        if i == 0 {
                            side(0, Air(90.))
                        }
                        if eq(edge, cover) {
                            side(f, Air(tilt))
                        }
                    } else if cx > end && w < lining {
                        cells[id] = Some(a.bands[3].1);
                        if i + 1 == nx {
                            side(1, Room)
                        }
                        if eq(edge, lining) {
                            side(f, Room)
                        }
                    } else if cx > offset && cx < end {
                        cells[id] = Some(if w < gap { joint } else { b.at(cx - offset) });
                        if eq(xs[0], offset) && w > cover {
                            side(0, Air(90.))
                        }
                        if eq(xs[1], end) && w > lining {
                            side(1, Room)
                        }
                    }
                }
                Shape::Frame { offset } => {
                    let end = offset + b.d;
                    if (cy > 0.) == top {
                        cells[id] = Some(a.at(cx));
                        if i == 0 {
                            side(0, Air(90.))
                        }
                        if i + 1 == nx {
                            side(1, Room)
                        }
                        let f = if top { 2 } else { 3 };
                        if eq(ys[f - 2], 0.) {
                            if cx < offset {
                                side(
                                    f,
                                    Air(match d.kind {
                                        Kind::Head | Kind::DoorHead => 180.,
                                        Kind::Sill => 0.,
                                        _ => 90.,
                                    }),
                                )
                            } else if cx > end {
                                side(f, Room)
                            }
                        }
                    } else if cx > offset && cx < end {
                        cells[id] = Some(b.at(cx - offset));
                        if eq(xs[0], offset) {
                            side(0, Air(90.))
                        }
                        if eq(xs[1], end) {
                            side(1, Room)
                        }
                    }
                }
                Shape::Base { t, rh } => {
                    if cy < 0. {
                        cells[id] = Some(b.at(-cy));
                        if j == 0 {
                            side(2, Soil(t, rh))
                        }
                        if i == 0 {
                            side(0, Soil(t, rh))
                        }
                        if cx > a.d && eq(ys[1], 0.) {
                            side(3, Room)
                        }
                    } else if cx < a.d {
                        cells[id] = Some(a.at(cx));
                        if i == 0 {
                            side(0, Air(90.))
                        }
                        if eq(xs[1], a.d) {
                            side(1, Room)
                        }
                    }
                }
                Shape::Balcony { .. } => {
                    if cy < 0. && cy > -b.d {
                        cells[id] = Some(b.at(-cy));
                        if i == 0 {
                            side(0, Air(90.))
                        }
                        if eq(ys[1], 0.) {
                            if cx < 0. {
                                side(3, Air(0.))
                            } else if cx > a.d {
                                side(3, Room)
                            }
                        }
                        if eq(ys[0], -b.d) {
                            if cx < 0. {
                                side(2, Air(180.))
                            } else if cx > a.d {
                                side(2, Room)
                            }
                        }
                    } else if cx > 0. && cx < a.d {
                        cells[id] = Some(a.at(cx));
                        if eq(xs[0], 0.) {
                            side(0, Air(90.))
                        }
                        if eq(xs[1], a.d) {
                            side(1, Room)
                        }
                    }
                }
            }
        }
    }
    for grid in [&mut x, &mut y] {
        let start = grid[0];
        for v in grid {
            *v -= start;
        }
    }
    let used = hygro::compact(&mut cells, mats);
    let mut v = hygro::template(p, c, json!([x, y, [0., 1.]]), json!(cells), used)?;
    v["name"] = json!(format!("{} · {} · {}", p.name, c.name, d.kind.name(false)));
    v["is_3d"] = json!(false);
    v["gravity"] =
        json!(m.gravity && !matches!(d.kind, Kind::Jamb | Kind::DoorJamb | Kind::Partition));
    let defaults = v["boundaries"].clone();
    v["boundaries"] = json!(vec![defaults[2].clone(); 6]);
    let mut inside = vec![];
    for (id, f, s) in sides {
        let mut bc = defaults[1].clone();
        match s {
            Room => inside.push(id),
            ReturnAir => {
                bc = defaults[0].clone();
                bc["azimuth"] = json!(d.az[1]);
                bc["tilt"] = json!(90.);
            }
            Air(tilt) => {
                bc = defaults[0].clone();
                bc["azimuth"] = json!(d.az[0]);
                bc["tilt"] = json!(tilt);
            }
            Soil(t, rh) => {
                bc["kind"] = json!("Fixed");
                bc["t"] = json!(t);
                bc["rh"] = json!(rh);
            }
        }
        v["overrides"][(id * 6 + f).to_string()] = bc;
    }
    ensure!(!inside.is_empty(), "Innenrand / Bordo interno");
    Ok((v, inside))
}
