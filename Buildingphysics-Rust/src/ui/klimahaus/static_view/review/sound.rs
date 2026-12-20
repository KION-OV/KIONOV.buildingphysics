use super::*;
use crate::model::Case;
use review::sound::{Category, KINDS, Kind, Limit, Measurement, Source, Survey};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Editor {
    page: usize,
    selected: usize,
    typed: BTreeMap<u32, String>,
    invalid: BTreeSet<u32>,
}
fn named(ui: &mut Ui, name: &str, value: &mut String) {
    ui.horizontal_wrapped(|ui| {
        text(ui, name);
        ui.add(
            egui::TextEdit::singleline(value)
                .char_limit(96)
                .desired_width((ui.available_width() - 18.).max(96.)),
        );
    });
}
fn choice(ui: &mut Ui, key: &str, current: &mut String, choices: &[String], l: Lang) {
    let pick = l.t("Auswählen", "Scegli");
    ComboBox::from_id_salt(key)
        .width(ui.available_width() - 8.)
        .selected_text(if current.is_empty() {
            pick
        } else {
            current.as_str()
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(current, String::new(), pick);
            for name in choices.iter().filter(|v| !v.trim().is_empty()) {
                ui.selectable_value(current, name.clone(), name);
            }
        });
    if !choices.contains(current) || current.is_empty() {
        text(
            ui,
            l.t(
                "Aufbauten und gemeinsame Quellen unter „Umfang“ eintragen.",
                "Inserire tipi e sorgenti comuni in «Ambito».",
            ),
        );
    }
}
fn scope(ui: &mut Ui, l: Lang, s: &mut Survey, cat: Category) {
    if cat == Category::Single {
        heading(
            ui,
            l.t(
                "Freistehendes Einfamilienhaus",
                "Casa unifamiliare indipendente",
            ),
        );
        let mut i = match s.detached {
            None => 0,
            Some(true) => 1,
            Some(false) => 2,
        };
        if chip(
            ui,
            &[
                l.t("Offen", "Da definire"),
                l.t("Ja", "Sì"),
                l.t("Nein", "No"),
            ],
            &mut i,
            "sound-detached",
        ) {
            s.detached = match i {
                1 => Some(true),
                2 => Some(false),
                _ => None,
            };
        }
        text(ui,l.t("Reihenhäuser gelten als angebaut. Für ein freistehendes Einfamilienhaus genügt die Fassadenmessung im Schlafbereich.","Le case a schiera non sono indipendenti. Nelle case indipendenti basta la misura di facciata in zona notte."));
    }
    heading(ui, l.t("Fassadenaufbauten", "Tipi di facciata"));
    let mut drop = None;
    for (i, key) in s.facades.iter_mut().enumerate() {
        ui.push_id(("sound-f", i), |ui| {
            ui.horizontal(|ui| {
                text(ui, &format!("F{}", i + 1));
                ui.add(
                    egui::TextEdit::singleline(key)
                        .char_limit(96)
                        .desired_width((ui.available_width() - 140.).max(80.)),
                );
                if ui.button(l.t("Entfernen", "Rimuovi")).clicked() {
                    drop = Some(i)
                }
            })
        });
    }
    if let Some(i) = drop {
        s.facades.remove(i);
    }
    if s.facades.len() < 300
        && row(
            ui,
            "sound-add-f",
            "Plus",
            l.t("Aufbau hinzufügen", "Aggiungi tipo"),
        )
    {
        s.facades.push(String::new());
    }
    if !s.detached_for(cat) {
        heading(
            ui,
            l.t(
                "Aufzüge, Außen- und Gemeinschaftsanlagen",
                "Ascensori, impianti esterni e comuni",
            ),
        );
        let mut drop = None;
        for (i, q) in s.sources.iter_mut().enumerate() {
            ui.push_id(("sound-source", i), |ui| {
                named(
                    ui,
                    &format!("{} {}", l.t("Quelle", "Sorgente"), i + 1),
                    &mut q.name,
                );
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(
                        &mut q.kind,
                        Kind::Continuous,
                        l.t("Kontinuierlich", "Continuo"),
                    );
                    ui.selectable_value(
                        &mut q.kind,
                        Kind::Periodic,
                        l.t("Diskontinuierlich", "Discontinuo"),
                    );
                    if ui.button(l.t("Entfernen", "Rimuovi")).clicked() {
                        drop = Some(i)
                    }
                });
            });
        }
        if let Some(i) = drop {
            s.sources.remove(i);
        }
        if s.sources.len() < 300
            && row(
                ui,
                "sound-add-src",
                "Plus",
                l.t("Quelle hinzufügen", "Aggiungi sorgente"),
            )
        {
            s.sources.push(Source {
                kind: Kind::Continuous,
                ..Default::default()
            });
        }
    }
    ui.checkbox(
        &mut s.complete,
        l.t(
            "Alle Aufbauten und Quellen erfasst",
            "Censimento completo di tipi e sorgenti",
        ),
    );
    heading(ui, l.t("Messbericht", "Relazione di collaudo"));
    named(ui, l.t("Berichtsnummer", "Riferimento"), &mut s.report);
    ui.checkbox(
        &mut s.qualified,
        l.t(
            "Befähigte Akustikfachkraft",
            "Tecnico competente in acustica",
        ),
    );
    ui.checkbox(
        &mut s.signed,
        l.t("Bericht unterzeichnet", "Relazione firmata"),
    );
    text(ui,l.t("Den Bericht mit der Messtabelle unter „Prüfergebnis“ zuordnen. Die App prüft die Angaben zur Stichprobe. Die fachliche Freigabe erfolgt gesondert.","Allegare la relazione e le misure in «Verifiche». La verifica del campione richiede anche il controllo del tecnico."));
}
impl Editor {
    pub(super) fn ready(&self) -> bool {
        self.invalid.is_empty()
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        a: &mut review::Audit,
        c: &Case,
        run: &Run,
    ) {
        let usage = run
            .plan
            .fields
            .get(&format!("{OBJECT}!I6"))
            .and_then(Input::number)
            .unwrap_or_default() as usize;
        let cat = Category::from_usage(usage);
        heading(ui, cat.label(l));
        if matches!(
            cat,
            Category::Unspecified | Category::Mixed | Category::Outside
        ) {
            text(ui,l.t("Projektart und Nachweisumfang klären. Die Messwerte werden ohne automatische Grenzwertentscheidung geführt.","Verificare la destinazione e l’ambito del controllo. Le misure sono registrate senza giudizio automatico."));
        }
        let s = &mut a.sound;
        chip(
            ui,
            &[
                l.t("Messungen", "Misure"),
                l.t("Umfang und Bericht", "Ambito e relazione"),
            ],
            &mut self.page,
            "sound-toolbar",
        );
        ui.add_space(5.);
        if self.page == 1 {
            scope(ui, l, s, cat);
            return;
        }
        if !s.samples.is_empty() {
            self.selected = self.selected.min(s.samples.len() - 1);
            let name = |q: &Measurement| {
                let v = q.db.map(|v| l.num(v, 2)).unwrap_or_else(|| "–".into());
                let space = c
                    .model
                    .zones
                    .iter()
                    .position(|z| z.id == q.room)
                    .map(|i| format!("R{}", i + 1))
                    .unwrap_or_else(|| "–".into());
                format!(
                    "{} · {} · {space} · {v} {}",
                    q.code(),
                    q.kind.label(l),
                    q.kind.unit()
                )
            };
            ComboBox::from_id_salt("sound-tests")
                .width(ui.available_width() - 8.)
                .selected_text(name(&s.samples[self.selected]))
                .show_ui(ui, |ui| {
                    for (i, q) in s.samples.iter().enumerate() {
                        ui.selectable_value(&mut self.selected, i, name(q));
                    }
                });
        } else {
            text(ui,l.t("Fassadentypen und gemeinsame Anlagen unter „Umfang und Bericht“ erfassen. Jede Messung braucht einen Empfangsraum.","Indicare le facciate e gli impianti comuni in «Ambito e relazione». Assegnare ogni misura a un locale ricevente."));
        }
        if s.samples.len() < 2000
            && row(
                ui,
                "sound-add-m",
                "Plus",
                l.t("Messung hinzufügen", "Aggiungi misura"),
            )
        {
            let used = s.samples.iter().map(|q| q.id).collect::<BTreeSet<_>>();
            let id = (1..=u32::MAX).find(|n| !used.contains(n)).unwrap();
            self.selected = s.samples.len();
            s.samples.push(Measurement {
                id,
                ..Default::default()
            });
        }
        let detached = s.detached_for(cat);
        let Some(m) = s.samples.get_mut(self.selected) else {
            return;
        };
        let id = m.id;
        ui.push_id(("kh-sound-reading", id), |ui| {
            let old = m.kind;
            ComboBox::from_id_salt("kind")
                .width(ui.available_width() - 8.)
                .selected_text(m.kind.label(l))
                .show_ui(ui, |ui| {
                    for k in KINDS {
                        if !detached || k == Kind::Facade {
                            ui.selectable_value(&mut m.kind, k, k.label(l));
                        }
                    }
                });
            if old != m.kind {
                m.common = false;
                m.source.clear();
                m.open = false;
                m.exposed = false;
                m.separate = false;
                m.db = None;
                self.typed.remove(&id);
                self.invalid.remove(&id);
            }
            let limit = cat
                .limits(m.kind)
                .filter(|_| !detached || m.kind == Kind::Facade);
            let buf = self.typed.entry(id).or_insert_with(|| {
                m.db.map(|n| n.to_string().replace('.', ","))
                    .unwrap_or_default()
            });
            ui.horizontal_wrapped(|ui| {
                text(ui, l.t("Messwert", "Valore misurato"));
                if ui
                    .add(
                        egui::TextEdit::singleline(buf)
                            .char_limit(16)
                            .desired_width(86.)
                            .hint_text("–"),
                    )
                    .changed()
                {
                    self.invalid.remove(&id);
                    let value = buf.trim().replace(',', ".");
                    m.db = value
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite() && (0. ..=160.).contains(n));
                    if !value.is_empty() && m.db.is_none() {
                        self.invalid.insert(id);
                    }
                }
                text(ui, m.kind.unit());
                if let Some(limit) = limit {
                    text(
                        ui,
                        &format!(
                            "{} {} {}",
                            l.t("Grenzwert", "Limite"),
                            limit.text(),
                            m.kind.unit()
                        ),
                    );
                }
            });
            if limit == Some(Limit::Unclear) {
                note(
                    ui,
                    l.t(
                        "Tab. 12 druckt ≥ 53 dB. Das Grenzwertzeichen mit der Agentur klären.",
                        "La tabella 12 riporta ≥ 53 dB. Verificare il segno con l’Agenzia.",
                    ),
                    true,
                );
            }
            let label = |i: usize| format!("R{} · {}", i + 1, c.model.zones[i].name);
            text(ui, l.t("Empfangsraum", "Locale ricevente"));
            let title = c
                .model
                .zones
                .iter()
                .position(|z| z.id == m.room)
                .map(label)
                .unwrap_or_else(|| l.t("Raum auswählen", "Scegli locale").to_owned());
            ComboBox::from_id_salt("sound-room")
                .width(ui.available_width() - 8.)
                .selected_text(title)
                .show_ui(ui, |ui| {
                    for (i, z) in c
                        .model
                        .zones
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| review::daylight::heated(c, *i))
                    {
                        ui.selectable_value(&mut m.room, z.id.clone(), label(i));
                    }
                });
            if let Some(u) = a.indoor.units.iter().find(|q| q.zones.contains(&m.room)) {
                pair(
                    ui,
                    l.t("Empfangseinheit", "Unità ricevente"),
                    format!("U{} · {}", u.id, u.name),
                );
            } else if !detached {
                named(ui, l.t("Empfangseinheit", "Unità ricevente"), &mut m.unit);
            }
            let res = matches!(cat, Category::Dwellings | Category::Single);
            if res {
                ui.checkbox(
                    &mut m.night,
                    l.t("Messung im Schlafbereich", "Misura in zona notte"),
                );
            }
            if m.kind == Kind::Facade {
                text(ui, l.t("Fassadenaufbau", "Tipo di facciata"));
                choice(ui, "facade-type", &mut m.source, &s.facades, l);
                if res {
                    ui.checkbox(
                        &mut m.open,
                        l.t(
                            "Rollläden und Zuluftöffnungen offen",
                            "Oscuranti aperti e prese d’aria in uso normale",
                        ),
                    );
                }
            } else {
                if m.kind.plant()
                    && ui
                        .checkbox(
                            &mut m.common,
                            l.t(
                                "Aufzug, Außen- oder Gemeinschaftsanlage",
                                "Ascensore, impianto esterno o comune",
                            ),
                        )
                        .changed()
                {
                    m.source.clear();
                }
                if m.common {
                    let sources = s
                        .sources
                        .iter()
                        .filter(|q| q.kind == m.kind)
                        .map(|q| q.name.clone())
                        .collect::<Vec<_>>();
                    choice(ui, "sound-source", &mut m.source, &sources, l);
                } else {
                    named(
                        ui,
                        l.t("Senderaum oder Quelle", "Locale emittente o sorgente"),
                        &mut m.source,
                    );
                    if res {
                        ui.checkbox(
                            &mut m.separate,
                            l.t(
                                "Quelle in anderer Wohneinheit",
                                "Sorgente in altra abitazione",
                            ),
                        );
                    }
                    if res || cat == Category::Hospitality {
                        ui.checkbox(
                            &mut m.exposed,
                            l.t(
                                "Größte Lärmbelastung fachlich ermittelt",
                                "Massima esposizione valutata dal tecnico",
                            ),
                        );
                    }
                }
            }
        });
        if row(
            ui,
            "sound-remove-m",
            "X",
            l.t(
                "Messung aus Entwurf entfernen",
                "Rimuovi misura dalla bozza",
            ),
        ) {
            s.samples.remove(self.selected);
            self.typed.remove(&id);
            self.invalid.remove(&id);
            self.selected = self.selected.saturating_sub(1);
        }
        if let Some(n) = self.invalid.iter().next() {
            note(ui, &format!("M{n} · 0–160 dB"), true);
        }
    }
}
