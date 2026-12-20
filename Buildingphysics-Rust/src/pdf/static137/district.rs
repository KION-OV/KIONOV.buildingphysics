use super::*;
use kh::district::{Summary, catalogue};
pub(super) fn append(b: &mut Book, s: Option<&Summary>, l: Lang) {
    let Some(s) = s else { return };
    b.page(l.t(
        "Fernwärme   /   Heizung und Warmwasser",
        "Teleriscaldamento   /   Riscaldamento e ACS",
    ));
    let yn = |v: Option<bool>| {
        v.map(|x| {
            if x {
                l.t("Ja", "Sì")
            } else {
                l.t("Nein", "No")
            }
        })
        .unwrap_or("–")
    };
    b.para(
        &format!(
            "{}   /   {} kW   /   L187 = {}   /   {} · {}",
            s.climate,
            number(l, s.kw),
            s.fuel.map(|x| x.to_string()).unwrap_or_default(),
            l.t("Effizient", "Efficiente"),
            yn(s.efficient)
        ),
        DARK,
    );
    if let Some(q) = &s.assigned {
        let r = &q.network;
        b.sub(&format!("COD {}   /   {}", r.code, r.town));
        b.para(&format!("{}   ·   {}", r.name, r.operator), DARK);
        b.para(
            &format!(
                "{}   ·   {}   /   {}   /   ISTAT 021{:03}",
                l.t("Netzliste", "Elenco reti"),
                catalogue::VERSION,
                s.source.label(l),
                r.municipality
            ),
            if s.verified() { PET } else { AMBER },
        );
        let head = [
            l.t("Kennwert", "Parametro"),
            l.t("Wert", "Valore"),
            l.t("Herkunft", "Fonte"),
            "XLSX",
            "1.3.7",
        ];
        let widths = [119., 67., 184., 73., 74.];
        b.row(&head, &widths, true);
        let source = if r.total.is_some() {
            l.t("Zertifiziert", "Certificato")
        } else {
            "DM 28.10.2025"
        };
        let cell = |c| format!("{c}{}", r.row);
        for (f, n, addr, engine) in [
            (
                "fp,nren",
                r.nren,
                if r.total.is_some() { 'K' } else { 'I' },
                "J189",
            ),
            (
                "fp,ren",
                r.ren,
                if r.total.is_some() { 'L' } else { 'J' },
                "K189",
            ),
        ] {
            b.row(
                &[f, &l.num(n, 3), source, &cell(addr), engine],
                &widths,
                false,
            );
        }
        let cert = if r.certified_co2 {
            l.t("Zertifiziert", "Certificato")
        } else {
            l.t("DLH · Anlage 3 · Tab. 12", "DPP · Allegato 3 · Tab. 12")
        };
        b.row(
            &["kg CO₂e/kWh", &l.num(r.co2, 5), cert, &r.co2_cell(), "J190"],
            &widths,
            false,
        );
        b.row(
            &[
                l.t("Effizient", "Efficiente"),
                yn(Some(r.efficient)),
                l.t("Netzliste", "Elenco reti"),
                &cell('N'),
                "L191",
            ],
            &widths,
            false,
        );
        if let Some(t) = r.total {
            b.para(
                &format!(
                    "{} {}   /   {} M{} = {}   /   Δ {}",
                    l.t("Summe", "Somma"),
                    l.num(r.sum(), 3),
                    l.t("Liste", "Elenco"),
                    r.row,
                    l.num(t, 3),
                    l.num(r.sum() - t, 3)
                ),
                if r.consistent() { DARK } else { AMBER },
            );
            if !r.consistent() {
                b.para(l.t("Die Teilfaktoren widersprechen dem Gesamtwert. Vor einer Einreichung mit dem Netzbetreiber klären.","I fattori parziali non coincidono con il totale. Chiarire con il gestore prima della consegna."),AMBER);
            }
        }
        b.para(
            &format!(
                "{}   ·   {}   /   {}   ·   {}   {}",
                l.t("Standort", "Località"),
                s.site.label(l),
                l.t("Bestätigter Anschluss", "Allacciamento confermato"),
                yn(q.connected),
                q.reference
            ),
            if s.site == Outcome::Met && q.connected == Some(true) && !q.reference.trim().is_empty()
            {
                DARK
            } else {
                AMBER
            },
        );
    } else {
        b.para(l.t("Einzelwerte oder Vorgabewerte. Leistungsdaten und Faktoren mit dem Netzbetreiber prüfen.","Valori manuali o predefiniti. Verificare potenze e fattori con il gestore."),AMBER);
    }
    b.sub(l.t(
        "Energieträger   /   Fernwärme",
        "Vettori energetici   /   Teleriscaldamento",
    ));
    b.para(l.t("P ist die bezogene Fernwärme. S, T und U sind die nicht erneuerbare, erneuerbare und gesamte Primärenergie in kWh/a. X gibt die Emissionen in kg CO₂e/a an.","P è il calore prelevato. S, T e U sono energia primaria non rinnovabile, rinnovabile e totale in kWh/a. X esprime le emissioni in kg CO₂e/a."),SLATE);
    let head = [
        l.t("Dienst", "Servizio"),
        l.t("Zeile", "Riga"),
        "P",
        "S",
        "T",
        "U",
        "X",
    ];
    let cols = [147., 40., 66., 66., 66., 66., 66.];
    b.row(&head, &cols, true);
    for row in &s.rows {
        let n = |col| number(l, row.value(col));
        b.wrapped_row(
            &head,
            &cols,
            &[
                &row.label(l),
                &row.row.to_string(),
                &n('P'),
                &n('S'),
                &n('T'),
                &n('U'),
                &n('X'),
            ],
            0.,
        );
    }
    let n = |col| number(l, s.sum(col));
    b.row(
        &[
            l.t("Standort gesamt", "Totale sito"),
            "5+77",
            &n('P'),
            &n('S'),
            &n('T'),
            &n('U'),
            &n('X'),
        ],
        &cols,
        true,
    );
    b.para(l.t("Die Vergleichszeilen 23 und 93 sind getrennt ausgewiesen. Die Einstufung des Netzes allein belegt keine vollständige Versorgung.","Le righe di confronto 23 e 93 sono separate. La qualifica della rete da sola non attesta la copertura integrale."),SLATE);
    if let Some(q) = &s.assigned {
        b.space(60.);
        b.para(&format!("SHA-256 · XLSX   {}", q.network.sha256), SLATE);
        b.para(catalogue::URL, PET);
    }
}
