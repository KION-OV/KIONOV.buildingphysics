//! Nature §3. Unrounded ratio, workbook result and missing documents are separate.
use super::*;
use kh::review::{
    Outcome, Review,
    water::{self, Balance},
};

pub(super) fn append(b: &mut Book, review: &Review, l: Lang) {
    let Some(w) = review.water.as_ref() else {
        return;
    };
    let n = |q: Option<f64>, digits| q.map(|v| l.num(v, digits)).unwrap_or_else(|| "–".into());
    let tint = |s| if s == Outcome::Met { SLATE } else { AMBER };
    b.page(l.t("Nature · Wasserbilanz", "Nature · Bilancio idrico"));
    b.sub(&format!(
        "ProCasaClima {} %   /   WKW ≥ 30 %   /   {}",
        n(w.displayed_pct, 2),
        w.index().label(l)
    ));
    b.para(
        &format!(
            "{} {} %     ·     Wkw-idrico I79 / J79     ·     {} / {} m³/a",
            l.t("Aus den Jahressummen", "Dai totali annui"),
            n(w.improvement_pct, 4),
            n(w.n("I79"), 4),
            n(w.n("J79"), 4)
        ),
        tint(w.index()),
    );
    if w.rounded_limit() {
        b.para(
            l.t(
                "Die Rundung berührt den Grenzwert. Das Ergebnis mit der Agentur klären.",
                "L’arrotondamento incide sulla soglia. Chiarire il risultato con l’Agenzia.",
            ),
            AMBER,
        );
    }
    b.para(
        &format!(
            "{}   ·   {} d/a    ·    {} {}    ·    {} %    ·    {} mm/a    ·    {} {} m³",
            water::use_label(w.use_kind, l),
            n(w.n("I41"), 0),
            n(w.n("I40"), 2),
            l.t("Personen", "persone"),
            n(w.n("I42").map(|v| 100. * v), 2),
            n(w.n("I45"), 1),
            l.t("Speicher", "Accumulo"),
            n(w.n("I46"), 2)
        ),
        if w.use_data() == Outcome::Met {
            tint(w.days())
        } else {
            AMBER
        },
    );
    if w.days() != Outcome::Met && (w.dwelling || w.use_kind == 4) {
        b.para(
            l.t(
                "Wohnnutzung nach Abschnitt 3.2 mit 350 Tagen ansetzen.",
                "Per l’uso residenziale inserire 350 giorni secondo il punto 3.2.",
            ),
            AMBER,
        );
    }
    let head = [
        l.t("Menge", "Quantità"),
        "Nature",
        "Standard",
        l.t("Einheit", "Unità"),
        "Wkw-idrico",
    ];
    let cols = [185., 80., 80., 80., 92.];
    b.row(&head, &cols, true);
    for row in water::ITEMS {
        let paired = !(64..=68).contains(&row);
        let source = if paired {
            format!("I{row} · J{row}")
        } else {
            format!("I{row}")
        };
        b.wrapped_row(
            &head,
            &cols,
            &[
                water::item_label(row, l),
                &n(w.n(&format!("I{row}")), 3),
                &n(w.n(&format!("J{row}")), 3),
                if row == 80 { "l/(p d)" } else { "m³/a" },
                &source,
            ],
            0.,
        );
    }
    b.space(68.);
    b.sub(&format!(
        "{} {} / {}   ·    {}",
        l.t("Kontrollen", "Controlli"),
        w.checks.iter().filter(|v| v.equal).count(),
        w.checks.len(),
        "Wasserbilanz.csv"
    ));
    for c in w.checks.iter().filter(|c| !c.equal) {
        b.para(
            &format!(
                "{}   ·   {} ≠ {}",
                c.cell,
                n(c.actual, 5),
                n(Some(c.expected), 5)
            ),
            AMBER,
        );
    }
    if !w.errors.is_empty() || !w.unused.is_empty() {
        b.para(
            &format!(
                "{} {}   ·    {} {:?}",
                l.t("Rechenfehler", "Errori"),
                w.errors.len(),
                l.t("Zuordnung prüfen", "Verificare assegnazioni"),
                w.unused
            ),
            AMBER,
        );
    }
    b.para(l.t("Die Wasserbilanz kann dieselbe Wassermenge bei Bedarf und Entsorgung berücksichtigen. Der Gesamtindex ist kein Zählerstand. Die einzelnen Werte stehen in Wasserbilanz.csv.",
        "Lo stesso volume può concorrere al fabbisogno e allo smaltimento. L’indice complessivo non indica la lettura di un contatore. Valori dettagliati in Wasserbilanz.csv."),SLATE);
    b.page(l.t(
        "Nature · Grundstück und Sanitärdaten",
        "Nature · Lotto e sanitari",
    ));
    b.sub(&format!(
        "{} {} m²    /    {} {} m²    /    {} %",
        l.t("Grundstück", "Lotto"),
        n(w.n("I6"), 4),
        l.t("Versiegelt", "Impermeabile"),
        n(w.n("I7"), 4),
        n(w.n("I8").map(|v| v * 100.), 2)
    ));
    b.para(l.t("Horizontale Projektion der dem Regen ausgesetzten Flächen. Den Grundstücksplan mit Befestigungen und Flächen in m² beilegen.",
        "Proiezione orizzontale delle superfici esposte alla pioggia. Allegare la planimetria con pavimentazioni e superfici in m²."),tint(w.site_state()));
    let head = [
        "ID",
        l.t("Befestigung", "Superficie"),
        l.t("Ablauf", "Deflusso"),
        "m²",
        "ψ",
        l.t("Versiegelt m²", "Imp. m²"),
        l.t("Prüfung", "Verifica"),
    ];
    let cols = [26., 110., 108., 55., 34., 84., 100.];
    b.row(&head, &cols, true);
    for q in &w.surfaces {
        let mut name = water::site_label(q.kind, l).to_owned();
        if let Some(depth) = q.depth_cm {
            name.push_str(&format!(" · {} cm", l.num(depth, 2)));
        }
        b.wrapped_row(
            &head,
            &cols,
            &[
                &q.row.to_string(),
                &name,
                water::route_label(q.route, l),
                &n(q.area, 4),
                &n(q.factor, 2),
                &n(q.sealed, 4),
                q.state.label(l),
            ],
            0.,
        );
    }
    fixtures(b, w, review, l);
    b.para(l.t("Nature 2026 § 3 · Tabellen 2 und 3. Beim WC gilt die Wassermenge pro Vollspülung. Für jedes installierte Produkt das technische Datenblatt prüfen. Die Angaben sind bis zur Prüfung vorläufig.",
        "Nature 2026 § 3 · Tabelle 2 e 3. Per il WC vale il volume dello scarico completo. Verificare la scheda tecnica di ogni prodotto installato. Dati provvisori fino alla verifica."),AMBER);
}
fn fixtures(b: &mut Book, w: &Balance, review: &Review, l: Lang) {
    b.space(120.);
    b.sub(l.t(
        "Sanitärobjekte und Produktangaben",
        "Apparecchi sanitari e dati di prodotto",
    ));
    let head = [
        "ID",
        l.t("Objekt", "Sanitario"),
        l.t("Produkt", "Prodotto"),
        l.t("Einheit", "Unità"),
        l.t("Ansatz", "Calcolo"),
        l.t("Angabe", "Dato"),
        l.t("Prüfung", "Verifica"),
        l.t("Beleg", "Prova"),
    ];
    let cols = [24., 74., 86., 59., 44., 47., 82., 101.];
    b.row(&head, &cols, true);
    let n = |q: Option<f64>| q.map(|v| l.num(v, 2)).unwrap_or_else(|| "–".into());
    for q in &w.fixtures {
        let d = q.declaration.as_ref().filter(|d| d.kind == q.kind);
        let proof = review
            .checks
            .iter()
            .find(|c| c.id == q.proof())
            .map(|c| c.outcome.label(l))
            .unwrap_or("–");
        let mut name = d.map(|v| v.name.to_owned()).unwrap_or_default();
        if let Some(dual) = d.and_then(|v| v.dual) {
            name.push_str(if dual {
                l.t(" · Zwei Mengen", " · Doppio tasto")
            } else {
                l.t(" · Eine Menge", " · Tasto singolo")
            });
        }
        b.wrapped_row(
            &head,
            &cols,
            &[
                &q.row.to_string(),
                &format!(
                    "{} × {}",
                    q.count.map(|v| l.num(v, 0)).unwrap_or_else(|| "–".into()),
                    water::fixture_label(q.kind, l)
                ),
                &name,
                if q.kind == 5 { "l" } else { q.unit(l) },
                &n(q.limit),
                &n(d.and_then(|d| d.rate)),
                q.product.label(l),
                proof,
            ],
            0.,
        );
    }
}
