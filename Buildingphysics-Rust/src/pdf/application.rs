use super::*;
use crate::klimahaus::static137::application::{
    FORM_VERSION, Fee, Field, Report, Requirement, instructions, instructions_b3,
};
fn labels(list: &[Field], l: Lang) -> String {
    list.iter()
        .map(|f| format!("{} · {}", f.group().title(l), f.label(l)))
        .collect::<Vec<_>>()
        .join("   /   ")
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn write(
    caption: &str,
    out: &Report,
    docs: &[Requirement],
    subject: &str,
    skipped: &[Field],
    mail: &str,
    example: bool,
    archive: Option<&crate::klimahaus::static137::application::Archive>,
    l: Lang,
) -> Result<Vec<u8>> {
    let mut b = Book::new(
        l,
        format!(
            "KlimaHaus    /    {caption}    /    {}",
            l.t("Entwurf", "Bozza")
        ),
    )?;
    b.page(l.t("Ansuchen in Südtirol", "Domanda in Alto Adige"));
    if out.code.is_none() && out.checks.is_empty() {
        b.para(
            l.t(
                "Siehe Zusatzpruefung.pdf für die Prüfung der ausgewählten Formulare.",
                "Per la verifica dei moduli selezionati vedere Zusatzpruefung.pdf.",
            ),
            PET,
        );
    }
    if let Some(code) = out.code {
        b.sub(&format!("{}    /    {}", code.id(), code.title(l)));
    }
    b.para(
        if example {
            l.t(
                "Fiktives Beispiel. Nicht zur Einreichung bestimmt.",
                "Esempio fittizio. Non presentare.",
            )
        } else {
            l.t(
                "Arbeitsstand. Angaben, Nachweise und Anwendbarkeit fachlich prüfen.",
                "Bozza. Verificare dati, documenti e applicabilità.",
            )
        },
        AMBER,
    );
    if let Some(fee) = &out.fee {
        let head = [
            l.t("Tarif", "Tariffa"),
            "NGF / SN",
            l.t("Über 500 m²", "Oltre 500 m²"),
            l.t("Energetisch", "Energia"),
            "Nature",
            l.t("Netto", "Netto"),
        ];
        let cols = [65., 90., 90., 93., 86., 93.];
        let area = |n: Option<f64>| {
            n.map(|v| format!("{v:.2} m²"))
                .unwrap_or_else(|| "–".to_owned())
        };
        b.row(&head, &cols, true);
        b.row(
            &[
                &if fee.tariff == 2 {
                    "1 + 2".to_owned()
                } else {
                    fee.tariff.to_string()
                },
                &area(fee.area),
                &area(fee.excess),
                &Fee::amount(fee.standard_cents),
                &Fee::amount(fee.nature_cents),
                &Fee::amount(fee.net_cents),
            ],
            &cols,
            false,
        );
        b.para(l.t("Schätzung ohne MwSt. nach BLR 167/2024 und 798/2025. Ohne Messungen oder Zusatzleistungen. Die Agentur bestätigt Verfahren und Kosten.",
   "Stima IVA esclusa secondo DGP 167/2024 e 798/2025. Misure e servizi extra esclusi. L’Agenzia conferma procedura e costi."),SLATE);
    }
    let head = [
        l.t("Prüfpunkt", "Verifica"),
        l.t("Angabe", "Dato"),
        l.t("Ergebnis", "Esito"),
    ];
    let cols = [302., 99., 116.];
    b.sub(l.t("Zuordnung zum Projekt", "Coerenza con il progetto"));
    b.row(&head, &cols, true);
    for t in &out.checks {
        b.wrapped_row(
            &head,
            &cols,
            &[t.label(l), &t.value, t.outcome.label(l)],
            0.,
        );
    }
    for (name, fields) in [
        (
            l.t("Zu ergänzen", "Da completare"),
            out.missing_fields.as_slice(),
        ),
        (
            l.t("Eingaben prüfen", "Verificare i dati"),
            out.invalid_fields.as_slice(),
        ),
        (l.t("Im PDF nachtragen", "Completare nel PDF"), skipped),
    ] {
        if fields.is_empty() {
            continue;
        }
        b.space(65.);
        b.sub(name);
        b.para(&labels(fields, l), AMBER);
    }
    if let Some(z) = archive {
        b.space(138.);
        b.sub(l.t("ZIP-Arbeitskopie", "Bozza ZIP"));
        if z.file.is_some() {
            b.para(
                &format!(
                    "{}   ·   {}   /   {} Bytes   ·   {} {}",
                    l.t("Unsigniert", "Non firmato"),
                    z.bytes,
                    z.max_bytes,
                    z.entries.len(),
                    l.t("Dateien", "file")
                ),
                PET,
            );
            if out.regular {
                b.para(l.t("Nur für die Prüfung. Entwürfe im ZIP ersetzen keine freigegebenen Unterlagen. Nach der qualifizierten Signatur die Dateigröße erneut prüfen.","Solo per la verifica. Le bozze nello ZIP non sostituiscono i documenti approvati. Controllare nuovamente la dimensione dopo la firma qualificata."),AMBER);
            } else {
                b.para(l.t("Vor dem Versand Entwürfe durch geprüfte und unterzeichnete Unterlagen ersetzen.","Prima dell’invio sostituire le bozze con documenti verificati e firmati."),AMBER);
            }
        } else if z.bytes > 0 {
            b.para(
                &format!(
                    "{}   ·   {} Bytes",
                    l.t(
                        "Kein ZIP erstellt. Größenlimit überschritten",
                        "ZIP non creato. Superato il limite"
                    ),
                    z.bytes
                ),
                AMBER,
            );
        } else {
            b.para(
                l.t(
                    "Keine Anlagen für das ZIP ausgewählt.",
                    "Nessun allegato selezionato per lo ZIP.",
                ),
                AMBER,
            );
        }
        if !z.missing.is_empty() {
            b.para(
                &format!(
                    "{}    {}",
                    l.t("Ohne zugeordneten Beleg", "Documento non associato"),
                    z.missing.join("   ·   ")
                ),
                SLATE,
            );
        }
    }
    if !docs.is_empty() {
        b.page(l.t("Unterlagen zum Verfahren", "Documenti per la procedura"));
        let head = [
            l.t("Tab.", "Tab."),
            "ID",
            l.t("Unterlage", "Documento"),
            l.t("Dateien", "File"),
            l.t("Stand", "Stato"),
        ];
        let cols = [32., 98., 217., 45., 125.];
        let mut sorted = docs.iter().collect::<Vec<_>>();
        sorted.sort_by_key(|r| r.phase);
        for (phase, title) in [
            (1, l.t("Antrag", "Domanda")),
            (2, l.t("Ausführung", "Esecuzione")),
            (3, l.t("Abschluss", "Conclusione")),
        ] {
            if !sorted.iter().any(|d| d.phase == phase) {
                continue;
            }
            b.space(109.);
            b.sub(title);
            b.row(&head, &cols, true);
            for d in sorted.iter().filter(|d| d.phase == phase) {
                b.wrapped_row(
                    &head,
                    &cols,
                    &[
                        &d.letter,
                        &d.id,
                        &d.title,
                        &d.files.len().to_string(),
                        &d.state,
                    ],
                    0.,
                );
            }
        }
        b.para(l.t("Die Dateizahl umfasst die zugeordneten Belege. Arbeitskopien und automatisch erzeugte Pläne stehen gesondert in Unterlagen.csv. Die Dateiprüfung ersetzt keine inhaltliche Kontrolle.",
 "Il conteggio riguarda gli allegati associati. Bozze e tavole generate sono elencate a parte in Unterlagen.csv. Verificare anche il contenuto."),SLATE);
    }
    if !mail.is_empty() {
        b.space(178.);
        b.sub(&format!(
            "{}    /    {}",
            l.t("Formular", "Modulo"),
            if out.regular { FORM_VERSION } else { "B3" }
        ));
        b.para(mail, PET);
        if !subject.is_empty() {
            b.para(subject, DARK);
        }
        b.para(
            if out.regular {
                instructions(l)
            } else {
                instructions_b3(l)
            },
            SLATE,
        );
        b.para(
            l.t(
                "Keine Unterschrift und kein Versand durch KIONOV.",
                "KIONOV non firma né invia la domanda.",
            ),
            AMBER,
        );
    }
    b.finish()
}

/// A checklist never occupies a signature field on a blank agency form.
pub(crate) fn supplements(
    caption: &str,
    items: &[crate::klimahaus::static137::application::supplement::Entry],
    example: bool,
    l: Lang,
) -> Result<Vec<u8>> {
    let mut b = Book::new(
        l,
        format!(
            "KlimaHaus    /    {caption}    /    {}",
            l.t("Entwurf", "Bozza")
        ),
    )?;
    let check = [
        l.t("Prüfpunkt", "Verifica"),
        l.t("Angabe", "Dato"),
        l.t("Ergebnis", "Esito"),
    ];
    let cols = [260., 147., 110.];
    for entry in items {
        b.page(entry.kind.name(l));
        if example {
            b.para(
                l.t(
                    "Fiktives Beispiel. Nicht zur Einreichung bestimmt.",
                    "Esempio fittizio. Non presentare.",
                ),
                AMBER,
            );
        }
        b.para(l.t("Das Formular bleibt unsigniert. Angaben, Belege und Zuständigkeit vor dem Versand prüfen.","Il modulo resta senza firma. Prima dell’invio verificare dati, documenti e competenze."),SLATE);
        if let Some(file) = &entry.file {
            b.para(
                &format!(
                    "{file}    /    {}    {}",
                    entry.widgets.len(),
                    l.t("Einträge", "voci")
                ),
                PET,
            );
        } else {
            b.para(
                l.t(
                    "Keine Formularkopie erstellt. Original und Angaben prüfen.",
                    "Copia non creata. Verificare originale e dati.",
                ),
                AMBER,
            );
        }
        if let Some(q) = &entry.review.dates {
            let head = [
                l.t("Ausstellung", "Emissione"),
                l.t("Frühester Versand", "Primo invio"),
                l.t("Ablauf", "Scadenza"),
                l.t("Versand geplant", "Invio previsto"),
            ];
            let w = [120., 145., 120., 132.];
            b.row(&head, &w, true);
            b.row(
                &[
                    &q.issued,
                    &q.earliest,
                    &q.expiry,
                    q.planned.as_deref().unwrap_or("–"),
                ],
                &w,
                false,
            );
        }
        if let Some(c) = &entry.review.concrete {
            let head = [
                l.t("Betonsorte", "Calcestruzzo"),
                "m³",
                "kg/m³",
                "%",
                "kg",
                l.t("Recycling kg", "Riciclato kg"),
            ];
            let w = [158., 63., 67., 53., 83., 93.];
            let n = |q: Option<f64>| q.map(|v| format!("{v:.3}")).unwrap_or_else(|| "–".into());
            b.row(&head, &w, true);
            for r in &c.rows {
                b.wrapped_row(
                    &head,
                    &w,
                    &[
                        &format!("{} · {}", r.row, r.name),
                        &n(r.volume),
                        &n(r.density),
                        &n(r.share),
                        &n(r.mass),
                        &n(r.recycled),
                    ],
                    0.,
                );
            }
            b.wrapped_row(
                &head,
                &w,
                &[
                    l.t("Gesamt", "Totale"),
                    "",
                    "",
                    &n(c.share),
                    &n(c.mass),
                    &n(c.recycled),
                ],
                0.,
            );
            b.para(l.t("Die Masse jeder Sorte ergibt sich aus Volumen mal Dichte. Der Anteil bezieht sich auf die Summe der Massen. Fertigteile separat prüfen.","La massa di ciascun tipo si ottiene dal volume per la densità. La quota si riferisce alla somma delle masse. Verificare a parte i prefabbricati."),SLATE);
        }
        b.space(84.);
        b.sub(&format!(
            "{}   /   {}",
            l.t("Prüfung", "Verifica"),
            entry.kind.source()
        ));
        b.row(&check, &cols, true);
        for q in &entry.review.checks {
            b.wrapped_row(
                &check,
                &cols,
                &[q.label(l), &q.value, q.outcome.label(l)],
                0.,
            );
        }
        b.para(l.t("Quellen und Prüfsummen in Zusatzformulare.json. Unterschriften und Versand bleiben bei den Beteiligten.","Fonti e impronte digitali in Zusatzformulare.json. Firma e invio restano a cura degli interessati."),SLATE);
    }
    b.finish()
}
