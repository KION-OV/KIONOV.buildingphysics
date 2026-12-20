//! Thickness used in the KIONOV outer envelope, with traceable model IDs.
use super::*;
use kh::dimensions::{Kind, Summary};

pub(super) fn append(b: &mut Book, s: Option<&Summary>, l: Lang) {
    let Some(s) = s else { return };
    b.page(l.t("Planmaße und Aufbauten", "Quote di progetto e stratigrafie"));
    b.sub(&format!(
        "{} {}   /   {} {}    /    A.3 – A.4",
        s.count(),
        l.t("Elemente", "elementi"),
        s.open(),
        l.t("zu prüfen", "da verificare")
    ));
    b.para(l.t("Alle Maße in mm. Gesamt umfasst alle Schichten und die ergänzten Bekleidungen. Bezug ist das in der Außenabmessung verwendete Maß. Ein Stern markiert eine manuelle Bezugsebene. Die Differenzen zeigen jeweils Gesamt abzüglich Modell oder Bezug.","Tutte le quote in mm. Il totale include tutti gli strati e i rivestimenti aggiunti. Il riferimento è la quota usata per le dimensioni esterne. Un asterisco indica un riferimento manuale. Gli scarti corrispondono al totale meno la quota del modello o del riferimento."),SLATE);
    b.para(l.t("Abweichungen über 2 mm dienen der internen Plankontrolle. Die Bezugsebene am Fundament ist nach Tabelle A4 festzulegen. Für geneigte Dächer gelten die Aufbaumaße senkrecht zur Dachfläche.","Scostamenti superiori a 2 mm sono segnalati per il controllo interno. Definire la quota di fondazione secondo la tabella A4. Gli spessori dei tetti inclinati sono perpendicolari alla falda."),if s.open()>0{AMBER}else{SLATE});
    let head = [
        l.t("Bauteil", "Elemento"),
        l.t("Gesamt", "Totale"),
        l.t("Modell", "Modello"),
        l.t("Bezug", "Rif."),
        l.t("Δ Modell", "Δ Mod."),
        l.t("Δ Bezug", "Δ Rif."),
        l.t("Prüfung", "Verifica"),
    ];
    let widths = [116., 59., 59., 62., 60., 60., 101.];
    let digits = |f: Option<f64>| f.map(|n| l.num(n, 2)).unwrap_or_else(|| "–".into());
    b.row(&head, &widths, true);
    for q in &s.rows {
        b.wrapped_row(
            &head,
            &widths,
            &[
                &format!("{} · {} · {}", q.floor, q.kind.label(l), q.product),
                &digits(q.full_mm),
                &digits(q.model_mm),
                &format!("{}{}", digits(q.used_mm), if q.manual { " *" } else { "" }),
                &digits(q.model_delta_mm),
                &digits(q.used_delta_mm),
                q.state.label(l),
            ],
            0.,
        );
    }
    for q in &s.rows {
        if q.state.open() || q.pitch_deg.abs() > 1e-8 {
            b.space(55.);
            let mut msg = format!(
                "{} · {} · {}   /   {}",
                q.floor,
                q.kind.label(l),
                q.product,
                q.elements.join(", ")
            );
            if q.added_mm > 0. {
                msg.push_str(&format!(
                    "    /    {} {} mm",
                    l.t("Ergänzung", "Integrazione"),
                    l.num(q.added_mm, 2)
                ));
            }
            if q.kind == Kind::Roof && q.pitch_deg.abs() > 1e-8 {
                msg.push_str(&format!(
                    "    /    {}°    /    {} {} mm",
                    l.num(q.pitch_deg, 2),
                    l.t("lotrechter Bezug", "quota verticale di riferimento"),
                    digits(q.vertical_mm)
                ));
            }
            b.para(&msg, if q.state.open() { AMBER } else { SLATE });
        }
    }
    b.para(l.t("Die vollständige Zuordnung steht in Planmasse.csv. Änderungen an der Geometrie im Quellmodell nachführen und die Berechnung aktualisieren.","Planmasse.csv riporta tutte le assegnazioni. Aggiornare le geometrie nel modello di origine e ricalcolare."),SLATE);
}
