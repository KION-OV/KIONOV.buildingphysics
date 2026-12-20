//! Print the local calculation separately from the launcher's import.
pub(crate) mod matching;
pub(crate) mod returned;
use super::{AMBER, Book, DARK, Lang, PET, Result, SLATE, address};
use crate::klimahaus::static137::exchange::companion::{Provider, Report};

pub(crate) fn render(r: &Report, l: Lang) -> Result<Vec<u8>> {
    let mut b = Book::new(
        l,
        format!(
            "ProCasaClima {}   /   {}   /   {}",
            r.version,
            r.layout.label(l),
            &r.export_sha256[..12]
        ),
    )?;
    b.page(if r.original_checked {
        l.t(
            "Begleitdatei zum Export",
            "File integrativo per l’esportazione",
        )
    } else {
        l.t("XLSX mit Begleitdatei", "XLSX con file integrativo")
    });
    b.para(&r.project, DARK);
    for line in r.summary(l).lines() {
        b.para(line, PET);
    }
    b.para(r.scope(l), SLATE);
    if let Some(warning) = r.height_notice(l) {
        b.para(&warning, AMBER);
    }
    if !r.errors.is_empty() {
        b.para(&r.warnings(l), AMBER);
    }
    b.para(l.t("KIONOV verwendet die lokale Vorlage. Der Import im offiziellen Programm kann davon abweichen. Die Dateien bleiben unverändert. Kein Einreichnachweis.",
        "KIONOV usa il modello locale. L’importazione nel programma ufficiale può dare risultati diversi. I file restano invariati. Il calcolo non costituisce un attestato."),SLATE);
    let hd = [
        l.t("Jahresergebnis", "Bilancio annuale"),
        l.t("Zelle", "Cella"),
        "KIONOV",
        l.t("Einheit", "Unità"),
    ];
    let w = [163., 176., 109., 69.];
    b.row(&hd, &w, true);
    for name in [
        "heat",
        "cool",
        "hot_water",
        "primary",
        "nonrenewable",
        "renewable",
        "co2",
        "rating",
        "pv",
        "pv_verification",
        "global_cost",
    ] {
        if let Some(q) = r.readings.iter().find(|q| q.id == name) {
            b.wrapped_row_spacing(
                &hd,
                &w,
                &[
                    q.label(l),
                    &address(&b, &q.xlsm, w[1]),
                    &q.display(l),
                    q.unit,
                ],
                0.,
                6.,
            );
        }
    }
    b.para(l.t("Kennwerte.csv enthält alle 154 Ergebnispositionen einschließlich der Monatswerte. Eingaben.csv nennt die Herkunft der Werte.",
        "Kennwerte.csv contiene tutte le 154 voci, compresi i valori mensili. Eingaben.csv indica l’origine dei dati."),SLATE);
    b.space(187.);
    b.sub(l.t("Dateien und Eingaben", "File e dati"));
    let hd = [l.t("Stand", "Stato"), "SHA-256"];
    let w = [113., 404.];
    b.row(&hd, &w, true);
    for (name, pin) in [
        (l.t("Vorlage", "Modello"), &r.template_sha256),
        (
            if r.original_checked {
                l.t("Original", "Originale")
            } else {
                l.t("Original laut JSON", "Origine da JSON")
            },
            &r.original_sha256,
        ),
        ("XLSX", &r.export_sha256),
        ("Begleitdatei.json", &r.companion_sha256),
        (l.t("Eingaben", "Dati"), &r.inputs_sha256),
    ] {
        b.wrapped_row(&hd, &w, &[name, pin], 0.);
    }
    b.space(if r.added > 0 { 162. } else { 79. });
    b.sub(l.t(
        "Belegte Zellen im Export",
        "Celle valorizzate nel file XLSX",
    ));
    b.para(&r.inventory.summary(l), PET);
    b.para(r.inventory.scope(l), SLATE);
    if r.added > 0 {
        b.space(92.);
        b.sub(l.t(
            "Welche Angaben kommen aus der Begleitdatei?",
            "Quali dati provengono dal file integrativo?",
        ));
        let hd = [
            l.t("Eingabefeld", "Campo del progetto"),
            "XLSX",
            l.t("Ergänzung", "Dato integrativo"),
        ];
        let w = [211., 145., 161.];
        b.row(&hd, &w, true);
        for p in r
            .positions
            .iter()
            .filter(|z| z.origin == Provider::Companion)
        {
            let label = p
                .xlsx
                .as_deref()
                .map(|v| address(&b, v, w[1]))
                .unwrap_or_else(|| l.t("ohne Zuordnung", "senza associazione").to_owned());
            let text = if p.label(l).is_empty() {
                p.display(l)
            } else {
                format!("{}   ·   {}", p.label(l), p.display(l))
            };
            let short = if text.chars().count() > 220 {
                format!("{}…", text.chars().take(219).collect::<String>())
            } else {
                text
            };
            b.wrapped_row_spacing(
                &hd,
                &w,
                &[&address(&b, &p.xlsm, w[0]), &label, &short],
                0.,
                6.,
            );
            if let Some(entry) = r.inventory.supplements.get(&p.xlsm) {
                b.para(&entry.note(l), SLATE);
            }
        }
    }
    b.finish()
}
