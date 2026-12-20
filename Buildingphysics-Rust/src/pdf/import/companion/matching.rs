//! Summarize the two independent calculations and retain the exact values
//! of different results. Always distinguish direct readings from controls.
use super::{AMBER, Book, DARK, Lang, PET, Result, SLATE, address};
use crate::klimahaus::static137::exchange::companion::{
    count,
    matching::{Review, State},
};

fn shorten(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    } else {
        s.to_owned()
    }
}
pub(crate) fn render(r: &Review, l: Lang) -> Result<Vec<u8>> {
    let mut b = Book::new(
        l,
        format!(
            "ProCasaClima {}   /   {}   /   {}",
            r.version,
            r.layout.label(l),
            &r.binding.export_sha256[..12]
        ),
    )?;
    b.page(l.t(
        "Studie und XLSX mit Begleitdatei",
        "Studio e XLSX con file integrativo",
    ));
    b.para(
        &format!("{}   /   {}   /   {}", r.study_name, r.variant, r.project),
        DARK,
    );
    b.para(r.status(l), if r.warning() { AMBER } else { PET });
    let hd = [
        l.t("Bereich", "Ambito"),
        l.t("Verglichen", "Confrontati"),
        l.t("Abweichend", "Diversi"),
        l.t("Nur mit Toleranz gleich", "Uguali solo entro la tolleranza"),
    ];
    let w = [136., 103., 111., 167.];
    b.row(&hd, &w, true);
    for (name, n, d, rounded) in r.lines(l) {
        b.wrapped_row_spacing(
            &hd,
            &w,
            &[name, &count(n), &count(d), &count(rounded)],
            0.,
            6.,
        );
    }
    b.para(&r.coverage(l), SLATE);
    if let Some(notice) = r.elevation_notice(l) {
        for line in notice.lines() {
            b.para(line, AMBER);
        }
    }
    for line in r.notices().lines() {
        b.para(line, AMBER);
    }
    b.para(l.t("Absolute Toleranz für Eingaben und Kennwerte 1e−8, für die Formelprüfung 1e−7. Bei großen Zahlen gilt der größere Wert aus absoluter und relativer Toleranz (1e−10).",
    "Tolleranza assoluta per dati e risultati 1e−8, per le formule 1e−7. Si usa il maggiore tra il limite assoluto e quello relativo (1e−10)."),SLATE);
    for trial in &r.controls {
        b.para(&trial.summary(l), SLATE);
    }
    b.para(r.scope(l), SLATE);
    if r.inputs.different > 0 {
        b.space(84.);
        b.sub(if r.inputs.different > 3 {
            l.t("Erste drei abweichende Eingaben", "Primi tre dati diversi")
        } else {
            l.t("Abweichende Eingaben", "Dati diversi")
        });
        let hd = [
            l.t("Zelle im Projekt", "Cella del progetto"),
            l.t("Quelle", "Origine"),
            "XLSX",
            l.t("Studie", "Studio"),
            l.t("XLSX ergänzt", "XLSX integrato"),
        ];
        let w = [167., 85., 85., 90., 90.];
        b.row(&hd, &w, true);
        for row in r
            .fields
            .iter()
            .filter(|v| v.state == State::Different)
            .take(3)
        {
            let [a, c] = row.values(l);
            let name = address(&b, &row.xlsm, w[0]);
            let source = row
                .paired_origin
                .map(|o| o.label(l))
                .unwrap_or(l.t("Vorlage", "Modello"));
            let from = address(&b, row.xlsx.as_deref().unwrap_or("–"), w[2]);
            b.wrapped_row_spacing(
                &hd,
                &w,
                &[&name, source, &from, &shorten(&a, 64), &shorten(&c, 64)],
                0.,
                6.,
            );
        }
    }
    b.para(l.t("Eingaben.csv und Kennwerte.csv zeigen alle verglichenen Werte. Zellvergleich.csv zählt je Blatt, Zellabweichungen.csv enthält Beispiele. Die Differenz ist der ergänzte XLSX-Wert abzüglich des Studienwerts.",
        "Eingaben.csv e Kennwerte.csv riportano i valori confrontati. Zellvergleich.csv indica i totali per foglio, Zellabweichungen.csv riporta esempi. La differenza è il valore XLSX integrato meno il valore dello studio."),SLATE);
    b.space(178.);
    b.sub(l.t("Prüfsummen und Herkunft", "Impronte e provenienza"));
    let hd = [l.t("Datei", "File"), "SHA-256"];
    let w = [110., 407.];
    b.row(&hd, &w, true);
    for (name, pin) in [
        (l.t("Studie", "Studio"), &r.study_sha256),
        ("XLSX", &r.binding.export_sha256),
        (
            l.t("Original laut JSON", "Originale da JSON"),
            &r.binding.original_sha256,
        ),
        ("Begleitdatei.json", &r.binding.companion_sha256),
        (l.t("Vorlage", "Modello"), &r.binding.template_sha256),
    ] {
        b.wrapped_row(&hd, &w, &[name, pin], 0.);
    }
    b.para(l.t("Die Prüfsumme des Originals stammt aus der Begleitdatei. Für diesen Vergleich wird das Original nicht geöffnet.",
        "L’impronta dell’originale proviene dal file integrativo. Il confronto non apre il file originale."),SLATE);
    if r.metrics.different > 0 {
        b.page(l.t("Abweichende Kennwerte", "Risultati diversi"));
        b.para(
            &format!("{}   /   {}   /   {}", r.study_name, r.variant, r.project),
            DARK,
        );
        let control = r.height_control();
        if control.is_some() {
            b.para(l.t("Die letzte Spalte zeigt die Kontrollrechnung mit G18 aus der Studie. Nur die Höhendifferenz wird geändert. Die beiden Vergleichswerte bleiben unverändert.",
             "L’ultima colonna mostra il controllo con G18 dello studio. Cambia solo il dislivello. I due valori confrontati restano invariati."),SLATE);
        }
        let hd = [
            l.t("Kennwert und Einheit", "Risultato e unità"),
            l.t("Zelle", "Cella"),
            l.t("Studie", "Studio"),
            l.t("XLSX ergänzt", "XLSX integrato"),
            if control.is_some() {
                l.t("Kontrolle G18", "Controllo G18")
            } else {
                l.t("Differenz", "Differenza")
            },
        ];
        let w = [120., 97., 100., 100., 100.];
        b.row(&hd, &w, true);
        for row in r.results.iter().filter(|row| row.state == State::Different) {
            let [a, c] = row.values(l);
            let name = if row.unit.is_empty() {
                row.label(l).to_owned()
            } else {
                format!("{} · {}", row.label(l), row.unit)
            };
            let cell = address(&b, &row.xlsm, w[1]);
            let check = match control {
                Some(t) => t
                    .results
                    .iter()
                    .find(|m| m.xlsm == row.xlsm)
                    .map(|m| m.values(l)[1].clone()),
                None => row.delta.map(|v| v.to_string().replace('.', ",")),
            }
            .unwrap_or_else(|| "–".into());
            b.wrapped_row_spacing(
                &hd,
                &w,
                &[
                    &name,
                    &cell,
                    &shorten(&a, 64),
                    &shorten(&c, 64),
                    &shorten(&check, 64),
                ],
                0.,
                7.,
            );
        }
    }
    b.finish()
}
