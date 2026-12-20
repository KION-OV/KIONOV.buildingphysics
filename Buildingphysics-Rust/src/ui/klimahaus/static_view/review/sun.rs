use super::*;
use review::sun::{self, Coating, Device, Kind, Projection, Summary};
mod opaque;

#[derive(Default)]
pub(super) struct Editor {
    pub(super) page: usize,
    pub(super) selected: usize,
    surface: usize,
    performance: bool,
    raw: BTreeMap<(u32, &'static str), String>,
    invalid: std::collections::BTreeSet<(u32, &'static str)>,
}
pub(in super::super) fn tri(ui: &mut Ui, l: Lang, name: &str, v: &mut Option<bool>) {
    ui.horizontal_wrapped(|ui| {
        text(ui, name);
        ui.selectable_value(v, None, "–");
        ui.selectable_value(v, Some(true), l.t("Ja", "Sì"));
        ui.selectable_value(v, Some(false), l.t("Nein", "No"));
    });
}
fn value(l: Lang, q: Option<f64>) -> String {
    q.map(|v| l.num(v, 4)).unwrap_or_else(|| "–".into())
}
impl Editor {
    pub(super) fn ready(&self) -> bool {
        self.invalid.is_empty()
    }
    fn clear(&mut self, id: u32) {
        self.raw.retain(|k, _| k.0 != id);
        self.invalid.retain(|k| k.0 != id);
    }
    fn optical(
        &mut self,
        ui: &mut Ui,
        id: u32,
        code: &'static str,
        label: &str,
        v: &mut Option<f64>,
    ) {
        let key = (id, code);
        let buf = self.raw.entry(key).or_insert_with(|| {
            v.map(|n| n.to_string().replace('.', ","))
                .unwrap_or_default()
        });
        let w = ui.available_width();
        ui.push_id(key, |ui| {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [(w - 115.).max(60.), 28.],
                    egui::Label::new(egui::RichText::new(label).font(font(13.)).color(DIM))
                        .halign(egui::Align::Min)
                        .truncate(),
                )
                .on_hover_text(label);
                if ui
                    .add(
                        egui::TextEdit::singleline(buf)
                            .char_limit(20)
                            .desired_width(92.)
                            .horizontal_align(egui::Align::Max)
                            .hint_text("0 – 1"),
                    )
                    .changed()
                {
                    let s = buf.trim().replace(',', ".");
                    self.invalid.remove(&key);
                    *v = s.parse::<f64>().ok().filter(|n| (0.0..=1.0).contains(n));
                    if !s.is_empty() && v.is_none() {
                        self.invalid.insert(key);
                    }
                }
            });
        });
    }
    fn product(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        id: u32,
        d: &mut Device,
        s: &Summary,
        renovation: bool,
    ) {
        let before = d.kind;
        ComboBox::from_id_salt("sun-type")
            .width(ui.available_width() - 8.)
            .selected_text(d.kind.label(l))
            .show_ui(ui, |ui| {
                for k in Kind::ALL {
                    ui.selectable_value(&mut d.kind, k, k.label(l));
                }
            });
        if before != d.kind {
            self.clear(id);
            if !d.kind.mobile() || !before.mobile() {
                d.absorption = None;
                d.transmission = None;
                d.product = 0;
                d.gtot = None;
            }
            if d.kind != Kind::Sealed {
                d.sealed = Default::default();
            }
        }
        if let Some(limit) = d.kind.limit() {
            pair(
                ui,
                l.t("Grenzwert für das System", "Limite per il sistema"),
                format!("gtot ≤ {}", l.num(limit, 2)),
            );
        }
        if d.kind.mobile() {
            let no = l.t("Produktdaten selbst eingeben", "Inserire dati di prodotto");
            let title = s
                .products
                .iter()
                .find(|q| q.0 == d.product)
                .map(|p| p.1.as_str())
                .unwrap_or(no);
            ComboBox::from_id_salt("sun-device")
                .width(ui.available_width() - 8.)
                .selected_text(title)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut d.product, 0, no);
                    for (i, p) in &s.products {
                        ui.selectable_value(&mut d.product, *i, p);
                    }
                });
            self.optical(
                ui,
                id,
                "closed",
                l.t(
                    "gtot geschlossen laut Datenblatt",
                    "gtot chiuso da scheda tecnica",
                ),
                &mut d.gtot,
            );
            ui.collapsing(
                l.t(
                    "Optische Werte des Sonnenschutzes",
                    "Dati ottici della schermatura",
                ),
                |ui| {
                    self.optical(
                        ui,
                        id,
                        "abs",
                        l.t("Absorption", "Assorbimento"),
                        &mut d.absorption,
                    );
                    self.optical(
                        ui,
                        id,
                        "tra",
                        l.t("Transmission", "Trasmissione"),
                        &mut d.transmission,
                    );
                    if let Some((a, t)) = d.absorption.zip(d.transmission) {
                        pair(ui, l.t("Reflexion", "Riflessione"), l.num(1. - a - t, 4));
                    }
                },
            );
            if d.kind == Kind::Interior {
                note(ui,l.t("Ein innenliegender Sonnenschutz zählt in der Energiebilanz. Er erfüllt die Anforderung an den äußeren Sonnenschutz nicht.","La schermatura interna incide sul bilancio energetico. Non soddisfa il requisito di schermatura esterna."),true);
            }
        } else if d.kind == Kind::Fixed {
            self.optical(
                ui,
                id,
                "fixed",
                l.t("gtot von Glas und Sonnenschutz", "gtot vetro e schermatura"),
                &mut d.gtot,
            );
            text(ui,l.t("Der Wert gilt als g der Verglasung im KlimaHaus-Fensterblatt. Das Produkt in der Bibliothek bleibt unverändert.","Il valore sostituisce g nel foglio finestre CasaClima. Il prodotto in libreria rimane invariato."));
        } else if d.kind == Kind::Projection {
            text(
                ui,
                l.t(
                    "Unter „Überstände“ die Maße eintragen und die detaillierte Berechnung wählen.",
                    "In «Aggetti» inserire le misure e scegliere il calcolo dettagliato.",
                ),
            );
        }
        if d.kind == Kind::Sealed {
            let z = &mut d.sealed;
            ui.horizontal_wrapped(|ui| {
                text(ui, l.t("Glasscheiben", "Lastre"));
                for (v, k) in [(None, "–"), (Some(2), "2"), (Some(3), "3"), (Some(4), "4")] {
                    ui.selectable_value(&mut z.panes, v, k);
                }
            });
            ui.horizontal_wrapped(|ui| {
                text(ui, l.t("IR-Schichten", "Strati IR"));
                for (v, k) in [
                    (Coating::Unknown, "–"),
                    (Coating::ThreeFive, "3 + 5"),
                    (Coating::TwoFive, "2 + 5"),
                    (Coating::Other, l.t("Andere", "Altro")),
                ] {
                    ui.selectable_value(&mut z.coating, v, k);
                }
            });
            if z.coating == Coating::TwoFive {
                self.optical(
                    ui,
                    id,
                    "outer",
                    l.t("g Außenscheibe", "g vetro esterno"),
                    &mut z.outer_g,
                );
            }
            self.optical(
                ui,
                id,
                "reflect",
                l.t(
                    "Reflexion der Lamellen außen",
                    "Riflessione esterna lamelle",
                ),
                &mut z.reflection,
            );
            tri(ui, l, "Warm Edge", &mut z.warm_edge);
            tri(
                ui,
                l,
                l.t(
                    "Prüfstelle nach EN 14500 oder EN 410",
                    "Laboratorio EN 14500 o EN 410",
                ),
                &mut z.lab,
            );
            tri(
                ui,
                l,
                l.t("Fremdüberwachte Herstellung", "Produzione sorvegliata"),
                &mut z.monitored,
            );
        }
        if renovation {
            tri(
                ui,
                l,
                l.t("Fenster ausgetauscht", "Finestra sostituita"),
                &mut d.replaced,
            );
            ui.checkbox(
                &mut d.constrained,
                l.t(
                    "Bauauflage für dieses Fenster",
                    "Vincolo per questa finestra",
                ),
            );
        }
        text(
            ui,
            l.t(
                "Datenblatt oder Planverweis",
                "Scheda tecnica o riferimento tavola",
            ),
        );
        ui.add(
            egui::TextEdit::singleline(&mut d.reference)
                .char_limit(160)
                .desired_width(ui.available_width() - 12.),
        );
    }
    fn geometry(
        ui: &mut Ui,
        l: Lang,
        d: &mut Device,
        dir: Option<usize>,
        w: f64,
        h: f64,
        detailed: &mut bool,
    ) {
        ui.horizontal_wrapped(|ui| {
            text(ui, l.t("Für alle Fenster", "Per tutte le finestre"));
            ui.selectable_value(detailed, false, l.t("Vereinfacht", "Semplificato"));
            ui.selectable_value(detailed, true, l.t("Detailliert", "Dettagliato"));
        });
        text(ui,l.t("Abstand ab Fensterkante eingeben. Für A.12 zählt der Abstand zur Fenstermitte. Im Winter gilt a/b > 2 außer bei Nordwest, Nord und Nordost.","Inserire la distanza dal bordo. Per A.12 si usa il centro della finestra. In inverno vale a/b > 2 tranne a nord-ovest, nord e nord-est."));
        let shade = d.winter(dir, w, h);
        pair(
            ui,
            l.t("Winter gemäß A.12", "Inverno secondo A.12"),
            match shade {
                Some(true) => l.t("Verschattet", "Ombreggiata"),
                Some(false) => l.t("Unverschattet", "Non ombreggiata"),
                None => l.t("Ausrichtung fehlt", "Orientamento mancante"),
            },
        );
        for (i, (label, pr, span)) in [
            (
                l.t("Waagerechter Überstand", "Aggetto orizzontale"),
                &mut d.top,
                h,
            ),
            (
                l.t("Seitlicher Vorsprung links", "Aggetto sinistro"),
                &mut d.left,
                w,
            ),
            (
                l.t("Seitlicher Vorsprung rechts", "Aggetto destro"),
                &mut d.right,
                w,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            ui.push_id(i, |ui| {
                heading(ui, label);
                val(
                    ui,
                    l.t("Tiefe", "Profondità"),
                    &mut pr.depth,
                    0.,
                    10000.,
                    0.01,
                    "m",
                );
                if pr.depth > 0. || pr.gap > 0. {
                    val(
                        ui,
                        l.t("Abstand zum Fenster", "Distanza dalla finestra"),
                        &mut pr.gap,
                        0.,
                        10000.,
                        0.01,
                        "m",
                    );
                    pair(ui, "a / b", l.num(pr.ratio(span), 3));
                }
            });
        }
        if *detailed || d.obstruction != Projection::default() {
            ui.collapsing(l.t("Hindernis vor dem Gebäude", "Ostacolo esterno"), |ui| {
                val(
                    ui,
                    l.t("Höhe über Fenstermitte", "Altezza oltre il centro"),
                    &mut d.obstruction.depth,
                    0.,
                    10000.,
                    0.01,
                    "m",
                );
                val(
                    ui,
                    l.t("Horizontaler Abstand", "Distanza orizzontale"),
                    &mut d.obstruction.gap,
                    0.,
                    10000.,
                    0.01,
                    "m",
                );
                text(
                    ui,
                    l.t(
                        "Die Wirkung einer Auskragung separat ohne fremdes Hindernis prüfen.",
                        "Verificare l’effetto dell’aggetto separatamente senza ostacolo esterno.",
                    ),
                );
            });
        }
    }
    fn results(ui: &mut Ui, l: Lang, e: &sun::Entry, s: &Summary) {
        pair(
            ui,
            l.t("Kühlbedarf und Grenzwert", "Fabbisogno e limite estivo"),
            format!("{} / {} kWh/(m²a)", value(l, s.specific), value(l, s.limit)),
        );
        pair(
            ui,
            l.t("Heizgradtage und Zone", "Gradi giorno e zona"),
            format!(
                "{} Kd · {}",
                s.site_hdd
                    .map(|v| l.num(v, 0))
                    .unwrap_or_else(|| "–".into()),
                s.zone
            ),
        );
        pair(
            ui,
            l.t(
                "Geeignete Systeme außer Nord",
                "Sistemi idonei escluso nord",
            ),
            format!("{} / {}", s.qualified, s.applicable),
        );
        heading(
            ui,
            &format!(
                "F-{} · {}",
                e.id,
                l.t("Ergebnis je Fenster", "Risultato per finestra")
            ),
        );
        pair(
            ui,
            l.t("Glaswert in der Berechnung", "Fattore solare del vetro"),
            value(l, e.g),
        );
        pair(
            ui,
            l.t("Glas mit Sonnenschutz", "Vetro con schermatura"),
            value(l, e.closed),
        );
        pair(ui, l.t("gtot Winter", "gtot inverno"), value(l, e.winter));
        pair(ui, l.t("gtot Sommer", "gtot estate"), value(l, e.summer));
        if e.limit.is_some() {
            pair(
                ui,
                l.t("Nachweis und Grenzwert", "Verifica e limite"),
                format!("{} / {}", value(l, e.proof()), value(l, e.limit)),
            );
        }
        pair(ui, l.t("System", "Sistema"), e.outcome.label(l));
        pair(
            ui,
            l.t(
                "Anforderung für dieses Fenster",
                "Requisito per la finestra",
            ),
            e.requirement.label(l),
        );
        if !e.reasons.is_empty() {
            note(
                ui,
                &e.reasons
                    .iter()
                    .map(|k| sun::reason(k, l))
                    .collect::<Vec<_>>()
                    .join(" · "),
                e.requirement == Outcome::Failed,
            );
        }
        if let Some(row) = e.row {
            text(
                ui,
                &format!(
                    "{} · AX{row}     {} · I{}, T{}, U{}",
                    l.t("Fenster", "Finestre"),
                    l.t("Verschattung", "Ombreggiatura"),
                    row - 35,
                    row - 35,
                    row - 35
                ),
            );
        }
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        a: &mut review::Audit,
        s: &Study,
        run: &Run,
        cfg: &Settings,
    ) {
        if cfg.envelope_manual {
            note(
                ui,
                l.t(
                    "Für die Zuordnung sind Fenster aus dem Gebäudemodell erforderlich.",
                    "Servono le finestre del modello per le associazioni.",
                ),
                true,
            );
            return;
        }
        let Some(summary) = &run.result.review.sun else {
            return;
        };
        let thermal = kh::adjacent::thermal(s.case(), cfg);
        let list = sun::windows(&thermal, cfg.north(&s.project, s.case()));
        let survey = &mut a.sun;
        chip(
            ui,
            &[
                l.t("System", "Sistema"),
                l.t("Überstände", "Aggetti"),
                l.t("Fensterwerte", "Valori"),
                l.t("Wände und Dach", "Pareti e tetto"),
            ],
            &mut self.page,
            "sun-mode",
        );
        ui.add_space(6.);
        if self.page == 3 {
            self.surfaces(ui, l, a, run, cfg);
            return;
        }
        if survey
            .windows
            .keys()
            .any(|id| !list.iter().any(|v| v.opening.id == *id))
            && row(
                ui,
                "sun-orphan",
                "X",
                l.t(
                    "Entfallene Fenster aus dem Entwurf entfernen",
                    "Rimuovere le finestre eliminate dalla bozza",
                ),
            )
        {
            survey
                .windows
                .retain(|id, _| list.iter().any(|v| v.opening.id == *id));
            self.raw.clear();
            self.invalid.clear();
            survey.complete = false;
        }
        if list.is_empty() {
            text(
                ui,
                l.t(
                    "Keine Fenster an Außenwänden.",
                    "Nessuna finestra sulle pareti esterne.",
                ),
            );
            return;
        }
        self.selected = self.selected.min(list.len() - 1);
        let label = |w: &sun::Window<'_>| {
            let id = w.opening.id;
            let name = survey
                .windows
                .get(&id)
                .map(|d| d.kind)
                .unwrap_or_default()
                .label(l);
            format!(
                "F-{id} · R{} · {} · {name}",
                w.zone + 1,
                sun::compass(w.direction, l)
            )
        };
        ComboBox::from_id_salt("sun-select")
            .width(ui.available_width() - 8.)
            .selected_text(label(&list[self.selected]))
            .show_ui(ui, |ui| {
                for (i, w) in list.iter().enumerate() {
                    ui.selectable_value(&mut self.selected, i, label(w));
                }
            });
        let item = &list[self.selected];
        let o = item.opening;
        let id = o.id;
        let dir = item.direction;
        let mut d = survey.windows.get(&id).cloned().unwrap_or_default();
        let initial = d.clone();
        let title = format!(
            "{} · {} × {} m",
            s.case().model.zones[item.zone].name,
            l.num(o.width(), 2),
            l.num(o.height, 2)
        );
        pair(
            ui,
            &title,
            item.azimuth
                .map(|v| format!("{}°", l.num(v, 1)))
                .unwrap_or_else(|| "–".into()),
        );
        let renovation = a.target == Target::Renovation;
        ui.push_id(("sun", id), |ui| {
            if self.page == 0 {
                self.product(ui, l, id, &mut d, summary, renovation);
            } else if self.page == 1 {
                Self::geometry(
                    ui,
                    l,
                    &mut d,
                    dir,
                    o.width(),
                    o.height,
                    &mut survey.detailed,
                );
            } else if *survey != cfg.audit.sun || a.target != cfg.audit.target || !self.ready() {
                note(
                    ui,
                    l.t(
                        "Änderungen übernehmen, um die Fensterwerte zu aktualisieren.",
                        "Applicare le modifiche per aggiornare i risultati.",
                    ),
                    false,
                );
            } else if let Some(e) = summary.entries.iter().find(|q| q.id == id) {
                Self::results(ui, l, e, summary);
            }
        });
        if d != initial {
            survey.windows.insert(id, d.clone());
        }
        if self.page == 0 {
            ui.add_space(6.);
            let count = list
                .iter()
                .filter(|v| survey.windows.contains_key(&v.opening.id))
                .count();
            pair(
                ui,
                l.t("Erfasste Fenster", "Finestre descritte"),
                format!("{count} / {}", list.len()),
            );
            if count != list.len()
                && row(
                    ui,
                    "sun-others",
                    "Plus",
                    l.t(
                        "Fehlende Fenster als „ohne Sonnenschutz“ erfassen",
                        "Impostare le finestre mancanti senza schermatura",
                    ),
                )
            {
                for w in &list {
                    survey
                        .windows
                        .entry(w.opening.id)
                        .or_insert_with(|| Device {
                            kind: Kind::None,
                            ..Default::default()
                        });
                }
            }
            ui.checkbox(
                &mut survey.complete,
                l.t(
                    "Alle Glasflächen des Gebäudes sind erfasst",
                    "Tutte le vetrate dell’edificio sono censite",
                ),
            );
            if (survey.windows.contains_key(&id) || self.invalid.iter().any(|k| k.0 == id))
                && row(
                    ui,
                    "sun-delete",
                    "X",
                    l.t(
                        "Angaben für dieses Fenster entfernen",
                        "Rimuovi dati di questa finestra",
                    ),
                )
            {
                survey.windows.remove(&id);
                self.clear(id);
                survey.complete = false;
            }
        }
        if let Some((id, _)) = self.invalid.iter().next() {
            note(
                ui,
                &format!(
                    "F-{id} · {}",
                    l.t(
                        "Wert zwischen 0 und 1 eingeben.",
                        "Inserire un valore tra 0 e 1."
                    )
                ),
                true,
            );
        }
    }
}
