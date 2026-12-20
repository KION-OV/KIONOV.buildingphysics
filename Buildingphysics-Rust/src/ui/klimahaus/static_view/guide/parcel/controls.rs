use super::*;
fn code(l: Lang, plot: &Plot, n: u32) -> String {
    let label = plot.spec(n).map_or("–", |s| wk::site_label(s.kind, l));
    format!("{n} · {label}")
}

pub(super) fn choose(
    ui: &mut Ui,
    l: Lang,
    p: &mut Plot,
    sel: &mut usize,
    deleting: &mut bool,
) -> bool {
    let old = *sel;
    let mut add = false;
    let title = |n: usize| {
        if n == 0 {
            l.t("Grundstücksgrenze", "Confine del lotto").to_owned()
        } else {
            let a = &p.areas[n - 1];
            let name = if a.name.is_empty() {
                l.t("Teilfläche", "Superficie")
            } else {
                &a.name
            };
            format!("{n} · {name}")
        }
    };
    let w = ui.available_width();
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_id_salt("plot-ring")
            .width((w - 175.).clamp(135., 420.))
            .truncate()
            .selected_text(title(*sel))
            .show_ui(ui, |ui| {
                for n in 0..=p.areas.len() {
                    ui.selectable_value(sel, n, title(n));
                }
            });
        if p.areas.len() < 256 {
            add = ui.button(l.t("+ Teilfläche", "+ Superficie")).clicked();
        }
    });
    if *sel != old {
        *deleting = false
    }
    if add {
        let rows = p.rows();
        let row = (16..=32).find(|r| !rows.contains(r)).unwrap_or(15);
        p.areas.push(Area {
            row,
            ..Default::default()
        });
        *sel = p.areas.len();
        *deleting = false;
        return true;
    }
    if *sel > 0 && *deleting {
        note(
            ui,
            l.t(
                "Gewählte Teilfläche aus dem Entwurf entfernen?",
                "Rimuovere la superficie selezionata dalla bozza?",
            ),
            true,
        );
        let mut yes = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button(l.t("Behalten", "Mantieni")).clicked() {
                *deleting = false;
            }
            yes = ui.button(l.t("Entfernen", "Rimuovi")).clicked();
        });
        if yes {
            p.areas.remove(*sel - 1);
            *sel = 0;
            *deleting = false;
            return true;
        }
    } else if *sel > 0
        && row(
            ui,
            "kh-plot-remove",
            "Trash",
            l.t("Teilfläche entfernen", "Rimuovi superficie"),
        )
    {
        *deleting = true;
    }
    false
}

fn rows(
    ui: &mut Ui,
    id: &str,
    l: Lang,
    p: &Plot,
    n: &mut Option<u32>,
    first: u32,
    blank: &str,
) -> bool {
    let old = *n;
    let title = |v: Option<u32>| v.map_or_else(|| blank.to_owned(), |v| code(l, p, v));
    ComboBox::from_id_salt(id)
        .width(ui.available_width().min(480.))
        .height(350.)
        .truncate()
        .selected_text(title(*n))
        .show_ui(ui, |ui| {
            ui.selectable_value(n, None, blank);
            for i in first..=32 {
                ui.selectable_value(n, Some(i), title(Some(i)));
            }
        });
    *n != old
}
pub(super) fn assign(ui: &mut Ui, l: Lang, p: &mut Plot, sel: usize) -> bool {
    let mut changed = false;
    ui.push_id(("plot-ring-controls",sel),|ui|{
        let name=if sel==0{&mut p.name}else{&mut p.areas[sel-1].name};
        changed |= ui.add(egui::TextEdit::singleline(name).background_color(WHITE).desired_width(ui.available_width())
          .hint_text(l.t("Bezeichnung","Nome"))).changed();
        if sel==0{
            text(ui,l.t("Gebäudeprojektion als Dach","Proiezione dell’edificio come tetto"));
            let mut roof=p.auto_roof;
            if rows(ui,"plot-auto",l,p,&mut roof,16,l.t("Alle Dächer selbst zeichnen","Disegna tutti i tetti")){
                p.auto_roof=roof;
                changed=true
            }
            text(ui,l.t("Restfläche","Superficie residua"));
            let mut rest=p.remainder;
            if rows(ui,"plot-rest",l,p,&mut rest,14,l.t("Jede Fläche einzeln zuordnen","Assegna ogni superficie")){
                p.remainder=rest;changed=true
            }
            text(ui,l.t("Beläge und Abläufe unter Beläge zuordnen. Dachüberstände zusätzlich zeichnen. Bei eigener Dachkontur die gesamte Gebäudeprojektion abdecken.",
                "Assegna pavimentazioni e deflussi in Finiture. Aggiungi gli sporti. Se disegni i tetti, copri tutta la proiezione dell’edificio."));
        }else{
            let mut n=Some(p.areas[sel-1].row).filter(|n|*n>0);
            text(ui,l.t("Zeile der Wasserbilanz","Riga del bilancio idrico"));
            if rows(ui,"plot-row",l,p,&mut n,14,l.t("Ausgegrenzt","Esclusa")){
                let a=&mut p.areas[sel-1];
                a.row=n.unwrap_or(0);
                if a.row<16{a.roof=false}
                changed=true;
            }
            let a=&mut p.areas[sel-1];
            if a.row==0{note(ui,l.t("Ausschluss in der Bezeichnung begründen, etwa angrenzender Wald.","Motiva l’esclusione nel nome, per esempio bosco adiacente."),true);}
            if a.row>=16 {
                changed |= ui.checkbox(&mut a.roof,l.t("Dachfläche oder Überstand","Tetto o sporto")).changed();
            }
        }
    });
    changed
}
pub(super) fn ring(p: &mut Plot, sel: usize) -> &mut Vec<Pt> {
    if sel == 0 {
        &mut p.boundary
    } else {
        &mut p.areas[sel - 1].ring
    }
}
pub(super) fn points(ui: &mut Ui, l: Lang, p: &mut Plot, sel: usize) -> bool {
    let coords = ring(p, sel);
    let mut remove = None;
    let mut insert = None;
    let mut changed = false;
    heading(
        ui,
        l.t(
            "Modellkoordinaten in Metern",
            "Coordinate del modello in metri",
        ),
    );
    text(
        ui,
        l.t(
            "Eckpunkte der Reihe nach eingeben. Die letzte Kante schließt automatisch.",
            "Inserisci i vertici in ordine. L’ultimo lato si chiude automaticamente.",
        ),
    );
    let width = ((ui.available_width() - 122.) * 0.5).clamp(65., 160.);
    let count = coords.len();
    let mut axis = |ui: &mut Ui, x: &mut f64, prefix: &str| {
        let dv = egui::DragValue::new(x)
            .prefix(prefix)
            .speed(0.01)
            .min_decimals(2)
            .max_decimals(6)
            .range(-1e7..=1e7)
            .custom_parser(|q| {
                q.trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
            });
        changed |= ui.add_sized([width, 32.], dv).changed();
    };
    for (i, q) in coords.iter_mut().enumerate() {
        ui.push_id(("plot-vertex", sel, i), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{:02}", i + 1));
                axis(ui, &mut q.x, "X ");
                axis(ui, &mut q.y, "Y ");
                if count < 128
                    && ui
                        .button("+")
                        .on_hover_text(l.t("Punkt danach einfügen", "Inserisci vertice dopo"))
                        .clicked()
                {
                    insert = Some(i + 1)
                }
                if ui
                    .button("−")
                    .on_hover_text(l.t("Punkt entfernen", "Rimuovi vertice"))
                    .clicked()
                {
                    remove = Some(i)
                }
            })
        });
    }
    if count < 128
        && row(
            ui,
            "kh-plot-point",
            "Plus",
            l.t("Punkt hinzufügen", "Aggiungi vertice"),
        )
    {
        insert = Some(count)
    }
    if let Some(i) = insert {
        let q = if count >= 2 && i < count {
            let a = coords[i - 1];
            let b = coords[i];
            Pt {
                x: (a.x + b.x) * 0.5,
                y: (a.y + b.y) * 0.5,
            }
        } else {
            coords.last().copied().unwrap_or_default()
        };
        coords.insert(i, q);
        changed = true
    } else if let Some(i) = remove {
        coords.remove(i);
        changed = true
    }
    changed
}
fn option(
    ui: &mut Ui,
    id: &str,
    l: Lang,
    v: &mut u8,
    end: u8,
    label: fn(u8, Lang) -> &'static str,
) -> bool {
    let old = *v;
    ComboBox::from_id_salt(id)
        .width(ui.available_width().min(480.))
        .height(350.)
        .truncate()
        .selected_text(if old == 0 {
            l.t("Bitte auswählen", "Seleziona")
        } else {
            label(old, l)
        })
        .show_ui(ui, |ui| {
            for n in 1..=end {
                ui.selectable_value(v, n, label(n, l));
            }
        });
    *v != old
}
pub(super) fn materials(ui: &mut Ui, l: Lang, p: &mut Plot, q: Option<&Layout>) -> bool {
    let mut changed = false;
    text(
        ui,
        l.t(
            "Eine Zeile fasst gleichartige Flächen mit demselben Ablauf zusammen.",
            "Ogni riga raggruppa superfici dello stesso tipo con lo stesso deflusso.",
        ),
    );
    for n in p.rows() {
        let title = format!(
            "Wkw {n}{}",
            q.and_then(|m| m.allocated.get(&n))
                .map(|a| format!("    ·    {} m²", l.num(*a, 4)))
                .unwrap_or_default()
        );
        if let Some(s) = Spec::fixed(n) {
            pair(ui, &title, wk::site_label(s.kind, l));
            continue;
        }
        ui.push_id(("plot-material", n), |ui| {
            let mut s = p.spec(n).unwrap_or_default();
            heading(ui, &title);
            let mut edit = option(ui, "plot-kind", l, &mut s.kind, 14, wk::site_label);
            text(ui, l.t("Ablauf", "Deflusso"));
            edit |= option(ui, "plot-route", l, &mut s.route, 6, wk::route_label);
            if edit {
                p.types.insert(n, s);
                changed = true;
            }
            if let Some(k) = wk::coefficient(s.kind) {
                text(ui, &format!("ψ    {}", l.num(k, 2)))
            }
            if (8..=12).contains(&s.kind) {
                text(
                    ui,
                    l.t(
                        "Die Schichtdicke nach dem Übernehmen bei Grundstücksflächen ergänzen.",
                        "Dopo l’applicazione inserisci lo spessore in Superfici del lotto.",
                    ),
                );
            }
        });
    }
    changed
}
pub(super) fn balance(ui: &mut Ui, l: Lang, q: Option<&Layout>) {
    let Some(q) = q else { return };
    heading(ui, l.t("Horizontale Projektion", "Proiezione orizzontale"));
    for (name, a) in [
        (l.t("Grundstück", "Lotto"), q.area_m2),
        (l.t("Ausgegrenzt", "Esclusa"), q.excluded_m2),
        (
            l.t("Bezugsfläche", "Superficie di riferimento"),
            q.reference_m2,
        ),
        (
            l.t("Gebäudeprojektion", "Proiezione edificio"),
            q.projection_m2,
        ),
        (l.t("Dächer", "Tetti"), q.roofs_m2),
        (
            l.t("Gewichtete Fläche", "Superficie ponderata"),
            q.sealed_m2,
        ),
    ] {
        pair(ui, name, format!("{} m²", l.num(a, 4)));
    }
    heading(ui, l.t("Teilflächen auf KH-30-0", "Superfici in KH-30-0"));
    for part in &q.parts {
        let label = if part.name.is_empty() {
            part.role.label(l)
        } else {
            &part.name
        };
        let spec = part
            .spec
            .map(|s| {
                format!(
                    "Wkw {} · {} · {}",
                    part.row,
                    wk::site_label(s.kind, l),
                    wk::route_label(s.route, l)
                )
            })
            .unwrap_or_default();
        pair(
            ui,
            &format!("{} · {label}", part.id),
            format!("{} m²", l.num(part.geometry.area_m2, 4)),
        );
        if !spec.is_empty() {
            text(ui, &spec)
        }
    }
    text(ui,l.t("Nach dem Übernehmen unter Pläne → Prüfpläne öffnen. Grenzverlauf, Beläge und Dachüberstände am Lageplan prüfen.","Dopo l’applicazione apri le tavole di verifica. Confronta confini, pavimentazioni e sporti con il rilievo."));
}
