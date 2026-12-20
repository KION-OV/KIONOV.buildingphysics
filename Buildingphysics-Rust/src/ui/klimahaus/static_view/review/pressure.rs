use super::*;
use crate::model::Case;
use review::pressure::{Course, Measurement, Method, Survey};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Editor {
    pub(super) page: usize,
    selected: usize,
    raw: BTreeMap<(u32, &'static str), String>,
    invalid: BTreeSet<(u32, &'static str)>,
}
fn named(ui: &mut Ui, label: &str, value: &mut String, n: usize) {
    text(ui, label);
    ui.add(
        egui::TextEdit::singleline(value)
            .char_limit(n)
            .desired_width((ui.available_width() - 22.).max(60.))
            .hint_text("–"),
    );
}

impl Editor {
    pub(super) fn ready(&self) -> bool {
        self.invalid.is_empty()
    }
    fn number(
        &mut self,
        ui: &mut Ui,
        id: u32,
        key: &'static str,
        label: &str,
        v: &mut Option<f64>,
        unit: &str,
    ) {
        let addr = (id, key);
        let buf = self.raw.entry(addr).or_insert_with(|| {
            v.map(|n| n.to_string().replace('.', ","))
                .unwrap_or_default()
        });
        ui.push_id(addr, |ui| {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [(ui.available_width() - 187.).max(82.), 31.],
                    egui::Label::new(egui::RichText::new(label).font(font(13.)).color(DIM))
                        .halign(egui::Align::Min)
                        .truncate(),
                )
                .on_hover_text(label);
                if ui
                    .add(
                        egui::TextEdit::singleline(buf)
                            .char_limit(20)
                            .desired_width(96.)
                            .horizontal_align(egui::Align::Max)
                            .hint_text("–"),
                    )
                    .changed()
                {
                    self.invalid.remove(&addr);
                    let value = buf.trim().replace(',', ".");
                    *v = value
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite() && *n > 0.);
                    if v.is_none() && !value.is_empty() {
                        self.invalid.insert(addr);
                    }
                }
                text(ui, unit);
            });
        });
    }
    fn measurement(&mut self, ui: &mut Ui, l: Lang, q: &mut Measurement, c: &Case, whole: bool) {
        let id = q.id;
        named(
            ui,
            l.t("Bezeichnung der Einheit", "Nome dell’unità"),
            &mut q.unit,
            96,
        );
        if !whole {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(
                    &mut q.attic,
                    l.t("Dachgeschosswohnung", "Abitazione nel sottotetto"),
                );
                ui.checkbox(
                    &mut q.added,
                    l.t("Neu in der Sanierung", "Nuova unità nel risanamento"),
                );
            });
        }
        let count = q.zones.len();
        egui::CollapsingHeader::new(format!(
            "{} · {count}",
            l.t("Räume im Grundriss", "Locali in pianta")
        ))
        .id_salt(("bdt-areas", id))
        .show(ui, |ui| {
            for (i, z) in c
                .model
                .zones
                .iter()
                .enumerate()
                .filter(|(i, _)| review::daylight::heated(c, *i))
            {
                let mut selected = q.zones.contains(&z.id);
                if ui
                    .checkbox(&mut selected, format!("R{} · {}", i + 1, z.name))
                    .changed()
                {
                    if selected {
                        q.zones.insert(z.id.clone());
                    } else {
                        q.zones.remove(&z.id);
                    }
                }
            }
            if q.zones.iter().any(|key| {
                !c.model
                    .zones
                    .iter()
                    .enumerate()
                    .any(|(i, z)| review::daylight::heated(c, i) && key == &z.id)
            }) && row(
                ui,
                "bdt-clear-zone",
                "X",
                l.t("Fehlende Räume lösen", "Rimuovi locali mancanti"),
            ) {
                q.zones.retain(|key| {
                    c.model
                        .zones
                        .iter()
                        .enumerate()
                        .any(|(i, z)| review::daylight::heated(c, i) && key == &z.id)
                });
            }
        });
        if !q.zones.is_empty() {
            use review::pressure::plan;
            match plan::derive(c, q) {
                Ok(p) => {
                    let title = format!(
                        "{} · {} m³",
                        l.t("Innenmaß im Plan", "Misure interne in pianta"),
                        l.num(p.total_m3, 2)
                    );
                    egui::CollapsingHeader::new(title)
                        .id_salt(("bdt-plan", id))
                        .show(ui, |ui| {
                            for f in &p.floors {
                                text(
                                    ui,
                                    &format!(
                                        "KH-19-{} · {} m² × {} m = {} m³",
                                        f.floor,
                                        l.num(f.area_m2, 4),
                                        l.num(f.height_m, 3),
                                        l.num(f.volume_m3, 3)
                                    ),
                                );
                            }
                            if let Some(d) = p.difference_m3 {
                                text(
                                    ui,
                                    &format!(
                                        "{} · {} m³",
                                        l.t("Messbericht − Plan", "Rapporto − disegno"),
                                        l.num(d, 2)
                                    ),
                                );
                            }
                            text(ui, plan::caution(l));
                        });
                }
                Err(reason) => text(ui, reason.label(l)),
            }
        }
        let old = q.method;
        ComboBox::from_id_salt(("bdt-method", id))
            .width(ui.available_width() - 10.)
            .selected_text(q.method.label(l))
            .show_ui(ui, |ui| {
                for k in [
                    Method::Unknown,
                    Method::Occupied,
                    Method::Envelope,
                    Method::Special,
                ] {
                    ui.selectable_value(&mut q.method, k, k.label(l));
                }
            });
        if old != q.method && q.method != Method::Envelope {
            self.invalid.remove(&(id, "first"));
            self.raw.remove(&(id, "first"));
        }
        if q.method == Method::Special {
            note(
                ui,
                l.t(
                    "Verfahren 3 ist für diesen Nachweis nicht zulässig.",
                    "Il metodo 3 non è valido per questa verifica.",
                ),
                true,
            );
        }
        if q.method == Method::Envelope {
            self.number(
                ui,
                id,
                "first",
                l.t("Erster Versuch mit Verfahren 1", "Prima prova con metodo 1"),
                &mut q.first,
                "1/h",
            );
            named(
                ui,
                l.t(
                    "Technische Begründung für Verfahren 2",
                    "Motivo tecnico per il metodo 2",
                ),
                &mut q.reason,
                280,
            );
        }
        heading(ui, l.t("Unterdruck bei 50 Pa", "Depressione a 50 Pa"));
        text(ui,l.t("Innenvolumen laut Messbericht eintragen. Das energetische Raumvolumen ist für den Drucktest ungeeignet.","Inserire il volume interno della prova. Il volume energetico dei locali non è adatto alla prova di tenuta."));
        self.number(
            ui,
            id,
            "volume",
            l.t("Prüfvolumen", "Volume di prova"),
            &mut q.internal_m3,
            "m³",
        );
        self.number(
            ui,
            id,
            "flow",
            l.t(
                "Leckagestrom bei Unterdruck",
                "Portata a pressione negativa",
            ),
            &mut q.flow_m3h,
            "m³/h",
        );
        self.number(
            ui,
            id,
            "under",
            l.t("n50 laut Unterdruckmessung", "n50 da prova in depressione"),
            &mut q.under,
            "1/h",
        );
        self.number(
            ui,
            id,
            "over",
            l.t(
                "Überdruck · nur zur Information",
                "Pressione positiva · informativa",
            ),
            &mut q.over,
            "1/h",
        );
        if let Some(v) = q.from_flow() {
            pair(ui, "q50 / V", format!("{} 1/h", l.num(v, 4)));
        }
        if !q.consistent() {
            note(
                ui,
                l.t(
                    "Leckagestrom, Volumen und Bericht stimmen nicht überein.",
                    "Portata, volume e relazione non corrispondono.",
                ),
                true,
            );
        }
        if let Some(v) = q.n50() {
            pair(
                ui,
                l.t("Messwert n50", "Valore n50"),
                format!("{} 1/h", l.num(v, 4)),
            );
        }
        heading(
            ui,
            l.t("Dokumentation der Messung", "Documentazione della prova"),
        );
        named(
            ui,
            l.t("Prüfbericht", "Rapporto di prova"),
            &mut q.reference,
            120,
        );
        ui.checkbox(
            &mut q.signed,
            l.t(
                "Bericht digital unterzeichnet",
                "Rapporto firmato digitalmente",
            ),
        );
        ui.checkbox(
            &mut q.exterior_photo,
            l.t("Foto der Gebäudeansicht", "Foto esterna dell’edificio"),
        );
        ui.checkbox(
            &mut q.fan_photo,
            l.t(
                "Foto der Gebläseposition",
                "Foto della posizione del ventilatore",
            ),
        );
        ui.checkbox(
            &mut q.leakage,
            l.t(
                "Leckagen und kritische Stellen beurteilt",
                "Valutazione delle infiltrazioni e dei punti critici",
            ),
        );
        ui.checkbox(
            &mut q.annex,
            l.t(
                "Checkliste A mit Fotos und abgedichteten Öffnungen",
                "Checklist A con foto e aperture sigillate",
            ),
        );
    }
    fn scope(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        s: &mut Survey,
        total: Option<f64>,
        repair: bool,
        added: bool,
        run: &Run,
    ) {
        heading(ui, l.t("Messumfang", "Ambito della prova"));
        if let Some(n) = total {
            let required = s.required(n as usize, repair, added);
            pair(
                ui,
                l.t("Wohneinheiten", "Unità abitative"),
                format!("{n:.0}"),
            );
            pair(
                ui,
                l.t("Mindestanzahl Einzelmessungen", "Numero minimo di prove"),
                required.to_string(),
            );
        } else {
            text(
                ui,
                l.t(
                    "Anzahl der Wohneinheiten unter „Messwerte“ eintragen.",
                    "Indicare le unità abitative nella scheda «Misure».",
                ),
            );
        }
        text(
            ui,
            l.t(
                "Gibt es Wohnungen im Dachgeschoss?",
                "Sono presenti abitazioni nel sottotetto?",
            ),
        );
        let mut i = match s.attic {
            None => 0,
            Some(true) => 1,
            Some(false) => 2,
        };
        if chip(
            ui,
            &[
                l.t("Offen", "Da indicare"),
                l.t("Ja", "Sì"),
                l.t("Nein", "No"),
            ],
            &mut i,
            "bdt-attic",
        ) {
            s.attic = match i {
                1 => Some(true),
                2 => Some(false),
                _ => None,
            };
        }
        if s.tests.len() <= 1 || s.whole {
            ui.checkbox(
                &mut s.whole,
                l.t(
                    "Sonderfall · Messung des Gesamtgebäudes",
                    "Caso specifico · prova dell’intero edificio",
                ),
            );
            if s.whole {
                ui.checkbox(
                    &mut s.interunit,
                    l.t(
                        "Leckagen zwischen Wohneinheiten",
                        "Infiltrazioni tra abitazioni",
                    ),
                );
                ui.checkbox(
                    &mut s.approval,
                    l.t(
                        "Vorherige Zustimmung der Agentur liegt vor",
                        "Consenso preventivo dell’Agenzia ottenuto",
                    ),
                );
            }
        }
        heading(ui, l.t("Messende Fachkraft", "Tecnico esecutore"));
        ComboBox::from_id_salt("bdt-training")
            .width(ui.available_width() - 8.)
            .selected_text(s.course.label(l))
            .show_ui(ui, |ui| {
                for v in [Course::Unknown, Course::Agency, Course::Supplier] {
                    ui.selectable_value(&mut s.course, v, v.label(l));
                }
            });
        ui.checkbox(
            &mut s.calibrated,
            l.t(
                "Anlage B · Kalibrierung und Gerätegenauigkeit bestätigt",
                "Allegato B · taratura e precisione confermate",
            ),
        );
        heading(
            ui,
            l.t("Übernahme in die Statik", "Uso nel calcolo statico"),
        );
        let fmt = |v: Option<f64>| {
            v.map(|n| format!("{} 1/h", l.num(n, 4)))
                .unwrap_or_else(|| "–".into())
        };
        let mean = s.mean();
        pair(
            ui,
            l.t("Mittelwert bei Unterdruck", "Media in depressione"),
            fmt(mean),
        );
        let key = format!("{OBJECT}!F28");
        let value = run.plan.fields.get(&key).and_then(Input::number);
        pair(
            ui,
            l.t("Bisherige Eingabe F28", "Dato precedente F28"),
            fmt(value),
        );
        pair(
            ui,
            l.t("Wirksamer Wert I28", "Valore effettivo I28"),
            fmt(run.result.num("bdt_effective")),
        );
        if mean.is_some() || s.apply {
            ui.checkbox(
                &mut s.apply,
                l.t(
                    "Messreihe als Eingabe für n50 nutzen",
                    "Usa la serie di prove per n50",
                ),
            );
            if run.plan.origins.get(&key).is_some_and(|x| x == "user") && s.apply {
                note(ui,l.t("F28 ist manuell belegt und hat Vorrang. Den Eintrag unter „Anlagen“ prüfen.","Il valore manuale di F28 ha precedenza. Verificarlo in «Impianti»."),true);
            }
        }
        if mean.is_none() {
            text(ui,l.t("Für jede Einheit Bezeichnung, Verfahren, Prüfvolumen und Unterdruckwert oder Leckagestrom angeben.","Compilare per ogni unità nome, metodo, volume di prova e misura in depressione o portata."));
        }
        text(
            ui,
            l.t(
                "Bericht, Checkliste und Kalibriererklärung im Prüfergebnis zuordnen.",
                "Allegare relazione, checklist e dichiarazione di taratura in «Verifiche».",
            ),
        );
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        a: &mut review::Audit,
        c: &Case,
        run: &Run,
    ) {
        let single = run
            .plan
            .fields
            .get(&format!("{OBJECT}!I6"))
            .and_then(Input::number)
            == Some(2.);
        let total = a.value("apartments").or_else(|| single.then_some(1.));
        let new = a.has("new_unit");
        let s = &mut a.pressure;
        chip(
            ui,
            &[
                l.t("Blower-Door-Messungen", "Prove Blower Door"),
                l.t("Umfang und Mittelwert", "Ambito e media"),
            ],
            &mut self.page,
            "bdt-menu",
        );
        ui.add_space(6.);
        if self.page == 1 {
            self.scope(ui, l, s, total, a.target == Target::Renovation, new, run);
            return;
        }
        self.selected = self.selected.min(s.tests.len().saturating_sub(1));
        if let Some(m) = s.tests.get(self.selected) {
            let label = |v: &Measurement| {
                format!(
                    "BDT {} · {} · {}",
                    v.id,
                    v.unit,
                    v.n50()
                        .map(|n| format!("{} 1/h", l.num(n, 3)))
                        .unwrap_or_else(|| "–".into())
                )
            };
            ComboBox::from_id_salt("bdt-list")
                .width(ui.available_width() - 8.)
                .selected_text(label(m))
                .show_ui(ui, |ui| {
                    for (i, v) in s.tests.iter().enumerate() {
                        ui.selectable_value(&mut self.selected, i, label(v));
                    }
                });
        }
        if s.tests.len() < 1000
            && (!s.whole || s.tests.is_empty())
            && row(
                ui,
                "bdt-add",
                "Plus",
                l.t("Drucktest hinzufügen", "Aggiungi prova di tenuta"),
            )
        {
            let used = s.tests.iter().map(|q| q.id).collect::<BTreeSet<_>>();
            let id = (1..=u32::MAX).find(|n| !used.contains(n)).unwrap();
            self.selected = s.tests.len();
            s.tests.push(Measurement {
                id,
                ..Default::default()
            });
        }
        if let Some(m) = s.tests.get_mut(self.selected) {
            let id = m.id;
            ui.push_id(("bdt", id), |ui| self.measurement(ui, l, m, c, s.whole));
            if row(
                ui,
                "bdt-delete",
                "X",
                l.t(
                    "Drucktest aus Entwurf entfernen",
                    "Rimuovi prova dalla bozza",
                ),
            ) {
                s.tests.remove(self.selected);
                self.raw.retain(|k, _| k.0 != id);
                self.invalid.retain(|k| k.0 != id);
                self.selected = self.selected.saturating_sub(1);
                if s.tests.is_empty() {
                    s.apply = false;
                }
            }
        } else {
            text(ui,l.t("Je geprüfter Wohnung einen Test erfassen. Bei einer Wiederholungsmessung den Erstversuch im selben Datensatz dokumentieren.","Registrare una prova per alloggio. In caso di ripetizione riportare la prima misura nella stessa scheda."));
        }
        if let Some((id, _)) = self.invalid.iter().next() {
            note(
                ui,
                &format!("BDT {id} · {}", l.t("Wert prüfen", "Controllare il valore")),
                true,
            );
        }
    }
}
