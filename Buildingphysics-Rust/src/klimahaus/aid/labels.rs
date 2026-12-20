//! The DWG layer, spreadsheet menu item and ProCasaClima type number
//! are distinct identifiers. Preserve spacing in the two published menus.
use super::*;

pub(super) fn layer(no: u8, l: Lang) -> String {
    match (l, no <= 15) {
        (Lang::De, true) => format!("{no:02} Wand"),
        (Lang::De, false) => format!("{no:02} Decke (Dach)"),
        (Lang::It, true) => format!("{no:02}_PARETE"),
        (Lang::It, false) => format!("{no:02}_SOLAIO_(TETTO)"),
    }
}
pub(super) fn menu(no: u8, l: Lang) -> String {
    let name = if no <= 15 {
        l.t("Wand", "parete")
    } else {
        l.t("Decke (Dach)", "solaio (tetto)")
    };
    format!("{no:02} {name}")
}
pub(super) fn storey(floor: usize, ground: usize, l: Lang) -> Option<String> {
    let d = i32::try_from(floor)
        .ok()?
        .checked_sub(i32::try_from(ground).ok()?)?;
    if !(-3..=10).contains(&d) {
        return None;
    }
    Some(if l == Lang::It {
        format!("piano {d}")
    } else if d == 0 {
        "EG".to_owned()
    } else if d < 0 {
        format!("{}UG", -d)
    } else {
        format!("{d}OG")
    })
}

pub(super) fn category(code: u8, direction: Option<usize>, l: Lang) -> Option<&'static str> {
    const WALL: [(&str, &str); 8] = [
        ("Nord", "Nord"),
        ("Nordost", "Nordest"),
        ("Ost", "Est"),
        ("Südost", "Sudest"),
        ("Süd", "Sud"),
        ("Südwest", "Sudovest"),
        ("West ", "Ovest "),
        ("Nordwest", "Nordovest"),
    ];
    const ROOF: [(&str, &str); 8] = [
        (
            "Schrägdach nicht hinterlüftet - Nord",
            "tetto a falda non ventilato - Nord",
        ),
        (
            "Schrägdach nicht hinterlüftet - Nordost",
            "tetto a falda non ventilato - Nordest",
        ),
        (
            "Schrägdach nicht hinterlüftet - Ost",
            "tetto a falda non ventilato - Est",
        ),
        (
            "Schrägdach nicht hinterlüftet - Südost",
            "tetto a falda non ventilato - Sudest",
        ),
        (
            "Schrägdach nicht hinterlüftet - Süd",
            "tetto a falda non ventilato - Sud",
        ),
        (
            "Schrägdach nicht hinterlüftet - Südwest",
            "tetto a falda non ventilato - Sudovest",
        ),
        (
            "Schrägdach nicht hinterlüftet - West",
            "tetto a falda non ventilato - Ovest",
        ),
        (
            "Schrägdach nicht hinterlüftet - Nordwest",
            "tetto a falda non ventilato - Nordovest",
        ),
    ];
    const VENTED: [(&str, &str); 8] = [
        (
            "Schrägdach hinterlüftet - Nord",
            "tetto a falda ventilato - Nord",
        ),
        (
            "Schrägdach hinterlüftet - Nordost",
            "tetto a falda ventilato - Nordest",
        ),
        (
            "Schrägdach hinterlüftet - Ost",
            "tetto a falda ventilato - Est",
        ),
        (
            "Schrägdach hinterlüftet - Südost",
            "tetto a falda ventilato - Sudest",
        ),
        (
            "Schrägdach hinterlüftet - Süd",
            "tetto a falda ventilato - Sud",
        ),
        (
            "Schrägdach hinterlüftet - Südwest",
            "tetto a falda ventilato - Sudovest",
        ),
        (
            "Schrägdach hinterlüftet - West",
            "tetto a falda ventilato - Ovest",
        ),
        (
            "Schrägdach hinterlüftet - Nordwest",
            "tetto a falda ventilato - Nordovest",
        ),
    ];
    Some(match code {
        1 | 2 => l.pair(*WALL.get(direction?)?),
        7 => l.pair(*ROOF.get(direction?)?),
        8 => l.pair(*VENTED.get(direction?)?),
        3 => l.t(
            "Aussendecke nach oben nicht hinterlüftet",
            "soffitto esterno non ventilato",
        ),
        4 => l.t(
            "Aussendecke nach oben hinterlüftet",
            "soffitto esterno ventilato",
        ),
        5 => l.t(
            "Aussendecke nach unten nicht hinterlüftet",
            "pavimento esterno non ventilato",
        ),
        6 => l.t(
            "Aussendecke nach unten hinterlüftet",
            "pavimento esterno ventilato",
        ),
        9 => l.t("Wand gegen Erdreich", "parete verso terreno"),
        10 => l.t("Wand gegen Erdreich", "parete verso terreno"),
        12 => l.t("Bodenplatte gegen Erdreich", "pavimento verso terreno"),
        13 => l.t(
            "aufgeständerte Bodenplatte gegen Erdreich",
            "pavimento verso vespaio areato",
        ),
        14 => l.t(
            "Wand gegen unbeheizten Dachraum",
            "parete verso sottotetto non riscaldato",
        ),
        15 => l.t(
            "Decke gegen unbeheizten Dachraum",
            "soffitto verso sottotetto non riscaldato",
        ),
        16 => l.t(
            "Wand gegen Tiefgarage",
            "parete verso autorimessa sotterranea",
        ),
        17 => l.t(
            "Decke gegen Tiefgarage",
            "pavimento verso autorimessa sotterranea",
        ),
        18 => l.t(
            "Wand gegen unbeheizten Wintergarten",
            "parete verso giardino d'inverno non riscaldato",
        ),
        19 => l.t(
            "Wand gegen unbeheizten Keller",
            "parete verso scantinato non riscaldato",
        ),
        20 => l.t(
            "Decke gegen unbeheizten Keller",
            "pavimento verso scantinato non riscaldato",
        ),
        21 => l.t(
            "Wand gegen unbeheiztes Treppenhaus",
            "parete verso vano scala non riscaldato",
        ),
        22 => l.t(
            "Wand zu verglastem Innenhof nicht beheizt",
            "parete verso cortile interno vetrato non riscaldato",
        ),
        23 => l.t(
            "Wand gegen unbeheiztes Pufferraum",
            "parete verso un vano non riscaldato",
        ),
        24 => l.t(
            "Decke nach oben gegen unbeheiztren Pufferraum",
            "soffitto verso un vano non riscaldato",
        ),
        25 => l.t(
            "Decke nach unten gegen unbeheiztren Pufferraum",
            "pavimento verso un vano non riscaldato",
        ),
        26 => l.t(
            "Wand gegen beheiztes Pufferraum",
            "parete verso un altra unità immobiliare riscaldata",
        ),
        27 => l.t(
            "Decke nach oben gegen beheiztren Pufferraum",
            "soffitto verso un altra unità riscaldata",
        ),
        28 => l.t(
            "Decke nach unten gegen beheiztren Pufferraum",
            "pavimento verso un altra unità riscaldata",
        ),
        29 => l.t("Innenwand", "parete interna"),
        30 => l.t("Innendecke", "solaio interno"),
        31 => l.t("Wellness-Außenwand ", "wellness-parete esterna"),
        32 => l.t(
            "Wellness-Außendecke nach oben",
            "wellness-copertura esterna",
        ),
        33 => l.t(
            "Wellness-Außendecke nach unten",
            "wellness-pavimento esterno",
        ),
        _ => return None,
    })
}
pub(super) fn fixed_layers(l: Lang) -> [&'static str; 11] {
    match l {
        Lang::De => [
            "Beh_Bruttogeschossfl",
            "Beh_Nettogeschossfl",
            "Text_Fenster",
            "Fenster",
            "Tür",
            "Text_1",
            "Text_2",
            "Bemassung",
            "Wärmebrücke gelöst",
            "Wärmebrücke nicht gelöst",
            "Legende",
        ],
        Lang::It => [
            "SLR",
            "SNR",
            "TESTO_FINESTRA",
            "FINESTRA",
            "PORTA",
            "TESTO_1",
            "TESTO_2",
            "MISURAZIONE",
            "PT_RISOLTO",
            "PT_NON_RISOLTO",
            "LEGENDA",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_menu_and_layer_have_distinct_identifiers() {
        for l in [Lang::De, Lang::It] {
            let unique = (1..=30).map(|k| layer(k, l)).collect::<BTreeSet<_>>();
            assert_eq!(unique.len(), 30);
            assert_eq!(storey(0, 3, l).unwrap(), l.t("3UG", "piano -3"));
            assert!(storey(0, 4, l).is_none());
            assert!(storey(11, 0, l).is_none());
            for n in 1..=33 {
                if n != 11 {
                    assert!(category(n, Some(0), l).is_some(), "{n}");
                }
            }
            assert!(category(11, Some(6), l).is_none());
            assert!(category(1, None, l).is_none());
            assert!(category(8, None, l).is_none());
            assert_eq!(category(1, Some(6), l), Some(l.t("West ", "Ovest ")));
            assert_eq!(
                category(7, Some(1), l),
                Some(l.t(
                    "Schrägdach nicht hinterlüftet - Nordost",
                    "tetto a falda non ventilato - Nordest"
                ))
            );
        }
        assert_eq!(layer(16, Lang::It), "16_SOLAIO_(TETTO)");
        assert_eq!(menu(16, Lang::It), "16 solaio (tetto)");
    }
}
