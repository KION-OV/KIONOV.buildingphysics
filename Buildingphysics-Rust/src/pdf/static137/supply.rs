use super::*;
use kh::review::supply::{Summary, Survey, Use};

pub(super) fn append(b: &mut Book, cfg: &Survey, s: Option<&Summary>, l: Lang) {
    let Some(s) = s else { return };
    if cfg.empty() && !s.detailed {
        return;
    }
    b.page(l.t(
        "Verteilung und Hilfsenergie",
        "Distribuzione ed energia ausiliaria",
    ));
    let label = if s.new { "6.2–6.5" } else { "7.3–7.6" };
    let method = if s.detailed {
        l.t("Detailliert", "Dettagliato")
    } else {
        l.t("Pauschal", "Semplificato")
    };
    b.para(
        &format!(
            "{} · {label}   /   {}   /   {method}",
            l.t("Anlage 8", "Allegato 8"),
            cfg.scope.label(l)
        ),
        PET,
    );
    if !cfg.reference.is_empty() {
        b.para(&cfg.reference, DARK);
    }
    b.sub(l.t("Jährlicher Hilfsstrom", "Elettricità ausiliaria annua"));
    b.para(l.t("Standortspalten I und J getrennt lesen. Die beiden Werte je Dienst dürfen nicht addiert werden.","Leggere separatamente le colonne climatiche I e J. I due valori per servizio non si sommano."),SLATE);
    let head = [
        l.t("Dienst", "Servizio"),
        l.t("Zeile", "Riga"),
        "I · kWh/a",
        "J · kWh/a",
    ];
    let cols = [196., 75., 123., 123.];
    b.row(&head, &cols, true);
    for (r, cap) in [
        (46, Use::Heat.name(l)),
        (87, Use::Cool.name(l)),
        (103, Use::Water.name(l)),
        (108, l.t("Solarthermie", "Solare termico")),
        (125, l.t("Lüftung", "Ventilazione")),
    ] {
        let n = |col: char| {
            s.indicators
                .get(&format!("{col}{r}"))
                .map_or("–".to_owned(), |v| l.num(*v, 3))
        };
        b.wrapped_row(&head, &cols, &[cap, &r.to_string(), &n('I'), &n('J')], 0.);
    }
    if !s.machines.is_empty() {
        b.space(84.);
        b.sub(l.t("Pumpen und Ventilatoren", "Pompe e ventilatori"));
        let head = [
            l.t("Gerät", "Unità"),
            "W",
            l.t("Variabel", "Variabile"),
            "h/24 h",
            "EEI",
            l.t("Stand", "Intervento"),
        ];
        let cols = [178., 57., 73., 61., 53., 95.];
        b.row(&head, &cols, true);
        for d in &s.machines {
            let n = |v: Option<f64>| v.map_or("–".to_owned(), |x| l.num(x, 3));
            let rpm = match d.automatic {
                Some(true) => l.t("Ja", "Sì"),
                Some(false) => l.t("Nein", "No"),
                _ => "–",
            };
            let item = cfg.machines.get(&d.row);
            b.wrapped_row(
                &head,
                &cols,
                &[
                    &kh::review::supply::Machine::label(d.row, l),
                    &number(l, d.watts),
                    rpm,
                    &number(l, d.hours),
                    &n(item.and_then(|m| m.eei)),
                    d.stage.label(l),
                ],
                0.,
            );
        }
    }
    if !s.checks.is_empty() {
        b.space(91.);
        b.sub(l.t(
            "Regelung, Leitungen, Speicher und Geräte",
            "Regolazione, tubazioni, accumuli e apparecchi",
        ));
        let head = [
            l.t("Prüfpunkt", "Criterio"),
            l.t("Wert und Grenze", "Valore e limite"),
            "Status",
            l.t("Bezug", "Rif."),
        ];
        let cols = [202., 141., 97., 77.];
        b.row(&head, &cols, true);
        for f in &s.checks {
            let val = match f.value.as_str() {
                "✓" => l.t("Ja", "Sì"),
                "×" => l.t("Nein", "No"),
                v => v,
            };
            let status = f
                .outcome
                .map_or(l.t("Empfehlung", "Consiglio"), |v| v.label(l));
            b.wrapped_row(&head, &cols, &[f.label(l), val, status, &f.section], 0.);
        }
    }
}
