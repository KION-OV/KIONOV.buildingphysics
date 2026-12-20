//! The model provides the thermal gross areas. The planner identifies the
//! above-ground floors and decides if that projection is a usable reference.
use super::*;
use review::timber::{Kind, summary};

pub(super) fn draw(ui: &mut Ui, l: Lang, a: &mut review::Audit, run: &Run, confirmed: bool) {
    let floors = &run.plan.wood_levels;
    heading(ui, l.t("Holzbau · Geschosse", "Legno · piani"));
    if floors.is_empty() {
        note(ui,l.t("Für die Geschossflächen wird die Modellhülle benötigt. Die Bezugsfläche unter Messwerte prüfen.","Le superfici dei piani richiedono l’involucro del modello. Verificare la superficie di riferimento in Misure."),true);
        return;
    }
    text(ui,l.t("Die Grundrisse zeigen alle Geschosse. Für Anlage 11 zählen nur die oberirdischen Flächen. Lage je Geschoss festlegen.","Le piante mostrano tutti i piani. Per l’allegato 11 contano solo le superfici fuori terra. Indicare la posizione di ogni piano."));
    for f in floors {
        let selected = f.current(a);
        let mut choice = selected;
        let key = format!(
            "{} {}   ·   {} m²",
            l.t("Geschoss", "Piano"),
            f.floor,
            l.num(f.area_m2, 2)
        );
        let stale = choice.is_none() && a.wood_levels.contains_key(&f.floor);
        let mut clear = false;
        ui.push_id(("wood-level", f.floor), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(&key);
                for k in [Some(Kind::Above), Some(Kind::Underground), None] {
                    let label = k.map_or(l.t("Offen", "Aperto"), |k| k.label(l));
                    if ui.selectable_label(choice == k && !stale, label).clicked() {
                        choice = k;
                        clear = k.is_none();
                    }
                }
            });
            if stale {
                note(
                    ui,
                    l.t(
                        "Geometrie geändert. Dieses Geschoss neu zuordnen.",
                        "Geometria modificata. Classificare di nuovo il piano.",
                    ),
                    true,
                );
            }
        });
        if choice != selected || clear {
            if let Some(k) = choice {
                a.wood_levels.insert(f.floor, f.choice(k));
            } else {
                a.wood_levels.remove(&f.floor);
            }
        }
    }
    let report = summary(floors, a, confirmed);
    if !report.unknown.is_empty() {
        let ids = report
            .unknown
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        note(
            ui,
            &format!(
                "{} · {ids}",
                l.t(
                    "Geschosse nicht mehr im Modell",
                    "Piani non più nel modello"
                )
            ),
            true,
        );
        if row(
            ui,
            "timber-remove",
            "minus",
            l.t(
                "Verwaiste Zuordnungen entfernen",
                "Rimuovi associazioni obsolete",
            ),
        ) {
            for id in &report.unknown {
                a.wood_levels.remove(id);
            }
        }
    }
    let area = |v: Option<f64>| {
        v.map(|v| format!("{} m²", l.num(v, 2)))
            .unwrap_or_else(|| "–".into())
    };
    pair(
        ui,
        l.t("Oberirdisch im Modell", "Fuori terra nel modello"),
        area(report.above_m2),
    );
    pair(
        ui,
        l.t("Bezugsfläche für den Bonus", "Superficie per il bonus"),
        area(report.entered_m2),
    );
    if let Some(delta) = report.difference_m2 {
        pair(
            ui,
            l.t("Eingabe − Modell", "Dato − modello"),
            area(Some(delta)),
        );
    }
    if report.open > 0 {
        text(
            ui,
            &format!(
                "{} · {}",
                l.t("Zuordnung offen", "Associazioni da completare"),
                report.open
            ),
        );
    } else if report.above_m2.is_none() {
        note(
            ui,
            l.t(
                "Kein oberirdisches Geschoss ausgewählt.",
                "Nessun piano fuori terra selezionato.",
            ),
            true,
        );
    } else if !report.comparable() {
        note(ui,l.t("Außenmaße und Abzüge prüfen. Die energetische Fläche kann von der Bruttogeschossfläche laut Einreichplan abweichen.","Verificare misure esterne e detrazioni. La superficie energetica può differire dalla superficie lorda del progetto definitivo."),true);
    } else if let Some(value) = report.above_m2
        && report.difference_m2.is_none_or(|v| v.abs() > 0.005 + 1e-9)
    {
        text(
            ui,
            l.t(
                "Nur übernehmen, wenn die Flächen mit dem Einreichplan übereinstimmen.",
                "Applicare solo se le superfici corrispondono al progetto definitivo.",
            ),
        );
        if row(
            ui,
            "wood-area-use",
            "Check",
            l.t(
                "Modellfläche als Bezugsfläche einsetzen",
                "Usa la superficie del modello come riferimento",
            ),
        ) {
            a.measures.insert("wood_area".into(), value);
        }
    }
    text(ui,l.t("Holzmenge und Herkunft unter Messwerte ergänzen. Das CO₂-Tool Wood und die Bauteilnachweise gesondert beilegen.","Integrare massa e provenienza del legno in Misure. Allegare il CO₂-Tool Wood e i documenti degli elementi costruttivi."));
}
