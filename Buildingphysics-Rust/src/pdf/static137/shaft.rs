//! A.5 areas, conditions and attribution to the T-diff row.
use super::*;
use kh::{review::Review, shaft::Method};

pub(super) fn append(b: &mut Book, r: &Review, l: Lang) {
    if r.shafts.is_empty() {
        return;
    }
    b.page(l.t(
        "A.5   /   Treppenraum und Aufzugsschacht",
        "A.5   /   Vano scala e vano ascensore",
    ));
    let v = |x: Option<f64>, d| x.map(|n| l.num(n, d)).unwrap_or_else(|| "–".into());
    let yn = |x: Option<bool>| match x {
        Some(true) => l.t("ja", "sì"),
        Some(false) => l.t("nein", "no"),
        None => l.t("offen", "da verificare"),
    };
    let head = [
        "ID",
        l.t("Räume", "Locali"),
        "T-diff",
        l.t("Ansatz m²", "Area m²"),
        "U W/(m²K)",
        "fi",
        "H W/K",
    ];
    let widths = [54., 80., 59., 90., 91., 53., 90.];
    b.row(&head, &widths, true);
    for a in &r.shafts {
        let p = &a.position;
        b.wrapped_row(
            &head,
            &widths,
            &[
                &p.id,
                &p.rooms(),
                &a.row.map(|i| format!("O{i}")).unwrap_or_else(|| "–".into()),
                &l.num(p.area, 4),
                &v(a.u, 5),
                &v(a.factor, 5),
                &v(a.watts, 5),
            ],
            0.,
        );
    }
    b.para(l.t("H bezeichnet nur den Anteil der angegebenen Fläche. Die Zeile in T-diff kann weitere Flächen derselben Decke enthalten. Der Beitrag ist in der Bilanz bereits enthalten.","H si riferisce alla sola area indicata. La riga in T-diff può comprendere altre parti dello stesso solaio. Il contributo è già incluso nel bilancio."),SLATE);
    for a in &r.shafts {
        let p = &a.position;
        let q = &p.entry;
        b.space(124.);
        b.sub(&format!("{}   /   {}", p.label(), q.method.title(l)));
        b.para(
            &format!(
                "KH-27-{} · KH-27-{}   /   {}   /   {}",
                p.floor - 1,
                p.floor,
                p.deck,
                a.assembly.as_deref().unwrap_or("–")
            ),
            PET,
        );
        b.para(
            &format!(
                "{} {} m²   ·   {} {} m²   ·   {} {} m²",
                l.t("Öffnung", "Foro"),
                v(p.cut, 4),
                l.t("Treppenlauf", "Rampa"),
                v(
                    (!p.flight.is_empty()).then(|| crate::klimahaus::area(&p.flight)),
                    4
                ),
                l.t("Kontur", "Contorno"),
                l.num(p.footprint, 4)
            ),
            DARK,
        );
        b.para(
            &format!(
                "{} {} m²   ·   {} {} m²   ·   {} {} m²",
                l.t("Decke vor Abzug", "Solaio iniziale"),
                l.num(p.available, 4),
                l.t("Davon Typ 3", "Di cui tipo 3"),
                l.num(a.replaced, 4),
                l.t("Rest", "Residuo"),
                l.num((p.available - a.replaced).max(0.), 4)
            ),
            DARK,
        );
        if p.open() {
            b.para(l.t("Nur bei Sanierung. Fiktives Bauteil mit U = 2,0 W/(m²K) und fi = 1. Die masselose Ersatzschicht ist eine Rechenannahme und beschreibt keinen realen Aufbau.","Solo per risanamenti. Elemento fittizio con U = 2,0 W/(m²K) e fi = 1. Lo strato equivalente privo di massa è un’ipotesi di calcolo e non descrive una stratigrafia reale."),SLATE);
            b.para(
                &format!(
                    "{} {}   ·   {} {}",
                    l.t("Unten ohne Trenntür", "Nessuna porta in basso"),
                    yn(q.open_lower),
                    l.t("Oben ohne Trenntür", "Nessuna porta in alto"),
                    yn(q.open_upper)
                ),
                DARK,
            );
        } else {
            b.para(
                &format!(
                    "{} {}   ·   {} {}",
                    l.t("Trenntür am geforderten Ort", "Porta al piano richiesto"),
                    yn(q.separates),
                    l.t("Umlaufende Dichtung", "Guarnizione perimetrale"),
                    yn(q.perimeter_seal)
                ),
                DARK,
            );
            if q.method == Method::Lower {
                b.para(
                    &format!(
                        "{} {} W/(m²K)   ·   {} 0,8 W/(m²K)",
                        l.t(
                            "Größter U-Wert der Trennwände",
                            "Trasmittanza massima delle pareti"
                        ),
                        v(q.wall_u, 4),
                        l.t("Grenze", "Limite")
                    ),
                    DARK,
                );
                if a.multiple != Some(false) {
                    b.para(
                        &format!(
                            "{} {}",
                            l.t(
                                "Luftdichte Wohnungseingangstüren",
                                "Porte degli appartamenti a tenuta all’aria"
                            ),
                            yn(q.unit_doors)
                        ),
                        DARK,
                    );
                }
            } else {
                b.para(
                    l.t(
                        "Nur bei Sanierung oder bei Neubau eines Einfamilien- oder Reihenhauses.",
                        "Solo per risanamenti o nuove case unifamiliari o a schiera.",
                    ),
                    SLATE,
                );
            }
        }
        b.para(
            &format!(
                "{} {}   ·   {} {}   ·   {} {}   ·   {} {}",
                l.t("Anwendbar", "Applicabile"),
                yn(a.scope),
                l.t("Voraussetzungen", "Requisiti"),
                yn(a.proof),
                l.t("Kontur bestätigt", "Contorno confermato"),
                yn(Some(q.confirmed)),
                l.t("Bilanz geprüft", "Bilancio verificato"),
                yn(Some(a.surface_ok && a.transfer_ok))
            ),
            if a.eligible() { PET } else { SLATE },
        );
        if !q.reference.trim().is_empty() {
            b.para(&q.reference, SLATE);
        }
    }
}
