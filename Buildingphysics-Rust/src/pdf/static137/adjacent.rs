//! Adjacent-space quantities and their worksheet positions.
use super::*;
use kh::{adjacent::Kind, review::Review};

pub(super) fn append(b: &mut Book, r: &Review, l: Lang) {
    if r.adjacent.is_empty() {
        return;
    }
    b.page(l.t("A.6–A.8   /   Nebenräume", "A.6–A.8   /   Locali adiacenti"));
    let v = |x: Option<f64>, d| x.map(|n| l.num(n, d)).unwrap_or_else(|| "–".into());
    let head = [
        l.t("Raum", "Vano"),
        l.t("Ansatz", "Criterio"),
        "fi",
        l.t("In VB · m³", "In VB · m³"),
        l.t("Abzug BGF m²", "Rid. lorda m²"),
    ];
    let widths = [48., 211., 58., 93., 107.];
    b.row(&head, &widths, true);
    for a in &r.adjacent {
        let inside = a.choice.kind == Kind::Enclosed;
        b.wrapped_row(
            &head,
            &widths,
            &[
                &format!("R{}", a.room),
                &format!("{} · {}", a.choice.kind.section(), a.choice.kind.label(l)),
                &v(a.factor, 5),
                &v(inside.then_some(a.gross_m3), 4),
                &v(inside.then_some(a.excluded_gross_m2), 4),
            ],
            0.,
        );
    }
    for a in &r.adjacent {
        let q = &a.choice;
        b.para(
            &format!(
                "R{} · {}   /   KH-26-{}   /   {} {} m² · {} m³",
                a.room,
                a.name,
                a.floor,
                l.t(
                    "Außerhalb der beheizten Nettowerte",
                    "Esclusi dai valori netti riscaldati"
                ),
                l.num(a.net_m2, 4),
                l.num(a.net_m3, 4)
            ),
            PET,
        );
        match q.kind{
            Kind::Individual=>b.para(&format!("fi = (20 °C − Ti) / (20 °C − Te)   ·   Ti {} °C   ·   Te {} °C   ·   fi {}",v(q.temperature,2),v(q.outside,2),v(a.factor,5)),DARK),
            Kind::Enclosed=>b.para(l.t("Außenflächen und Bruttovolumen sind enthalten. Die Bruttogeschossfläche dieses Raums entfällt. Beheizte Nettowerte werden im Modell getrennt angesetzt.","Superfici esterne e volume lordo sono inclusi. La superficie lorda del locale è esclusa. Il modello considera separatamente i valori netti riscaldati."),SLATE),
            Kind::Occasional=>b.para(l.t("Nur für Sanierungen, auch mit Erweiterung. Die Erklärung des Eigentümers per E-Mail und die Fotos von Nutzung und Heizkreis sind gesondert nachzuweisen.","Solo per risanamenti, anche con ampliamento. Allegare separatamente l’e-mail del proprietario e le foto dell’uso e del circuito di riscaldamento."),SLATE),
            _=>()
        }
        if !q.reference.trim().is_empty() {
            b.para(&q.reference, SLATE);
        }
    }
    b.sub(l.t(
        "Trennflächen und Öffnungen",
        "Superfici di separazione e aperture",
    ));
    b.para(l.t("T-diff enthält die Nettoflächen nach Abzug der Öffnungen. Zeilen mit T oder F darunter zeigen den eigenen Beitrag der jeweiligen Öffnung. Die Summe gilt nur für die hier gezeigten Bauteile.","T-diff riporta le superfici nette. Le righe T o F sottostanti indicano il contributo di ciascuna apertura. Il totale vale solo per questi elementi."),SLATE);
    let head = [
        l.t("Element", "Elemento"),
        l.t("Zelle", "Cella"),
        l.t("Netto m²", "Netta m²"),
        "U W/(m²K)",
        "fi",
        "H W/K",
    ];
    let widths = [111., 61., 93., 99., 64., 89.];
    b.space(54.);
    b.row(&head, &widths, true);
    let mut total = Some(0.);
    let mut count = 0;
    for x in r.partitions.iter().filter(|x| x.link.room.is_some()) {
        count += 1;
        b.wrapped_row(
            &head,
            &widths,
            &[
                &format!("R{} · {}", x.link.room.unwrap(), x.link.code),
                &format!("F{}", x.link.row),
                &v(x.net, 4),
                &v(x.u, 5),
                &v(x.factor, 5),
                &v(x.watts, 5),
            ],
            0.,
        );
        total = total
            .zip(x.watts)
            .filter(|_| x.verified)
            .map(|(a, b)| a + b);
        for f in r
            .transfers
            .iter()
            .filter(|f| f.link.buffer && f.link.wall == x.link.code)
        {
            b.wrapped_row(
                &head,
                &widths,
                &[
                    &format!("+ {}", f.link.key),
                    &format!("I{}", f.link.row),
                    &v(f.area, 4),
                    &v(f.u, 5),
                    &v(f.factor, 5),
                    &v(f.transmission, 5),
                ],
                0.,
            );
            total = total
                .zip(f.transmission)
                .filter(|_| f.matched)
                .map(|(a, b)| a + b);
        }
    }
    if count > 0 {
        b.para(
            &format!(
                "{}   {} W/K",
                l.t("Summe einschließlich Öffnungen", "Totale incluse aperture"),
                v(total, 5)
            ),
            if total.is_some() { PET } else { SLATE },
        );
    } else {
        b.para(l.t("Keine eigenen Trennflächen in T-diff. Die Außenflächen der Hülle sind in der Gesamtbilanz enthalten.","Nessun elemento proprio in T-diff. Le superfici esterne dell’involucro sono incluse nel bilancio generale."),SLATE);
    }
}
