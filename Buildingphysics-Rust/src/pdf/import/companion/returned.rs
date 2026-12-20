//! A comparison made without the original workbook must be recognizable
//! even when printed separately from the other project documents.
use super::{AMBER, Book, DARK, Lang, PET, Result, SLATE, address};
use crate::klimahaus::static137::exchange::companion::{count, matching::State, returned::Review};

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
    b.page(l.t("Import ohne Original prüfen", "Verifica senza originale"));
    b.para(&r.project, DARK);
    b.para(
        r.status(l),
        if r.within_tolerance && r.stored_within_tolerance {
            PET
        } else {
            AMBER
        },
    );
    b.para(l.t("KIONOV berechnet die XLSX mit Begleitdatei und die importierte XLSM getrennt. Die letzten beiden Zeilen prüfen die gespeicherten Werte der XLSM gegen die Neuberechnung dieser Mappe.",
        "KIONOV calcola separatamente l’XLSX integrato e l’XLSM importato. Le ultime due righe confrontano i valori salvati nell’XLSM con il ricalcolo dello stesso file."),SLATE);
    let hd = [
        l.t("Bereich", "Ambito"),
        l.t("Verglichen", "Confrontati"),
        l.t("Abweichend", "Differenze"),
        l.t("Nur mit Toleranz gleich", "Uguali solo entro la tolleranza"),
    ];
    let w = [161., 90., 97., 169.];
    b.row(&hd, &w, true);
    for (name, n, d, tol) in r.lines(l) {
        b.wrapped_row_spacing(&hd, &w, &[name, &count(n), &count(d), &count(tol)], 0., 6.);
    }
    b.para(&r.coverage(l), SLATE);
    for line in r.warnings(l).lines() {
        b.para(line, AMBER);
    }
    b.para(r.scope(l), SLATE);
    b.para(l.t("Eingaben und Kennwerte werden mit einer absoluten Toleranz von 1e−8 verglichen, Formelwerte mit 1e−7. Ist die relative Toleranz von 1e−10 größer, gilt sie.",
        "La tolleranza assoluta è 1e−8 per dati e risultati, 1e−7 per i valori delle formule. Se maggiore si applica il limite relativo di 1e−10."),SLATE);
    b.para(l.t("Eingabeabweichungen.csv enthält auch die Zahlen innerhalb der Toleranz. Kennwerte.csv enthält alle geprüften Kennwerte. Im Unterordner Gespeichert steht der Zellvergleich mit den gespeicherten Importwerten.",
        "Eingabeabweichungen.csv include le differenze entro la tolleranza. Kennwerte.csv contiene tutti i risultati verificati. La sottocartella Gespeichert contiene il confronto con i valori salvati dell’importazione."),SLATE);
    b.space(180.);
    b.sub(l.t("Prüfsummen und Herkunft", "Impronte e provenienza"));
    let hd = [l.t("Datei", "File"), "SHA-256"];
    let w = [113., 404.];
    b.row(&hd, &w, true);
    for (name, hash) in [
        ("XLSX", &r.binding.export_sha256),
        ("Begleitdatei.json", &r.binding.companion_sha256),
        (l.t("Import", "Importazione"), &r.imported_sha256),
        (l.t("Vorlage", "Modello"), &r.binding.template_sha256),
        (
            l.t("Original laut JSON", "Originale da JSON"),
            &r.binding.original_sha256,
        ),
    ] {
        b.wrapped_row(&hd, &w, &[name, hash], 0.);
    }
    b.para(l.t("Die letzte Prüfsumme stammt aus der Begleitdatei. Sie wurde nicht am Original geprüft.",
        "L’ultima impronta proviene dal file integrativo. Non è stata verificata sul file originale."),SLATE);

    if r.results.iter().any(|v| v.attention()) || r.inputs.different > 0 {
        b.page(l.t("Festgestellte Unterschiede", "Differenze rilevate"));
        b.para(&r.project, DARK);
        if r.results.iter().any(|v| v.attention()) {
            b.sub(l.t("Kennwerte nach dem Import", "Risultati dopo l’importazione"));
            let hd = [
                l.t("Kennwert und Einheit", "Risultato e unità"),
                l.t("Zelle", "Cella"),
                l.t("XLSX ergänzt", "XLSX integrato"),
                l.t("Import berechnet", "Ricalcolato"),
                l.t("Import gespeichert", "Salvato"),
            ];
            let w = [125., 107., 95., 95., 95.];
            b.row(&hd, &w, true);
            for item in r.results.iter().filter(|x| x.attention()) {
                let v = &item.reading;
                let label = if v.unit.is_empty() {
                    v.label(l).to_owned()
                } else {
                    format!("{} · {}", v.label(l), v.unit)
                };
                let at = address(&b, &v.xlsm, w[1]);
                let [a, c] = item.values(l);
                let stored = if item.cache == State::Exact {
                    c.clone()
                } else {
                    item.cache_values(l)[1].clone()
                };
                b.wrapped_row_spacing(&hd, &w, &[&label, &at, &a, &c, &stored], 0., 6.);
            }
        }
        if r.inputs.different > 0 {
            b.space(100.);
            b.sub(if r.inputs.different > 10 {
                l.t("Zehn abweichende Eingaben", "Dieci dati diversi")
            } else {
                l.t("Abweichende Eingaben", "Dati diversi")
            });
            let hd = [
                l.t("Zelle im Projekt", "Cella del progetto"),
                l.t("Quelle", "Origine"),
                "XLSX",
                l.t("XLSX ergänzt", "XLSX integrato"),
                l.t("Import", "Importazione"),
            ];
            let w = [158., 83., 102., 87., 87.];
            b.row(&hd, &w, true);
            for v in r.priorities().take(10) {
                let [a, c] = v.values(l);
                let at = address(&b, &v.xlsm, w[0]);
                let dest = address(&b, v.xlsx.as_deref().unwrap_or("–"), w[2]);
                let clip = |s: String| {
                    if s.chars().count() > 80 {
                        format!("{}…", s.chars().take(79).collect::<String>())
                    } else {
                        s
                    }
                };
                b.wrapped_row_spacing(
                    &hd,
                    &w,
                    &[&at, v.provider(l), &dest, &clip(a), &clip(c)],
                    0.,
                    6.,
                );
            }
            b.para(l.t("Ergänzungen stehen zuerst. Die vollständigen Werte und Datentypen stehen in Eingabeabweichungen.csv.",
                "Le integrazioni sono elencate per prime. Valori completi e tipi di dato sono in Eingabeabweichungen.csv."),SLATE);
        }
    }
    b.finish()
}
