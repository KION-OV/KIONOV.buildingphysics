//! Printable handover record. Keep the unaltered result separate from the
//! in-memory experiments, and give every input the same number as in the CSV.
use super::*;
pub(crate) mod companion;
pub(crate) mod reexport;
pub(crate) mod variants;
use crate::klimahaus::static137::exchange::imported::{
    Report,
    checklist::{Entry, numbers, show},
    roundtrip::{Audit, State},
};

/// Allow wrapping a sheet name, keeping the cell reference as one unit.
fn address(b: &Book, text: &str, width: f32) -> String {
    let Some((sheet, cell)) = text.rsplit_once('!') else {
        return text.to_owned();
    };
    let suffix = format!("!{cell}");
    if b.fonts[0]
        .wrapped(text, 9., width - 10.5)
        .last()
        .is_some_and(|s| s.ends_with(&suffix))
    {
        text.to_owned()
    } else {
        format!("{sheet} {suffix}")
    }
}

pub(crate) fn render(
    r: &Report,
    a: &Audit,
    items: &[Entry<'_>],
    l: Lang,
    is_copy: bool,
) -> Result<Vec<u8>> {
    let mut b = Book::new(
        l,
        format!(
            "ProCasaClima {}   /   {}   /   {}",
            r.version,
            r.layout.label(l),
            r.project
        ),
    )?;
    let target = if is_copy {
        l.t("Prüfkopie", "Copia")
    } else {
        "Import"
    };
    if is_copy {
        b.page(l.t("Prüfkopie nachrechnen", "Ricalcolo della copia"));
        b.para(&r.project, DARK);
        b.para(l.t("Die dritte Datei im Vergleich ist die Prüfkopie. In den Anhängen bezeichnet die Spalte „Import“ diese Kopie. Die XLSX bleibt unverändert.",
          "Il terzo file del confronto è la copia di verifica. La colonna «Import» negli allegati indica la copia. Il file XLSX rimane invariato."),SLATE);
    } else {
        b.page(l.t("Rückimport prüfen", "Verifica della reimportazione"));
        b.para(&r.project, DARK);
        let alert = a.impact().headline(l);
        if !alert.is_empty() {
            b.para(&alert, AMBER);
        }
        b.para(l.t(
        "Mit der Original-XLSM weiterarbeiten. Der Rückimport prüft die Übertragung per XLSX.",
        "Proseguire con il file XLSM originale. La reimportazione verifica il trasferimento tramite XLSX.",
    ), DARK);
        b.para(l.t("Original, XLSX und importiertes Projekt wurden nur gelesen. Die beiden Projekte wurden lokal nachgerechnet. Die Excel-Werte stammen aus den gespeicherten Dateien.","I due progetti e il file XLSX sono stati letti senza modifiche. I progetti sono stati ricalcolati in locale. I valori Excel provengono dai file salvati."),SLATE);
    }
    let t = &a.cells.received.total;
    let head = [
        if is_copy {
            target
        } else {
            l.t("Unveränderter Import", "Importazione senza correzioni")
        },
        l.t("Geprüft", "Verificati"),
        l.t("Abweichend", "Differenti"),
    ];
    let w = [319., 93., 105.];
    b.row(&head, &w, true);
    for (label, count, changed) in [
        (
            if is_copy {
                l.t(
                    "Eingaben im Original und in der Kopie",
                    "Dati dell’originale e della copia",
                )
            } else {
                l.t(
                    "Eingaben im Original und im Import",
                    "Dati nel progetto originale e in quello importato",
                )
            },
            a.fields.len(),
            a.changed,
        ),
        (
            l.t("Berechnete Kennwerte", "Risultati calcolati"),
            a.results.len(),
            a.different,
        ),
        (
            l.t(
                "Formelzellen im Vergleich zum Original",
                "Celle con formule rispetto al progetto originale",
            ),
            t.evaluated,
            t.differences(),
        ),
        (
            l.t(
                "Excel und lokale Rechnung im Original",
                "Excel e calcolo locale nel progetto originale",
            ),
            a.cells.original.total.evaluated,
            a.cells.original.total.differences(),
        ),
        (
            if is_copy {
                l.t(
                    "Excel und lokale Rechnung in der Kopie",
                    "Excel e calcolo locale nella copia",
                )
            } else {
                l.t(
                    "Excel und lokale Rechnung im Import",
                    "Excel e calcolo locale nel progetto importato",
                )
            },
            a.cells.import_cache.total.evaluated,
            a.cells.import_cache.total.differences(),
        ),
    ] {
        b.wrapped_row_spacing(
            &head,
            &w,
            &[label, &count.to_string(), &changed.to_string()],
            0.,
            6.,
        );
    }
    b.y += 5.;
    if let Some(w) = &a.weather {
        b.para(&w.detail(l), if w.matches() { DARK } else { AMBER });
    }
    if a.changed > 0 {
        b.para(
            &format!(
                "{}   ·   {}",
                l.t("Geänderte Eingaben", "Dati modificati"),
                a.input_changes.summary(l)
            ),
            AMBER,
        );
    }
    if let Some(message) = a.heat_cool_note(l) {
        b.para(message, DARK);
    }
    b.para(
        &format!(
            "{} {}   ·   {} {}   ·   {} {}",
            a.equal,
            l.t("gleiche Kennwerte", "risultati uguali"),
            a.empty,
            l.t("beidseits leer", "vuoti in entrambi"),
            a.errors,
            l.t("mit gleichem Fehler", "con lo stesso errore")
        ),
        SLATE,
    );
    b.para(
        &format!(
            "{} {}   ·   {} {}   ·   {} {}",
            t.values(),
            l.t(
                "Zahlen, Texte oder Wahrheitswerte",
                "numeri, testi o valori logici"
            ),
            t.blank,
            l.t("leere Zellen", "celle vuote"),
            t.same_errors,
            l.t("gleiche Fehler", "errori uguali")
        ),
        SLATE,
    );
    if a.cache_differences + a.cache_missing > 0 {
        b.para(
            &format!(
                "{}   ·   {} {}   ·   {} {}",
                l.t("Gespeicherte Excel-Kennwerte", "Risultati Excel salvati"),
                a.cache_differences,
                l.t("abweichend", "diversi"),
                a.cache_missing,
                l.t("fehlend", "assenti")
            ),
            AMBER,
        );
    }
    if !r.errors.is_empty() {
        b.sub(l.t("Fehler in der XLSX", "Errori nel file XLSX"));
        for (k, v) in &r.errors {
            b.para(&format!("{k}   ·   {v}"), AMBER)
        }
        if let Some(check) = &r.file_name_check {
            b.para(check.note(l), SLATE);
        }
    }
    if let Some(check) = &r.cost_block {
        b.para(&check.note(l), SLATE);
    }
    if a.different != 0 {
        b.space(88.);
        b.sub(l.t("Abweichende Kennwerte", "Risultati differenti"));
        let head = [
            l.t("Kennwert", "Risultato"),
            "XLSM",
            l.t("Original", "Originale"),
            target,
        ];
        let w = [165., 126., 113., 113.];
        b.row(&head, &w, true);
        for v in a.results.iter().filter(|v| v.state == State::Different) {
            let left = &v.original.calculated;
            let right = &v.received.calculated;
            let (original, received) = numbers(left, right, v.unit, l)
                .unwrap_or_else(|| (show(Some(left), l), show(Some(right), l)));
            let mut label = v.label(l);
            if !v.unit.is_empty() {
                label.push_str(&format!("  [{}]", v.unit));
            }
            b.wrapped_row_spacing(
                &head,
                &w,
                &[&label, &address(&b, &v.xlsm, w[1]), &original, &received],
                0.,
                5.,
            );
        }
    }
    trials(&mut b, a);
    inputs(&mut b, items);
    b.space(223.);
    b.sub(l.t("Geprüfte Dateien", "File verificati"));
    if let Some(original) = &r.original_structure {
        b.para(
            &format!(
                "{}   ·   {} {}   ·   {target} {}",
                l.t(
                    "Abweichungen der Formelstruktur",
                    "Differenze nella struttura delle formule"
                ),
                l.t("Original", "Originale"),
                original.differences(),
                r.structure.differences(),
            ),
            if original.matches() && r.structure.matches() {
                SLATE
            } else {
                AMBER
            },
        );
    }
    let head = [l.t("Datei", "File"), "SHA-256"];
    let cols = [117., 400.];
    b.row(&head, &cols, true);
    for (label, hash) in [
        (l.t("Vorlage", "Modello"), &r.template_sha256),
        (l.t("Original", "Originale"), &a.original_sha256),
        ("XLSX", &r.export_sha256),
        (target, &r.import_sha256),
    ] {
        b.wrapped_row(&head, &cols, &[label, hash], 0.);
    }
    b.y += 6.;
    b.para(l.t("Die vollständigen Vergleiche und die Ergebnisse der lokalen Proben stehen in Importvergleich.json. Die Prüfliste hat dieselben Zeilennummern wie Eingabekontrolle.csv.","Il file Importvergleich.json contiene i confronti completi e i risultati delle prove locali. I numeri delle voci corrispondono alle righe di Eingabekontrolle.csv."),SLATE);
    b.finish()
}

/// One-page reading guide for the proof. Only call after a successful
/// independent calculation of the saved copy.
pub(crate) fn measurement(
    m: &crate::klimahaus::static137::exchange::imported::reconcile::measure::Comparison,
    l: Lang,
) -> Result<Vec<u8>> {
    let mut b = Book::new(
        l,
        format!(
            "ProCasaClima {}   /   {}   /   {}",
            m.version,
            m.layout.label(l),
            m.project
        ),
    )?;
    b.page(l.t(
        "Original und Import in Excel",
        "Originale e importazione in Excel",
    ));
    b.para(&m.project, DARK);
    b.para(
        &format!("Excel {}    {}", m.excel_build, m.note(l)),
        if m.live && !m.window.is_some_and(|s|s.unsaved()) { SLATE } else { AMBER },
    );
    if let Some(window)=m.window {
        let detail = if m.live {
            l.t("Je Mappe wurden alle 29.752 Eingabewerte mit der zugehörigen Datei verglichen. Die Messung bezieht sich auf den geöffneten Stand. Excel hat auf Anforderung der App weder neu berechnet noch gespeichert.",
                "Per ogni progetto sono stati confrontati tutti i 29.752 dati con il file corrispondente. I valori sono quelli letti a video. L’app non ha richiesto il ricalcolo né il salvataggio.")
        } else {
            l.t("Das Protokoll nennt je 29.752 geprüfte Eingabewerte. Beim Einlesen wird der damalige Fensterstand nicht erneut geprüft.",
                "Il registro indica 29.752 dati verificati per file. La rilettura del registro non verifica di nuovo lo stato delle finestre di allora.")
        };
        b.para(&format!("{detail}   ·   Excel CalculationVersion {}",window.calculation_version),SLATE);
    }
    b.para(l.t("Die CSV enthält die zwischen Original und Import abweichenden Eingaben und 154 Kennwerte. Die Zähler umfassen beide Projektstände.",
        "Il CSV comprende i dati diversi tra originale e importazione e 154 risultati. I conteggi comprendono entrambi i progetti."),SLATE);
    b.para(
        &m.cross_checks(l),
        if m.saved_mismatches + m.calculation_mismatches == 0 {
            PET
        } else {
            AMBER
        },
    );
    b.para(
        &format!(
            "{} {}   /   {}",
            m.equal,
            l.t(
                "auswertbare Kennwerte stimmen überein",
                "risultati disponibili coincidono"
            ),
            m.results
        ),
        DARK,
    );
    b.para(m.advice(l), DARK);
    if m.different > 0 || m.rows.iter().any(|z| !z.point.input && z.attention()) {
        b.sub(l.t("Abweichende Kennwerte", "Risultati differenti"));
        let head = [
            l.t("Kennwert", "Risultato"),
            "XLSM",
            l.t("Original", "Originale"),
            l.t("Import", "Importazione"),
        ];
        let w = [165., 126., 113., 113.];
        b.row(&head, &w, true);
        let mut rows = m
            .rows
            .iter()
            .filter(|z| !z.point.input && (z.state == State::Different || z.attention()))
            .collect::<Vec<_>>();
        rows.sort_by_key(|z| z.priority());
        for z in rows {
            let (left, right) = z.displayed(l);
            let mut name = z.label(l).to_owned();
            if !z.point.unit.is_empty() {
                name.push_str(&format!("  [{}]", z.point.unit))
            }
            if z.attention() {
                name.push_str(" *")
            }
            b.wrapped_row_spacing(
                &head,
                &w,
                &[&name, &address(&b, &z.point.xlsm, w[1]), &left, &right],
                0.,
                5.,
            );
        }
    }
    if m.saved_mismatches + m.calculation_mismatches > 0 {
        b.para(l.t("* Mindestens ein Messwert weicht vom gespeicherten oder lokal gerechneten Wert ab. Die CSV zeigt die betroffenen Zellen einschließlich der Eingaben.",
            "* Almeno un valore rilevato differisce dal valore salvato o calcolato in locale. Il CSV riporta le celle interessate, dati di ingresso compresi."),AMBER);
    }
    b.para(l.t("Excelvergleich.csv enthält alle geprüften Werte. Beide Projektdateien bleiben unverändert. Kein Einreichnachweis.",
                "Excelvergleich.csv contiene tutti i valori verificati. Entrambi i progetti rimangono invariati. Il confronto non costituisce un attestato."),SLATE);
    b.sub(l.t("Geprüfte Dateien", "File verificati"));
    let head = [l.t("Datei", "File"), "SHA-256"];
    let cols = [113., 404.];
    b.row(&head, &cols, true);
    for (name, hash) in [
        (l.t("Vorlage", "Modello"), &m.template_sha256),
        (l.t("Original", "Originale"), &m.original_sha256),
        ("XLSX", &m.export_sha256),
        (l.t("Import", "Importazione"), &m.import_sha256),
        ("Messadressen.json", &m.addresses_sha256),
        ("Messwerte.json", &m.record_sha256),
    ] {
        b.wrapped_row(&head, &cols, &[name, hash], 0.);
    }
    b.finish()
}

pub(crate) fn return_copy(
    proof: &crate::klimahaus::static137::exchange::imported::reconcile::Proof,
    plan: &crate::klimahaus::static137::exchange::imported::reconcile::Plan,
    l: Lang,
) -> Result<Vec<u8>> {
    let mut b = Book::new(
        l,
        format!(
            "ProCasaClima {}   /   {}   /   {}",
            proof.version,
            proof.layout.label(l),
            proof.project
        ),
    )?;
    b.page(l.t(
        "Prüfkopie des Rückimports",
        "Copia di verifica della reimportazione",
    ));
    b.para(&proof.project, DARK);
    let status=match &proof.excel_build{
        Some(version)=>format!("Excel {version}   /   {}",l.t("Kopie gespeichert und in KIONOV neu berechnet.","Copia salvata e ricalcolata in KIONOV.")),
        None=>l.t("Vorhandene Datei in KIONOV nachgerechnet. Die Herkunft der Kopie ist nicht belegt.","File esistente ricalcolato in KIONOV. La provenienza della copia non è documentata.").into(),
    };
    b.para(&status, SLATE);
    if let Some(check) = proof.excel_note(l) {
        b.para(&check, SLATE);
    }
    b.sub(l.t(
        "Abweichungen vom Original",
        "Differenze rispetto all’originale",
    ));
    let head = [
        l.t("Vergleich", "Confronto"),
        l.t("Import", "Importazione"),
        l.t("Prüfkopie", "Copia"),
    ];
    let w = [289., 114., 114.];
    b.row(&head, &w, true);
    for (name, old, new) in [
        (
            l.t("Eingaben", "Dati di progetto"),
            proof.fields_before,
            proof.fields_after,
        ),
        (
            l.t("Kennwerte", "Risultati"),
            proof.results_before,
            proof.results_after,
        ),
        (
            l.t("Gespeicherte Formelwerte", "Valori delle formule salvati"),
            proof.cells_before,
            proof.cells_after,
        ),
    ] {
        b.row(&[name, &old.to_string(), &new.to_string()], &w, false);
    }
    b.y += 5.;
    b.para(
        &format!(
            "{} {}   /   {} {}   /   {} {}   /   {} {}",
            proof.cells_evaluated,
            l.t("geprüfte Formelwerte", "valori delle formule verificati"),
            proof.usable_results,
            l.t("gleiche Kennwerte", "risultati coincidenti"),
            proof.identical_errors,
            l.t("gleiche Fehler", "errori coincidenti"),
            proof.empty_results,
            l.t("leere Positionen", "voci vuote")
        ),
        SLATE,
    );
    b.sub(l.t("Eingaben in der Kopie", "Dati della copia"));
    b.para(&plan.summary(l), DARK);
    b.para(l.t("Die Liste aller Zellen steht in Ergaenzungsplan.csv. Die vollständige Gegenrechnung der Kopie steht im Ordner Abgleich.",
        "L’elenco delle celle è in Ergaenzungsplan.csv. Il ricalcolo completo della copia si trova nella cartella Abgleich."),SLATE);
    if proof.export_differences + proof.export_errors > 0 {
        b.para(
            &format!(
                "XLSX   /   {} {}   /   {} {}",
                l.t(
                    "Abweichungen vom Original",
                    "Differenze rispetto all’originale"
                ),
                proof.export_differences,
                l.t("Fehler", "Errori"),
                proof.export_errors
            ),
            AMBER,
        );
    }
    b.sub(l.t("Verwendung", "Utilizzo"));
    b.para(l.t("Nur für den Datenvergleich. Die Kopie ist kein Einreichnachweis. KIONOV hat sie nicht im Launcher registriert. Die Ausgangsdateien bleiben unverändert.",
        "Solo per il confronto dei dati. La copia non costituisce documentazione per la certificazione. KIONOV non l’ha registrata nel Launcher. I file di origine sono invariati."),DARK);
    b.para(&proof.binary_note(l), AMBER);
    b.space(159.);
    b.sub(l.t("Zuordnung der Dateien", "Identificazione dei file"));
    let head = [l.t("Datei", "File"), "SHA-256"];
    let cols = [113., 404.];
    b.row(&head, &cols, true);
    for (name, pin) in [
        (l.t("Vorlage", "Modello"), &proof.template_sha256),
        (l.t("Original", "Originale"), &proof.original_sha256),
        ("XLSX", &proof.export_sha256),
        (l.t("Import", "Importazione"), &proof.import_sha256),
        (l.t("Prüfkopie", "Copia"), &proof.copy_sha256),
        (l.t("Ergänzungsplan", "Piano dati"), &proof.plan_sha256),
    ] {
        b.wrapped_row(&head, &cols, &[name, pin], 0.);
    }
    b.finish()
}

fn trials(b: &mut Book, a: &Audit) {
    let l = b.l;
    if a.preview.is_none() && a.targeted.is_none() {
        return;
    }
    b.page(l.t("Lokale Proben", "Prove locali"));
    b.para(l.t("Diese Proben bauen aufeinander auf. Die beiden letzten Spalten zählen die verbliebenen Abweichungen zum Original. Kein Wert wurde zurückgeschrieben. Die Proben ersetzen keine Prüfung in ProCasaClima.","Le prove sono cumulative. Le ultime due colonne indicano le differenze residue rispetto al progetto originale. Nessun dato è stato scritto nei file. Le prove non sostituiscono la verifica in ProCasaClima."),AMBER);
    let head = [
        l.t("Prüfschritt", "Verifica"),
        l.t("Zusätzlich", "Aggiunti"),
        l.t("Kennwerte", "Risultati"),
        l.t("Zellen", "Celle"),
    ];
    let w = [251., 77., 102., 87.];
    b.row(&head, &w, true);
    let mut stage = |name: &str, n: usize, readings: usize, cells: Option<usize>| {
        b.wrapped_row_spacing(
            &head,
            &w,
            &[
                name,
                &n.to_string(),
                &readings.to_string(),
                &cells.map(|n| n.to_string()).unwrap_or_else(|| "–".into()),
            ],
            0.,
            6.,
        );
    };
    stage(
        l.t("Unveränderter Import", "Importazione senza correzioni"),
        0,
        a.different,
        Some(a.cells.received.total.differences()),
    );
    if let Some(p) = &a.preview {
        for (i, s) in p.stages.iter().enumerate() {
            let count = a
                .cells
                .preview
                .as_ref()
                .filter(|_| i + 1 == p.stages.len())
                .map(|x| x.total.differences());
            stage(s.source.label(l), s.added, s.different, count);
        }
    }
    if let Some(t) = &a.targeted {
        for s in &t.steps {
            stage(
                s.kind.label(l),
                s.addresses.len(),
                s.different,
                Some(s.cells.total.differences()),
            );
        }
    }
    b.y += 6.;
    b.para(l.t("Ein Strich bedeutet, dass für diesen Zwischenschritt kein vollständiger Zellvergleich vorliegt. Übereinstimmende Ergebnisse bestätigen weder die Vollständigkeit des Imports noch die fachliche Eignung der Eingaben.","Un trattino indica che per quel passaggio non è disponibile il confronto completo delle celle. La corrispondenza dei risultati non attesta la completezza dell’importazione né la correttezza tecnica dei dati."),SLATE);
    if let Some(p) = &a.preview
        && !p.blocked.is_empty()
    {
        b.sub(l.t(
            "Von der Ergänzungsprobe ausgeschlossen",
            "Esclusi dalla prova di integrazione",
        ));
        for at in &p.blocked {
            b.para(at, AMBER)
        }
    }
}

fn inputs(b: &mut Book, items: &[Entry<'_>]) {
    let l = b.l;
    if items.is_empty() {
        b.para(
            l.t(
                "Keine abweichenden Eingaben festgestellt.",
                "Nessuna differenza rilevata nei dati di ingresso.",
            ),
            PET,
        );
        return;
    }
    let heading = l.t("Eingaben prüfen", "Verifica dei dati");
    b.page(heading);
    b.para(l.t("Die Werte zeigen den unveränderten Stand. Prüfen Sie die Felder im jeweiligen Tabellenblatt. Nicht zugeordnete Felder haben keine bekannte Exportadresse. Leere Felder sind keine Nullen. Text steht in Anführungszeichen.","I valori sono quelli dei file invariati. Verificare i dati nel foglio indicato. I campi non associati non hanno un indirizzo di esportazione noto. I campi vuoti non equivalgono a zero. Il testo è tra virgolette."),SLATE);
    let head = [
        l.t("Nr.", "N."),
        "XLSM",
        l.t("Original", "Originale"),
        l.t("Exportfeld", "Cella XLSX"),
        "XLSX",
        "Import",
    ];
    let w = [34., 120., 93., 103., 85., 82.];
    let mut n = 0;
    for group in items.chunk_by(|x, y| x.group == y.group) {
        let g = group[0].group;
        b.heading = heading.into();
        b.space(106.);
        b.sub(g.label(l));
        b.para(g.stage(l), PET);
        b.heading = g.stage(l).into();
        b.row(&head, &w, true);
        for e in group {
            let f = e.field;
            n += 1;
            b.wrapped_row_spacing(
                &head,
                &w,
                &[
                    &n.to_string(),
                    &address(b, &f.xlsm, w[1]),
                    &show(Some(&f.original), l),
                    &address(b, f.xlsx.as_deref().unwrap_or("–"), w[3]),
                    &show(f.sent.as_ref(), l),
                    &show(Some(&f.received), l),
                ],
                0.,
                5.,
            );
        }
    }
    b.heading = heading.into();
}
