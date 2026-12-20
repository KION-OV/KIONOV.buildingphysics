//! Read-only comparison of both ESPORTA files. The XLSM project and its
//! calculation are deliberately outside the scope of this record.
use super::{AMBER, Book, DARK, Lang, PET, Result, SLATE, address};
use crate::klimahaus::static137::exchange::{
    companion::count,
    reexport::{Literal, Report},
    route::Inspection,
};

const EXAMPLES: usize = 100;

fn overview(b: &mut Book, r: &Report, l: Lang) {
    b.page(l.t(
        "Zwei Excel-Exporte vergleichen",
        "Confronto di due esportazioni Excel",
    ));
    b.para(&r.first.project, DARK);
    b.para(&r.summary(l), if r.other() == 0 { PET } else { AMBER });
    let head = [
        l.t("Geprüfte Angaben", "Dati verificati"),
        "XLSX 1",
        "XLSX 2",
    ];
    let cols = [245., 136., 136.];
    let a = &r.first;
    let c = &r.second;
    let missing = l.t("fehlt", "assente");
    let number = |x: Option<f64>, unit: &str| {
        x.map(|n| format!("{} {unit}", n.to_string().replace('.', ",")))
            .unwrap_or_else(|| missing.into())
    };
    let rate = |p: &Inspection| number(p.market_rate.map(|v| v * 100.), "%");
    let public = |p: &Inspection| {
        match p.public_use {
            Some(true) => l.t("Ja", "Sì"),
            Some(false) => l.t("Nein", "No"),
            None => missing,
        }
        .to_owned()
    };
    let errors = |p: &Inspection| {
        if p.errors.is_empty() {
            return l.t("keine", "nessuno").to_owned();
        }
        p.errors
            .iter()
            .map(|(pos, e)| format!("{pos} · {e}"))
            .collect::<Vec<_>>()
            .join(" / ")
    };
    b.y += 6.;
    b.row(&head, &cols, true);
    for (name, left, right) in [
        (
            l.t("Direkt zugeordnete Eingaben", "Dati associati direttamente"),
            count(a.direct),
            count(c.direct),
        ),
        (
            l.t("Davon Kostenfelder", "Di cui campi di costo"),
            count(a.costs),
            count(c.costs),
        ),
        (
            l.t(
                "Aus Typcodes abgeleitete Texte",
                "Testi ricavati dai codici di tipologia",
            ),
            count(a.decoded),
            count(c.decoded),
        ),
        (
            l.t("Marktzins · D22", "Tasso di mercato · D22"),
            rate(a),
            rate(c),
        ),
        (
            l.t("Bebaute Fläche für PV · J40", "Superficie coperta FV · J40"),
            number(a.solar_area, "m²"),
            number(c.solar_area, "m²"),
        ),
        (
            l.t("Öffentliche Nutzung · J6", "Uso pubblico · J6"),
            public(a),
            public(c),
        ),
        (
            l.t("Gespeicherte Fehler", "Errori memorizzati"),
            errors(a),
            errors(c),
        ),
    ] {
        b.wrapped_row(&head, &cols, &[name, &left, &right], 0.);
    }
    b.sub(l.t("Welche Werte ändern sich?", "Quali valori cambiano?"));
    b.para(
        &format!(
            "{}  {}     /     {}  {}",
            l.t("Geänderte Eingaben", "Dati modificati"),
            count(r.direct_changes),
            l.t("davon Kostenfelder", "di cui campi di costo"),
            count(r.cost_changes)
        ),
        if r.direct_changes > 0 { AMBER } else { DARK },
    );
    if r.times > 0 {
        let header = [
            l.t("Geänderte Zeitfelder", "Orari modificati"),
            "XLSX 1",
            "XLSX 2",
        ];
        let cols = [173., 172., 172.];
        b.row(&header, &cols, true);
        for d in r.differences.iter().filter(|d| d.time) {
            b.row(
                &[&d.xlsx, &d.first.clock(l), &d.second.clock(l)],
                &cols,
                false,
            );
        }
        b.y += 5.;
        b.para(l.t("Die Zeitangaben stammen aus dem DB-Block der XLSX. Die ursprünglichen Excel-Zahlen stehen in Unterschiede.csv.",
            "Gli orari provengono dal blocco DB dei file XLSX. I numeri originali di Excel sono in Unterschiede.csv."), SLATE);
    }
    if r.other() > 0 {
        b.para(l.t("Der Anhang zeigt Änderungen außerhalb der Zeitfelder. Die vollständige Liste steht in Unterschiede.csv.",
            "L’appendice mostra le differenze oltre agli orari. L’elenco completo si trova in Unterschiede.csv."), AMBER);
    }
    if a.errors.contains_key("Daten!B402") || c.errors.contains_key("Daten!B402") {
        b.para(l.t("Daten!B402 gehört zum DB-Block. Derselbe Fehler in beiden Dateien zählt als Übereinstimmung. Die Ursache bleibt zu prüfen.",
            "Daten!B402 appartiene al blocco DB. Lo stesso errore in entrambi i file conta come corrispondenza. La causa va verificata."), AMBER);
    }
    b.sub(l.t(
        "Was lässt sich damit prüfen?",
        "Che cosa si può verificare?",
    ));
    b.para(r.scope(l), DARK);
    b.para(l.t("Für den vollständigen Rückimport die Original-XLSM mit dem gespeicherten Import vergleichen. Besonders die Bezeichnungen in P6 und die Texte in C12 und F12 prüfen.",
        "Per verificare la reimportazione confrontare il file XLSM originale con il progetto salvato dopo IMPORTA. Controllare in particolare le descrizioni in P6 e i testi in C12 e F12."), SLATE);
}

fn sheets(b: &mut Book, r: &Report, l: Lang) {
    b.page(l.t("Auswertung je Tabellenblatt", "Risultati per foglio"));
    let head = [
        l.t("Blatt", "Foglio"),
        l.t("Gleich", "Uguali"),
        l.t("Geändert", "Modificate"),
        l.t("Neu", "Aggiunte"),
        l.t("Entfallen", "Rimosse"),
    ];
    let cols = [221., 74., 78., 72., 72.];
    b.row(&head, &cols, true);
    let mut totals = [0usize; 4];
    for (name, sheet) in &r.sheets {
        let fields = [sheet.equal, sheet.changed, sheet.added, sheet.removed];
        for (total, n) in totals.iter_mut().zip(fields) {
            *total += n;
        }
        b.wrapped_row_spacing(
            &head,
            &cols,
            &[
                name,
                &count(fields[0]),
                &count(fields[1]),
                &count(fields[2]),
                &count(fields[3]),
            ],
            0.,
            6.,
        );
    }
    b.row(
        &[
            l.t("Gesamt", "Totale"),
            &count(totals[0]),
            &count(totals[1]),
            &count(totals[2]),
            &count(totals[3]),
        ],
        &cols,
        true,
    );
    b.y += 6.;
    b.para(l.t("Neue Zellen stehen nur in XLSX 2, entfallene nur in XLSX 1. Die Zählung umfasst auch Zeitfelder und Zellen ohne direkte Zuordnung in der XLSM.",
        "Le celle aggiunte sono presenti solo nel secondo file, quelle rimosse solo nel primo. Il conteggio include gli orari e le celle senza corrispondenza diretta nel file XLSM."), SLATE);
    b.sub(l.t("Quelldateien und Prüfsummen", "Origini e impronte dei file"));
    let head = [l.t("Datei", "File"), "SHA-256"];
    let cols = [99., 418.];
    b.row(&head, &cols, true);
    for (label, sha) in [
        ("XLSX 1", &r.first.export_sha256),
        ("XLSX 2", &r.second.export_sha256),
        (l.t("Vorlage", "Modello"), &r.first.template_sha256),
    ] {
        b.wrapped_row(&head, &cols, &[label, sha], 0.);
    }
    b.y += 7.;
    b.para(l.t("Die Nummern entsprechen der Reihenfolge der Auswahl. Eine übereinstimmende Projektbezeichnung belegt noch keine gemeinsame Herkunft.",
        "I numeri indicano l’ordine di selezione. Lo stesso nome di progetto da solo non dimostra l’origine comune dei file."), SLATE);
}

// Keep the printable overview bounded even for near-total rewrites.
// Preserve leading or empty text and visible escapes for control characters.
fn sample(v: &Literal, l: Lang) -> String {
    if v.kind != "text" {
        return v.label(l);
    }
    let text = v.text.chars().take(160).collect::<String>();
    let extra = if text.len() < v.text.len() {
        " …"
    } else {
        ""
    };
    format!("{} · {text:?}{extra}", l.t("Text", "Testo"))
}

fn changed(b: &mut Book, r: &Report, l: Lang) {
    b.page(l.t("Änderungen ohne Zeitfelder", "Differenze esclusi gli orari"));
    b.para(
        &format!(
            "{}  {} / {}",
            l.t("Aufgeführte Zellen", "Celle elencate"),
            count(r.other().min(EXAMPLES)),
            count(r.other())
        ),
        DARK,
    );
    b.para(l.t("Die erste Adresse bezeichnet die XLSX-Zelle. Danach folgt, soweit zugeordnet, die Eingabe in der XLSM. Der Auszug kürzt lange Texte. Exportvergleich.json enthält alle Werte und Datentypen.",
        "Il primo indirizzo identifica la cella XLSX. Segue il dato XLSM se associato. I testi lunghi sono abbreviati. Exportvergleich.json contiene tutti i valori e i tipi di dati."), SLATE);
    let head = [l.t("Feld", "Campo"), "XLSX 1", "XLSX 2"];
    let cols = [187., 165., 165.];
    b.row(&head, &cols, true);
    for d in r.differences.iter().filter(|d| !d.time).take(EXAMPLES) {
        let cell = address(b, &d.xlsx, cols[0]);
        let label = if let Some(target) = &d.xlsm {
            format!("{cell}  /  {}", address(b, target, cols[0]))
        } else {
            format!("{cell}  /  {}", d.category(l))
        };
        b.wrapped_row(
            &head,
            &cols,
            &[&label, &sample(&d.first, l), &sample(&d.second, l)],
            0.,
        );
    }
}

pub(crate) fn render(r: &Report, l: Lang) -> Result<Vec<u8>> {
    let mut b = Book::new(
        l,
        format!("ProCasaClima 1.3.7   /   ESPORTA   /   {}", r.first.project),
    )?;
    overview(&mut b, r, l);
    sheets(&mut b, r, l);
    if r.other() > 0 {
        changed(&mut b, r, l);
    }
    b.finish()
}
