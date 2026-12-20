//! Source, model quantities, worksheet totals and comparison with the
//! separately documented quantity. Nothing here confirms admissibility.
use super::*;
use kh::review::timber::wood::State;
use kh::review::timber::wood::{PRODUCT, Proposal};
pub(super) fn append(b: &mut Book, proposal: Option<&Proposal>, l: Lang) {
    let Some(q) = proposal else { return };
    b.page(l.t(
        "Holzmengen aus dem Gebäudemodell",
        "Quantità di legno dal modello",
    ));
    b.sub(&format!("{}   /   {}", PRODUCT, q.status.label(l)));
    b.para(
        &format!(
            "{}   {}    /    {}   {}    /    {}   {}",
            l.t("Angesetzt", "Inclusi"),
            q.selected,
            l.t("Ausgenommen", "Esclusi"),
            q.omitted,
            l.t("Offen", "Aperti"),
            q.open
        ),
        SLATE,
    );
    b.para(
        &format!(
            "E11    {}   {} m²    /    {}",
            if q.area_from_model {
                l.t("Modellfläche", "Superficie del modello")
            } else {
                l.t("Eingegebene Fläche", "Superficie inserita")
            },
            q.area_m2.map(|x| l.num(x, 4)).unwrap_or_else(|| "–".into()),
            if q.confirmed_area {
                l.t("Flächen abgeglichen", "Superfici verificate")
            } else {
                l.t(
                    "Bezugsfläche prüfen",
                    "Verificare la superficie di riferimento",
                )
            }
        ),
        if q.confirmed_area { SLATE } else { AMBER },
    );
    if let Some(t) = &q.totals {
        b.para(
            &format!(
                "I48   {} kg/m²     /     I41   {} t CO₂     /     I45   {} t CO₂/m²",
                l.num(t.kg_m2, 3),
                l.num(t.co2_t, 4),
                l.num(t.co2_t_m2, 6)
            ),
            SLATE,
        );
        b.para(l.t("Die Modellmasse folgt der eigenen Materialdichte. Für I48 verwendet die lokale Rechnung die eingebaute Masse aus Spalte G. Spalte H enthält die Trockenmasse.",
            "La massa del modello deriva dalla densità del materiale. Per I48 il calcolo locale usa la massa in opera della colonna G. La colonna H riporta la massa secca."),SLATE);
        let head = [
            l.t("Zeile", "Riga"),
            l.t("Material", "Materiale"),
            "m³",
            l.t("Modell kg", "Modello kg"),
            "G   kg",
            "H   kg",
            "I   kg CO₂",
        ];
        let widths = [34., 153., 57., 69., 66., 65., 74.];
        b.space(56.);
        b.row(&head, &widths, true);
        for m in &t.materials {
            b.wrapped_row(
                &head,
                &widths,
                &[
                    &m.row.to_string(),
                    m.label.label(l),
                    &l.num(m.volume_m3, 4),
                    &l.num(m.model_kg, 2),
                    &l.num(m.kg, 2),
                    &l.num(m.dry_kg, 2),
                    &l.num(m.co2_kg, 2),
                ],
                0.,
            );
        }
        b.wrapped_row(
            &head,
            &widths,
            &[
                "",
                l.t("Summe", "Totale"),
                &l.num(t.materials.iter().map(|m| m.volume_m3).sum(), 4),
                &l.num(t.model_kg, 2),
                &l.num(t.kg, 2),
                &l.num(t.dry_kg, 2),
                &l.num(t.co2_t * 1000., 2),
            ],
            0.,
        );
        if q.entered_kg.is_some() {
            b.para(
                &format!(
                    "{}   {} kg    /    {}   {} kg",
                    l.t("Masse laut Nachweis", "Massa documentata"),
                    number(l, q.entered_kg),
                    l.t("Nachweis − Modellrechnung G", "Documento − calcolo G"),
                    number(l, q.delta_kg)
                ),
                SLATE,
            );
        } else {
            b.para(
                l.t(
                    "Für den Vergleich ist noch keine belegte Masse eingetragen.",
                    "Manca ancora una massa documentata per il confronto.",
                ),
                AMBER,
            );
        }
        b.para(l.t("CO2-Tool-Input-B4.tsv enthält die zugeordneten Positionen für Input B bis H. In einer leeren Arbeitskopie derselben Sprache ab B4 einfügen. Bezugsfläche in E11 gesondert eintragen und die berechneten Werte prüfen.",
            "CO2-Tool-Input-B4.tsv contiene le posizioni per Input da B a H. Incollare da B4 in una copia vuota nella stessa lingua. Inserire a parte la superficie in E11 e controllare i risultati."),SLATE);
        b.para(&format!("SHA-256    {}", t.source), SLATE);
    }
    let pending = q
        .entries
        .iter()
        .filter(|v| matches!(v.state, State::Open | State::Incomplete | State::Stale))
        .collect::<Vec<_>>();
    if !pending.is_empty() {
        b.space(84.);
        b.sub(&format!(
            "{}   {} / {}",
            l.t("Offene Schichten", "Strati da verificare"),
            pending.len().min(8),
            pending.len()
        ));
        let head = [
            l.t("Aufbau", "Struttura"),
            l.t("Geschoss", "Piano"),
            l.t("Schicht", "Strato"),
            l.t("Material", "Materiale"),
            "m³",
            l.t("Stand", "Stato"),
        ];
        let widths = [70., 62., 56., 175., 72., 83.];
        b.row(&head, &widths, true);
        for item in pending.iter().take(8) {
            let t = &item.line;
            let name = t
                .name
                .split_once(" / ")
                .map(|(de, it)| l.t(de, it))
                .unwrap_or(&t.name);
            b.wrapped_row(
                &head,
                &widths,
                &[
                    &t.product,
                    &t.floor.to_string(),
                    &format!("{}.{}", t.layer, t.path),
                    name,
                    &l.num(t.volume_m3(), 5),
                    item.state.label(l),
                ],
                0.,
            );
        }
    }
    b.para(l.t("Positionen und offene Zuordnungen in CO2-Tool-Positionen.csv. Die Modellrechnung belegt weder die anrechenbare Holzmasse noch Herkunft und Zertifizierung. Das ausgefüllte Werkzeug und die Belege gesondert beifügen.",
       "Posizioni e associazioni da verificare in CO2-Tool-Positionen.csv. Il calcolo del modello non attesta la massa ammissibile, la provenienza o la certificazione. Allegare separatamente lo strumento compilato e i documenti."),AMBER);
}
