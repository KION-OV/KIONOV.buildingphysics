//! Two file sets, no implicit link to a study or to an official certificate.
use super::{AMBER, Book, DARK, Lang, PET, Result, SLATE, address};
use crate::klimahaus::static137::{
    VERSION,
    exchange::imported::variants::{Comparison, Effect, priority, reading},
};

fn overview(b: &mut Book, c: &Comparison, l: Lang) {
    b.page(c.title(l));
    b.para(c.headline(l), if c.caution() { AMBER } else { PET });
    b.para(c.next_step(l), DARK);
    if let Some(changes) = &c.returns {
        b.para(&changes.summary(l), DARK);
    }
    for (tag, s) in c.sides() {
        b.para(
            &format!(
                "{tag}   ·   {}   /   {} {}",
                s.report.project,
                l.t("Export", "Esportazione"),
                s.report.layout.label(l)
            ),
            SLATE,
        );
    }
    let head = [
        l.t("Gesamtkosten", "Costi globali"),
        l.t("Original", "Originale"),
        l.t("Import", "Importazione"),
        l.t("Änderung", "Variazione"),
    ];
    let w = [113., 135., 135., 134.];
    b.row(&head, &w, true);
    for values in c.cost_rows(l) {
        b.wrapped_row(&head, &w, &values.each_ref().map(String::as_str), 0.);
    }
    b.y += 5.;
    b.para(l.t("Gespeicherte Gesamtkosten aus R45, lokal nachgerechnet. Die Differenzen sind erst nach der Subtraktion auf Cent gerundet. Ein Strich bedeutet, dass der Betrag nicht belegt ist.",
        "Costi globali salvati in R45 e ricalcolati in locale. Differenze arrotondate al centesimo dopo la sottrazione. Il trattino indica un importo non verificato."),SLATE);
    if matches!(c.cost, Effect::Variants(_)) {
        b.para(l.t("B − A zeigt die Differenz zwischen den gewählten Dateien. Die Zuordnung zu den Varianten erfolgt bei der Dateiauswahl.",
            "B − A indica la differenza tra i file selezionati. Le varianti sono assegnate al momento della selezione dei file."),SLATE);
    }
    if !c.complete_basis() {
        b.para(l.t("Zeitraum, Zinssätze oder Preise fehlen oder weichen ab. Die Beträge zeigen nur die Auswirkung der Übertragung.",
            "Periodo, tassi o prezzi assenti o diversi. Gli importi mostrano solo gli effetti del trasferimento."),AMBER);
    }
    for (tag, s) in c.sides() {
        b.sub(&format!(
            "{tag}   ·   {}",
            l.t("Original und Import", "Originale e importazione")
        ));
        b.para(&s.counts(l), DARK);
    }
    for (heading, notes) in c.notices(l) {
        b.sub(heading);
        for item in notes {
            b.para(&item, AMBER);
        }
    }
    b.para(l.t("Die XLSX bestimmt das Exportformat. Wie das importierte Projekt erzeugt wurde, ist daraus allein nicht ableitbar. Alle Dateien wurden nur gelesen.",
        "Il file XLSX identifica il formato di esportazione. Da solo non documenta come sia stato creato il progetto importato. Tutti i file sono stati letti senza modifiche."), SLATE);
}

fn differences(b: &mut Book, c: &Comparison, l: Lang) {
    if !c
        .sides()
        .iter()
        .any(|(_, s)| s.audit().results.iter().any(|r| r.attention()))
    {
        return;
    }
    b.page(l.t(
        "Kennwerte im Rückimport",
        "Risultati dopo la reimportazione",
    ));
    b.para(l.t("Lokal nachgerechnete Kennwerte mit Änderungen, Leer- oder Fehlerwerten und offenen Excel-Abgleichen. Die gespeicherten Werte stehen in Rueckimporte.csv.",
        "Risultati locali diversi, vuoti, con errori o con verifiche Excel aperte. I valori salvati si trovano in Rueckimporte.csv."),SLATE);
    let head = [
        l.t("Kennwert", "Indicatore"),
        l.t("Original", "Originale"),
        l.t("Import", "Importazione"),
        l.t("Einheit", "Unità"),
        "XLSM",
    ];
    let w = [147., 92., 92., 57., 129.];
    b.row(&head, &w, true);
    for (tag, s) in c.sides() {
        let mut rows: Vec<_> = s.audit().results.iter().filter(|r| r.attention()).collect();
        rows.sort_by_key(|r| priority(r));
        for row in rows {
            let (o, i) = reading(row, l);
            let name = format!("{tag} · {}", row.label(l));
            let addr = address(b, &row.xlsm, w[4]);
            b.wrapped_row_spacing(&head, &w, &[&name, &o, &i, row.unit, &addr], 0., 6.);
        }
    }
}

fn basis(b: &mut Book, c: &Comparison, l: Lang) {
    b.page(l.t(
        "Grundlagen der Kostenrechnung",
        "Ipotesi per il calcolo dei costi",
    ));
    b.para(l.t("Direkte Eingaben aus Daten-Dati. Ein Strich kennzeichnet eine fehlende oder ungültige Angabe. Eine eingegebene Null wird als 0 dargestellt.",
        "Dati espliciti del foglio Daten-Dati. Un trattino indica un dato assente o non valido. Uno zero inserito compare come 0."),SLATE);
    let head = [
        l.t("Kostenansatz", "Ipotesi"),
        l.t("A Original", "A Originale"),
        l.t("A Import", "A Import"),
        l.t("B Original", "B Originale"),
        l.t("B Import", "B Import"),
    ];
    let w = [213., 76., 76., 76., 76.];
    b.row(&head, &w, true);
    for line in c.basis.rows(l) {
        b.wrapped_row_spacing(&head, &w, &line.each_ref().map(String::as_str), 0., 6.);
    }
    b.y += 7.;
    for (title, ok) in [
        (
            l.t("A und B im Original gleich", "A e B uguali negli originali"),
            c.basis.original_same(),
        ),
        (
            l.t(
                "A und B im Import gleich",
                "A e B uguali nelle importazioni",
            ),
            c.basis.imported_same(),
        ),
        (
            l.t(
                "Alle Ansätze je Datei erhalten",
                "Tutte le ipotesi conservate per ciascun file",
            ),
            c.basis.retained(),
        ),
    ] {
        b.para(
            &format!(
                "{title}   ·   {}",
                if ok {
                    l.t("Ja", "Sì")
                } else {
                    l.t("Nein oder unvollständig", "No o dati incompleti")
                }
            ),
            if ok { DARK } else { AMBER },
        );
    }
}

fn trial(b: &mut Book, c: &Comparison, l: Lang) {
    if !c.has_trial() {
        return;
    }
    b.page(l.t("Lokale Probe", "Prova locale"));
    b.para(Comparison::trial_intro(l), SLATE);
    let head = Comparison::trial_head(l);
    let widths = [242., 78., 72., 125.];
    for (tag, side) in c.sides() {
        b.sub(&format!("{tag}   ·   {}", side.report.project));
        b.row(&head, &widths, true);
        for line in side.trial_rows(l) {
            b.wrapped_row_spacing(&head, &widths, &line.each_ref().map(String::as_str), 0., 6.);
        }
        b.y += 6.;
        b.para(&side.trial_note(l), DARK);
    }
    b.para(l.t("Die Einzelberichte nennen die Quellen. Die lokale Probe ändert weder die gespeicherten Kosten noch das Ergebnis der Importprüfung.",
        "Le relazioni individuali riportano le fonti. La prova locale lascia invariati i costi salvati e l’esito della verifica dell’importazione."), SLATE);
}

fn sources(b: &mut Book, c: &Comparison, l: Lang) {
    b.page(l.t("Quellen und Prüfsummen", "Fonti e impronte dei file"));
    b.para(l.t("SHA-256 der gelesenen Dateien. Zur Einzelprüfung die Berichte in den Ordnern A und B verwenden. Änderungen in einer Prüfkopie sind hier nicht eingerechnet.",
        "SHA-256 dei file letti. Per i dettagli consultare le relazioni nelle cartelle A e B. Eventuali modifiche in una copia di verifica non sono incluse."),SLATE);
    b.sub(l.t("Vorlage ProCasaClima", "Modello ProCasaClima"));
    b.para(&c.a.report.template_sha256, DARK);
    for (tag, s) in c.sides() {
        b.sub(tag);
        b.para(&s.report.project, DARK);
        for (role, pin) in [
            (
                l.t("Original · XLSM", "Originale · XLSM"),
                &s.audit().original_sha256,
            ),
            (
                l.t("Export · XLSX", "Esportazione · XLSX"),
                &s.report.export_sha256,
            ),
            (
                l.t("Import · XLSM", "Importazione · XLSM"),
                &s.report.import_sha256,
            ),
        ] {
            b.para(role, SLATE);
            b.para(pin, DARK);
        }
    }
}

pub(crate) fn render(c: &Comparison, l: Lang) -> Result<Vec<u8>> {
    let mut b = Book::new(
        l,
        format!(
            "ProCasaClima {VERSION}   /   {}",
            l.t("Dateivergleich", "Confronto file")
        ),
    )?;
    overview(&mut b, c, l);
    differences(&mut b, c, l);
    basis(&mut b, c, l);
    trial(&mut b, c, l);
    sources(&mut b, c, l);
    b.finish()
}
