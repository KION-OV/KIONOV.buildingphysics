//! Same paper coordinates as the PDF. Select a panel to inspect the model
//! geometry and its calculation, including the individual dimension chains.
use super::*;
use egui::{Color32, CursorIcon, Painter, Pos2, Response, Shape, Stroke, vec2};
use kh::submission::{HEIGHT, Ink, Page, Set, WIDTH};

fn color(ink: Ink) -> Color32 {
    let [r, g, b] = ink.rgb();
    Color32::from_rgb(r, g, b)
}

pub(super) fn show(
    ui: &Ui,
    p: &Painter,
    r: Rect,
    page: &Page,
    pan: &mut Vec2,
    zoom: &mut f32,
    response: &Response,
    l: Lang,
) -> Option<(String, Option<String>)> {
    let k =
        ((r.width() - 6.) / WIDTH as f32).min((r.height() - 6.) / HEIGHT as f32) * (*zoom).max(0.5);
    let extent = vec2(WIDTH as f32, HEIGHT as f32) * k;
    let paper = Rect::from_center_size(r.center() + *pan, extent);
    let map = |x: f64, y: f64| paper.min + vec2(x as f32, y as f32) * k;
    p.rect_filled(r, 4, PALE);
    p.rect_filled(
        paper.translate(vec2(1., 2.)),
        0,
        Color32::from_black_alpha(20),
    );
    p.rect_filled(paper, 0, WHITE);
    for path in &page.paths {
        let mut points = path
            .points
            .iter()
            .map(|q| map(q.x, q.y))
            .collect::<Vec<Pos2>>();
        if points.len() < 2 || !Rect::from_points(&points).expand(4.).intersects(r) {
            continue;
        }
        if path.closed
            && let Some(fill) = path.fill
        {
            crate::ui::building::outline(p, &points, color(fill));
        }
        if path.stroke > 0. {
            if path.closed {
                points.push(points[0]);
            }
            p.add(Shape::line(
                points,
                Stroke::new((path.stroke as f32 * k).max(0.55), color(path.ink)),
            ));
        }
    }
    for caption in &page.captions {
        // Keep navigation labels visible even when the A2 sheet is fitted to a
        // small window. The width check below still confines them to the panel.
        let heading = caption.bold
            && ((!page.components.is_empty() && caption.size >= 4.0)
                || page.links.iter().any(|link| {
                    let [x, y, w, h] = link.rect_mm;
                    link.title == caption.text
                        && (x..=x + w).contains(&caption.at.x)
                        && (y..=y + h).contains(&caption.at.y)
                }));
        let size = if heading {
            (caption.size as f32 * k).max((9.5 * k).clamp(5., 11.))
        } else {
            caption.size as f32 * k
        };
        let width = caption.width as f32 * k;
        let anchor = map(caption.at.x, caption.at.y);
        if !r.expand2(vec2(width, size)).contains(anchor) || size < 2.6 {
            continue;
        }
        let ink = color(caption.ink);
        let label = |sz| {
            p.layout_no_wrap(
                caption.text.clone(),
                if caption.bold { bold(sz) } else { font(sz) },
                ink,
            )
        };
        let mut text = label(size);
        if text.size().x > width {
            let smaller = (size * (width - 1.).max(1.) / text.size().x).max(1.);
            text = label(smaller);
            if heading && text.size().x > width {
                text = label((smaller - 0.6).max(1.));
            }
        }
        let at = anchor
            - vec2(
                if caption.centre {
                    text.size().x * 0.5
                } else {
                    0.
                },
                text.size().y * 0.5,
            );
        if caption.mask {
            p.rect_filled(
                Rect::from_min_size(at, text.size()).expand(0.3 * k),
                0,
                WHITE,
            );
        }
        p.galley(at, text, ink);
    }
    let at = response.hover_pos()?;
    if response.dragged() {
        return None;
    }
    if !page.components.is_empty() && *zoom <= 1.01 {
        let q = (at - paper.min) / k;
        let row = if q.y < 211. { 0 } else { 1 };
        let y = 48. + 166. * row as f32;
        let index = row >= page.components.len();
        let table = q.x >= 193.;
        let (x, width) = if index {
            (12., 570.)
        } else if table {
            (193., 389.)
        } else {
            (12., 181.)
        };
        let part = Rect::from_min_size(egui::pos2(x, y), vec2(width, 161.));
        if part.contains(q.to_pos2()) {
            let panel = Rect::from_min_max(
                paper.min + part.min.to_vec2() * k,
                paper.min + part.max.to_vec2() * k,
            );
            ui.ctx().set_cursor_icon(CursorIcon::ZoomIn);
            p.rect_stroke(
                panel,
                0,
                Stroke::new(1.4_f32, PET),
                egui::StrokeKind::Inside,
            );
            let name = if index {
                l.t("Verzeichnis vergrößern", "Ingrandisci elenco")
            } else if table {
                l.t(
                    "Schichttabelle vergrößern",
                    "Ingrandisci tabella degli strati",
                )
            } else {
                l.t("Bauteilschnitt vergrößern", "Ingrandisci sezione")
            };
            if response.clicked() && !response.double_clicked() {
                let visible = (r.size() - vec2(10., 10.)).max(vec2(1., 1.));
                let fit = (visible.x / width).min(visible.y / 161.);
                let requested = if table || index { fit.max(3.45) } else { fit };
                let base = k / (*zoom).max(0.5);
                *zoom = (requested / base).clamp(1.05, 12.);
                let ratio = base * *zoom;
                let half = visible / (2. * ratio);
                let centre = |v: f32, min: f32, max: f32, h: f32| {
                    if max - min <= 2. * h {
                        (min + max) * 0.5
                    } else {
                        v.clamp(min + h, max - h)
                    }
                };
                let focus = vec2(
                    centre(q.x, part.left(), part.right(), half.x),
                    centre(q.y, part.top(), part.bottom(), half.y),
                );
                *pan = (vec2(WIDTH as f32, HEIGHT as f32) * 0.5 - focus) * ratio;
                ui.ctx().request_repaint();
            }
            return Some((name.into(), None));
        }
    }
    for link in &page.links {
        let [x, y, w, h] = link.rect_mm;
        let panel = Rect::from_min_max(map(x, y), map(x + w, y + h));
        if panel.contains(at) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            p.rect_filled(panel, 0, Color32::from_rgba_unmultiplied(0, 103, 116, 10));
            p.rect_stroke(
                panel,
                0,
                Stroke::new(1.6_f32, PET),
                egui::StrokeKind::Inside,
            );
            let name = format!(
                "{}   ·   {}   ·   {}",
                link.title,
                link.code,
                l.t("Einzelblatt öffnen", "Apri il dettaglio")
            );
            return Some((name, response.clicked().then(|| link.code.clone())));
        }
    }
    None
}

pub(super) fn panel(ui: &mut Ui, l: Lang, set: &Set, page: &Page) {
    heading(ui, l.t("Einreichplan", "Tavola di progetto"));
    pair(ui, l.t("Papierformat", "Formato"), "A2  ·  594 × 420 mm");
    pair(ui, l.t("Maßstab", "Scala"), format!("1 : {}", page.scale));
    if let Some(panel) = &page.phase {
        heading(ui, &panel.title);
        pair(ui, l.t("Einzelblatt", "Dettaglio"), &panel.code);
        if panel.total > 0 && panel.start < panel.end {
            pair(
                ui,
                l.t("Positionen", "Posizioni"),
                format!("{}–{} / {}", panel.start + 1, panel.end, panel.total),
            );
        }
        text(ui, &panel.legend);
        for line in &panel.notes {
            text(ui, line);
        }
        note(
            ui,
            l.t(
                "Zeichnung anklicken, um das Einzelblatt zu öffnen.",
                "Seleziona il disegno per aprire il dettaglio.",
            ),
            false,
        );
        return;
    }
    if let Some(schedule) = &set.constructions
        && !page.components.is_empty()
    {
        for panel in &page.components {
            let part = &schedule.components[panel.index];
            let title = format!("{} · {}", part.kind.name(l == Lang::It), part.product);
            heading(ui, &title);
            pair(
                ui,
                l.t("Positionen", "Posizioni"),
                part.positions.len().to_string(),
            );
            pair(ui, l.t("Dicke", "Spessore"), n(l, part.normal_mm, 2, "mm"));
            pair(
                ui,
                l.t("Modellfläche", "Superficie del modello"),
                n(l, part.area_m2, 2, "m²"),
            );
            pair(
                ui,
                l.t("Schichten", "Strati"),
                format!("{}–{} / {}", panel.start + 1, panel.end, part.courses.len()),
            );
        }
        if !schedule.unassigned.is_empty() {
            note(
                ui,
                &format!(
                    "{} · {}",
                    l.t("Ohne Aufbau", "Senza stratigrafia"),
                    schedule.unassigned.len()
                ),
                true,
            );
        }
        text(ui,l.t("Die Schichtdicken sind maßstäblich. Parallelanteile zeigen die Flächenanteile. Zuordnungen und Quellen stehen im Export.","Gli spessori sono in scala. I percorsi paralleli indicano le frazioni di superficie. Associazioni e fonti sono nell’esportazione."));
        note(ui,l.t("Die Modellmassen enthalten alle Materialien. Anrechenbare Anteile im CO₂-Tool Wood prüfen.","Le masse di modello comprendono tutti i materiali. Verificare le quote ammissibili nel CO₂-Tool Wood."),true);
        return;
    }
    text(
        ui,
        l.t(
            "Ein Feld im Plan öffnet das zugehörige Einzelblatt. Mit dem Mausrad vergrößern.",
            "Seleziona un riquadro per aprire il dettaglio. Usa la rotella per ingrandire.",
        ),
    );
    ui.add_space(8.);
    if let Some(timber) = &set.timber
        && !page.timber.is_empty()
    {
        heading(ui, l.t("Holzbau · Anlage 11", "Legno · allegato 11"));
        let area = |v: Option<f64>| v.map(|a| n(l, a, 2, "m²")).unwrap_or_else(|| "–".into());
        pair(
            ui,
            l.t("Oberirdisch im Modell", "Fuori terra nel modello"),
            area(timber.above_m2),
        );
        pair(
            ui,
            l.t("Bezugsfläche für den Bonus", "Superficie per il bonus"),
            area(timber.entered_m2),
        );
        if let Some(delta) = timber.difference_m2 {
            pair(
                ui,
                l.t("Eingabe − Modell", "Dato − modello"),
                area(Some(delta)),
            );
        }
        for f in &timber.floors {
            if page.floors.contains(&f.floor) {
                let class = if f.outdated {
                    l.t("Geändert", "Modificato")
                } else {
                    f.kind.map_or(l.t("Offen", "Aperto"), |v| v.label(l))
                };
                pair(
                    ui,
                    &format!("{} {} · {class}", l.t("Geschoss", "Piano"), f.floor),
                    area(Some(f.area_m2)),
                );
            }
        }
        ui.add_space(8.);
    }
    heading(ui, l.t("Gesamtgebäude", "Intero edificio"));
    if !set.exterior {
        note(
            ui,
            l.t(
                "Außenmaße fehlen. Die Werte beruhen auf der Modellkontur.",
                "Mancano le misure esterne. I valori derivano dal contorno del modello.",
            ),
            true,
        );
    } else if !set.confirmed {
        note(
            ui,
            l.t(
                "Bezug der Außenmaße prüfen.",
                "Verificare il riferimento delle misure esterne.",
            ),
            true,
        );
    }
    pair(
        ui,
        l.t("Bruttogeschossfläche", "Superficie lorda"),
        n(l, set.area_m2, 2, "m²"),
    );
    pair(
        ui,
        l.t("Bruttovolumen", "Volume lordo"),
        n(l, set.volume_m3, 2, "m³"),
    );
    pair(
        ui,
        l.t("Wände mit Öffnungen", "Pareti con aperture"),
        n(l, set.vertical_m2, 2, "m²"),
    );
    pair(
        ui,
        l.t("Decken und Dach", "Solai e tetto"),
        n(l, set.horizontal_m2, 2, "m²"),
    );
    pair(
        ui,
        l.t("Hüllfläche", "Superficie disperdente"),
        n(l, set.envelope_m2, 2, "m²"),
    );
    use kh::submission::Basis;
    for (basis, title, warning) in [
        (
            Basis::Interior,
            l.t("Innenmaß je Raum", "Misura netta del locale"),
            false,
        ),
        (
            Basis::Partial,
            l.t("Anteil ohne Teilgrenze", "Quota senza confine geometrico"),
            true,
        ),
        (
            Basis::Unlocated,
            l.t("Lage offen", "Posizione da definire"),
            true,
        ),
    ] {
        let ids = page
            .decks
            .iter()
            .filter(|d| d.basis == basis)
            .map(|d| d.id.as_str())
            .collect::<Vec<_>>();
        if !ids.is_empty() {
            note(ui, &format!("{title}   ·   {}", ids.join(", ")), warning);
        }
    }
    for code in &page.notices {
        let message = match code.as_str() {
            "labels" => l.t(
                "Dichte Beschriftungen im Einzelblatt prüfen.",
                "Controllare le sigle ravvicinate nel dettaglio.",
            ),
            "decks" => continue,
            "unassigned" => l.t(
                "Bauteile ohne Schichtaufbau prüfen.",
                "Verificare gli elementi senza stratigrafia.",
            ),
            "levels" => l.t(
                "Unter Anforderungen → Annahmen → Bonus die Geschosse zuordnen.",
                "Classificare i piani in Requisiti → Ipotesi → Bonus.",
            ),
            "timber-area" => l.t(
                "Bezugsfläche und Außenmaße prüfen. Keller ausnehmen.",
                "Verificare superficie e misure esterne. Escludere le cantine.",
            ),
            "view" => l.t(
                "Ansicht fehlt. Geometrie und Ausdehnung prüfen.",
                "Vista assente. Verificare geometria ed estensione.",
            ),
            "amounts" => l.t(
                "Flächen oder Volumen weichen von der Geometrie ab.",
                "Superfici o volumi divergono dalla geometria.",
            ),
            "dimensions" => l.t(
                "Maßketten im Einzelblatt ergänzen.",
                "Integrare le quote nel dettaglio.",
            ),
            _ => l.t(
                "Konturen im Einzelblatt prüfen.",
                "Verificare i contorni nel dettaglio.",
            ),
        };
        note(ui, message, true);
    }
    note(
        ui,
        l.t(
            "Arbeitsstand für die fachliche Prüfung.",
            "Elaborato per la verifica tecnica.",
        ),
        false,
    );
}
