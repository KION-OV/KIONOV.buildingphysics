//! The installed 1.3.7 document owns the selectable values.
use super::*;
pub const SHEET: &str = "BACS";
pub const GROUPS: [(&str, &str); 5] = [
    ("Heizung", "Riscaldamento"),
    ("Warmwasser", "ACS"),
    ("Kühlung", "Raffrescamento"),
    ("Lüftung", "Ventilazione"),
    ("Beleuchtung", "Illuminazione"),
];
pub const BANDS: [(u8, u8); 5] = [(18, 25), (28, 32), (35, 42), (45, 51), (54, 55)];
pub const ACTIVE: [&str; 5] = ["Z12", "AD12", "AH12", "AL12", "AP12"];

pub fn caption(n: u8, l: Lang) -> String {
    match n {
        18 | 35 => l.t("Temperatur im Raum", "Temperatura ambiente").into(),
        19 | 36 => l.t("Flächensystem", "Sistema radiante").into(),
        20 | 37 => l
            .t("Temperatur der Verteilung", "Temperatura di distribuzione")
            .into(),
        21 | 38 => l.t("Umwälzpumpe", "Pompa di circolazione").into(),
        22 | 39 => l.t("Betriebszeiten", "Orari di funzionamento").into(),
        23 | 24 => format!(
            "{} {}",
            l.t("Erzeugertemperatur", "Temperatura generatore"),
            n - 22
        ),
        25 | 42 => l
            .t("Reihenfolge der Erzeuger", "Priorità dei generatori")
            .into(),
        28..=32 => format!(
            "{} {}",
            l.t("Warmwasser · Funktion", "ACS · funzione"),
            n - 27
        ),
        40 => l
            .t(
                "Heizung und Kühlung verriegeln",
                "Interblocco caldo e freddo",
            )
            .into(),
        41 => l
            .t(
                "Temperatur des Kälteerzeugers",
                "Temperatura del refrigeratore",
            )
            .into(),
        45 => l.t("Luftmenge im Raum", "Portata nel locale").into(),
        46 => l.t("Luftmenge am Gerät", "Portata in centrale").into(),
        47 => l.t("Frostschutz", "Protezione antigelo").into(),
        48 => l
            .t("Überhitzung vermeiden", "Prevenzione del surriscaldamento")
            .into(),
        49 => l.t("Freie Kühlung", "Raffrescamento gratuito").into(),
        50 => l
            .t("Sollwert der Zuluft", "Regolazione aria immessa")
            .into(),
        51 => l.t("Feuchteregelung", "Regolazione umidità").into(),
        54 => l.t("Anwesenheit", "Presenza").into(),
        55 => l.t("Tageslicht", "Luce naturale").into(),
        _ => format!("V{n}"),
    }
}
pub(super) fn groups(l: Lang) -> Vec<Form> {
    let mut mode = Form::new(l.t("Verfahren und Klassen", "Metodo e classi"));
    mode.add(
        SHEET,
        "V8",
        l.t("BACS-Verfahren", "Metodo BACS"),
        "",
        Choice,
    );
    let mut out = vec![mode];
    for ((de, it), (first, last)) in GROUPS.into_iter().zip(BANDS) {
        let mut f = Form::new(l.t(de, it));
        if first == 45 {
            f.add(
                SHEET,
                "V44",
                l.t("Lüftung berücksichtigen", "Includi ventilazione"),
                "",
                Flag,
            );
        }
        for n in first..=last {
            f.add(SHEET, format!("V{n}"), caption(n, l), "", Choice);
        }
        out.push(f);
    }
    out
}
