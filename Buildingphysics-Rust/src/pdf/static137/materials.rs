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
    if let Some(scores) = s.contributions(review.products.as_ref()) {
        contributions(b, l, s, &scores);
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

fn contributions(
    b: &mut Book,
    l: Lang,
    balance: &kh::materials::Balance,
    s: &kh::materials::Contributions,
) {
    b.page(l.t(
        "Nature   /   Beiträge zum ICC",
        "Nature   /   Contributi all’ICC",
    ));
    let n = |x| l.num(x, 2);
    b.sub(&format!("{}   /   {} m²", s.title(l), l.num(s.net, 4)));
    b.para(l.t("Rechenkontrolle über 100 Jahre je m² beheizter Nettofläche. Die Produktnachweise und die Vollständigkeit des Aufbaus sind gesondert zu prüfen.","Controllo di calcolo su 100 anni per m² di superficie netta riscaldata. Verificare a parte i documenti dei prodotti e la completezza della stratigrafia."),AMBER);
    b.para(
        &format!(
            "Nature L26   PENRT  {}    /    L28   GWP  {}    /    L30   AP  {}",
            n(s.indices[0]),
            n(s.indices[1]),
            n(s.indices[2])
        ),
        SLATE,
    );
    b.para(
        &format!(
            "{}  {}    /    {}  {}    /    {}  {}",
            l.t("Beiträge", "Contributi"),
            n(s.gross),
            l.t("Konstanten", "Costanti"),
            n(kh::materials::ICC_OFFSET),
            l.t("Mittelwert", "Media"),
            l.num(s.gross + kh::materials::ICC_OFFSET, 4)
        ),
        SLATE,
    );
    b.para(
        &format!(
            "L34   {}  {}    /    K49   Bonus  {}    /    L53   ICC {}",
            l.t("Vor Bonus", "Prima del bonus"),
            l.num(s.before_bonus, 0),
            l.num(s.bonus, 4),
            l.num(s.icc, 0)
        ),
        DARK,
    );
    b.para(l.t("Die Rechnung streicht Nachkommastellen zuerst am Mittelwert und danach an der Summe mit dem Bonus. Die Einzelbeiträge bleiben bis zur Ausgabe ungerundet.","Il calcolo tronca prima la media, poi la somma con il bonus. I contributi dei singoli prodotti restano senza arrotondamento fino alla visualizzazione."),SLATE);
    b.sub(l.t("Beiträge nach Produkt", "Contributi per prodotto"));
    b.para(l.t("GWP in kg CO₂e, AP in kg SO₂e, PENRT in MJ für das gesamte Gebäude. Die letzten drei Spalten zeigen die Punkte aus Herstellung, Ersatz und beiden zusammen.","GWP in kg CO₂e, AP in kg SO₂e e PENRT in MJ per l’intero edificio. Le ultime tre colonne riportano i punti per produzione, sostituzioni e somma di entrambe."),SLATE);
    let head = [
        l.t("Produkt", "Prodotto"),
        l.t("Anz.", "N."),
        "GWP",
        "AP",
        "PENRT",
        "A1–A3",
        l.t("Ersatz", "Ricambi"),
        "100 a",
    ];
    let cols = [84., 36., 76., 59., 84., 60., 60., 58.];
    b.row(&head, &cols, true);
    for g in &s.groups {
        b.wrapped_row(
            &head,
            &cols,
            &[
                &g.product,
                &g.members.len().to_string(),
                &n(g.lifecycle.gwp),
                &l.num(g.lifecycle.ap, 3),
                &n(g.lifecycle.penrt),
                &n(g.first),
                &n(g.points - g.first),
                &n(g.points),
            ],
            0.,
        );
    }
    b.para(l.t("Beitrag je Produkt = (PENRT / 20 + GWP + 200 × AP) / (3 × Nettofläche). Konstanten und Bonus gelten einmal für das Gebäude. Der Austausch hängt von der angesetzten Nutzungsdauer ab.","Contributo per prodotto = (PENRT / 20 + GWP + 200 × AP) / (3 × superficie netta). Costanti e bonus valgono una volta per l’edificio. Le sostituzioni dipendono dalla vita utile applicata."),SLATE);
    let mut ranked = balance
        .entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| Some((i, e, e.lifecycle?.contribution(s.net)?)))
        .collect::<Vec<_>>();
    ranked.sort_by(|a, b| b.2.total_cmp(&a.2));
    b.space(107.);
    b.sub(l.t("Größte Einzelbeiträge", "Contributi principali"));
    let fields = [
        l.t("Pos.", "N."),
        l.t("Produkt", "Prodotto"),
        l.t("Material", "Materiale"),
        l.t("Ort", "Posizione"),
        l.t("Punkte", "Punti"),
    ];
    let col = [37., 83., 182., 151., 64.];
    b.row(&fields, &col, true);
    for (i, e, weight) in ranked.into_iter().take(3) {
        let name = if e.name.is_empty() {
            e.part.title(l)
        } else {
            &e.name
        };
        b.wrapped_row(
            &fields,
            &col,
            &[
                &(i + 1).to_string(),
                &e.product,
                name,
                &e.location,
                &n(weight),
            ],
            0.,
        );
    }
    b.para(
        "Umweltbeitraege.csv    /    Umweltbilanz.csv    /    Nature § 2",
        SLATE,
    );
}
