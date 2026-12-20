//! Cross-province lookup from the licensed template. Searching is transient.
//! A click edits only the active draft. An explicit apply still runs all
//! original choice and input checks before a workbook can be prepared.
use super::*;
use kh::locality::Place;

#[derive(Default)]
pub(super) struct Finder {
    open: bool,
    query: String,
    limit: usize,
}

impl Finder {
    pub(super) fn close(&mut self) -> bool {
        let was = self.open;
        *self = Self::default();
        was
    }

    pub(super) fn show(&mut self, ui: &mut Ui, l: Lang, t: &Template) -> Option<Place> {
        let opening = !self.open;
        if opening {
            if !row(
                ui,
                "kh-italy",
                "Search",
                l.t(
                    "Klimastandort in Italien suchen",
                    "Cerca località climatica in Italia",
                ),
            ) {
                return None;
            }
            self.open = true;
            self.limit = 8;
            ui.ctx().request_repaint();
        }
        let mut stop = false;
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 113.).max(60.);
            let input = ui.add_sized(
                [w, 30.],
                egui::TextEdit::singleline(&mut self.query)
                    .id_salt("kh-italy-query")
                    .char_limit(90)
                    .hint_text(l.t("Ort oder Provinzkürzel", "Comune o sigla della provincia")),
            );
            if opening {
                input.request_focus();
                input.scroll_to_me(Some(egui::Align::TOP));
            }
            if input.changed() {
                self.limit = 8;
            }
            let (r, _) = ui.allocate_exact_size(egui::vec2(102., 30.), egui::Sense::hover());
            stop = btn(
                ui,
                r,
                "kh-italy-close",
                l.t("Schließen", "Chiudi"),
                "X",
                false,
            );
        });
        if stop {
            self.close();
            return None;
        }
        let Some(directory) = t.directory() else {
            note(
                ui,
                l.t(
                    "Ortsverzeichnis nicht verfügbar. Die Listen der Vorlage unten verwenden.",
                    "Elenco non disponibile. Usare le liste del modello qui sotto.",
                ),
                true,
            );
            return None;
        };
        if self.query.trim().is_empty() {
            text(
                ui,
                &format!(
                    "{}  ·  {}  ·  {}",
                    directory.len(),
                    l.t(
                        "Klimastandorte in ProCasaClima 1.3.7",
                        "Località in ProCasaClima 1.3.7"
                    ),
                    l.t("z. B. Meran oder TN", "ad es. Merano o TN")
                ),
            );
            return None;
        }
        let results = directory.search(&self.query);
        if results.is_empty() {
            text(
                ui,
                l.t(
                    "Kein Treffer. Anderen Ortsnamen oder Provinzkürzel eingeben.",
                    "Nessun risultato. Prova un altro comune o la sigla della provincia.",
                ),
            );
            return None;
        }
        if results.len() > self.limit {
            text(
                ui,
                &format!("{} {} {}", self.limit, l.t("von", "di"), results.len()),
            );
        }
        for item in results.iter().take(self.limit) {
            let place = &item.place;
            let name = match place.group {
                2 => l.t("Südtirol", "Alto Adige"),
                3 => l.t("Friaul-Julisch Venetien", "Friuli Venezia Giulia"),
                _ => &place.province,
            };
            let label = format!("{}  ·  {name}", item.title(l));
            let id = format!(
                "kh-italy-{}-{}-{}",
                place.group, place.code, place.town_index
            );
            if row(ui, &id, "globe", &label) {
                self.close();
                return Some(place.clone());
            }
        }
        if results.len() > self.limit
            && row(
                ui,
                "kh-italy-more",
                "Plus",
                l.t("Weitere Orte zeigen", "Altri comuni"),
            )
        {
            self.limit += 16;
        }
        ui.separator();
        None
    }
}
