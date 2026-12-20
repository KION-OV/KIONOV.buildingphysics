//! Source links go to the existing check sheets for this exact floor or wall.
use super::*;

pub(super) fn panel(ui: &mut Ui, l: Lang, b: &Book, page: &kh::aid::Page) -> Option<usize> {
    let a = &b.aid;
    let f = a.level(page.floor)?;
    let elements = if page.vertical {
        a.vertical
            .iter()
            .filter(|e| e.floor == page.floor && page.shows(&e.id))
            .collect::<Vec<_>>()
    } else {
        a.horizontal
            .iter()
            .filter(|e| e.floor == page.floor)
            .collect::<Vec<_>>()
    };
    heading(ui, l.t("Zeichenhilfe 2026", "Guida al disegno 2026"));
    text(ui,l.t("Geometrietabellen ab A2 in die KlimaHaus-Arbeitskopie einfügen. Änderungen in KIONOV.plan bleiben in der Zeichnung.","Incollare le tabelle geometriche da A2 nella copia CasaClima. Le modifiche in KIONOV.plan restano nel disegno."));
    let ready = [a.ready_levels(), a.ready_vertical(), a.ready_horizontal()];
    let count = ready.iter().filter(|x| **x).count();
    pair(
        ui,
        l.t("Geometrietabellen", "Tabelle geometriche"),
        format!("{count} / 3"),
    );
    for (ok, what) in ready.into_iter().zip([
        l.t("BGF und Volumen", "SLR e volume"),
        l.t("Wände", "Pareti"),
        l.t("Decken und Dächer", "Solai e tetti"),
    ]) {
        if !ok {
            note(
                ui,
                &format!("{} · {what}", l.t("Keine TSV", "TSV assente")),
                true,
            );
        }
    }
    if a.example {
        note(
            ui,
            l.t("Beispiel mit Annahmen", "Esempio con ipotesi"),
            true,
        );
    }
    if page.vertical {
        pair(
            ui,
            l.t("Wände auf dem Blatt", "Pareti in tavola"),
            elements.len().to_string(),
        );
        pair(
            ui,
            l.t("Brutto", "Lorda"),
            n(l, elements.iter().map(|e| e.gross_m2).sum(), 3, "m²"),
        );
        pair(
            ui,
            l.t("Öffnungen", "Aperture"),
            n(l, elements.iter().map(|e| e.openings_m2).sum(), 3, "m²"),
        );
        text(
            ui,
            l.t(
                "Die Öffnungen sind in der Bruttofläche enthalten.",
                "Le aperture sono incluse nella superficie lorda.",
            ),
        );
    } else {
        pair(ui, l.t("BGF", "SLR"), n(l, f.gross_m2, 3, "m²"));
        pair(ui, l.t("NGF", "SNR"), n(l, f.net_m2, 3, "m²"));
        pair(ui, l.t("Volumen", "Volume"), n(l, f.volume_m3, 3, "m³"));
        if let Some(h) = f.equivalent_height_m {
            pair(
                ui,
                if f.weighted {
                    l.t("Mittlere Höhe", "Altezza media")
                } else {
                    l.t("Höhe", "Altezza")
                },
                n(l, h, 3, "m"),
            );
        }
    }
    for (i, s) in b.drawings[7].iter().enumerate() {
        let matches = if page.vertical {
            b.walls.get(s.ref_idx).is_some_and(|w| {
                w.code == s.code
                    && w.floor == page.floor
                    && w.items
                        .iter()
                        .any(|t| elements.iter().any(|e| e.key == t.key))
            })
        } else {
            b.areas
                .get(s.ref_idx)
                .is_some_and(|t| t.floor == page.floor && t.code == s.code)
                || b.volumes
                    .get(s.ref_idx)
                    .is_some_and(|t| t.floor == page.floor && t.code == s.code)
        };
        if matches
            && row(
                ui,
                &format!("kh-aid-{}", s.code),
                "Table2",
                &format!("{} · {}", s.code, l.t("Nachrechnen", "Verifica")),
            )
        {
            return Some(i);
        }
    }
    if let Some(r) = &a.radon {
        heading(ui, "Nature · Radon");
        text(ui, &format!("{} · {} · {}", r.code, r.district, r.zone));
        if let Some(q) = r.notice {
            note(ui, q, true);
        }
        if let Some(q) = r.blocked {
            note(
                ui,
                &format!(
                    "{} {q}",
                    l.t(
                        "Keine TSV-Dateien zum Radonschutz.",
                        "Dati da incollare non disponibili."
                    )
                ),
                true,
            );
        } else {
            text(
                ui,
                l.t(
                    "Radon-D3 und Radon-D5 · Werte ab D3 und D5 einfügen. D4 enthält eine Formel.",
                    "Radon-D3 e Radon-D5 · Incollare i valori da D3 e D5. D4 contiene una formula.",
                ),
            );
        }
    }
    if let Some(light) = &a.daylight {
        heading(ui, l.t("Nature · Tageslicht", "Nature · Luce naturale"));
        if light.single_from_use && !light.rooms.is_empty() {
            text(
                ui,
                l.t(
                    "Wohnung 1 aus der Nutzung I6 = 2. Zuordnung im Plan prüfen.",
                    "Unità 1 dalla destinazione I6 = 2. Verificare sulla tavola.",
                ),
            );
        }
        if light.skipped > 0 {
            text(
                ui,
                &format!(
                    "{} · {}",
                    light.skipped,
                    l.t(
                        "Arbeitsplätze oder Gästezimmer separat prüfen.",
                        "Postazioni di lavoro o camere per ospiti da verificare separatamente."
                    )
                ),
            );
        }
        for r in &light.rooms {
            text(
                ui,
                &format!(
                    "R{} · {} · {} {}",
                    r.index,
                    r.name,
                    l.t("Zeile", "Riga"),
                    r.row
                ),
            );
            if let Some(v) = r.glass_m2 {
                pair(
                    ui,
                    l.t("Glas / erforderlich", "Vetro / richiesto"),
                    format!("{} / {}", n(l, v, 5, "m²"), n(l, r.required_m2, 5, "m²")),
                );
                if v + 1e-8 < r.required_m2 {
                    note(
                        ui,
                        l.t(
                            "Flächenanteil zu gering. Weitere Nachweise nach Abschnitt 6.1 prüfen.",
                            "Rapporto insufficiente. Valutare le altre verifiche del punto 6.1.",
                        ),
                        true,
                    );
                }
            }
        }
        if light.ready() {
            text(ui,l.t("Tageslicht.csv ordnet die Fenster zu. Die Einfügedateien beginnen bei D2 und J2. A–C einzeln eintragen.","Tageslicht.csv riporta gli abbinamenti. Incollare i dati da D2 e J2. Compilare A–C singolarmente."));
            if light.manual_from_row.is_some() {
                note(
                    ui,
                    "Ab C308 fehlt die Auswahlliste. Den Wert aus Hinweise.md übernehmen.",
                    true,
                );
            }
        }
    }
    if let Some(air) = &a.ventilation {
        heading(ui, l.t("Nature · Lüftung", "Nature · Ventilazione"));
        if let Some(note_text) = air.notice {
            text(ui, note_text);
        }
        for u in &air.units {
            let id = format!("U{}", u.id);
            let name = u.name.trim();
            let label = if name.is_empty() || name.eq_ignore_ascii_case(&id) {
                id
            } else {
                format!("{id} · {name}")
            };
            text(ui, &format!("{label} · {}", n(l, u.volume_m3, 2, "m³")));
            let load = |v: Option<f64>| v.map(|x| n(l, x, 1, "m³/h")).unwrap_or_else(|| "–".into());
            pair(
                ui,
                l.t("Auslegung / Bedarf", "Progetto / richiesta"),
                format!("{} / {}", load(u.design_m3h), load(Some(u.required_m3h))),
            );
            pair(
                ui,
                l.t("Wirksame Referenz", "Riferimento effettivo"),
                load(u.reference_m3h),
            );
            if let Some(q) = u.design_m3h.filter(|v| *v + 1e-8 < u.required_m3h) {
                let diff = u.required_m3h - q;
                let missing = if diff < 0.1 {
                    "< 0,1 m³/h".to_string()
                } else {
                    load(Some(diff))
                };
                note(
                    ui,
                    &format!(
                        "{} {missing}",
                        l.t(
                            "Für 0,4 Luftwechsel pro Stunde fehlen",
                            "Per 0,4 ricambi all’ora mancano"
                        )
                    ),
                    true,
                );
            }
            for d in &u.devices {
                for w in &d.warnings {
                    note(
                        ui,
                        &format!("{} {} · {w}", l.t("Gerätezeile", "Riga impianto"), d.number),
                        true,
                    );
                }
                if d.effective
                    .zip(d.design_m3h)
                    .is_some_and(|(v, q)| v + 1e-8 < q)
                {
                    note(
                        ui,
                        &format!(
                            "{} {} · {}",
                            l.t("Gerätezeile", "Riga impianto"),
                            d.number,
                            l.t(
                                "Der wirksame Referenzluftstrom ist kleiner als die Auslegung.",
                                "La portata di riferimento effettiva è inferiore al progetto."
                            )
                        ),
                        true,
                    );
                }
                if d.ratio.is_some_and(|v| v > 70. + 1e-8) {
                    note(
                        ui,
                        l.t(
                            "Der Referenzluftstrom liegt über 70 % des Maximalstroms.",
                            "La portata di riferimento supera il 70 % della portata massima.",
                        ),
                        true,
                    );
                }
            }
        }
        if air.ready() {
            text(ui,l.t(
                "Lueftung.csv und drei Einfügedateien ab A2, E2 und G2. Formeln in D, F und I–K erhalten.",
                "Lueftung.csv e tre file da incollare da A2, E2 e G2. Mantenere le formule in D, F e I–K."));
        }
    }
    if !a.warnings.is_empty() {
        heading(ui, l.t("Hinweise zur Variante", "Note sulla variante"));
        for hint in &a.warnings {
            text(ui, hint);
        }
    }
    if !elements.is_empty() {
        heading(ui, l.t("Zuordnung zu den Zeilen", "Abbinamento alle righe"));
    }
    for e in elements {
        ui.separator();
        pair(
            ui,
            &format!("{} · {}", e.id, e.surface),
            n(l, e.gross_m2, 3, "m²"),
        );
        if let Some(layer) = e.layer {
            let kind = a.layer(layer);
            text(
                ui,
                &format!("{} · {}", kind.dxf, kind.material.as_deref().unwrap_or("–")),
            );
        }
        if let Some(v) = e.category {
            text(
                ui,
                &format!("{} {} · {}", l.t("Zeile", "Riga"), e.row, v.trim()),
            );
        }
        if let Some(m2) = e.projected_m2 {
            pair(
                ui,
                l.t("Projektion", "Proiezione"),
                format!("{} · {}°", n(l, m2, 3, "m²"), l.num(e.slope_deg, 2)),
            );
        }
        if let Some(s) = &e.stair_check {
            pair(
                ui,
                l.t("Prüfkontur", "Contorno di verifica"),
                n(l, s.reference_m2, 4, "m²"),
            );
            pair(
                ui,
                &format!("{} · {}", s.cut, l.t("In NGF abgezogen", "Detratto in SNR")),
                n(l, s.cut_m2, 4, "m²"),
            );
            note(
                ui,
                l.t(
                    "Durchgehende Decke. Außenmaße prüfen.",
                    "Solaio continuo. Verificare le misure esterne.",
                ),
                true,
            );
        } else if !e.drawn || !e.assigned() {
            note(
                ui,
                l.t(
                    "Zuordnung oder Kontur prüfen",
                    "Verificare abbinamento o contorno",
                ),
                true,
            );
        }
    }
    None
}

#[derive(Default)]
pub(super) struct Registration {
    #[cfg(not(windows))]
    path: String,
    error: String,
    busy: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
}
impl Registration {
    pub(super) fn show(&mut self, ui: &mut Ui, l: Lang, a: &kh::aid::Aid) -> bool {
        if let Some(rx) = &self.busy {
            use std::sync::mpsc::TryRecvError;
            match rx.try_recv() {
                Ok(Ok(())) => {
                    self.busy = None;
                    self.error.clear();
                    return true;
                }
                Ok(Err(e)) => {
                    self.busy = None;
                    self.error = e;
                }
                Err(TryRecvError::Disconnected) => {
                    self.busy = None;
                    self.error = l
                        .t("Dateiprüfung abgebrochen.", "Verifica del file interrotta.")
                        .into();
                }
                Err(TryRecvError::Empty) => {
                    text(
                        ui,
                        l.t("Prüfe Zeichenhilfe …", "Verifica della guida in corso …"),
                    );
                    return false;
                }
            }
        }
        let Some(air) = &a.ventilation else {
            return false;
        };
        if air.units.is_empty() {
            return false;
        }
        if air.supplied {
            text(
                ui,
                l.t(
                    "Geräteabgleich · ZIP der Zeichenhilfe geprüft",
                    "Verifica VMC · ZIP della guida verificato",
                ),
            );
            return false;
        }
        #[cfg(not(windows))]
        {
            text(
                ui,
                l.t(
                    "Pfad zur deutschen ZIP-Datei",
                    "Percorso dello ZIP italiano",
                ),
            );
            ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(ui.available_width()));
        }
        if row(
            ui,
            "aid-kit",
            "FolderOpen",
            l.t("Zeichenhilfe DE · ZIP einlesen", "Guida IT · Leggi ZIP"),
        ) {
            #[cfg(windows)]
            let selected = rfd::FileDialog::new()
                .add_filter("ZIP", &["zip"])
                .pick_file();
            #[cfg(not(windows))]
            let selected = Some(self.path.trim().trim_matches('"'))
                .filter(|s| !s.is_empty() && !s.starts_with("//") && !s.contains("://"))
                .map(PathBuf::from);
            if let Some(path) = selected {
                let (tx, rx) = std::sync::mpsc::channel();
                self.error.clear();
                self.busy = Some(rx);
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let _ = tx.send(kh::aid::air::register(&path, l).map_err(|e| e.to_string()));
                    ctx.request_repaint();
                });
            }
        }
        if !self.error.is_empty() {
            note(ui, &self.error, true);
        }
        false
    }
}
