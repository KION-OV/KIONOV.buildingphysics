//! Same checks for a detached XLSM and a saved reference.
use super::*;

pub(super) fn page(ui: &mut Ui, mut r: Rect, l: Lang, f: &kh::structure::Audit) {
    let explain = if f.matches() {
        l.t("Formeln, Listen und Bezüge stimmen mit der Vorlage überein. Eingaben und gespeicherte Werte werden getrennt geprüft.",
        "Formule, elenchi e riferimenti corrispondono al modello. Dati e risultati salvati si verificano separatamente.")
    } else {
        l.t("Die Mappe weicht von der Vorlage ab. Auch gleiche Ergebnisse können aus unterschiedlichen Formeln stammen.",
        "Il file differisce dal modello. Risultati uguali possono derivare da formule diverse.")
    };
    let mut top = sub(ui, r, "kh-137-formula-note");
    note(&mut top, explain, !f.matches());
    r.min.y = top.min_rect().bottom() + 9.;
    let mut rows: Vec<Vec<String>> = vec![];
    let same = l.t("Gleich", "Uguale");
    let different = l.t("Prüfen", "Verificare");
    for (name, g) in [
        (
            l.t("Formelpositionen", "Posizioni con formula"),
            &f.formulas,
        ),
        (l.t("Definierte Namen", "Nomi definiti"), &f.definitions),
        (l.t("Tabellen", "Tabelle"), &f.tables),
        (
            l.t("Listen und Steuerelemente", "Elenchi e controlli"),
            &f.controls,
        ),
    ] {
        rows.push(vec![
            name.into(),
            g.expected.to_string(),
            (g.expected + g.additional)
                .saturating_sub(g.missing)
                .to_string(),
            (if g.expected > 0 && g.differences() == 0 {
                same
            } else {
                different
            })
            .into(),
        ]);
        for (label, n) in [
            (l.t("Geändert", "Modificate"), g.changed),
            (l.t("Fehlend", "Mancanti"), g.missing),
            (l.t("Zusätzlich", "Aggiuntive"), g.additional),
        ] {
            if n != 0 {
                rows.push(vec![
                    format!("  {label}"),
                    String::new(),
                    n.to_string(),
                    different.into(),
                ]);
            }
        }
    }
    for (name, ok) in [
        (l.t("Blattfolge", "Ordine fogli"), f.sheets_equal),
        (l.t("Datumssystem", "Sistema date"), f.date_system_equal),
    ] {
        rows.push(vec![
            name.into(),
            String::new(),
            String::new(),
            (if ok { same } else { different }).into(),
        ]);
    }
    if f.overlaps > 0 {
        rows.push(vec![
            l.t("Überlagerungen", "Sovrapposizioni").into(),
            String::new(),
            f.overlaps.to_string(),
            different.into(),
        ]);
    }
    rows.push(vec![
        l.t("Variable Ausgabezellen", "Celle di uscita variabili")
            .into(),
        f.template_spill.to_string(),
        f.project_spill.to_string(),
        l.t("Je nach Eingabe", "In base ai dati").into(),
    ]);
    if !f.examples.is_empty() {
        rows.push(vec![
            l.t("Erste Fundstellen", "Prime posizioni").into(),
            String::new(),
            String::new(),
            l.t("Bis 8 je Blatt", "Fino a 8 per foglio").into(),
        ]);
    }
    for e in &f.examples {
        rows.push(vec![
            e.cell.clone(),
            String::new(),
            String::new(),
            e.reason.label(l).into(),
        ]);
    }
    table(
        ui,
        r,
        "kh-137-formulas",
        &[
            (l.t("Prüfung", "Verifica"), 0.39),
            (l.t("Vorlage", "Modello"), 0.16),
            ("XLSM", 0.15),
            (l.t("Vergleich", "Confronto"), 0.30),
        ],
        &rows,
        None,
    );
}
