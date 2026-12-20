//! Support dimensions are derived, never an independent free height.
use super::*;
use crate::{klimahaus::static137::review::joint::plinth::Support, library::components};

pub(super) fn edit(ui: &mut Ui, l: Lang, part: &components::Spec, spec: &mut Spec) {
    heading(ui, l.t("Auflager im Schnitt", "Appoggi nella sezione"));
    text(ui,l.t(
        "Wand und Schwelle getrennt festlegen. Schichten oberhalb der gewählten Kante enden vor dem Auflager. Die Angaben gelten für diesen Plattenaufbau.",
        "Impostare separatamente parete e soglia. Gli strati sopra il bordo scelto si fermano davanti all’appoggio. I dati valgono per questa platea."));
    let build = Support::signature(part);
    for (key, title, choice) in [
        (
            "kh-wall-seat",
            l.t("Unter der Außenwand", "Sotto la parete esterna"),
            &mut spec.wall_support,
        ),
        (
            "kh-door-seat",
            l.t("Unter der Türschwelle", "Sotto la soglia"),
            &mut spec.door_support,
        ),
    ] {
        ui.push_id(key, |ui| {
            text(ui, title);
            select(ui, l, part, &build, choice);
        });
    }
    text(ui,l.t("Nur für den örtlichen Wärmefluss. Tragfähigkeit, Lastverteilung und Abdichtung gesondert nachweisen.",
        "Solo per il flusso termico locale. Verificare a parte portata, distribuzione dei carichi e impermeabilizzazione."));
}

fn select(
    ui: &mut Ui,
    l: Lang,
    part: &components::Spec,
    build: &str,
    choice: &mut Option<Support>,
) {
    let layers = &part.part.layers;
    let label = |i: usize| {
        if i == 0 {
            return l
                .t("Schichten durchlaufen lassen", "Strati continui")
                .to_owned();
        }
        let Some(p) = layers.get(i - 1) else {
            return "–".to_owned();
        };
        let raw = part
            .materials
            .get(&p.material)
            .map(|v| v.name.as_str())
            .unwrap_or(&p.material);
        let name = raw
            .split_once(" / ")
            .map(|(de, it)| l.t(de, it))
            .unwrap_or(raw);
        let height = layers.iter().skip(i).map(|p| p.mm).sum::<f64>();
        format!(
            "{} B{i} · {name} · {} mm",
            l.t("Über", "Sopra"),
            l.num(height, 1)
        )
    };
    let stale = choice
        .as_ref()
        .is_some_and(|s| s.build != build || s.layer >= layers.len());
    let selected = choice.as_ref().map_or(0, |s| s.layer);
    let shown = if stale {
        l.t("Schicht neu wählen", "Riselezionare strato").into()
    } else {
        label(selected)
    };
    egui::ComboBox::from_id_salt("layer")
        .selected_text(shown)
        .width((ui.available_width() - 8.).clamp(115., 420.))
        .show_ui(ui, |ui| {
            for i in 0..layers.len().max(1) {
                if ui
                    .selectable_label(!stale && selected == i, label(i))
                    .clicked()
                    && (stale || selected != i)
                {
                    if i == 0 {
                        *choice = None;
                    } else if let Some(s) = choice.as_mut() {
                        s.layer = i;
                        s.build = build.into();
                        s.assumed = true;
                    } else {
                        *choice = Some(Support {
                            layer: i,
                            build: build.into(),
                            material: String::new(),
                            lambda: 0.,
                            source: l.t("Annahme im Entwurf", "Ipotesi di progetto").into(),
                            assumed: true,
                        });
                    }
                }
            }
        });
    let Some(s) = choice else { return };
    if s.build != build || s.layer >= layers.len() {
        note(
            ui,
            l.t(
                "Aufbau geändert. Die frühere Auflagerhöhe gilt nicht mehr.",
                "Stratigrafia modificata. L’altezza precedente non è più valida.",
            ),
            true,
        );
        return;
    }
    pair(
        ui,
        l.t(
            "Höhe bis Fertigfußboden",
            "Altezza fino al pavimento finito",
        ),
        n(l, layers.iter().skip(s.layer).map(|p| p.mm).sum(), 1, "mm"),
    );
    field(
        ui,
        l.t("Auflagermaterial", "Materiale di appoggio"),
        &mut s.material,
    );
    val(ui, "λ", &mut s.lambda, 0., 500., 0.001, "W/(mK)");
    ui.checkbox(
        &mut s.assumed,
        l.t("Auflager als Annahme", "Appoggio ipotizzato"),
    );
    field(
        ui,
        l.t("Grundlage des Auflagers", "Fonte per l’appoggio"),
        &mut s.source,
    );
    if s.lambda < 0.0001 || s.material.trim().is_empty() || s.source.trim().is_empty() {
        note(
            ui,
            l.t(
                "Material, Wärmeleitfähigkeit und Grundlage ergänzen.",
                "Indicare materiale, conduttività e fonte.",
            ),
            true,
        );
    }
}
