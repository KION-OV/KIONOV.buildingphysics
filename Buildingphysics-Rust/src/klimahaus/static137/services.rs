//! Typed data-entry forms. All calculations still use the same template
//! inputs. Dynamic choices and their indices belong to the loaded document.
use super::*;

pub const PLANT: usize = 13;
pub const BUDGET: usize = 14;
pub const WATER: usize = 15;
pub const EARTH: usize = 16;
pub const SETUP: usize = 17;
pub const CUSTOM: usize = 18;
pub const AUXILIARY: usize = 20;
pub mod automation;
pub mod auxiliary;
pub const AUTOMATION: usize = 21;
pub fn guided(pg: usize) -> bool {
    matches!(pg, PLANT..=CUSTOM | AUXILIARY | AUTOMATION)
}
pub const ECON: &str = "Daten-Dati";
pub const INVEST: &str = "Investition-Investimento";
pub const OPERATE: &str = "Betrieb-Esercizio";
const RAIN: &str = "Wkw-idrico";
const SOIL: &str = "calc boden-terr(det)";
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Number,
    Positive,
    Count,
    Ratio,
    Rate,
    Percent,
    Hours,
    Text,
    Choice,
    Flag,
}
use Kind::*;
#[derive(Clone, Debug)]
pub struct Item {
    pub sheet: &'static str,
    pub cell: String,
    pub name: String,
    pub unit: &'static str,
    pub kind: Kind,
}
impl Item {
    pub fn id(&self) -> String {
        format!("{}!{}", self.sheet, self.cell)
    }
    pub fn scale(&self) -> f64 {
        if matches!(self.kind, Ratio | Rate) {
            100.
        } else {
            1.
        }
    }
    pub fn parse(&self, raw: &str) -> Result<Input> {
        let s = raw.trim();
        if s.is_empty() {
            return Ok(Input::Blank);
        }
        if self.kind == Text {
            let v = Input::from(s);
            v.check()?;
            return Ok(v);
        }
        let n = s
            .replace(',', ".")
            .parse::<f64>()
            .context("Zahl / Numero")?;
        ensure!(n.is_finite() && n.abs() < 1e15, "Zahl / Numero");
        match self.kind {
            Ratio | Percent => ensure!((0. ..=100.).contains(&n), "0–100 %"),
            Hours => ensure!((0. ..=24.).contains(&n), "0–24 h"),
            Count => ensure!(
                n.fract() == 0. && n >= 0.,
                "Ganze Zahl ≥ 0 / Numero intero ≥ 0"
            ),
            Positive => ensure!(n >= 0., "≥ 0"),
            Flag => bail!("Ja oder nein / Sì o no"),
            _ => (),
        }
        Ok((n / self.scale()).into())
    }
    pub fn value(&self, x: &Input) -> String {
        match x {
            Input::Number(a) => {
                let n = a * self.scale();
                if self.kind == Ratio && (n - n.round()).abs() < 1e-10 {
                    n.round().to_string()
                } else {
                    n.to_string()
                }
            }
            _ => x.display(),
        }
    }
}
pub struct Form {
    pub title: String,
    pub items: Vec<Item>,
}
impl Form {
    fn new(name: impl Into<String>) -> Self {
        Self {
            title: name.into(),
            items: vec![],
        }
    }
    fn add(
        &mut self,
        sh: &'static str,
        cell: impl Into<String>,
        name: impl Into<String>,
        unit: &'static str,
        kind: Kind,
    ) {
        self.items.push(Item {
            sheet: sh,
            cell: cell.into(),
            name: name.into(),
            unit,
            kind,
        });
    }
    fn fields(
        &mut self,
        sh: &'static str,
        l: Lang,
        rows: &[(&str, &str, &str, &'static str, Kind)],
    ) {
        for &(addr, de, it, unit, kind) in rows {
            self.add(sh, addr, l.t(de, it), unit, kind);
        }
    }
    fn block(
        &mut self,
        sh: &'static str,
        l: Lang,
        base: u32,
        rows: &[(char, u32, &str, &str, &'static str, Kind)],
    ) {
        for &(col, offset, de, it, unit, kind) in rows {
            self.add(
                sh,
                format!("{col}{}", base + offset),
                l.t(de, it),
                unit,
                kind,
            );
        }
    }
}
fn plant(l: Lang) -> Vec<Form> {
    let mut list = Vec::new();
    let mut f = Form::new(l.t("Heizung und Regelung", "Riscaldamento e regolazione"));
    f.fields(
        HEAT,
        l,
        &[
            ("L7", "Wärmeabgabe", "Emissione", "", Choice),
            (
                "K8",
                "Verteilungswirkungsgrad",
                "Rendimento di distribuzione",
                "%",
                Ratio,
            ),
            ("L9", "Regelung", "Regolazione", "", Choice),
            ("M9", "Regler", "Regolatore", "", Choice),
            ("L10", "Wärmespeicher", "Accumulo", "", Choice),
            ("M10", "Aufstellung", "Posizione", "", Choice),
            ("L62", "Sensible Wärme", "Calore sensibile", "", Choice),
            ("L63", "Latente Wärme", "Calore latente", "", Choice),
        ],
    );
    list.push(f);
    for dedicated in [false, true] {
        let (sheet, start, title) = if dedicated {
            (
                DHW,
                37,
                l.t("Wärmepumpe für Warmwasser", "Pompa di calore per ACS"),
            )
        } else {
            (HEAT, 114, l.t("Wärmepumpe", "Pompa di calore"))
        };
        let mut f = Form::new(title);
        f.block(
            sheet,
            l,
            start,
            &[
                (
                    'L',
                    0,
                    "Wärmepumpe aktiv",
                    "Pompa di calore attiva",
                    "",
                    Flag,
                ),
                ('L', 1, "Ausführung", "Tipologia", "", Choice),
                ('L', 2, "Wärmequelle", "Fonte di calore", "", Choice),
                ('L', 3, "Energieträger", "Vettore energetico", "", Choice),
            ],
        );
        if !dedicated {
            f.add(
                sheet,
                "J118",
                l.t("Deckung Heizung", "Copertura riscaldamento"),
                "%",
                Ratio,
            );
        }
        f.block(
            sheet,
            l,
            if dedicated { 41 } else { 119 },
            &[
                ('J', 0, "Deckung Warmwasser", "Copertura ACS", "%", Ratio),
                (
                    'J',
                    1,
                    "Elektrische Leistung",
                    "Potenza elettrica",
                    "kW",
                    Positive,
                ),
                (
                    'H',
                    2,
                    "Quellentemperatur 1",
                    "Temperatura sorgente 1",
                    "°C",
                    Number,
                ),
                (
                    'H',
                    4,
                    "Quellentemperatur 2",
                    "Temperatura sorgente 2",
                    "°C",
                    Number,
                ),
                (
                    'I',
                    2,
                    "Vorlauftemperatur 1",
                    "Temperatura mandata 1",
                    "°C",
                    Number,
                ),
                (
                    'I',
                    3,
                    "Vorlauftemperatur 2",
                    "Temperatura mandata 2",
                    "°C",
                    Number,
                ),
                (
                    'J',
                    2,
                    "COP 1 · Quelle 1, Vorlauf 1",
                    "COP 1 · sorgente 1, mandata 1",
                    "",
                    Positive,
                ),
                (
                    'J',
                    3,
                    "COP 2 · Quelle 1, Vorlauf 2",
                    "COP 2 · sorgente 1, mandata 2",
                    "",
                    Positive,
                ),
                (
                    'J',
                    4,
                    "COP 3 · Quelle 2, Vorlauf 1",
                    "COP 3 · sorgente 2, mandata 1",
                    "",
                    Positive,
                ),
                (
                    'J',
                    5,
                    "COP 4 · Quelle 2, Vorlauf 2",
                    "COP 4 · sorgente 2, mandata 2",
                    "",
                    Positive,
                ),
            ],
        );
        if !dedicated {
            f.add(
                HEAT,
                "J126",
                l.t("Vorlauf Heizung", "Mandata riscaldamento"),
                "°C",
                Number,
            );
        }
        f.add(
            sheet,
            if dedicated { "J48" } else { "J127" },
            l.t("Vorlauf Warmwasser", "Mandata ACS"),
            "°C",
            Number,
        );
        list.push(f);
    }
    let mut f = Form::new(l.t("Warmwasser und Speicher", "Acqua calda e accumulo"));
    f.fields(
        DHW,
        l,
        &[
            ("F7", "Anzahl Wohneinheiten", "Unità immobiliari", "", Count),
            ("L8", "Nutzung für Warmwasser", "Attività per ACS", "", Choice),
            ("L10", "Warmwasserbedarf", "Fabbisogno ACS", "", Choice),
            ("L14", "Verteilung", "Distribuzione", "", Choice),
            ("L15", "Speicher", "Accumulo", "", Choice),
            ("L24", "Erzeugung", "Produzione", "", Choice),
            ("L25", "Betrieb", "Funzionamento", "", Choice),
            (
                "L30",
                "Heizstab aktiv",
                "Resistenza elettrica attiva",
                "",
                Flag,
            ),
            ("J31", "Deckung Warmwasser", "Copertura ACS", "%", Ratio),
            (
                "J32",
                "Elektrische Leistung",
                "Potenza elettrica",
                "kW",
                Positive,
            ),
        ],
    );
    list.push(f);
    for (sheet, start, title) in [
        (HEAT, 136, l.t("Heizkessel 1", "Caldaia 1")),
        (HEAT, 161, l.t("Heizkessel 2", "Caldaia 2")),
        (DHW, 54, l.t("Warmwasserkessel", "Caldaia ACS")),
    ] {
        let mut f = Form::new(title);
        f.block(
            sheet,
            l,
            start,
            &[
                ('L', 0, "Kessel aktiv", "Caldaia attiva", "", Flag),
                ('L', 1, "Kesseltyp", "Tipo di caldaia", "", Choice),
                ('L', 2, "Energieträger", "Vettore energetico", "", Choice),
            ],
        );
        if sheet == HEAT {
            f.block(
                sheet,
                l,
                start,
                &[
                    (
                        'J',
                        3,
                        "Deckung Heizung",
                        "Copertura riscaldamento",
                        "%",
                        Ratio,
                    ),
                    ('J', 4, "Deckung Warmwasser", "Copertura ACS", "%", Ratio),
                    (
                        'J',
                        5,
                        "Nennwärmeleistung",
                        "Potenza termica nominale",
                        "kW",
                        Positive,
                    ),
                    (
                        'J',
                        6,
                        "Minimale Wärmeleistung",
                        "Potenza termica minima",
                        "kW",
                        Positive,
                    ),
                    (
                        'J',
                        7,
                        "Aufstellung im Freien",
                        "Installazione esterna",
                        "",
                        Choice,
                    ),
                    ('J', 8, "Kaminhöhe", "Altezza camino", "m", Positive),
                    (
                        'J',
                        9,
                        "Vorlauf Heizung",
                        "Mandata riscaldamento",
                        "°C",
                        Number,
                    ),
                    (
                        'J',
                        10,
                        "Rücklauf Heizung",
                        "Ritorno riscaldamento",
                        "°C",
                        Number,
                    ),
                    ('J', 11, "Vorlauf Warmwasser", "Mandata ACS", "°C", Number),
                    ('J', 12, "Rücklauf Warmwasser", "Ritorno ACS", "°C", Number),
                    (
                        'J',
                        13,
                        "Einstufiger Betrieb",
                        "Generatore monostadio",
                        "",
                        Choice,
                    ),
                    ('J', 14, "Luftabschluss", "Chiusura dell’aria", "", Choice),
                    (
                        'J',
                        15,
                        "Abgas minus Rücklauf Heizung",
                        "Fumi meno ritorno riscaldamento",
                        "K",
                        Number,
                    ),
                    (
                        'J',
                        16,
                        "Abgas minus Rücklauf Warmwasser",
                        "Fumi meno ritorno ACS",
                        "K",
                        Number,
                    ),
                ],
            );
        } else {
            f.block(
                sheet,
                l,
                start,
                &[
                    ('J', 3, "Deckung Warmwasser", "Copertura ACS", "%", Ratio),
                    (
                        'J',
                        4,
                        "Nennwärmeleistung",
                        "Potenza termica nominale",
                        "kW",
                        Positive,
                    ),
                    (
                        'J',
                        5,
                        "Aufstellung im Freien",
                        "Installazione esterna",
                        "",
                        Choice,
                    ),
                    ('J', 6, "Kaminhöhe", "Altezza camino", "m", Positive),
                    ('J', 7, "Vorlauf Warmwasser", "Mandata ACS", "°C", Number),
                    ('J', 8, "Rücklauf Warmwasser", "Ritorno ACS", "°C", Number),
                    (
                        'J',
                        9,
                        "Einstufiger Betrieb",
                        "Generatore monostadio",
                        "",
                        Choice,
                    ),
                    ('J', 10, "Luftabschluss", "Chiusura dell’aria", "", Choice),
                    (
                        'J',
                        11,
                        "Abgas minus Rücklauf",
                        "Fumi meno ritorno",
                        "K",
                        Number,
                    ),
                ],
            );
        }
        list.push(f);
    }
    let mut f = Form::new(l.t(
        "Fernwärme und weitere Erzeuger",
        "Teleriscaldamento e altri generatori",
    ));
    f.fields(
        HEAT,
        l,
        &[
            (
                "L186",
                "Fernwärme aktiv",
                "Teleriscaldamento attivo",
                "",
                Flag,
            ),
            (
                "L187",
                "Hauptenergieträger",
                "Vettore principale",
                "",
                Choice,
            ),
            (
                "J188",
                "Thermische Nennleistung",
                "Potenza termica nominale",
                "kW",
                Positive,
            ),
            (
                "J189",
                "Primärenergiefaktor, nicht erneuerbar",
                "Fattore di energia primaria non rinnovabile",
                "",
                Positive,
            ),
            (
                "K189",
                "Primärenergiefaktor, erneuerbar",
                "Fattore di energia primaria rinnovabile",
                "",
                Positive,
            ),
            (
                "J190",
                "CO₂ laut Betreiber",
                "CO₂ del gestore",
                "kg/kWh",
                Positive,
            ),
            (
                "L191",
                "Effiziente Fernwärme",
                "Teleriscaldamento efficiente",
                "",
                Flag,
            ),
            (
                "L197",
                "Direktstrom aktiv",
                "Resistenza elettrica attiva",
                "",
                Flag,
            ),
            (
                "J198",
                "Elektrische Leistung",
                "Potenza elettrica",
                "kW",
                Positive,
            ),
            (
                "L86",
                "Kraft-Wärme-Kopplung aktiv",
                "Cogeneratore attivo",
                "",
                Flag,
            ),
            ("L87", "Energieträger", "Vettore energetico", "", Choice),
            (
                "J88",
                "Elektrische Leistung",
                "Potenza elettrica",
                "kW",
                Positive,
            ),
            (
                "J89",
                "Elektrischer Wirkungsgrad",
                "Rendimento elettrico",
                "%",
                Percent,
            ),
            (
                "J90",
                "Thermischer Wirkungsgrad",
                "Rendimento termico",
                "%",
                Percent,
            ),
        ],
    );
    list.push(f);
    let mut f = Form::new(l.t("Kühlung", "Raffrescamento"));
    f.fields(
        COOL,
        l,
        &[
            ("L7", "Kühlsystem", "Tipo di raffrescamento", "", Choice),
            (
                "L6",
                "Kondensatorwärme für Warmwasser",
                "Recupero al condensatore per ACS",
                "",
                Flag,
            ),
            (
                "L38",
                "Kälteerzeugung",
                "Generazione frigorifera",
                "",
                Choice,
            ),
            (
                "L41",
                "Elektrische Kältemaschine",
                "Refrigeratore elettrico",
                "",
                Choice,
            ),
            (
                "J42",
                "Elektrische Leistung",
                "Potenza elettrica",
                "kW",
                Positive,
            ),
            (
                "L49",
                "Absorption mit Direktfeuerung",
                "Assorbimento a fiamma diretta",
                "",
                Choice,
            ),
            ("L50", "Wärmeabfuhr", "Smaltimento del calore", "", Choice),
            (
                "J51",
                "Kälteleistung",
                "Potenza frigorifera",
                "kW",
                Positive,
            ),
            (
                "J58",
                "Deckung durch Kraft-Wärme-Kopplung",
                "Copertura da cogenerazione",
                "%",
                Ratio,
            ),
            (
                "L59",
                "Energieträger des BHKW",
                "Vettore del cogeneratore",
                "",
                Choice,
            ),
            (
                "L60",
                "Wärmeabfuhr BHKW",
                "Smaltimento del calore da cogenerazione",
                "",
                Choice,
            ),
            (
                "J61",
                "Kälteleistung BHKW",
                "Potenza frigorifera da cogenerazione",
                "kW",
                Positive,
            ),
            (
                "J62",
                "KWK elektrisch",
                "Rendimento elettrico cogeneratore",
                "%",
                Ratio,
            ),
            (
                "J63",
                "KWK thermisch",
                "Rendimento termico cogeneratore",
                "%",
                Ratio,
            ),
            (
                "L64",
                "Zusatzkälte bei KWK",
                "Integrazione per cogenerazione",
                "",
                Choice,
            ),
            (
                "L65",
                "Energieträger der Zusatzanlage",
                "Vettore per integrazione",
                "",
                Choice,
            ),
            (
                "L66",
                "Wärmeabfuhr der Zusatzanlage",
                "Smaltimento di calore integrazione",
                "",
                Choice,
            ),
            (
                "J67",
                "Leistung der Zusatzanlage",
                "Potenza integrazione",
                "kW",
                Positive,
            ),
            (
                "H70",
                "Manueller SEER der Zusatzanlage",
                "SEER manuale integrazione",
                "",
                Positive,
            ),
            (
                "J78",
                "Deckung durch solare Kühlung",
                "Copertura solare",
                "%",
                Ratio,
            ),
            (
                "L79",
                "Wärmeabfuhr der Solarkühlung",
                "Smaltimento di calore solare",
                "",
                Choice,
            ),
            (
                "J80",
                "Solare Kühlleistung",
                "Potenza frigorifera solare",
                "kW",
                Positive,
            ),
            (
                "L81",
                "Zusatzkälte bei Solarkühlung",
                "Integrazione per solare",
                "",
                Choice,
            ),
            (
                "L82",
                "Energieträger der Zusatzanlage",
                "Vettore per integrazione",
                "",
                Choice,
            ),
            (
                "L83",
                "Wärmeabfuhr der Zusatzanlage",
                "Smaltimento di calore integrazione",
                "",
                Choice,
            ),
            (
                "J84",
                "Leistung der Zusatzanlage",
                "Potenza integrazione",
                "kW",
                Positive,
            ),
            (
                "J93",
                "Deckung durch weitere Anlagen",
                "Copertura con altri impianti",
                "%",
                Ratio,
            ),
            (
                "L94",
                "Energieträger weiterer Anlagen",
                "Vettore degli altri impianti",
                "",
                Choice,
            ),
            (
                "J95",
                "Weitere Kälteleistung",
                "Altra potenza frigorifera",
                "kW",
                Positive,
            ),
            ("J96", "Nutzungsgrad GUE", "Efficienza GUE", "", Positive),
        ],
    );
    list.push(f);
    let mut f = Form::new(l.t("Lüftung", "Ventilazione"));
    f.fields(
        AIR,
        l,
        &[
            ("J7", "Nachtlüftung", "Ventilazione notturna", "", Choice),
            ("J8", "Öffnungsart", "Apertura", "", Choice),
        ],
    );
    list.push(f);
    let mut f = Form::new(l.t(
        "Solarthermie und Photovoltaik",
        "Solare termico e fotovoltaico",
    ));
    f.fields(
        SOLAR,
        l,
        &[
            (
                "L6",
                "Solarthermie aktiv",
                "Solare termico attivo",
                "",
                Flag,
            ),
            (
                "G7",
                "Nettofläche je Kollektor",
                "Area netta del collettore",
                "m²",
                Positive,
            ),
            ("G8", "Kollektoren", "Collettori", "", Count),
            (
                "L8",
                "Verwendung der Solarwärme",
                "Utilizzo del calore solare",
                "",
                Choice,
            ),
            (
                "G9",
                "Azimut der Kollektoren",
                "Azimut collettori",
                "°",
                Number,
            ),
            (
                "G10",
                "Neigung der Kollektoren",
                "Inclinazione collettori",
                "°",
                Number,
            ),
            ("L12", "Kollektortyp", "Tipo di collettore", "", Choice),
            (
                "G14",
                "Optischer Wirkungsgrad η₀",
                "Rendimento ottico η₀",
                "",
                Number,
            ),
            (
                "G15",
                "Wärmeverlust a₁",
                "Perdita termica a₁",
                "W/(m²K)",
                Number,
            ),
            (
                "G16",
                "Wärmeverlust a₂",
                "Perdita termica a₂",
                "W/(m²K²)",
                Number,
            ),
            ("L35", "Photovoltaik aktiv", "Fotovoltaico attivo", "", Flag),
            (
                "G40",
                "Nettofläche der Anlage",
                "Area netta dell’impianto",
                "m²",
                Positive,
            ),
            (
                "G41",
                "Systemwirkungsgrad",
                "Efficienza del sistema",
                "%",
                Percent,
            ),
            (
                "G42",
                "Spitzenleistung",
                "Potenza di picco",
                "kWp",
                Positive,
            ),
            ("G43", "Azimut der Anlage", "Azimut impianto", "°", Number),
            (
                "G44",
                "Neigung der Anlage",
                "Inclinazione impianto",
                "°",
                Number,
            ),
            (
                "J40",
                "Bezugsfläche für die PV-Prüfung",
                "Area di riferimento per la verifica FV",
                "m²",
                Positive,
            ),
        ],
    );
    list.push(f);
    let mut f = Form::new(l.t("Beleuchtung und Stellplätze", "Illuminazione e posti auto"));
    f.fields(
        LIGHT,
        l,
        &[
            ("M7", "Gebäudenutzung", "Destinazione d’uso", "", Choice),
            (
                "M8",
                "Lichtsteuerung",
                "Controllo illuminazione",
                "",
                Choice,
            ),
            ("M11", "Lampeneffizienz", "Efficienza lampade", "", Choice),
            (
                "I12",
                "Strombedarf Beleuchtung",
                "Energia elettrica illuminazione",
                "kWh/a",
                Positive,
            ),
        ],
    );
    f.add(
        "Mobilität - Mobilità",
        "C5",
        l.t("Anzahl der Stellplätze", "Posti auto"),
        "",
        Count,
    );
    list.push(f);
    list
}
pub const VENT_ROWS: [u32; 13] = [12, 24, 36, 53, 71, 89, 107, 119, 131, 143, 155, 167, 179];
pub fn thermo(i: usize) -> bool {
    (3..=5).contains(&i)
}
fn ventilation(f: &mut Form, l: Lang, idx: usize) {
    let start = VENT_ROWS[idx];
    f.block(
        AIR,
        l,
        start,
        &[
            ('D', 0, "Geräte", "Numero di unità", "", Count),
            ('I', 0, "Nutzung", "Utilizzo", "", Choice),
        ],
    );
    if thermo(idx) {
        for (off, temp) in [(7, -7), (8, 2), (9, 7)] {
            for (col, de, it) in [
                ('E', "Wärmeleistung", "Potenza termica"),
                ('G', "Elektrische Leistung", "Potenza elettrica"),
            ] {
                f.add(
                    AIR,
                    format!("{col}{}", start + off),
                    format!("{} · A{temp}/A20", l.t(de, it)),
                    "kW",
                    Positive,
                );
            }
        }
        f.block(
            AIR,
            l,
            start,
            &[
                (
                    'G',
                    1,
                    "Außenluft im Betrieb",
                    "Aria esterna in funzione",
                    "m³/h",
                    Positive,
                ),
                (
                    'G',
                    2,
                    "Außenluft bei Stillstand",
                    "Aria esterna da spento",
                    "m³/h",
                    Positive,
                ),
                ('G', 3, "Umluft", "Ricircolo", "m³/h", Positive),
                (
                    'G',
                    4,
                    "Wärmerückgewinnung Winter",
                    "Recupero termico invernale",
                    "%",
                    Percent,
                ),
                (
                    'G',
                    5,
                    "Wärmerückgewinnung Sommer",
                    "Recupero termico estivo",
                    "%",
                    Percent,
                ),
                ('I', 6, "Bypass", "Bypass", "", Choice),
                (
                    'G',
                    10,
                    "Spezifische Leistungsaufnahme",
                    "Assorbimento specifico",
                    "Wh/m³",
                    Positive,
                ),
                (
                    'G',
                    11,
                    "Belüftetes Volumen",
                    "Volume ventilato",
                    "m³",
                    Positive,
                ),
                ('G', 12, "Betriebszeit", "Tempo di servizio", "h/d", Hours),
            ],
        );
    } else {
        f.block(
            AIR,
            l,
            start,
            &[
                (
                    'G',
                    1,
                    "Gesamter Außenluftstrom",
                    "Portata esterna totale",
                    "m³/h",
                    Positive,
                ),
                (
                    'G',
                    2,
                    "Wärmerückgewinnung Winter",
                    "Recupero termico invernale",
                    "%",
                    Percent,
                ),
                (
                    'G',
                    3,
                    "Wärmerückgewinnung Sommer",
                    "Recupero termico estivo",
                    "%",
                    Percent,
                ),
                (
                    'G',
                    4,
                    "Feuchterückgewinnung Winter",
                    "Recupero igrometrico invernale",
                    "%",
                    Percent,
                ),
                (
                    'G',
                    5,
                    "Spezifische Leistungsaufnahme",
                    "Assorbimento specifico",
                    "Wh/m³",
                    Positive,
                ),
                (
                    'G',
                    6,
                    "Belüftetes Volumen",
                    "Volume ventilato",
                    "m³",
                    Positive,
                ),
                ('G', 7, "Betriebszeit", "Tempo di servizio", "h/d", Hours),
            ],
        );
    }
}
fn budget(l: Lang) -> Vec<Form> {
    let mut f = Form::new(l.t("Preise und Annahmen", "Tariffe e ipotesi"));
    f.fields(
        ECON,
        l,
        &[
            (
                "D20",
                "Betrachtungszeitraum",
                "Periodo di calcolo",
                "a",
                Count,
            ),
            ("D21", "Inflationsrate", "Inflazione", "%", Rate),
            ("D22", "Marktzins", "Tasso di mercato", "%", Rate),
            (
                "D17",
                "Steuerliche Förderung",
                "Incentivo fiscale",
                "€/a",
                Positive,
            ),
            (
                "E17",
                "Dauer der Förderung",
                "Durata dell’incentivo",
                "a",
                Count,
            ),
            ("D14", "Eigenverbrauch", "Autoconsumo", "€/kWh", Number),
            (
                "E14",
                "Dauer der Vergütung",
                "Durata della tariffa",
                "a",
                Count,
            ),
            (
                "D15",
                "Einspeisevergütung",
                "Energia immessa in rete",
                "€/kWh",
                Number,
            ),
            ("D12", "Strom", "Elettricità", "€/kWh", Number),
            ("D3", "Fernwärme", "Teleriscaldamento", "€/kWh", Number),
            (
                "D4",
                "Heizöl extraleicht",
                "Olio extra leggero",
                "€/kWh",
                Number,
            ),
            ("D5", "Heizöl leicht", "Olio leggero", "€/kWh", Number),
            ("D6", "Flüssiggas", "GPL", "€/kWh", Number),
            ("D7", "Rapsöl", "Olio di colza", "€/kWh", Number),
            ("D8", "Erdgas", "Gas naturale", "€/kWh", Number),
            ("D9", "Hackschnitzel", "Cippato", "€/kWh", Number),
            (
                "D10",
                "Stückholz und Briketts",
                "Legna e bricchette",
                "€/kWh",
                Number,
            ),
            ("D11", "Pellets", "Pellet", "€/kWh", Number),
            (
                "D26",
                "Preisentwicklung Produkte",
                "Variazione prezzi prodotti",
                "%",
                Rate,
            ),
            (
                "D27",
                "Preisentwicklung Arbeit",
                "Variazione prezzi manodopera",
                "%",
                Rate,
            ),
            (
                "D28",
                "Preisentwicklung Energie",
                "Variazione prezzi energia",
                "%",
                Rate,
            ),
            (
                "D29",
                "Preisentwicklung Biomasse",
                "Variazione prezzi biomasse",
                "%",
                Rate,
            ),
            (
                "D30",
                "Preisentwicklung Strom",
                "Variazione prezzi elettricità",
                "%",
                Rate,
            ),
            (
                "D31",
                "Preisentwicklung Wartung",
                "Variazione costi manutenzione",
                "%",
                Rate,
            ),
            (
                "D32",
                "Entwicklung sonstiger Kosten",
                "Variazione altri costi",
                "%",
                Rate,
            ),
        ],
    );
    vec![
        f,
        Form::new(l.t("Investition", "Investimento")),
        Form::new(l.t("Laufende Kosten", "Costi di esercizio")),
        Form::new(l.t("Vergleichswerte", "Valori di confronto")),
    ]
}
fn cost_item(f: &mut Form, l: Lang, invest: bool, row: u32) {
    if invest {
        f.block(
            INVEST,
            l,
            row,
            &[
                ('E', 0, "Beschreibung", "Descrizione", "", Text),
                (
                    'F',
                    0,
                    "Kosten je Einheit",
                    "Costo specifico",
                    "€",
                    Positive,
                ),
                ('G', 0, "Menge", "Quantità", "", Positive),
                ('I', 0, "Lebensdauer", "Ciclo di vita", "a", Count),
            ],
        );
    } else {
        f.block(
            OPERATE,
            l,
            row,
            &[
                ('E', 0, "Beschreibung", "Descrizione", "", Text),
                ('F', 0, "Inspektion", "Ispezione", "€", Positive),
                ('G', 0, "Reinigung", "Pulizia", "€", Positive),
                ('H', 0, "Reparaturen", "Riparazioni", "€", Positive),
                (
                    'I',
                    0,
                    "Vorbeugende Instandhaltung",
                    "Manutenzione preventiva",
                    "€",
                    Positive,
                ),
                (
                    'J',
                    0,
                    "Verbrauchsmaterial",
                    "Materiali di consumo",
                    "€",
                    Positive,
                ),
                ('K', 0, "Arbeitsstunden", "Ore di lavoro", "h", Positive),
                ('L', 0, "Stundensatz", "Tariffa oraria", "€/h", Positive),
                ('M', 0, "Versicherungen", "Assicurazioni", "€", Positive),
                ('N', 0, "Steuern", "Imposte", "€", Positive),
            ],
        );
    }
}
fn water(l: Lang) -> Vec<Form> {
    let mut f = Form::new(l.t("Nutzung und Regenwasser", "Uso e acqua piovana"));
    f.fields(
        RAIN,
        l,
        &[
            ("G39", "Gebäudetyp", "Tipologia edificio", "", Choice),
            ("I41", "Nutzungstage", "Giorni di utilizzo", "d/a", Count),
            (
                "I42",
                "Mittlere Auslastung",
                "Fattore di utilizzo",
                "%",
                Ratio,
            ),
            (
                "I45",
                "Jahresniederschlag",
                "Piovosità annua",
                "mm/a",
                Positive,
            ),
            (
                "I46",
                "Regenwasserspeicher",
                "Serbatoio di recupero",
                "m³",
                Positive,
            ),
            ("I47", "Beckenvolumen", "Volume piscina", "m³", Positive),
            (
                "I48",
                "Bewässerung laut Messung",
                "Irrigazione misurata",
                "m³/a",
                Positive,
            ),
            (
                "I14",
                "Fläche ohne Bewässerung",
                "Verde senza irrigazione",
                "m²",
                Positive,
            ),
            ("I15", "Bewässerter Rasen", "Prato irrigato", "m²", Positive),
        ],
    );
    vec![
        f,
        Form::new(l.t("Grundstücksflächen", "Superfici del lotto")),
        Form::new(l.t("Sanitärausstattung", "Installazioni idrauliche")),
        Form::new(l.t("Wasserbilanz Nature", "Bilancio idrico Nature")),
        Form::new(l.t("Grundstücksplan", "Planimetria")),
    ]
}
fn soil(l: Lang) -> Vec<Form> {
    let mut f = Form::new(l.t("Boden und Grundwasser", "Terreno e falda"));
    f.fields(
        SOIL,
        l,
        &[
            (
                "G6",
                "Wärmeleitfähigkeit Boden",
                "Conduttività del terreno",
                "W/(mK)",
                Positive,
            ),
            (
                "G7",
                "Wärmekapazität Boden",
                "Capacità termica del terreno",
                "MJ/(m³K)",
                Positive,
            ),
            (
                "G9",
                "Tiefe des Grundwassers",
                "Profondità della falda",
                "m",
                Positive,
            ),
            (
                "G10",
                "Fließgeschwindigkeit",
                "Velocità della falda",
                "m/s",
                Positive,
            ),
        ],
    );
    vec![
        f,
        Form::new(l.t("Bodenplatte", "Pavimento a terra")),
        Form::new(l.t("Belüfteter Hohlraum", "Vespaio aerato")),
        Form::new(l.t("Beheizter Keller", "Interrato riscaldato")),
        Form::new(l.t("Unbeheizter Keller", "Interrato non riscaldato")),
    ]
}
fn soil_item(f: &mut Form, l: Lang, i: usize, row: u32) {
    f.block(
        SOIL,
        l,
        row,
        &[
            ('B', 0, "Bezugsbauteil", "Elemento associato", "", Choice),
            ('C', 0, "Umfang", "Perimetro", "m", Positive),
        ],
    );
    if i < 4 {
        f.add(
            SOIL,
            format!("D{row}"),
            l.t("Dicke der Randwand", "Spessore parete"),
            "m",
            Positive,
        );
    }
    match i {
        1 => f.block(
            SOIL,
            l,
            row,
            &[
                (
                    'E',
                    0,
                    "Randdämmung R",
                    "Isolamento perimetrale R",
                    "m²K/W",
                    Positive,
                ),
                (
                    'F',
                    0,
                    "Dicke der Dämmung",
                    "Spessore isolamento",
                    "m",
                    Positive,
                ),
                (
                    'G',
                    0,
                    "Ausdehnung der Dämmung",
                    "Estensione isolamento",
                    "m",
                    Positive,
                ),
            ],
        ),
        2 => f.block(
            SOIL,
            l,
            row,
            &[
                (
                    'E',
                    0,
                    "Höhe über Gelände",
                    "Altezza fuori terra",
                    "m",
                    Positive,
                ),
                (
                    'F',
                    0,
                    "U-Wert des Bodens",
                    "Trasmittanza pavimento",
                    "W/(m²K)",
                    Positive,
                ),
                (
                    'G',
                    0,
                    "U-Wert der Außenwand",
                    "Trasmittanza parete",
                    "W/(m²K)",
                    Positive,
                ),
                (
                    'H',
                    0,
                    "Lüftungsöffnung je Umfang",
                    "Apertura per perimetro",
                    "m²/m",
                    Positive,
                ),
                ('I', 0, "Wind in 10 m Höhe", "Vento a 10 m", "m/s", Positive),
                (
                    'J',
                    0,
                    "Windschutzfaktor",
                    "Schermatura dal vento",
                    "",
                    Positive,
                ),
            ],
        ),
        3 => f.block(
            SOIL,
            l,
            row,
            &[
                (
                    'E',
                    0,
                    "Tiefe unter Gelände",
                    "Profondità interrata",
                    "m",
                    Positive,
                ),
                (
                    'F',
                    0,
                    "U-Wert der Kellerwand",
                    "Trasmittanza parete interrata",
                    "W/(m²K)",
                    Positive,
                ),
                (
                    'G',
                    0,
                    "Übergangswiderstand innen",
                    "Resistenza superficiale interna",
                    "m²K/W",
                    Positive,
                ),
                (
                    'H',
                    0,
                    "Übergangswiderstand außen",
                    "Resistenza superficiale esterna",
                    "m²K/W",
                    Positive,
                ),
            ],
        ),
        _ => f.block(
            SOIL,
            l,
            row,
            &[
                ('D', 0, "Luftwechsel", "Ricambio d’aria", "1/h", Positive),
                ('E', 0, "Luftvolumen", "Volume d’aria", "m³", Positive),
                (
                    'F',
                    0,
                    "Tiefe unter Gelände",
                    "Profondità interrata",
                    "m",
                    Positive,
                ),
                (
                    'G',
                    0,
                    "U-Wert der Wand im Erdreich",
                    "Trasmittanza parete interrata",
                    "W/(m²K)",
                    Positive,
                ),
                (
                    'H',
                    0,
                    "Höhe über Gelände",
                    "Altezza fuori terra",
                    "m",
                    Positive,
                ),
                (
                    'I',
                    0,
                    "U-Wert der Wand über Gelände",
                    "Trasmittanza parete fuori terra",
                    "W/(m²K)",
                    Positive,
                ),
                (
                    'J',
                    0,
                    "U-Wert des Bodens",
                    "Trasmittanza pavimento",
                    "W/(m²K)",
                    Positive,
                ),
            ],
        ),
    }
    f.block(
        SOIL,
        l,
        row,
        &[
            ('K', 0, "Wärmebrücke ψ", "Ponte termico ψ", "W/(mK)", Number),
            (
                'L',
                0,
                "Länge der Wärmebrücke",
                "Lunghezza ponte termico",
                "m",
                Positive,
            ),
            ('M', 0, "Bezeichnung", "Nome", "", Text),
        ],
    );
}
fn setup(l: Lang) -> Vec<Form> {
    let mut f = Form::new(l.t("Raumklima und Dichtheit", "Clima interno e tenuta all’aria"));
    f.fields(
        OBJECT,
        l,
        &[
            (
                "F28",
                "Gemessener Luftwechsel n₅₀",
                "Ricambi misurati n₅₀",
                "1/h",
                Positive,
            ),
            (
                "F30",
                "Außentemperatur für die Auslegung",
                "Temperatura esterna di progetto",
                "°C",
                Number,
            ),
            (
                "F32",
                "Innentemperatur Winter",
                "Temperatura interna invernale",
                "°C",
                Number,
            ),
            (
                "F33",
                "Innentemperatur Sommer",
                "Temperatura interna estiva",
                "°C",
                Number,
            ),
            (
                "F35",
                "Mittlere innere Gewinne Winter",
                "Apporti interni invernali",
                "W/m²",
                Positive,
            ),
            (
                "F36",
                "Mittlere innere Gewinne Sommer",
                "Apporti interni estivi",
                "W/m²",
                Positive,
            ),
        ],
    );
    vec![f]
}

pub fn forms(page: usize, l: Lang) -> Vec<Form> {
    match page {
        PLANT => plant(l),
        BUDGET => budget(l),
        WATER => water(l),
        EARTH => soil(l),
        SETUP => setup(l),
        CUSTOM => station::groups(l),
        AUXILIARY => auxiliary::groups(l),
        AUTOMATION => automation::groups(l),
        _ => vec![],
    }
}
pub fn rows(t: &Template, page: usize, form: usize) -> Vec<u32> {
    match (page, form) {
        (CUSTOM, _) => (1..=station::COUNT).collect(),
        (AUXILIARY, _) => auxiliary::rows(form),
        (PLANT, 9) => (1..=13).collect(),
        (BUDGET, 3) => (45..=54).collect(),
        (BUDGET, 1 | 2) => {
            let name = if form == 1 { INVEST } else { OPERATE };
            (7..=158)
                .filter(|i| t.input(&format!("{name}!E{i}")).is_ok())
                .collect()
        }
        (WATER, 1) => (16..=32).collect(),
        (WATER, 2) => (52..=61).collect(),
        (EARTH, i @ 1..=4) => {
            let r = 9 + i as u32 * 5;
            vec![r, r + 1]
        }
        _ => vec![],
    }
}
pub fn detail(f: &mut Form, l: Lang, page: usize, i: usize, row: u32) {
    match (page, i) {
        (CUSTOM, _) => station::append(f, l, i, row),
        (AUXILIARY, _) => auxiliary::detail(f, l, row),
        (PLANT, 9) if (1..=13).contains(&row) => ventilation(f, l, row as usize - 1),
        (BUDGET, 1 | 2) => cost_item(f, l, i == 1, row),
        (BUDGET, 3) => f.block(
            economics::COST,
            l,
            row,
            &[
                ('E', 0, "Bezeichnung", "Descrizione", "", Text),
                ('G', 0, "Heizen", "Riscaldamento", "kWh/(m²a)", Number),
                (
                    'H',
                    0,
                    "Sensible Kühlung",
                    "Raffrescamento sensibile",
                    "kWh/(m²a)",
                    Number,
                ),
                (
                    'I',
                    0,
                    "CO₂-Emissionen",
                    "Emissioni di CO₂",
                    "kg/(m²a)",
                    Number,
                ),
                (
                    'J',
                    0,
                    "Primärenergie",
                    "Energia primaria",
                    "kWh/(m²a)",
                    Number,
                ),
                ('K', 0, "Gesamtkosten", "Costi globali", "€", Number),
                ('L', 0, "Rechenklasse", "Classe di calcolo", "", Text),
            ],
        ),
        (WATER, 1) => f.block(
            RAIN,
            l,
            row,
            &[
                (
                    'B',
                    0,
                    "Befestigung oder Dach",
                    "Pavimentazione o copertura",
                    "",
                    Choice,
                ),
                (
                    'G',
                    0,
                    "Abfluss oder Versickerung",
                    "Deflusso o infiltrazione",
                    "",
                    Choice,
                ),
                ('I', 0, "Fläche", "Area", "m²", Positive),
            ],
        ),
        (WATER, 2) => f.block(
            RAIN,
            l,
            row,
            &[
                ('B', 0, "Sanitärobjekt", "Apparecchio", "", Choice),
                ('C', 0, "Anzahl", "Numero", "", Count),
                ('D', 0, "Verbrauchsklasse", "Efficienza", "", Choice),
                (
                    'E',
                    0,
                    "Grauwasser nutzen",
                    "Riutilizzo acque grigie",
                    "",
                    Choice,
                ),
                (
                    'F',
                    0,
                    "Abwasser vor Ort behandeln",
                    "Smaltimento in loco",
                    "",
                    Choice,
                ),
            ],
        ),
        (EARTH, 1..=4) => soil_item(f, l, i, row),
        _ => (),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn units() {
        let f = plant(Lang::De);
        let pick = |id: &str| {
            f.iter()
                .flat_map(|x| &x.items)
                .find(|v| v.cell == id)
                .unwrap()
        };
        assert_eq!(pick("J118").parse("78,5").unwrap().number(), Some(0.785));
        assert_eq!(pick("J119").value(&1f64.into()), "100");
        let p = |sheet: &str, id: &str| {
            f.iter()
                .flat_map(|x| &x.items)
                .find(|v| v.cell == id && v.sheet == sheet)
                .unwrap()
        };
        for (sh, id, v) in [
            (HEAT, "J89", 32.),
            (COOL, "J62", 0.32),
            (HEAT, "J90", 56.),
            (COOL, "J63", 0.56),
        ] {
            let item = p(sh, id);
            let visible = item.value(&Input::Number(v));
            assert_eq!(
                visible,
                if matches!(id, "J89" | "J62") {
                    "32"
                } else {
                    "56"
                }
            );
            assert_eq!(item.parse(&visible).unwrap().number(), Some(v));
            assert!(item.parse("101").is_err());
        }
        assert_eq!(pick("G41").parse("20").unwrap().number(), Some(20.));
        assert!(pick("J119").parse("100.01").is_err());
        assert!(pick("J118").parse("NaN").is_err());
        assert!(pick("J120").parse("-5").is_err());
        assert_eq!(pick("H121").parse("-7").unwrap().number(), Some(-7.));
        assert_eq!(pick("H121").parse("").unwrap(), Input::Blank);
        assert!(pick("F7").parse("2.5").is_err());
    }
}

pub fn check_template(t: &Template) -> Result<usize> {
    let mut ids = BTreeSet::new();
    for pg in (PLANT..=CUSTOM).chain([AUXILIARY, AUTOMATION]) {
        for (i, form) in forms(pg, Lang::De).into_iter().enumerate() {
            let mut visit = |items: Vec<Item>| -> Result<()> {
                for item in items {
                    let id = item.id();
                    let _ = t.input(&id)?;
                    ensure!(ids.insert(id.clone()), "Doppelt / Doppio · {id}");
                }
                Ok(())
            };
            visit(form.items)?;
            for row in rows(t, pg, i) {
                let mut form = Form::new("");
                detail(&mut form, Lang::De, pg, i, row);
                visit(form.items)?;
            }
        }
    }
    Ok(ids.len())
}
