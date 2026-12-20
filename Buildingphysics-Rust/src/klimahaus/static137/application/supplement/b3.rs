use super::*;
const HEAT: [(&str, &str, &str); 3] = [
    ("central", "Zentralheizung", "Centrale"),
    ("unit", "Etagenheizung", "Autonomo"),
    ("stove", "Einzelöfen", "Stufe"),
];
const FUELS: [(&str, &str, &str); 7] = [
    ("gas", "Gas", "Gas"),
    ("oil", "Heizöl", "Gasolio"),
    ("pellet", "Pellets", "Pellet"),
    ("wood", "Stückholz", "Legna in pezzi"),
    ("network", "Fernwärme", "Teleriscaldamento"),
    ("chips", "Hackschnitzel", "Cippato"),
    ("power", "Strom", "Elettricità"),
];
const FUEL_BUTTONS: [[u32; 7]; 3] = [
    [5556, 5561, 5566, 5571, 5576, 5581, 5586],
    [5592, 5597, 5602, 5607, 5612, 5617, 5622],
    [5627, 5632, 5637, 5642, 5647, 5652, 5657],
];
const GLASS: [(&str, &str, &str, u32, u32); 4] = [
    ("single", "Einfachglas", "Vetro singolo", 5475, 209),
    ("double", "Doppelfenster", "Vetratura doppia", 5480, 203),
    ("sealed", "Isolierglas", "Vetro isolante", 5485, 204),
    ("low_e", "Wärmeschutzglas", "Vetri termici", 5490, 205),
];
pub(super) fn schema(s: &mut schema::List) {
    use Control::*;
    s.text(
        "applicant",
        1843,
        "Antragstellende Person",
        "Richiedente",
        true,
    );
    s.text("phone", 1844, "Telefon", "Telefono", true);
    s.text("pec", 1845, "PEC", "PEC", false);
    s.text("email", 1846, "E-Mail", "E-mail", true);
    s.text("tax", 1847, "Steuernummer", "Codice fiscale", true);
    s.text("owners", 1849, "Eigentümer", "Proprietari", true);
    s.yesno(
        "digital",
        "Digitale Unterschrift geplant",
        "Prevista firma digitale",
        0,
        0,
        true,
    );
    s.section(1);
    s.choice(
        "usage",
        "Gebäudeart",
        "Destinazione d’uso",
        &[
            ("residential", 1868, "Wohngebäude", "Residenziale"),
            (
                "office",
                1869,
                "Büro oder Dienstleistung",
                "Uffici o servizi",
            ),
            (
                "industry",
                1870,
                "Industrie oder Handwerk",
                "Industria o artigianato",
            ),
            ("hotel", 1871, "Hotel oder Pension", "Hotel o pensione"),
            ("school", 1872, "Schule", "Scuola"),
            ("sport", 1873, "Sport", "Sport"),
            ("food", 1874, "Gastronomie", "Ristorante"),
            ("hospital", 1875, "Krankenhaus", "Ospedale"),
            ("other", 1876, "Andere Nutzung", "Altra destinazione"),
        ],
        true,
    );
    s.text(
        "usage_other",
        182,
        "Weitere Nutzung",
        "Altra destinazione",
        false,
    );
    s.add("units", 184, "Wohnungen", "Abitazioni", Count, "", true);
    s.text(
        "original",
        187,
        "Ursprünglicher Bau",
        "Edificio originario",
        false,
    );
    for (j, (x, y)) in [(185, 198), (188, 194), (186, 190)].into_iter().enumerate() {
        let n = j + 1;
        s.add(
            &format!("year_{n}"),
            x,
            &format!("Umbau {n} · Jahr"),
            &format!("Intervento {n} · Anno"),
            Year,
            "",
            false,
        );
        s.text(
            &format!("works_{n}"),
            y,
            &format!("Umbau {n} · Beschreibung"),
            &format!("Intervento {n} · Descrizione"),
            false,
        );
    }
    s.add(
        "perimeter",
        195,
        "Umfang im Erdgeschoss",
        "Perimetro al piano terra",
        Positive,
        "m",
        true,
    );
    s.add(
        "footprint",
        191,
        "Überbaute Fläche im Erdgeschoss",
        "Superficie al piano terra",
        Positive,
        "m²",
        true,
    );
    s.add(
        "net",
        197,
        "Beheizte Nettogeschossfläche",
        "Superficie netta riscaldata",
        Positive,
        "m²",
        true,
    );
    s.add(
        "height",
        192,
        "Mittlere lichte Geschosshöhe",
        "Altezza netta media",
        Positive,
        "m",
        true,
    );
    s.add(
        "heated",
        189,
        "Beheizte Geschosse",
        "Piani riscaldati",
        Count,
        "",
        true,
    );
    s.add(
        "unheated",
        193,
        "Unbeheizte Geschosse",
        "Piani non riscaldati",
        Count,
        "",
        true,
    );
    s.section(2);
    for (id, x, d, t) in [
        ("stone", 6928, "Wand · Stein", "Pareti · Pietra"),
        ("brick", 6943, "Wand · Ziegel", "Pareti · Laterizio"),
        ("wood", 6933, "Wand · Holz", "Pareti · Legno"),
        (
            "concrete",
            6948,
            "Wand · Stahlbeton",
            "Pareti · Calcestruzzo armato",
        ),
    ] {
        s.mark(id, x, d, t);
    }
    s.yesno(
        "wall_insulated",
        "Wände gedämmt",
        "Pareti isolate",
        5144,
        5159,
        true,
    );
    s.text("wall_note", 199, "Anmerkung zur Wand", "Nota pareti", false);
    s.mark("roof_wood", 6997, "Dach · Holz", "Copertura · Legno");
    s.mark(
        "roof_slab",
        7002,
        "Dach · Ziegel oder Stahlbeton",
        "Copertura · Laterocemento o c.a.",
    );
    s.yesno(
        "roof_insulated",
        "Dach oder oberste Decke gedämmt",
        "Copertura o ultimo solaio isolati",
        5218,
        5228,
        true,
    );
    s.mark(
        "floor_wood",
        7023,
        "Kellerdecke · Holz",
        "Solaio cantina · Legno",
    );
    s.mark(
        "floor_slab",
        7028,
        "Kellerdecke · Ziegel oder Stahlbeton",
        "Solaio cantina · Laterocemento o c.a.",
    );
    s.yesno(
        "floor_insulated",
        "Decke gegen Keller oder Garage gedämmt",
        "Solaio verso cantina o garage isolato",
        5273,
        5283,
        false,
    );
    s.section(3);
    for (id, d, t, x, y) in GLASS.into_iter().chain([
        (
            "central",
            "Zentralheizung",
            "Riscaldamento centrale",
            5495,
            207,
        ),
        ("unit", "Etagenheizung", "Riscaldamento autonomo", 5500, 208),
        ("stove", "Einzelöfen", "Stufe", 5505, 206),
        (
            "other_heat",
            "Andere Heizung",
            "Altro riscaldamento",
            5510,
            210,
        ),
    ]) {
        s.mark(id, x, d, t);
        s.add(
            &format!("{id}_year"),
            y,
            &format!("{d} · Einbau"),
            &format!("{t} · Installazione"),
            Year,
            "",
            false,
        );
    }
    s.text(
        "heat_name",
        211,
        "Andere Heizung spezifizieren",
        "Specificare il riscaldamento",
        false,
    );
    s.section(4);
    for (index, (typ, d, t)) in HEAT.into_iter().enumerate() {
        for ((fuel, de, it), x) in FUELS.into_iter().zip(FUEL_BUTTONS[index]) {
            s.mark(
                &format!("{typ}_{fuel}"),
                x,
                &format!("{d} · {de}"),
                &format!("{t} · {it}"),
            );
        }
        s.text(
            &format!("{typ}_other"),
            [213, 218, 221][index],
            &format!("{d} · Sonstiges"),
            &format!("{t} · Altro"),
            false,
        );
    }
    s.section(5);
    s.add(
        "heating_kw",
        5543,
        "Installierte Heizleistung",
        "Potenza termica installata",
        Positive,
        "kW",
        true,
    );
    for (key, x, d, t) in [
        ("radiator", 5662, "Heizkörper", "Radiatori"),
        ("surface", 5671, "Fußbodenheizung", "Pavimento radiante"),
        (
            "combined",
            5676,
            "Kombinierte Abgabe",
            "Emissione combinata",
        ),
        (
            "water_heating",
            5681,
            "Warmwasser über Heizung",
            "ACS da riscaldamento",
        ),
        (
            "water_solar",
            5691,
            "Warmwasser mit Solarunterstützung",
            "ACS con solare",
        ),
        (
            "water_electric",
            5686,
            "Elektroboiler ganzjährig",
            "Boiler elettrico annuale",
        ),
        (
            "water_summer",
            5696,
            "Elektroboiler im Sommer",
            "Boiler elettrico estivo",
        ),
    ] {
        s.mark(key, x, d, t);
    }
    s.text(
        "emission_other",
        214,
        "Andere Wärmeabgabe",
        "Altra emissione",
        false,
    );
    s.text(
        "water_other",
        219,
        "Andere Warmwasserbereitung",
        "Altra produzione ACS",
        false,
    );
    s.mark(
        "no_thermal",
        5701,
        "Keine Solarthermie",
        "Nessun solare termico",
    );
    s.add(
        "thermal",
        215,
        "Kollektorfläche",
        "Superficie collettori",
        Positive,
        "m²",
        false,
    );
    s.mark("no_pv", 5706, "Keine Photovoltaik", "Nessun fotovoltaico");
    s.add(
        "pv_area",
        6306,
        "PV-Fläche",
        "Superficie FV",
        Positive,
        "m²",
        false,
    );
    s.add(
        "pv_power",
        217,
        "PV-Leistung",
        "Potenza FV",
        Positive,
        "kWp",
        false,
    );
    s.yesno(
        "ventilation",
        "Mechanische Lüftung",
        "Ventilazione meccanica",
        6862,
        6808,
        true,
    );
    s.section(6);
    for (fuel, d, t, unit, qty, eur) in [
        ("gas", "Gas", "Gas", "m³", 8141, 8380),
        ("pellet", "Pellets", "Pellet", "kg", 8157, 8382),
        ("chips", "Hackschnitzel", "Cippato", "kg", 8168, 8384),
        ("oil", "Heizöl", "Gasolio", "l", 8179, 8386),
        ("wood", "Stückholz", "Legna in pezzi", "kg", 8190, 8388),
    ] {
        for (tag, title, caption, u, id) in [
            ("qty", "Verbrauch", "Consumo", unit, qty),
            ("eur", "Kosten", "Costo", "€", eur),
        ] {
            s.add(
                &format!("{tag}_{fuel}"),
                id,
                &format!("{d} · {title}"),
                &format!("{t} · {caption}"),
                Amount,
                u,
                false,
            );
        }
    }
    s.add(
        "eur_network",
        8390,
        "Fernwärmekosten",
        "Costo teleriscaldamento",
        Amount,
        "€",
        false,
    );
    s.text(
        "other_use",
        222,
        "Anderer Verbrauch mit Einheit",
        "Altro consumo con unità",
        false,
    );
    s.text(
        "other_name",
        223,
        "Anderer Energieträger",
        "Altro vettore",
        false,
    );
}
pub(super) fn project(a: &Application) -> Vec<(Field, u32)> {
    use Field::*;
    [
        (Title, 1848),
        (Zip, 1850),
        (Town, 1851),
        (Street, 1852),
        (House, 1853),
        (Parcel, 1854),
        (Cadastre, 1855),
        (First, 153),
        (Last, 160),
        (PrivateTax, 161),
        (PrivateEmail, 156),
        (Company, 159),
        (Vat, 154),
        (CompanyTax, 155),
        (CompanyEmail, 157),
        (CompanyPec, 170),
        (Destination, 176),
        (Office, 166),
        (Cup, 165),
        (Cig, 164),
        (InvoiceZip, 168),
        (InvoiceTown, 177),
        (InvoiceStreet, 167),
        (InvoiceHouse, 163),
    ]
    .into_iter()
    .filter(|(k, _)| k.group().active(a.contact, a.recipient))
    .collect()
}
pub(super) const PREVIOUS: [(&str, u32); 12] = [
    ("qty_gas", 5850),
    ("qty_pellet", 5857),
    ("qty_chips", 5864),
    ("qty_oil", 5871),
    ("qty_wood", 5878),
    ("other_use", 5885),
    ("eur_gas", 5904),
    ("eur_pellet", 5905),
    ("eur_chips", 5906),
    ("eur_oil", 5907),
    ("eur_wood", 5908),
    ("eur_network", 5909),
];
pub(super) fn check(v: &mut Review, s: &Sheet, a: &Application, plan: &Fields) {
    use Outcome::*;
    let eligible = match (a.built, a.unrenovated) {
        (Some(n), _) if n >= 1991 => Failed,
        (_, Some(false)) => Failed,
        (Some(_), Some(true)) => Met,
        _ => Missing,
    };
    v.add(
        "legacy",
        "Baujahr vor 1991 und wesentliche Bauteile unsaniert",
        "Prima del 1991 senza risanamento delle parti essenziali",
        &a.built.map(|y| y.to_string()).unwrap_or_default(),
        eligible,
    );
    for (field, _) in project(a) {
        let val = a.field(plan, field);
        if val.trim().is_empty() && !field.optional(a.code) {
            v.add(
                &format!("field-{field:?}"),
                field.label(Lang::De),
                field.label(Lang::It),
                "",
                Missing,
            );
        }
    }
    v.need(
        "invoice",
        "Rechnungsempfänger festlegen",
        "Definire il destinatario della fattura",
        a.recipient.is_some(),
    );
    if a.recipient == Some(Recipient::Public) {
        v.add(
            "split",
            "Split Payment selbst prüfen und eintragen",
            "Verificare e indicare lo split payment",
            "",
            Review,
        );
    }
    if s.get("usage") == "other" {
        v.require(s, "usage_other");
    }
    for i in 1..=3 {
        let y = format!("year_{i}");
        let entry = format!("works_{i}");
        if s.marked(&entry) {
            v.require(s, &y);
        }
        if s.marked(&y) {
            v.require(s, &entry);
        }
        if let Some((built, work)) = a.built.zip(s.number(&y))
            && work < built as f64
        {
            v.add(
                &format!("before-{i}"),
                "Umbau vor Errichtung prüfen",
                "Verificare intervento prima della costruzione",
                &i.to_string(),
                Failed,
            );
        }
    }
    let yes = |q: &[&str]| q.iter().any(|k| s.yes(k));
    v.need(
        "walls",
        "Wandaufbau zuordnen",
        "Indicare il tipo di parete",
        yes(&["stone", "brick", "wood", "concrete"]),
    );
    v.need(
        "roof",
        "Dachaufbau zuordnen",
        "Indicare la copertura",
        yes(&["roof_wood", "roof_slab"]),
    );
    if yes(&["floor_wood", "floor_slab"]) {
        v.require(s, "floor_insulated");
    }
    v.need(
        "glass",
        "Verglasungsarten angeben",
        "Indicare le vetrature",
        GLASS.iter().any(|t| s.yes(t.0)),
    );
    v.need(
        "heat",
        "Heizung angeben",
        "Indicare il riscaldamento",
        yes(&["central", "unit", "stove", "other_heat"]),
    );
    for (k, _, _) in HEAT {
        let has =
            FUELS.iter().any(|r| s.yes(&format!("{k}_{}", r.0))) || s.marked(&format!("{k}_other"));
        if s.yes(k) {
            v.need(
                &format!("{k}-fuel"),
                "Energieträger ergänzen",
                "Integrare il vettore energetico",
                has,
            );
        } else if has {
            v.add(
                &format!("{k}-type"),
                "Energieträger ohne Heizungsart",
                "Vettore senza tipo di impianto",
                k,
                Failed,
            );
        }
    }
    for k in GLASS
        .iter()
        .map(|t| t.0)
        .chain(["central", "unit", "stove", "other_heat"])
    {
        let year = format!("{k}_year");
        if s.yes(k) {
            v.require(s, &year);
        } else if s.marked(&year) {
            v.add(
                &format!("{k}-selection"),
                "Einbaujahr ohne Auswahl",
                "Anno senza selezione",
                k,
                Failed,
            );
        }
    }
    if s.yes("other_heat") {
        v.require(s, "heat_name");
    }
    v.need(
        "emission",
        "Wärmeabgabe prüfen",
        "Verificare emissione",
        yes(&["radiator", "surface", "combined"]) || s.marked("emission_other"),
    );
    v.need(
        "dhw",
        "Warmwasserbereitung prüfen",
        "Verificare produzione ACS",
        yes(&[
            "water_heating",
            "water_solar",
            "water_electric",
            "water_summer",
        ]) || s.marked("water_other"),
    );
    for (key, items) in [
        ("no_thermal", &["thermal"][..]),
        ("no_pv", &["pv_area", "pv_power"][..]),
    ] {
        if s.yes(key)
            && (items.iter().any(|k| s.marked(k)) || (key == "no_thermal" && s.yes("water_solar")))
        {
            v.add(
                key,
                "Anlage und fehlende Anlage gleichzeitig angegeben",
                "Indicati sia presenza che assenza dell’impianto",
                key,
                Failed,
            );
        } else if !s.yes(key) {
            for k in items {
                v.require(s, k);
            }
        }
    }
    if s.marked("other_use") {
        v.require(s, "other_name");
    }
    v.add("attachments","Fotos aller Gebäudeseiten, Fensterarten, Wärmeabgabe, Wärmeerzeuger und weiterer Anlagen beilegen.","Allegare le foto dei lati, dei serramenti, dell’emissione, dei generatori e degli altri impianti.","",Review);
    v.add(
        "signature",
        "Unterschrift und Vertretung prüfen. Ohne digitale Signatur Ausweise beilegen.",
        "Verificare firma e rappresentanza. Senza firma digitale allegare documenti d’identità.",
        "",
        Review,
    );
}
