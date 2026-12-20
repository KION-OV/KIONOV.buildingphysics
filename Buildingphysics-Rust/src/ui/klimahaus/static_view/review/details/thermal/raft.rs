//! Attach the outside level to the slab revision. The analytical ground
//! sheet retains ownership of soil and perimeter insulation parameters.
use super::*;
use crate::{
    klimahaus::{geometry::Foundation, static137::ground},
    library::joints::Kind,
    ui::style::val,
};
use joint::{Survey, plinth::Spec};
mod support;

pub(super) fn edit(
    ui: &mut Ui,
    l: Lang,
    c: &Case,
    cfg: &Settings,
    survey: &mut Survey,
    r: &Row,
    floors: &[ground::Reading],
    open: &mut bool,
    back: Option<&str>,
) -> bool {
    let q = &r.link;
    if q.kind != Kind::Ground && !(q.kind == Kind::Threshold && q.slab_key.is_some()) {
        *open = false;
        return false;
    }
    let title = l.t(
        "Sockelhöhe und Randdämmung",
        "Quota e isolamento dello zoccolo",
    );
    if !*open {
        if !row(ui, "kh-raft-data", "layers", title) {
            return false;
        }
        *open = true;
    }
    if action(
        ui,
        "kh-raft-back",
        back.unwrap_or_else(|| l.t("Zurück zu den Anschlussangaben", "Torna ai dati del nodo")),
        "back",
        false,
    ) {
        *open = false;
        return false;
    }
    heading(ui, title);
    let Some((id, key)) = q
        .slab_key
        .as_ref()
        .and_then(|k| c.parts.assignments.get(k).map(|key| (k, key)))
    else {
        note(
            ui,
            l.t(
                "Zuerst den Bodenaufbau zuweisen.",
                "Assegnare la stratigrafia del pavimento.",
            ),
            true,
        );
        return true;
    };
    let floor = floors
        .iter()
        .find(|f| f.link.first() == Some(14) && f.link.keys.contains(id));
    let row = floor.and_then(|f| f.link.detail);
    pair(ui, l.t("Gründungsplatte", "Platea"), key);
    pair(
        ui,
        l.t("Erdreichblatt", "Foglio terreno"),
        row.map(|n| n.to_string()).unwrap_or_else(|| "–".into()),
    );
    let assigned = cfg.gauge.is_some_and(|g| g.foundation == Foundation::Raft) && row.is_some();
    if !assigned {
        note(ui,l.t("Unter Eingaben die Gründungsplatte F2 und Bodenart 11 wählen. Danach die detaillierte Erdreichrechnung aktualisieren.",
               "Negli input scegliere la platea F2 e il tipo 11. Poi aggiornare il calcolo analitico del terreno."),true);
    }
    let mut enabled = survey.rafts.contains_key(key);
    if ui
        .add_enabled(
            assigned || enabled,
            egui::Checkbox::new(
                &mut enabled,
                l.t(
                    "Gelände für diesen Aufbau ansetzen",
                    "Imposta quota per questa stratigrafia",
                ),
            ),
        )
        .changed()
    {
        if !enabled {
            survey.rafts.remove(key);
        } else if let Some(row) = row {
            survey.rafts.insert(
                key.clone(),
                Spec {
                    row,
                    source: l.t("Annahme im Entwurf", "Ipotesi di progetto").into(),
                    drop_mm: 150.,
                    continuous: false,
                    wall_support: None,
                    door_support: None,
                    assumed: true,
                },
            );
        }
    }
    let Some(spec) = survey.rafts.get_mut(key) else {
        return true;
    };
    if row != Some(spec.row) {
        note(
            ui,
            l.t(
                "Die Zeile hat sich geändert. Zuordnung prüfen und neu auswählen.",
                "La riga è cambiata. Verificare e selezionare di nuovo l’associazione.",
            ),
            true,
        );
    }
    text(ui,l.t("Die Höhe gilt auch für Türschwellen auf derselben Platte. Bezug ist die Oberkante des fertigen Bodens innen.",
        "La quota vale anche per le soglie sulla stessa platea. Il riferimento è il piano finito interno."));
    ui.push_id(("kh-soil", key), |ui| {
        val(
            ui,
            l.t(
                "Gelände unter Fertigfußboden",
                "Terreno sotto pavimento finito",
            ),
            &mut spec.drop_mm,
            0.,
            1500.,
            1.,
            "mm",
        );
        ui.checkbox(
            &mut spec.assumed,
            l.t("Beispielannahme", "Ipotesi di esempio"),
        );
        field(
            ui,
            l.t("Quelle oder Annahme", "Fonte o ipotesi"),
            &mut spec.source,
        );
    });
    let cell = |col: &str| {
        cfg.fields
            .get(&format!("{}!{col}", ground::SHEET))
            .and_then(|v| v.number())
    };
    pair(
        ui,
        l.t("Wärmeleitfähigkeit Boden", "Conduttività del terreno"),
        reading(l, cell("G6"), "W/(mK)"),
    );
    let edge = ["E", "F", "G"].map(|v| cell(&format!("{v}{}", spec.row)));
    if edge.iter().flatten().any(|q| *q != 0.) {
        pair(
            ui,
            l.t("Randdämmung · Rn", "Isolamento perimetrale · Rn"),
            reading(l, edge[0], "m²K/W"),
        );
        pair(
            ui,
            l.t("Dicke / Tiefe", "Spessore / profondità"),
            format!(
                "{} / {}",
                reading(l, edge[1], "m"),
                reading(l, edge[2], "m")
            ),
        );
    } else {
        text(
            ui,
            l.t(
                "Im Erdreichblatt ist keine vertikale Randdämmung angesetzt.",
                "Nel foglio terreno non risulta un isolamento verticale perimetrale.",
            ),
        );
    }
    let present = edge.into_iter().all(|v| v.is_some_and(|x| x > 0.));
    if present || spec.continuous {
        ui.checkbox(
            &mut spec.continuous,
            l.t(
                "Bündig bis zum Fertigfußboden dämmen",
                "Isola a filo fino al pavimento finito",
            ),
        );
        if spec.continuous {
            if let Some(depth) = edge[2].filter(|_| present) {
                pair(
                    ui,
                    l.t("Gesamthöhe ab Dämmfuß", "Altezza totale dell’isolamento"),
                    n(l, depth * 1000. + spec.drop_mm, 1, "mm"),
                );
                text(ui,l.t(
                    "In Zeichnung und 2D-Prüfung ersetzt die Dämmung den äußeren Plattenrand. Die Tiefe D zählt ab Gelände. Auflager und Abdichtung gesondert prüfen.",
                    "Nel disegno e nella verifica 2D l’isolamento sostituisce il bordo esterno della platea. D parte dal terreno. Verificare appoggio e impermeabilizzazione."
                ));
            } else {
                note(
                    ui,
                    l.t(
                        "Rn, dn und D ergänzen oder die Option abwählen.",
                        "Completare Rn, dn e D oppure disattivare l’opzione.",
                    ),
                    true,
                );
            }
        } else {
            text(
                ui,
                l.t(
                    "Die Dämmung liegt außen und beginnt am Gelände.",
                    "L’isolamento è esterno e parte dal terreno.",
                ),
            );
        }
    }
    if let Some(part) = c.parts.get(id) {
        support::edit(ui, l, part, spec);
    }
    text(
        ui,
        l.t(
            "Bodenwerte und Randdämmung unter „Erdreich im Detail“ ändern.",
            "Modificare i dati e l’isolamento perimetrale nel calcolo analitico del terreno.",
        ),
    );
    true
}

pub(super) fn boundary(ui: &mut Ui, l: Lang, b: &joint::numerical::Soil) {
    let t = &b.climate;
    heading(ui, l.t("Bodenplatte und Erdreich", "Platea e terreno"));
    note(ui, &b.joint.spec.source, b.joint.spec.assumed);
    pair(
        ui,
        l.t(
            "Gelände unter Fertigfußboden",
            "Terreno sotto pavimento finito",
        ),
        n(l, b.joint.spec.drop_mm, 1, "mm"),
    );
    pair(
        ui,
        l.t("Erdreich im kältesten Monat", "Terreno nel mese più freddo"),
        n(l, t.ground_c, 3, "°C"),
    );
    pair(ui, "fi", l.num(t.fi, 5));
    pair(ui, "B′", n(l, b.characteristic_m, 4, "m"));
    pair(ui, "Hg / A", n(l, b.hg_w_k / b.area_m2, 5, "W/(m²K)"));
    if let Some(e) = b.joint.rim {
        pair(
            ui,
            l.t("Randdämmung", "Isolamento perimetrale"),
            format!(
                "{} mm / {} W/(mK)",
                l.num(e.width_m * 1000., 1),
                l.num(e.lambda(), 4)
            ),
        );
        pair(
            ui,
            l.t("Lage", "Posizione"),
            if b.joint.spec.continuous {
                l.t(
                    "Bündig bis Fertigfußboden",
                    "A filo fino al pavimento finito",
                )
            } else {
                l.t("Außen ab Gelände", "All’esterno dal terreno")
            },
        );
    }
    if let Some(s) = b.joint.spec.selected() {
        heading(ui, l.t("Auflager im Schnitt", "Appoggio nella sezione"));
        pair(
            ui,
            &format!("{} B{}", l.t("Über", "Sopra"), s.layer),
            s.caption(l),
        );
        pair(ui, "λ", n(l, s.lambda, 4, "W/(mK)"));
        let origin = if s.assumed {
            l.t("Annahme", "Ipotesi")
        } else {
            l.t("Quelle", "Fonte")
        };
        note(ui, &format!("{origin} · {}", s.source), s.assumed);
    }
    text(ui,l.t("Am unteren Rand des Erdreichblocks gilt für die Temperaturprüfung das verschobene Monatsmittel. Für den Wärmeverlust ist dieser Rand adiabatisch.",
        "Al bordo inferiore del terreno la verifica della temperatura usa la media mensile traslata. Per il flusso termico il bordo è adiabatico."));
}
