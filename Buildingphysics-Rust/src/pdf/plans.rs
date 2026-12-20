use super::*;
use crate::klimahaus::Inventory;
use glam::DVec2;
mod connections;
pub(crate) use connections::picture as detail_jpeg;
mod dimensions;
mod envelope;
mod guides;
pub(crate) use guides::guides;

pub(crate) type PageNumbers = BTreeMap<String, Vec<usize>>;
pub(crate) struct Printed {
    pub bytes: Vec<u8>,
    pub pages: PageNumbers,
}

impl Book {
    // Capture the physical page while laying out the sheet. Tables can span
    // extra pages and a single facade can be split into several panels.
    fn mark_drawing(&mut self, code: &str) {
        self.drawing_pages
            .entry(code.to_owned())
            .or_default()
            .push(self.pages.len() + 1);
    }

    fn finish_drawings(mut self) -> Result<Printed> {
        let pages = std::mem::take(&mut self.drawing_pages);
        Ok(Printed { bytes: self.finish()?, pages })
    }
}
mod nature;
mod takeoff;
mod volume;
fn boundary(s: &str, l: Lang) -> &str {
    match s {
        "roof" => l.t("Dach", "Copertura"),
        "ground" => l.t("Erdreich", "Terreno"),
        "unheated" => l.t("Unbeheizt", "Non riscaldato"),
        "outside" | "overhang" => l.t("Außenluft", "Esterno"),
        _ => s,
    }
}
pub fn connections(
    s: &Study,
    idx: usize,
    inv: &Inventory,
    d: &crate::klimahaus::details::Schedule,
    l: Lang,
) -> Result<Vec<u8>> {
    Ok(indexed_connections(s, idx, inv, d, l)?.bytes)
}

pub(crate) fn indexed_connections(
    s: &Study,
    idx: usize,
    inv: &Inventory,
    d: &crate::klimahaus::details::Schedule,
    l: Lang,
) -> Result<Printed> {
    connections::write(s, idx, inv, d, l)
}

fn line(b: &mut Book, a: (f32, f32), z: (f32, f32), w: f32, color: &str) {
    writeln!(
        b.content,
        "q {color} RG {w} w {:.3} {:.3} m {:.3} {:.3} l S Q",
        a.0,
        H - a.1,
        z.0,
        H - z.1
    )
    .unwrap();
}
pub fn render(
    s: &Study,
    idx: usize,
    inv: &Inventory,
    supplement: &[crate::klimahaus::nature::Sheet],
    l: Lang,
) -> Result<Vec<u8>> {
    let c = &s.project.cases[idx];
    let cfg = crate::klimahaus::static137::Settings::for_case(&s.project, c);
    let areas = crate::klimahaus::takeoff::Sheets::new(inv, cfg.surfaces_confirmed)?;
    Ok(render_areas(s, idx, inv, supplement, &areas, l)?.bytes)
}

pub(crate) fn render_areas(
    s: &Study,
    idx: usize,
    inv: &Inventory,
    supplement: &[crate::klimahaus::nature::Sheet],
    areas: &crate::klimahaus::takeoff::Sheets,
    l: Lang,
) -> Result<Printed> {
    let c = &s.project.cases[idx];
    let settings = crate::klimahaus::static137::Settings::for_case(&s.project, c);
    let thermal = crate::klimahaus::static137::adjacent::thermal(c, &settings);
    let c = thermal.as_ref();
    let outer = inv.exterior.as_ref();
    let mut b = Book::new(
        l,
        format!(
            "{}   /   {}   /   Rev. {}   /   {}",
            s.project.name,
            c.name,
            inv.revision,
            &inv.fingerprint[..12]
        ),
    )?;
    b.page(l.t("KH-01   Gebäudehülle", "KH-01   Involucro"));
    if let Some(ext) = outer {
        b.para(
            &format!(
                "{} · {} · {}",
                l.t("Außenmaße ab Wandachsen", "Misure esterne dagli assi"),
                ext.gauge.foundation.label(l),
                l.t("Geometrie prüfen", "Verificare geometria")
            ),
            AMBER,
        );
    } else {
        b.para(l.t("Arbeitsstand aus Modellkonturen. Bruttomaße, Flächenbezug der Decken und thermische Grenze vor der Einreichung prüfen.","Bozza dai contorni del modello. Verificare misure lorde, superfici dei solai e confine termico."),AMBER);
    }
    let widths = [108., 103., 102., 102., 102.];
    b.sub(l.t("Beheizte Zonen", "Zone riscaldate"));
    b.row(
        &[
            l.t("Geschoss", "Piano"),
            if outer.is_some() {
                l.t("Brutto m²", "Lorda m²")
            } else {
                l.t("Kontur m²", "Contorno m²")
            },
            l.t("Netto m²", "Netta m²"),
            if outer.is_some() {
                l.t("Brutto m³", "Lordo m³")
            } else {
                l.t("Kontur m³", "Contorno m³")
            },
            l.t("Netto m³", "Netto m³"),
        ],
        &widths,
        true,
    );
    for (name, q) in inv
        .floors
        .iter()
        .map(|(f, q)| (format!("{f}"), q))
        .chain([(l.t("Gesamt", "Totale").into(), &inv.totals)])
    {
        b.row(
            &[
                &name,
                &l.num(q.contour_m2, 2),
                &l.num(q.net_m2, 2),
                &l.num(q.contour_m3, 2),
                &l.num(q.net_m3, 2),
            ],
            &widths,
            false,
        );
    }
    let q = &inv.totals;
    b.sub(l.t("Wärmeübertragende Flächen", "Superfici disperdenti"));
    for (name, v, unit) in [
        (
            l.t("Wände ohne Öffnungen", "Pareti opache"),
            q.opaque_m2,
            "m²",
        ),
        (l.t("Fenster", "Finestre"), q.windows_m2, "m²"),
        (l.t("Türen", "Porte"), q.doors_m2, "m²"),
        (
            l.t("Horizontale Modellflächen", "Superfici orizzontali"),
            q.horizontal_m2,
            "m²",
        ),
        (
            l.t("Hüllfläche im Modell", "Involucro nel modello"),
            q.surface(),
            "m²",
        ),
        (
            l.t(
                "Hüllfläche je Konturvolumen",
                "Superficie per volume di contorno",
            ),
            q.ratio(),
            "1/m",
        ),
        (
            l.t(
                "Summe U × A ohne Korrekturfaktoren und Wärmebrücken",
                "Somma U × A senza correzioni e ponti termici",
            ),
            q.ua_w_k,
            "W/K",
        ),
    ] {
        b.row(&[name, &l.num(v, 3), unit], &[375., 84., 58.], false);
    }
    b.sub(l.t("Prüfpunkte", "Controlli"));
    b.para(l.t("Maßbezug und Zonengrenzen nach Anlage 8, Anhang A kontrollieren. Die Geschosskonturen können auf Wandachsen liegen. Der Wert U × A ist keine Jahresenergie.","Verificare misure e confini secondo allegato 8, appendice A. I contorni possono seguire gli assi. U × A non è energia annuale."),SLATE);
    if let Some(ext) = outer {
        for id in &ext.issues {
            b.para(crate::klimahaus::geometry::warning(id, l), AMBER);
        }
    }
    let rest = inv
        .issues
        .iter()
        .filter(|v| outer.is_none_or(|e| !e.issues.contains(*v)))
        .map(|v| inv.issue_text(v, l))
        .collect::<Vec<_>>();
    if !rest.is_empty() {
        b.para(&rest.join("   /   "), AMBER);
    }
    for (floor, q) in &inv.floors {
        b.page(&format!(
            "KH-02   {} {floor}",
            l.t("Grundriss · Geschoss", "Pianta · piano")
        ));
        b.mark_drawing(&format!("KH-02-{floor}"));
        let mut shapes: Vec<_> = inv.shapes.iter().filter(|v| v.floor == *floor).collect();
        shapes.sort_by_key(|s| match s.layer {
            "KH-ZONE" | "KH-COLD" => 0,
            "KH-WALL" => 1,
            _ => 2,
        });
        let (lo, hi, scale) = crate::klimahaus::annotations::sheet(&shapes, outer.is_some());
        let k = 72000. / 25.4 / scale;
        let xy = |p: Pt| {
            let v = (p.v() - (lo + hi) * 0.5) * k;
            (W * 0.5 + v.x as f32, 369. - v.y as f32)
        };
        b.para(
            &format!(
                "1 : {scale:.0}   ·   A4   /   {} m × {} m   /   {} m² {}",
                l.num(hi.x - lo.x, 2),
                l.num(hi.y - lo.y, 2),
                l.num(q.net_m2, 2),
                l.t("beheizt netto", "netti riscaldati")
            ),
            SLATE,
        );
        for s in &shapes {
            let (w, col) = match s.layer {
                "KH-WALL" => (2.4, DARK),
                "KH-OUTER" => (1.3, PET),
                "KH-WINDOW" => (4., PET),
                "KH-DOOR" => (4., AMBER),
                "KH-STAIR" => (1., PET),
                "KH-VOID" => (1.45, AMBER),
                "KH-ABOVE" => (1.25, PET),
                "KH-STEP" => (0.5, SLATE),
                "KH-HEAD" => (1., AMBER),
                "KH-COLD" => (1., GREY),
                "KH-SIZE" | "KH-CHAIN" => (0.55, SLATE),
                "KH-EXTEND" | "KH-MARK" => (0.4, SLATE),
                "KH-NORTH" => (1.25, DARK),
                "KH-CUT" => (0.75, PET),
                _ => (0.6, SLATE),
            };
            for (p, t) in s
                .points
                .iter()
                .zip(s.points.iter().cycle().skip(1))
                .take(s.points.len() - usize::from(!s.closed))
            {
                let dashed = s.layer == "KH-ABOVE"
                    || matches!(s.layer, "KH-CUT" | "KH-STAIR" | "KH-HEAD")
                        && p.v().distance(t.v()) * k > 30.;
                if dashed {
                    b.content.push_str("q [7 3 1 3] 0 d\n");
                }
                line(&mut b, xy(*p), xy(*t), w, col);
                if dashed {
                    b.content.push_str("Q\n");
                }
            }
        }
        let mut used: Vec<(f32, f32, f32)> = vec![];
        for shape in shapes
            .iter()
            .filter(|v| v.annotation() && !v.label.is_empty())
        {
            used.push(dimensions::label(&mut b, l, shape, xy(shape.anchor)));
        }
        let mut missed = 0;
        for s in shapes
            .iter()
            .rev()
            .filter(|s| s.layer != "KH-OUTER" && !s.annotation() && !s.label.is_empty())
        {
            let (x, y) = xy(s.anchor);
            let name = s.label.replace(" m2", " m²").replace('.', ",");
            let w = b.fonts[1].measure(&name, 8.) + 6.;
            let mut ok = false;
            for (dx, dy) in if s.closed {
                [
                    (0., 0.),
                    (0., 12.),
                    (0., -12.),
                    (12., 0.),
                    (-12., 0.),
                    (0., 24.),
                ]
            } else if (s.points[1].y - s.points[0].y).abs() > (s.points[1].x - s.points[0].x).abs()
            {
                let d = (w / 2. + 5.) * if s.layer == "KH-WALL" { 1. } else { -1. };
                [
                    (d, 0.),
                    (-d, 0.),
                    (d, 13.),
                    (-d, 13.),
                    (d, -13.),
                    (-d, -13.),
                ]
            } else {
                [
                    (0., -11.),
                    (0., 11.),
                    (w / 2. + 5., 0.),
                    (-w / 2. - 5., 0.),
                    (0., -24.),
                    (0., 24.),
                ]
            } {
                let (u, v) = (x + dx - w / 2., y + dy);
                if u < X
                    || u + w > R
                    || v < 156.
                    || v > 630.
                    || used
                        .iter()
                        .any(|&(a, b, c)| (b - v).abs() < 13. && u < a + c + 2. && a < u + w + 2.)
                {
                    continue;
                }
                used.push((u, v, w));
                if dy.abs() > 15. {
                    line(&mut b, (x, y), (x, v), 0.4, SLATE);
                }
                b.rect(u, v - 5.5, w, 11., if s.closed { PALE } else { "1 1 1" });
                b.text(
                    u + 3.,
                    v + 2.8,
                    &name,
                    8.,
                    1,
                    if s.closed { DARK } else { PET },
                    w,
                );
                ok = true;
                break;
            }
            if !ok {
                missed += 1;
            }
        }
        b.y = (xy(lo.into()).1 + 82.).max(478.);
        b.para(
            l.t(
                "W  Wand     F  Fenster     T  Tür     R  Raum mit Nettofläche     ST  Treppe",
                "W  Parete     F  Finestra     T  Porta     R  Locale con superficie netta     ST  Scala",
            ),
            PET,
        );
        b.para(
            &format!(
                "{} {} m²    /    {} {} m³",
                if outer.is_some() {
                    l.t("Bruttogeschossfläche", "Superficie lorda")
                } else {
                    l.t("Kontur", "Contorno")
                },
                l.num(q.contour_m2, 2),
                if outer.is_some() {
                    l.t("Bruttovolumen", "Volume lordo")
                } else {
                    l.t("Konturvolumen", "Volume di contorno")
                },
                l.num(q.contour_m3, 2)
            ),
            DARK,
        );
        dimensions::notes(&mut b, l, &shapes);
        if missed > 0 {
            b.para(
                &format!(
                    "{} {missed}",
                    l.t("Beschriftungen ohne Platz", "Etichette senza spazio")
                ),
                AMBER,
            );
        }
        if let Some(angle) = inv.north_deg {
            let tag = if inv.north_assumed {
                l.t("Nordwinkel im Beispiel", "Angolo nord nell’esempio")
            } else {
                l.t("Nordwinkel", "Angolo nord")
            };
            b.para(&format!("{tag} {}°", l.num(angle, 1)), SLATE);
        } else {
            b.para(l.t("Nordrichtung prüfen", "Verificare il nord"), AMBER);
        }
        if let Some(cut) = inv
            .views
            .iter()
            .find_map(|v| v.cut_y_m)
            .filter(|cy| (lo.y..=hi.y).contains(cy))
        {
            b.para(
                &format!(
                    "{}   /   KH-04-A   /   Y = {} m",
                    l.t("Schnitt A–A", "Sezione A–A"),
                    l.num(cut, 3)
                ),
                PET,
            );
        }
        if shapes.iter().any(|q| q.layer == "KH-CUT" && q.label == "B") {
            b.para(
                l.t(
                    "Schnitt B–B   /   KH-04-B   /   quer zum First",
                    "Sezione B–B   /   KH-04-B   /   perpendicolare al colmo",
                ),
                PET,
            );
        }
        // Inspection drawings keep the Plan contour and the net deck area distinct.
        b.page(&format!(
            "KH-03   {} {floor}",
            l.t("Flächen und Volumen", "Superfici e volumi")
        ));
        b.para(
            &format!(
                "1 : {scale:.0}    /    {} m²    /    {} m³",
                l.num(q.contour_m2, 2),
                l.num(q.contour_m3, 2)
            ),
            PET,
        );
        for s in shapes.iter().filter(|s| s.closed && s.layer != "KH-OUTER") {
            let mut first = true;
            let (col, edge, dash) = match s.layer {
                "KH-ZONE" => (PALE, SLATE, ""),
                "KH-VOID" => ("1 1 1", AMBER, ""),
                "KH-ABOVE" => (PALE, PET, "[5 3] 0 d"),
                _ => (GREY, SLATE, ""),
            };
            writeln!(b.content, "q {col} rg {edge} RG 0.6 w {dash}").unwrap();
            for p in &s.points {
                let (x, y) = xy(*p);
                writeln!(
                    b.content,
                    "{x:.3} {:.3} {}",
                    H - y,
                    if first { "m" } else { "l" }
                )
                .unwrap();
                first = false;
            }
            b.content.push_str("h B Q\n");
            let (x, y) = xy(s.anchor);
            let name = s.label.split_whitespace().next().unwrap_or("");
            let tw = b.fonts[1].measure(name, 8.);
            b.text(x - tw * 0.5, y + 3., name, 8., 1, DARK, tw + 2.);
        }
        for s in shapes.iter().filter(|s| s.layer == "KH-OUTER") {
            for (&a, &z) in s.points.iter().zip(s.points.iter().cycle().skip(1)) {
                line(&mut b, xy(a), xy(z), 1.55, PET);
            }
        }
        let (x0, y0) = xy(lo.into());
        let (x1, y1) = xy(hi.into());
        line(&mut b, (x0, y0 + 16.), (x1, y0 + 16.), 0.5, SLATE);
        line(&mut b, (x0 - 16., y0), (x0 - 16., y1), 0.5, SLATE);
        for x in [x0, x1] {
            line(&mut b, (x, y0 + 6.), (x, y0 + 21.), 0.5, SLATE);
        }
        for y in [y0, y1] {
            line(&mut b, (x0 - 21., y), (x0 - 6., y), 0.5, SLATE);
        }
        b.text(
            (x0 + x1) / 2. - 16.,
            y0 + 28.,
            &format!("{} m", l.num(hi.x - lo.x, 2)),
            8.,
            1,
            DARK,
            60.,
        );
        b.text(
            x0 - 42.,
            (y0 + y1) / 2. - 4.,
            &l.num(hi.y - lo.y, 2),
            7.,
            1,
            DARK,
            24.,
        );
        b.y = (y0 + 51.).max(475.);
        b.para(l.t("Türkis · beheizt. Grau · unbeheizt. Maßketten beziehen sich auf die Außenabmessungen der Modellkonturen in Metern.","Turchese · riscaldato. Grigio · non riscaldato. Quote in metri riferite agli ingombri dei contorni."),SLATE);
        let head = [
            "ID",
            l.t("Raum", "Locale"),
            if outer.is_some() {
                l.t("Brutto m²", "Lorda m²")
            } else {
                l.t("Kontur m²", "Contorno m²")
            },
            "h Ø m",
            if outer.is_some() {
                l.t("Brutto m³", "Lordo m³")
            } else {
                l.t("Kontur m³", "Contorno m³")
            },
            l.t("Netto m²", "Netta m²"),
        ];
        let cols = [44., 165., 85., 54., 88., 81.];
        b.row(&head, &cols, true);
        for (i, z) in c.model.zones.iter().enumerate().filter(|(_, z)| {
            z.floor == *floor && z.inside && !c.model.shell.boundary.unheated.contains(&z.id)
        }) {
            let a = outer.map_or_else(|| crate::klimahaus::area(z.outline()), |e| e.space_m2[i]);
            let volume = outer.map_or(a * z.height, |e| e.space_m3[i]);
            b.wrapped_row(
                &head,
                &cols,
                &[
                    &format!("R{}", i + 1),
                    &z.name,
                    &l.num(a, 2),
                    &if a > 0.
                        && !inv.openings.affected(i)
                        && outer.is_none_or(|e| {
                            !e.roofs.values().any(|r| {
                                r.zone == i && r.slope.clear_area_m2 + 0.001 < r.slope.footprint_m2
                            })
                        })
                    {
                        l.num(volume / a, 3)
                    } else {
                        "–".into()
                    },
                    &l.num(volume, 2),
                    &l.num(
                        if crate::klimahaus::static137::adjacent::enclosed(&settings, z) {
                            0.
                        } else {
                            inv.openings.room_area(i, z.area)
                        },
                        2,
                    ),
                ],
                0.,
            );
        }
        if inv
            .openings
            .rows
            .iter()
            .any(|e| !e.stair && e.floor == *floor)
        {
            b.para(l.t("Im Raumbuch von KIONOV.plan bleibt die Modellfläche vor dem Galerieabzug erhalten. Die Kennung KH an der Öffnung zeigt die verbleibende Nettofläche in m². Zuordnung im Blatt KH-25 und in Raumflaechen.csv.","Nel registro KIONOV.plan resta la superficie del modello prima della detrazione. La sigla KH accanto al foro indica la superficie netta residua in m². Vedere KH-25 e Raumflaechen.csv."),SLATE);
        }
        if let Some(partition) = areas.floors.iter().find(|s| s.floor == *floor) {
            takeoff::page(&mut b, partition, l);
        }
        if let Some(v) = areas.volumes.iter().find(|s| s.floor == *floor) {
            volume::page(&mut b, v, l);
        }
        envelope::floor(&mut b, &areas.shell, &areas.pages, *floor, l)?;
        b.sub(l.t("Böden, Decken und Dachflächen", "Pavimenti, solai e falde"));
        let head = [
            "ID",
            l.t("Raum", "Locale"),
            l.t("Grenze", "Confine"),
            l.t("Neigung", "Pendenza"),
            "Azimut",
            "m²",
            "W/K",
        ];
        let cols = [60., 146., 81., 61., 53., 58., 58.];
        b.row(&head, &cols, true);
        for v in inv.surfaces.iter().filter(|v| {
            v.floor == *floor && (v.id.starts_with("D-") || v.source.starts_with("A5/"))
        }) {
            let z = c
                .model
                .zones
                .iter()
                .find(|z| z.id == v.zone)
                .context("Zone")?;
            b.wrapped_row(
                &head,
                &cols,
                &[
                    &v.id,
                    &z.name,
                    boundary(v.boundary, l),
                    &format!("{}°", l.num(v.tilt_deg, 1)),
                    &v.azimuth
                        .map(|v| format!("{}°", l.num(v, 1)))
                        .unwrap_or_else(|| "–".into()),
                    &l.num(v.area_m2, 2),
                    &l.num(v.area_m2 * v.u, 2),
                ],
                0.,
            );
        }
    }
    for panel in inv.views.iter().flat_map(dimensions::panels) {
        let view = panel.view;
        let title = if view.cut_y_m.is_some() {
            l.t("Zonenschnitt", "Sezione zone")
        } else {
            l.t("Fassadenebene", "Piano facciata")
        };
        let page = if panel.count > 1 {
            format!("   ·   {}/{}", panel.number, panel.count)
        } else {
            String::new()
        };
        b.page(&format!("{}   {title}{page}", view.code));
        b.mark_drawing(&view.code);
        let (lo, hi, scale) =
            crate::klimahaus::annotations::chain::elevation::sheet(&view.shapes, outer.is_some());
        let xy = |p: Pt| {
            let v = (p.v() - (lo + hi) * 0.5) * (72000. / 25.4 / scale);
            (W * 0.5 + v.x as f32, 340. - v.y as f32)
        };
        let info = if let Some(y) = view.cut_y_m {
            if view.code == "KH-04-A" {
                format!("Y = {} m", l.num(y, 3))
            } else {
                let axis = view.cut_axis.map(|p| p.v()).unwrap_or(DVec2::X);
                format!(
                    "B–B    /    {} {}°    /    {} m",
                    l.t("Achse", "Asse"),
                    l.num(axis.x.atan2(axis.y).to_degrees().rem_euclid(360.), 2),
                    l.num(y, 3)
                )
            }
        } else {
            format!(
                "{} {}°",
                l.t("Planwinkel", "Angolo in pianta"),
                l.num(view.plan_angle_deg.unwrap(), 2)
            )
        };
        b.para(
            &format!(
                "1 : {scale:.0}   ·   A4   /   {info}   /   {} × {} m",
                l.num(hi.x - lo.x, 2),
                l.num(hi.y - lo.y, 2)
            ),
            SLATE,
        );
        for ov in [false, true] {
            for v in view.shapes.iter().filter(|s| !s.annotation()) {
                let opening = matches!(v.layer, "KH-WINDOW" | "KH-DOOR");
                if opening != ov {
                    continue;
                }
                if v.layer == "KH-CLEAR" {
                    let (x0, y0) = xy(v.points[0]);
                    let (x1, y1) = xy(v.points[1]);
                    b.content.push_str("q [3 2] 0 d\n");
                    line(&mut b, (x0, y0), (x1, y1), 0.66, AMBER);
                    b.content.push_str("Q\n");
                    if x1 - x0 > 46. {
                        b.text(x0 + 3., y0 - 4., "1,50 m", 7.5, 1, AMBER, 42.);
                    }
                    continue;
                }
                let (x0, y0) = xy(v.points[0]);
                let (x1, y1) = xy(v.points[2]);
                let width = (x1 - x0).abs();
                let height = (y1 - y0).abs();
                let color = match v.layer {
                    "KH-WINDOW" | "KH-OUTER" => PET,
                    "KH-DOOR" => AMBER,
                    "KH-COLD" => GREY,
                    _ => DARK,
                };
                if opening {
                    b.rect(x0.min(x1), y1, width, height, PALE);
                }
                for (a, z) in v.points.iter().zip(v.points.iter().cycle().skip(1)) {
                    line(
                        &mut b,
                        xy(*a),
                        xy(*z),
                        if opening { 1.4 } else { 0.8 },
                        color,
                    );
                }
                let (x, y) = xy(v.anchor);
                if v.label.is_empty() {
                    continue;
                }
                let label = v.label.replace('.', ",");
                let size = 8_f32.min((width - 2.) / b.fonts[1].measure(&label, 1.));
                if size >= 4. && height > size + 1. {
                    let w = b.fonts[1].measure(&label, size);
                    b.text(x - w / 2., y + size / 3., &label, size, 1, color, w + 1.);
                }
            }
        }
        let measurements = panel.lines(&mut b, l, lo, xy);
        let mut levels = view
            .shapes
            .iter()
            .filter(|s| !matches!(s.layer, "KH-WINDOW" | "KH-DOOR"))
            .filter(|s| !s.annotation() && s.layer != "KH-CLEAR")
            .flat_map(|s| s.points.iter().map(|p| p.y))
            .collect::<Vec<_>>();
        levels.sort_by(f64::total_cmp);
        levels.dedup();
        let mut last = f32::INFINITY;
        for level in levels {
            let (x, y) = xy(Pt { x: hi.x, y: level });
            if last - y > 12. {
                b.text(
                    x + 4.,
                    y + 2.,
                    &format!("{level:+.2}").replace('.', ","),
                    7.,
                    1,
                    PET,
                    36.,
                );
                last = y;
            }
        }
        b.y = 620.;
        dimensions::notes(&mut b, l, &measurements);
        b.para(l.t("Geometrie der thermischen Zonen und rechteckigen Öffnungen. Höhen in Metern. Schichtaufbauten siehe Anschlussdetails. Gelände gesondert darstellen.","Geometria delle zone termiche e delle aperture rettangolari. Quote in metri. Per gli strati vedere i dettagli dei nodi. Indicare il terreno a parte."),SLATE);
        if view.cut_y_m.is_some() {
            if let Some(ext) = outer {
                let mut pitches = ext
                    .roofs
                    .values()
                    .map(|r| l.num(r.slope.pitch_deg.abs(), 1))
                    .collect::<Vec<_>>();
                pitches.sort();
                pitches.dedup();
                if !pitches.is_empty() {
                    b.para(&format!("{} {}°  /  {}",l.t("Dachneigung","Inclinazione"),pitches.join("°, "),
                        if ext.roofs.values().all(|r| r.slope.clear_area_m2+1e-6>=r.slope.footprint_m2){
                            l.t("Lichte Höhe im Dachgeschoss durchgehend mindestens 1,50 m.","Altezza libera di almeno 1,50 m su tutto il piano sottotetto.")
                        } else {
                            l.t("Flächen unter 1,50 m lichter Höhe in der Flächenbilanz abgezogen.","Superfici sotto 1,50 m di altezza netta detratte dal computo.")
                        }),PET);
                }
            }
        }
        b.para(
            l.t(
                "Arbeitsstand · Ausführungsdetails und Maßbezug prüfen.",
                "Bozza · verificare dettagli e riferimenti dimensionali.",
            ),
            AMBER,
        );
    }
    b.page(l.t("KH-07   Öffnungen", "KH-07   Aperture"));
    let head = [
        "ID",
        l.t("Wand", "Parete"),
        l.t("Geschoss", "Piano"),
        l.t("Breite m", "Larghezza m"),
        l.t("Höhe m", "Altezza m"),
        l.t("Brüstung m", "Davanzale m"),
        "m²",
    ];
    let cols = [77., 73., 70., 75., 74., 81., 67.];
    b.row(&head, &cols, true);
    for f in &c.model.faces {
        for o in &f.openings {
            let id = format!("{}-{}", if o.window() { "F" } else { "T" }, o.id);
            if let Some(v) = inv
                .surfaces
                .iter()
                .find(|s| s.id == id && s.zone == c.model.zones[f.from].id)
            {
                b.wrapped_row(
                    &head,
                    &cols,
                    &[
                        &id,
                        &format!("W-{}", f.wall),
                        &v.floor.to_string(),
                        &l.num(o.width(), 3),
                        &l.num(o.height, 3),
                        &l.num(o.sill, 3),
                        &l.num(o.area, 3),
                    ],
                    0.,
                );
            }
        }
    }
    b.page(l.t("KH-14   Flächenverzeichnis", "KH-14   Elenco superfici"));
    let head = [
        "ID",
        l.t("Raum", "Locale"),
        l.t("Grenze", "Confine"),
        "m²",
        "U W/(m²K)",
        "U × A W/K",
    ];
    let cols = [70., 135., 90., 70., 77., 75.];
    b.row(&head, &cols, true);
    for a in &inv.surfaces {
        let zone = c
            .model
            .zones
            .iter()
            .find(|z| z.id == a.zone)
            .context("Zone")?;
        b.wrapped_row(
            &head,
            &cols,
            &[
                &a.id,
                &zone.name,
                boundary(a.boundary, l),
                &l.num(a.area_m2, 3),
                &l.num(a.u, 3),
                &l.num(a.area_m2 * a.u, 3),
            ],
            0.,
        );
    }
    nature::append(&mut b, supplement, l);
    b.finish_drawings()
}

/// Standalone site sheet with the same revision, quantities and drawing
/// commands used in the full submission draft.
pub fn parcel(
    s: &Study,
    idx: usize,
    inv: &Inventory,
    sheet: &crate::klimahaus::nature::Sheet,
    l: Lang,
) -> Result<Vec<u8>> {
    let mut b = Book::new(
        l,
        format!(
            "{}   /   {}   /   Rev. {}   /   {}",
            s.project.name,
            s.project.cases[idx].name,
            inv.revision,
            &inv.fingerprint[..12]
        ),
    )?;
    nature::append(&mut b, std::slice::from_ref(sheet), l);
    b.finish()
}
