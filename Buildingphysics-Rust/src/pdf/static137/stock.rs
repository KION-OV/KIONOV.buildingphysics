//! Source of the thermal properties applied to actual component versions.
use super::*;
use kh::stock::{self, Record};
pub(super) fn append(b: &mut Book, list: &[Record], l: Lang) {
    if list.is_empty() {
        return;
    }
    b.page(l.t(
        "Anhang C   /   Bauteilkennwerte",
        "Allegato C   /   Valori termici",
    ));
    b.para(l.t("Anlage 8 · Tabellen C1 bis C8. Jeder Ansatz bezieht sich nur auf die genannten Positionen der Variante. Die Schichtdicken bleiben unverändert. λ in W/(m·K), U in W/(m²·K), g als Anteil.","Allegato 8 · Tabelle da C1 a C8. I valori valgono solo per le posizioni elencate nella variante. Gli spessori rimangono invariati. λ in W/(m·K), U in W/(m²·K), g come frazione."),DARK);
    let head = [
        l.t("Tabelle", "Tabella"),
        l.t("Jahr", "Anno"),
        l.t("Ansatz", "Criterio"),
        l.t("Wert", "Dato"),
        l.t("Vorher", "Prima"),
        l.t("Jetzt", "Ora"),
        l.t("Feld", "Cella"),
    ];
    let widths = [52., 40., 147., 46., 58., 58., 116.];
    for (i, r) in list.iter().enumerate() {
        let q = &r.input;
        b.space(148.);
        b.sub(&format!(
            "C-{:02}   /   {} → {}   ·   {}",
            i + 1,
            q.product,
            r.revision,
            r.outcome.label(l)
        ));
        let keys = q
            .targets
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join("   ·   ");
        b.para(&keys, PET);
        b.row(&head, &widths, true);
        for v in &r.changes {
            let label = if v.property == "λ" {
                format!("{} · {}", v.field, r.label(v, l))
            } else {
                r.label(v, l)
            };
            let year = v.year.map(|n| n.to_string()).unwrap_or_else(|| "–".into());
            b.wrapped_row(
                &head,
                &widths,
                &[
                    &v.table,
                    &year,
                    &label,
                    &v.property,
                    &l.num(v.before, 4),
                    &l.num(v.after, 4),
                    &v.cells.join(" / "),
                ],
                0.,
            );
        }
        let mut extras = vec![];
        if let Some(gap) = q.gap_mm {
            extras.push(format!(
                "{} {} mm",
                l.t("Scheibenzwischenraum", "Spessore vetrocamera"),
                l.num(gap, 2)
            ));
        }
        if let Some(f) = q.frame
            && let Some(n) = q.frame_size
        {
            extras.push(format!("{}   {}", f.dimension(l), l.num(n, 2)));
        }
        for v in &r.insulation {
            let cap = v
                .limits_mm
                .map(|[a, b]| {
                    if a == b {
                        l.num(a, 0)
                    } else {
                        format!("{} / {}", l.num(a, 0), l.num(b, 0))
                    }
                })
                .unwrap_or_else(|| "–".into());
            let check = if v.measured {
                l.t(
                    "Dicke belegt laut Angabe",
                    "Spessore dichiarato documentato",
                )
            } else {
                l.t("ohne weiteren Nachweis", "senza ulteriore prova")
            };
            extras.push(format!(
                "C2   ·   {}   ·   {} mm   /   {} mm   ·   {}   ·   {}",
                v.position.label(l),
                l.num(v.mm, 2),
                cap,
                check,
                v.status.label(l)
            ));
        }
        if !extras.is_empty() {
            b.para(&extras.join("   ·   "), DARK);
        }
        if !q.reference.is_empty() {
            b.para(&q.reference, DARK);
        }
        for (code, v) in &q.materials {
            if !v.source.is_empty() {
                b.para(&format!("{code}   ·   {}", v.source), SLATE);
            }
        }
        for note in &r.notes {
            b.para(stock::message(note, l), SLATE);
        }
    }
}
