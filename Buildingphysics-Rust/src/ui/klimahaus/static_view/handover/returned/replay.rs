use super::*;
use imported::roundtrip::replay::{Adjustment, Replay};

#[derive(Default)]
pub(super) struct View {
    pub open: bool,
    pub results: bool,
    pub more: bool,
}

impl View {
    pub(super) fn from_probe(&mut self, ui: &mut Ui, l: Lang, r: &Replay) -> bool {
        if r.outside_preview == 0 {
            return false;
        }
        if row(
            ui,
            "import-replay-remaining",
            "Search",
            &format!(
                "{} {}",
                r.outside_preview,
                if r.outside_preview == 1 {
                    l.t("weitere Eingabe prüfen", "altro dato da verificare")
                } else {
                    l.t("weitere Eingaben prüfen", "altri dati da verificare")
                }
            ),
        ) {
            *self = Self {
                open: true,
                results: false,
                more: true,
            };
            return true;
        }
        false
    }
    pub(super) fn show(&mut self, ui: &mut Ui, l: Lang, r: &Replay) {
        ui.checkbox(
            &mut self.open,
            l.t(
                "Kontrollrechnung mit Originaleingaben",
                "Calcolo di controllo con i dati originali",
            ),
        );
        if !self.open {
            return;
        }
        text(ui,l.t(
            "KIONOV prüft, wie der Import mit allen erfassten Eingaben der ursprünglichen XLSM rechnet. Auch belegte Zellen können in dieser Simulation ihren Wert verlieren. Alle Dateien bleiben unverändert.",
            "KIONOV verifica il calcolo del file importato con tutti i dati rilevati nel file XLSM originale. Anche le celle compilate possono perdere il valore nella simulazione. Tutti i file restano invariati."
        ));
        if !r.blocked.is_empty() {
            let cells = r
                .blocked
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            note(
                ui,
                &format!(
                    "{}   ·   {}   ·   {cells}",
                    l.t("Kontrolle unvollständig", "Controllo incompleto"),
                    r.blocked.len()
                ),
                true,
            );
            self.results = false;
        } else {
            text(
                ui,
                &format!(
                    "{} {}   ·   {} {}   ·   {} {}   ·   {} {}",
                    r.filled,
                    l.t(
                        "ergänzt",
                        if r.filled == 1 {
                            "integrato"
                        } else {
                            "integrati"
                        }
                    ),
                    r.replaced,
                    l.t(
                        "ersetzt",
                        if r.replaced == 1 {
                            "sostituito"
                        } else {
                            "sostituiti"
                        }
                    ),
                    r.cleared,
                    if r.cleared == 1 {
                        l.t("Wert entfernt", "dato rimosso")
                    } else {
                        l.t("Werte entfernt", "dati rimossi")
                    },
                    r.cleared_errors,
                    if r.cleared_errors == 1 {
                        l.t("Fehlereintrag entfernt", "errore rimosso")
                    } else {
                        l.t("Fehlereinträge entfernt", "errori rimossi")
                    }
                ),
            );
            note(
                ui,
                &format!(
                    "{} {}   ·   {} {}   ·   {} {}   ·   {} {}",
                    r.equal,
                    l.t("wie im Original", "come in origine"),
                    r.different,
                    l.t("abweichend", "diversi"),
                    r.errors,
                    l.t("gleiche Fehler", "errori uguali"),
                    r.empty,
                    l.t("beidseitig leer", "vuoti in entrambi")
                ),
                r.different + r.errors + r.empty > 0,
            );
            ui.checkbox(
                &mut self.results,
                l.t(
                    "Rechenwerte der Kontrolle anzeigen",
                    "Mostra i risultati del controllo",
                ),
            );
        }
        if self.results {
            text(
                ui,
                l.t(
                    "Import → Kontrollrechnung. Verglichen wird mit dem Original.",
                    "Importazione → controllo. Il confronto si riferisce all’originale.",
                ),
            );
            return;
        }
        if r.outside_preview < r.adjustments.len() {
            ui.checkbox(
                &mut self.more,
                l.t(
                    "Eingaben der Probe ausblenden",
                    "Nascondi i dati già usati nella prova",
                ),
            );
        } else {
            self.more = false;
        }
        let mut sections: Vec<(_, usize)> = Vec::new();
        for c in r.adjustments.iter().filter(|v| !self.more || !v.in_preview) {
            if let Some((_, n)) = sections.iter_mut().find(|(s, _)| *s == c.section) {
                *n += 1;
            } else {
                sections.push((c.section, 1));
            }
        }
        let summary = sections
            .iter()
            .map(|(s, n)| format!("{} {n}", s.label(l)))
            .collect::<Vec<_>>()
            .join("   ·   ");
        text(ui, &summary);
        text(
            ui,
            l.t(
                "Import → Original. Jede Abweichung im Projekt prüfen.",
                "Importazione → originale. Verificare ogni differenza nel progetto.",
            ),
        );
    }
}

pub(super) fn show_item(ui: &mut Ui, l: Lang, c: &Adjustment, f: &Field) {
    tag(
        ui,
        &format!("{}   ·   {}", c.section.label(l), c.operation.label(l)),
    );
    text(ui, &c.xlsm);
    let literal = |v: &Cell| {
        if let Some(Input::Blank) = v.value.as_ref() {
            l.t("leer", "vuoto").to_owned()
        } else if let Some(Input::Text(t)) = v.value.as_ref()
            && t.is_empty()
        {
            l.t("leerer Text", "testo vuoto").to_owned()
        } else {
            cell(v, l)
        }
    };
    text(
        ui,
        &format!("{}  →  {}", literal(&f.received), literal(&f.original)),
    );
}
