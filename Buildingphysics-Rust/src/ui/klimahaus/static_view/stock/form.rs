use super::super::review::tri;
use super::*;
use kh::stock::{Door, Frame, Glass, Material, Position};

fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    l: Lang,
    name: &str,
    id: &str,
    value: &mut Option<T>,
    list: &[T],
    label: impl Fn(T, Lang) -> &'static str,
) -> bool {
    let old = *value;
    ui.label(name);
    ComboBox::from_id_salt(id)
        .width(ui.available_width() - 2.)
        .truncate()
        .selected_text(
            value
                .map(|v| label(v, l))
                .unwrap_or_else(|| l.t("Auswählen", "Seleziona")),
        )
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, l.t("Keine Angabe", "Nessun dato"));
            for &v in list {
                ui.selectable_value(value, Some(v), label(v, l));
            }
        });
    *value != old
}
pub(super) fn year(ui: &mut Ui, l: Lang, v: &mut Option<u16>, title: &str) {
    ui.horizontal_wrapped(|ui| {
        let mut active = v.is_some();
        if ui.checkbox(&mut active, title).changed() {
            *v = active.then_some(0);
        }
        if let Some(y) = v {
            ui.add(egui::DragValue::new(y).range(0..=9999));
            if *y == 0 {
                ui.colored_label(WARN, l.t("Jahr angeben", "Indicare l’anno"));
            }
        }
    });
}
fn value(
    ui: &mut Ui,
    l: Lang,
    label: &str,
    v: &mut Option<f64>,
    step: f64,
    max: f64,
    precision: usize,
) {
    ui.horizontal_wrapped(|ui| {
        let mut active = v.is_some();
        if ui.checkbox(&mut active, label).changed() {
            *v = active.then_some(0.);
        }
        if let Some(n) = v {
            ui.add(
                egui::DragValue::new(n)
                    .speed(step)
                    .range(0.0..=max)
                    .fixed_decimals(precision),
            );
        } else {
            ui.weak(l.t("offen", "da indicare"));
        }
    });
}
pub(super) fn line(ui: &mut Ui, l: Lang, title: &str, v: &mut String) {
    ui.label(title);
    ui.add(
        egui::TextEdit::singleline(v)
            .desired_width(ui.available_width())
            .char_limit(180)
            .hint_text(l.t(
                "Dokument, Seite oder Bauteilnummer",
                "Documento, pagina o numero elemento",
            )),
    );
}
fn window(ui: &mut Ui, l: Lang, spec: &Spec, q: &mut Entry) {
    let Some(w) = &spec.part.window else { return };
    if let Some(uw) = w.declared_uw {
        note(ui, &format!("Uw   {} W/(m²K)", l.num(uw, 3)), true);
        ui.checkbox(
            &mut q.replace_uw,
            l.t(
                "Erklärtes Uw zurücknehmen und neu berechnen",
                "Ritirare Uw dichiarato e ricalcolare",
            ),
        );
    }
    if choice(
        ui,
        l,
        l.t("C5 · Verglasung", "C5 · Vetro"),
        "glass",
        &mut q.glass,
        Glass::ALL,
        Glass::label,
    ) && q.glass.is_none()
    {
        q.gap_mm = None;
        q.glass_year = None;
    }
    if let Some(g) = q.glass {
        value(
            ui,
            l,
            l.t("Scheibenzwischenraum in mm", "Spessore vetrocamera in mm"),
            &mut q.gap_mm,
            0.5,
            150.,
            1,
        );
        year(
            ui,
            l,
            &mut q.glass_year,
            l.t("Abweichendes Glasjahr", "Anno del vetro diverso"),
        );
        if let Some(y) = g.first_year() {
            text(
                ui,
                &format!("{} {y}", l.t("Tabellenwert ab", "Valore tabellato dal")),
            );
        }
        if matches!(
            g,
            Glass::TripleClear | Glass::TripleAir | Glass::TripleArgon
        ) {
            text(
                ui,
                l.t(
                    "Nur für zwei gleich breite Scheibenzwischenräume.",
                    "Solo per due intercapedini dello stesso spessore.",
                ),
            );
        }
        if let Some((u, solar)) = q.gap_mm.and_then(|m| g.values(q.glass_year.or(q.year), m)) {
            ui.colored_label(
                PET,
                format!("Ug   {} W/(m²K)      g   {}", l.num(u, 2), l.num(solar, 2)),
            );
        } else {
            note(
                ui,
                l.t(
                    "Baujahr und Abstand prüfen. Ohne Tabellenwert ist ein eigener Nachweis nötig.",
                    "Controllare anno e distanza. In assenza di valore tabellato serve una prova.",
                ),
                true,
            );
        }
    }
    ui.add_space(6.);
    if choice(
        ui,
        l,
        l.t("C6–C8 · Rahmen", "C6–C8 · Telaio"),
        "frame",
        &mut q.frame,
        Frame::ALL,
        Frame::label,
    ) {
        q.frame_size = None;
    }
    if let Some(f) = q.frame {
        let (step, digits) = if f == Frame::Pvc { (1., 0) } else { (0.5, 1) };
        value(ui, l, f.dimension(l), &mut q.frame_size, step, 500., digits);
        text(
            ui,
            match f {
                Frame::Aluminium => l.t(
                    "Ohne Trennung 0 mm eintragen. Mit Trennung bis 28 mm.",
                    "Inserire 0 mm se assente. Taglio termico fino a 28 mm.",
                ),
                Frame::Pvc => l.t(
                    "Baujahr und Kammerzahl gemeinsam prüfen.",
                    "Verificare anno e numero di camere.",
                ),
                _ => l.t(
                    "Tabellierte Dicken in mm   50 · 60 · 70 · 90 · 110",
                    "Spessori tabellati in mm   50 · 60 · 70 · 90 · 110",
                ),
            },
        );
        if let Some(u) = q.frame_size.and_then(|sz| f.uf(q.year, sz)) {
            ui.colored_label(PET, format!("Uf   {} W/(m²K)", l.num(u, 2)));
        } else {
            note(
                ui,
                l.t(
                    "Profil ohne passenden Tabellenwert.",
                    "Profilo privo di valore tabellato applicabile.",
                ),
                true,
            );
        }
    }
    let label = l.t(
        "Sichtbreite aus dem Modell",
        "Larghezza a vista dal modello",
    );
    text(
        ui,
        &format!(
            "{label}   {} mm   ·   ψ   {} W/(m·K)",
            l.num(w.frame_mm, 1),
            l.num(w.edge_psi, 3)
        ),
    );
}
pub(super) fn edit(ui: &mut Ui, l: Lang, spec: &Spec, q: &mut Entry) {
    year(ui, l, &mut q.year, l.t("Baujahr", "Anno di costruzione"));
    match spec.part.kind {
        Kind::Door => {
            choice(
                ui,
                l,
                l.t("C4 · Tür nach Aufbau", "C4 · Tipo costruttivo porta"),
                "door",
                &mut q.door,
                Door::ALL,
                Door::label,
            );
            if let Some(d) = q.door {
                ui.colored_label(PET, format!("Ud   {} W/(m²K)", l.num(d.ud(), 2)));
            }
            text(ui, stock::message("door", l));
        }
        Kind::Window => window(ui, l, spec, q),
        _ => materials(ui, l, spec, q),
    }
}

fn materials(ui: &mut Ui, l: Lang, spec: &Spec, q: &mut Entry) {
    text(
        ui,
        l.t(
            "Eine Auswahl gilt für alle Lagen desselben Materials im gewählten Aufbau.",
            "La scelta si estende a tutti gli strati dello stesso materiale nella stratigrafia.",
        ),
    );
    let mut list = Vec::<&String>::new();
    for ply in &spec.part.layers {
        for key in std::iter::once(&ply.material).chain(ply.parallel.iter().map(|b| &b.material)) {
            if !list.contains(&key) {
                list.push(key);
            }
        }
    }
    for id in list {
        ui.push_id(id, |ui| {
            let mat = &spec.materials[id];
            let mut active = q.materials.contains_key(id);
            let name = mat
                .name
                .split_once(" / ")
                .map(|(de, it)| l.t(de, it))
                .unwrap_or(&mat.name);
            let label = format!("{id} · {name}   ·   λ {}", l.num(mat.lambda, 3));
            if ui.checkbox(&mut active, label).changed() {
                if active {
                    q.materials.insert(id.clone(), Default::default());
                } else {
                    q.materials.remove(id);
                }
            }
            let Some(m) = q.materials.get_mut(id) else {
                return;
            };
            let options = Material::ALL
                .iter()
                .copied()
                .filter(|v| v.tab() != "C3" || spec.part.kind.wall())
                .collect::<Vec<_>>();
            if choice(
                ui,
                l,
                l.t("Quelle oder Materialgruppe", "Fonte o gruppo"),
                "material",
                &mut m.value,
                &options,
                Material::label,
            ) {
                m.lambda = None;
                m.position = None;
                m.measured = false;
                m.source.clear();
            }
            let Some(v) = m.value else { return };
            if v.tab() == "C.1" {
                value(ui, l, "λ  W/(m·K)", &mut m.lambda, 0.001, 500., 4);
            }
            if v.tab() == "C3" || v.insulation() || v == Material::Report {
                year(
                    ui,
                    l,
                    &mut m.year,
                    l.t(
                        "Eigenes Baujahr dieser Schicht",
                        "Anno specifico dello strato",
                    ),
                );
            }
            if v.insulation() || v == Material::Report {
                let places = Position::ALL
                    .iter()
                    .copied()
                    .filter(|p| p.accepts(spec.part.kind))
                    .collect::<Vec<_>>();
                choice(
                    ui,
                    l,
                    l.t(
                        "C2 · Lage der Bestandsdämmung",
                        "C2 · Posizione isolante esistente",
                    ),
                    "position",
                    &mut m.position,
                    &places,
                    Position::label,
                );
                if let Some(pos) = m.position {
                    ui.checkbox(
                        &mut m.measured,
                        l.t(
                            "Dicke gesondert nachgewiesen",
                            "Spessore documentato a parte",
                        ),
                    );
                    if let Some([a, b]) = pos.limits_mm(m.year.or(q.year)) {
                        let limit = if a == b {
                            l.num(a, 0)
                        } else {
                            format!("{} / {}", l.num(a, 0), l.num(b, 0))
                        };
                        text(
                            ui,
                            &format!(
                                "{}   {limit} mm",
                                l.t("Ohne weiteren Nachweis", "Senza ulteriore prova")
                            ),
                        );
                    } else if !m.measured {
                        note(
                            ui,
                            l.t(
                                "C2 beginnt 1990. Jahr ergänzen oder Dicke belegen.",
                                "C2 parte dal 1990. Indicare l’anno o documentare lo spessore.",
                            ),
                            true,
                        );
                    }
                } else {
                    m.measured = false;
                }
            }
            if v.tab() == "C.1" || m.measured {
                line(
                    ui,
                    l,
                    l.t("Quelle zur Schicht", "Fonte per lo strato"),
                    &mut m.source,
                );
            }
            if let Some(x) = v.lambda(m.year.or(q.year), m.lambda) {
                ui.colored_label(
                    PET,
                    format!("{}   ·   λ   {} W/(m·K)", v.tab(), l.num(x, 4)),
                );
            }
            ui.add_space(6.);
        });
    }
    if q.materials
        .values()
        .any(|v| v.position == Some(Position::Top))
    {
        tri(
            ui,
            l,
            l.t("Fußbodenheizung", "Riscaldamento a pavimento"),
            &mut q.floor_heat,
        );
    } else {
        q.floor_heat = None;
    }
    if q.materials
        .values()
        .any(|v| v.position.is_some() && !v.measured)
    {
        tri(
            ui,
            l,
            l.t(
                "Dämmung beim Audit bestätigt",
                "Isolante confermato in sede di audit",
            ),
            &mut q.audited,
        );
    } else {
        q.audited = None;
    }
}
