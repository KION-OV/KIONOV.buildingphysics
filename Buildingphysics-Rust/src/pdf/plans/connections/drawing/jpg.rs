//! Original drawings for the agency's optional personal-detail pictures.
//! No catalogue images, files from WB.xlsm or macro execution.
use super::*;
mod canvas;
use canvas::Canvas;

pub(crate) fn render(
    schedule: &Schedule,
    section: &Section,
    sample: bool,
    l: Lang,
) -> Result<Vec<u8>> {
    let frame = View::frame(section).context("Schnittgeometrie fehlt / Geometria mancante")?;
    let mut image = Canvas::new()?;
    image.block(574., 62., 586., 716., PANEL);
    frame.draw(&mut image, section);
    image.text(
        574.,
        50.,
        l.t(
            "SCHNITT    /    Maße in mm    ·    ohne Maßstab",
            "SEZIONE    /    Quote in mm    ·    fuori scala",
        ),
        12.,
        1,
        PET,
        448.,
    );
    image.text(1037., 50., &section.code, 12., 1, DARK, 123.);
    let warning = if sample || section.example {
        l.t(
            "Beispiel   ·   Anschluss prüfen",
            "Esempio   ·   Verificare il nodo",
        )
    } else {
        l.t(
            "Entwurf   ·   Anschluss prüfen",
            "Bozza   ·   Verificare il nodo",
        )
    };
    image.text(101., 56., warning, 14., 1, AMBER, 446.);
    image.text(101., 92., &section.name, 23., 1, DARK, 446.);
    image.text(
        101.,
        119.,
        &format!(
            "{}  ·  {}  /  {}  ·  {}",
            l.t("Variante", "Variante"),
            schedule.variant,
            l.t("Revision", "Revisione"),
            schedule.revision
        ),
        13.,
        0,
        SLATE,
        446.,
    );
    image.text(
        101.,
        143.,
        &section.parts.join("   /   "),
        13.,
        1,
        DARK,
        446.,
    );
    layers(&mut image, section, l);
    image.block(101., 709., 446., 1., GREY);
    image.text(
        101.,
        732.,
        &format!(
            "{}   ·   {}    /    {} m",
            l.t("Positionen", "Posizioni"),
            section.count,
            l.num(section.length, 3)
        ),
        13.,
        1,
        DARK,
        446.,
    );
    image.text(
        101.,
        754.,
        l.t(
            "Aufbauten und Hinweise im Detailblatt prüfen.",
            "Verificare stratigrafie e note nella tavola del nodo.",
        ),
        12.,
        0,
        SLATE,
        446.,
    );
    image.text(
        101.,
        776.,
        &format!(
            "{}   {}    /    {}",
            l.t("Modell", "Modello"),
            schedule.model.chars().take(12).collect::<String>(),
            section.code
        ),
        11.,
        0,
        SLATE,
        446.,
    );
    image.text(101., 804., "KIONOV.buildingphysics", 11., 1, PET, 446.);
    image.text(
        574.,
        804.,
        l.t(
            "Projektschnitt   ·   kein Katalognachweis",
            "Sezione di progetto   ·   non valida come verifica da catalogo",
        ),
        11.,
        1,
        SLATE,
        585.,
    );
    image.encode()
}

fn layers(image: &mut Canvas, d: &Section, l: Lang) {
    let mut rows = Vec::new();
    for a in &d.layers {
        let mut name = localized(&a.name, l);
        if a.extra {
            name.push_str(l.t(" · ergänzt", " · aggiunto"))
        }
        if a.excluded {
            name.push_str(l.t(" · außerhalb", " · esterno"))
        }
        rows.push((
            a.id.as_str(),
            name,
            l.num(a.mm, 2),
            a.conductivity
                .map(|x| l.num(x, 3))
                .unwrap_or_else(|| "–".into()),
        ));
        if let Some((v, p, k)) = &a.parallel {
            rows.push((
                a.id.as_str(),
                format!("{} %   {}", l.num(*p * 100., 1), localized(v, l)),
                String::new(),
                l.num(*k, 3),
            ));
        }
    }
    if rows.is_empty() {
        image.text(
            101.,
            188.,
            l.t("Schichtaufbau ergänzen.", "Aggiungere la stratigrafia."),
            13.,
            1,
            AMBER,
            441.,
        );
        return;
    }
    image.block(101., 164., 446., 28., PALE);
    for (x, caption, w) in [
        (107., "ID", 39.),
        (149., l.t("Material", "Materiale"), 225.),
        (386., "mm", 63.),
        (460., "λ W/(mK)", 84.),
    ] {
        image.text(x, 183., caption, 12., 1, PET, w);
    }
    const MAX: usize = 28;
    let more = rows.len().saturating_sub(MAX);
    let pitch = ((if more > 0 { 476. } else { 502. }) / rows.len().min(MAX) as f32).min(30.);
    let pt = (pitch * 0.68).min(13.);
    for (i, (id, name, t, k)) in rows.into_iter().take(MAX).enumerate() {
        let y = 193. + pitch * i as f32;
        let base = y + pitch * 0.5 + pt * 0.34;
        if i % 2 == 1 {
            image.block(101., y, 446., pitch, PANEL)
        }
        image.text(107., base, id, pt, 1, PET, 39.);
        image.text(149., base, &name, pt, 0, DARK, 232.);
        image.text(386., base, &t, pt, 0, DARK, 67.);
        image.text(460., base, &k, pt, 0, DARK, 84.);
    }
    if more > 0 {
        image.text(
            101.,
            691.,
            &format!(
                "+ {more}   {}",
                l.t(
                    "weitere Zeilen im Detailblatt",
                    "altre righe nella tavola del nodo"
                )
            ),
            12.,
            1,
            AMBER,
            446.,
        );
    }
}
