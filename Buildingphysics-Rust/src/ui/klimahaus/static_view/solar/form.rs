use super::*;
use egui::DragValue;
fn value(ui: &mut Ui, name: &str, v: &mut f64, lo: f64, hi: f64, unit: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(
            DragValue::new(v)
                .speed(0.01)
                .range(lo..=hi)
                .min_decimals(2)
                .max_decimals(5)
                .suffix(unit),
        );
    });
}
fn draft(a: &Array, i: usize, l: Lang) -> String {
    format!(
        "{}-{:02}   ·   {}   ·   {} × {}",
        a.kind.code(),
        i + 1,
        a.kind.label(l),
        a.rows,
        a.columns
    )
}
fn controls(ui: &mut Ui, l: Lang, a: &mut Array, r: &Roof) {
    ui.horizontal_wrapped(|ui| {
        ui.label(l.t("Reihen", "File"));
        ui.add(DragValue::new(&mut a.rows).range(1..=1200));
        ui.label(l.t("Spalten", "Colonne"));
        ui.add(DragValue::new(&mut a.columns).range(1..=1200));
        ui.weak(format!("{} {}", a.count(), l.t("Module", "moduli")));
    });
    value(
        ui,
        l.t("Breite", "Larghezza"),
        &mut a.width,
        0.03,
        25.,
        " m",
    );
    value(
        ui,
        l.t("Länge", "Lunghezza"),
        &mut a.length,
        0.03,
        25.,
        " m",
    );
    value(
        ui,
        l.t("Netto je Modul", "Netta per modulo"),
        &mut a.net_m2,
        0.0001,
        625.,
        " m²",
    );
    if let Some(w) = &mut a.peak_w {
        value(
            ui,
            l.t("Leistung je Modul", "Potenza per modulo"),
            w,
            0.01,
            625000.,
            " Wp",
        )
    }
    value(
        ui,
        l.t("Spaltenabstand", "Distanza tra colonne"),
        &mut a.gap_x,
        0.,
        30.,
        " m",
    );
    value(
        ui,
        if r.pitched() {
            l.t(
                "Reihenabstand auf der Dachfläche",
                "Distanza tra file sulla falda",
            )
        } else {
            l.t("Reihenabstand horizontal", "Distanza orizzontale tra file")
        },
        &mut a.gap_y,
        0.,
        30.,
        " m",
    );
    if r.pitched() {
        ui.horizontal_wrapped(|ui| {
            ui.label(l.t("Dachseite", "Falda"));
            for (az, tilt) in r.directions() {
                if ui
                    .selectable_label(
                        (az - a.azimuth).abs() < 1e-6 && (tilt - a.tilt).abs() < 1e-6,
                        format!("{}° / {}°", l.num(az, 1), l.num(tilt, 1)),
                    )
                    .clicked()
                {
                    a.azimuth = az;
                    a.tilt = tilt;
                }
            }
        });
        tri(
            ui,
            l,
            l.t(
                "Dachparallel montiert oder integriert",
                "Complanare o integrato",
            ),
            &mut a.flush,
        );
    } else {
        value(
            ui,
            l.t("Azimut ab Süd", "Azimut da sud"),
            &mut a.azimuth,
            -180.,
            180.,
            "°",
        );
        value(
            ui,
            l.t("Neigung", "Inclinazione"),
            &mut a.tilt,
            0.,
            89.,
            "°",
        );
        tri(
            ui,
            l,
            l.t("Brüstung vorhanden", "Parapetto presente"),
            &mut a.parapet,
        );
        if a.parapet == Some(true) {
            fer_optional(
                ui,
                l,
                l.t("Niedrigste Brüstung", "Altezza minima parapetto"),
                &mut a.parapet_m,
                "m",
                0.,
                100.,
            );
            fer_optional(
                ui,
                l,
                l.t("Mittlere Höhe des Moduls", "Altezza mediana del modulo"),
                &mut a.middle_m,
                "m",
                0.,
                100.,
            );
        }
        if a.parapet == Some(false) {
            fer_optional(
                ui,
                l,
                l.t("Höchster Punkt über Dachfläche", "Punto più alto sul tetto"),
                &mut a.highest_m,
                "m",
                0.,
                100.,
            );
        }
    }
    if let Some(p) = &mut a.center {
        value(
            ui,
            l.t("Mittelpunkt X", "Centro X"),
            &mut p.x,
            -1e7,
            1e7,
            " m",
        );
        value(
            ui,
            l.t("Mittelpunkt Y", "Centro Y"),
            &mut p.y,
            -1e7,
            1e7,
            " m",
        );
    }
    ui.add_space(6.);
    text(ui,l.t("Azimut 0° liegt im Süden, −90° im Osten und +90° im Westen. Alle Felder derselben Technik benötigen die gleiche Ausrichtung und Neigung.","Azimut 0° a sud, −90° a est e +90° a ovest. Per la stessa tecnologia usare un unico orientamento e un’unica inclinazione."));
}
impl Draft {
    pub(super) fn placement(&mut self, ui: &mut Ui, l: Lang) {
        let Some(q) = &self.roof else { return };
        let r = match q {
            Ok(v) => v,
            Err(e) => {
                note(ui, e, true);
                return;
            }
        };
        let fields = &mut self.data.arrays;
        if r.north.is_none() {
            note(
                ui,
                l.t(
                    "Für die Dachbelegung die Nordrichtung im Projekt bestätigen.",
                    "Confermare il nord nel progetto per disporre i moduli.",
                ),
                true,
            );
        }
        if r.ridges.len() > 1 {
            note(
                ui,
                l.t(
                    "Mehrere Firste. Anlagenwerte direkt in der Anlagentechnik angeben.",
                    "Più colmi. Impostare i dati direttamente in Impianti tecnici.",
                ),
                true,
            );
        }
        if !r.pitched() {
            tri(
                ui,
                l,
                l.t("Flachdach bestätigt", "Tetto piano confermato"),
                &mut self.data.flat,
            )
        }
        let preview = self.preview.as_ref().and_then(|(_, p)| p.as_ref().ok());
        let mut append = None;
        ui.horizontal_wrapped(|ui| {
            for k in [Kind::Pv, Kind::Thermal] {
                let title = format!("+  {}", k.label(l));
                if ui
                    .add_enabled(
                        fields.len() < 40
                            && r.north.is_some()
                            && r.ridges.len() <= 1
                            && (r.pitched() || self.data.flat == Some(true)),
                        egui::Button::new(title),
                    )
                    .clicked()
                {
                    append = Some(k);
                }
            }
        });
        if let Some(kind) = append {
            let (azimuth, tilt) = fields
                .iter()
                .find(|f| f.kind == kind)
                .map(|a| (a.azimuth, a.tilt))
                .or_else(|| {
                    r.directions()
                        .into_iter()
                        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
                })
                .unwrap_or((0., 0.));
            fields.push(Array {
                kind,
                peak_w: if kind == Kind::Pv { Some(400.) } else { None },
                azimuth,
                tilt,
                ..Default::default()
            });
            self.index = fields.len() - 1;
        }
        if let Some(a) = fields.get(self.index) {
            ComboBox::from_id_salt("solar-groups")
                .width(ui.available_width() - 8.)
                .truncate()
                .selected_text(draft(a, self.index, l))
                .show_ui(ui, |ui| {
                    for (i, p) in fields.iter().enumerate() {
                        ui.selectable_value(&mut self.index, i, draft(p, i, l));
                    }
                });
        }
        let mut click = false;
        let mut remove = false;
        if let Some(a) = fields.get_mut(self.index) {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(a.center.is_none(), l.t("Automatisch", "Automatico"))
                    .clicked()
                {
                    a.center = None
                }
                if ui
                    .selectable_label(
                        a.center.is_some(),
                        l.t("Mittelpunkt setzen", "Fissa centro"),
                    )
                    .clicked()
                    && a.center.is_none()
                {
                    a.center = Some(
                        preview
                            .and_then(|p| p.fields.get(self.index))
                            .map(|f| f.center)
                            .or_else(|| r.rings.first()?.first().copied())
                            .unwrap_or_default(),
                    );
                }
                if ui.button(l.t("Feld entfernen", "Rimuovi campo")).clicked() {
                    remove = true;
                }
            });
            click = a.center.is_some();
        }
        if let Some((_, Err(e))) = &self.preview {
            note(ui, e, true)
        }
        if click {
            text(
                ui,
                l.t(
                    "Im Plan den Mittelpunkt anklicken oder die Koordinaten unten eingeben.",
                    "Fare clic sul centro in pianta o inserire le coordinate sotto.",
                ),
            )
        }
        if let Some(pt) = canvas::roof(ui, l, r, preview, self.index, click)
            && let Some(a) = fields.get_mut(self.index)
        {
            a.center = Some(pt);
        }
        if remove {
            fields.remove(self.index);
            self.index = self.index.min(fields.len().saturating_sub(1));
            return;
        }
        if let Some(a) = fields.get_mut(self.index) {
            ui.push_id(("solar-array", self.index), |ui| {
                controls(ui, l, a, r);
            });
        } else {
            text(ui,l.t("Ein Feld hinzufügen. Ohne Dachbelegung gelten die Eingaben aus der Anlagentechnik.","Aggiungere un campo. Senza campi valgono i dati in Impianti tecnici."));
        }
    }
    pub(super) fn details(&mut self, ui: &mut Ui, l: Lang, cfg: &Settings) {
        heading(ui, l.t("Gebäudeprojektion", "Proiezione dell’edificio"));
        if let Some(Ok(r)) = &self.roof {
            pair(
                ui,
                l.t("Fläche aus dem Modell", "Superficie da modello"),
                num(l, r.footprint, 4, "m²"),
            );
            if r.footprint.is_some() || self.data.projected {
                ui.checkbox(
                    &mut self.data.projected,
                    l.t(
                        "Modellfläche für J40 verwenden",
                        "Usa la superficie del modello per J40",
                    ),
                );
            }
        } else if let Some(Err(e)) = &self.roof {
            note(ui, e, true);
        }
        text(ui,l.t("Die Projektion erfasst die modellierte Außenkontur ab Erdgeschoss. Unbeheizte Gebäudeteile und Nebenanlagen prüfen. Bei abweichender Fläche J40 in der Anlagentechnik manuell angeben.","La proiezione usa il contorno modellato dal piano terra. Verificare parti non riscaldate e pertinenze. Se la superficie è diversa, compilare J40 in Impianti tecnici."));
        value(
            ui,
            l.t("Randabstand im Grundriss", "Margine in pianta"),
            &mut self.data.setback,
            0.,
            50.,
            " m",
        );
        if let Some((_, Ok(p))) = &self.preview {
            for f in &p.fields {
                heading(ui, &draft(&f.module, f.index, l));
                pair(
                    ui,
                    l.t("Nettofläche", "Superficie netta"),
                    num(l, Some(f.surface), 3, "m²"),
                );
                pair(
                    ui,
                    l.t("Grundriss mit Rahmen", "Pianta con telaio"),
                    num(l, Some(f.projected_m2), 3, "m²"),
                );
                if f.kind == Kind::Pv {
                    pair(
                        ui,
                        l.t("Spitzenleistung", "Potenza di picco"),
                        num(l, f.kw, 3, "kWp"),
                    )
                }
                pair(
                    ui,
                    l.t("Montage nach C.3", "Posa secondo C.3"),
                    f.installation.label(l),
                );
            }
        }
        if let Some((_, Err(e))) = &self.preview {
            note(ui, e, true);
        }
        let overrides = self.replaced(cfg);
        if !overrides.is_empty() {
            note(
                ui,
                &format!(
                    "{}   {}",
                    l.t("Abweichende manuelle Werte", "Valori manuali diversi"),
                    overrides.join(", ")
                ),
                true,
            );
            ui.checkbox(
                &mut self.replace,
                l.t(
                    "Durch Dachbelegung ersetzen",
                    "Sostituisci con i dati del tetto",
                ),
            );
        }
        if self.data.projected || !self.data.arrays.is_empty() {
            heading(ui, l.t("Quelle und Prüfung", "Fonte e verifica"));
            ui.add(
                TextEdit::singleline(&mut self.data.reference)
                    .desired_width(ui.available_width())
                    .hint_text(l.t("Planstand und Datenblatt", "Revisione e scheda tecnica"))
                    .char_limit(500),
            );
            ui.add_enabled(
                !self.data.reference.trim().is_empty(),
                egui::Checkbox::new(
                    &mut self.data.confirmed,
                    l.t(
                        "Fläche und Belegung geprüft",
                        "Superficie e disposizione verificate",
                    ),
                ),
            );
        }
        text(ui,l.t("Für Solarthermie die Nutzung, den Kollektortyp und die Kennwerte in der Anlagentechnik einstellen. Die automatische Belegung ist ein Vorschlag. Abstände, Verschattung und Montage prüfen.","Per il solare termico impostare utilizzo, tipo e parametri in Impianti tecnici. La disposizione automatica è una proposta. Verificare distanze, ombre e posa."));
        if (self.data.projected
            || !self.data.arrays.is_empty()
            || self.data.flat.is_some()
            || self.data.setback != 0.
            || !self.data.reference.is_empty())
            && ui
                .button(l.t("Dachbelegung zurücksetzen", "Azzera disposizione"))
                .clicked()
        {
            self.data = Survey {
                pvgis: self.data.pvgis.take(),
                parking: self.data.parking.take(),
                ..Default::default()
            };
            self.index = 0;
        }
    }
}
