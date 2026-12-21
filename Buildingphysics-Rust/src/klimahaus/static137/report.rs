use super::*;
use std::fs;

#[derive(Clone, Copy)]
pub struct Metric {
    pub id: &'static str,
    pub sheet: &'static str,
    pub cell: &'static str,
    pub de: &'static str,
    pub it: &'static str,
    pub unit: &'static str,
    pub group: usize,
}
impl Metric {
    /// Keep a single result and Excel comparison per cell. The annual view
    /// also shows the heating class next to the overall rating.
    pub(crate) fn for_page(group: usize) -> impl Iterator<Item = &'static Self> {
        let winter = metrics()
            .iter()
            .find(|m| group == 0 && m.id == "winter_class");
        metrics()
            .iter()
            .filter(move |m| m.group == group)
            .flat_map(move |m| std::iter::once(m).chain(winter.filter(|_| m.id == "rating")))
    }

    pub fn label(self, l: Lang) -> &'static str {
        l.t(self.de, self.it)
    }
    pub fn addr(self) -> String {
        format!("{}!{}", self.sheet, self.cell)
    }
}
macro_rules! metric {
    ($g:expr,$id:literal,$sheet:expr,$cell:literal,$de:literal,$it:literal,$unit:literal) => {
        Metric {
            group: $g,
            id: $id,
            sheet: $sheet,
            cell: $cell,
            de: $de,
            it: $it,
            unit: $unit,
        }
    };
}
pub const COST: &str = "Gesamtkosten-Costi globali";
const DLH: &str = "DLH Nr.6 2025 art.4";
#[test]
fn heating_class_follows_the_rating_without_duplicating_results() {
    let ids = |group| Metric::for_page(group).map(|m| m.id).collect::<Vec<_>>();
    let annual = ids(0);
    assert!(annual.windows(2).any(|p| p == ["rating", "winter_class"]));
    assert_eq!(annual.iter().filter(|&&id| id == "winter_class").count(), 1);
    assert!(ids(1).contains(&"winter_class"));
    assert_eq!(
        metrics().iter().filter(|m| m.id == "winter_class").count(),
        1
    );
}

pub fn metrics() -> &'static [Metric] {
    &[
        metric!(0, "heat", QH, "J37", "Heizwärme", "Riscaldamento", "kWh/a"),
        metric!(
            0,
            "cool",
            QC,
            "J37",
            "Sensible Kühlung",
            "Raffrescamento sensibile",
            "kWh/a"
        ),
        metric!(
            0,
            "hot_water",
            DHW,
            "I10",
            "Warmwasser",
            "Acqua calda sanitaria",
            "kWh/a"
        ),
        metric!(
            0,
            "primary",
            "CO2",
            "I34",
            "Primärenergie",
            "Energia primaria",
            "kWh/a"
        ),
        metric!(
            0,
            "nonrenewable",
            "CO2",
            "I22",
            "Nicht erneuerbar",
            "Non rinnovabile",
            "kWh/a"
        ),
        metric!(
            0,
            "renewable",
            "CO2",
            "I31",
            "Erneuerbar",
            "Rinnovabile",
            "kWh/a"
        ),
        metric!(0, "co2", "CO2", "I60", "CO₂", "CO₂", "kg/a"),
        metric!(
            0,
            "pv",
            "CO2",
            "G43",
            "Photovoltaik",
            "Fotovoltaico",
            "kWh/a"
        ),
        metric!(
            0,
            "summer",
            SUMMARY,
            "G16",
            "Sommer · Vorlage G16",
            "Estate · modello G16",
            ""
        ),
        metric!(
            0,
            "rating",
            "Klasse-Classe",
            "AL24",
            "Rechenklasse",
            "Classe di calcolo",
            ""
        ),
        metric!(
            0,
            "climate",
            OBJECT,
            "J17",
            "Klimastandort",
            "Località climatica",
            ""
        ),
        metric!(
            0,
            "winter_reference",
            QH,
            "K45",
            "Referenzheizwärme",
            "Riscaldamento di riferimento",
            "kWh/(m²a)"
        ),
        metric!(
            0,
            "summer_specific",
            QC,
            "J45",
            "Sensible Kühlung je m²",
            "Raffrescamento per m²",
            "kWh/(m²a)"
        ),
        metric!(
            0,
            "transmission",
            QH,
            "J17",
            "Transmission",
            "Trasmissione",
            "W/K"
        ),
        ResultSet::BRIDGES,
        metric!(
            0,
            "lighting",
            LIGHT,
            "J12",
            "Beleuchtung",
            "Illuminazione",
            "kWh/a"
        ),
        metric!(
            0,
            "scop",
            HEAT,
            "J129",
            "Wärmepumpe SCOP",
            "Pompa di calore SCOP",
            ""
        ),
        metric!(
            1,
            "ref_heat",
            QH,
            "K37",
            "Heizung Referenz",
            "Riscaldamento riferimento",
            "kWh/a"
        ),
        metric!(
            1,
            "ref_cool",
            QC,
            "K37",
            "Kühlung Referenz",
            "Raffrescamento riferimento",
            "kWh/a"
        ),
        metric!(
            1,
            "heat_specific",
            QH,
            "J45",
            "Heizwärme je m²",
            "Riscaldamento per m²",
            "kWh/(m²a)"
        ),
        metric!(
            1,
            "heat_load",
            QH,
            "J47",
            "Heizleistung",
            "Potenza di riscaldamento",
            "kW"
        ),
        metric!(
            1,
            "heat_load_m2",
            QH,
            "J49",
            "Heizleistung je m²",
            "Potenza per m²",
            "W/m²"
        ),
        metric!(
            1,
            "dehumidification",
            QC,
            "J47",
            "Entfeuchtung",
            "Deumidificazione",
            "kWh/(m²a)"
        ),
        metric!(
            1,
            "cool_total",
            QC,
            "J49",
            "Kühlung gesamt",
            "Raffrescamento totale",
            "kWh/(m²a)"
        ),
        metric!(
            1,
            "mean_u",
            QH,
            "J25",
            "Mittlerer U-Wert",
            "Trasmittanza media",
            "W/(m²K)"
        ),
        metric!(
            1,
            "hv_heat",
            QH,
            "J19",
            "Lüftung Winter",
            "Ventilazione invernale",
            "W/K"
        ),
        metric!(
            1,
            "hv_cool",
            QC,
            "J19",
            "Lüftung Sommer",
            "Ventilazione estiva",
            "W/K"
        ),
        metric!(
            1,
            "ht_heat",
            QH,
            "J29",
            "Transmission Winter",
            "Trasmissione invernale",
            "kWh"
        ),
        metric!(
            1,
            "vent_heat",
            QH,
            "J31",
            "Lüftungsverluste Winter",
            "Perdite per ventilazione",
            "kWh"
        ),
        metric!(
            1,
            "internal_heat",
            QH,
            "J33",
            "Interne Gewinne Winter",
            "Apporti interni invernali",
            "kWh"
        ),
        metric!(
            1,
            "solar_heat",
            QH,
            "J35",
            "Solare Gewinne Winter",
            "Apporti solari invernali",
            "kWh"
        ),
        metric!(
            1,
            "solar_cool",
            QC,
            "J35",
            "Solare Gewinne Sommer",
            "Apporti solari estivi",
            "kWh"
        ),
        metric!(1, "zone", OBJECT, "F19", "Klimazone", "Zona climatica", ""),
        metric!(
            1,
            "height",
            OBJECT,
            "F18",
            "Bezugshöhe des Ortes",
            "Quota di riferimento del comune",
            "m"
        ),
        metric!(
            1,
            "design",
            OBJECT,
            "G30",
            "Auslegung Winter",
            "Temperatura di progetto",
            "°C"
        ),
        metric!(
            1,
            "winter_class",
            SUMMARY,
            "G15",
            "Heizwärmeklasse",
            "Classe invernale",
            ""
        ),
        metric!(
            1,
            "winter_temperature",
            OBJECT,
            "G32",
            "Raumtemperatur Winter",
            "Temperatura interna invernale",
            "°C"
        ),
        metric!(
            1,
            "summer_temperature",
            OBJECT,
            "G33",
            "Raumtemperatur Sommer",
            "Temperatura interna estiva",
            "°C"
        ),
        metric!(
            1,
            "bdt_effective",
            OBJECT,
            "I28",
            "n50 im Rechenmodell",
            "n50 di calcolo",
            "1/h"
        ),
        metric!(
            1,
            "pv_verification",
            SOLAR,
            "G45",
            "PV-Prüfung Südtirol",
            "Verifica FV Alto Adige",
            ""
        ),
        metric!(
            1,
            "pv_coverage",
            SOLAR,
            "I46",
            "PV-Deckungsanteil",
            "Quota coperta dal FV",
            "–"
        ),
        metric!(
            1,
            "pv_used_share",
            SOLAR,
            "I47",
            "PV-Eigenverbrauchsanteil",
            "Quota autoconsumo FV",
            "–"
        ),
        metric!(
            1,
            "pv_used",
            SOLAR,
            "I48",
            "PV-Eigenverbrauch",
            "Autoconsumo FV",
            "kWh/a"
        ),
        metric!(
            1,
            "pv_export",
            SOLAR,
            "I49",
            "PV-Überschuss nach Rückbezug",
            "Eccedenza FV dopo il prelievo",
            "kWh/a"
        ),
        metric!(
            2,
            "nature_area",
            "Nature",
            "K7",
            "Nature Bezugsfläche",
            "Superficie Nature",
            "m²"
        ),
        metric!(
            2,
            "penrt",
            "Nature",
            "K13",
            "Primärenergie der Baustoffe",
            "Energia primaria dei materiali",
            "MJ"
        ),
        metric!(
            2,
            "gwp",
            "Nature",
            "K15",
            "Treibhauspotenzial",
            "Potenziale di riscaldamento",
            "kg CO₂e"
        ),
        metric!(
            2,
            "gwp_process",
            "Nature",
            "K17",
            "GWP der Prozesse",
            "GWP processi",
            "kg CO₂e"
        ),
        metric!(
            2,
            "ap",
            "Nature",
            "K19",
            "Versauerungspotenzial",
            "Acidificazione",
            "kg SO₂e"
        ),
        metric!(
            2,
            "gwp_lifecycle",
            "Nature",
            "B22",
            "GWP Lebenszyklus",
            "GWP ciclo di vita",
            "kg CO₂e/m²"
        ),
        metric!(
            2,
            "icc_before_bonus",
            "Nature",
            "K34",
            "ICC vor Bonus",
            "ICC senza bonus",
            ""
        ),
        metric!(
            2,
            "site_area",
            "Wkw-idrico",
            "I6",
            "Grundstücksfläche",
            "Superficie lotto",
            "m²"
        ),
        metric!(
            2,
            "sealed_area",
            "Wkw-idrico",
            "I7",
            "Versiegelte Fläche",
            "Area impermeabile",
            "m²"
        ),
        metric!(
            2,
            "rain_on_site",
            "Wkw-idrico",
            "I64",
            "Regenwasser vor Ort",
            "Acqua piovana in loco",
            "m³/a"
        ),
        metric!(
            2,
            "grey_reuse",
            "Wkw-idrico",
            "I67",
            "Grauwassernutzung",
            "Riutilizzo acque grigie",
            "m³/a"
        ),
        metric!(
            2,
            "drinking_water",
            "Wkw-idrico",
            "I71",
            "Trinkwasser",
            "Acqua potabile",
            "m³/a"
        ),
        metric!(
            2,
            "water_impact",
            "Wkw-idrico",
            "I79",
            "Wasserbilanz Nature",
            "Bilancio idrico Nature",
            "m³/a"
        ),
        metric!(
            2,
            "water_reference",
            "Wkw-idrico",
            "J79",
            "Wasserbilanz Referenz",
            "Bilancio idrico riferimento",
            "m³/a"
        ),
        metric!(
            2,
            "water_fraction",
            "Wkw-idrico",
            "B83",
            "WKW-Verbesserungsanteil",
            "Miglioramento WKW",
            "–"
        ),
        metric!(
            2,
            "dlh_action",
            "Dati gen_DLH6",
            "G5",
            "Projektart",
            "Intervento",
            ""
        ),
        metric!(
            2,
            "dlh_system",
            "Dati gen_DLH6",
            "G6",
            "Eingriff Haustechnik",
            "Intervento impianti",
            ""
        ),
        metric!(
            2,
            "dlh_solar_exception",
            DLH,
            "G13",
            "PV-Ausnahme",
            "Eccezione FV",
            ""
        ),
        metric!(
            3,
            "owner_cost",
            COST,
            "N41",
            "Kosten für Eigentümer",
            "Costi del proprietario",
            "€"
        ),
        metric!(
            3,
            "user_cost",
            COST,
            "O41",
            "Kosten für Nutzer",
            "Costo per occupante",
            "€"
        ),
        metric!(
            3,
            "global_co2",
            COST,
            "P45",
            "CO₂ je m²",
            "CO₂ per m²",
            "kg/(m²a)"
        ),
        metric!(
            3,
            "global_primary",
            COST,
            "Q45",
            "Primärenergie je m²",
            "Energia primaria per m²",
            "kWh/(m²a)"
        ),
        metric!(
            2,
            "icc",
            SUMMARY,
            "E19",
            "Nature Endwert laut Übersicht",
            "ICC finale nel riepilogo",
            "P"
        ),
        metric!(
            2,
            "nature_score",
            "Nature",
            "K53",
            "Nature nur Bauphase",
            "Nature sola costruzione",
            "P"
        ),
        metric!(
            2,
            "nature_lifecycle",
            "Nature",
            "L53",
            "Nature Lebenszyklus",
            "Nature ciclo di vita",
            "P"
        ),
        metric!(
            2,
            "nature_bonus",
            "Nature",
            "K49",
            "Nature Bonus",
            "Bonus Nature",
            ""
        ),
        metric!(
            2,
            "nature_state",
            "Nature",
            "J56",
            "Nature Prüfung",
            "Verifica Nature",
            ""
        ),
        metric!(
            2,
            "water",
            SUMMARY,
            "E20",
            "Wasser laut Übersicht",
            "Acqua nel riepilogo",
            ""
        ),
        metric!(
            2,
            "water_gain",
            "Wkw-idrico",
            "G83",
            "Verbesserung Wasser",
            "Miglioramento idrico",
            ""
        ),
        metric!(
            2,
            "dlh_primary",
            DLH,
            "E6",
            "DLH 6/2025 · Primärenergie",
            "DPP 6/2025 · Energia primaria",
            ""
        ),
        metric!(
            2,
            "dlh_exception",
            DLH,
            "G6",
            "DLH 6/2025 · Ausnahme",
            "DPP 6/2025 · Eccezione",
            ""
        ),
        metric!(
            2,
            "dlh_solar",
            DLH,
            "E13",
            "DLH 6/2025 · Solarenergie",
            "DPP 6/2025 · Energia solare",
            ""
        ),
        metric!(
            3,
            "global_cost",
            COST,
            "R45",
            "Gesamtkosten",
            "Costi globali",
            "€"
        ),
        metric!(
            3,
            "heat_cost",
            COST,
            "G39",
            "Heizung",
            "Riscaldamento",
            "€/a"
        ),
        metric!(
            3,
            "cool_cost",
            COST,
            "G40",
            "Kühlung",
            "Raffrescamento",
            "€/a"
        ),
        metric!(
            3,
            "water_cost",
            COST,
            "G41",
            "Warmwasser",
            "Acqua calda",
            "€/a"
        ),
        metric!(
            3,
            "light_cost",
            COST,
            "G42",
            "Beleuchtung",
            "Illuminazione",
            "€/a"
        ),
        metric!(
            3,
            "aux_cost",
            COST,
            "G43",
            "Hilfsenergie",
            "Ausiliari",
            "€/a"
        ),
    ]
}
pub fn sections() -> &'static [&'static str] {
    &[
        GENERAL,
        OBJECT,
        AIR,
        OUTSIDE,
        FLOOR,
        "innen-int",
        "boden-terr",
        "calc boden-terr(det)",
        BRIDGE,
        WINDOWS,
        DOORS,
        SHADE,
        "Fensterlüft-vent nat",
        QH,
        QC,
        "CO2",
        "Nature",
        "Energieträger",
        "Wkw-idrico",
        SUMMARY,
        DHW,
        HEAT,
        COOL,
        LIGHT,
        "Elektr Ener - Ausil elettrici",
        SOLAR,
        "BACS",
        "Klasse-Classe",
        "Daten-Dati",
        "Investition-Investimento",
        "Betrieb-Esercizio",
        COST,
        "Dati gen_DLH6",
        DLH,
        "Mobilität - Mobilità",
        "Aggr. Compatti",
        "BHKW",
        "SIAPE",
        "Edificio_Riferimento",
        "Nzeb",
        MONTHLY,
    ]
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Section {
    pub sheet: String,
    pub formulas: usize,
    pub numeric: usize,
    pub unavailable: usize,
    pub engine_errors: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Month {
    pub month: usize,
    pub heating: Option<f64>,
    pub cooling: Option<f64>,
    pub heating_ref: Option<f64>,
    pub cooling_ref: Option<f64>,
    pub hot_water: Option<f64>,
    pub pv: Option<f64>,
}
// The annual calculation, reference check and import audit must address the
// same six series. The reference report keeps its original public key names.
#[derive(Clone, Copy)]
pub(super) struct Series {
    pub id: &'static str,
    pub reference: &'static str,
    pub de: &'static str,
    pub it: &'static str,
    col: &'static str,
    first: usize,
}
impl Series {
    pub fn address(self, month: usize) -> String {
        debug_assert!((1..=12).contains(&month));
        format!("{}{}", self.col, self.first + month - 1)
    }
}
pub(super) const SERIES: [Series; 6] = [
    Series {
        id: "heating",
        reference: "heat",
        de: "Heizwärme",
        it: "Riscaldamento",
        col: "BB",
        first: 17,
    },
    Series {
        id: "cooling",
        reference: "cool",
        de: "Kühlung",
        it: "Raffrescamento",
        col: "BJ",
        first: 68,
    },
    Series {
        id: "heating_ref",
        reference: "heat_ref",
        de: "Heizwärme Referenz",
        it: "Riscaldamento di riferimento",
        col: "BB",
        first: 35,
    },
    Series {
        id: "cooling_ref",
        reference: "cool_ref",
        de: "Kühlung Referenz",
        it: "Raffrescamento di riferimento",
        col: "BJ",
        first: 86,
    },
    Series {
        id: "hot_water",
        reference: "hot_water",
        de: "Warmwasser",
        it: "Acqua calda",
        col: "H",
        first: 158,
    },
    Series {
        id: "pv",
        reference: "pv",
        de: "Photovoltaik",
        it: "Fotovoltaico",
        col: "QU",
        first: 158,
    },
];
pub(super) fn seasonal_sum_ok(months: &[Month], num: impl Fn(&str) -> Option<f64>) -> bool {
    if months.len() != 12 || months.iter().enumerate().any(|(i, m)| m.month != i + 1) {
        return false;
    }
    let close =
        |a: Option<f64>, b: Option<f64>| matches!((a,b),(Some(a),Some(b)) if (a-b).abs()<1e-6);
    let winter = |m: &&Month| !production::summer(m.month as u8);
    let summer = |m: &&Month| production::summer(m.month as u8);
    close(
        num("heat"),
        months.iter().filter(winter).map(|m| m.heating).sum(),
    ) && close(
        num("cool"),
        months.iter().filter(summer).map(|m| m.cooling).sum(),
    ) && close(
        num("ref_heat"),
        months.iter().filter(winter).map(|m| m.heating_ref).sum(),
    ) && close(
        num("ref_cool"),
        months.iter().filter(summer).map(|m| m.cooling_ref).sum(),
    )
}

impl Month {
    pub(super) fn values(&self) -> [Option<f64>; 6] {
        [
            self.heating,
            self.cooling,
            self.heating_ref,
            self.cooling_ref,
            self.hot_water,
            self.pv,
        ]
    }
    pub(super) fn read(book: &Book, eval: &mut Calculation<'_>, month: usize) -> Result<Self> {
        let mut values = [None; 6];
        for (v, s) in values.iter_mut().zip(SERIES) {
            *v = eval.value(book.key(MONTHLY, &s.address(month))?).number();
        }
        let [heating, cooling, heating_ref, cooling_ref, hot_water, pv] = values;
        Ok(Self {
            month,
            heating,
            cooling,
            heating_ref,
            cooling_ref,
            hot_water,
            pv,
        })
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct ResultSet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<climate::Profile>,
    pub schema: String,
    pub template_sha256: String,
    pub version: String,
    pub project: String,
    pub variant: String,
    pub model_sha256: String,
    pub input_sha256: String,
    pub fields: usize,
    pub evaluated: usize,
    pub example: bool,
    pub manual: bool,
    pub issues: Vec<String>,
    pub values: BTreeMap<String, Input>,
    pub errors: BTreeMap<String, String>,
    pub months: Vec<Month>,
    #[serde(default)]
    pub elevation: Elevation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locality: Option<locality::Place>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<usage::Profile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balconies: Option<balcony::Helper>,
    pub seasonal_sum_ok: bool,
    pub sections: Vec<Section>,
    #[serde(default)]
    pub review: review::Review,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exports: Vec<exchange::Summary>,
}
impl ResultSet {
    // The reported change in transmission already includes the corrections
    // of the current workbook. Never use a partial sum of inputs in its place.
    pub(crate) const BRIDGES: Metric = metric!(
        0,
        "bridges",
        QH,
        "J15",
        "Wärmebrücken",
        "Ponti termici",
        "W/K"
    );
    pub(crate) fn bridge_conductance(&self) -> Option<f64> {
        self.num(Self::BRIDGES.id).filter(|n| n.is_finite())
    }
    pub(crate) fn bridge_label(l: Lang) -> String {
        format!("{} · {}", l.t("Wirksam", "Effettivo"), Self::BRIDGES.addr())
    }
    /// These checks must be independent of equality: two spreadsheets can
    /// both have empty (or erroneous) heating results for the same inputs.
    pub fn annual_complete(&self) -> bool {
        [
            "heat",
            "ref_heat",
            "cool",
            "ref_cool",
            "primary",
            "nonrenewable",
            "renewable",
            "co2",
        ]
        .iter()
        .all(|id| self.num(id).is_some_and(f64::is_finite))
            && self.months.len() == 12
            && self.seasonal_sum_ok
            && self.usage.as_ref().is_none_or(usage::Profile::complete)
            && !self.issues.iter().any(|k| {
                k.starts_with("boundary-opening-")
                    || k.starts_with("usage-")
                    || matches!(
                        k.as_str(),
                        "primary-sum"
                            | "missing-G18"
                            | "height-reference"
                            | "climate-selection"
                            | "height-range"
                            | "opening-match"
                            | "dormer-check"
                            | "stock-check"
                            | "solar-check"
                            | "production-check"
                            | "district-check"
                            | "district-source"
                            | "shaft-check"
                            | "partition-match"
                            | "adjacent-renovation"
                            | "ground-water"
                            | "ground-material"
                            | "ground-edge"
                            | "ground-parameters"
                            | "ground-match"
                            | "ground-orphan"
                            | "ground-basement"
                            | "ground-wall-u"
                            | "ground-type"
                    )
            })
    }
    pub fn num(&self, id: &str) -> Option<f64> {
        self.values.get(id).and_then(Input::number)
    }
    pub fn string(&self, id: &str) -> String {
        self.values
            .get(id)
            .map(Input::display)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| self.errors.get(id).cloned().unwrap_or_else(|| "–".into()))
    }
    pub fn current(&self, p: &Project, c: &Case) -> bool {
        self.version == VERSION
            && self.project == p.uid
            && self.variant == c.name
            && self.model_sha256 == stamp(p, c, &Settings::for_case(p, c))
    }
}
pub struct Run {
    pub plan: Plan,
    pub result: ResultSet,
    // Short-lived native results for comparison. Never serialize workbook content.
    pub(super) evaluated_cells: Box<[(Key, Value)]>,
}
pub fn calculate(
    t: &Template,
    p: &Project,
    c: &Case,
    settings: &Settings,
    full: bool,
) -> Result<Run> {
    let plan = plan(t, p, c, settings)?;
    prepared(t, p, c, settings, full, plan)
}
/// Fixed scope of the 1.3.7 full calculation. These sheets also contain
/// outputs not referenced by every variant (e.g. report and export data).
/// Workbook administration (DB and Bestimmung des Codes) is out of scope.
pub(super) const HELPER_SHEETS: &[&str] = &[
    "A",
    "Profile",
    "Clima Provinz (h)",
    "Konstruktionen",
    "Entfeuchtung",
    "Faktoren, Tabellen",
    "Resultati",
    "Radix",
    "Klimadaten-Dati climatici User",
    "Klimadaten-dati clima Italiani",
    "Klimadaten-dati clima Südtirol",
    "Klimadaten-dati clima Friaul",
    "Comuni_catastali_cod_amm",
    "Home",
    "Report",
];

pub(super) fn evaluate_sections(book: &Book, eval: &mut Calculation<'_>) -> Vec<Section> {
    let mut sheets = BTreeMap::new();
    for (i, s) in book.sheets().iter().enumerate() {
        if sections().contains(&s.as_str()) || s.parse::<u8>().is_ok_and(|n| (1..=30).contains(&n))
        {
            sheets.insert(
                i as u16,
                Section {
                    sheet: s.clone(),
                    formulas: 0,
                    numeric: 0,
                    unavailable: 0,
                    engine_errors: 0,
                },
            );
        }
    }
    let selected: Vec<_> = book
        .sheets()
        .iter()
        .enumerate()
        .map(|(i, name)| sheets.contains_key(&(i as u16)) || HELPER_SHEETS.contains(&name.as_str()))
        .collect();
    let mut keys: Vec<_> = book
        .expression_keys()
        .filter(|k| selected[k.sheet as usize])
        .collect();
    keys.sort_unstable();
    for k in keys {
        eval.value(k);
    }
    // A dynamic array's recalculated extent may differ from the saved range.
    for (k, value) in eval.compared() {
        let Some(section) = sheets.get_mut(&k.sheet) else {
            continue;
        };
        section.formulas += 1;
        match value {
            Value::Number(_) => section.numeric += 1,
            Value::Error(e) if e.engine() => section.engine_errors += 1,
            Value::Error(_) => section.unavailable += 1,
            _ => (),
        }
    }
    sheets.into_values().collect()
}

pub(super) fn prepared(
    t: &Template,
    p: &Project,
    c: &Case,
    settings: &Settings,
    full: bool,
    plan: Plan,
) -> Result<Run> {
    let mut eval = t.evaluate(&plan.fields)?;
    let weather = climate::apply(t, &mut eval, settings.weather.as_ref())?;
    let mut result = ResultSet {
        weather,
        schema: "kionov.klimahaus.static/1".into(),
        template_sha256: t.sha256.clone(),
        version: VERSION.into(),
        project: p.uid.clone(),
        variant: c.name.clone(),
        model_sha256: stamp(p, c, settings),
        input_sha256: store::fingerprint(&plan.fields),
        fields: plan.fields.len(),
        evaluated: 0,
        example: plan.example,
        manual: plan.manual,
        issues: plan.issues.clone(),
        values: BTreeMap::new(),
        errors: BTreeMap::new(),
        months: vec![],
        elevation: Default::default(),
        locality: None,
        seasonal_sum_ok: false,
        usage: None,
        balconies: None,
        sections: vec![],
        review: Default::default(),
        exports: vec![],
    };
    for m in metrics() {
        let key = t.book.key(m.sheet, m.cell)?;
        match Input::from_value(eval.value(key)) {
            Ok(v) => {
                result.values.insert(m.id.into(), v);
            }
            Err(e) => {
                result.errors.insert(m.id.into(), e.to_string());
            }
        }
    }
    locality::selected(t, &mut eval, &mut result);
    result.elevation = Elevation::new(
        result.num("height"),
        plan.fields
            .get(&format!("{OBJECT}!G18"))
            .and_then(Input::number),
    );
    if let Some(issue) = result.elevation.issue()
        && !result.issues.iter().any(|q| q == issue)
    {
        result.issues.push(issue.into());
    }
    for month in 1..=12 {
        result.months.push(Month::read(&t.book, &mut eval, month)?);
    }
    let close =
        |a: Option<f64>, b: Option<f64>| matches!((a,b),(Some(a),Some(b)) if (a-b).abs()<1e-6);
    result.seasonal_sum_ok = seasonal_sum_ok(&result.months, |id| result.num(id));
    if !result.seasonal_sum_ok {
        result.issues.push("seasonal-sum".into());
    }
    if plan
        .fields
        .get(&format!("{OBJECT}!I15"))
        .and_then(Input::number)
        == Some(4.)
        && result.string("zone") == "–"
    {
        result.issues.push("custom-zone".into());
    }
    if !close(
        result.num("primary"),
        result
            .num("nonrenewable")
            .zip(result.num("renewable"))
            .map(|(a, b)| a + b),
    ) {
        result.issues.push("primary-sum".into());
    }
    usage::evaluate(&plan, &mut result)?;
    result.balconies = balcony::read(t, &plan.fields, &mut eval)?;
    if result.balconies.is_some() {
        result.issues.push("balcony-helper".into());
    }
    if !result.annual_complete() {
        result.issues.push("annual-incomplete".into());
        if !result.issues.iter().any(|k| k.starts_with("ground-"))
            && result.num("heat").is_none()
            && eval.value(t.book.key(HEAT, "K7")?).number().is_none()
        {
            result.issues.push("heat-emission".into());
        }
    }
    if full {
        result.sections = evaluate_sections(&t.book, &mut eval);
    }
    result.review = review::evaluate(t, p, c, settings, &plan, &result, &mut eval);
    if result
        .review
        .dormers
        .as_ref()
        .is_some_and(|s| !s.eligible())
    {
        result.issues.push("dormer-check".into());
        if !result.issues.iter().any(|k| k == "annual-incomplete") {
            result.issues.push("annual-incomplete".into());
        }
    }
    if result
        .review
        .district
        .as_ref()
        .is_some_and(|q| !q.verified())
    {
        result.issues.push("district-check".into());
        if !result.issues.iter().any(|k| k == "annual-incomplete") {
            result.issues.push("annual-incomplete".into());
        }
    }
    if result
        .review
        .production
        .as_ref()
        .is_some_and(|s| !s.verified())
    {
        result.issues.push("production-check".into());
    }
    if result
        .review
        .production
        .as_ref()
        .is_some_and(production::Balance::unmet)
    {
        result.issues.push("cooling-unmet".into());
    }
    if let Some(b) = &result.review.materials
        && !b.verified()
        && (!settings.environment.is_empty() || b.production.is_some())
        && !result.issues.iter().any(|v| v == "missing-epd")
    {
        result.issues.push("materials-check".into());
    }
    if let Some(b) = &result.review.products {
        if !b.unmapped.is_empty()
            || !b.unused.is_empty()
            || b.positions.iter().any(|v| v.issues.contains_key("manual"))
        {
            result.issues.push("bonus-fields".into());
        }
        if b.score("L53").is_some() && !b.reconciled {
            result.issues.push("bonus-score".into());
        }
    }
    if let Some(b) = &result.review.economics {
        if !b.verified() {
            result.issues.push("economic-check".into());
        } else if b.entered() && !b.complete() {
            result.issues.push("economic-data".into());
        }
    }
    if result.review.solar.as_ref().is_some_and(|s| !s.verified()) {
        result.issues.push("solar-check".into());
        if !result.issues.iter().any(|k| k == "annual-incomplete") {
            result.issues.push("annual-incomplete".into());
        }
    }
    if result.review.stock.iter().any(|v| {
        matches!(
            v.outcome,
            review::Outcome::Failed | review::Outcome::Missing
        )
    }) {
        result.issues.push("stock-check".into());
        if !result.issues.iter().any(|k| k == "annual-incomplete") {
            result.issues.push("annual-incomplete".into());
        }
    }
    if result.review.shafts.iter().any(|q| !q.eligible()) {
        result.issues.push("shaft-check".into());
        if !result.issues.iter().any(|k| k == "annual-incomplete") {
            result.issues.push("annual-incomplete".into());
        }
    }
    if result.review.partitions.iter().any(|q| !q.verified) {
        result.issues.push("partition-match".into());
        if !result.issues.iter().any(|k| k == "annual-incomplete") {
            result.issues.push("annual-incomplete".into());
        }
    }
    if result.review.transfers.iter().any(|q| !q.matched) {
        result.issues.push("opening-match".into());
        if !result.issues.iter().any(|k| k == "annual-incomplete") {
            result.issues.push("annual-incomplete".into());
        }
    }
    if result.review.ground.iter().any(|q| !q.matched) {
        result.issues.push("ground-match".into());
        if !result.issues.iter().any(|k| k == "annual-incomplete") {
            result.issues.push("annual-incomplete".into());
        }
    }
    if let Some((id, e)) = eval.first_failure() {
        result.issues.push(format!("{} · {e}", t.book.label(*id)));
    }
    result.evaluated = eval.calculated();
    result.exports = exchange::summaries(t, settings, &plan.fields, &result.review.scope);
    let evaluated_cells = if full {
        eval.into_results().collect()
    } else {
        Box::default()
    };
    Ok(Run {
        plan,
        result,
        evaluated_cells,
    })
}
pub fn transfer(s: &Study, t: &Template, run: &Run) -> Result<Vec<u8>> {
    let r = &run.result;
    if run
        .plan
        .joints
        .iter()
        .any(|q| q.origin == review::joint::Origin::Resolved)
    {
        let case = s
            .project
            .cases
            .iter()
            .find(|c| c.name == r.variant)
            .context("A.11 · Variante")?;
        ensure!(
            r.current(&s.project, case),
            "A.11 · Projektstand / Stato progetto"
        );
        review::joint::resolve::verify(&r.review, &Settings::for_case(&s.project, case).audit)?;
    }
    // Keep the readable numbers and bind their IEEE 754 representation to
    // the same transfer digest. Windows PowerShell 5.1 parses decimals via
    // System.Decimal, which can move the value by one representable step.
    let bits: BTreeMap<_, _> = run
        .plan
        .fields
        .iter()
        .filter_map(|(name, v)| v.number().map(|n| (name, format!("{:016X}", n.to_bits()))))
        .collect();
    let mut transfer = serde_json::json!({"Zahlen64":bits,"Version":VERSION,"SHA256":store::fingerprint(s),"Projekt":r.project,"Variante":r.variant,
        "Modell":r.model_sha256,"Vorlage":t.sha256,"Eingaben":run.plan.fields,"Quellen":run.plan.origins,"Hinweise":r.issues});
    if let Some(weather) = &r.weather {
        transfer["Stundenklima"] = serde_json::to_value(weather)?;
    }
    Ok(serde_json::to_vec_pretty(&transfer)?)
}
pub fn export(s: &Study, t: &Template, dir: &Path, lang: Lang) -> Result<()> {
    export_checked(s, t, dir, lang, &BTreeMap::new())
}
pub fn export_checked(
    s: &Study,
    t: &Template,
    dir: &Path,
    lang: Lang,
    reference: &BTreeMap<String, PathBuf>,
) -> Result<()> {
    s.linked_ok()?;
    for key in reference.keys() {
        ensure!(
            s.project.cases.iter().filter(|c| &c.name == key).count() == 1,
            "Variante · {key}"
        );
    }
    ensure!(!dir.exists(), "Neuer Ordner / Nuova cartella");
    let parent = dir.parent().context("Ausgabe / Output")?;
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(".kh-static-{}", store::unique()));
    fs::create_dir(&tmp)?;
    let work = (|| -> Result<()> {
        let mut table = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(tmp.join("Jahreswerte.csv"))?;
        table.write_record([
            "Variante",
            "ID",
            lang.t("Kennwert", "Indicatore"),
            lang.t("Einheit", "Unità"),
            "KIONOV",
            lang.t("Zelle", "Cella"),
            lang.t("Hinweis", "Nota"),
        ])?;
        let mut months = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(tmp.join("Monate.csv"))?;
        months.write_record([
            "Variante",
            lang.t("Monat", "Mese"),
            "Qh kWh",
            "Qc kWh",
            "Qh ref kWh",
            "Qc ref kWh",
            "ACS kWh",
            "PV kWh",
        ])?;
        let mut costs = Vec::new();
        for (i, c) in s.project.cases.iter().enumerate() {
            let run = calculate(t, &s.project, c, &Settings::for_case(&s.project, c), true)?;
            let sub = tmp.join(format!("V{:02}", i + 1));
            fs::create_dir(&sub)?;
            let r = &run.result;
            fs::write(sub.join("Statik.json"), serde_json::to_vec_pretty(r)?)?;
            fs::write(sub.join("Eingabeplan.json"), transfer(s, t, &run)?)?;
            exchange::outgoing::export(&sub, &run.plan.fields)?;
            positions::Index::write(&sub, r, &run.plan)?;
            if let Some(helper) = &r.balconies {
                helper.write(&sub, lang)?;
            }
            if run.plan.voids.active() {
                crate::klimahaus::geometry::atria::write(
                    &sub,
                    &run.plan.voids,
                    &adjacent::occupied(c, &Settings::for_case(&s.project, c)).model,
                    lang,
                )?;
            }
            environment::export(&sub, &run.plan, &Settings::for_case(&s.project, c), lang)?;
            review::export(
                &sub,
                &Settings::for_case(&s.project, c).audit,
                &r.review,
                lang,
            )?;
            let checked = reference
                .get(&c.name)
                .map(|file| compare(t, &run, file))
                .transpose()?;
            if let Some(v) = &checked {
                write_check(&sub.join("ProCasaClima"), v)?;
            }
            if let Some(b) = &r.review.economics {
                costs.push((
                    c.name.as_str(),
                    b.clone(),
                    checked.as_ref().is_some_and(Comparison::matches),
                ));
            }
            methods::export(&sub, s, i, r, checked.as_ref(), lang)?;
            usage::export(&sub, r, lang)?;
            fs::write(
                sub.join("Berechnung.pdf"),
                crate::pdf::static137::render(s, i, &run, checked.as_ref(), lang)?,
            )?;
            for m in metrics() {
                let v = r
                    .num(m.id)
                    .map(|x| x.to_string().replace('.', ","))
                    .unwrap_or_else(|| r.string(m.id));
                table.write_record([
                    c.name.as_str(),
                    m.id,
                    m.label(lang),
                    m.unit,
                    &v,
                    &m.addr(),
                    r.errors.get(m.id).map_or("", String::as_str),
                ])?;
            }
            for m in &r.months {
                let mut row = vec![c.name.clone(), m.month.to_string()];
                for x in [
                    m.heating,
                    m.cooling,
                    m.heating_ref,
                    m.cooling_ref,
                    m.hot_water,
                    m.pv,
                ] {
                    row.push(
                        x.map(|n| n.to_string().replace('.', ","))
                            .unwrap_or_default(),
                    );
                }
                months.write_record(row)?;
            }
        }
        economics::compare_variants(&tmp, &costs, lang)?;
        table.flush()?;
        months.flush()?;
        drop(table);
        drop(months);
        fs::rename(&tmp, dir)?;
        Ok(())
    })();
    if work.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    work
}
