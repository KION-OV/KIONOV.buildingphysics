use super::*;
pub(in super::super::super) fn opt(
    ui: &mut Ui,
    l: Lang,
    name: &str,
    v: &mut Option<f64>,
    unit: &str,
    min: f64,
    max: f64,
) {
    ui.push_id(name, |ui| {
        ui.horizontal(|ui| {
            let wide = ui.available_width();
            let mut active = v.is_some();
            let check = ui
                .checkbox(&mut active, "")
                .on_hover_text(l.t("Angabe ein- oder ausschalten", "Attiva o disattiva il dato"));
            if check.changed() {
                *v = active.then_some(min);
            }
            if let Some(n) = v {
                ui.vertical(|ui| {
                    ui.set_width((wide - 37.).max(240.));
                    let step = match unit {
                        "EEI" | "W/(m·K)" => 0.001,
                        "m²K/W" => 0.01,
                        _ => 0.1,
                    };
                    val(ui, name, n, min, max, step, unit);
                });
            } else if ui
                .add(
                    egui::Label::new(egui::RichText::new(name).color(DIM).font(font(13.)))
                        .sense(egui::Sense::click()),
                )
                .clicked()
            {
                *v = Some(min);
            }
        });
    });
}
pub(in super::super) fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    l: Lang,
    k: &str,
    v: &mut T,
    choices: &[T],
    label: impl Fn(T, Lang) -> &'static str,
) {
    ComboBox::from_id_salt(k)
        .width(ui.available_width() - 10.)
        .selected_text(label(*v, l))
        .show_ui(ui, |ui| {
            for &c in choices {
                ui.selectable_value(v, c, label(c, l));
            }
        });
}
pub(super) fn show(ui: &mut Ui, l: Lang, q: &mut Choice, v: &Reading, s: &Summary) {
    let external = extra(&v.id);
    if external {
        choice(ui, l, "type", &mut q.kind, Kind::ALL, Kind::label);
        text(
            ui,
            l.t(
                "Dieses Gerät wird nur in der Nachweisprüfung geführt.",
                "Apparecchio considerato solo nella verifica dei requisiti.",
            ),
        );
    }
    let kind = if external { q.kind } else { v.kind };
    if !s.new || q.stage == Stage::Retained {
        choice(ui, l, "stage", &mut q.stage, Stage::ALL, Stage::label);
    }
    if v.id == "K1" || v.id == "K2" || v.id == "K-W" {
        if matches!(kind, Kind::Standard | Kind::Low) {
            tri(
                ui,
                l,
                l.t("Niedertemperaturkessel", "Caldaia a bassa temperatura"),
                &mut q.low_temp,
            );
        }
    }
    field(
        ui,
        l.t("Gerätebezeichnung", "Denominazione apparecchio"),
        &mut q.title,
    );
    field(
        ui,
        l.t(
            "Datenblatt, Bericht oder Begründung",
            "Scheda, relazione o motivazione",
        ),
        &mut q.reference,
    );
    if external || kind.pump() {
        opt(
            ui,
            l,
            l.t("Thermische Nennleistung", "Potenza termica nominale"),
            &mut q.rated,
            "kW",
            0.01,
            1e7,
        );
    } else if let Some(kw) = v.rated {
        pair(
            ui,
            l.t("Nennleistung", "Potenza nominale"),
            format!("{} kW", l.num(kw, 2)),
        );
    }
    if !s.new && q.stage == Stage::Retained {
        if kind.boiler() || kind == Kind::Stove {
            field(
                ui,
                l.t(
                    "Einbaudatum  ·  JJJJ-MM-TT",
                    "Data di installazione  ·  AAAA-MM-GG",
                ),
                &mut q.installed,
            );
            opt(
                ui,
                l,
                l.t(
                    "Gemessener Verbrennungswirkungsgrad",
                    "Rendimento di combustione misurato",
                ),
                &mut q.combustion,
                "%",
                0.,
                150.,
            );
        } else if kind == Kind::WaterHeater {
            opt(
                ui,
                l,
                l.t("Wärmedurchlasswiderstand", "Resistenza termica"),
                &mut q.insulation,
                "m²K/W",
                0.,
                100.,
            );
        } else if kind.pump() {
            heading(
                ui,
                l.t(
                    "Kennwerte für die Energiebilanz",
                    "Prestazioni per il bilancio",
                ),
            );
            origin(ui, l, q);
        }
        return;
    }
    if kind.pump() {
        pump(ui, l, q, v, s, kind, external);
    } else if kind == Kind::Biomass || kind == Kind::Stove {
        biomass(ui, l, q, kind);
    } else if kind.boiler() {
        heating(ui, l, q, v, external);
    } else if kind == Kind::Resistance {
        tri(
            ui,
            l,
            l.t("Einziges Heizsystem", "Unico impianto di riscaldamento"),
            &mut q.only,
        );
        tri(
            ui,
            l,
            l.t(
                "Elektronische Prioritätsregelung",
                "Controllo elettronico delle priorità",
            ),
            &mut q.priority,
        );
    } else if kind == Kind::WaterHeater {
        tri(
            ui,
            l,
            l.t("Im Freien aufgestellt", "Installato all’esterno"),
            &mut q.outdoors,
        );
        tri(
            ui,
            l,
            l.t(
                "Speicher im beheizten Raum",
                "Accumulo in ambiente riscaldato",
            ),
            &mut q.heated,
        );
        opt(
            ui,
            l,
            l.t("Wärmedurchlasswiderstand", "Resistenza termica"),
            &mut q.insulation,
            "m²K/W",
            0.,
            100.,
        );
        opt(
            ui,
            l,
            l.t("COP der Warmwasser-Wärmepumpe", "COP pompa di calore ACS"),
            &mut q.water_cop,
            "",
            0.01,
            100.,
        );
    }
    if !s.new && kind != Kind::District {
        egui::CollapsingHeader::new(l.t(
            "7.2 · Wasserbehandlung, empfohlen",
            "7.2 · Trattamento acqua, consigliato",
        ))
        .show(ui, |ui| {
            tri(
                ui,
                l,
                l.t(
                    "Filter und chemische Behandlung",
                    "Filtrazione e trattamento chimico",
                ),
                &mut q.treatment,
            );
            opt(
                ui,
                l,
                l.t("Brennleistung", "Potenza al focolare"),
                &mut q.firing,
                "kW",
                0.,
                1e7,
            );
            opt(
                ui,
                l,
                l.t("Wasserhärte", "Durezza"),
                &mut q.hardness,
                "°fH",
                0.,
                500.,
            );
            tri(ui, l, l.t("Enthärtung", "Addolcimento"), &mut q.softened);
        });
    }
}
fn origin(ui: &mut Ui, l: Lang, q: &mut Choice) {
    text(
        ui,
        l.t("Herkunft der Leistungsdaten", "Origine delle prestazioni"),
    );
    choice(ui, l, "source", &mut q.source, Source::ALL, Source::label);
    if q.source == Source::Raw {
        note(ui,l.t("Die COP- und GUE-Eingaben sind Ausgangswerte. Die Bilanz übernimmt 70 %. Bereits geminderte Werte in der Auswahl entsprechend kennzeichnen.","I valori COP e GUE inseriti sono originali. Nel bilancio si applica il 70 %. Per valori già ridotti cambiare la selezione."),true);
    }
}
fn pump(ui: &mut Ui, l: Lang, q: &mut Choice, v: &Reading, s: &Summary, k: Kind, external: bool) {
    origin(ui, l, q);
    if external {
        text(ui, l.t("Wärmequelle", "Sorgente termica"));
        choice(ui, l, "medium", &mut q.medium, Medium::ALL, Medium::label);
    }
    if v.id != data::WATER {
        text(ui, l.t("Wärmeabgabe", "Utenza termica"));
        choice(ui, l, "sink", &mut q.sink, Sink::ALL, Sink::label);
    }
    if k == Kind::Electric {
        tri(
            ui,
            l,
            l.t(
                "Drehzahlgeregelter Ventilator",
                "Ventilatore a velocità variabile",
            ),
            &mut q.fan,
        );
        tri(
            ui,
            l,
            l.t("Modulierender Verdichter", "Compressore modulante"),
            &mut q.variable_compressor,
        );
    }
    if v.dhw.is_none() || external || q.use_water.is_some() {
        tri(
            ui,
            l,
            l.t("Erzeugt auch Warmwasser", "Produce anche ACS"),
            &mut q.use_water,
        );
    }
    if v.supply.is_none() {
        tri(
            ui,
            l,
            l.t("Vorlauf ab 45 °C", "Mandata da 45 °C"),
            &mut q.high,
        );
    }
    tri(
        ui,
        l,
        l.t(
            "Drittbescheinigung für 55 °C oder mehr",
            "Certificazione di terzi a 55 °C o più",
        ),
        &mut q.hot_proof,
    );
    tri(
        ui,
        l,
        l.t(
            "Prüfbedingungen des Gerätetyps belegt",
            "Condizioni di prova del tipo documentate",
        ),
        &mut q.tested,
    );
    if v.id == data::WATER {
        opt(
            ui,
            l,
            l.t("COP nach EN 16147", "COP secondo EN 16147"),
            &mut q.water_cop,
            "",
            0.01,
            100.,
        );
    } else if s.repair {
        heading(
            ui,
            l.t("KlimaHaus R · Prüfwerte", "CasaClima R · Valori di prova"),
        );
        text(ui,l.t("Vorrang haben temperaturgleiche Werte im Rechenblatt. Fehlende Prüfpunkte gemäß Tabelle 23 oder 24 ergänzen.","Prevalgono i punti alle stesse temperature del foglio. Integrare i punti mancanti secondo la tabella 23 o 24."));
        opt(
            ui,
            l,
            l.t("COP oder GUE am Nennpunkt", "COP o GUE nominale"),
            &mut q.warm,
            "",
            0.01,
            100.,
        );
        if v.medium == Medium::Air || external && q.medium == Medium::Air {
            opt(
                ui,
                l,
                l.t("COP oder GUE bei −7 °C", "COP o GUE a −7 °C"),
                &mut q.cold,
                "",
                0.01,
                100.,
            );
        }
        tri(
            ui,
            l,
            l.t(
                "Gerät kühlt auch",
                "Dispositivo usato anche per raffrescamento",
            ),
            &mut q.cools,
        );
        if q.cools == Some(true) {
            opt(
                ui,
                l,
                l.t("EER oder GUE im Kühlbetrieb", "EER o GUE in raffrescamento"),
                &mut q.cooling,
                "",
                0.01,
                100.,
            );
        }
    }
}
fn biomass(ui: &mut Ui, l: Lang, q: &mut Choice, kind: Kind) {
    opt(
        ui,
        l,
        l.t("Nutzungsgrad", "Rendimento utile"),
        &mut q.full,
        "%",
        0.,
        150.,
    );
    tri(
        ui,
        l,
        l.t("Leistungsregelung", "Regolazione della potenza"),
        &mut q.modulating,
    );
    tri(ui, l, l.t("Ventilator", "Ventilatore"), &mut q.fan);
    if kind == Kind::Biomass {
        tri(
            ui,
            l,
            l.t(
                "Klasse 5 nach UNI EN 303-5 belegt",
                "Classe 5 UNI EN 303-5 documentata",
            ),
            &mut q.class_five,
        );
        tri(
            ui,
            l,
            l.t("Automatische Beschickung", "Caricamento automatico"),
            &mut q.automatic,
        );
    }
    opt(
        ui,
        l,
        l.t("Pufferspeicher", "Accumulo inerziale"),
        &mut q.buffer,
        "l",
        0.,
        1e8,
    );
    tri(
        ui,
        l,
        l.t(
            "Brennstoff und Güteklasse geprüft",
            "Combustibile e classe verificati",
        ),
        &mut q.fuel,
    );
    opt(
        ui,
        l,
        l.t("Lagervolumen", "Volume del deposito"),
        &mut q.bunker,
        "m³",
        0.,
        1e8,
    );
    tri(
        ui,
        l,
        l.t("Zusätzliche Lüftungsöffnungen", "Aerazione supplementare"),
        &mut q.vent,
    );
}
fn heating(ui: &mut Ui, l: Lang, q: &mut Choice, v: &Reading, external: bool) {
    if external || v.dhw.is_none() || q.use_water.is_some() {
        tri(
            ui,
            l,
            l.t("Erzeugt Warmwasser", "Produce ACS"),
            &mut q.use_water,
        );
    }
    if external {
        tri(
            ui,
            l,
            l.t("Vorlauf ab 45 °C", "Mandata da 45 °C"),
            &mut q.high,
        );
        tri(
            ui,
            l,
            l.t(
                "Luftabschluss bei Stillstand",
                "Chiusura dell’aria allo spegnimento",
            ),
            &mut q.shutter,
        );
    }
    opt(
        ui,
        l,
        l.t(
            "Wirkungsgrad bei Nennleistung",
            "Rendimento a potenza nominale",
        ),
        &mut q.full,
        "%",
        0.,
        150.,
    );
    opt(
        ui,
        l,
        l.t("Wirkungsgrad bei 30 %", "Rendimento al 30 %"),
        &mut q.part,
        "%",
        0.,
        150.,
    );
    tri(
        ui,
        l,
        l.t(
            "Mehrstufige Luft- und Gasregelung",
            "Regolazione multistadio aria e gas",
        ),
        &mut q.modulating,
    );
    if !external {
        text(
            ui,
            &format!(
                "{} · {}",
                v.id,
                l.t(
                    "Stufung und Luftabschluss in der Anlagentechnik prüfen.",
                    "Verificare stadi e chiusura dell’aria negli impianti tecnici."
                )
            ),
        );
    }
}
