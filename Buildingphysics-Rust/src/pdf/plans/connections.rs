use super::*;
use crate::klimahaus::details::{Schedule, Section};

const THERMAL: &str = "0.72 0.13 0.20";
fn fill(layer: &str) -> &'static str {
    match layer {
        "KH-CLADDING" => "0.89 0.94 0.99",
        "KH-INSULATION" => "0.86 0.96 0.85",
        "KH-SOIL" => "0.92 0.88 0.81",
        "KH-CORE" => "0.81 0.85 0.90",
        "KH-LIGHT" => "0.98 0.91 0.77",
        "KH-FRAME" => "0.48 0.76 0.80",
        "KH-JOINT" => "0.99 0.76 0.50",
        _ => "0.96 0.97 0.98",
    }
}
mod drawing;
pub(crate) use drawing::picture;
mod location;

pub(super) fn write(
    s: &Study,
    idx: usize,
    inv: &Inventory,
    d: &Schedule,
    l: Lang,
) -> Result<Printed> {
    let mut b = Book::new(
        l,
        format!(
            "{}   /   {}   /   Rev. {}   /   {}",
            s.project.name,
            d.variant,
            d.revision,
            &inv.fingerprint[..12]
        ),
    )?;
    b.page(l.t("KH-08   Anschlussarten", "KH-08   Tipi di nodo"));
    b.para(
        &format!(
            "{} {}   /   {} {}   /   {} m",
            d.details.len(),
            l.t("Typen", "tipi"),
            d.lines.len(),
            l.t("Anschlüsse", "nodi"),
            l.num(d.details.iter().map(|v| v.length).sum(), 2)
        ),
        PET,
    );
    b.para(l.t("Aus Modellkanten und Bauteilschichten abgeleitete Prüfschnitte. Angaben zu Befestigung, Abdichtung und Dämmstoffführung konstruktiv prüfen. Ein ψ-Wert ersetzt keinen Oberflächentemperatur- oder Feuchteschutznachweis.",
        "Sezioni di verifica derivate da nodi e stratigrafie. Verificare fissaggi, tenuta e continuità dell’isolamento. Il valore ψ non sostituisce la verifica della temperatura superficiale o dell’umidità."),SLATE);
    if !d.issues.is_empty() {
        b.para(&d.issues.join("   /   "), AMBER);
    }
    let header = [
        l.t("Detail", "Dettaglio"),
        l.t("Anschluss", "Nodo"),
        "n",
        "m",
        "ψ W/(mK)",
        "H W/K",
        l.t("Quelle", "Fonte"),
    ];
    let cols = [78., 114., 33., 56., 63., 61., 112.];
    b.row(&header, &cols, true);
    for sec in &d.details {
        let psi = sec.psi.map(|v| l.num(v, 4)).unwrap_or_else(|| "–".into());
        let h = sec
            .psi
            .map(|v| l.num(v * sec.length, 3))
            .unwrap_or_else(|| "–".into());
        b.wrapped_row(
            &header,
            &cols,
            &[
                &sec.code,
                &sec.name,
                &sec.count.to_string(),
                &l.num(sec.length, 3),
                &psi,
                &h,
                &sec.source,
            ],
            0.,
        );
    }
    positions(&mut b, d, inv, l);
    for sec in &d.details {
        b.page(&format!("{}   {}", sec.code, sec.name));
        b.mark_drawing(&sec.code);
        b.para(
            &format!(
                "{} ×    /    Σ L = {} m    /    ψ = {} W/(mK)    /    {}",
                sec.count,
                l.num(sec.length, 3),
                sec.psi.map(|v| l.num(v, 4)).unwrap_or_else(|| "–".into()),
                if sec.example {
                    l.t("Beispieldaten", "Dati di esempio")
                } else {
                    l.t("Modellbezug", "Dati del modello")
                }
            ),
            PET,
        );
        drawing::view(&mut b, sec, l);
        let head = [
            l.t("Lage", "Strato"),
            l.t("Aufbau", "Tipo"),
            l.t("Material", "Materiale"),
            "mm",
            "λ W/(mK)",
        ];
        let cols = [47., 76., 255., 59., 80.];
        if !sec.layers.is_empty() {
            b.row(&head, &cols, true);
        }
        for a in &sec.layers {
            let mut name = localized(&a.name, l);
            if a.extra {
                name.push_str(l.t(" · ergänzt", " · aggiunto"))
            } else if a.excluded {
                name.push_str(l.t(" · außerhalb", " · esterno"))
            }
            if let Some((v, p, k)) = &a.parallel {
                name.push_str(&format!(
                    "  /  {} % {} (λ {})",
                    l.num(p * 100., 1),
                    localized(v, l),
                    l.num(*k, 3)
                ));
            }
            b.wrapped_row_spacing(
                &head,
                &cols,
                &[
                    &a.id,
                    &a.source,
                    &name,
                    &l.num(a.mm, 1),
                    &a.conductivity
                        .map(|x| l.num(x, 3))
                        .unwrap_or_else(|| "–".into()),
                ],
                0.,
                match sec.layers.len() {
                    0..=10 => 8.,
                    11..=15 => 4.,
                    _ => 2.,
                },
            );
        }
        b.y += 5.;
        for q in &sec.limits {
            b.para(
                &format!(
                    "{} · {}     /     {} {} mm     /     {} {} mm     /     U = {} W/(m²K)",
                    q.arm,
                    q.key,
                    l.t("Außen", "Esterno"),
                    l.num(q.outside_mm, 2),
                    l.t("Thermisch", "Termico"),
                    l.num(q.thermal_mm, 2),
                    l.num(q.u, 3)
                ),
                PET,
            );
        }
        if !sec.references.is_empty() {
            b.space(54.);
            b.para(
                l.t(
                    "Hinterlegte Angaben. Fachliche Prüfung siehe Anschlussnachweise.",
                    "Dati inseriti. Per la verifica tecnica vedere i giustificativi dei nodi.",
                ),
                SLATE,
            );
            for r in &sec.references {
                b.space(42.);
                let (title, source) = r.lines(l);
                b.para(&title, PET);
                b.para(&source, SLATE);
            }
        }
        b.para(
            &format!("{}    /    {}", sec.parts.join(" + "), &sec.key[..12]),
            SLATE,
        );
        for n in &sec.note {
            b.para(n, AMBER);
        }
        location::detail(&mut b, d, sec, l);
    }
    b.page(l.t(
        "KH-13   Zuordnung im Gebäude",
        "KH-13   Posizione nell’edificio",
    ));
    b.para(l.t("Modellkoordinaten in Metern. Vollständige Bauteil- und Zonenbezüge in Anschluesse.json. Maßgeblich ist der benannte Modellstand.","Coordinate in metri. Riferimenti a elementi e zone in Anschluesse.json. Verificare la revisione del modello."),SLATE);
    let header = [
        "ID",
        l.t("Detail", "Dettaglio"),
        l.t("Ebene", "Piano"),
        l.t("Bauteile", "Elementi"),
        "m",
        "X  /  Y  /  Z    [m]",
    ];
    let cols = [52., 73., 42., 102., 48., 200.];
    b.row(&header, &cols, true);
    let xyz = |v: [f64; 3]| {
        format!(
            "{} / {} / {}",
            l.num(v[0], 2),
            l.num(v[1], 2),
            l.num(v[2], 2)
        )
    };
    for e in &d.lines {
        let q = &e.line;
        let points = format!("{}   →   {}", xyz(q.a), xyz(q.b));
        b.wrapped_row(
            &header,
            &cols,
            &[
                &e.id,
                &e.detail,
                &q.floor.to_string(),
                &q.label(),
                &l.num(q.metres, 3),
                &points,
            ],
            0.,
        );
    }
    let _ = idx;
    b.finish_drawings()
}
fn positions(b: &mut Book, d: &Schedule, inv: &Inventory, l: Lang) {
    let lines =
        std::collections::BTreeMap::<_, _>::from_iter(d.lines.iter().map(|e| (e.id.as_str(), e)));
    for v in &d.positions {
        b.page(&format!("{}   {}", v.code, v.name));
        b.mark_drawing(&v.code);
        let orientation = inv
            .north_deg
            .map(|n| format!("N {}°", l.num(n, 1)))
            .unwrap_or_else(|| l.t("Nordrichtung prüfen", "Verificare il nord").into());
        b.para(
            &format!(
                "{} {}   /   1 : {:.0}    /    A4    /    {}    /    {} {}",
                l.t("Geschoss", "Piano"),
                v.floor,
                v.scale,
                orientation,
                v.ids.len(),
                if v.ids.len() == 1 {
                    l.t("Anschluss", "nodo")
                } else {
                    l.t("Anschlüsse", "nodi")
                }
            ),
            PET,
        );
        let k = 72000. / 25.4 / v.scale;
        let xy = |p: Pt| {
            let d = (p.v() - v.centre.v()) * k;
            (W * 0.5 + d.x as f32, 370. - d.y as f32)
        };
        let mut bottom = 220f32;
        for elem in &v.shapes {
            let (width, color) = match elem.layer {
                "KH-ZONE" | "KH-COLD" => (0.38, GREY),
                "KH-OUTER" => (0.90, DARK),
                "KH-EDGE" => (2.2, AMBER),
                "KH-POINT" => (1.2, AMBER),
                "KH-TAG" | "KH-LEADER" => (0.67, PET),
                "KH-WINDOW" | "KH-DOOR" => (2.2, SLATE),
                _ => (0.74, SLATE),
            };
            for (&a, &z) in elem
                .points
                .iter()
                .zip(elem.points.iter().cycle().skip(1))
                .take(elem.points.len() - usize::from(!elem.closed))
            {
                bottom = bottom.max(xy(a).1).max(xy(z).1);
                line(b, xy(a), xy(z), width, color);
            }
            if elem.layer == "KH-TAG"
                && let Some((id, code)) = elem.label.split_once(" / ")
            {
                let (x, y) = xy(elem.anchor);
                b.rect(x - 24.5, y - 10.5, 49., 21., PALE);
                for (offset, s, size, index, color) in
                    [(-2., id, 8., 1, PET), (6.7, code, 7.3, 1, DARK)]
                {
                    let width = b.fonts[index].measure(s, size).min(46.);
                    b.text(x - width / 2., y + offset, s, size, index, color, 46.);
                }
            }
        }
        b.y = bottom + 24.;
        b.para(l.t("Orange markiert die Anschlusskante oder ihre senkrechte Projektion. Die Kennung unter der Positionsnummer führt zum Detail.","L’arancione indica il nodo o la sua proiezione verticale. Il codice sotto il numero di posizione rimanda al dettaglio."),SLATE);
        let cell = |id: &str| -> String {
            let item = &lines[id];
            format!(
                "{}   /   {}   /   {} m",
                item.id,
                item.line.label(),
                l.num(item.line.metres, 2)
            )
        };
        for pair in v.ids.chunks(2) {
            let mut cells = vec![cell(&pair[0]), String::new()];
            if pair.len() > 1 {
                cells[1] = cell(&pair[1]);
            }
            b.row(&[&cells[0], &cells[1]], &[258., 259.], false);
        }
    }
}

fn localized(s: &str, l: Lang) -> String {
    s.split_once(" / ")
        .map(|(de, it)| l.t(de, it))
        .unwrap_or(s)
        .into()
}
