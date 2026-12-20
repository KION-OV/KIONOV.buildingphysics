//! Examine the dimensions of the current draft. A roof reference affects
//! calculation only. Wall axes and floor heights stay in the source model.
use super::*;
use kh::dimensions::{self as dim, Kind, RoofChange};

#[derive(Default)]
pub(super) struct Panel {
    pub(super) tab: usize,
    selected: Option<(Kind, String, usize, String)>,
    open_only: bool,
}

impl Panel {
    pub(super) fn nav(&mut self, ui: &mut Ui, l: Lang) {
        let first = if ui.available_width() < 435. {
            l.t("Zuordnung", "Modello")
        } else {
            l.t("Zuordnung zum Modell", "Collegamento al modello")
        };
        chip(
            ui,
            &[first, l.t("Planmaße", "Quote di progetto")],
            &mut self.tab,
            "kh-measures-nav",
        );
        ui.add_space(4.);
    }

    pub(super) fn draw(&mut self, ui: &mut Ui, l: Lang, study: &Study, draft: &mut Settings) {
        if draft.envelope_manual {
            note(ui,l.t("Die Hülle wird manuell eingegeben. Die Planmaße sind von dieser Eingabe getrennt.","Involucro inserito manualmente. Le quote del modello sono indipendenti dai dati inseriti."),false);
            return;
        }
        let Some(s) = dim::read(study.case(), draft) else {
            note(ui,l.t("Für diesen Vergleich unter Zuordnung die Außenmaße aus Wandachsen ableiten und Aufbauten zuordnen.","Per il confronto, calcola le dimensioni esterne dagli assi e assegna le stratigrafie nella scheda del modello."),false);
            return;
        };
        let open = s.open();
        ui.horizontal_wrapped(|ui| {
            heading(
                ui,
                &format!("{} {}", s.count(), l.t("Elemente", "elementi")),
            );
            ui.add_space(8.);
            ui.add_enabled_ui(open > 0, |ui| {
                if open == 0 {
                    self.open_only = false;
                }
                ui.checkbox(
                    &mut self.open_only,
                    format!("{} · {open}", l.t("Nur offene", "Solo da verificare")),
                );
            });
        });
        let rows = s
            .rows
            .iter()
            .filter(|v| !self.open_only || v.state.open())
            .collect::<Vec<_>>();
        let key = |v: &dim::Row| (v.kind, v.product.clone(), v.floor, v.elements[0].clone());
        if rows.is_empty() {
            return;
        }
        let mut ix = rows
            .iter()
            .position(|v| self.selected.as_ref() == Some(&key(v)))
            .unwrap_or_default();
        let name = |q: &dim::Row| {
            format!(
                "{} · {}   {}    /    {} ×   {}   ·    {}",
                q.floor,
                q.kind.label(l),
                q.product,
                q.elements.len(),
                q.state.label(l),
                q.elements[0]
            )
        };
        ComboBox::from_id_salt("kh-measure-rows")
            .width((ui.available_width() - 12.).max(60.))
            .selected_text(name(rows[ix]))
            .truncate()
            .height(298.)
            .show_ui(ui, |ui| {
                for (i, q) in rows.iter().enumerate() {
                    ui.selectable_value(&mut ix, i, name(q));
                }
            });
        let q = rows[ix];
        self.selected = Some(key(q));
        text(ui, &q.elements.join(", "));
        let value = |v: Option<f64>| v.map(|d| n(l, d, 2, "mm")).unwrap_or_else(|| "–".into());
        if q.added_mm > 0. {
            pair(
                ui,
                l.t("Aufbau ohne Ergänzung", "Strati senza integrazioni"),
                value(q.base_mm),
            );
            pair(
                ui,
                l.t("Äußere Bekleidung ergänzt", "Rivestimento esterno aggiunto"),
                value(Some(q.added_mm)),
            );
        }
        pair(ui, l.t("Gesamtstärke", "Spessore totale"), value(q.full_mm));
        pair(ui, l.t("Im Modell", "Nel modello"), value(q.model_mm));
        pair(
            ui,
            if q.manual {
                l.t("Manueller Bezug", "Riferimento manuale")
            } else {
                l.t("Rechenmaß", "Quota di calcolo")
            },
            value(q.used_mm),
        );
        if q.kind == Kind::Roof && q.pitch_deg.abs() > 1e-8 {
            pair(
                ui,
                l.t("Dachneigung", "Pendenza"),
                n(l, q.pitch_deg, 1, "°"),
            );
            pair(
                ui,
                l.t("Rechenmaß lotrecht", "Quota di calcolo verticale"),
                value(q.vertical_mm),
            );
        }
        if q.model_delta_mm.is_some() {
            pair(
                ui,
                l.t("Gesamt − Modell", "Totale − modello"),
                value(q.model_delta_mm),
            );
        }
        if q.used_delta_mm.is_some() && q.used_mm != q.model_mm {
            pair(
                ui,
                l.t("Gesamt − Rechenmaß", "Totale − quota di calcolo"),
                value(q.used_delta_mm),
            );
        }
        if q.state == dim::State::Missing {
            note(
                ui,
                l.t(
                    "Unter Bauteile einen Aufbau zuordnen.",
                    "Assegnare una stratigrafia in Elementi.",
                ),
                true,
            );
        } else if q.kind == Kind::Foundation {
            note(ui,l.t("Die Bezugsebene am Fundament nach Tabelle A4 festlegen. Sie kann von der Gesamtstärke abweichen.","Scegliere la quota di fondazione secondo tabella A4. Può differire dallo spessore totale."),false);
        } else if q.state.open() {
            note(ui,match q.kind{
                Kind::Slab => l.t("Die Höhen der beiden Geschosse bestimmen den Platz für die Zwischendecke. Ebenen im Plan und Schichten unter Bauteile abgleichen.","Lo spazio per il solaio dipende dalle quote dei due piani. Confrontare i livelli con gli strati assegnati."),
                Kind::Roof => l.t("Die Dachstärke wird senkrecht zur Dachfläche gemessen. Dachkörper und Aufbau prüfen.","Lo spessore si misura perpendicolarmente alla falda. Verificare il tetto e la stratigrafia."),
                _=>l.t("Achsen, Außenmaße und ergänzte Schichten im Quellmodell prüfen.","Verificare assi, dimensioni esterne e strati aggiunti nel modello di origine."),
            },true);
        }
        if q.kind == Kind::Roof
            && let Some(change) = s.roof_change()
        {
            let label = match change {
                RoofChange::Assigned => l
                    .t(
                        "Zugeordnete Dachstärken verwenden",
                        "Usa gli spessori assegnati ai tetti",
                    )
                    .to_owned(),
                RoofChange::All(mm) => format!(
                    "{} · {}",
                    l.t(
                        "Alle Dächer mit Bekleidung ansetzen",
                        "Includi il rivestimento per tutti i tetti"
                    ),
                    value(Some(mm))
                ),
            };
            if row(ui, "kh-measures-roof", "Layers", &label) {
                change.apply(draft);
                ui.ctx().request_repaint();
            }
            text(ui,l.t("Ändert den Höhenbezug aller Dächer für die Berechnung. Die Zeichnung bleibt erhalten.","Aggiorna il riferimento di calcolo per tutti i tetti. Il disegno resta invariato."));
        }
        text(ui,l.t("Die Plankontrolle markiert Abweichungen über 2 mm. Alle Werte stehen im Bericht und in Planmasse.csv.","Controllo interno per scarti superiori a 2 mm. Tutte le voci sono riportate nella relazione e in Planmasse.csv."));
    }
}
