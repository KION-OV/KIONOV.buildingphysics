use super::sun::tri;
use super::*;
use review::generator::{
    self as data, Choice, Kind, Medium, Reading, Sink, Source, Stage, Summary, Survey, extra,
};
pub(super) mod form;
#[derive(Default)]
pub(super) struct Editor {
    pub(super) page: usize,
    pub(super) key: String,
    filter: usize,
}
fn label(v: &Reading, l: Lang) -> String {
    let name = if v.id == "R" {
        l.t("Einzelangaben", "Dati singoli")
    } else {
        v.kind.label(l)
    };
    format!("{} · {name}", v.id)
}
impl Editor {
    pub(super) fn header(&mut self, ui: &mut Ui, l: Lang) {
        let small = ui.available_width() < 750.;
        chip(
            ui,
            &[
                if small {
                    l.t("Erzeuger", "Generatori")
                } else {
                    l.t("Wärmeerzeuger", "Generatori")
                },
                if small {
                    l.t("Daten", "Dati")
                } else {
                    l.t("Gerätedaten", "Dati apparecchio")
                },
                if small {
                    l.t("Kennlinie", "Punti")
                } else {
                    l.t("Betriebspunkte", "Punti di lavoro")
                },
                l.t("Eingriff", "Intervento"),
                l.t("Verteilung", "Distribuzione"),
                l.t("Lüftung", "VMC"),
                "BACS",
            ],
            &mut self.page,
            "kh-gen-groups",
        );
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        a: &mut review::Audit,
        run: &Run,
        settings: &Settings,
    ) {
        let Some(s) = run.result.review.generators.as_ref() else {
            note(
                ui,
                l.t(
                    "Die Anlagenprüfung gehört zur Südtiroler Einreichung.",
                    "La verifica impianti è prevista per la consegna in Alto Adige.",
                ),
                false,
            );
            return;
        };
        let cfg = &mut a.generators;
        let dirty = *cfg != settings.audit.generators || a.target != settings.audit.target;
        if dirty {
            note(
                ui,
                l.t(
                    "Mit Übernehmen und prüfen wird die Bilanz aktualisiert.",
                    "Applica e verifica per aggiornare il bilancio.",
                ),
                false,
            );
        }
        if self.page == 3 {
            self.scope(ui, l, s, cfg);
            return;
        }
        let mut keys = s.units.iter().map(|d| d.id.clone()).collect::<Vec<_>>();
        keys.extend(
            cfg.units
                .keys()
                .filter(|k| extra(k) && !s.units.iter().any(|d| d.id == **k))
                .cloned(),
        );
        keys.retain(|k| !extra(k) || cfg.units.contains_key(k));
        if keys.is_empty() {
            note(ui,l.t("In der Anlagentechnik einen Erzeuger aktivieren oder unter Eingriff ein Zusatzgerät erfassen.","Attivare un generatore negli impianti tecnici oppure aggiungere un apparecchio nella scheda Intervento."),false);
            return;
        }
        let name = |id: &str| {
            s.units
                .iter()
                .find(|d| d.id == id)
                .map_or_else(|| id.to_owned(), |v| label(v, l))
        };
        if !keys.contains(&self.key) {
            self.key = keys[0].clone();
        }
        ComboBox::from_id_salt("kh-gen-list")
            .selected_text(name(&self.key))
            .width(ui.available_width() - 9.)
            .show_ui(ui, |ui| {
                for k in keys {
                    ui.selectable_value(&mut self.key, k.clone(), name(&k));
                }
            });
        let mut q = cfg.units.get(&self.key).cloned().unwrap_or_default();
        let fallback = Reading {
            id: self.key.clone(),
            kind: q.kind,
            ..Default::default()
        };
        let v = s
            .units
            .iter()
            .find(|d| d.id == self.key)
            .unwrap_or(&fallback);
        let id = self.key.as_str();
        ui.push_id(id, |ui| {
            let previous = q.clone();
            if !v.slot.is_empty() {
                text(
                    ui,
                    &format!(
                        "{} · {} · {}",
                        v.slot,
                        v.stage.label(l),
                        if s.repair {
                            l.t("KlimaHaus R", "CasaClima R")
                        } else if s.new {
                            l.t("Neubau", "Nuova costruzione")
                        } else {
                            l.t("Bestand", "Esistente")
                        }
                    ),
                );
            }
            if self.page == 0 {
                findings(ui, l, &v.checks, &mut self.filter);
            } else if v.id == "R" {
                text(
                    ui,
                    l.t(
                        "Einzelangaben unter Anforderungen und Messwerte bearbeiten.",
                        "Modificare i dati singoli nei requisiti e nelle misure.",
                    ),
                );
            } else if self.page == 1 {
                form::show(ui, l, &mut q, v, s);
            } else {
                points(ui, l, &q, v);
            }
            if previous != q {
                cfg.units.insert(id.to_owned(), q);
            }
        });
    }
    fn scope(&mut self, ui: &mut Ui, l: Lang, s: &Summary, cfg: &mut Survey) {
        if !s.new {
            heading(
                ui,
                l.t("7 · Umfang der Sanierung", "7 · Ambito del risanamento"),
            );
            ui.checkbox(
                &mut cfg.single_central,
                l.t(
                    "Nur die Hülle einer Wohnung im Mehrfamilienhaus mit Zentralheizung",
                    "Solo involucro di una singola unità in condominio con impianto centralizzato",
                ),
            );
            ui.checkbox(
                &mut cfg.central_change,
                l.t(
                    "Von Zentralheizung auf autonome Anlage umgestellt",
                    "Passaggio da centralizzato ad autonomo",
                ),
            );
            if cfg.central_change {
                tri(
                    ui,
                    l,
                    l.t("Von Zentralanlage getrennt", "Distacco eseguito"),
                    &mut cfg.disconnected,
                );
            }
            field(
                ui,
                l.t("Abgrenzung belegen", "Documentare l’intervento"),
                &mut cfg.reference,
            );
        }
        heading(
            ui,
            l.t(
                "Erzeuger im Rechenblatt",
                "Generatori nel foglio di calcolo",
            ),
        );
        text(ui,l.t("In der Anlagentechnik Wärmepumpen, Kessel, Fernwärme oder elektrische Widerstände auswählen. Für eigene Warmwassererzeuger die getrennte Erzeugung aktivieren.","Scegliere pompe di calore, caldaie, teleriscaldamento o resistenze negli impianti tecnici. Per un apparecchio ACS separato attivare la generazione dedicata."));
        for v in s.units.iter().filter(|v| !extra(&v.id) && v.id != "R") {
            if row(ui, &format!("kh-gen-{}", v.id), "Pencil", &label(v, l)) {
                self.key = v.id.clone();
                self.page = 1;
            }
        }
        heading(
            ui,
            l.t(
                "Zusätzliche Geräte im Nachweis",
                "Apparecchi aggiuntivi nella verifica",
            ),
        );
        text(ui,l.t("Hier angelegte Geräte ergänzen die Nachweisprüfung. Für die Energiebilanz den entsprechenden Erzeuger zusätzlich in der Anlagentechnik eintragen.","Questi dispositivi integrano le verifiche. Per il bilancio associare il generatore corrispondente anche negli impianti tecnici."));
        let mut remove = None;
        for id in cfg
            .units
            .keys()
            .filter(|id| extra(id) || s.orphan.contains(id))
        {
            if row(
                ui,
                &format!("kh-gen-drop-{id}"),
                "History",
                &format!("{id} · {}", l.t("Angaben entfernen", "Rimuovi dati")),
            ) {
                remove = Some(id.clone());
            }
        }
        if let Some(id) = remove {
            cfg.units.remove(&id);
        }
        if cfg.units.len() < 128
            && row(
                ui,
                "kh-gen-add",
                "Plus",
                l.t("Zusatzgerät erfassen", "Aggiungi apparecchio"),
            )
        {
            let key = (1..=129)
                .map(|k| format!("X-{k}"))
                .find(|k| !cfg.units.contains_key(k))
                .unwrap();
            cfg.units.insert(key.clone(), Choice::default());
            self.key = key;
            self.page = 1;
        }
    }
}
pub(super) fn findings(ui: &mut Ui, l: Lang, checks: &[data::Finding], filter: &mut usize) {
    let n = checks.iter().filter(|q| q.outcome.is_some()).count();
    let fail = checks
        .iter()
        .filter(|q| q.outcome == Some(Outcome::Failed))
        .count();
    let pass = checks
        .iter()
        .filter(|q| q.outcome == Some(Outcome::Met))
        .count();
    ui.horizontal_wrapped(|ui| {
        for (i, key, count) in [
            (0, l.t("Kriterien", "Criteri"), n),
            (1, l.t("Verfehlt", "Non conformi"), fail),
            (2, l.t("Offen", "Aperti"), n - pass - fail),
            (3, l.t("Empfehlungen", "Consigli"), checks.len() - n),
        ] {
            ui.selectable_value(filter, i, format!("{key} · {count}"));
        }
    });
    let mut found = false;
    for q in checks {
        let yes = match *filter {
            0 => q.outcome.is_some(),
            1 => q.outcome == Some(Outcome::Failed),
            2 => q
                .outcome
                .is_some_and(|o| !matches!(o, Outcome::Failed | Outcome::Met)),
            _ => q.outcome.is_none(),
        };
        if !yes {
            continue;
        }
        found = true;
        ui.separator();
        ui.label(egui::RichText::new(q.label(l)).font(bold(13.)).color(INK));
        ui.horizontal_wrapped(|ui| {
            let color = match q.outcome {
                Some(Outcome::Met) => GREEN,
                Some(Outcome::Failed) => RED,
                Some(_) => WARN,
                None => PET,
            };
            ui.label(
                egui::RichText::new(
                    q.outcome
                        .map_or(l.t("Empfehlung", "Consiglio"), |v| v.label(l)),
                )
                .font(bold(12.))
                .color(color),
            );
            if !matches!(q.value.as_str(), "✓" | "×" | "–" | "") {
                text(ui, &q.value);
            }
            text(ui, &format!("· {}", q.section));
        });
    }
    if !found {
        text(
            ui,
            l.t(
                "Keine Einträge in dieser Auswahl.",
                "Nessuna voce nella selezione.",
            ),
        );
    }
    ui.add_space(6.);
    text(ui,l.t("Pflichtwerte und Empfehlungen sind getrennt. Belege beim jeweiligen Prüfpunkt unter Anforderungen zuordnen.","Requisiti e consigli sono separati. Associare i documenti alla voce corrispondente nei requisiti."));
}
fn points(ui: &mut Ui, l: Lang, q: &Choice, v: &Reading) {
    if !v.points.is_empty() {
        heading(ui, q.source.label(l));
        text(ui, &format!("{} · {}", v.medium.label(l), v.sink.label(l)));
        egui::Grid::new("points")
            .striped(true)
            .min_col_width(65.)
            .spacing(egui::vec2(12., 7.))
            .show(ui, |ui| {
                for k in [
                    l.t("Feld", "Campo"),
                    l.t("Quelle °C", "Fonte °C"),
                    l.t("Abgabe °C", "Uscita °C"),
                    l.t("Eingabe", "Input"),
                    l.t("Verwendet", "Utilizzato"),
                ] {
                    tag(ui, k);
                }
                ui.end_row();
                for p in &v.points {
                    text(ui, p.address.rsplit('!').next().unwrap_or_default());
                    for n in [p.source, p.delivery, p.input, p.effective] {
                        text(ui, &n.map_or_else(|| "–".into(), |v| l.num(v, 3)));
                    }
                    ui.end_row();
                }
            });
        ui.add_space(7.);
        note(ui,l.t("Die letzte Spalte zeigt die in der Energiebilanz verwendeten COP- oder GUE-Werte. Die elektrische Aufnahmeleistung ist kein thermischer Nennwert.","L’ultima colonna mostra i COP o GUE usati nel bilancio. La potenza elettrica assorbita non equivale alla potenza termica nominale."),false);
    } else if !v.kind.pump() {
        for (label, n, u) in [
            (l.t("Nennleistung", "Potenza nominale"), v.rated, "kW"),
            (l.t("Vorlauf", "Mandata"), v.supply, "°C"),
            (l.t("Rücklauf", "Ritorno"), v.back, "°C"),
        ] {
            if let Some(n) = n {
                pair(ui, label, format!("{} {u}", l.num(n, 2)));
            }
        }
    } else {
        text(
            ui,
            l.t(
                "Gerät ohne verknüpfte Betriebspunkte.",
                "Apparecchio senza punti di lavoro collegati.",
            ),
        );
    }
    if !q.reference.is_empty() {
        text(ui, &q.reference);
    }
}
