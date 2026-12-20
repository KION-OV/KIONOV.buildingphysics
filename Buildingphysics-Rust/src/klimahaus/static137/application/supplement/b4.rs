use super::*;
const GENERATORS: [(&str, &str, &str); 9] = [
    ("air", "Luftwärmepumpe", "Pompa di calore ad aria"),
    ("ground", "Erdwärmepumpe", "Pompa di calore a terra"),
    (
        "water",
        "Grundwasserwärmepumpe",
        "Pompa di calore ad acqua di falda",
    ),
    ("wood", "Holzkessel", "Caldaia a legna"),
    ("chips", "Hackschnitzelkessel", "Caldaia a cippato"),
    ("pellet", "Pelletkessel", "Caldaia a pellet"),
    ("oil", "Ölkessel", "Caldaia a gasolio"),
    (
        "condensing",
        "Gas-Brennwertkessel",
        "Caldaia a condensazione a gas",
    ),
    ("gas", "Gaskessel", "Caldaia a gas"),
];
const EMITTERS: [(&str, u32, &str, &str); 7] = [
    ("radiator", 43, "Heizkörper", "Radiatori"),
    ("convector", 44, "Konvektoren", "Termoconvettori"),
    ("air", 45, "Luftheizung", "Bocchette d’aria"),
    ("fan", 46, "Gebläsekonvektoren", "Ventilconvettori"),
    ("floor", 49, "Fußbodenheizung", "Pavimento radiante"),
    ("ceiling", 48, "Deckenstrahler", "Soffitto radiante"),
    ("wall", 47, "Wandheizung", "Parete radiante"),
];
const HISTORIC: [(&str, u32, &str, &str, &str); 14] = [
    (
        "volume",
        12,
        "Beheiztes Bruttovolumen",
        "Volume lordo riscaldato",
        "m³",
    ),
    (
        "net",
        13,
        "Beheizte Nettogeschossfläche",
        "Superficie netta riscaldata",
        "m²",
    ),
    (
        "shell",
        14,
        "Wärmeabgebende Fläche",
        "Superficie disperdente",
        "m²",
    ),
    (
        "u_mean",
        15,
        "Mittlerer U-Wert",
        "Trasmittanza media",
        "W/(m²K)",
    ),
    (
        "qt",
        16,
        "Transmissionsverluste",
        "Dispersioni per trasmissione",
        "kWh/a",
    ),
    (
        "qv",
        17,
        "Lüftungsverluste",
        "Dispersioni per ventilazione",
        "kWh/a",
    ),
    ("qi", 18, "Interne Gewinne", "Apporti interni", "kWh/a"),
    ("qs", 19, "Solare Gewinne", "Apporti solari", "kWh/a"),
    (
        "heat",
        20,
        "Gemeinde · Heizwärme",
        "Comune · Calore",
        "kWh/a",
    ),
    ("load", 21, "Gemeinde · Heizlast", "Comune · Potenza", "kW"),
    (
        "specific",
        22,
        "Gemeinde · Heizwärme je m²",
        "Comune · Calore per m²",
        "kWh/(m²a)",
    ),
    (
        "heat_bz",
        23,
        "Bozen · Heizwärme",
        "Bolzano · Calore",
        "kWh/a",
    ),
    ("load_bz", 24, "Bozen · Heizlast", "Bolzano · Potenza", "kW"),
    (
        "specific_bz",
        25,
        "Bozen · Heizwärme je m²",
        "Bolzano · Calore per m²",
        "kWh/(m²a)",
    ),
];
pub(super) fn schema(s: &mut schema::List) {
    use Control::*;
    s.choice(
        "basis",
        "Frühere Unterlage",
        "Documento preesistente",
        &[
            (
                "filed",
                0,
                "Hinterlegte Excel-Berechnung 2.0–2.3",
                "Calcolo Excel 2.0–2.3 depositato",
            ),
            (
                "certificate",
                0,
                "Ausweis ohne Gesamtenergieeffizienz",
                "Certificato privo di efficienza complessiva",
            ),
        ],
        true,
    );
    s.text(
        "document",
        0,
        "Dokument und Datum",
        "Documento e data",
        true,
    );
    for (id, x, d, t, u) in HISTORIC {
        s.add(
            id,
            x,
            d,
            t,
            if x < 16 { Positive } else { Amount },
            u,
            false,
        );
    }
    s.section(1);
    s.yesno(
        "ventilation",
        "Mechanische Lüftung",
        "Ventilazione meccanica",
        130,
        129,
        true,
    );
    s.text(
        "product",
        26,
        "Gerät und Hersteller",
        "Apparecchio e produttore",
        false,
    );
    s.text(
        "vent_note",
        27,
        "Anmerkungen zur Lüftung",
        "Note ventilazione",
        false,
    );
    for (id, x, d, t) in EMITTERS {
        s.mark(&format!("emit_{id}"), x, d, t);
    }
    s.section(2);
    for ((id, d, t), x) in GENERATORS
        .into_iter()
        .zip([50, 51, 52, 53, 54, 55, 58, 57, 56])
    {
        s.mark(&format!("heat_{id}"), x, d, t);
    }
    s.add(
        "heating_kw",
        28,
        "Spitzenleistung Heizung",
        "Potenza massima riscaldamento",
        Positive,
        "kW",
        true,
    );
    s.mark("network", 59, "Fernwärmeanschluss", "Teleriscaldamento");
    s.text(
        "network_name",
        29,
        "Standort und Netz",
        "Ubicazione e centrale",
        false,
    );
    s.section(3);
    s.add("units", 30, "Wohneinheiten", "Abitazioni", Count, "", true);
    s.yesno(
        "storage",
        "Warmwasserspeicher",
        "Accumulo ACS",
        199,
        200,
        true,
    );
    s.choice(
        "litres",
        "Speichervolumen",
        "Volume di accumulo",
        &[
            ("80", 201, "80 Liter", "80 litri"),
            ("100", 202, "100 Liter", "100 litri"),
            ("200", 203, "200 Liter", "200 litri"),
            ("500", 204, "500 Liter", "500 litri"),
        ],
        false,
    );
    s.add(
        "other_l",
        31,
        "Abweichendes Volumen",
        "Altro volume",
        Positive,
        "l",
        false,
    );
    s.add(
        "height",
        32,
        "Speicherhöhe",
        "Altezza serbatoio",
        Positive,
        "cm",
        false,
    );
    s.add(
        "diameter",
        33,
        "Speicherdurchmesser",
        "Diametro serbatoio",
        Positive,
        "cm",
        false,
    );
    s.text(
        "storage_note",
        34,
        "Anmerkungen zum Speicher",
        "Note accumulo",
        false,
    );
    s.yesno(
        "separate",
        "Eigene Anlage für Warmwasser",
        "Impianto dedicato all’ACS",
        206,
        205,
        true,
    );
    for ((id, d, t), x) in GENERATORS.into_iter().zip(63..=71) {
        s.mark(&format!("water_{id}"), x, d, t);
    }
    s.text(
        "water_note",
        35,
        "Anmerkungen Warmwasser",
        "Note ACS",
        false,
    );
    s.section(4);
    for (k, de, it, first, addr) in [
        ("thermal", "Solarthermie", "Solare termico", 72, 36),
        ("pv", "Photovoltaik", "Fotovoltaico", 80, 39),
    ] {
        s.yesno(&format!("has_{k}"), de, it, 0, 0, true);
        let thermal = k == "thermal";
        s.add(
            k,
            addr,
            if thermal {
                "Kollektorfläche"
            } else {
                "Spitzenleistung PV"
            },
            if thermal {
                "Superficie collettori"
            } else {
                "Potenza massima FV"
            },
            Positive,
            if thermal { "m²" } else { "kW" },
            false,
        );
        for (i, (part, d, t)) in [
            ("south", "Süd", "Sud"),
            ("east", "Ost", "Est"),
            ("west", "West", "Ovest"),
            ("20", "20°", "20°"),
            ("30", "30°", "30°"),
            ("40", "40°", "40°"),
        ]
        .into_iter()
        .enumerate()
        {
            s.mark(
                &format!("{k}_{part}"),
                first + i as u32,
                &format!("{de} · {d}"),
                &format!("{it} · {t}"),
            );
        }
        s.add(
            &format!("{k}_angle"),
            addr + 1,
            "Abweichende Neigung",
            "Altra inclinazione",
            Angle,
            "°",
            false,
        );
        if thermal {
            s.choice(
                "use",
                "Verwendung",
                "Impiego",
                &[
                    ("water", 271, "Nur Warmwasser", "Solo ACS"),
                    ("both", 272, "Warmwasser und Heizung", "ACS e riscaldamento"),
                ],
                false,
            );
        }
        s.text(
            &format!("{k}_note"),
            addr + 2,
            &format!("Anmerkungen · {de}"),
            &format!("Note · {it}"),
            false,
        );
    }
}
pub(super) fn check(v: &mut Review, s: &Sheet, a: &Application) {
    use Outcome::*;
    v.add(
        "legacy",
        "Ausweis ohne Gesamtenergieeffizienz oder hinterlegte Altberechnung",
        "Certificato privo di efficienza complessiva o calcolo depositato",
        "",
        match a.existing {
            Some(Certificate::Legacy) => Met,
            Some(Certificate::None) if s.get("basis") == "filed" => Met,
            None => Missing,
            _ => Failed,
        },
    );
    if s.get("basis") == "filed" {
        for (id, ..) in HISTORIC {
            v.require(s, id);
        }
        for suffix in ["", "_bz"] {
            if let (Some(q), Some(area), Some(specific)) = (
                s.number(&format!("heat{suffix}")),
                s.number("net"),
                s.number(&format!("specific{suffix}")),
            ) && area > 0.
            {
                let deviation = q / area - specific;
                v.add(
                    &format!("specific{suffix}"),
                    "Heizwärme je m² mit Altunterlagen abgleichen",
                    "Confrontare il calore per m² con la documentazione precedente",
                    &format!("{:.3} kWh/(m²a)", deviation),
                    if deviation.abs() <= 0.50001 {
                        Met
                    } else {
                        Review
                    },
                );
            }
        }
    } else if HISTORIC.iter().any(|e| s.marked(e.0)) {
        v.add(
            "not-filed",
            "Seite 1 nur für die hinterlegte Altberechnung",
            "Pagina 1 solo per il calcolo depositato",
            "",
            Failed,
        );
    }
    if s.get("ventilation") == "no" && s.marked("product") {
        v.add(
            "vent-conflict",
            "Gerät ohne mechanische Lüftung",
            "Apparecchio senza ventilazione meccanica",
            "",
            Failed,
        );
    }
    if s.yes("ventilation") {
        v.require(s, "product");
        v.add(
            "photo",
            "Foto der Lüftungsanlage beilegen",
            "Allegare una foto della ventilazione",
            "",
            Review,
        );
    }
    v.need(
        "emitters",
        "Wärmeabgabe auswählen",
        "Selezionare emissione",
        EMITTERS.iter().any(|f| s.yes(&format!("emit_{}", f.0))),
    );
    let generator = |p: &str| GENERATORS.iter().any(|f| s.yes(&format!("{p}_{}", f.0)));
    v.need(
        "generators",
        "Wärmeerzeugung auswählen",
        "Selezionare generazione",
        s.yes("network") || generator("heat"),
    );
    if s.yes("network") {
        v.require(s, "network_name");
    } else if s.marked("network_name") {
        v.add(
            "network-conflict",
            "Netzangabe ohne Fernwärmeanschluss",
            "Centrale indicata senza allacciamento al teleriscaldamento",
            "",
            Failed,
        );
    }
    let measures = s.marked("height") || s.marked("diameter");
    let volume = s.marked("litres") || s.marked("other_l");
    if s.yes("storage") {
        if measures {
            v.require(s, "height");
            v.require(s, "diameter");
        }
        v.need(
            "size",
            "Speichervolumen oder Abmessungen angeben",
            "Indicare volume o dimensioni del serbatoio",
            volume || measures,
        );
    } else if measures || volume {
        v.add(
            "storage-fields",
            "Speicherangaben ohne Speicher",
            "Dimensioni senza accumulo",
            "",
            Failed,
        );
    }
    if s.marked("litres") && s.marked("other_l") {
        v.add(
            "volume-choice",
            "Nur ein Speichervolumen auswählen",
            "Indicare un solo volume di accumulo",
            "",
            Failed,
        );
    }
    if s.yes("separate") {
        v.need(
            "hot-water",
            "Warmwassererzeuger auswählen",
            "Indicare la generazione ACS",
            generator("water"),
        );
    } else if generator("water") {
        v.add(
            "water-device",
            "Getrennte Warmwasseranlage prüfen",
            "Verificare impianto ACS separato",
            "",
            Failed,
        );
    }
    for k in ["thermal", "pv"] {
        let has = |q: &[&str]| q.iter().any(|p| s.yes(&format!("{k}_{p}")));
        let facing = has(&["south", "east", "west"]);
        let angle = has(&["20", "30", "40"]) || s.marked(&format!("{k}_angle"));
        if s.yes(&format!("has_{k}")) {
            v.require(s, k);
            v.need(
                &format!("{k}-direction"),
                "Ausrichtung auswählen",
                "Scegliere orientamento",
                facing,
            );
            v.need(
                &format!("{k}-slope"),
                "Neigung angeben",
                "Indicare inclinazione",
                angle,
            );
            if k == "thermal" {
                v.require(s, "use");
            }
        } else if s.marked(k) || angle || facing || k == "thermal" && s.marked("use") {
            v.add(
                &format!("{k}-absent"),
                "Anlagendaten und Auswahl prüfen",
                "Verificare dati e scelta dell’impianto",
                k,
                Failed,
            );
        }
    }
    v.add("original","Frühere Werte nur aus den hinterlegten Unterlagen übernehmen. Das reguläre Ansuchen und die Fotos ergänzen.","Riportare solo i dati dei documenti depositati. Allegare la domanda ordinaria e le foto.","",Review);
}
pub(super) fn historic(k: &str) -> bool {
    HISTORIC.iter().any(|e| e.0 == k)
}
