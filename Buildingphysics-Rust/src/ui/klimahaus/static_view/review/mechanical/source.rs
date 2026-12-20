use super::*;
use review::mechanical::catalogue::URL;
impl Editor {
    fn load(&mut self, ui: &mut Ui, l: Lang) {
        if let Some(rx) = &self.loader {
            match rx.try_recv() {
                Ok(value) => {
                    self.loader = None;
                    match value {
                        Ok(list) => {
                            self.catalogue = Some(list);
                            self.error.clear();
                        }
                        Err(e) => {
                            self.error = e;
                            self.catalogue = None;
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.loader = None;
                    self.error = l.t("Datei nicht lesbar", "File non leggibile").into();
                }
                Err(_) => {
                    text(
                        ui,
                        l.t(
                            "Messpunkte werden gelesen …",
                            "Lettura dei punti di prova …",
                        ),
                    );
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(100));
                    return;
                }
            }
        }
        let title = if self.catalogue.is_none() {
            l.t(
                "Geräteliste lokal übernehmen",
                "Importa elenco VMC in locale",
            )
        } else {
            l.t(
                "Andere Liste lokal übernehmen",
                "Importa altro elenco in locale",
            )
        };
        #[cfg(not(windows))]
        field(
            ui,
            l.t("Pfad zur Geräteliste", "Percorso elenco VMC"),
            &mut self.path,
        );
        if row(ui, "vmc-open", "FolderOpen", title) {
            #[cfg(windows)]
            let selected = rfd::FileDialog::new()
                .add_filter(l.t("Geräteliste", "Elenco VMC"), &["xlsm", "xlsx"])
                .pick_file();
            #[cfg(not(windows))]
            let selected = Some(self.path.trim().trim_matches('"'))
                .filter(|s| !s.is_empty() && !s.starts_with("//") && !s.contains("://"))
                .map(std::path::PathBuf::from);
            if let Some(path) = selected {
                let (tx, rx) = std::sync::mpsc::channel();
                self.catalogue = None;
                self.error.clear();
                self.loader = Some(rx);
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Catalogue::register(&path).map_err(|e| e.to_string()));
                    ctx.request_repaint();
                });
            }
        }
        ui.hyperlink_to(
            l.t(
                "Geräteliste bei der Agentur",
                "Elenco sul sito dell’Agenzia",
            ),
            l.t(
                URL,
                "https://www.agenziacasaclima.it/it/elenco-ventilazione-meccanica--10-1181.html",
            ),
        );
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
    }
    fn pick(&mut self, ui: &mut Ui, l: Lang, d: &mut Unit, hp: bool) {
        self.load(ui, l);
        if let Some(list) = &self.catalogue {
            text(
                ui,
                &format!(
                    "{} {} · {} {}",
                    list.products,
                    l.t("Geräte", "apparecchi"),
                    list.points.len(),
                    l.t("Messpunkte", "punti di prova")
                ),
            );
            if !list.skipped.is_empty() {
                note(
                    ui,
                    &format!(
                        "{} · {}",
                        l.t(
                            "Zeilen ohne eindeutigen Prüfpunkt",
                            "Righe senza punto di prova univoco"
                        ),
                        list.skipped.join(", ")
                    ),
                    true,
                );
            }
            field(
                ui,
                l.t("Hersteller oder Gerät", "Produttore o modello"),
                &mut self.query,
            );
            let query = self.query.trim().to_lowercase();
            let title = d.selected().map_or_else(
                || l.t("Messpunkt wählen", "Scegli il punto").to_owned(),
                |p| format!("{} · {} m³/h", p.title, number(l, p.flow)),
            );
            ComboBox::from_id_salt("vmc-point")
                .selected_text(title)
                .width(ui.available_width() - 10.)
                .height(340.)
                .truncate()
                .show_ui(ui, |ui| {
                    let mut n = 0;
                    for p in &list.points {
                        if (p.kind == Kind::Pump) != hp || !p.title.to_lowercase().contains(&query)
                        {
                            continue;
                        }
                        n += 1;
                        let cap = format!(
                            "{} · {} m³/h · {} % · {} Wh/m³",
                            p.title,
                            number(l, p.flow),
                            number(l, p.recovery),
                            l.num(p.specific, 3)
                        );
                        ui.push_id((p.row, p.position, p.kind as u8), |ui| {
                            if ui
                                .selectable_label(d.point.as_ref() == Some(p), cap)
                                .clicked()
                            {
                                d.point = Some(p.clone());
                                d.kind = p.kind;
                            }
                        });
                    }
                    if n == 0 {
                        text(
                            ui,
                            l.t("Keine passenden Messpunkte", "Nessun punto compatibile"),
                        );
                    }
                });
        }
        if let Some(p) = d.selected() {
            pair(ui, l.t("Messpunkt", "Punto di prova"), p.location());
            pair(ui, l.t("Bauart", "Tipo"), p.kind.label(l));
            pair(
                ui,
                l.t("Referenz und Maximum", "Riferimento e massimo"),
                format!("{} / {} m³/h", l.num(p.reference, 1), number(l, p.maximum)),
            );
            pair(
                ui,
                l.t("Wärme und Feuchte", "Calore e umidità"),
                format!("{} % · {} %", number(l, p.recovery), number(l, p.latent)),
            );
            pair(ui, "SFP", format!("{} Wh/m³", l.num(p.specific, 3)));
            pair(ui, "SHA-256", p.sha256.get(..16).unwrap_or("–"));
            if row(
                ui,
                "vmc-point-drop",
                "History",
                l.t("Messpunkt lösen", "Scollega il punto"),
            ) {
                d.point = None;
            }
        }
    }
    pub(super) fn source(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        d: &mut Unit,
        hp: bool,
        i: usize,
        measures: &mut BTreeMap<String, f64>,
    ) {
        choice(ui, l, "source", &mut d.source, Source::ALL, Source::label);
        if d.source == Source::Catalogue {
            self.pick(ui, l, d, hp);
        } else {
            if hp {
                pair(ui, l.t("Bauart", "Tipo"), Kind::Pump.label(l));
            } else {
                choice(ui, l, "kind", &mut d.kind, &Kind::ALL[..4], Kind::label);
            }
            field(
                ui,
                l.t("Gerätebezeichnung", "Nome apparecchio"),
                &mut d.name,
            );
            if d.source == Source::DefaultValues {
                if let Some((r, f)) = d.kind().fallback() {
                    let ratio = if hp && d.exchanger == Some(false) {
                        0.
                    } else {
                        r
                    };
                    let latent = if d.enthalpy == Some(true) && !hp {
                        f
                    } else {
                        0.
                    };
                    text(
                        ui,
                        &format!(
                            "B.2 · {} % / {} % · 0,40 Wh/m³",
                            l.num(ratio, 0),
                            l.num(latent, 0)
                        ),
                    );
                }
                if hp {
                    note(ui,l.t("Heizleistungen vor dem Abzug eingeben. Der Rechenlauf zieht einmal 10 % ab.","Inserire le potenze termiche lorde. Il calcolo applica una volta la riduzione del 10 %."),false);
                }
            }
            if d.source == Source::Special {
                tri(
                    ui,
                    l,
                    l.t(
                        "Prototyp oder Sonderanfertigung",
                        "Prototipo o apparecchio su misura",
                    ),
                    &mut d.special,
                );
            }
        }
        if hp {
            tri(
                ui,
                l,
                l.t(
                    "Passiver Wärmetauscher vorhanden",
                    "Scambiatore passivo presente",
                ),
                &mut d.exchanger,
            );
        } else {
            tri(
                ui,
                l,
                l.t(
                    "Wärmetauscher mit Feuchterückgewinnung",
                    "Scambiatore con recupero di umidità",
                ),
                &mut d.enthalpy,
            );
        }
        if matches!(d.source, Source::DefaultValues | Source::Catalogue) {
            ui.checkbox(
                &mut d.summer,
                l.t(
                    "Temperaturverhältnis auch im Sommer ansetzen",
                    "Applicare il rapporto di temperatura anche in estate",
                ),
            );
            text(ui,l.t("Die Ableitung ersetzt die entsprechenden Werte im Rechenlauf. Nach dem Lösen gelten wieder die manuellen Eingaben.","I valori derivati sostituiscono quelli corrispondenti nel calcolo. Scollegando la fonte tornano validi gli inserimenti manuali."));
        }
        for (base, cap, max) in [
            (
                "vent_ref",
                l.t("Referenz je Gerät", "Riferimento per unità"),
                false,
            ),
            (
                "vent_max",
                l.t("Maximum je Gerät", "Massimo per unità"),
                true,
            ),
        ] {
            let key = review::ventilation::name(base, i);
            let mut n = measures.get(&key).copied();
            if let Some(value) = d
                .selected()
                .and_then(|p| if max { p.maximum } else { Some(p.reference) })
            {
                if n.is_some_and(|x| (x - value).abs() > 1e-6)
                    && row(
                        ui,
                        &format!("vmc-remove-{base}"),
                        "History",
                        &format!(
                            "{} · {cap}",
                            l.t(
                                "Abweichenden Handwert löschen",
                                "Rimuovi valore manuale discordante"
                            )
                        ),
                    )
                {
                    measures.remove(&key);
                }
            } else {
                let old = n;
                opt(ui, l, cap, &mut n, "m³/h", 0.01, 1e7);
                if n != old {
                    if let Some(v) = n {
                        measures.insert(key, v);
                    } else {
                        measures.remove(&key);
                    }
                }
            }
        }
        field(
            ui,
            l.t("Beleg oder Prüfbericht", "Prova o rapporto"),
            &mut d.reference,
        );
    }
}
