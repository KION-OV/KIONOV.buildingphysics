use super::*;
pub(super) fn append(b: &mut Book, review: &kh::review::Review, l: Lang) {
    let Some(s) = review.materials.as_ref() else {
        return;
    };
    if !review
        .checks
        .iter()
        .any(|v| matches!(v.id.as_str(), "lca-materials" | "nature-quantities"))
        && !s
            .entries
            .iter()
            .any(|v| v.complete() || !v.source.is_empty())
    {
        return;
    }
    b.page(l.t(
        "Ökobilanz   /   Thermische Hülle",
        "Bilancio ambientale   /   Involucro",
    ));
    let n = |q| number(l, q);
    let qty = |q: Option<f64>| q.map(|v| l.num(v, 4)).unwrap_or_else(|| "–".into());
    let count = s.checks.iter().filter(|q| q.equal).count();
    b.para(
        &format!(
            "{}  {} / {}   ·   {}  {}   ·   {}  {}",
            l.t("Übereinstimmungen", "Corrispondenze"),
            count,
            s.checks.len(),
            l.t("Positionen", "Voci"),
            s.entries.len(),
            l.t("Fehlende Datensätze", "Dati mancanti"),
            s.missing().len()
        ),
        if s.verified() { SLATE } else { AMBER },
    );
    if !s.verified() {
        b.para(l.t("Die Mengenrechnung ist offen. Teilwerte der Vorlage gelten nicht als vollständige Bilanz.","Computo da completare. I risultati parziali del modello non attestano un bilancio completo."),AMBER);
    }
    for p in &s.problems {
        if p == "manual-envelope" {
            b.para(
                l.t(
                    "Manuelle Hülle. Keine unabhängige Mengenrechnung aus dem Modell.",
                    "Involucro manuale. Computo indipendente dal modello non disponibile.",
                ),
                AMBER,
            );
        } else {
            b.para(p, AMBER);
        }
    }
    b.para(
        &format!(
            "{}  {} m²    /    {}  {} m²    /    {}  {} m²",
            l.t("Hülle", "Involucro"),
            qty(s.envelope),
            l.t("Opak", "Opaca"),
            qty(s.opaque),
            l.t("Öffnungen", "Aperture"),
            qty(s.openings)
        ),
        SLATE,
    );
    b.para(
        &format!(
            "{}  {} m²    /    {}  {} kg CO₂e/m²",
            l.t(
                "Beheizte Nettogeschossfläche",
                "Superficie netta riscaldata"
            ),
            qty(s.heated),
            l.t("GWP in 100 Jahren", "GWP in 100 anni"),
            n(s.specific)
        ),
        SLATE,
    );
    let h = [
        l.t("Indikator", "Indicatore"),
        l.t("Einheit", "Unità"),
        "Nature",
        l.t("Mengen", "Computo"),
        "1.3.7",
        "Δ",
    ];
    let cols = [147., 69., 49., 90., 90., 72.];
    b.row(&h, &cols, true);
    for c in &s.checks {
        let d = c.expected.zip(c.actual).map(|(a, b)| a - b);
        let diff = if c.equal {
            "=".into()
        } else if let Some(v) = d {
            format!("{v:.3e}")
        } else {
            "–".into()
        };
        b.wrapped_row(
            &h,
            &cols,
            &[
                c.title(l),
                c.unit(),
                &c.cell,
                &qty(c.expected),
                &qty(c.actual),
                &diff,
            ],
            0.,
        );
    }
    b.para(l.t("Mengenrechnung aus den zugeordneten Schichten und Öffnungsmaßen. Die Spalte 1.3.7 zeigt die lokal berechneten Felder. Für die neu gerechnete Excel-Datei gilt der separate Abgleich.","Computo da strati assegnati e dimensioni delle aperture. La colonna 1.3.7 mostra le celle calcolate localmente. Il file ricalcolato in Excel ha un confronto dedicato."),SLATE);
    b.sub(l.t("Austausch über 100 Jahre", "Sostituzioni in 100 anni"));
    b.para(l.t("Herstellung A1–A3 und Ersatz vor Ende des Bezugszeitraums. Bei opaken Schichten geht der GWP-Prozesswert für den Ersatz ein. Das gesamte Fenster folgt der Lebensdauer des Glases.","Produzione A1–A3 e sostituzioni prima della scadenza. Per la sostituzione degli strati opachi si usa il GWP di processo. L’intera finestra segue la durata del vetro."),SLATE);
    if s.grouped() > 0 {
        b.para(
            &format!(
                "{}  {} kg CO₂e/m²   /   {}  {} kg CO₂e",
                l.t(
                    "Sensitivität bei getrenntem Austausch",
                    "Sensibilità per sostituzioni separate"
                ),
                n(s.separate_specific),
                l.t("Differenz im Gebäude", "Differenza nell’edificio"),
                n(s.separate.zip(s.lifecycle).map(|(x, y)| x.gwp - y.gwp))
            ),
            AMBER,
        );
    }
    b.para(l.t("Nature 2026, 2.3–2.5   /   DLH 6/2025, Anlage 3, Nr. 5. Vollständigkeit des Aufbaus und Eignung der Produktnachweise getrennt prüfen.","Nature 2026, 2.3–2.5   /   DPP 6/2025, allegato 3, n. 5. Verificare a parte completezza della stratigrafia e idoneità dei documenti di prodotto."),SLATE);
    if s.entries.is_empty() {
        return;
    }
    b.page(l.t(
        "Ökobilanz   /   Mengen und Ersatz",
        "Bilancio ambientale   /   Computo e sostituzioni",
    ));
    b.para(l.t("Dauer in Jahren laut Angabe und in der Rechnung. Ersatz zählt nur die Erneuerungen. GWP in kg CO₂e für Herstellung und Gesamtzeitraum je Position.","Vita utile dichiarata e applicata in anni. Si contano solo le sostituzioni. GWP in kg CO₂e per produzione e periodo totale di ogni voce."),SLATE);
    b.para("Umweltflaechen.csv    /    Umweltbilanz.csv    /    Umweltvergleich.csv    /    Umweltdaten.csv",SLATE);
    let h = [
        l.t("Ort", "Posizione"),
        l.t("Material", "Materiale"),
        l.t("Menge", "Quantità"),
        l.t("Dauer", "Durata"),
        l.t("Ersatz", "Ricambi"),
        "A1–A3",
        "100 a",
    ];
    let cols = [84., 118., 76., 59., 44., 67., 69.];
    b.row(&h, &cols, true);
    for q in &s.entries {
        let dur = |v: Option<f64>| {
            v.map(|d| l.num(d, if d.fract() == 0. { 0 } else { 2 }))
                .unwrap_or_else(|| "–".into())
        };
        let y = format!("{} / {}", dur(q.declared_years), dur(q.applied_years));
        let product = format!(
            "{} · {}",
            q.product,
            if q.name.is_empty() {
                q.part.title(l)
            } else {
                &q.name
            }
        );
        b.wrapped_row(
            &h,
            &cols,
            &[
                &q.location,
                &product,
                &format!("{} {}", l.num(q.quantity, 3), q.unit),
                &y,
                &dur(q.replacements.map(f64::from)),
                &n(q.production.map(|a| a.gwp)),
                &n(q.lifecycle.map(|a| a.gwp)),
            ],
            0.,
        );
    }
}
