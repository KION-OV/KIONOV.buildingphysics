use super::*;
use review::opaque::{self, ResultRow};

fn optional(
    ui: &mut Ui,
    l: Lang,
    key: &str,
    name: &str,
    x: &mut Option<f64>,
    default: Option<f64>,
    pct: bool,
) {
    ui.push_id(key, |ui| {
        let mut on = x.is_some();
        let fallback = default.map(|n| l.num(n, 3)).unwrap_or_else(|| "–".into());
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut on, name).changed() {
                *x = if on {
                    Some(default.unwrap_or(0.))
                } else {
                    None
                };
            }
            if let Some(q) = x {
                ui.add(
                    egui::DragValue::new(q)
                        .range(0.0..=if pct { 100. } else { 1. })
                        .max_decimals(5)
                        .speed(if pct { 0.25 } else { 0.002 })
                        .custom_formatter(|n, _| {
                            format!("{n:.4}")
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
                if pct {
                    text(ui, "%");
                }
            } else if !pct {
                text(ui, &format!("{} · {fallback}", l.t("Bisher", "Precedente")));
            }
        });
    });
}
fn label(q: &ResultRow, s: &opaque::Summary, l: Lang) -> String {
    let name = s.assembly(q).map(|p| p.name.as_str()).unwrap_or("–");
    let dir = if q.direction == Some(8) {
        l.t("Horizontal", "Orizzontale")
    } else {
        sun::compass(q.direction, l)
    };
    format!("{} · {dir} · {name}", q.label)
}
fn detail(ui: &mut Ui, s: &opaque::Summary, q: &ResultRow, l: Lang) {
    let Some(m) = s.assembly(q) else {
        note(
            ui,
            l.t(
                "Der Fläche fehlt ein zugeordneter Aufbau.",
                "Stratigrafia mancante per la superficie.",
            ),
            true,
        );
        return;
    };
    let show =
        |n: Option<f64>, places: usize| n.map(|v| l.num(v, places)).unwrap_or_else(|| "–".into());
    let bound = |n: Option<f64>, threshold: Option<f64>, sign: &str, unit: &str| {
        let limit = threshold
            .map(|v| format!(" {sign} {}", l.num(v, 2)))
            .unwrap_or_default();
        format!("{}{limit} {unit}", show(n, 4))
    };
    if !s.checks_active {
        note(ui,l.t("Tabelle 6 dient hier zum Vergleich. Für diesen Standort oder Eingriff läuft keine Südtiroler Einreichprüfung der Sommerbauteile.","La tabella 6 è un confronto. Per questa località o intervento non si applica la verifica estiva per la presentazione in Alto Adige."),false);
    }
    heading(
        ui,
        &format!(
            "{} {} · {} · {}",
            l.t("Aufbau", "Stratigrafia"),
            m.sheet,
            m.name,
            s.zone
        ),
    );
    pair(
        ui,
        l.t("Phasenverschiebung", "Sfasamento"),
        bound(m.shift, s.min_shift, "≥", "h"),
    );
    pair(
        ui,
        l.t("Abschwächung über 24 h", "Attenuazione in 24 h"),
        bound(m.decrement, s.detailed.then_some(0.3), "≤", ""),
    );
    pair(
        ui,
        l.t("Innere Admittanz Y11", "Ammettenza interna Y11"),
        bound(m.y11, s.detailed.then_some(2.), "≥", "W/(m²K)"),
    );
    pair(
        ui,
        l.t("Aufbau nach Tabelle 6", "Stratigrafia secondo tabella 6"),
        q.performance.label(l),
    );
    pair(
        ui,
        l.t(
            "Anforderung für diese Fläche",
            "Requisito di questa superficie",
        ),
        if !s.checks_active {
            l.t("Ohne Zuordnung", "Non assegnato")
        } else if q.requirement == Outcome::Met && q.exposure == Outcome::Missing {
            l.t("Auch bei voller Sonne erfüllt", "Conforme anche al sole")
        } else {
            q.requirement.label(l)
        },
    );
    if !q.reasons.is_empty() {
        note(
            ui,
            &q.reasons
                .iter()
                .map(|k| opaque::reason(k, l))
                .collect::<Vec<_>>()
                .join(" · "),
            q.requirement == Outcome::Failed,
        );
    }
    pair(
        ui,
        l.t("Wärmedurchgang U", "Trasmittanza U"),
        format!("{} W/(m²K)", show(m.u, 4)),
    );
    pair(
        ui,
        l.t(
            "Periodischer Wärmedurchgang Y12",
            "Trasmittanza periodica Y12",
        ),
        format!("{} W/(m²K)", show(m.y12, 5)),
    );
    pair(
        ui,
        l.t(
            "Wärmekapazität innen und außen",
            "Capacità interna ed esterna",
        ),
        format!("{} / {} kJ/(m²K)", show(m.ki, 2), show(m.ke, 2)),
    );
    text(
        ui,
        &format!(
            "{} {} · Z19–Z25",
            l.t("Aufbaublatt", "Foglio stratigrafia"),
            m.sheet
        ),
    );
}
impl Editor {
    pub(super) fn surfaces(
        &mut self,
        ui: &mut Ui,
        l: Lang,
        a: &mut review::Audit,
        run: &Run,
        cfg: &Settings,
    ) {
        let Some(s) = &run.result.review.opaque else {
            return;
        };
        let survey = &mut a.opaque;
        if survey
            .surfaces
            .keys()
            .any(|k| !s.rows.iter().any(|q| q.key == *k))
            && row(
                ui,
                "opaque-forget",
                "X",
                l.t(
                    "Entfallene Flächen aus Entwurf entfernen",
                    "Rimuovere le superfici eliminate dalla bozza",
                ),
            )
        {
            survey
                .surfaces
                .retain(|k, _| s.rows.iter().any(|q| q.key == *k));
        }
        if s.rows.is_empty() {
            text(
                ui,
                l.t(
                    "Keine Außenwand oder Dachfläche zugeordnet.",
                    "Nessuna parete esterna o copertura assegnata.",
                ),
            );
            return;
        }
        self.surface = self.surface.min(s.rows.len() - 1);
        ComboBox::from_id_salt("surface-select")
            .width(ui.available_width() - 8.)
            .selected_text(label(&s.rows[self.surface], s, l))
            .show_ui(ui, |ui| {
                for (i, q) in s.rows.iter().enumerate() {
                    ui.selectable_value(&mut self.surface, i, label(q, s, l));
                }
            });
        let q = &s.rows[self.surface];
        let size = q
            .area
            .map(|x| format!("{} m²", l.num(x, 2)))
            .unwrap_or_else(|| "–".into());
        pair(
            ui,
            &q.source,
            format!(
                "{size} · {}°",
                q.inclination
                    .map(|x| l.num(x, 1))
                    .unwrap_or_else(|| "–".into())
            ),
        );
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.performance,
                false,
                l.t("Besonnung", "Esposizione"),
            );
            ui.selectable_value(&mut self.performance, true, l.t("Kennwerte", "Prestazioni"));
        });
        if self.performance {
            if survey != &cfg.audit.opaque || a.target != cfg.audit.target {
                note(
                    ui,
                    l.t(
                        "Änderungen für die neue Prüfung übernehmen.",
                        "Applicare le modifiche per ripetere la verifica.",
                    ),
                    false,
                );
            } else {
                detail(ui, s, q, l);
            }
            return;
        }
        let mut v = survey.surfaces.get(&q.key).cloned().unwrap_or_default();
        let initial = v.clone();
        ui.push_id(&q.key,|ui|{
            tri(ui,l,l.t("Direkte Sonneneinstrahlung","Sole diretto"),&mut v.exposed);
            if a.target==Target::Renovation{
                tri(ui,l,l.t("Energetisch saniert","Riqualificazione energetica"),&mut v.renovated);
            }
            text(ui,l.t("Quelle zur Besonnung oder Sanierung","Fonte per esposizione o riqualificazione"));
            ui.add(egui::TextEdit::singleline(&mut v.reference).desired_width(ui.available_width()-12.).char_limit(160));
            ui.collapsing(l.t("Strahlung und Verschattungsfaktoren","Radiazione e fattori di ombreggiamento"),|ui|{
                text(ui,l.t("Aktivierte Werte zwischen 0 und 1 werden für diese Fläche verwendet. Direkte Sonne und Faktoren sind getrennte Angaben.","I valori attivi da 0 a 1 valgono per la superficie. L’esposizione diretta è distinta dai fattori."));
                for (i,(name,x)) in [
                    (l.t("Absorption","Assorbimento"),&mut v.absorption),
                    (l.t("Infrarotemission","Emissione infrarossa"),&mut v.emissivity),
                    (l.t("Verschattung im Winter","Ombra invernale"),&mut v.winter),
                    (l.t("Verschattung im Sommer","Ombra estiva"),&mut v.summer),
                    (l.t("Himmelsausschnitt","Vista del cielo"),&mut v.sky)
                ].into_iter().enumerate(){optional(ui,l,&i.to_string(),name,x,q.parameters[i],false);}
            });
        });
        if v != initial {
            if v == Default::default() {
                survey.surfaces.remove(&q.key);
            } else {
                survey.surfaces.insert(q.key.clone(), v);
            }
        }
        if s.detailed || survey.coverage_pct.is_some() {
            heading(
                ui,
                l.t("Kühlung des Gebäudes", "Raffrescamento dell’edificio"),
            );
            optional(
                ui,
                l,
                "cool-pct",
                l.t(
                    "Deckung des Kühlbedarfs",
                    "Copertura del fabbisogno frigorifero",
                ),
                &mut survey.coverage_pct,
                None,
                true,
            );
            text(ui,l.t("Bei Y11 unter 2 W/(m²K) ist die vollständige Deckung nachzuweisen. Das gilt in Zone A bis D.","Se Y11 è inferiore a 2 W/(m²K) documentare la copertura integrale. Vale nelle zone da A a D."));
        }
        if survey.surfaces.contains_key(&q.key)
            && row(
                ui,
                "opaque-reset",
                "History",
                l.t(
                    "Angaben für diese Fläche zurücksetzen",
                    "Ripristina dati della superficie",
                ),
            )
        {
            survey.surfaces.remove(&q.key);
        }
    }
}
