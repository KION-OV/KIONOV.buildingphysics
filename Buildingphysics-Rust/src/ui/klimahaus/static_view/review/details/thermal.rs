use super::*;
mod focus;
mod installation;
mod overview;
mod raft;
mod section;
use crate::model::Case;
use review::joint::{self, Face, Method, Origin, Proof, Row, Summary, Work};
#[derive(Default)]
pub(super) struct Editor {
    selected: usize,
    filter: usize,
    installation_open: bool,
    raft_open: bool,
    route: focus::Route,
    section: section::Panel,
    overview: overview::Panel,
    find: String,
    pub(super) group: Option<(bool, usize)>,
}
fn number(
    ui: &mut Ui,
    label: &str,
    value: &mut Option<f64>,
    hint: f64,
    range: std::ops::RangeInclusive<f64>,
    suffix: &str,
) {
    ui.push_id(label, |ui| {
        ui.horizontal_wrapped(|ui| {
            let mut active = value.is_some();
            if ui.checkbox(&mut active, label).changed() {
                *value = active.then_some(hint.clamp(*range.start(), *range.end()));
            }
            if let Some(v) = value {
                ui.add(
                    egui::DragValue::new(v)
                        .speed(0.01)
                        .range(range)
                        .max_decimals(6)
                        .custom_formatter(|n, _| {
                            format!("{n:.6}")
                                .trim_end_matches('0')
                                .trim_end_matches('.')
                                .replace('.', ",")
                        })
                        .custom_parser(|s| {
                            s.trim()
                                .replace(',', ".")
                                .parse::<f64>()
                                .ok()
                                .filter(|v| v.is_finite())
                        }),
                );
                text(ui, suffix);
            }
        });
    });
}
fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: &str,
    value: &mut T,
    list: &[T],
    label: impl Fn(T) -> &'static str,
) {
    egui::ComboBox::from_id_salt(id)
        .width((ui.available_width() - 12.).max(40.))
        .selected_text(label(*value))
        .show_ui(ui, |ui| {
            for &v in list {
                ui.selectable_value(value, v, label(v));
            }
        });
}
fn reading(l: Lang, q: Option<f64>, suffix: &str) -> String {
    q.map(|v| format!("{} {suffix}", l.num(v, 3)))
        .unwrap_or_else(|| "–".into())
}
fn inspect(ui: &mut Ui, l: Lang, s: &Summary, r: &Row) {
    let q = &r.link;
    if let Some(d) = &q.resolution {
        heading(
            ui,
            l.t("Wärmeverlust nach A.11", "Dispersione secondo A.11"),
        );
        note(ui, d.state.label(l), !d.applied());
        pair(
            ui,
            l.t("Temperaturgrenze A.11", "Limite di temperatura A.11"),
            reading(l, Some(d.minimum), "°C"),
        );
        pair(
            ui,
            l.t("Klasse vor Prüfung", "Classe prima della verifica"),
            &d.original_class,
        );
        if let Some(v) = &d.trial_class {
            pair(
                ui,
                l.t(
                    "Klasse mit beantragtem Abzug",
                    "Classe con esclusione richiesta",
                ),
                v,
            );
        }
        pair(
            ui,
            l.t("Ausgangswert ψ × L", "Valore iniziale ψ × L"),
            reading(l, d.original_psi.map(|v| v * q.metres), "W/K"),
        );
        if d.applied() {
            text(ui,l.t("Die Position bleibt im Plan sichtbar. Ihr Längenanteil entfällt in der Jahresbilanz.","Il nodo resta in tavola. La sua lunghezza è esclusa dal bilancio annuale."));
        }
    }
    heading(
        ui,
        &format!("{} · {}", q.detail, q.kind.name(l == Lang::It)),
    );
    pair(
        ui,
        l.t("Prüfung der Temperatur", "Verifica della temperatura"),
        r.outcome.label(l),
    );
    pair(
        ui,
        l.t("Mindestwert", "Valore minimo"),
        reading(l, r.minimum, "°C"),
    );
    pair(
        ui,
        l.t("Oberfläche laut Nachweis", "Superficie da relazione"),
        reading(l, r.surface, "°C"),
    );
    pair(
        ui,
        l.t("Temperaturfaktor", "Fattore di temperatura"),
        reading(l, r.f_rsi, "fRsi"),
    );
    pair(
        ui,
        l.t("Kältester Monat", "Mese più freddo"),
        reading(l, s.coldest, "°C"),
    );
    pair(
        ui,
        l.t("Rsi laut Tabelle 5", "Rsi da tabella 5"),
        reading(l, Some(r.required_rsi), "m²K/W"),
    );
    let source = if let Some(row) = q.row {
        format!(
            "{} · {row}",
            if q.ground {
                "calc boden-terr(det)"
            } else {
                "WB-PT"
            }
        )
    } else {
        "–".into()
    };
    pair(ui, l.t("Zuordnung", "Assegnazione"), source);
    pair(
        ui,
        l.t("Länge", "Lunghezza"),
        reading(l, Some(q.metres), "m"),
    );
    pair(ui, "ψ", reading(l, q.psi, "W/(mK)"));
    pair(ui, "ψ × L", reading(l, q.psi.map(|n| n * q.metres), "W/K"));
    if !q.source.is_empty() {
        text(ui, &q.source);
    }
    for why in &r.reasons {
        note(
            ui,
            joint::reason(why, l),
            matches!(
                why.as_str(),
                "ground" | "limit" | "power" | "sensor" | "boundaries"
            ),
        );
    }
}
fn fields(ui: &mut Ui, l: Lang, s: &Summary, r: &Row, d: &mut Proof, repair: bool) {
    if repair {
        choice(ui, "joint-work", &mut d.work, &Work::ALL, |v| v.label(l));
    }
    choice(ui, "joint-method", &mut d.method, &Method::ALL, |v| {
        v.label(l)
    });
    field(
        ui,
        l.t(
            "Fundstelle im Bericht oder Katalog",
            "Riferimento in relazione o catalogo",
        ),
        &mut d.reference,
    );
    if r.link.origin == Origin::Model
        || r.link
            .resolution
            .as_ref()
            .is_some_and(|v| v.original_origin == Origin::Model)
    {
        ui.checkbox(
            &mut d.psi_report,
            l.t(
                "ψ im Bericht nach UNI EN ISO 10211 belegt",
                "ψ documentato secondo UNI EN ISO 10211",
            ),
        );
    }
    if matches!(d.method, Method::Catalogue | Method::ExistingFem) {
        ui.checkbox(
            &mut d.comparable,
            l.t(
                "Thermisch vergleichbare Ausführung",
                "Esecuzione termicamente equivalente",
            ),
        );
    }
    if d.method == Method::Fem {
        ui.checkbox(
            &mut d.validated,
            l.t(
                "2D-Modell nach UNI EN ISO 10211 validiert",
                "Modello 2D validato secondo UNI EN ISO 10211",
            ),
        );
        choice(ui, "joint-rsi", &mut d.face, &Face::ALL, |v| v.label(l));
        let te = reading(l, s.coldest, "°C");
        let rs = l.num(d.face.rsi(), 2);
        text(
            ui,
            &format!(
                "{} · Ti 20 °C · Te {te} · Rsi {rs} · Rse 0,04 m²K/W",
                l.t("Vorgabe Tab. 4–5", "Tab. 4–5")
            ),
        );
        ui.horizontal_wrapped(|ui| {
            number(ui, "Ti", &mut d.interior, 20., -80.0..=100., "°C");
            number(
                ui,
                "Te",
                &mut d.exterior,
                s.coldest.unwrap_or_default(),
                -80.0..=100.,
                "°C",
            );
            number(ui, "Rsi", &mut d.rsi, d.face.rsi(), 0.0..=10., "m²K/W");
            number(ui, "Rse", &mut d.rse, 0.04, 0.0..=10., "m²K/W");
        });
        if r.link.ground || r.link.unheated {
            ui.checkbox(
                &mut d.corrected,
                l.t(
                    "Temperaturkorrektur nach UNI EN ISO 13788 im Bericht",
                    "Correzione secondo UNI EN ISO 13788 documentata",
                ),
            );
        }
    }
    if matches!(
        d.method,
        Method::Fem | Method::Catalogue | Method::ExistingFem
    ) {
        number(
            ui,
            l.t("Kälteste Oberfläche", "Superficie più fredda"),
            &mut d.surface,
            0.,
            -80.0..=100.,
            "°C",
        );
        if repair && d.work == Work::Renovated {
            if d.method != Method::Fem {
                number(ui, "Ti", &mut d.interior, 20., -80.0..=100., "°C");
            }
            number(
                ui,
                l.t("Raumluftfeuchte", "Umidità interna"),
                &mut d.relative_humidity,
                45.,
                0.0..=100.,
                "%",
            );
        }
    }
    if matches!(
        d.method,
        Method::Fem | Method::Catalogue | Method::ExistingFem
    ) || d.omit_resolved
    {
        ui.checkbox(
            &mut d.omit_resolved,
            l.t(
                "Als gelöst bestätigt · Abzug nach A.11 prüfen",
                "Nodo confermato risolto · verifica esclusione A.11",
            ),
        );
        if d.omit_resolved {
            text(ui,l.t("Nach dem Übernehmen unter Prüfergebnis den Temperaturbeleg als PDF zuordnen. Der Ansatz entfällt erst nach Prüfung von Temperatur, Klasse und Beleg.","Dopo l’applicazione associare il PDF della temperatura nelle verifiche. La dispersione viene esclusa dopo i controlli su temperatura, classe e allegato."));
        }
    }
    if d.method == Method::Electric {
        tri(
            ui,
            l,
            l.t(
                "Oberflächensensor schaltet ein und aus",
                "Sensore superficiale di comando",
            ),
            &mut d.sensor,
        );
        number(
            ui,
            l.t("Nennleistung", "Potenza nominale"),
            &mut d.watts_per_m,
            0.,
            0.0..=10000.,
            "W/m",
        );
    }
    if s.zone == "F" && r.link.opening().is_some_and(|k| k.starts_with("F-")) {
        ui.checkbox(
            &mut d.impossible,
            l.t(
                "Einhaltung technisch nicht möglich",
                "Impossibilità tecnica",
            ),
        );
        ui.checkbox(
            &mut d.best_practice,
            l.t(
                "Nach Stand der Technik ausgeführt",
                "Eseguito a regola d’arte",
            ),
        );
    }
}
impl Editor {
    pub(super) fn overview_key(&self) -> usize {
        self.overview.key()
    }
    pub(super) fn overview(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        c: &Case,
        cfg: &Settings,
        a: &review::Audit,
        run: &Run,
        page: usize,
    ) -> bool {
        if !matches!(page, 3 | 5) || self.group.is_some() || (page == 3 && self.section.opened()) {
            self.overview.close();
            return false;
        }
        self.overview.show(ui, l, c, cfg, run, a != &cfg.audit)
    }
    pub(super) fn restrict(&mut self, group: (bool, usize)) {
        self.overview.close();
        self.group = Some(group);
        self.find.clear();
        self.filter = 0;
        self.selected = usize::MAX;
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        c: &Case,
        cfg: &Settings,
        a: &mut review::Audit,
        run: &Run,
        results: bool,
    ) {
        let Some(s) = &run.result.review.joints else {
            text(
                ui,
                l.t(
                    "Modellanschlüsse neu berechnen.",
                    "Ricalcolare i nodi del modello.",
                ),
            );
            return;
        };
        let from_model = !s.rows.is_empty();
        if !from_model {
            note(ui,l.t("Keine zugeordneten Modellkanten. Bei manueller Hülle die Anschlüsse separat prüfen.","Nessun bordo associato. Verificare separatamente i nodi dell’involucro manuale."),true);
            return;
        }
        let group = self.group;
        let included =
            |r: &Row| group.is_none_or(|(g, n)| r.link.ground == g && r.link.row == Some(n));
        if let Some((g, n)) = group {
            let count = s.rows.iter().filter(|r| included(r)).count();
            let title = if g { "calc boden-terr(det)" } else { "WB-PT" };
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{title} · {} {n} · {count}",
                        l.t("Zeile", "Riga")
                    ))
                    .font(bold(13.))
                    .color(PET),
                );
                if ui.button(l.t("Alle Zeilen", "Tutte le righe")).clicked() {
                    self.group = None;
                }
            });
        }
        let failed = s
            .rows
            .iter()
            .filter(|r| included(r))
            .filter(|q| q.outcome == Outcome::Failed)
            .count();
        let missing = s
            .rows
            .iter()
            .filter(|r| included(r))
            .filter(|q| matches!(q.outcome, Outcome::Missing | Outcome::Document))
            .count();
        ui.add_space(5.);
        let requests = s
            .rows
            .iter()
            .filter(|r| included(r))
            .filter_map(|r| r.link.resolution.as_ref());
        let requested = requests.clone().count();
        let omissions = requests.filter(|v| v.applied()).count();
        if (requested == 0 && self.filter == 3) || (failed == 0 && self.filter == 1) {
            self.filter = 0;
        }
        let all = format!(
            "{} · {}",
            l.t("Alle", "Tutti"),
            s.rows.iter().filter(|r| included(r)).count()
        );
        let faults = format!(
            "{} · {failed}",
            l.t("Nachweis verfehlt", "Verifica negativa")
        );
        let gaps = format!("{} · {missing}", l.t("Nachweis offen", "Verifica aperta"));
        ui.horizontal_wrapped(|ui| {
            for (i, label) in [&all, &faults, &gaps].into_iter().enumerate() {
                if i == 1 && failed == 0 {
                    continue;
                }
                ui.selectable_value(&mut self.filter, i, label);
            }
            if requested > 0 {
                ui.selectable_value(
                    &mut self.filter,
                    3,
                    format!("A.11 · {omissions}/{requested}"),
                );
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.find)
                    .desired_width(140.)
                    .hint_text("KH-… · J-… · F-…"),
            );
        });
        let needle = self.find.trim().to_lowercase();
        let title = |r: &Row| {
            format!(
                "{} · {} · {} · {} · {}",
                r.link.id,
                r.link.detail,
                r.link.kind.name(l == Lang::It),
                r.link.rooms(),
                r.link.component_marks()
            )
        };
        let indexes = s
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                included(r)
                    && (match self.filter {
                        1 => r.outcome == Outcome::Failed,
                        2 => matches!(r.outcome, Outcome::Missing | Outcome::Document),
                        3 => r.link.resolution.is_some(),
                        _ => true,
                    })
                    && (needle.is_empty()
                        || title(r).to_lowercase().contains(&needle)
                        || r.link.parts.join(", ").to_lowercase().contains(&needle))
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let Some(&first) = indexes.first() else {
            text(
                ui,
                l.t(
                    "Keine passende Position.",
                    "Nessuna posizione corrispondente.",
                ),
            );
            return;
        };
        if !indexes.contains(&self.selected) {
            self.selected = first;
        }
        egui::ComboBox::from_id_salt("joint-choice")
            .width(ui.available_width() - 12.)
            .selected_text(title(&s.rows[self.selected]))
            .show_ui(ui, |ui| {
                for &i in &indexes {
                    let r = &s.rows[i];
                    ui.selectable_value(&mut self.selected, i, title(r));
                }
            });
        let r = &s.rows[self.selected];
        let q = &r.link;
        if results {
            if matches!(
                q.kind,
                crate::library::joints::Kind::Ground | crate::library::joints::Kind::Threshold
            ) && a.joints.rafts != cfg.audit.joints.rafts
            {
                note(
                    ui,
                    l.t(
                        "Änderungen am Sockel zuerst übernehmen und prüfen.",
                        "Applicare e verificare prima le modifiche allo zoccolo.",
                    ),
                    true,
                );
                return;
            }
            if q.opening().is_some() && a.joints.installation != cfg.audit.joints.installation {
                note(
                    ui,
                    l.t(
                        "Einbaudaten zuerst übernehmen und prüfen.",
                        "Applicare e verificare prima i dati di posa.",
                    ),
                    true,
                );
                return;
            }
            if !self.section.show(
                ui,
                l,
                c,
                cfg,
                s,
                r,
                a.joints.proof(q).face,
                &run.result.review.ground,
                &run.result.review.scope,
                joint::numerical::a11_limit(s, &run.result),
                section::Open::Single,
            ) {
                inspect(ui, l, s, r);
            }
            return;
        }
        let repair = a.target == Target::Renovation;
        let survey = &mut a.joints;
        if raft::edit(
            ui,
            l,
            c,
            cfg,
            survey,
            r,
            &run.result.review.ground,
            &mut self.raft_open,
            None,
        ) {
            return;
        }
        if installation::edit(ui, l, c, survey, r, &mut self.installation_open, None) {
            return;
        }
        let matches = s.rows.iter().filter(|v| v.link.token == q.token).count();
        let mut single = survey.places.contains_key(&q.place);
        let mut d = survey.proof(q);
        ui.horizontal_wrapped(|ui| {
            text(ui, &format!("{} · {} ×", q.detail, matches));
            if ui
                .checkbox(
                    &mut single,
                    l.t(
                        "Eigene Angaben nur für diese Position",
                        "Dati propri solo per questa posizione",
                    ),
                )
                .changed()
            {
                if single {
                    survey.places.insert(q.place.clone(), d.clone());
                } else {
                    survey.places.remove(&q.place);
                    d = survey.proof(q);
                }
            }
        });
        if !single && matches > 1 {
            text(
                ui,
                l.t(
                    "Änderungen gelten für alle Positionen dieses Typs ohne eigene Angaben.",
                    "Le modifiche valgono per le posizioni del tipo senza dati propri.",
                ),
            );
        }
        let old = d.clone();
        ui.push_id((&q.place, single), |ui| fields(ui, l, s, r, &mut d, repair));
        if d != old {
            if single {
                survey.places.insert(q.place.clone(), d.clone());
            } else if d == Proof::default() {
                survey.types.remove(&q.token);
            } else {
                survey.types.insert(q.token.clone(), d.clone());
            }
        }
        if repair && d.work == Work::Renovated {
            for n in &q.zones {
                let z = &c.model.zones[*n - 1];
                if !review::daylight::heated(c, n - 1) {
                    continue;
                }
                let mut active = survey.terminals.contains(&z.id);
                if ui
                    .checkbox(
                        &mut active,
                        format!(
                            "R{n} · {} · {}",
                            z.name,
                            l.t("Zu- oder Abluftöffnung", "Bocchetta di mandata o ripresa")
                        ),
                    )
                    .changed()
                {
                    if active {
                        survey.terminals.insert(z.id.clone());
                    } else {
                        survey.terminals.remove(&z.id);
                    }
                }
            }
        }
        pair(ui, q.origin.label(l), reading(l, q.psi, "W/(mK)"));
        if run.plan.example {
            ui.checkbox(
                &mut survey.conservative,
                l.t(
                    "A.11 statt der Beispielwerte anwenden",
                    "Applica A.11 al posto dei valori di esempio",
                ),
            );
        }
        text(ui,l.t("Nachweis unter Prüfergebnis zum aktuellen Projektstand zuordnen. Zahlen gelten nach dem erneuten Prüfen.","Allegare il documento alla revisione corrente nelle verifiche. Risultati aggiornati al ricalcolo."));
    }
}
