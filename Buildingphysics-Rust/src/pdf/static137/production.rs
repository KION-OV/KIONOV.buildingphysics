use super::*;
use kh::{
    COOL, HEAT,
    production::{Balance, Pair, Status},
};

fn capacity(b: &mut Book, q: &Balance, l: Lang) {
    if q.limits.is_empty() {
        return;
    }
    b.page(l.t(
        "Kühlleistung im Monatsmodell",
        "Potenza frigorifera nel calcolo mensile",
    ));
    b.sub(q.cooling_title(l));
    b.para(l.t("Die Obergrenze der Hauptanlage ergibt sich aus der Leistung, dem Faktor und den Stunden in Spalte N des Monatsblatts. Sie beschreibt die maximal verfügbare Kälte vor Begrenzung auf Bedarf und Deckungsanteil.",
        "Il limite dell’impianto principale deriva dalla potenza, dal fattore e dalle ore in colonna N del foglio mensile. Indica il massimo prima dei limiti legati al fabbisogno e alla quota di copertura."),SLATE);
    let mut trial = None;
    let mut zero = false;
    for (side, title) in [
        (false, l.t("Standort", "Località")),
        (true, l.t("Vergleichsklima", "Clima di confronto")),
    ] {
        let first = (4..=8).find_map(|i| q.capacity(side, i));
        let Some(first) = first else {
            b.sub(title);
            b.para(
                l.t(
                    "Monatsgrenzen nicht prüfbar.",
                    "Limiti mensili non verificabili.",
                ),
                AMBER,
            );
            continue;
        };
        let start = if side { 180 } else { 162 };
        let caption = format!(
            "{title}   /   {} × {} × N   /   {}{start}–{}{}",
            first.cell,
            first.factor_column,
            first.limit_column,
            first.limit_column,
            start + 4
        );
        b.sub(&caption);
        let cols = [40., 43., 50., 52., 66., 71., 68., 62., 65.];
        let h = [
            l.t("Monat", "Mese"),
            "N h",
            "kW",
            l.t("Faktor", "Fattore"),
            l.t("Bedarf", "Fabbisogno"),
            l.t("Grenze", "Limite"),
            l.t("Erzeugt", "Prodotto"),
            l.t("Offen", "Scoperto"),
            l.t("Probe kW", "Prova kW"),
        ];
        b.row(&h, &cols, true);
        for i in 4..=8 {
            let m = format!("{:02}", i + 1);
            let Some(cap) = q.capacity(side, i) else {
                b.row(&[&m, "–", "–", "–", "–", "–", "–", "–", "–"], &cols, false);
                continue;
            };
            let candidate = cap
                .trial_kw
                .map(|x| l.num(x, 2))
                .unwrap_or_else(|| "–".to_string());
            b.row(
                &[
                    &m,
                    &l.num(cap.hours, 1),
                    &l.num(cap.power, 3),
                    &l.num(cap.factor, 3),
                    &l.num(cap.demand, 2),
                    &l.num(cap.available, 2),
                    &l.num(cap.delivered, 2),
                    &cap.residual(l),
                    &candidate,
                ],
                &cols,
                false,
            );
            if cap.hours == 0. && cap.missing > 1e-6 {
                zero = true;
            }
            if cap.trial_kw.is_some() && trial.is_none() {
                trial = Some(cap);
            }
        }
    }
    b.para(l.t("Bedarf, Grenze, erzeugte Kälte der Hauptanlage und Fehlmenge in kWh. Die Stunden sind Rechenwerte. Zusatzanlagen und verfügbare Solarwärme können die Deckung verändern.",
        "Fabbisogno, limite, produzione principale e quota scoperta in kWh. Le ore sono dati di calcolo. L’integrazione e il calore solare disponibile possono cambiare la copertura."),SLATE);
    if let Some(cap) = trial {
        b.sub(l.t("Rechenprobe J42", "Prova J42"));
        b.para(cap.explanation(l), SLATE);
    }
    if zero {
        b.para(
            l.t(
                "Bei null Stunden reicht eine höhere Leistung allein nicht aus.",
                "Con zero ore il solo aumento della potenza non basta.",
            ),
            AMBER,
        );
    }
    b.para("Kaelteleistung.csv", PET);
}

fn pairs(b: &mut Book, l: Lang, rows: Vec<Pair>) {
    let headers = [
        l.t("Jahreswerte", "Valori annui"),
        l.t("Einheit", "Unità"),
        l.t("Standort", "Località"),
        l.t("Vergleichsklima", "Clima di confronto"),
    ];
    let cols = [228., 67., 111., 111.];
    b.row(&headers, &cols, true);
    for (label, unit, a, d) in rows {
        let n = |q: Option<f64>| {
            q.map(|x| l.num(x, if unit.is_empty() { 4 } else { 2 }))
                .unwrap_or_else(|| "–".into())
        };
        b.wrapped_row(&headers, &cols, &[label, unit, &n(a), &n(d)], 0.);
    }
}
pub(super) fn append(b: &mut Book, report: Option<&Balance>, l: Lang) {
    let Some(q) = report else { return };
    let x = &q.lighting;
    let n = |v| number(l, v);
    b.page(l.t(
        "Beleuchtung   /   Strombedarf",
        "Illuminazione   /   Fabbisogno elettrico",
    ));
    b.para(
        &format!("{}   /   {}   /   {}", x.name(l), x.control(l), x.lamps(l)),
        SLATE,
    );
    if x.suggested != Some(x.profile) {
        b.para(
            &format!(
                "{}   {}",
                l.t(
                    "Lichtprofil und Nutzung prüfen. Vorschlag",
                    "Verificare il profilo e la destinazione. Proposta"
                ),
                x.proposal(l)
            ),
            AMBER,
        );
    }
    let h = [
        l.t("Größe", "Grandezza"),
        l.t("Einheit", "Unità"),
        l.t("Wert", "Valore"),
    ];
    let c = [261., 108., 148.];
    b.row(&h, &c, true);
    for (k, u, v) in x.rows(l) {
        b.row(
            &[k, u, &v.map(|a| l.num(a, 3)).unwrap_or_else(|| "–".into())],
            &c,
            false,
        );
    }
    b.row(
        &[
            l.t("Energieträgerblatt", "Vettori energetici"),
            "kWh/a",
            &n(x.carrier),
        ],
        &c,
        false,
    );
    b.sub(l.t(
        "Standardprofil und Bilanzansatz",
        "Profilo standard e bilancio",
    ));
    let h = [
        l.t("Monat", "Mese"),
        "LENI kWh/m²",
        "Standard kWh",
        l.t("Ansatz kWh", "Bilancio kWh"),
        "Δ kWh",
    ];
    let c = [82., 104., 110., 113., 108.];
    b.row(&h, &c, true);
    for i in 0..=12 {
        let annual = i == 12;
        let m = if annual {
            l.t("Jahr", "Anno").to_string()
        } else {
            format!("{:02}", i + 1)
        };
        let leni = if annual { x.leni } else { x.standard[i] };
        let standard = if annual { x.expected() } else { x.monthly(i) };
        let energy = q.monthly(false, i, "QS");
        let delta = energy.zip(standard).map(|(e, s)| e - s);
        b.row(
            &[
                &m,
                &leni.map(|v| l.num(v, 4)).unwrap_or_else(|| "–".into()),
                &n(standard),
                &n(energy),
                &n(delta),
            ],
            &c,
            false,
        );
    }
    b.para(l.t("Ein manueller Jahresbedarf in I12 ersetzt den Bilanzwert J12. Der vereinfachte Standardwert LENI in N13 bleibt getrennt. QS zeigt die Aufteilung in der Monatsbilanz.","Il dato annuo manuale in I12 determina il bilancio J12. Il LENI standard in N13 rimane separato. QS indica la ripartizione nel calcolo mensile."),SLATE);
    b.para(
        "ProCasaClima 1.3.7    /    Beleu-Illumin   ·   M7, M8, M11, I12, J12, N13",
        SLATE,
    );
    if q.heating {
        b.page(l.t(
            "Blockheizkraftwerk   /   Jahreswerte",
            "Cogeneratore   /   Valori annui",
        ));
        let h = [
            l.t("Elektrisch", "Elettrica"),
            l.t("Thermisch", "Termica"),
            "η el",
            "η th",
            "η",
        ];
        let c = [125., 125., 89., 89., 89.];
        b.row(&h, &c, true);
        let hp = |a| q.num(HEAT, a);
        let kw = |v| format!("{} kW", n(v));
        let pct = |v| format!("{} %", n(v));
        b.row(
            &[
                &kw(hp("J88")),
                &kw(q.point('C', 7)),
                &pct(hp("J89")),
                &pct(hp("J90")),
                &pct(hp("J91")),
            ],
            &c,
            false,
        );
        b.sub(l.t("Wärme und Strom", "Calore ed elettricità"));
        pairs(b, l, q.heat_rows(l));
        b.para(l.t("Der Deckungsanteil bezieht sich auf die Summe aus Heizwärme und Warmwasser. Im Vergleichsklima kann die separat berechnete Lastkurve einen abweichenden Betrag liefern.","La copertura considera riscaldamento e ACS. Nel clima di confronto la curva calcolata separatamente può fornire un valore diverso."),SLATE);
        b.sub(l.t("Lastkurve   /   Auszug", "Curva di durata   /   Estratto"));
        let h = [
            l.t("Zeile", "Riga"),
            "h",
            "kW",
            "KWK kW",
            "kWh",
            "h",
            "kW",
            "KWK kW",
            "kWh",
        ];
        let c = [41., 65., 48., 66., 59., 65., 48., 66., 59.];
        b.row(&h, &c, true);
        for r in [14, 20, 26, 32, 38, 44, 50, 56, 62] {
            let mut fields = vec![r.to_string()];
            fields.extend(['G', 'D', 'H', 'J', 'O', 'L', 'P', 'Q'].map(|col| n(q.point(col, r))));
            b.row(
                &fields.iter().map(String::as_str).collect::<Vec<_>>(),
                &c,
                false,
            );
        }
        b.para(l.t("Links Standort, rechts Vergleichsklima. Jeweils Stunden der Lastkurve, Gebäudelast, thermische KWK-Leistung und KWK-Wärme je Abschnitt. Alle 49 Abschnitte stehen in BHKW.csv.","A sinistra località, a destra clima di confronto. Ore, carico dell’edificio, potenza termica del cogeneratore e calore del tratto. BHKW.csv contiene tutti i 49 intervalli."),SLATE);
    }
    if q.has_months() {
        b.page(l.t(
            "Kälteerzeugung   /   Anlagenbilanz",
            "Produzione del freddo   /   Bilancio",
        ));
        b.sub(q.cooling_title(l));
        if q.unmet() {
            b.para(l.t("Ein Teil des Bedarfs bleibt ungedeckt. Nennleistung und Deckung in beiden Klimata prüfen.","Parte del fabbisogno resta scoperta. Verificare potenze e copertura in entrambi i climi."),AMBER);
        }
        if q.cooling == 3 {
            let pct = |a| n(q.num(COOL, a).map(|v| v * 100.));
            b.para(
                &format!(
                    "η el   {} %    /    η th   {} %    /    {}   {} %",
                    pct("J62"),
                    pct("J63"),
                    l.t("Anteil", "Quota"),
                    pct("J58")
                ),
                SLATE,
            );
        }
        let mut list = q.cool_rows(l);
        if q.cooling == 4 {
            list.push((
                l.t("Solarwärme für Kälte", "Calore solare per il freddo"),
                "kWh/a",
                q.period(false, 12).thermal,
                q.period(true, 12).thermal,
            ));
        }
        if q.active() {
            list.push((
                l.t("KWK-Strom gesamt", "Elettricità totale da cogenerazione"),
                "kWh/a",
                q.electricity('I'),
                q.electricity('J'),
            ));
        }
        pairs(b, l, list);
        for (side, title) in [
            (false, l.t("Standort", "Località")),
            (true, l.t("Vergleichsklima", "Clima di confronto")),
        ] {
            b.space(159.);
            b.sub(&format!("{title}   /   kWh"));
            let h = [
                l.t("Monat", "Mese"),
                l.t("Bedarf", "Fabbisogno"),
                l.t("Hauptanlage", "Principale"),
                l.t("Zusatz", "Integrazione"),
                l.t("Ungedeckt", "Non coperto"),
            ];
            let c = [70., 113., 109., 111., 114.];
            b.row(&h, &c, true);
            for i in (4..9).chain([12]) {
                let m = if i == 12 {
                    l.t("Jahr", "Anno").to_owned()
                } else {
                    format!("{:02}", i + 1)
                };
                let a = q.period(side, i);
                b.row(
                    &[&m, &n(a.demand), &n(a.produced), &n(a.backup), &n(a.unmet)],
                    &c,
                    false,
                );
            }
        }
        b.para(l.t("Für die Jahreskälte zählt Mai bis September. Kaeltemonate.csv enthält die Monatswerte beider Klimata mit Kennzeichnung der anrechenbaren Monate.","Per il totale di raffrescamento valgono i mesi da maggio a settembre. Kaeltemonate.csv distingue i mesi conteggiati nei due climi."),SLATE);
    }
    capacity(b, q, l);
    let warnings = q
        .checks
        .iter()
        .filter(|x| x.status != Status::Ok)
        .collect::<Vec<_>>();
    if !warnings.is_empty() || !q.missing.is_empty() {
        b.space(100.);
        b.sub(l.t(
            "Licht, KWK und Kälte   /   Offene Punkte",
            "Luce, cogenerazione e freddo   /   Punti aperti",
        ));
        for x in warnings {
            b.para(
                &format!(
                    "{}    {}   /   {}    {}",
                    x.label(l),
                    n(x.observed),
                    n(x.expected),
                    x.status.label(l)
                ),
                AMBER,
            );
        }
        for x in q.missing.iter().take(6) {
            b.para(x, AMBER)
        }
        if q.missing.len() > 6 {
            b.para("Erzeugungspruefung.csv", SLATE);
        }
    }
}
