use super::*;
use kh::review::mechanical::{Kind, Source, Summary, Survey};
pub(super) fn append(b: &mut Book, cfg: &Survey, s: Option<&Summary>, l: Lang) {
    let Some(s) = s else { return };
    if s.rows.is_empty() || cfg.empty() {
        return;
    }
    b.page(l.t("Mechanische Lüftung", "Ventilazione meccanica"));
    b.para(l.t("Anlage 8 · 6.6, 7.7 und Anhang B. Die Luftmenge gilt für die gesamte Zeile. Auslegungswert, Prüfpunkt und Kapazität getrennt beurteilen.","Allegato 8 · 6.6, 7.7 e appendice B. La portata vale per la riga intera. Valutare separatamente progetto, prova e capacità."),SLATE);
    for v in &s.rows {
        b.space(180.);
        b.sub(&format!(
            "V{}   /   {}   /   {}",
            v.number,
            v.kind.label(l),
            v.stage.label(l)
        ));
        b.para(&format!("{}   {}", v.source.label(l), v.title), PET);
        let q = cfg.devices.get(&v.number).cloned().unwrap_or_default();
        if let Some(p) = q.selected() {
            b.para(
                &format!(
                    "{}  ·  qv,test {} m³/h   /   {} {}",
                    p.location(),
                    number(l, p.flow),
                    l.t("Prüfsumme der Liste", "Impronta elenco"),
                    p.sha256
                ),
                SLATE,
            );
        }
        if !q.reference.is_empty() {
            b.para(&q.reference, DARK);
        }
        let head = [
            l.t("Stück", "N."),
            "qv,d m³/h",
            "VN m³",
            "1/h",
            "h/d",
            "SFP Wh/m³",
        ];
        let cols = [61., 106., 97., 75., 73., 105.];
        b.row(&head, &cols, true);
        let fmt = |v: Option<f64>| v.map_or("–".to_owned(), |v| l.num(v, 3));
        let n = v
            .flow
            .zip(v.volume)
            .filter(|(_, v)| *v > 0.)
            .map(|(f, v)| f / v);
        b.wrapped_row(
            &head,
            &cols,
            &[
                &number(l, v.count),
                &fmt(v.flow),
                &fmt(v.volume),
                &fmt(n),
                &fmt(v.hours),
                &fmt(v.specific),
            ],
            0.,
        );
        b.para(
            &format!(
                "{} {} %    /    {} {} %    /    qv,ref {} m³/h    /    qv,max {} m³/h",
                l.t("Wärme", "Calore"),
                number(l, v.recovery),
                l.t("Feuchte", "Umidità"),
                number(l, v.latent),
                number(l, v.reference),
                number(l, v.maximum)
            ),
            DARK,
        );
        if let Some(q) = &v.nature {
            b.space(if q.trial_gross.is_some() { 82. } else { 42. });
            let required = l.num(q.minimum, 3);
            let short = q.shortfall_label(l);
            let reference = fmt(q.effective_reference);
            b.para(
                &format!(
                    "Nature 4.1   /   0,4 1/h × VN ≈ {required} m³/h   /   {} {short} m³/h",
                    l.t("Fehlmenge", "Portata mancante"),
                ),
                PET,
            );
            b.para(
                &format!(
                    "{} {reference} m³/h",
                    l.t(
                        "Wirksamer Referenzstrom",
                        "Portata di riferimento effettiva"
                    ),
                ),
                DARK,
            );
            if let Some(gross) = q.trial_gross {
                b.para(
                    &format!(
                        "{} {} m³/h   /   {}",
                        l.t("Rechenprobe Zuluft", "Prova di immissione"),
                        l.num(gross, 0),
                        q.caution(l, v.kind),
                    ),
                    SLATE,
                );
            }
        }
        if v.kind == Kind::Alternating {
            b.para(
                &format!(
                    "{}   {} × 0,5 = {} m³/h",
                    l.t("Umschaltbetrieb", "Flusso alternato"),
                    number(l, q.gross_flow),
                    number(l, v.flow)
                ),
                PET,
            );
        }
        if v.kind == Kind::Pump {
            if v.source == Source::DefaultValues {
                b.para(
                    l.t(
                        "B.2 · Heizleistung um 10 % reduziert. Elektrische Aufnahme unverändert.",
                        "B.2 · Potenza termica ridotta del 10 %. Potenza elettrica invariata.",
                    ),
                    PET,
                );
            }
            for (p, heat, power) in &v.stations {
                b.para(
                    &format!(
                        "{p} · {}  {} kW   /   {}  {} kW",
                        l.t("Heizleistung", "Potenza termica"),
                        l.num(*heat, 3),
                        l.t("Elektrisch", "Elettrica"),
                        l.num(*power, 3)
                    ),
                    DARK,
                );
            }
        }
        if !v.checks.is_empty() {
            let head = [
                l.t("Prüfpunkt", "Criterio"),
                l.t("Wert", "Valore"),
                "Status",
                l.t("Bezug", "Rif."),
            ];
            let cols = [207., 152., 89., 69.];
            b.space(60.);
            b.row(&head, &cols, true);
            for f in &v.checks {
                let val = match f.value.as_str() {
                    "✓" => l.t("Ja", "Sì"),
                    "×" => l.t("Nein", "No"),
                    v => v,
                };
                b.wrapped_row(
                    &head,
                    &cols,
                    &[
                        f.label(l),
                        val,
                        f.outcome
                            .map_or(l.t("Empfehlung", "Consiglio"), |v| v.label(l)),
                        &f.section,
                    ],
                    0.,
                );
            }
        }
    }
}
