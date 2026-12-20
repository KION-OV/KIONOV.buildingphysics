//! Electrical auxiliaries in the local 1.3.7 template. The nominal power
//! and switching schedule belong to the energy model, the EEI to the label.
use super::*;
pub const SHEET: &str = "Elektr Ener - Ausil elettrici";
pub const GROUPS: [(u32, u32, &str, &str); 8] = [
    (9, 15, "Heizung · Übergabe", "Riscaldamento · emissione"),
    (18, 29, "Heizung · Pumpen", "Riscaldamento · pompe"),
    (
        30,
        41,
        "Heizung · Ventilatoren",
        "Riscaldamento · ventilatori",
    ),
    (51, 56, "Kühlung · Übergabe", "Raffrescamento · emissione"),
    (59, 70, "Kühlung · Pumpen", "Raffrescamento · pompe"),
    (
        71,
        82,
        "Kühlung · Ventilatoren",
        "Raffrescamento · ventilatori",
    ),
    (91, 93, "Warmwasser · Zirkulation", "ACS · ricircolo"),
    (94, 99, "Warmwasser · Pumpen", "ACS · pompe"),
];
pub(super) fn groups(l: Lang) -> Vec<Form> {
    let mut setup = Form::new(l.t("Berechnungsart und Erzeugung", "Metodo e generazione"));
    setup.add(
        SHEET,
        "L5",
        l.t("Hilfsenergie", "Energia ausiliaria"),
        "",
        Choice,
    );
    for (row, service) in [
        (44, l.t("Heizung", "Riscaldamento")),
        (101, l.t("Warmwasser", "ACS")),
    ] {
        for (col, de, it) in [
            ('E', "Kessel", "Caldaia"),
            ('F', "Wärmepumpe", "Pompa di calore"),
            ('H', "BHKW", "Cogeneratore"),
            ('J', "Fernwärme", "Teleriscaldamento"),
        ] {
            setup.add(
                SHEET,
                format!("{col}{row}"),
                format!("{service} · {}", l.t(de, it)),
                "W",
                Positive,
            );
        }
    }
    setup.fields(
        SHEET,
        l,
        &[
            (
                "E85",
                "Kühlung · Hilfsleistung außerhalb EER",
                "Raffrescamento · ausiliari esclusi da EER",
                "W",
                Positive,
            ),
            (
                "L85",
                "Kühlung · Drehzahl",
                "Raffrescamento · velocità",
                "",
                Choice,
            ),
            (
                "M85",
                "Kühlung · Betriebsart",
                "Raffrescamento · funzionamento",
                "",
                Choice,
            ),
        ],
    );
    let mut list = vec![setup];
    for (_, _, de, it) in GROUPS {
        list.push(Form::new(l.t(de, it)));
    }
    list
}
pub(super) fn rows(form: usize) -> Vec<u32> {
    if form == 0 {
        return vec![];
    }
    GROUPS
        .get(form - 1)
        .map(|&(s, e, _, _)| (s..=e).collect())
        .unwrap_or_default()
}
pub(super) fn detail(f: &mut Form, l: Lang, row: u32) {
    let sh = SHEET;
    if matches!(row,9..=15|51..=56) {
        f.block(
            sh,
            l,
            row,
            &[
                ('L', 0, "Art der Übergabe", "Tipo di emissione", "", Choice),
                ('E', 0, "Stückzahl", "Quantità", "", Count),
                ('M', 0, "Volumenstrom", "Portata volumetrica", "", Choice),
                ('N', 0, "Betriebsart", "Funzionamento", "", Choice),
            ],
        );
    } else if matches!(row,18..=41|59..=82|91..=99) {
        f.block(
            sh,
            l,
            row,
            &[
                (
                    'E',
                    0,
                    "Elektrische Leistung",
                    "Potenza elettrica",
                    "W",
                    Positive,
                ),
                ('L', 0, "Drehzahl", "Velocità", "", Choice),
            ],
        );
        if matches!(row, 91..=93) {
            f.add(
                sh,
                format!("J{row}"),
                l.t("Betriebsstunden pro Tag", "Ore di esercizio al giorno"),
                "h",
                Hours,
            );
        } else {
            f.add(
                sh,
                format!("M{row}"),
                l.t("Betriebsart", "Funzionamento"),
                "",
                Choice,
            );
        }
    }
}
