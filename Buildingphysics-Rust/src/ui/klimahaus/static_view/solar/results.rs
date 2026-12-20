use super::*;
fn service_rows(ui: &mut Ui, l: Lang, values: [Option<f64>; 5]) {
    for (id, v) in panel::ORDER.into_iter().zip(values) {
        pair(ui, id.label(l), balance(l, v))
    }
}
pub(super) fn summary(ui: &mut Ui, l: Lang, s: &Balance, d: &mut Draft) {
    if !s.verified() {
        note(
            ui,
            &format!(
                "{}   {}",
                l.t(
                    "Monatsbilanz und Energieträger prüfen",
                    "Verificare il bilancio mensile e i vettori"
                ),
                s.issues
                    .iter()
                    .chain(&s.missing)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            true,
        );
    }
    if s.layout.is_some() && !s.confirmed {
        note(
            ui,
            l.t(
                "Die Angaben zur Fläche und zur Belegung unter Grundfläche prüfen.",
                "Verificare superficie e disposizione in Superficie.",
            ),
            true,
        )
    }
    if !s.pv && !s.thermal {
        text(ui,l.t("Keine Solaranlage aktiv. Ein Feld auf dem Dach ergänzen oder die Anlagenwerte in der Anlagentechnik eingeben.","Nessun impianto solare attivo. Aggiungere un campo sul tetto o impostare l’impianto in Impianti tecnici."));
    }
    if s.pv {
        heading(ui, l.t("Photovoltaik", "Fotovoltaico"));
        pair(
            ui,
            l.t("Installiert", "Installata"),
            num(l, s.cell("G42"), 3, "kWp"),
        );
        pair(
            ui,
            l.t("Nettofläche", "Superficie netta"),
            num(l, s.cell("G40"), 3, "m²"),
        );
        if !s.matches_kw() {
            note(ui,l.t("Fläche und Wirkungsgrad ergeben eine andere Spitzenleistung als G42. Datenblatt prüfen.","Superficie ed efficienza indicano una potenza diversa da G42. Verificare la scheda tecnica."),true)
        }
    }
    if s.pv || !s.limits.is_empty() {
        pair(
            ui,
            l.t("Gebäudeprojektion", "Proiezione dell’edificio"),
            num(l, s.cell("J40"), 4, "m²"),
        );
        pair(
            ui,
            "ProCasaClima 1.3.7 · J41",
            num(l, s.program_kw(), 3, "kWp"),
        );
        pair(ui, "ProCasaClima 1.3.7 · G45", s.status());
        if let Some(notice) = s.program_note(l) {
            note(ui, &notice, true);
        }
        d.offer_extension(ui, l, s);
        for a in &s.limits {
            let label = if a.joint {
                format!(
                    "{}   ·   {} W/m²   +   50 W/m²",
                    a.label(),
                    l.num(a.density, 0)
                )
            } else {
                format!("{}   ·   {} W/m²", a.label(), l.num(a.density, 0))
            };
            ui.add_space(6.);
            ui.horizontal_wrapped(|ui| {
                ui.strong(&label);
                let color = match a.outcome {
                    Outcome::Failed => RED,
                    Outcome::Met => crate::ui::style::GREEN,
                    _ => WARN,
                };
                ui.colored_label(color, a.outcome.label(l));
                if a.gap.is_some_and(|x| x > 0.) {
                    ui.label(format!(
                        "{}   {}",
                        l.t("Differenz", "Differenza"),
                        num(l, a.gap, 6, "kWp")
                    ));
                }
            });
            if s.parking.is_some() {
                pair(
                    ui,
                    l.t("Angesetzte Leistung", "Potenza considerata"),
                    num(l, a.peak, 6, "kWp"),
                );
            }
            pair(
                ui,
                l.t("Mindestleistung", "Potenza minima"),
                num(l, a.required, 6, "kWp"),
            );
        }
        if !s.limits.is_empty() {
            text(ui,l.t("Die Prüfung verwendet die ungerundete Fläche. Ausnahmen und Nachweise unter Anforderungen prüfen.","La verifica usa la superficie senza arrotondamento. Verificare deroghe e documenti in Requisiti."));
        }
    }
    if s.pv {
        heading(ui, l.t("Strom im Jahr", "Elettricità annua"));
        for (title, v) in [
            (l.t("Erzeugung", "Produzione"), s.cell("N63")),
            (l.t("Strombedarf", "Fabbisogno elettrico"), s.cell("O63")),
            (l.t("Eigenverbrauch", "Autoconsumo"), s.cell("I48")),
            (
                l.t("Netzbezug", "Prelievo di rete"),
                s.sum(panel::Month::grid),
            ),
            (l.t("Überschuss", "Eccedenza"), s.cell("P63")),
            (
                l.t("Rechnerischer Rückbezug", "Prelievo a saldo"),
                s.cell("Q63"),
            ),
            (
                l.t("Überschuss nach Rückbezug", "Eccedenza a saldo"),
                s.cell("I49"),
            ),
        ] {
            pair(ui, title, balance(l, v));
        }
        pair(
            ui,
            l.t("Deckung", "Copertura"),
            num(l, s.cell("I46").map(|v| 100. * v), 2, "%"),
        );
        pair(
            ui,
            l.t("Eigenverbrauchsanteil", "Quota autoconsumo"),
            num(l, s.cell("I47").map(|v| 100. * v), 2, "%"),
        );
        pair(
            ui,
            l.t("Spezifischer Ertrag", "Resa specifica"),
            num(l, s.cell("N65"), 2, "kWh/kWp"),
        );
        text(ui,l.t("Für eine Ausnahme den Standortertrag mit PVGIS oder einem zulässigen gleichwertigen Verfahren belegen.","Per una deroga documentare la resa del sito con PVGIS o un metodo equivalente ammesso."));
        heading(
            ui,
            l.t("Eigenverbrauch je Dienst", "Autoconsumo per servizio"),
        );
        service_rows(
            ui,
            l,
            ["R63", "S63", "T63", "U63", "V63"].map(|v| s.cell(v)),
        );
    }
    if s.thermal {
        heading(ui, l.t("Solarwärme im Jahr", "Calore solare annuo"));
        if let Some(q) = s
            .sum(|m| m.allocation.as_ref()?.chiller)
            .filter(|x| *x > 0.)
        {
            pair(
                ui,
                l.t("An die Kältemaschine", "All’assorbitore"),
                balance(l, Some(q)),
            );
            pair(
                ui,
                l.t(
                    "Solarwärme insgesamt genutzt",
                    "Calore solare totale utilizzato",
                ),
                balance(l, s.sum(kh::solar::Month::thermal_used)),
            );
        }
        pair(
            ui,
            l.t("Verfügbar", "Disponibile"),
            balance(l, s.sum(|m| m.potential)),
        );
        pair(
            ui,
            l.t("Warmwasser", "ACS"),
            num(l, s.cell("I20"), 4, "kWh"),
        );
        pair(
            ui,
            l.t("Heizung", "Riscaldamento"),
            num(l, s.cell("I21"), 4, "kWh"),
        );
        pair(
            ui,
            l.t("Warmwasser und Heizung", "ACS e riscaldamento"),
            num(l, s.cell("I22"), 4, "kWh"),
        );
        pair(
            ui,
            l.t(
                "Deckung Warmwasser und Heizung",
                "Copertura ACS e riscaldamento",
            ),
            num(l, s.cell("I18").map(|q| q * 100.), 2, "%"),
        );
        pair(
            ui,
            l.t(
                "Nutzung Warmwasser und Heizung",
                "Utilizzo ACS e riscaldamento",
            ),
            num(l, s.cell("I19").map(|q| q * 100.), 2, "%"),
        );
    }
}
pub(super) fn months(ui: &mut Ui, l: Lang, s: &Balance, index: &mut usize) {
    if !s.pv && !s.thermal {
        text(
            ui,
            l.t("Keine Solaranlage aktiv.", "Nessun impianto solare attivo."),
        );
        return;
    }
    heading(
        ui,
        if s.pv {
            l.t("Erzeugung und Eigenverbrauch", "Produzione e autoconsumo")
        } else {
            l.t("Solarwärme und Nutzung", "Calore solare e utilizzo")
        },
    );
    canvas::months(ui, l, s, index);
    text(ui,l.t("Hell ist der Ertrag, dunkel der genutzte Anteil. Monat im Diagramm wählen.","Chiaro per la produzione, scuro per la parte utilizzata. Selezionare un mese nel grafico."));
    let Some(m) = s.months.get(*index) else {
        return;
    };
    heading(ui, &format!("{}   {:02}", l.t("Monat", "Mese"), m.month));
    if s.pv {
        for (name, q) in [
            (l.t("Erzeugung", "Produzione"), m.generated),
            (l.t("Strombedarf", "Fabbisogno elettrico"), m.demand),
            (l.t("Eigenverbrauch", "Autoconsumo"), m.direct()),
            (l.t("Netzbezug", "Prelievo di rete"), m.grid()),
            (l.t("Überschuss", "Eccedenza"), m.surplus),
            (
                l.t("Rechnerischer Rückbezug", "Prelievo a saldo"),
                m.returned,
            ),
        ] {
            pair(ui, name, balance(l, q));
        }
        text(ui,l.t("Der Rückbezug ist ein rechnerischer Ausgleich über das Jahr. Die Bilanz liefert keine gemessenen Lastspitzen.","Il prelievo a saldo è una compensazione su base annua. Il bilancio non fornisce picchi misurati."));
        heading(
            ui,
            l.t("Eigenverbrauch je Dienst", "Autoconsumo per servizio"),
        );
        service_rows(ui, l, m.services);
    }
    if s.thermal {
        heading(ui, l.t("Solarwärme", "Calore solare"));
        pair(ui, l.t("Verfügbar", "Disponibile"), balance(l, m.potential));
        pair(
            ui,
            l.t("Wärmebedarf", "Fabbisogno termico"),
            balance(l, m.thermal_load()),
        );
        pair(
            ui,
            l.t("Genutzt", "Utilizzato"),
            balance(l, m.thermal_used()),
        );
        if let Some(q) = &m.allocation {
            for (k, v) in [
                (l.t("Warmwasser", "ACS"), q.water),
                (l.t("Heizung", "Riscaldamento"), q.heating),
                (l.t("Für Kühlung", "Per raffrescamento"), q.chiller),
                (l.t("Kälte aus Solarwärme", "Freddo solare"), q.cold),
            ] {
                pair(ui, k, balance(l, v));
            }
        }
    }
}
