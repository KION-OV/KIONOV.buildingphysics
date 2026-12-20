use super::*;
fn input(ui: &mut Ui, l: Lang, f: &Spec, s: &mut Sheet, a: &Application, fields: &kh::Fields) {
    let mut raw = s.values.get(&f.key).cloned().unwrap_or_default();
    let old = raw.clone();
    let title = if f.unit.is_empty() {
        f.title.clone()
    } else {
        format!("{} · {}", f.title, f.unit)
    };
    let width = ui.available_width() - 3.;
    match f.control {
        Control::Mark => {
            let mut on = raw == "yes";
            if ui.checkbox(&mut on, &title).changed() {
                raw = if on { "yes".into() } else { String::new() };
            }
        }
        Control::Choice => {
            text(ui, &title);
            let selected = f
                .options
                .iter()
                .find(|q| q.id == raw)
                .map_or(l.t("Offen", "Aperto"), |q| q.title);
            ComboBox::from_id_salt("choice")
                .width(width)
                .truncate()
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut raw, String::new(), l.t("Offen", "Aperto"));
                    for q in &f.options {
                        ui.selectable_value(&mut raw, q.id.into(), q.title);
                    }
                });
        }
        _ => {
            let hint = match f.control {
                Control::Date => l.t("JJJJ-MM-TT", "AAAA-MM-GG").to_owned(),
                Control::Year => l.t("JJJJ", "AAAA").to_owned(),
                _ => f.default.map(|t| a.field(fields, t)).unwrap_or_default(),
            };
            text(
                ui,
                &if f.default.is_some() && !hint.is_empty() && raw.is_empty() {
                    format!("{title} · {}", l.t("aus Projekt", "da progetto"))
                } else {
                    title
                },
            );
            ui.add(
                TextEdit::singleline(&mut raw)
                    .char_limit(240)
                    .desired_width(f32::INFINITY)
                    .hint_text(hint)
                    .margin(vec2(8., 6.)),
            );
            if f.validate(&raw).is_err() {
                ui.colored_label(
                    WARN,
                    match f.control {
                        Control::Date => l.t("Datum JJJJ-MM-TT", "Data AAAA-MM-GG"),
                        Control::Year => l.t("Jahr JJJJ", "Anno AAAA"),
                        Control::Percent => "0–100 %",
                        Control::Angle => "0–90°",
                        Control::Positive => "> 0",
                        Control::Count => l.t("Ganze Zahl", "Numero intero"),
                        _ => l.t("Eingabe prüfen", "Verificare il dato"),
                    },
                );
            }
        }
    }
    if old != raw {
        if raw.is_empty() {
            s.values.remove(&f.key);
        } else {
            s.values.insert(f.key.clone(), raw);
        }
    }
}
impl Extra {
    pub(super) fn edit_sheet(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        k: Kind,
        s: &mut Sheet,
        a: &Application,
        fields: &kh::Fields,
    ) {
        let list = k.groups(l);
        if list.len() > 1 {
            ComboBox::from_id_salt("supplement-section")
                .width(ui.available_width() - 2.)
                .truncate()
                .selected_text(list[self.group])
                .show_ui(ui, |ui| {
                    for (j, t) in list.iter().enumerate() {
                        ui.selectable_value(&mut self.group, j, *t);
                    }
                });
        }
        let batch = k == Kind::Concrete && self.group == 1;
        if batch {
            let labels = (1..=12)
                .map(|id| {
                    let name = s.get(&format!("name_{id}"));
                    format!(
                        "{id}  ·  {}",
                        if name.is_empty() {
                            l.t("Betonsorte", "Calcestruzzo")
                        } else {
                            name
                        }
                    )
                })
                .collect::<Vec<_>>();
            ComboBox::from_id_salt("batch")
                .width(ui.available_width() - 2.)
                .truncate()
                .selected_text(labels[self.row].as_str())
                .show_ui(ui, |ui| {
                    for (i, t) in labels.iter().enumerate() {
                        ui.selectable_value(&mut self.row, i, t);
                    }
                });
        }
        ui.add_space(6.);
        if self.group == 0 {
            match k{
 Kind::CertificateData=>text(ui,l.t("Bei Abschluss der Arbeiten beide Sprachfassungen und die zertifizierten Baueinheiten prüfen. Die Bauparzelle stammt aus dem Ansuchen und kann hier geändert werden.","A fine lavori verificare entrambe le versioni linguistiche e i subalterni certificati. La particella ripresa dalla domanda è modificabile qui.")),
 Kind::M2|Kind::M2It=>text(ui,l.t("Den Namen der erklärenden Person und die Gebäudeadresse in der Sprache des Formulars eintragen. Zu jeder Bindung Ja oder Nein wählen. Bei Bindungen das Gutachten beilegen.","Inserire il nome del dichiarante e l’indirizzo nella lingua del modulo. Indicare sì o no per ogni vincolo. In presenza di vincoli allegare il parere.")),
 Kind::B4=>text(ui,l.t("Seite 1 nur aus der hinterlegten Excel-Berechnung 2.0 bis 2.3 übernehmen.","Compilare pagina 1 solo con il calcolo Excel 2.0–2.3 depositato.")),
 Kind::B3=>text(ui,l.t("Baujahr unter Verfahren eintragen. Adresse und Rechnung werden aus dem Ansuchen übernommen.","Indicare l’anno nella procedura. Indirizzo e fatturazione provengono dalla domanda.")),
 Kind::Renewal=>text(ui,l.t("Datum als JJJJ-MM-TT. Bei fehlender Heizung oder Kühlung 0 kW eintragen.","Data in formato AAAA-MM-GG. In assenza di riscaldamento o raffrescamento indicare 0 kW.")),
 Kind::Concrete=>text(ui,l.t("Die Massen und Anteile werden aus allen erfassten Sorten berechnet.","Masse e quote sono calcolate su tutti i tipi inseriti.")),
 }
        }
        let row = format!("_{}", self.row + 1);
        let specs = sup::fields(k, l)
            .into_iter()
            .filter(|f| {
                f.group == self.group
                    && (!batch || f.key.ends_with(&row))
                    && !(k == Kind::B4
                        && f.group == 0
                        && f.widget != 0
                        && s.get("basis") != "filed"
                        && !s.marked(&f.key))
            })
            .collect::<Vec<_>>();
        if ui.available_width() >= 635. {
            for pair in specs.chunks(2) {
                ui.columns(2, |col| {
                    for (u, f) in col.iter_mut().zip(pair) {
                        u.push_id(&f.key, |u| input(u, l, f, s, a, fields));
                    }
                });
                ui.add_space(3.);
            }
        } else {
            for f in &specs {
                ui.push_id(&f.key, |u| input(u, l, f, s, a, fields));
                ui.add_space(4.);
            }
        }
        if matches!(k, Kind::Renewal | Kind::Concrete) {
            ui.add_space(8.);
            summary(ui, l, &sup::assess(k, s, a, fields));
        }
        if !specs.is_empty() {
            let warn = specs
                .iter()
                .filter(|q| q.required && q.value(s, a, fields).is_empty())
                .count();
            if warn > 0 {
                ui.add_space(6.);
                text(
                    ui,
                    &format!(
                        "{}   ·   {warn}",
                        l.t("Offene Angaben im Abschnitt", "Dati mancanti nella sezione")
                    ),
                );
            }
        }
    }
}
