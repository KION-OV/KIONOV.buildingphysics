//! Optional personal pictures under Pläne / Details. A manual slot belongs
//! only to the current section and never changes the thermal evaluation.
use super::*;
use details::wb::{Choice, GUIDE, SLOTS};

pub(super) enum Request {
    One(Choice),
    Variant,
}

#[derive(Default)]
pub(super) struct Panel {
    current: Option<String>,
    pick: Choice,
    all: bool,
}

impl Panel {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        d: &details::Section,
        l: Lang,
        pending: bool,
    ) -> Option<Request> {
        if self.current.as_deref().is_some_and(|prev| prev != d.code) {
            *self = Self::default();
        }
        let open = self.current.is_some();
        let title = if open {
            l.t("Detailbild schließen", "Chiudi immagine")
        } else {
            l.t("JPG für WB.xlsm", "JPG per WB.xlsm")
        };
        if row(
            ui,
            "wb-personal",
            if open { "back" } else { "Download" },
            title,
        ) {
            *self = Self {
                current: (!open).then(|| d.code.clone()),
                ..Self::default()
            };
        }
        self.current.as_ref()?;
        heading(ui, l.t("Eigene Details", "Dettagli personali"));
        ui.checkbox(
            &mut self.all,
            l.t(
                "Alle Details dieser Variante",
                "Tutti i dettagli della variante",
            ),
        );
        if self.all {
            text(ui,l.t("Jeder Schnitt erhält einen eigenen Ordner. Dateinamen sind Vorschläge. Einzelne Nummern werden hier nicht übernommen.","Ogni sezione avrà una propria cartella. I nomi sono proposte. I numeri scelti per le singole immagini non verranno usati."));
        } else {
            self.selection(ui, d, l);
        }
        if pending {
            note(
                ui,
                l.t(
                    "Vor dem Export die offenen Eingaben übernehmen oder verwerfen.",
                    "Prima di esportare applicare o scartare i dati in sospeso.",
                ),
                true,
            );
        } else if action(
            ui,
            "kh-wb-picture",
            if self.all {
                l.t("Alle Bilder speichern", "Salva tutte le immagini")
            } else {
                l.t("Detailbild speichern", "Salva immagine")
            },
            "Download",
            false,
        ) {
            return Some(if self.all {
                Request::Variant
            } else {
                Request::One(self.pick)
            });
        }
        text(ui,l.t("Für „Eigene Details“ das geprüfte JPG neben die Arbeitskopie von WB.xlsm legen.","Per “Dettagli personali” salvare il JPG verificato accanto alla copia di lavoro di WB.xlsm."));
        ui.hyperlink_to(l.t("Vorlage der Agentur", "Modello dell’Agenzia"), GUIDE);
        ui.add_space(6.);
        None
    }
    fn selection(&mut self, ui: &mut Ui, d: &details::Section, l: Lang) {
        let selected = self.pick.slot(d);
        let name = |q: Option<details::wb::Slot>| match q {
            None => l.t("Ohne Zuordnung", "Senza associazione").to_owned(),
            Some(slot) => format!("{}  {}", l.t("Detail", "Dettaglio"), slot.0),
        };
        ComboBox::from_id_salt(("wb-name", &d.code))
            .width((ui.available_width() - 8.).max(105.))
            .height(240.)
            .selected_text(name(selected))
            .show_ui(ui, |ui| {
                if details::wb::suggest(d).is_some()
                    && ui
                        .selectable_label(
                            matches!(self.pick, Choice::Suggest),
                            l.t("Vorschlag verwenden", "Usa proposta"),
                        )
                        .clicked()
                {
                    self.pick = Choice::Suggest;
                }
                for q in std::iter::once(None).chain(SLOTS.into_iter().map(Some)) {
                    if ui.selectable_label(selected == q, name(q)).clicked() {
                        self.pick = Choice::Named(q);
                    }
                }
            });
        text(ui, &self.pick.filename(d));
        let hint = if self.pick.slot(d).is_none() {
            l.t(
                "Für die Vorlage die passende Detailnummer wählen.",
                "Per il modello scegliere il numero del dettaglio.",
            )
        } else if matches!(self.pick, Choice::Suggest) {
            l.t(
                "Vorschlag am Katalog prüfen. Die Nummer bestimmt nur den Dateinamen.",
                "Verificare la proposta nel catalogo. Il numero determina solo il nome del file.",
            )
        } else {
            l.t(
                "Nummer manuell gewählt. Sie bestimmt nur den Dateinamen.",
                "Numero scelto manualmente. Determina solo il nome del file.",
            )
        };
        text(ui, hint);
    }
}
