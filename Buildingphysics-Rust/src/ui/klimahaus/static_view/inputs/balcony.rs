use super::*;
use kh::balcony::{SHEET, notice};

pub(super) fn caption(k: Key, l: Lang) -> String {
    if (193..=198).contains(&k.row) {
        return format!("T{} · {}", k.row - 192, l.t("Türbezeichnung", "Nome porta"));
    }
    let label = match k.col {
        5 => l.t("Balkonbezeichnung", "Nome balcone"),
        7 => l.t(
            "Bauteil für die Balkonhilfe",
            "Elemento per il calcolo del balcone",
        ),
        8 => l.t(
            "Zweite Auswahl ohne Bezug in AN",
            "Seconda scelta senza riferimento in AN",
        ),
        9 => l.t("Balkonlänge in m", "Lunghezza balcone in m"),
        39 => l.t("Wandtyp", "Materiale parete"),
        _ => "–",
    };
    format!("B{} · {label}", k.row.saturating_sub(203))
}

fn material(n: u32, l: Lang) -> &'static str {
    match n {
        1 => l.t("Stahlbeton", "Cemento armato"),
        2 => l.t("Ziegelmauerwerk", "Laterizio"),
        _ => l.t("Ohne Auswahl", "Nessuna scelta"),
    }
}

fn name(run: Option<&Run>, number: u32) -> String {
    let Some(s) = run.and_then(|r| r.plan.fields.get(&format!("{number}!B6"))) else {
        return number.to_string();
    };
    format!("{number} · {}", s.display())
}

impl Editor {
    pub(super) fn open_field(
        &mut self,
        k: Key,
        l: Lang,
        t: Arc<Template>,
        from: Option<&Run>,
        settings: &Settings,
    ) {
        let v = projected(k, &t, from, settings);
        self.selected = Some(k);
        self.options = None;
        self.choices = None;
        self.query.clear();
        self.message.clear();
        self.text = v.display();
        let special = t.book.sheets()[k.sheet as usize] == SHEET;
        self.text_type =
            matches!(v, Input::Text(_)) || special && k.col == 5 && matches!(v, Input::Blank);
        self.value = Some(v);
        if special && k.col == 39 {
            self.options = Some(
                (0..=2)
                    .map(|id| (Input::Number(f64::from(id)), material(id, l).into()))
                    .collect(),
            );
        } else if let Some(control @ (Control::Dropdown | Control::List)) = t.book.control(k) {
            let fields = from.map_or_else(|| settings.fields.clone(), |r| r.plan.fields.clone());
            let labels = if special {
                (1..=4)
                    .map(|n| (n, name(from, n)))
                    .collect::<BTreeMap<_, _>>()
            } else {
                BTreeMap::new()
            };
            match work(move || {
                let mut e = t.evaluate(&fields)?;
                let mut list = choices(&mut e, k, control)?;
                if special {
                    list.retain(|(v, _)| kh::balcony::check(k, v).is_ok());
                    for (v, s) in &mut list {
                        if let Some(n) = v.number()
                            && let Some(label) = labels.get(&(n as u32))
                        {
                            *s = label.clone();
                        }
                    }
                }
                Ok(list)
            }) {
                Ok(job) => self.choices = Some(job),
                Err(e) => self.message = e,
            }
        }
    }

    pub(super) fn balconies(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        t: Arc<Template>,
        from: Option<&Run>,
        settings: &Settings,
    ) {
        let helper = from.and_then(|r| r.result.balconies.as_ref());
        if row(
            ui,
            "kh-balcony-fields",
            "back",
            l.t("Alle Felder", "Tutti i campi"),
        ) {
            self.balcony = false;
            return;
        }
        let mut select = None;
        ScrollArea::vertical()
            .id_salt("kh-137-balcony")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                heading(ui, l.t("Balkonhilfe", "Calcolo balconi"));
                note(ui, notice(l), true);
                if let Some(h) = helper {
                    text(
                        ui,
                        &format!(
                            "K208 · {}   {} W/K",
                            l.t("Summe im Hilfsblatt", "Somma nel foglio ausiliario"),
                            h.total.display(l)
                        ),
                    );
                }
                if from.is_none() {
                    note(
                        ui,
                        l.t(
                            "Berechnung prüfen. Aktuell liegen keine Ergebnisse vor.",
                            "Verificare il calcolo. Risultati non disponibili.",
                        ),
                        true,
                    );
                }
                for i in 1..=4 {
                    let r = i + 203;
                    let entry = helper.and_then(|h| h.rows.iter().find(|q| q.row == r));
                    let at = |col: &str| t.input(&format!("{SHEET}!{col}{r}")).ok();
                    let n =
                        |col: &str| at(col).and_then(|k| projected(k, &t, from, settings).number());
                    let show = |s: Option<String>| s.unwrap_or_else(|| "–".into());
                    ui.add_space(8.);
                    ui.separator();
                    let title = format!("B{i} · {}", show(n("G").map(|v| name(from, v as u32))));
                    heading(ui, &title);
                    let length = show(n("I").map(|v| format!("{} m", l.num(v, 2))));
                    let kind = material(n("AM").unwrap_or(0.) as u32, l);
                    text(ui, &format!("{kind}   /   {length}"));
                    if let Some(line) = entry {
                        if let Some(b) = line.source_row {
                            text(
                                ui,
                                &format!(
                                    "G{b} · U   {} W/(m²K)     I{b} · {}   {}     AN{r}   {}",
                                    line.u_value.display(l),
                                    l.t("c innen", "c interna"),
                                    line.capacity.display(l),
                                    line.lookup.display(l)
                                ),
                            );
                        }
                        if !line.ready() {
                            note(
                                ui,
                                l.t(
                                    "Bauteil, Wandtyp und Länge ergänzen.",
                                    "Completare elemento, materiale e lunghezza.",
                                ),
                                false,
                            );
                        } else {
                            text(
                                ui,
                                &format!(
                                    "J{r} · ψ   {} W/(mK)     K{r}   {} W/K",
                                    line.psi.display(l),
                                    line.product.display(l)
                                ),
                            );
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        for (col, label) in [
                            ("G", l.t("Bauteil", "Elemento")),
                            ("AM", l.t("Wandtyp", "Parete")),
                            ("I", l.t("Länge", "Lunghezza")),
                        ] {
                            let id = format!("B{i} · {label}");
                            let (rect, _) =
                                ui.allocate_exact_size(egui::vec2(151., 32.), egui::Sense::hover());
                            if let Some(k) = at(col)
                                && btn(
                                    ui,
                                    rect,
                                    &format!("kh-balcony-{i}-{col}"),
                                    &id,
                                    "Pencil",
                                    false,
                                )
                            {
                                select = Some(k);
                            }
                        }
                    });
                }
            });
        if let Some(k) = select {
            self.open_field(k, l, t, from, settings);
        }
    }
}
