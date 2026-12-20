use super::*;
use kh::transfer::Reading;
#[derive(Default)]
pub(super) struct Editor {
    group: usize,
    key: String,
    find: String,
}

impl Editor {
    pub(super) fn show(&mut self, ui: &mut Ui, l: Lang, run: &Run) {
        let list = &run.result.review.transfers;
        if list.is_empty() {
            note(ui,l.t("Für die Öffnungsbilanz Fenster und Türen in der thermischen Hülle zuordnen und das Modell neu berechnen.","Per la verifica delle aperture assegnare porte e finestre dell’involucro termico e ricalcolare il modello."),true);
            return;
        }
        let count = list.iter().filter(|q| q.link.buffer).count();
        let errors = list.iter().filter(|q| !q.matched).count();
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            for (i, (label, n)) in [
                (l.t("Alle", "Tutte"), list.len()),
                (l.t("Pufferraum", "Vano non riscaldato"), count),
                (l.t("Abweichungen", "Scostamenti"), errors),
            ]
            .into_iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.group, i, format!("{label} · {n}"));
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.find)
                    .desired_width(140.)
                    .hint_text("F-… · T-… · R…"),
            );
        });
        let label = |r: &Reading| {
            let q = &r.link;
            format!("{} · R{} · {} · {}", q.key, q.room, q.wall, q.product)
        };
        let needle = self.find.trim().to_lowercase();
        let filtered = list
            .iter()
            .filter(|q| match self.group {
                1 => q.link.buffer,
                2 => !q.matched,
                _ => true,
            })
            .filter(|q| label(q).to_lowercase().contains(&needle))
            .collect::<Vec<_>>();
        let Some(first) = filtered.first() else {
            text(
                ui,
                if self.group == 2 && errors == 0 {
                    l.t(
                        "Alle erfassten Öffnungen stimmen mit der Rechnung überein.",
                        "Tutte le aperture rilevate corrispondono al calcolo.",
                    )
                } else {
                    l.t(
                        "Keine passende Öffnung.",
                        "Nessuna apertura corrispondente.",
                    )
                },
            );
            return;
        };
        let r = filtered
            .iter()
            .find(|r| r.link.key == self.key)
            .copied()
            .unwrap_or(first);
        self.key = r.link.key.clone();
        egui::ComboBox::from_id_salt("opening-balance")
            .width(ui.available_width() - 12.)
            .selected_text(label(r))
            .show_ui(ui, |ui| {
                for row in &filtered {
                    ui.selectable_value(&mut self.key, row.link.key.clone(), label(row));
                }
            });
        let q = &r.link;
        let v = |n: Option<f64>, unit: &str| {
            n.map(|x| format!("{} {unit}", l.num(x, 3)))
                .unwrap_or_else(|| "–".into())
        };
        heading(
            ui,
            &format!(
                "{} · {}",
                q.key,
                if q.buffer {
                    l.t("Unbeheizter Raum", "Vano non riscaldato")
                } else {
                    l.t("Außenluft", "Aria esterna")
                }
            ),
        );
        if !r.matched {
            note(
                ui,
                l.t(
                    "Fläche, U-Wert und Wärmeverlust mit der Wandzuordnung abgleichen.",
                    "Verificare area, trasmittanza e dispersione rispetto alla parete assegnata.",
                ),
                true,
            );
        }
        pair(ui, q.source(l), v(r.u, "W/(m²K)"));
        pair(
            ui,
            l.t("Korrekturfaktor fi", "Fattore correttivo fi"),
            v(r.factor, ""),
        );
        pair(
            ui,
            l.t("Wärmeverlust A × U × fi", "Dispersione A × U × fi"),
            v(r.transmission, "W/K"),
        );
        if q.buffer && q.window {
            text(ui,l.t("A.10 · Das Fenster bleibt im Plan sichtbar. Die Rechnung führt es als Pufferraumtür mit Ud = Uw.","A.10 · La finestra resta nel disegno. Il calcolo la tratta come porta verso vano non riscaldato con Ud = Uw."));
        }
        pair(
            ui,
            "ProCasaClima",
            format!("{} · {} {}", q.sheet(), l.t("Zeile", "Riga"), q.row),
        );
        pair(
            ui,
            l.t("Maße", "Dimensioni"),
            format!("{} × {} m", l.num(q.width, 3), l.num(q.height, 3)),
        );
        pair(ui, l.t("Öffnungsfläche", "Area apertura"), v(r.area, "m²"));
        if q.window {
            pair(
                ui,
                l.t("Glasfläche im Modell", "Area vetrata nel modello"),
                v(q.glass, "m²"),
            );
        }
        heading(
            ui,
            &format!("{} · {}", q.wall, l.t("Wandfläche", "Area parete")),
        );
        pair(ui, l.t("Brutto", "Lorda"), v(r.gross, "m²"));
        pair(
            ui,
            l.t("Alle Öffnungen der Wand", "Aperture della parete"),
            v(Some(r.deducted), "m²"),
        );
        pair(
            ui,
            l.t("Verbleibende Wand", "Parete netta"),
            v(r.opaque, "m²"),
        );
        pair(
            ui,
            l.t("Wärmeverlust der Wand", "Dispersione della parete"),
            v(r.wall_transmission, "W/K"),
        );
        text(ui,l.t("Maße in KIONOV.plan prüfen. Wärmedaten und deklarierte Werte im zugeordneten Bauteil ändern.","Verificare le misure in KIONOV.plan. Modificare i dati termici e i valori dichiarati nell’elemento assegnato."));
    }
}
