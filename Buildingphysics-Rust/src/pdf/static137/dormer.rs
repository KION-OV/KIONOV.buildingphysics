//! A.9. Show the roof host and the complete set of dormers together.
use super::*;
use kh::{dormer::Summary, review::sun};

pub(super) fn append(b: &mut Book, s: Option<&Summary>, l: Lang) {
    let Some(s) = s else { return };
    b.page(l.t("A.9   /   Dachgauben", "A.9   /   Abbaini"));
    let v = |a: Option<f64>, n| a.map(|x| l.num(x, n)).unwrap_or_else(|| "–".into());
    let yn = |a: Option<bool>| match a {
        Some(true) => l.t("ja", "sì"),
        Some(false) => l.t("nein", "no"),
        None => l.t("offen", "da verificare"),
    };
    b.para(
        &format!(
            "{} {}   ·   {} {} / {}   ·   {} {}",
            l.t("Klimazone", "Zona climatica"),
            s.zone,
            l.t("Im Gebäude erfasst", "Rilevati nell’edificio"),
            s.rows.len(),
            s.total.map(|n| n.to_string()).unwrap_or_else(|| "–".into()),
            l.t("Alle bestätigt", "Tutti confermati"),
            yn(Some(s.all_confirmed))
        ),
        DARK,
    );
    if s.eligible() {
        b.para(l.t("Die Vereinfachung gilt nach den Angaben für alle Gauben. Die Fläche jeder Position ist bereits im durchgehenden opaken Dach enthalten. Für die Gaubenfenster gibt es keinen eigenen Wärmeverlust oder Solargewinn in der Jahresbilanz.","In base ai dati forniti la semplificazione vale per tutti gli abbaini. La superficie di ogni posizione è già compresa nella falda opaca continua. Le finestre degli abbaini non generano dispersioni o apporti solari separati nel bilancio annuale."),PET);
    } else {
        b.para(l.t("Die Voraussetzungen sind für das Gebäude nicht vollständig belegt. Das durchgehende Dach ist nur ein Rechenentwurf. Angaben vervollständigen oder Gauben einschließlich Fenster und Anschlüsse in der detaillierten Hülle ansetzen.","I requisiti non sono documentati per l’intero edificio. Il tetto continuo è una bozza di calcolo. Completare i dati oppure inserire nel calcolo dettagliato gli abbaini con finestre e nodi."),DARK);
    }
    let head = [
        "ID",
        l.t("Raum", "Vano"),
        l.t("Grundriss m²", "Pianta m²"),
        l.t("Anteil m²", "Quota m²"),
        l.t("Dachfläche m²", "Falda m²"),
        l.t("U Dach", "U tetto"),
        l.t("Position", "Posizione"),
    ];
    let widths = [52., 45., 89., 80., 90., 64., 97.];
    b.row(&head, &widths, true);
    for r in &s.rows {
        let p = &r.position;
        b.wrapped_row(
            &head,
            &widths,
            &[
                &p.id,
                &format!("R{}", p.room),
                &l.num(p.projected_m2, 4),
                &l.num(p.patch_m2, 4),
                &l.num(p.roof_m2, 4),
                &v(r.roof_u, 5),
                r.outcome.label(l),
            ],
            0.,
        );
    }
    b.para(l.t("Der Anteil ergibt sich aus der Grundrissfläche geteilt durch den Kosinus der Dachneigung. U-Werte in W/(m²K). Die Dachfläche gilt je Raum und Dachseite. Bei mehreren Gauben kann sie sich wiederholen.","La quota si ottiene dividendo la superficie in pianta per il coseno della pendenza. Trasmittanze in W/(m²K). La superficie si riferisce alla falda del vano e può ripetersi per più abbaini."),SLATE);
    for r in &s.rows {
        let p = &r.position;
        let q = &p.entry;
        let ix = |v: Option<usize>| v.map(|n| n.to_string()).unwrap_or_else(|| "–".into());
        b.space(112.);
        b.sub(&format!(
            "{}   /   KH-28-{}   /   {}°   /   {} E{}   ·   {}!Z19",
            p.id,
            p.floor,
            l.num(p.pitch, 1),
            l.t("Außenfläche", "Superficie esterna"),
            ix(r.row),
            ix(r.sheet)
        ));
        let vals = if q.sides.is_empty() {
            "–".into()
        } else {
            q.sides
                .iter()
                .map(|&x| v(x, 5))
                .collect::<Vec<_>>()
                .join(" / ")
        };
        b.para(
            &format!(
                "{} {}   ·   {}   /   {} {}",
                l.t("U Seiten", "U pareti"),
                vals,
                r.match_u.label(l),
                l.t("Anschluss ohne Wärmebrücke", "Nodo senza ponte termico"),
                yn(q.junction)
            ),
            DARK,
        );
        b.para(
            &format!(
                "{} {}   ·   {} {}   ·   {} {}",
                l.t("Kontur bestätigt", "Contorno confermato"),
                yn(Some(q.confirmed)),
                l.t("Dachfläche geprüft", "Falda verificata"),
                yn(Some(r.area_ok)),
                l.t("Ohne Verglasung", "Senza vetrate"),
                yn(Some(q.unglazed))
            ),
            SLATE,
        );
        for f in &r.windows {
            let why = match f.exception.as_deref() {
                Some("N") => l.t("Ausnahme Nord", "Eccezione nord"),
                Some("F") => l.t("Ausnahme Zone F", "Eccezione zona F"),
                _ => f.shade.label(l),
            };
            b.para(
                &format!(
                    "{}   ·   {}° {}   ·   {} m²   ·   {} {}   ·   {}",
                    f.id,
                    v(f.azimuth, 1),
                    sun::compass(f.direction, l),
                    v(f.area, 3),
                    l.t("Sonnenschutz", "Schermatura"),
                    yn(f.input.protected),
                    why
                ),
                DARK,
            );
        }
        if !q.reference.trim().is_empty() {
            b.para(&q.reference, SLATE);
        }
    }
}
