//! An independent calculation keeps project values separate from any
//! selected modelling case and distinguishes spreadsheet errors from zeros.
use super::*;
use crate::klimahaus::static137::{self as kh, workbook::Report};

pub(crate) fn render(r: &Report, l: Lang) -> Result<Vec<u8>> {
    let tag = format!(
        "ProCasaClima {}   /   XLSM   /   {}",
        r.version,
        &r.source_sha256[..12]
    );
    let mut b = Book::new(l, tag)?;
    b.page(l.t("Projektmappe nachgerechnet", "Ricalcolo del progetto"));
    b.para(&r.project, DARK);
    b.para(
        &format!("{}   /   {}", r.place(), r.elevation.summary(l)),
        PET,
    );
    b.para(l.t("KIONOV rechnet mit den Eingaben der XLSM und der lokalen Vorlage. Die Spalte XLSM zeigt die gespeicherten Ergebnisse. Die Projektdatei blieb unverändert.","KIONOV calcola con i dati del file XLSM e il modello locale. La colonna XLSM riporta i risultati memorizzati. Il file di progetto è rimasto invariato."),SLATE);
    let hd = [
        l.t("Jahresbilanz", "Bilancio annuale"),
        l.t("Einheit", "Unità"),
        "KIONOV",
        "XLSM",
        l.t("Vergleich", "Confronto"),
    ];
    let w = [177., 59., 82., 82., 117.];
    b.row(&hd, &w, true);
    for id in [
        "heat",
        "cool",
        "hot_water",
        "primary",
        "nonrenewable",
        "renewable",
        "co2",
        "pv",
        "rating",
        "summer",
    ] {
        let q = r.item(id).context("Kennwert / Indicatore")?;
        b.wrapped_row_spacing(
            &hd,
            &w,
            &[
                &q.label(l),
                q.unit,
                &q.display(false, l),
                &q.display(true, l),
                q.status.label(l),
            ],
            0.,
            8.,
        );
    }
    b.y += 5.;
    b.para(l.t("G16 gibt das Urteil der Vorlage wieder. Die Prüfung nach Anlage 8 und der Nachweis am Gebäude sind separat erforderlich.","G16 riporta il giudizio del modello. Occorrono verifiche separate secondo l’allegato 8 e riscontri sull’edificio."),SLATE);
    if let Some(notice) = r.input_notice(l) {
        b.para(&notice, AMBER);
    }
    b.para(
        &r.structure.summary(l),
        if r.structure.matches() { SLATE } else { AMBER },
    );
    b.space(180.);
    b.sub(l.t(
        "Abgleich der gespeicherten Ergebnisse",
        "Confronto con i risultati salvati",
    ));
    let hd = [
        l.t("Umfang", "Ambito"),
        l.t("Gesamt", "Totale"),
        l.t("Gleich¹", "Uguali¹"),
        l.t("Leer", "Vuoti"),
        l.t("Fehler²", "Errori²"),
        l.t("Prüfen", "Verificare"),
    ];
    let w = [178., 67., 75., 56., 63., 78.];
    b.row(&hd, &w, true);
    let t = &r.cells.total;
    let blanks = r
        .readings
        .iter()
        .filter(|v| v.status == kh::workbook::Status::Blank)
        .count();
    let errors = r
        .readings
        .iter()
        .filter(|v| v.status == kh::workbook::Status::SameError)
        .count();
    for (label, a, u, v, e, d) in [
        (
            l.t("Kennwerte inkl. Monate", "Valori e dati mensili"),
            r.readings.len(),
            r.equal(),
            blanks,
            errors,
            r.differences(),
        ),
        (
            l.t("Formelzellen", "Celle con formule"),
            t.evaluated + t.additional_formula,
            t.values(),
            t.blank,
            t.same_errors,
            t.differences(),
        ),
    ] {
        b.wrapped_row(
            &hd,
            &w,
            &[
                label,
                &a.to_string(),
                &u.to_string(),
                &v.to_string(),
                &e.to_string(),
                &d.to_string(),
            ],
            0.,
        );
    }
    b.y += 4.;
    b.para(l.t("¹ Einschließlich Werten in Toleranz. ² Derselbe Excel-Fehler auf beiden Seiten liefert keinen nutzbaren Wert. Unter Prüfen stehen auch fehlende Ergebnisse und Formeln.","¹ Include valori entro la tolleranza. ² Lo stesso errore Excel su entrambi i lati non produce un risultato utilizzabile. Verificare anche risultati e formule mancanti."),SLATE);
    b.para(l.t("Eigenständige Softwareprüfung ohne Zuordnung zu einem Gebäudemodell. Kein Zertifikat und keine Einreichfreigabe.","Verifica del software senza associazione a un modello dell’edificio. Non costituisce certificato o approvazione della pratica."),AMBER);

    b.page(l.t("Monatsbilanz und Eingaben", "Bilancio mensile e dati"));
    b.para(l.t("Lokal berechnete Monatswerte in kWh. Die Referenzspalten betreffen das Referenzgebäude.","Valori mensili calcolati in locale in kWh. Le colonne di riferimento riguardano l’edificio di riferimento."),SLATE);
    let hd = [
        l.t("Monat", "Mese"),
        l.t("Heizen", "Riscald."),
        l.t("Kühlen", "Raffr."),
        l.t("Heiz. Ref.", "Risc. rif."),
        l.t("Kühl. Ref.", "Raffr. rif."),
        l.t("Warmwasser", "ACS"),
        l.t("PV", "FV"),
    ];
    let widths = [53., 76., 76., 76., 76., 85., 75.];
    b.row(&hd, &widths, true);
    for month in 1..=12 {
        let mut row = vec![format!("{month:02}")];
        for id in [
            "heating",
            "cooling",
            "heating_ref",
            "cooling_ref",
            "hot_water",
            "pv",
        ] {
            row.push(
                r.item(&format!("{id}-{month}"))
                    .context("Monat / Mese")?
                    .display(false, l),
            );
        }
        let cells = row.iter().map(String::as_str).collect::<Vec<_>>();
        b.wrapped_row_spacing(&hd, &widths, &cells, 0., 6.);
    }
    b.y += 5.;
    b.space(138.);
    b.sub(l.t("Prüfung der Eingaben", "Verifica dei dati"));
    let hd = [
        l.t("Eingaben der Projektmappe", "Dati del progetto"),
        l.t("Felder", "Campi"),
    ];
    let w = [396., 121.];
    b.row(&hd, &w, true);
    for (label, n) in [
        (
            l.t(
                "Zugelassene Eingabefelder der Vorlage",
                "Campi ammessi dal modello",
            ),
            r.inputs.allowed,
        ),
        (
            l.t("In der Projektdatei belegt", "Compilati nel progetto"),
            r.inputs.populated,
        ),
        (
            l.t(
                "Geändert gegenüber der leeren Vorlage",
                "Diversi dal modello vuoto",
            ),
            r.inputs.different_from_template,
        ),
        (
            l.t(
                "Davon geleerte Vorbelegungen",
                "Di cui valori predefiniti cancellati",
            ),
            r.inputs.cleared_defaults,
        ),
        (
            l.t(
                "Eingabefelder mit Fehlerwerten",
                "Campi con valori di errore",
            ),
            r.inputs.errors.len(),
        ),
    ] {
        b.wrapped_row_spacing(&hd, &w, &[label, &n.to_string()], 0., 6.);
    }
    b.y += 6.;
    if !r.inputs.errors.is_empty() {
        b.para(l.t("Fehler in Eingabefeldern wurden unverändert verrechnet. Die betroffenen Zellen sind in Nachrechnung.json aufgeführt.","Il calcolo conserva gli errori nei dati. Le celle interessate sono elencate in Nachrechnung.json."),AMBER);
    }
    if r.inputs.cleared_defaults > 0 {
        b.para(l.t("Geleerte Vorgaben sind in der Rechnung leer geblieben. Die Zelladressen stehen in Nachrechnung.json.","I valori predefiniti cancellati restano vuoti nel calcolo. Gli indirizzi sono disponibili in Nachrechnung.json."),SLATE);
    }
    if r.seasonal_sum_ok && r.primary_sum_ok {
        b.para(l.t("Heiz- und Kühlperioden ergeben die jeweiligen Jahressummen. Die Primärenergie entspricht der Summe beider Anteile.","I totali delle stagioni di riscaldamento e raffrescamento concordano con i valori annui. Le due quote sommate corrispondono all’energia primaria."),PET);
    }
    for id in &r.issues {
        b.para(&kh::issue(l, id), AMBER);
    }
    b.space(137.);
    b.sub(l.t("Geprüfte Dateien", "File verificati"));
    let hd = [l.t("Datei", "File"), "SHA-256"];
    let w = [117., 400.];
    b.row(&hd, &w, true);
    for (label, hash) in [
        (l.t("Vorlage", "Modello"), &r.template_sha256),
        ("XLSM", &r.source_sha256),
    ] {
        b.wrapped_row(&hd, &w, &[label, hash], 0.);
    }

    for (monthly, title) in [
        (
            false,
            l.t("Kennwerte im Vergleich", "Confronto degli indicatori"),
        ),
        (
            true,
            l.t("Monatswerte im Vergleich", "Confronto dei valori mensili"),
        ),
    ] {
        b.page(title);
        b.para(l.t("Anzeige gerundet. Für den Vergleich zählen die ungerundeten Werte in Kennwerte.csv. Die Blattübersicht steht in Zellvergleich.csv.","Valori arrotondati per la stampa. Il confronto usa i valori non arrotondati di Kennwerte.csv. Il riepilogo dei fogli è in Zellvergleich.csv."),SLATE);
        let hd = [
            l.t("Kennwert", "Indicatore"),
            l.t("Quelle", "Origine"),
            "KIONOV",
            "XLSM",
            l.t("Vergleich", "Confronto"),
        ];
        let w = [146., 136., 68., 68., 99.];
        b.row(&hd, &w, true);
        for q in r.readings.iter().filter(|v| v.month.is_some() == monthly) {
            let mut label = q.label(l);
            if !q.unit.is_empty() {
                label.push_str(&format!("  [{}]", q.unit));
            }
            b.wrapped_row_spacing(
                &hd,
                &w,
                &[
                    &label,
                    &q.cell,
                    &q.display(false, l),
                    &q.display(true, l),
                    q.status.label(l),
                ],
                0.,
                6.,
            );
        }
    }
    if !r.structure.matches() {
        b.page(l.t(
            "Formeln und Bezüge prüfen",
            "Verificare formule e riferimenti",
        ));
        b.para(&r.structure.summary(l), AMBER);
        b.para(l.t("Vergleich der Formeln und ihrer Bezüge mit der lokalen Vorlage. Bis zu acht betroffene Adressen je Blatt. Auch gleichwertige Umformungen können auffallen.","Confronto delle formule e dei riferimenti con il modello locale. Fino a otto indirizzi per foglio. Anche riscritture equivalenti possono comparire."),SLATE);
        let h = [l.t("Zelle", "Cella"), l.t("Feststellung", "Esito")];
        let w = [292., 225.];
        b.row(&h, &w, true);
        for x in &r.structure.examples {
            b.wrapped_row(&h, &w, &[&x.cell, x.reason.label(l)], 0.);
        }
    }
    b.finish()
}
