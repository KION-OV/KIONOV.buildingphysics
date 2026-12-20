//! Construction sections and measured line schedule for the energy envelope.
//! Coordinates in metres, exterior-to-interior layer order, local Y up.
//! A projected section is not a two-dimensional thermal calculation.
use super::*;
use crate::library::joints::{Kind, Line};
use glam::DVec2;
mod intersection;
mod locators;
mod raft;
pub use intersection::HeightSlice;
pub(crate) use intersection::{HEIGHT_TEXT_M, Intersection, Slice};
mod thermal;
pub(crate) mod wb;
pub use locators::Locator;
use static137::cladding::Placements;
use static137::review::joint::{placement, plinth};
pub use thermal::{Limit, Reference};

#[derive(Serialize)]
pub struct Schedule {
    pub schema: &'static str,
    pub model: String,
    pub revision: String,
    pub variant: String,
    pub issues: Vec<String>,
    pub details: Vec<Section>,
    pub lines: Vec<Occurrence>,
    pub positions: Vec<Locator>,
}
#[derive(Serialize)]
pub struct Occurrence {
    pub id: String,
    pub detail: String,
    pub key: String,
    pub type_hash: String,
    pub location_hash: String,
    pub line: Line,
    pub zones: Vec<String>,
    pub surfaces: Vec<String>,
}
#[derive(Serialize)]
pub struct Section {
    pub code: String,
    pub name: String,
    pub kind: Kind,
    pub key: String,
    pub example: bool,
    pub note: Vec<String>,
    pub parts: Vec<String>,
    pub length: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<HeightSlice>,
    pub psi: Option<f64>,
    pub source: String,
    pub count: usize,
    pub shapes: Vec<Shape>,
    pub layers: Vec<Band>,
    pub dimensions: Vec<Measure>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub limits: Vec<Limit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<Reference>,
}
#[derive(Serialize)]
pub struct Band {
    pub id: String,
    pub source: String,
    pub name: String,
    pub mm: f64,
    pub conductivity: Option<f64>,
    pub parallel: Option<(String, f64, f64)>,
    #[serde(skip_serializing_if = "skip_flag")]
    pub extra: bool,
    #[serde(skip_serializing_if = "skip_flag")]
    pub excluded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
}
fn skip_flag(value: &bool) -> bool {
    !*value
}
#[derive(Serialize)]
pub struct Measure {
    pub a: Pt,
    pub b: Pt,
    pub mm: f64,
}
fn p(x: f64, y: f64) -> Pt {
    Pt { x, y }
}
fn band_layer(lambda: f64) -> &'static str {
    if lambda <= 0.08 {
        "KH-INSULATION"
    } else if lambda <= 0.3 {
        "KH-LIGHT"
    } else {
        "KH-CORE"
    }
}

impl Section {
    fn warning(&mut self, s: &str) {
        if !self.note.iter().any(|m| m == s) {
            self.note.push(s.into());
        }
    }
    fn poly(&mut self, layer: &'static str, points: Vec<Pt>, closed: bool, label: &str, key: &str) {
        if points.len() < 2 || !points.iter().all(|v| v.v().is_finite()) {
            return;
        }
        let anchor = (points.iter().map(|q| q.v()).sum::<DVec2>() / points.len() as f64).into();
        self.shapes.push(Shape {
            floor: 0,
            layer,
            points,
            closed,
            label: label.into(),
            key: key.into(),
            anchor,
        });
    }
    fn rect(
        &mut self,
        layer: &'static str,
        x0: f64,
        x1: f64,
        y0: f64,
        y1: f64,
        name: &str,
        key: &str,
    ) {
        if x1 - x0 > 1e-6 && y1 - y0 > 1e-6 {
            self.poly(
                layer,
                vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)],
                true,
                name,
                key,
            );
        }
    }
    fn measure(&mut self, a: Pt, b: Pt) {
        let mm = a.v().distance(b.v()) * 1000.;
        if mm < 0.1 {
            return;
        }
        self.dimensions.push(Measure { a, b, mm });
        let key = self.code.clone();
        let label = if (mm - mm.round()).abs() < 1e-5 {
            format!("{mm:.0}")
        } else {
            format!("{mm:.1}").replace('.', ",")
        };
        self.poly("KH-DIM", vec![a, b], false, &label, &key);
        let d = (b.v() - a.v()).normalize() * 0.012;
        let s = d + d.perp();
        for pt in [a, b] {
            self.poly(
                "KH-TICK",
                vec![(pt.v() - s).into(), (pt.v() + s).into()],
                false,
                "",
                &key,
            );
        }
    }
    fn arm(
        &mut self,
        c: &Case,
        key: &str,
        prefix: &str,
        l: Lang,
        placed: &Placements<'_>,
    ) -> Vec<Band> {
        if let Some(spec) = c.parts.get(key) {
            let mut bands = vec![];
            for (i, ply) in spec.part.layers.iter().enumerate() {
                let Some(m) = spec.materials.get(&ply.material) else {
                    continue;
                };
                let parallel = ply.parallel.as_ref().and_then(|b| {
                    spec.materials
                        .get(&b.material)
                        .map(|a| (a.name.clone(), b.fraction, a.lambda))
                });
                bands.push(Band {
                    id: format!("{prefix}{}", i + 1),
                    source: spec.part.key(),
                    name: m.name.clone(),
                    mm: ply.mm,
                    conductivity: Some(m.lambda),
                    parallel,
                    extra: false,
                    excluded: false,
                    limit: None,
                    material: None,
                });
            }
            if !bands.is_empty() {
                if let Some(id) = key.strip_prefix("W-").and_then(|v| v.parse::<u32>().ok()) {
                    if !c.model.free_depth
                        && c.model.faces.iter().any(|f| {
                            f.wall == id && (f.thickness * 1000. - spec.part.width()).abs() > 0.51
                        })
                    {
                        self.warning(l.t(
                            "Plan- und Aufbaudicke weichen ab.",
                            "Spessore in pianta diverso dalla stratigrafia.",
                        ));
                    }
                }
                return self
                    .arm_with_limit(c, key, prefix, l, placed)
                    .unwrap_or(bands);
            }
        }
        let wall = key
            .strip_prefix("W-")
            .or_else(|| key.strip_prefix("I-"))
            .and_then(|s| s.parse::<u32>().ok())
            .and_then(|id| c.model.faces.iter().find(|f| f.wall == id));
        if let Some(f) = wall {
            self.warning(l.t(
                "Nur Planstärke bekannt. Schichten ergänzen.",
                "Solo spessore di pianta. Completare gli strati.",
            ));
            return vec![Band {
                id: format!("{prefix}1"),
                source: key.into(),
                name: l.t("Planstärke", "Spessore di pianta").into(),
                mm: f.thickness * 1000.,
                conductivity: None,
                parallel: None,
                extra: false,
                excluded: false,
                limit: None,
                material: None,
            }];
        }
        self.warning(l.t(
            "Aufbau noch nicht zugewiesen.",
            "Stratigrafia da assegnare.",
        ));
        vec![]
    }
    fn draw(&mut self, bands: Vec<Band>, f: impl Fn(f64, f64) -> Vec<Pt>) {
        let mut d = 0.;
        for band in bands {
            let end = d + band.mm / 1000.;
            let layer = if band.excluded {
                "KH-CLADDING"
            } else {
                band.conductivity.map_or("KH-OPEN", band_layer)
            };
            if let Some(key) = &band.limit {
                self.edge(f(d, d), key);
            }
            let pts = f(d, end);
            self.poly(layer, pts, true, &band.id, &band.source);
            self.layers.push(band);
            d = end;
        }
    }
    fn standing(&mut self, bands: Vec<Band>, start: f64, end: f64) {
        self.standing_at(bands, start, end, 0.);
    }
    fn standing_at(&mut self, bands: Vec<Band>, start: f64, end: f64, offset: f64) {
        self.draw(bands, |x, y| {
            let (x, y) = (x + offset, y + offset);
            vec![p(x, start), p(y, start), p(y, end), p(x, end)]
        });
    }
    fn horizontal(&mut self, bands: Vec<Band>, start: f64, end: f64, y: f64, sign: f64) {
        self.draw(bands, |a, b| {
            vec![
                p(start, y + a * sign),
                p(end, y + a * sign),
                p(end, y + b * sign),
                p(start, y + b * sign),
            ]
        });
    }
    fn sloping_roof(
        &mut self,
        cut: crate::junctions::RoofCut,
        a: Vec<Band>,
        b: Vec<Band>,
        w: f64,
        depth: f64,
        span: f64,
        l: Lang,
    ) {
        let run = w + 0.52;
        let to_axis = 0.5 * (w + thermal::added(&a));
        let base_depth = depth - thermal::added(&b);
        let height = |x: f64| cut.level(x - to_axis);
        let cos = cut.pitch.to_radians().cos();
        let ridge = cut.ridge().map(|x| x + to_axis);
        let bottom = height(0.)
            .min(height(w))
            .min(ridge.filter(|&x| x > 0. && x < w).map_or(0., height))
            - span;
        let top = |left: f64, right: f64, d: f64| {
            let mut pts = vec![p(left, height(left) + d)];
            if let Some(x) = ridge.filter(|&x| x > left + 1e-8 && x < right - 1e-8) {
                pts.push(p(x, height(x) + d));
            }
            pts.push(p(right, height(right) + d));
            pts
        };
        self.draw(a, |x, y| {
            let mut pts = top(x, y, 0.);
            pts.extend([p(y, bottom), p(x, bottom)]);
            pts
        });
        self.draw(b, |x, y| {
            let mut pts = top(0., run, (depth - x) / cos);
            pts.extend(top(0., run, (depth - y) / cos).into_iter().rev());
            pts
        });
        self.measure(p(0., bottom - 0.06), p(w, bottom - 0.06));
        self.measure(
            p(run + 0.06, height(run)),
            p(run + 0.06, height(run) + depth / cos),
        );
        let apparent = cut.gradient().atan().to_degrees();
        let name = if apparent.abs() < 1e-6 {
            l.t("Ortgang", "Bordo laterale")
        } else if (apparent.abs() - cut.pitch.abs()).abs() < 1e-6 && apparent > 0. {
            l.t("Traufe", "Gronda")
        } else {
            l.t("Dachrand", "Bordo tetto")
        };
        self.name = name.into();
        self.note.push(format!(
            "{} {}°   /   {} {}°   /   {} {} mm   /   {} {} mm",
            l.t("Dach", "Falda"),
            l.num(cut.pitch.abs(), 1),
            l.t("Schnitt", "Sezione"),
            l.num(apparent, 1),
            l.t("Aufbau", "Spessore"),
            l.num(depth * 1000., 1),
            l.t("Lotrechtes Maß", "Quota verticale"),
            l.num(depth * 1000. / cos, 1)
        ));
        if (base_depth - cut.depth).abs() > 0.002 {
            self.warning(l.t(
                "Dachaufbau und Planstärke weichen ab.",
                "Spessore del tetto diverso dal disegno.",
            ));
        }
        self.warning(l.t(
            "Schnitt in Kantenmitte. Dachüberstand und Abschluss prüfen.",
            "Sezione a metà bordo. Verificare sporto e finitura.",
        ));
    }
    fn geometry(
        &mut self,
        c: &Case,
        line: &Line,
        l: Lang,
        example: bool,
        placed: &Placements<'_>,
        profile: Option<&placement::Profile>,
        crossing: Option<&Intersection>,
        base: Option<&plinth::Site>,
    ) {
        use Kind::*;
        let common = crossing.map(|q| {
            let mut section = line.clone();
            section.kind = Reentrant;
            section.angle = Some(270.);
            section.parts = q.arms.to_vec();
            section
        });
        let line = common.as_ref().unwrap_or(line);
        let Some(wall) = line.parts.first() else {
            return;
        };
        let a = self.arm(c, wall, "A", l, placed);
        let extension = thermal::added(&a);
        let outer = thermal::outside(&a);
        let depth = |v: &[Band]| v.iter().map(|b| b.mm / 1000.).sum::<f64>();
        let w = depth(&a);
        if w < 0.001 {
            return;
        }
        let span = (w + 0.32).max(0.62);
        if matches!(
            line.kind,
            Head | Jamb | Sill | DoorHead | DoorJamb | Threshold
        ) {
            let up = matches!(line.kind, Sill | Threshold);
            let dir = if up { -1. } else { 1. };
            let mut pending = None;
            if let Some(site) = base.filter(|_| line.kind == Threshold) {
                let slab = self.arm(c, &site.key, "B", l, placed);
                if site.joint.spec.continuous || site.joint.spec.door_support.is_some() {
                    pending = Some((site, slab));
                } else {
                    self.raft(site, slab, w, None, l);
                }
            } else {
                self.standing(a, 0., dir * span);
                self.measure(p(0., dir * (span + 0.06)), p(w, dir * (span + 0.06)));
            }
            let Some(other) = line.parts.get(1) else {
                return;
            };
            let id = other.split_once('-').and_then(|x| x.1.parse::<u32>().ok());
            let pose = id.and_then(|id| c.model.window_details.get(&id));
            let win = c.parts.get(other).and_then(|s| s.part.window.as_ref());
            let door = matches!(line.kind, DoorHead | DoorJamb | Threshold);
            let ham = c
                .ham_details
                .as_ref()
                .filter(|v| if door { v.doors } else { v.windows });
            let mount = if let Some(profile) = profile {
                match profile.resolve(c, line, w - extension, l) {
                    Ok(m) => {
                        self.example |= m.assumed;
                        let origin = m.label(l);
                        if !self.note.contains(&origin) {
                            self.note.push(origin);
                        }
                        self.note.push(format!(
                            "{} {} mm   /   Uf {} W/(m²K)",
                            l.t("Sichtbar", "Visibile"),
                            l.num(1000. * m.visible_m, 1),
                            l.num(m.uf, 3)
                        ));
                        self.note.push(format!(
                            "λ {} / {}   {} / {} W/(mK)",
                            l.t("Fuge", "giunto"),
                            l.t("Laibung", "spalletta"),
                            l.num(m.gap_lambda, 4),
                            l.num(m.lining_lambda, 4)
                        ));
                        Some(m)
                    }
                    Err(e) => {
                        self.warning(&format!("{e:#}"));
                        return;
                    }
                }
            } else {
                None
            };
            let sight = mount
                .as_ref()
                .map(placement::Mount::actual_m)
                .or_else(|| win.map(|v| v.frame_mm / 1000.))
                .or_else(|| ham.map(|h| h.sight));
            let install = if let Some(m) = &mount {
                Some((m.x_m, m.depth_m, m.gap_m, m.cover_m))
            } else if let Some(spec) = pose {
                Some((
                    spec.recess / 1000.,
                    spec.frame / 1000.,
                    spec.gap / 1000.,
                    spec.overlap / 1000.,
                ))
            } else if let Some(h) = ham {
                self.warning(l.t(
                    "Einbaulage laut Anschlussannahmen. Montagefuge offen.",
                    "Posa da ipotesi del nodo. Giunto da specificare.",
                ));
                Some((h.offset, h.depth, 0., 0.))
            } else if example {
                self.example = true;
                self.warning(l.t(
                    "Beispiel für Einbau und Montagefuge. Mit Werkplanung abgleichen.",
                    "Esempio di posa e giunto. Verificare con il progetto esecutivo.",
                ));
                Some(((0.5 * (w - extension) - 0.04).max(0.), 0.08, 0.012, 0.))
            } else {
                None
            };
            let Some((x, d, g, cover)) = install else {
                self.warning(l.t(
                    "Einbaulage, Rahmentiefe und Fuge fehlen.",
                    "Mancano posizione di posa, profondità e giunto.",
                ));
                return;
            };
            // Recess remains measured from the outer face in the source model.
            let recess = x;
            let x = x + extension;
            let h = sight.unwrap_or(if example { 0.075 } else { 0. });
            if d <= 0.
                || recess < 0.
                || x + d > w + 1e-6
                || h <= 0.
                || g < 0.
                || cover < 0.
                || cover >= h
            {
                self.warning(l.t(
                    "Einbaumaße oder Rahmenansicht prüfen.",
                    "Verificare le misure di posa o del telaio.",
                ));
                return;
            }
            if let Some((site, slab)) = pending {
                if mount.is_none() {
                    self.warning(l.t(
                        "Für den Plattenrand das Schwellenprofil und das Auflager angeben.",
                        "Per il bordo della platea indicare profilo della soglia e appoggio.",
                    ));
                    return;
                }
                if !self.raft(site, slab, w, Some((x, x + d)), l) {
                    return;
                }
            }
            let (y0, y1) = if up { (g, g + h) } else { (-g - h, -g) };
            self.rect("KH-FRAME", x, x + d, y0, y1, "F", other);
            self.rect(
                "KH-JOINT",
                x,
                x + d,
                (-dir * g).min(0.),
                (-dir * g).max(0.),
                "J",
                other,
            );
            if cover > 0. || mount.is_some() {
                let edge = -dir * (cover + g);
                if outer >= x {
                    self.warning(l.t(
                        "Rahmenüberdeckung an der Hinterlüftung prüfen.",
                        "Verificare il sormonto sul telaio presso lo strato ventilato.",
                    ));
                }
                self.rect(
                    "KH-INSULATION",
                    outer,
                    x,
                    edge.min(0.),
                    edge.max(0.),
                    "U",
                    other,
                );
            }
            let center = x + d / 2.;
            let start = -dir * (g + h);
            self.poly(
                if door { "KH-DOOR" } else { "KH-WINDOW" },
                vec![p(center, start), p(center, start - dir * 0.24)],
                false,
                "",
                other,
            );
            self.measure(p(x, start - dir * 0.31), p(x + d, start - dir * 0.31));
            self.measure(p(w + 0.07, y0), p(w + 0.07, y1));
            self.measure(
                p(extension, -dir * (g + h + 0.16)),
                p(x, -dir * (g + h + 0.16)),
            );
            if extension > 0. {
                self.note.push(format!(
                    "{} {} mm",
                    l.t(
                        "Einbaumaß ab Modellkante. Vorgesetzt",
                        "Posa dal bordo del modello. Rivestimento aggiunto"
                    ),
                    l.num(extension * 1000., 2)
                ));
            }
            self.note.push(format!(
                "{} {} mm   /   {} {} mm",
                l.t("Fuge", "Giunto"),
                l.num(g * 1000., 1),
                l.t("Überdeckung", "Sormonto"),
                l.num(cover * 1000., 1)
            ));
            return;
        }
        let b = if let Some(key) = line.parts.get(1) {
            self.arm(c, key, "B", l, placed)
        } else {
            vec![]
        };
        let d = depth(&b);
        match line.kind {
            Corner | Reentrant => {
                let angle = line.angle.unwrap_or(0.).to_radians();
                let (s, k) = angle.sin_cos();
                if s.abs() < 1e-4 || d < 0.001 {
                    self.warning(l.t("Eckgeometrie prüfen.", "Verificare geometria angolare."));
                    self.standing(a, 0., span);
                    return;
                }
                let inner = DVec2::new((d + k * w) / s, w);
                // Between the two cut-offs a portion of the mitre separates
                // the thermally active body from the ventilated cladding.
                self.return_edge(
                    (inner * (outer / w)).into(),
                    (inner * (thermal::outside(&b) / d)).into(),
                );
                let u = DVec2::new(k, s);
                let v = DVec2::new(s, -k);
                let ext = span.max(inner.length() + 0.26);
                self.draw(a, |x, y| {
                    vec![
                        (inner * (x / w)).into(),
                        p(ext, x),
                        p(ext, y),
                        (inner * (y / w)).into(),
                    ]
                });
                self.draw(b, |x, y| {
                    vec![
                        (inner * (x / d)).into(),
                        (u * ext + v * x).into(),
                        (u * ext + v * y).into(),
                        (inner * (y / d)).into(),
                    ]
                });
                if let Some(join) = crossing {
                    let inner = self.arm(c, &join.arms[2], "C", l, placed);
                    let width = depth(&inner);
                    let x1 = -d;
                    let x0 = x1 - span;
                    let low = 0.5 * (w - width);
                    let high = 0.5 * (w + width);
                    if width >= w || width <= 0. || extension.abs() > 1e-8 {
                        self.warning(l.t(
                            "Lage der Innenwand im Eckanschluss prüfen.",
                            "Verificare il tramezzo nel nodo d’angolo.",
                        ));
                    } else {
                        if join.outside_at_start {
                            self.horizontal(inner, x0, x1, low, 1.);
                        } else {
                            self.horizontal(inner, x0, x1, high, -1.);
                        }
                        self.measure(p(x0 - 0.058, low), p(x0 - 0.058, high));
                        if self.span.is_none() {
                            self.warning(l.t(
                                "Einspringende Ecke und Innenwand sind ein gemeinsamer Schnitt. Den gemeinsamen ψ-Wert nur einmal ansetzen.",
                                "Angolo rientrante e tramezzo nella stessa sezione. Contare una sola volta il valore ψ comune.",
                            ));
                        }
                    }
                }
                self.measure(p(ext + 0.065, 0.), p(ext + 0.065, w));
                self.measure(
                    (u * (ext + 0.065)).into(),
                    (u * (ext + 0.065) + v * d).into(),
                );
                self.note.push(format!(
                    "{} {}°   /   {}",
                    l.t("Innenwinkel", "Angolo interno"),
                    l.num(angle.to_degrees(), 1),
                    l.t(
                        "Schichtanschluss schematisch.",
                        "Raccordo strati schematico."
                    )
                ));
            }
            Roof | Ground | Exposed | Step => {
                if let Some(cut) = c.roof_cut(line).filter(|v| v.pitch.abs() > 1e-6 && d > 0.) {
                    self.sloping_roof(cut, a, b, w, d, span, l);
                    return;
                }
                let high = matches!(line.kind, Roof | Step);
                let sign = if high { -1. } else { 1. };
                let len = w + 0.52;
                self.standing(a, 0., span * sign);
                if let Some(site) = base.filter(|_| line.kind == Ground) {
                    self.raft(site, b, w, None, l);
                    self.measure(p(0., span + 0.06), p(w, span + 0.06));
                    return;
                }
                self.horizontal(b, 0., len, -sign * d, sign);
                self.measure(p(0., sign * (span + 0.06)), p(w, sign * (span + 0.06)));
                self.measure(p(len + 0.06, -sign * d), p(len + 0.06, 0.));
                if line.kind == Roof
                    && c.model
                        .shell
                        .roof(line.floor)
                        .is_some_and(|r| r.pitch.abs() > 1e-6)
                {
                    self.warning(l.t(
                        "Dachkante unvollständig. Neigung und Aufbau ergänzen.",
                        "Bordo incompleto. Specificare pendenza e strati.",
                    ));
                }
                if line.kind == Ground {
                    self.warning(l.t(
                        "Erdanschluss, Abdichtung und Gelände ergänzen.",
                        "Completare attacco a terra, impermeabilizzazione e terreno.",
                    ));
                }
            }
            Seam => {
                let off = extension - thermal::added(&b);
                self.return_edge(p(outer, 0.), p(off + thermal::outside(&b), 0.));
                self.standing(a, -span, 0.);
                self.standing_at(b, 0., span, off);
                self.measure(p(0., -span - 0.06), p(w, -span - 0.06));
                self.measure(p(off, span + 0.06), p(d + off, span + 0.06));
            }
            Partition | Slab | Balcony => {
                let upper = line.parts.iter().skip(2).find(|key| key.starts_with("W-"));
                let c_arm = upper
                    .filter(|k| {
                        c.parts.assignments.get(*k) != c.parts.assignments.get(wall)
                            || placed.get(k).map(|p| &p.key) != placed.get(wall).map(|p| &p.key)
                    })
                    .map(|k| self.arm(c, k, "C", l, placed));
                let off = c_arm.as_ref().map_or(0., |v| extension - thermal::added(v));
                let w2 = c_arm.as_ref().map_or(w, |v| depth(v) + off);
                if let Some(other) = c_arm {
                    self.return_edge(p(outer, 0.), p(off + thermal::outside(&other), 0.));
                    self.standing(a, -span, 0.);
                    self.standing_at(other, 0., span, off);
                    self.measure(p(off, span + 0.055), p(w2, span + 0.055));
                } else {
                    self.standing(a, -span, span);
                }
                let len = w.max(w2) + 0.48;
                let start = w.max(w2);
                self.horizontal(b, start, len, d / 2., -1.);
                self.measure(p(0., -span - 0.06), p(w, -span - 0.06));
                self.measure(p(len + 0.06, -d / 2.), p(len + 0.06, d / 2.));
                if line.kind == Balcony {
                    if let Some(pkey) = line.parts.iter().find(|k| k.starts_with("P-")) {
                        if let Some(plate) = c
                            .model
                            .shell
                            .bodies
                            .iter()
                            .find(|v| format!("P-{}", v.id) == *pkey)
                        {
                            self.rect(
                                "KH-OPEN",
                                -0.52,
                                0.,
                                -plate.depth / 2.,
                                plate.depth / 2.,
                                "P",
                                pkey,
                            );
                            self.measure(p(-0.58, -plate.depth / 2.), p(-0.58, plate.depth / 2.));
                        }
                    }
                    self.warning(l.t(
                        "Kragplattenanschluss und thermische Trennung festlegen.",
                        "Definire l’attacco dello sbalzo e il taglio termico.",
                    ));
                }
                if line.kind == Partition && line.angle.is_some_and(|x| (x - 90.).abs() > 0.05) {
                    self.warning(l.t(
                        "Innenwand im Schnitt abgewickelt. Winkel im Plan prüfen.",
                        "Tramezzo in sezione sviluppata. Verificare angolo in pianta.",
                    ));
                }
                if (w2 - w).abs() > 1e-8 || off.abs() > 1e-8 {
                    self.warning(l.t(
                        "Stärke wechselt. Versatz im Plan prüfen.",
                        "Cambio di spessore. Verificare disassamento.",
                    ));
                }
            }
            _ => unreachable!(),
        }
    }
}

/// Common type numbers for worksheets, thermal checks and all plan formats.
/// Persist explicit checks by construction fingerprint, never by sequence number.
pub(crate) struct Identity {
    pub code: String,
    pub token: String,
    pub place: String,
    pub parts: Vec<String>,
    pub index: usize,
    pub crossing: Option<Intersection>,
    pub slice: Option<Slice>,
    pub base: Option<plinth::Site>,
}
pub(crate) fn identities(
    c: &Case,
    j: &crate::junctions::Inventory,
    settings: Option<&static137::Settings>,
) -> Vec<Identity> {
    let survey = settings.map(|s| &s.audit.joints);
    let mut bases = settings
        .map(|s| plinth::bind(c, &j.graph.lines, s))
        .unwrap_or_default();
    let mut groups = BTreeMap::<String, usize>::new();
    let mut linked = intersection::linked(c, &j.graph.lines);
    let mut slices = intersection::partial(c, &j.graph.lines);
    j.graph
        .lines
        .iter()
        .zip(j.keys.iter())
        .enumerate()
        .map(|(i, (line, key))| {
            let crossing = linked.remove(&i);
            let slice = slices.remove(&i);
            let slab = bases.remove(&i);
            let position = line
                .parts
                .iter()
                .filter_map(|s| s.strip_prefix("F-").and_then(|v| v.parse::<u32>().ok()))
                .find_map(|id| c.model.window_details.get(&id));
            let mut parts = crossing
                .as_ref()
                .or_else(|| slice.as_ref()?.branch.as_ref())
                .map(|q| q.arms.as_slice())
                .unwrap_or(&line.parts)
                .iter()
                .map(|k| c.parts.assignments.get(k).unwrap_or(k).clone())
                .collect::<Vec<_>>();
            if let Some(b) = &slab
                && line.kind == Kind::Threshold
            {
                parts.push(b.joint.assembly.clone());
            }
            let base = store::fingerprint(&(&key, &parts, position, &c.ham_details));
            let current = if let Some(cut) = &slice {
                cut.token(&base, line, &j.graph.lines, c)
            } else if let Some(link) = &crossing {
                store::fingerprint(&("KH-intersection/1", base, link.outside_at_start))
            } else if let Some(spec) = survey.and_then(|s| placement::lookup(s, line)) {
                let installed = line
                    .parts
                    .get(1)
                    .and_then(|v| v.split_once('-'))
                    .and_then(|(_, n)| n.parse::<u32>().ok())
                    .and_then(|k| c.model.window_details.get(&k));
                store::fingerprint(&("KH-mount/1", base, spec, installed))
            } else {
                base
            };
            let current = if let Some(v) = &slab {
                store::fingerprint(&("KH-raft/1", current, &v.joint))
            } else {
                current
            };
            let n = groups.len();
            let seq = *groups.entry(current.clone()).or_insert(n);
            let family = match line.kind {
                Kind::Corner | Kind::Reentrant | Kind::Seam | Kind::Partition => 9,
                Kind::Roof
                | Kind::Ground
                | Kind::Slab
                | Kind::Step
                | Kind::Exposed
                | Kind::Balcony => 10,
                Kind::Head | Kind::Sill | Kind::Jamb => 11,
                _ => 12,
            };
            let place = store::fingerprint(&("KH-place/1", &current, line, &line.parts));
            Identity {
                code: format!("KH-{family:02}-{:03}", seq + 1),
                token: current,
                place,
                index: seq,
                crossing,
                slice,
                base: slab,
                parts,
            }
        })
        .collect()
}
pub fn derive(s: &Study, idx: usize, inv: &Inventory, l: Lang) -> Schedule {
    let c = &s.project.cases[idx];
    let config = static137::Settings::for_case(&s.project, c);
    let model = static137::adjacent::thermal(c, &config);
    let c = model.as_ref();
    let example = config.example && s.project.sample;
    let demo_values = example && !config.audit.joints.conservative;
    let placed = Placements::new(c, Some(&config));
    let j = c.junctions_for(Some(&config));
    let ids = identities(c, &j, Some(&config));
    let mut report = Schedule {
        schema: "kionov.klimahaus.details/1",
        model: inv.fingerprint.clone(),
        revision: inv.revision.clone(),
        variant: c.name.clone(),
        issues: j.graph.issues,
        details: vec![],
        lines: vec![],
        positions: vec![],
    };
    for (i, ((line, key), id)) in j.graph.lines.into_iter().zip(j.keys).zip(ids).enumerate() {
        let index = id.index;
        if index == report.details.len() {
            let parts = id.parts;
            let (psi, origin, mut source) =
                static137::review::joint::conductance(c, &key, &line, demo_values);
            let demo = origin == static137::review::joint::Origin::Demo;
            if source.is_empty() && psi.is_some() {
                source = origin.label(l).into();
            }
            let mut section = Section {
                code: id.code,
                name: line.kind.name(l == Lang::It).into(),
                kind: line.kind,
                key: key.clone(),
                example: demo,
                note: vec![],
                parts,
                length: 0.,
                span: id.slice.as_ref().map(Slice::heights),
                psi,
                source,
                count: 0,
                shapes: vec![],
                layers: vec![],
                dimensions: vec![],
                limits: vec![],
                references: vec![],
            };
            section.geometry(
                c,
                &line,
                l,
                example,
                &placed,
                placement::lookup(&config.audit.joints, &line),
                id.crossing
                    .as_ref()
                    .or_else(|| id.slice.as_ref()?.branch.as_ref()),
                id.base.as_ref(),
            );
            section.height_labels(i, &line, l);
            section
                .shapes
                .sort_by_key(|s| matches!(s.layer, "KH-THERMAL" | "KH-RETURN"));
            if section.shapes.is_empty() {
                section.warning(l.t("Geometrie ergänzen.", "Aggiungere geometria."));
            }
            report.details.push(section);
        }
        let g = &mut report.details[index];
        g.reference(
            &config.audit.joints,
            &id.token,
            &id.place,
            &format!("J-{:04}", i + 1),
        );
        let proof = config
            .audit
            .joints
            .places
            .get(&id.place)
            .or_else(|| config.audit.joints.types.get(&id.token));
        if proof.is_some_and(|d| d.omit_resolved) {
            g.warning(l.t(
                "A.11 · ψ und Länge vor Prüfung. Bilanz siehe A11.csv.",
                "A.11 · ψ e lunghezza prima della verifica. Bilancio in A11.csv.",
            ));
        }
        g.length += line.metres;
        g.count += 1;
        let zones = line
            .zones
            .iter()
            .map(|i| c.model.zones[*i].id.clone())
            .collect();
        report.lines.push(Occurrence {
            id: format!("J-{:04}", i + 1),
            detail: g.code.clone(),
            type_hash: id.token,
            location_hash: id.place,
            key,
            zones,
            surfaces: line.parts.clone(),
            line,
        });
    }
    report.positions = locators::sheets(inv, &report, l);
    report
}

pub fn export(sub: &Path, s: &Study, idx: usize, inv: &Inventory, l: Lang) -> Result<()> {
    export_indexed(sub, s, idx, inv, l).map(drop)
}

pub(super) fn export_indexed(
    sub: &Path,
    s: &Study,
    idx: usize,
    inv: &Inventory,
    l: Lang,
) -> Result<crate::pdf::plans::PageNumbers> {
    let d = derive(s, idx, inv, l);
    let root = sub.join("Anschluesse");
    fs::create_dir(&root)?;
    fs::write(
        root.join("Anschluesse.json"),
        serde_json::to_vec_pretty(&d)?,
    )?;
    let mut writer = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(root.join("Anschlussliste.csv"))?;
    writer.write_record([
        "ID",
        "Detail",
        "Typ / Tipo",
        "Ebene / Piano",
        "Bauteile / Elementi",
        "m",
        "ψ W/(mK)",
        "H W/K",
        "Quelle / Fonte",
        "X1",
        "Y1",
        "Z1",
        "X2",
        "Y2",
        "Z2",
        "Schlüssel / Chiave",
    ])?;
    let map: BTreeMap<_, _> = d.details.iter().map(|e| (&e.code, e)).collect();
    for event in &d.lines {
        let line = &event.line;
        let sec = map[&event.detail];
        let mut row = vec![
            event.id.clone(),
            event.detail.clone(),
            sec.name.clone(),
            line.floor.to_string(),
            line.parts.join(" | "),
            l.num(line.metres, 6),
            sec.psi.map(|v| l.num(v, 5)).unwrap_or_default(),
            sec.psi
                .map(|v| l.num(v * line.metres, 6))
                .unwrap_or_default(),
            sec.source.clone(),
        ];
        row.extend(line.a.into_iter().chain(line.b).map(|v| l.num(v, 6)));
        row.push(event.key.clone());
        writer.write_record(row)?;
    }
    writer.flush()?;
    thermal::write(&root, &d, l)?;
    for sheet in &d.positions {
        views::files(&root, &sheet.code, &sheet.shapes.iter().collect::<Vec<_>>())?;
    }
    for sec in &d.details {
        if !sec.shapes.is_empty() {
            views::files(&root, &sec.code, &sec.shapes.iter().collect::<Vec<_>>())?;
        }
    }
    let printed = crate::pdf::plans::indexed_connections(s, idx, inv, &d, l)?;
    fs::write(sub.join("Anschluesse.pdf"), printed.bytes)?;
    Ok(printed.pages)
}
