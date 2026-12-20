use super::*;
use kh::economics::{self as cost, Balance, ECON};

pub(super) fn summary(b: &mut Book, s: &Balance, l: Lang) {
    if !s.complete() {
        b.para(l.t("Teilsumme. Mindestens eine Annahme oder Einzelprüfung ist offen. Die Kostendifferenz wird nicht bewertet.","Importo parziale. Mancano ipotesi o verifiche. La differenza di costo non viene valutata."),AMBER);
    }
    let nf = |v: Option<f64>| number(l, v);
    let pct = |v: Option<f64>| {
        v.map(|p| format!("{} %", l.num(p * 100., 3)))
            .unwrap_or_else(|| "–".into())
    };
    b.para(
        &format!(
            "{} {}   /   {} {}    /    {} {}    /    {} {}",
            l.t("Jahre", "Anni"),
            s.years.map(|y| y.to_string()).unwrap_or_default(),
            l.t("Inflation", "Inflazione"),
            pct(s.parameter(21)),
            l.t("Marktzins", "Tasso di mercato"),
            pct(s.parameter(22)),
            l.t("Realzins", "Tasso reale"),
            pct(s.real_rate)
        ),
        SLATE,
    );
    let header = [
        l.t("Barwerte", "Valori attuali"),
        "€",
        l.t("Barwerte", "Valori attuali"),
        "€",
    ];
    let cols = [167., 92., 166., 92.];
    b.row(&header, &cols, true);
    for (a, x, d, y) in [
        (
            l.t("Investition", "Investimento"),
            s.initial,
            l.t("Betrieb", "Esercizio"),
            s.operation,
        ),
        (
            l.t("Ersatz", "Sostituzioni"),
            s.replacements,
            l.t("Energie", "Energia"),
            s.energy,
        ),
        (
            l.t("Restwert", "Valore residuo"),
            s.residual,
            l.t("Gutschriften", "Accrediti"),
            s.credits,
        ),
        (
            l.t("Eigentümer", "Proprietario"),
            s.owner,
            l.t("Nutzer", "Occupante"),
            s.user,
        ),
    ] {
        b.row(&[a, &nf(x), d, &nf(y)], &cols, false);
    }
    b.para(
        &format!(
            "{} {} m²    /    {} €/m²    /    {} {} €/a",
            l.t("Nettofläche", "Superficie netta"),
            nf(s.area),
            nf(s.specific),
            l.t("Gleichwertige Jahresrate", "Annualità equivalente"),
            nf(s.annuity)
        ),
        SLATE,
    );
    b.para(l.t("Kostenvergleich.csv vergleicht alle Varianten mit V01. Die Jahresrate bezieht sich auf den Realzins bei Zahlung am Jahresende.","Kostenvergleich.csv confronta le varianti con V01. L’annualità equivale a rate posticipate al tasso reale."),SLATE);
    b.sub(l.t(
        "Kennwerte aus ProCasaClima",
        "Indicatori del modello ProCasaClima",
    ));
}
pub(super) fn append(b: &mut Book, data: Option<&Balance>, l: Lang) {
    let Some(s) = data.filter(|s| {
        s.entered()
            || !s.verified()
            || s.parameter(14).is_some()
            || s.parameter(15).is_some()
            || s.parameter(17).is_some()
    }) else {
        return;
    };
    b.page(l.t(
        "Wirtschaftlichkeit   /   Investition und Ersatz",
        "Analisi economica   /   Investimenti e sostituzioni",
    ));
    let n = |q| number(l, q);
    for i in &s.issues {
        b.para(&cost::issue(i, l), AMBER);
    }
    for (k, v) in &s.errors {
        b.para(&format!("{k}   /   {v}"), AMBER);
    }
    for c in s.checks.iter().filter(|v| !v.ok).take(10) {
        b.para(
            &format!("{}   /   {}   /   {}", c.id, n(c.expected), n(c.actual)),
            AMBER,
        );
    }
    let h = [
        l.t("Pos.", "Pos."),
        l.t("Beschreibung", "Descrizione"),
        l.t("Preis €", "Prezzo €"),
        l.t("Menge", "Quantità"),
        "a",
        l.t("Betrag €", "Importo €"),
    ];
    let cols = [36., 196., 80., 76., 39., 90.];
    b.row(&h, &cols, true);
    for i in &s.items {
        b.wrapped_row(
            &h,
            &cols,
            &[
                &i.row.to_string(),
                &i.name,
                &n(i.unit),
                &n(i.amount),
                &i.years.map(|v| v.to_string()).unwrap_or_else(|| "–".into()),
                &n(i.total),
            ],
            0.,
        );
    }
    b.space(118.);
    b.sub(l.t(
        "Ersatzkalender in Euro",
        "Calendario delle sostituzioni in euro",
    ));
    b.para(l.t("Ersatz jeweils nach Ablauf der Lebensdauer, mit dem Preisansatz des Kaufjahrs. Der Restwert wird linear aus dem letzten Kauf abgeleitet. Käufe am Stichtag und deren voller Restwert gleichen sich aus.","Sostituzione a fine vita al prezzo dell’anno di acquisto. Il valore residuo si calcola linearmente dall’ultimo acquisto. Alla scadenza gli acquisti si compensano con il loro valore residuo integrale."),SLATE);
    let h = [
        l.t("Jahr", "Anno"),
        l.t("Positionen", "Voci"),
        l.t("Kauf", "Acquisto"),
        l.t("Restwert", "Residuo"),
        l.t("Faktor", "Fattore"),
        l.t("Barwert", "Valore att."),
    ];
    let cols = [39., 125., 94., 96., 66., 97.];
    b.row(&h, &cols, true);
    for y in s
        .calendar
        .iter()
        .filter(|y| !y.positions.is_empty() || Some(y.year) == s.years)
    {
        let ids = y
            .positions
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        b.wrapped_row(
            &h,
            &cols,
            &[
                &y.year.to_string(),
                &ids,
                &n(Some(y.purchases)),
                &n(Some(y.residual)),
                &l.num(y.discount, 5),
                &n(Some(y.present)),
            ],
            0.,
        );
    }
    b.para(
        "Investitionen.csv    /    Ersatzkalender.csv    /    Kostenpruefung.csv",
        SLATE,
    );
    b.page(l.t(
        "Wirtschaftlichkeit   /   Laufende Kosten",
        "Analisi economica   /   Costi di esercizio",
    ));
    let omitted = s
        .running
        .iter()
        .filter_map(|r| r.excluded().map(|v| (r.row, v)))
        .collect::<Vec<_>>();
    if !omitted.is_empty() {
        let ids = omitted
            .iter()
            .map(|(r, _)| r.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let euros = l.num(omitted.iter().map(|(_, v)| v).sum(), 2);
        b.para(
            &format!(
                "{} {ids}. {} {euros} €/a. {}",
                l.t(
                    "Nur Arbeitslohn in den Zeilen",
                    "Solo manodopera nelle righe"
                ),
                l.t("Ausgelassene Kosten", "Costi esclusi"),
                l.t(
                    "Weitere Beträge in reguläre Positionen verschieben.",
                    "Spostare gli altri importi in voci ordinarie."
                )
            ),
            AMBER,
        );
    }
    let h = [
        l.t("Kostenart", "Voce"),
        l.t("Basis €/a", "Base €/a"),
        l.t("Preisfaktor", "Crescita"),
        l.t("Abzinsung", "Attualizz."),
        l.t("Faktor", "Fattore"),
        l.t("Barwert €", "Valore att. €"),
    ];
    let cols = [150., 81., 74., 66., 57., 89.];
    let p = |v: Option<f64>| v.map(|x| l.num(x, 4)).unwrap_or_else(|| "–".into());
    b.row(&h, &cols, true);
    for x in s.lines.iter().filter(|x| x.row >= 26) {
        b.wrapped_row(
            &h,
            &cols,
            &[
                cost::label(x.row, l),
                &n(x.base),
                &p(x.growth),
                &p(x.discount),
                &p(x.factor),
                &n(x.present),
            ],
            0.,
        );
    }
    b.para(l.t("Preisfaktor, Abzinsung und Barwertfaktor je Position aus der Vorlage. Stromvergütung und Förderung sind als Abzüge ausgewiesen. Beträge mit voller Genauigkeit in Gesamtkosten.csv.","Crescita, sconto e fattore per voce dal modello. Ricavi e incentivi figurano in detrazione. Importi non arrotondati in Gesamtkosten.csv."),SLATE);
    b.space(135.);
    b.sub(l.t(
        "Jahresstrom in der Kostenrechnung",
        "Elettricità annua nel calcolo dei costi",
    ));
    let price = s.parameter(12);
    let h = [
        l.t("Bereich", "Servizio"),
        l.t("Bedarf kWh", "Fabbisogno kWh"),
        l.t("Eigenstrom kWh", "Autoprod. kWh"),
        l.t("Netz kWh", "Rete kWh"),
        l.t("Netz €", "Rete €"),
    ];
    let cols = [129., 100., 107., 90., 91.];
    b.row(&h, &cols, true);
    for i in 0..5 {
        let q = |j| s.num(ECON, &format!("{}16", (b'G' + i + 5_u8 * j) as char));
        b.row(
            &[
                cost::label(i as u32 + 39, l),
                &n(q(0)),
                &n(q(1)),
                &n(q(2)),
                &n(q(2).zip(price).map(|(x, p)| x * p)),
            ],
            &cols,
            false,
        );
    }
    b.para(
        &format!(
            "{} {} €/kWh   /   {} {} a   /   {} {} a",
            l.t("Tarif", "Tariffa"),
            p(price),
            l.t("Vergütung", "Ricavi"),
            n(s.num(ECON, "E14")),
            l.t("Steuerförderung", "Incentivo fiscale"),
            n(s.num(ECON, "E17"))
        ),
        SLATE,
    );
    b.para(
        "Betriebskosten.csv    /    Stromkosten.csv    /    Gesamtkosten.csv",
        SLATE,
    );
}
