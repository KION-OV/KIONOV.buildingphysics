use super::*;
fn grade(ui: &mut Ui, l: Lang, label: &str, grade: Outcome) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        let shade = match grade {
            Outcome::Met | Outcome::Exception => PET,
            Outcome::Failed => RED,
            _ => WARN,
        };
        ui.colored_label(shade, grade.label(l));
    });
}
fn opt_num(ui: &mut Ui, l: Lang, title: &str, v: &mut Option<f64>, unit: &str, step: f64) {
    ui.horizontal_wrapped(|ui| {
        let mut active = v.is_some();
        if ui.checkbox(&mut active, title).changed() {
            *v = active.then_some(0.);
        }
        if let Some(n) = v {
            ui.add(
                egui::DragValue::new(n)
                    .speed(step)
                    .min_decimals(3)
                    .max_decimals(6)
                    .suffix(unit),
            );
        } else {
            ui.weak(if unit == "°" {
                l.t("wie Dachfläche", "come la falda")
            } else {
                l.t("offen", "da verificare")
            });
        }
    });
}
pub(super) fn sides(ui: &mut Ui, l: Lang, q: &mut Entry, r: Option<&dormer::Row>) {
    let u = r
        .and_then(|v| v.roof_u)
        .map(|u| l.num(u, 5))
        .unwrap_or_else(|| "–".into());
    ui.label(
        egui::RichText::new(format!("{}   {u} W/(m²K)", l.t("U Dach", "U tetto")))
            .font(bold(14.))
            .color(PET),
    );
    text(
        ui,
        l.t(
            "Einen gemeinsamen Wert für alle Seiten oder je Aufbau einen Wert eintragen.",
            "Indicare un valore comune per tutte le pareti o un valore per ogni stratigrafia.",
        ),
    );
    let mut drop = None;
    let count = q.sides.len();
    for (i, u) in q.sides.iter_mut().enumerate() {
        ui.push_id(("dg-u", i), |ui| {
            let label = if count == 1 {
                l.t("U aller Seiten", "U di tutte le pareti").into()
            } else {
                format!("{} {}", l.t("U Aufbau", "U stratigrafia"), i + 1)
            };
            opt_num(ui, l, &label, u, " W/(m²K)", 0.001);
            if count > 1
                && ui
                    .small_button(l.t("Wert entfernen", "Rimuovi valore"))
                    .clicked()
            {
                drop = Some(i);
            }
        });
    }
    if let Some(i) = drop {
        q.sides.remove(i);
    }
    if q.sides.len() < 24
        && ui
            .button(l.t("Weiterer Aufbau", "Altra stratigrafia"))
            .clicked()
    {
        q.sides.push(None);
    }
    if let Some(r) = r {
        grade(
            ui,
            l,
            l.t("Gleicher U-Wert", "Stessa trasmittanza"),
            r.match_u,
        );
    }
    ui.add_space(6.);
    tri(
        ui,
        l,
        l.t("Anschluss ohne Wärmebrücke", "Nodo senza ponte termico"),
        &mut q.junction,
    );
    text(
        ui,
        l.t(
            "Bezug zu Detail und Aufbauten",
            "Riferimento a nodo e stratigrafie",
        ),
    );
    ui.add(
        egui::TextEdit::singleline(&mut q.reference)
            .char_limit(1024)
            .desired_width(ui.available_width()),
    )
    .on_hover_text(&q.reference);
}
pub(super) fn windows(ui: &mut Ui, l: Lang, q: &mut Entry, r: Option<&dormer::Row>) {
    if q.windows.is_empty() {
        ui.checkbox(
            &mut q.unglazed,
            l.t("Gaube ohne Verglasung", "Abbaino senza vetrate"),
        );
    }
    if q.unglazed {
        return;
    }
    text(ui,l.t("Die Richtung folgt der Dachfläche. Für seitliche Fenster die Richtung im Plan angeben, im Uhrzeigersinn ab der positiven Y-Achse.","La direzione segue la falda. Per le finestre laterali indicare la direzione in pianta, in senso orario dall’asse Y positivo."));
    let mut drop = None;
    for (i, g) in q.windows.iter_mut().enumerate() {
        ui.push_id(("dg-window", i), |ui| {
            let data = r.and_then(|v| v.windows.get(i));
            let dir = data.and_then(|q| q.direction);
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!(
                    "{} {}   ·   {}",
                    l.t("Fenster", "Finestra"),
                    i + 1,
                    sun::compass(dir, l)
                ));
                if ui
                    .small_button(l.t("Fenster entfernen", "Rimuovi finestra"))
                    .clicked()
                {
                    drop = Some(i);
                }
            });
            opt_num(
                ui,
                l,
                l.t("Eigener Winkel", "Angolo in pianta"),
                &mut g.plan_deg,
                "°",
                1.,
            );
            tri(
                ui,
                l,
                l.t("Sonnenschutz vorhanden", "Schermatura presente"),
                &mut g.protected,
            );
            if let Some(data) = data {
                let desc = match data.exception.as_deref() {
                    Some("N") => l.t("Nord", "Nord"),
                    Some("F") => l.t("Klimazone F", "Zona climatica F"),
                    _ => "A.9",
                };
                grade(ui, l, desc, data.shade);
            }
            ui.collapsing(
                l.t(
                    "Fenstermaße und Glas für Nature",
                    "Misure e vetro per Nature",
                ),
                |ui| {
                    opt_num(ui, l, l.t("Breite", "Larghezza"), &mut g.width, " m", 0.01);
                    opt_num(ui, l, l.t("Höhe", "Altezza"), &mut g.height, " m", 0.01);
                    let mut known = g.declaration.is_some();
                    if ui
                        .checkbox(
                            &mut known,
                            l.t(
                                "Glasfläche laut Leistungserklärung",
                                "Vetro da dichiarazione di prestazione",
                            ),
                        )
                        .changed()
                    {
                        g.declaration = known.then(Default::default);
                    }
                    if let Some(p) = g.declaration.as_mut() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(l.t("Flügel", "Ante"));
                            ui.add(egui::DragValue::new(&mut p.leaves).range(1..=128));
                            ui.add(
                                egui::DragValue::new(p.glass_m2.get_or_insert(0.))
                                    .speed(0.001)
                                    .min_decimals(3)
                                    .suffix(" m²"),
                            );
                        });
                        text(ui, l.t("Belegnummer", "Riferimento"));
                        ui.add(
                            egui::TextEdit::singleline(&mut p.source)
                                .char_limit(96)
                                .desired_width(ui.available_width()),
                        );
                    }
                },
            );
        });
        ui.add_space(6.);
    }
    if let Some(i) = drop {
        q.windows.remove(i);
    }
    if q.windows.len() < 64
        && ui
            .button(l.t("Fenster ergänzen", "Aggiungi finestra"))
            .clicked()
    {
        q.windows.push(Glazing::default());
    }
}
pub(super) fn all(ui: &mut Ui, l: Lang, s: &mut Survey, report: Option<&dormer::Summary>) {
    ui.label(
        egui::RichText::new(format!(
            "{}   {}",
            l.t("Erfasste Gauben", "Abbaini rilevati"),
            s.items.len()
        ))
        .font(bold(14.))
        .color(PET),
    );
    let mut on = s.total.is_some();
    if ui
        .checkbox(&mut on, l.t("Gesamtzahl bekannt", "Totale noto"))
        .changed()
    {
        s.total = on.then_some(s.items.len());
        s.all_confirmed = false;
    }
    if let Some(n) = &mut s.total {
        ui.horizontal_wrapped(|ui| {
            ui.label(l.t("Am Gebäude", "Nell’edificio"));
            if ui.add(egui::DragValue::new(n).range(1..=10000)).changed() {
                s.all_confirmed = false;
            }
        });
    }
    ui.checkbox(
        &mut s.all_confirmed,
        l.t(
            "Alle Gauben des Gebäudes angegeben",
            "Indicati tutti gli abbaini dell’edificio",
        ),
    );
    if let Some(data) = report {
        grade(
            ui,
            l,
            &format!(
                "{} {} · E / F",
                l.t("Klimazone", "Zona climatica"),
                data.zone
            ),
            data.climate,
        );
        grade(ui, l, l.t("Vollständigkeit", "Completezza"), data.count);
        for r in &data.rows {
            grade(
                ui,
                l,
                &format!("{} · R{}", r.position.id, r.position.room),
                r.outcome,
            );
        }
        note(
            ui,
            if data.eligible() {
                l.t("Alle angegebenen Gauben sind in der opaken Dachfläche enthalten. Aufbauten und Anschlüsse gesondert belegen.","Tutti gli abbaini indicati sono inclusi nella falda opaca. Documentare separatamente stratigrafie e nodi.")
            } else {
                l.t("Die Vereinfachung gilt für alle Gauben zusammen. Angaben prüfen oder die Hülle im Detail erfassen.","La semplificazione vale per tutti gli abbaini insieme. Controllare i dati o rilevare l’involucro in dettaglio.")
            },
            !data.eligible(),
        );
    }
}
pub(super) fn quantities(ui: &mut Ui, l: Lang, p: &Projection, row: Option<&dormer::Row>) {
    pair(
        ui,
        l.t("Grundriss", "Pianta"),
        n(l, p.projected_m2, 4, "m²"),
    );
    pair(
        ui,
        l.t("Anteil am Dach", "Quota sulla falda"),
        n(l, p.patch_m2, 4, "m²"),
    );
    pair(
        ui,
        &format!("{} R{}", l.t("Dachfläche", "Falda di"), p.room),
        n(l, p.roof_m2, 4, "m²"),
    );
    if let Some(q) = row {
        grade(ui, l, &format!("{} · KH-28-{}", p.id, p.floor), q.outcome);
    }
}
