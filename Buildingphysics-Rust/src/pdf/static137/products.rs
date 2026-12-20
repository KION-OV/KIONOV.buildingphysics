//! Product statements are kept distinct from the numerical score of the workbook.
use super::*;
use kh::review::products::{self as pm, Certificate, Summary, Survey};
pub(super) fn append(b: &mut Book, audit: &Survey, summary: Option<&Summary>, l: Lang) {
    let Some(s) = summary else { return };
    if s.score("L53").is_none()
        && audit.empty()
        && s.applied() == 0
        && s.unmapped.is_empty()
        && s.unused.is_empty()
    {
        return;
    }
    b.page(l.t(
        "Nature   /   Produkte und Punkte",
        "Nature   /   Prodotti e punteggio",
    ));
    let (done, total) = s.evidence();
    b.para(
        &format!(
            "{}  {}    /    {}  {}    /    {}  {done} / {total}",
            l.t("Produkte", "Prodotti"),
            s.positions.len(),
            l.t("Zu prüfen", "Da verificare"),
            s.pending(),
            l.t("Produktbelege", "Allegati del prodotto")
        ),
        SLATE,
    );
    if s.pending() > 0 || s.status() != Outcome::Met {
        b.para(l.t("Vorläufiges Ergebnis. Offene Produktangaben und Belege vor Einreichung prüfen.","Risultato provvisorio. Verificare dati di prodotto e allegati mancanti prima della consegna."),AMBER);
    }
    let h = [
        l.t("ICC in Punkten", "ICC in punti"),
        l.t("Herstellung", "Costruzione"),
        l.t("100 Jahre", "100 anni"),
        l.t("Blatt Nature", "Foglio Nature"),
    ];
    let cols = [214., 94., 90., 119.];
    b.row(&h, &cols, true);
    let n = |k| number(l, s.score(k));
    for (title, c, d, id) in [
        (
            l.t("Vor Bonus", "Prima dei bonus"),
            "K34",
            "L34",
            "K34 / L34",
        ),
        (
            l.t("Ökologische Zertifizierung", "Certificazione ecologica"),
            "K43",
            "K43",
            "K43",
        ),
        (
            l.t("Regionale Herkunft", "Provenienza regionale"),
            "K47",
            "K47",
            "K47",
        ),
        (
            l.t(
                "Anrechnung · max. 100 Punkte",
                "Bonus applicato · max. 100 punti",
            ),
            "K49",
            "K49",
            "K49",
        ),
        (
            l.t("Endwert", "Punteggio finale"),
            "K53",
            "L53",
            "K53 / L53",
        ),
    ] {
        b.wrapped_row(&h, &cols, &[title, &n(c), &n(d), id], 0.);
    }
    b.para(
        &format!(
            "{}  250    /    {}  {}",
            l.t("Grenze über 100 Jahre", "Limite su 100 anni"),
            l.t("Endwert", "Punteggio finale"),
            n("L53")
        ),
        if s.score("L53").is_some_and(|q| q <= 250.) {
            SLATE
        } else {
            AMBER
        },
    );
    b.para(l.t("ProCasaClima 1.3.7 streicht beim Lebenszyklus die Nachkommastellen vor und nach dem Bonus.","Nel ciclo di vita ProCasaClima 1.3.7 elimina i decimali prima e dopo il bonus."), SLATE);
    if s.capped {
        b.para(
            l.t(
                "Der Bonus wurde auf 100 Punkte begrenzt.",
                "Bonus limitato a 100 punti.",
            ),
            SLATE,
        );
    }
    if !s.reconciled {
        b.para(
            l.t(
                "Punktsumme oder Endwert prüfen.",
                "Verificare il totale dei punti e il valore finale.",
            ),
            AMBER,
        );
    }
    let h = [
        l.t("Zuordnung", "Assegnazione"),
        l.t("Produkte", "Prodotti"),
        l.t("Einsätze", "Utilizzi"),
        l.t("Blatt Nature", "Foglio Nature"),
        l.t("Fläche m²", "Area m²"),
        l.t("Punkte", "Punti"),
    ];
    let cols = [108., 68., 71., 100., 90., 80.];
    b.row(&h, &cols, true);
    for (title, count, id, q) in [
        (
            l.t("Zertifiziert", "Certificati"),
            s.certificates(),
            "K41",
            s.tally.as_ref().map(|t| &t.certified),
        ),
        (
            l.t("Regional", "Regionali"),
            s.regional(),
            "K45",
            s.tally.as_ref().map(|t| &t.regional),
        ),
    ] {
        let value = s
            .score(id)
            .map(|d| l.num(d, 0))
            .unwrap_or_else(|| "–".into());
        let uses = q.map(|v| v.count.to_string()).unwrap_or_else(|| "–".into());
        let area = q.map(|v| l.num(v.area, 4)).unwrap_or_else(|| "–".into());
        b.wrapped_row(
            &h,
            &cols,
            &[
                title,
                &count.to_string(),
                &uses,
                &format!("{value}   ·   {id}"),
                &area,
                &number(l, q.map(|v| v.points)),
            ],
            0.,
        );
    }
    if let Some(t) = &s.tally {
        let state = if t.equal {
            l.t("Übereinstimmung", "Corrispondenza")
        } else {
            l.t("Abweichung", "Differenza")
        };
        b.para(
            &format!(
                "{}  {} m²   /   {}  {} P   /   {state}",
                l.t("Hülle", "Involucro"),
                l.num(t.envelope, 4),
                l.t("Flächenkontrolle", "Verifica aree"),
                l.num(t.total, 2)
            ),
            if t.equal { SLATE } else { AMBER },
        );
        b.para(l.t("Je markierter Hauptschicht zählt jede Hüllfläche einmal. Glas und Rahmen zählen mit ihrer jeweiligen Fläche. Alle Markierungen stehen in Nature-Bonusflaechen.csv.","Ogni strato principale contrassegnato conta una volta per superficie. Vetro e telaio incidono per le rispettive aree. Dettaglio in Nature-Bonusflaechen.csv."),SLATE);
        if t.secondary() > 0 {
            b.para(pm::issue("secondary", l), SLATE);
        }
    } else if s.applied() > 0 {
        b.para(
            l.t(
                "Flächenkontrolle offen.",
                "Verifica delle superfici da completare.",
            ),
            AMBER,
        );
    }
    for key in s.unmapped.iter().chain(&s.unused) {
        b.para(
            &format!(
                "{}   {key}",
                l.t("Zuordnung prüfen", "Verificare assegnazione")
            ),
            AMBER,
        );
    }
    b.sub(l.t("Anforderungen an das Gebäude", "Requisiti dell’edificio"));
    let h = [
        l.t("Abschnitt", "Sezione"),
        l.t("Prüfung", "Verifica"),
        l.t("Ergebnis", "Esito"),
    ];
    let cols = [69., 348., 100.];
    b.row(&h, &cols, true);
    for test in &s.tests {
        let k = test.requirement;
        b.wrapped_row(
            &h,
            &cols,
            &[k.article(), k.title(l), test.outcome.label(l)],
            0.,
        );
    }
    b.para(
        "Nature-Produkte.csv    /    Nature-Belege.csv    /    Nature-Punkte.csv",
        SLATE,
    );
    let claims = s
        .positions
        .iter()
        .filter(|q| q.has_bonus() || !q.documents.is_empty())
        .collect::<Vec<_>>();
    if claims.is_empty() {
        return;
    }
    b.page(l.t(
        "Nature   /   Produktnachweise",
        "Nature   /   Documenti dei prodotti",
    ));
    b.para(l.t("Die Liste enthält EPD und beantragte Bonuspunkte. Bei jeder Zuordnung den aktuellen Planstand und die inhaltliche Eignung der Belege prüfen.","L’elenco include EPD e richieste di bonus. Verificare la revisione del progetto e l’idoneità dei documenti per ogni associazione."),SLATE);
    for p in claims {
        let d = audit.products.get(&p.key).cloned().unwrap_or_default();
        let rows = p.documents.len()
            + p.issues.len()
            + usize::from(d.origin.epd())
            + usize::from(d.certificate != Certificate::None || !p.certificate.is_empty())
            + usize::from(d.regional || !p.regional.is_empty());
        b.space(65. + rows as f32 * 23.);
        let h = [
            l.t("Produkt", "Prodotto"),
            l.t("Angaben", "Dati"),
            l.t("Prüfung", "Verifica"),
        ];
        let cols = [161., 238., 118.];
        b.row(&h, &cols, true);
        b.wrapped_row(&h, &cols, &[&p.title(l), &p.key, p.outcome().label(l)], 0.);
        if d.origin.epd() {
            b.wrapped_row(
                &h,
                &cols,
                &[
                    d.origin.name(l),
                    &format!("{} – {}", d.issued, d.expires),
                    &d.reference,
                ],
                0.,
            );
        }
        if d.certificate != Certificate::None || !p.certificate.is_empty() {
            b.wrapped_row(
                &h,
                &cols,
                &[
                    d.certificate.name(l),
                    &d.certification,
                    &p.certificate.join("   "),
                ],
                0.,
            );
        }
        if d.regional || !p.regional.is_empty() {
            let sites = d
                .material
                .sites(l)
                .iter()
                .zip(d.distances)
                .map(|(name, v)| format!("{name}  {} km", number(l, v)))
                .collect::<Vec<_>>()
                .join("   /   ");
            b.wrapped_row(
                &h,
                &cols,
                &[
                    &format!(
                        "{}   ·   {} km",
                        d.material.name(l),
                        number(l, d.material.limit())
                    ),
                    &sites,
                    &p.regional.join("   "),
                ],
                0.,
            );
        }
        for item in &p.documents {
            let status = if item.unavailable > 0 {
                l.t("Datei prüfen", "Verifica file")
            } else if item.current > 0 {
                l.t("Prüfen", "Verificare")
            } else if item.previous > 0 {
                l.t("Anderer Stand", "Altra revisione")
            } else {
                l.t("Fehlt", "Mancante")
            };
            let counts = format!(
                "{}  {}    /    {}  {}",
                l.t("Aktuell", "Attuali"),
                item.current,
                l.t("Anderer Stand", "Altra revisione"),
                item.previous
            );
            b.wrapped_row(&h, &cols, &[item.kind.name(l), &counts, status], 0.);
        }
        for (k, v) in &p.issues {
            b.wrapped_row(
                &h,
                &cols,
                &[l.t("Hinweis", "Avviso"), pm::issue(k, l), v.label(l)],
                0.,
            );
        }
    }
}
