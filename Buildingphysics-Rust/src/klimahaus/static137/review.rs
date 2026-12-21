//! Source-linked South Tyrol checks. Document presence is kept separate
//! from calculated limits and from decisions reserved to the agency.
use super::*;
use chrono::Datelike;
pub mod air;
pub mod automation;
pub mod daylight;
mod dormers;
pub mod flow;
pub mod generator;
pub mod joint;
mod law;
pub mod mechanical;
pub mod mobility;
pub mod moisture;
mod neighbours;
mod networks;
pub mod opaque;
mod parking;
pub mod photos;
pub mod pressure;
pub mod products;
pub mod radon;
pub mod renewables;
pub mod seals;
mod shafts;
pub mod sound;
mod status;
pub use status::Status;
mod stock_check;
pub mod sun;
pub mod timber;
pub mod supply;
pub mod ventilation;
pub mod water;
pub use law::{Bonus, Existing, Intervention, Legal, source_url};
use std::fs;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    #[default]
    Automatic,
    Renovation,
    Nature,
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Audit {
    pub target: Target,
    #[serde(skip_serializing_if = "Legal::empty")]
    pub legal: Legal,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub wood_levels: BTreeMap<usize, timber::Choice>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub wood: timber::wood::Choices,
    #[serde(skip_serializing_if = "radon::Protection::empty")]
    pub radon: radon::Protection,
    #[serde(skip_serializing_if = "air::Indoor::empty")]
    pub indoor: air::Indoor,
    #[serde(skip_serializing_if = "sound::Survey::empty")]
    pub sound: sound::Survey,
    #[serde(skip_serializing_if = "pressure::Survey::empty")]
    pub pressure: pressure::Survey,
    #[serde(skip_serializing_if = "sun::Survey::empty")]
    pub sun: sun::Survey,
    #[serde(skip_serializing_if = "opaque::Survey::empty")]
    pub opaque: opaque::Survey,
    #[serde(skip_serializing_if = "joint::Survey::empty")]
    pub joints: joint::Survey,
    #[serde(skip_serializing_if = "moisture::Survey::empty")]
    pub moisture: moisture::Survey,
    #[serde(skip_serializing_if = "generator::Survey::empty")]
    pub generators: generator::Survey,
    #[serde(skip_serializing_if = "supply::Survey::empty")]
    pub supply: supply::Survey,
    #[serde(skip_serializing_if = "mechanical::Survey::empty")]
    pub mechanical: mechanical::Survey,
    #[serde(skip_serializing_if = "automation::Survey::empty")]
    pub automation: automation::Survey,
    #[serde(skip_serializing_if = "mobility::Survey::empty")]
    pub mobility: mobility::Survey,
    #[serde(skip_serializing_if = "renewables::Survey::empty")]
    pub renewables: renewables::Survey,
    #[serde(skip_serializing_if = "products::Survey::empty")]
    pub products: products::Survey,
    #[serde(skip_serializing_if = "water::Survey::empty")]
    pub water: water::Survey,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub openings: BTreeMap<String, seals::Opening>,
    pub measures: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub light_rooms: BTreeMap<String, daylight::Choice>,
    pub facts: BTreeSet<String>,
    pub evidence: BTreeMap<String, Vec<Record>>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<photos::Binding>,
    pub bytes: u64,
    pub sha256: String,
    pub scope: String,
}
impl Audit {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        self.legal.validate()?;
        ensure!(
            self.wood_levels.values().all(|v| hex(&v.geometry)),
            "Holzbau · Geschosse / Legno · piani"
        );
        timber::wood::validate(&self.wood)?;
        self.radon.validate()?;
        self.indoor.validate()?;
        self.sound.validate()?;
        self.pressure.validate()?;
        self.sun.validate()?;
        self.opaque.validate()?;
        self.joints.validate()?;
        self.moisture.validate()?;
        self.generators.validate()?;
        self.supply.validate()?;
        self.mechanical.validate()?;
        self.automation.validate()?;
        self.mobility.validate()?;
        self.renewables.validate()?;
        self.products.validate()?;
        self.water.validate()?;
        ensure!(self.openings.len() <= 250, "Öffnungen / Aperture");
        for (k, v) in &self.openings {
            v.validate(k)?;
        }
        for (room, v) in &self.light_rooms {
            ensure!(
                !room.trim().is_empty() && !room.chars().any(char::is_control),
                "Raum / Locale"
            );
            v.validate()?;
        }
        for (k, v) in &self.measures {
            let field = measures()
                .iter()
                .find(|f| f.id == ventilation::capacity_id(k).unwrap_or(k.as_str()))
                .with_context(|| format!("Messwert / Misura · {k}"))?;
            ensure!(
                v.is_finite()
                    && *v >= field.min
                    && *v <= field.max
                    && (!field.count || v.fract() == 0.),
                "Wertebereich / Intervallo · {k}"
            );
        }
        for k in &self.facts {
            ensure!(
                facts().iter().any(|a| a.id == k),
                "Merkmal / Caratteristica · {k}"
            );
        }
        ensure!(self.evidence.len() <= 500, "Dokumente / Documenti");
        for (id, items) in &self.evidence {
            ensure!(
                valid_id(id) && items.len() <= if id == photos::KEY { 2000 } else { 200 },
                "Nachweis / Documento · {id}"
            );
            for r in items {
                ensure!(
                    r.photo.is_none() || id == photos::KEY,
                    "Fotodokumentation / Documentazione fotografica"
                );
                r.validate()?;
            }
        }
        Ok(())
    }
    pub fn value(&self, id: &str) -> Option<f64> {
        self.measures.get(id).copied()
    }
    pub fn has(&self, id: &str) -> bool {
        self.facts.contains(id)
    }
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
        && !id.contains("..")
}
fn suffix(name: &str) -> Result<String> {
    let s = Path::new(name)
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    ensure!(
        matches!(
            s.as_str(),
            "pdf"
                | "dxf"
                | "dwg"
                | "xlsx"
                | "doc"
                | "docx"
                | "odt"
                | "png"
                | "jpeg"
                | "jpg"
                | "tif"
                | "tiff"
                | "csv"
                | "p7m"
        ),
        "Dateityp / Tipo di file"
    );
    Ok(s)
}
fn hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}
pub fn scope(p: &Project, c: &Case, settings: &Settings) -> String {
    let mut config = settings.clone();
    config.audit.evidence.clear();
    config.application = application::Application::default();
    config.reference = None;
    // The two hourly switches do not describe an Excel input or a document
    // property. Keep every other input (including shading and zone IDs).
    // Combined reports and hourly runs still use the full, unmodified stamp.
    let mut usage = c.usage.clone();
    let mut per_zone = c.per_zone.clone();
    for u in std::iter::once(&mut usage).chain(per_zone.values_mut()) {
        u.summer_shade = false;
        u.summer_night_air = false;
    }
    stamp_profiles(p, c, &config, &usage, &per_zone)
}
impl Record {
    fn validate(&self) -> Result<()> {
        ensure!(
            self.name.len() <= 255
                && !self.name.contains(['/', '\\', ':'])
                && !self.name.chars().any(char::is_control)
                && self.bytes > 0
                && self.bytes <= 256 * 1024 * 1024
                && hex(&self.sha256)
                && hex(&self.scope),
            "Beleg / Allegato"
        );
        if let Some(b) = &self.photo {
            b.validate()?;
        }
        suffix(&self.name)?;
        Ok(())
    }
    fn path(&self) -> Result<PathBuf> {
        self.validate()?;
        Ok(store::local()
            .join("KlimaHaus")
            .join("Belege")
            .join(format!("{}.{}", self.sha256, suffix(&self.name)?)))
    }
    pub fn file(&self) -> Result<PathBuf> {
        let file = self.path()?;
        ensure!(
            file.is_file()
                && fs::metadata(&file)?.len() == self.bytes
                && store::file_hash(&file)? == self.sha256,
            "Beleg fehlt oder geändert / Allegato diverso o mancante · {}",
            self.name
        );
        Ok(file)
    }
    pub fn import(source: &Path, scope: &str) -> Result<Self> {
        let name = source
            .file_name()
            .and_then(|s| s.to_str())
            .context("Dateiname / Nome file")?
            .to_owned();
        let kind = suffix(&name)?;
        let bytes = store::read(source, 256)?;
        let ok = match kind.as_str() {
            "pdf" => bytes.starts_with(b"%PDF-"),
            "xlsx" => Book::check_xlsx(std::io::Cursor::new(&bytes)).is_ok(),
            "docx" | "odt" => bytes.starts_with(b"PK\x03\x04"),
            "jpg" | "jpeg" => bytes.starts_with(b"\xff\xd8"),
            "png" => bytes.starts_with(b"\x89PNG"),
            "dwg" => bytes.starts_with(b"AC10"),
            "tif" | "tiff" => bytes.starts_with(b"II") || bytes.starts_with(b"MM"),
            _ => !bytes.is_empty(),
        };
        ensure!(ok, "Dateiinhalt / Contenuto del file");
        let record = Self {
            name,
            photo: None,
            bytes: bytes.len() as u64,
            sha256: store::hash(&bytes),
            scope: scope.into(),
        };
        let path = record.path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        if !path.exists() {
            store::write(&path, &bytes)?;
        }
        record.file()?;
        Ok(record)
    }
}
pub struct Field {
    pub id: &'static str,
    pub de: &'static str,
    pub it: &'static str,
    pub unit: &'static str,
    pub min: f64,
    pub max: f64,
    pub count: bool,
    pub group: usize,
}
impl Field {
    pub fn label(&self, l: Lang) -> &'static str {
        l.t(self.de, self.it)
    }
}
macro_rules! number {
    ($g:expr,$id:expr,$de:expr,$it:expr,$u:expr,$lo:expr,$hi:expr) => {
        Field {
            id: $id,
            de: $de,
            it: $it,
            unit: $u,
            min: $lo,
            max: $hi,
            count: matches!($u, "n"),
            group: $g,
        }
    };
}
pub fn measures() -> &'static [Field] {
    static F: std::sync::LazyLock<Vec<Field>> = std::sync::LazyLock::new(|| {
        vec![
            number!(
                3,
                "fer_dhw",
                "Erneuerbarer Anteil Warmwasser",
                "Quota rinnovabile ACS",
                "%",
                0.,
                100.
            ),
            number!(
                3,
                "fer_total",
                "Warmwasser, Heizen und Kühlen",
                "ACS e climatizzazione",
                "%",
                0.,
                100.
            ),
            number!(
                3,
                "fer_hc",
                "Heizen und Kühlen ohne Warmwasser",
                "Climatizzazione senza ACS",
                "%",
                0.,
                100.
            ),
            number!(
                4,
                "home_share",
                "Wohnanteil der Baumasse",
                "Quota volume residenziale",
                "%",
                0.,
                100.
            ),
            number!(
                4,
                "permitted_volume",
                "Zulässige oberirdische Baumasse",
                "Volumetria fuori terra ammessa",
                "m³",
                0.001,
                1000000000.
            ),
            number!(
                4,
                "original_volume",
                "Bestand am 04.09.2007",
                "Volume esistente al 04.09.2007",
                "m³",
                0.,
                1000000000.
            ),
            number!(
                4,
                "eligible_volume",
                "Anrechenbarer Bestand",
                "Volume esistente computabile",
                "m³",
                0.001,
                1000000000.
            ),
            number!(
                4,
                "demolished",
                "Abgebrochene Baumasse",
                "Volume demolito",
                "%",
                0.,
                100.
            ),
            number!(
                4,
                "bonus_volume",
                "Beantragter Bonus",
                "Bonus richiesto",
                "m³",
                0.,
                1000000000.
            ),
            number!(
                4,
                "home_volume_after",
                "Wohnbaumasse nach Eingriff",
                "Volume residenziale dopo i lavori",
                "m³",
                0.,
                1000000000.
            ),
            number!(
                4,
                "wood_area",
                "Bruttogeschossfläche ohne Untergeschosse",
                "Superficie lorda fuori terra",
                "m²",
                0.001,
                1000000000.
            ),
            number!(
                4,
                "wood_kg",
                "Anrechenbare Holzmasse laut CO₂-Tool",
                "Massa di legno dal CO₂-Tool",
                "kg",
                0.,
                10000000000.
            ),
            number!(
                4,
                "wood_region",
                "Vollholz aus bis zu 500 km Entfernung",
                "Legno massiccio entro 500 km",
                "%",
                0.,
                100.
            ),
            number!(
                0,
                "hdd",
                "Heizgradtage am Standort",
                "Gradi giorno del comune",
                "Kd",
                0.,
                20000.
            ),
            number!(
                0,
                "apartments",
                "Wohneinheiten",
                "Unità abitative",
                "n",
                1.,
                100000.
            ),
            number!(
                0,
                "bdt_count",
                "Gemessene Einheiten",
                "Unità misurate",
                "n",
                0.,
                100000.
            ),
            number!(
                0,
                "n50",
                "Gemessenes n50 bzw. Mittelwert",
                "n50 misurato o medio",
                "1/h",
                0.,
                100.
            ),
            number!(
                0,
                "solar_yield",
                "PVGIS · spezifischer Ertrag",
                "PVGIS · resa specifica",
                "kWh/kWp",
                0.,
                5000.
            ),
            number!(
                0,
                "feasible_kw",
                "Technisch mögliche Leistung",
                "Potenza tecnicamente possibile",
                "kWp",
                0.,
                1e8
            ),
            number!(
                0,
                "hvac_kw",
                "Nennleistung Heizung oder Kühlung",
                "Potenza nominale termica o frigorifera",
                "kW",
                0.,
                1e8
            ),
            number!(
                0,
                "t_si",
                "Niedrigste innere Oberflächentemperatur",
                "Temperatura superficiale interna minima",
                "°C",
                -100.,
                100.
            ),
            number!(0, "parking", "Stellplätze", "Posti auto", "n", 0., 1e6),
            number!(
                0,
                "chargers",
                "Ladepunkte",
                "Punti di ricarica",
                "n",
                0.,
                1e6
            ),
            number!(
                1,
                "before_heat",
                "Hüllenkennwert vor dem Eingriff",
                "Indice involucro prima dell’intervento",
                "kWh/(m²a)",
                0.001,
                1e6
            ),
            number!(
                1,
                "before_system",
                "Primärenergie Anlage vorher",
                "Energia primaria impianto prima",
                "kWh/a",
                0.001,
                1e12
            ),
            number!(
                1,
                "after_system",
                "Primärenergie Anlage nachher",
                "Energia primaria impianto dopo",
                "kWh/a",
                0.,
                1e12
            ),
            number!(
                1,
                "new_n50",
                "n50 einer neuen Einheit im Bestand",
                "n50 nuova unità nell’esistente",
                "1/h",
                0.,
                100.
            ),
            number!(
                1,
                "return_temperature",
                "Rücklauftemperatur Brennwertkessel",
                "Ritorno caldaia a condensazione",
                "°C",
                0.,
                120.
            ),
            number!(
                1,
                "storage_r",
                "Wärmedurchlasswiderstand Speicher",
                "Resistenza termica accumulo",
                "m²K/W",
                0.,
                100.
            ),
            number!(
                1,
                "pump_eei",
                "Energieeffizienzindex Pumpe",
                "Indice di efficienza pompa",
                "–",
                0.,
                10.
            ),
            number!(
                1,
                "dhw_cop",
                "COP Warmwasser-Wärmepumpe",
                "COP pompa di calore ACS",
                "–",
                0.,
                50.
            ),
            number!(
                2,
                "waste_heat",
                "Unvermeidbare Abwärme und Abkälte, anrechenbar",
                "Calore e freddo di scarto ammissibili",
                "kWh/a",
                0.,
                1e12
            ),
            number!(
                2,
                "vent_ref",
                "Referenzluftstrom je Gerät",
                "Portata di riferimento per macchina",
                "m³/h",
                0.,
                1e9
            ),
            number!(
                2,
                "vent_max",
                "Maximalstrom je Gerät",
                "Portata massima per macchina",
                "m³/h",
                0.01,
                1e9
            ),
            number!(
                2,
                "air_minimum",
                "Strengerer Mindestluftwechsel",
                "Ricambio minimo più restrittivo",
                "1/h",
                0.,
                100.
            ),
            number!(
                2,
                "daylight",
                "Mittlerer Tageslichtfaktor",
                "Fattore medio di luce diurna",
                "%",
                0.,
                100.
            ),
            number!(
                2,
                "glazing_net",
                "Glasfläche je Raumfläche",
                "Superficie vetrata su superficie locale",
                "%",
                0.,
                1000.
            ),
            number!(
                2,
                "glazing_vertical",
                "Glasanteil an vertikalen Außenflächen",
                "Quota vetrata su superfici verticali esterne",
                "%",
                0.,
                100.
            ),
            number!(
                2,
                "facade_db",
                "Fassade D2m,nT,w",
                "Facciata D2m,nT,w",
                "dB",
                0.,
                160.
            ),
            number!(
                2,
                "partition_db",
                "Luftschall R’w",
                "Isolamento aereo R’w",
                "dB",
                0.,
                160.
            ),
            number!(
                2,
                "impact_db",
                "Trittschall L’nw",
                "Calpestio L’nw",
                "dB",
                0.,
                160.
            ),
            number!(
                2,
                "noise_cont",
                "Anlagengeräusche kontinuierlich",
                "Impianti continui",
                "dB(A)",
                0.,
                160.
            ),
            number!(
                2,
                "noise_periodic",
                "Anlagengeräusche diskontinuierlich",
                "Impianti discontinui",
                "dB(A)",
                0.,
                160.
            ),
            number!(
                2,
                "radon_bq",
                "Radon am Standort laut Gutachten",
                "Radon sul sito da perizia",
                "Bq/m³",
                0.,
                100000000.
            ),
        ]
    });
    &F
}
pub struct Flag {
    pub group: usize,
    pub id: &'static str,
    pub de: &'static str,
    pub it: &'static str,
}
pub fn facts() -> &'static [Flag] {
    macro_rules! f {
        ($g:expr,$id:expr,$de:expr,$it:expr) => {
            Flag {
                group: $g,
                id: $id,
                de: $de,
                it: $it,
            }
        };
    }
    &[
        f!(
            3,
            "fer_current",
            "Anhang III in der Fassung 2026 anwendbar",
            "Allegato III nella versione 2026 applicabile"
        ),
        f!(
            3,
            "fer_network",
            "Effizientes Netz mit vollständiger Deckung laut B.4",
            "Rete efficiente con copertura integrale ai sensi di B.4"
        ),
        f!(
            4,
            "above_allowed",
            "Bestand übersteigt die zulässige Baumasse",
            "Volume esistente superiore a quello ammesso"
        ),
        f!(4, "agricultural", "Landwirtschaftsgebiet", "Zona agricola"),
        f!(4, "closed_farm", "Geschlossener Hof", "Maso chiuso"),
        f!(
            4,
            "wood_exception",
            "Technische Abweichung während der Ausführung",
            "Scostamento tecnico in corso d’opera"
        ),
        f!(
            0,
            "south_tyrol",
            "Projekt in Südtirol bei abweichenden Klimadaten",
            "Edificio in Alto Adige con clima diverso"
        ),
        f!(
            0,
            "exception",
            "Ausnahmetatbestand nach Art. 4 Abs. 2",
            "Eccezione art. 4 comma 2"
        ),
        f!(
            0,
            "commercial",
            "Sonderfall Gewerbe nach Art. 4 Abs. 3 b",
            "Caso attività produttiva art. 4 comma 3 b"
        ),
        f!(
            0,
            "pvgis",
            "Ertragsausnahme mit PVGIS nachweisen",
            "Eccezione per resa solare con PVGIS"
        ),
        f!(
            0,
            "solar_technical",
            "Technische PV-Begrenzung",
            "Limite tecnico FV"
        ),
        f!(0, "roof_work", "Dach wird erneuert", "Rifacimento tetto"),
        f!(
            0,
            "catalogue",
            "Alle relevanten Anschlüsse katalogkonform",
            "Tutti i nodi pertinenti conformi al catalogo"
        ),
        f!(
            0,
            "vent_04",
            "Lüftung für die Temperaturprüfung nachgewiesen",
            "Ventilazione adeguata per verifica temperatura"
        ),
        f!(
            1,
            "constraints",
            "Bauauflagen verhindern Klasse B",
            "Vincoli che impediscono la classe B"
        ),
        f!(
            1,
            "shading",
            "Alle relevanten Glasflächen mit konformem Sonnenschutz",
            "Schermatura conforme per tutte le superfici interessate"
        ),
        f!(
            1,
            "new_unit",
            "Neue Wohneinheit im Bestand",
            "Nuova unità nell’esistente"
        ),
        f!(1, "upgrade", "Anlagenerneuerung", "Rinnovo impianti"),
        f!(
            1,
            "efficient_heat",
            "Effiziente Fernwärme deckt den gesamten Wärmebedarf",
            "Teleriscaldamento efficiente per tutto il fabbisogno termico"
        ),
        f!(
            1,
            "electric_hp",
            "Elektrische Wärmepumpe als Wärmeerzeuger",
            "Generatore a pompa di calore elettrica"
        ),
        f!(
            1,
            "condensing",
            "Neuer Brennwertkessel",
            "Nuova caldaia a condensazione"
        ),
        f!(
            1,
            "high_temp",
            "Hochtemperatur-Wärmeabgabe",
            "Emissione ad alta temperatura"
        ),
        f!(1, "storage", "Speicher vorhanden", "Accumulo esistente"),
        f!(
            1,
            "existing_storage",
            "Bestehender Speicher",
            "Accumulo non sostituito"
        ),
        f!(
            1,
            "warm_storage",
            "Speicher im beheizten Raum",
            "Accumulo in ambiente riscaldato"
        ),
        f!(
            1,
            "pump",
            "Heizungsumwälzpumpe",
            "Circolatore riscaldamento"
        ),
        f!(1, "class_a_pump", "Pumpe der Klasse A", "Pompa classe A"),
        f!(
            1,
            "water_hp",
            "Warmwasser-Wärmepumpe",
            "Pompa di calore ACS"
        ),
        f!(
            2,
            "rebuild",
            "Abbruch und Wiederaufbau",
            "Demolizione e ricostruzione"
        ),
        f!(
            2,
            "eco_verified",
            "Ökobilanz für alle relevanten Bauteile erfasst",
            "Dati ambientali di tutti gli elementi inseriti"
        ),
        f!(
            2,
            "water_verified",
            "Alle Wasser- und Grundstücksdaten erfasst",
            "Tutti i dati idrici e di lotto inseriti"
        ),
        f!(
            2,
            "co2_control",
            "CO₂-geführte Lüftung",
            "Ventilazione regolata da CO₂"
        ),
        f!(
            2,
            "no_vent",
            "Keine Lüftungsanlage",
            "Senza ventilazione meccanica"
        ),
        f!(
            2,
            "open_living",
            "Wohnraum mit offener Küche",
            "Soggiorno con cucina a vista"
        ),
        f!(
            2,
            "en17037",
            "Beleuchtung nach EN 17037 belegt",
            "Illuminazione verificata secondo EN 17037"
        ),
    ]
}
#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Met,
    Failed,
    Missing,
    Document,
    Review,
    Exception,
}
impl Outcome {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Met => l.t("Eingehalten", "Rispettato"),
            Self::Failed => l.t("Verfehlt", "Non conforme"),
            Self::Missing => l.t("Wert fehlt", "Dato mancante"),
            Self::Document => l.t("Beleg fehlt", "Allegato mancante"),
            Self::Review => l.t("Zu prüfen", "Da verificare"),
            Self::Exception => l.t("Ausnahme prüfen", "Verificare deroga"),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub de: String,
    pub it: String,
    pub outcome: Outcome,
    pub value: String,
    pub source: String,
    pub section: String,
}
impl Item {
    pub fn label(&self, l: Lang) -> &str {
        l.t(&self.de, &self.it)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Review {
    pub scope: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub application_scope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intervention_kind: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timber: Option<timber::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wood: Option<timber::wood::Proposal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub climate_group: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_building: Option<bool>,
    pub checks: Vec<Item>,
    pub preliminary: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub light_rooms: Vec<daylight::Space>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flows: Vec<flow::ZoneFlow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sound: Vec<sound::ResultRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressure: Option<pressure::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sun: Option<sun::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opaque: Option<opaque::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cladding: Option<cladding::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<dimensions::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joints: Option<joint::Summary>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ground: Vec<ground::Reading>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transfers: Vec<transfer::Reading>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adjacent: Vec<adjacent::Room>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub partitions: Vec<adjacent::Reading>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shafts: Vec<shaft::ResultRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dormers: Option<dormer::Summary>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stock: Vec<stock::Record>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub district: Option<district::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moisture: Option<moisture::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generators: Option<generator::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<supply::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mechanical: Option<mechanical::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automation: Option<automation::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mobility: Option<mobility::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renewables: Option<renewables::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solar: Option<solar::Balance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub production: Option<production::Balance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub economics: Option<economics::Balance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub materials: Option<materials::Balance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub products: Option<products::Summary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water: Option<water::Balance>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub openings: Vec<seals::Entry>,
}
fn rank(s: &str) -> Option<usize> {
    let s = s.trim().to_ascii_uppercase().replace([' ', '.'], "");
    ["GOLD", "A0", "A", "B", "C", "D", "E", "F", "G"]
        .iter()
        .position(|v| s == *v)
}
fn n50_sampling(units: usize) -> usize {
    match units {
        0 => 0,
        1..=5 => 1,
        6..=10 => 2,
        11..=15 => 3,
        16..=22 => 4,
        _ => 5,
    }
}
fn improvement(a: f64, b: f64) -> f64 {
    100. * (a - b) / a
}
fn num(x: f64) -> String {
    if x == 0. {
        return "0".into();
    }
    let s = format!("{x:.4}");
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn pv_comparison(installed: Option<f64>, required: Option<f64>) -> String {
    let (Some(p), Some(r)) = (installed, required) else {
        return format!("{} / {} kWp", val(installed), val(required));
    };
    let kw = |v: f64| {
        format!("{v:.6}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .replace('.', ",")
    };
    let (mut a, mut b) = (kw(p), kw(r));
    if a == b && p != r {
        a = p.to_string().replace('.', ",");
        b = r.to_string().replace('.', ",");
    }
    let sign = if p < r { "<" } else { "≥" };
    format!("{a} {sign} {b} kWp")
}
fn passed(x: bool) -> Outcome {
    if x { Outcome::Met } else { Outcome::Failed }
}
fn observed(v: Option<bool>) -> Outcome {
    v.map(passed).unwrap_or(Outcome::Missing)
}
fn val(v: Option<f64>) -> String {
    v.map(num).unwrap_or_else(|| "–".into())
}
// Use the total reported in the summary, cross-checked against the
// lifecycle result. The construction indicator alone is not the final ICC.
fn nature_icc(
    summary: Option<f64>,
    lifetime: Option<f64>,
    verified: bool,
    program: &str,
) -> (Option<f64>, Outcome) {
    let Some((score, life)) = summary.zip(lifetime) else {
        return (None, Outcome::Missing);
    };
    if !verified {
        return (None, Outcome::Missing);
    }
    if !score.is_finite() || !life.is_finite() || (score - life).abs() > 1e-6 {
        return (None, Outcome::Review);
    }
    let expected = score <= 250.;
    let status = match program.trim().to_lowercase().as_str() {
        "soddisfatto" | "erfüllt" | "eingehalten" => Some(true),
        "non soddisfatto" | "nicht erfüllt" | "nicht eingehalten" => Some(false),
        _ => None,
    };
    (
        Some(score),
        if status == Some(expected) {
            passed(expected)
        } else {
            Outcome::Review
        },
    )
}
fn cladding_check(a: &mut Assess<'_>, c: &Case, s: &Settings, plan: &Plan) {
    let Some(opaque) = a.report.opaque.as_ref() else {
        return;
    };
    let Some(summary) = cladding::assess(c, s, plan, opaque) else {
        return;
    };
    if summary.active() {
        let src = a.ref_id;
        a.ref_id = "1367";
        let count = summary
            .rows
            .iter()
            .filter(|q| q.active() && q.check())
            .count();
        let total = summary.rows.iter().filter(|q| q.active()).count();
        a.test(
            "cladding",
            "2.3",
            "Belüftungsebene und thermische Schichten",
            "Ventilazione e strati termici",
            format!("{count} / {total}"),
            if summary.verified() {
                Outcome::Met
            } else {
                Outcome::Review
            },
        );
        a.ref_id = src;
    }
    a.report.cladding = Some(summary);
}
struct Assess<'a> {
    cfg: &'a Audit,
    report: Review,
    ref_id: &'static str,
}
impl Assess<'_> {
    fn test(&mut self, id: &str, section: &str, de: &str, it: &str, what: String, state: Outcome) {
        let code = if self.ref_id == "1367" && !id.starts_with("nature-") {
            format!("nature-{id}")
        } else {
            id.to_owned()
        };
        self.report.checks.push(Item {
            id: code,
            section: section.into(),
            source: self.ref_id.into(),
            de: de.into(),
            it: it.into(),
            value: what,
            outcome: state,
        });
    }
    fn doc(&mut self, id: &str, section: &str, de: &str, it: &str) {
        let code = if self.ref_id == "1367" && !id.starts_with("nature-") {
            format!("nature-{id}")
        } else {
            id.to_owned()
        };
        let n = self
            .cfg
            .evidence
            .get(&code)
            .into_iter()
            .flatten()
            .filter(|v| v.scope == self.report.scope && v.file().is_ok())
            .count();
        let state = if n > 0 {
            Outcome::Review
        } else {
            Outcome::Document
        };
        self.test(
            id,
            section,
            de,
            it,
            if n > 0 {
                format!("{n} ×")
            } else {
                "–".into()
            },
            state,
        );
    }
    fn limit(
        &mut self,
        id: &str,
        section: &str,
        de: &str,
        it: &str,
        v: Option<f64>,
        op: &str,
        threshold: f64,
        unit: &str,
    ) {
        let state = observed(v.map(|n| match op {
            "≤" => n <= threshold,
            "<" => n < threshold,
            "≥" => n >= threshold,
            ">" => n > threshold,
            _ => false,
        }));
        self.test(
            id,
            section,
            de,
            it,
            format!("{} {unit}   /   {op} {} {unit}", val(v), num(threshold)),
            state,
        )
    }
    fn check_rating(&mut self, id: &str, section: &str, rating: &str, min: &str) {
        self.test(
            id,
            section,
            "Rechenklasse",
            "Classe di calcolo",
            format!("{rating}   /   {min}"),
            observed(rank(rating).zip(rank(min)).map(|(a, b)| a <= b)),
        );
    }
    fn specific_yield(&self) -> Option<f64> {
        if let Some(d) = self.report.solar.as_ref().and_then(|s| s.pvgis.as_ref()) {
            return d.specific();
        }
        self.cfg.value("solar_yield")
    }
    fn solar(
        &mut self,
        pv: Option<f64>,
        footprint: Option<f64>,
        min_w: f64,
        min_yield: f64,
        nature: bool,
        share: Option<f64>,
    ) {
        let proof = if nature { "1.2" } else { "Art. 4.4–6" };
        let specific = self.specific_yield();
        let joint = self
            .report
            .solar
            .as_ref()
            .and_then(|b| b.parking.as_ref())
            .filter(|r| !nature && r.combined());
        let required = if let Some(r) = joint {
            r.required
        } else {
            footprint.filter(|v| *v > 0.).map(|v| v * min_w / 1000.)
        };
        let feasible = if let Some(r) = joint {
            self.cfg
                .value("feasible_kw")
                .zip(r.input.feasible_kw)
                .map(|(b, p)| b + p)
        } else {
            self.cfg.value("feasible_kw")
        };
        let joined = joint.is_some();
        let sufficient = pv.zip(required).is_some_and(|(p, r)| p >= r);
        let exemption = self.cfg.has("pvgis") && specific.is_some_and(|x| x >= 0. && x < min_yield);
        if let Some(data) = &mut self.report.solar {
            data.requirement(
                nature,
                min_w,
                pv,
                footprint,
                exemption || self.cfg.has("solar_technical") || pv.is_some_and(|x| x > 19.),
            );
        }
        if pv.is_some_and(|x| x > 19.) {
            self.limit(
                "pv",
                proof,
                "Installierte Leistung",
                "Potenza installata",
                pv,
                ">",
                19.,
                "kWp",
            );
            return;
        }
        let m = self.cfg;
        if m.has("pvgis") && !sufficient && (exemption || specific.is_none()) {
            self.limit(
                "pv-yield",
                proof,
                "PVGIS · Standortertrag",
                "PVGIS · resa del sito",
                specific,
                "<",
                min_yield,
                "kWh/kWp",
            );
            self.doc(
                "pvgis",
                proof,
                "Nachweis für Ertragsausnahme",
                "Prova per deroga di resa",
            );
            if exemption {
                return;
            }
        }
        if m.has("solar_technical") {
            let requested = feasible
                .zip(required)
                .map(|(x, limit)| if nature && x < 1. { 0. } else { x.min(limit) });
            self.test(
                "pv-tech",
                proof,
                "Technisch mögliche PV-Leistung",
                "Potenza FV tecnicamente possibile",
                pv_comparison(pv, requested),
                observed(pv.zip(requested).map(|(p, r)| p >= r)),
            );
            self.limit(
                "renewable-technical",
                proof,
                "Deckung bei technischer Begrenzung",
                "Copertura con limite tecnico",
                share,
                "≥",
                65.,
                "%",
            );
            self.doc(
                "feasibility",
                proof,
                "Technisch-wirtschaftlicher Bericht",
                "Relazione tecnico-economica",
            );
        } else {
            self.test(
                "pv",
                proof,
                if joined {
                    "Leistung für Gebäude und Parkplatz"
                } else {
                    "Leistung je überbauter Fläche"
                },
                if joined {
                    "Potenza complessiva per edificio e parcheggio"
                } else {
                    "Potenza su superficie coperta"
                },
                format!(
                    "{}  ({} W/m²{})",
                    pv_comparison(pv, required),
                    num(min_w),
                    if joined { " + 50 W/m²" } else { "" }
                ),
                observed(pv.zip(required).map(|(p, r)| p >= r)),
            );
        }
    }
}

pub fn evaluate(
    t: &Template,
    p: &Project,
    c: &Case,
    settings: &Settings,
    plan: &Plan,
    r: &ResultSet,
    calc: &mut Calculation<'_>,
) -> Review {
    use Outcome::{Exception, Failed, Met, Missing};
    let m = &settings.audit;
    let input = |sheet: &str, addr: &str| {
        plan.fields
            .get(&format!("{sheet}!{addr}"))
            .map(Input::value)
            .or_else(|| {
                t.book
                    .key(sheet, addr)
                    .ok()
                    .filter(|k| !t.book.is_formula(*k))
                    .map(|k| t.book.stored(k))
            })
            .unwrap_or_default()
    };
    let get = |sh: &str, a: &str| input(sh, a).number();
    let object = |a: &str| get(OBJECT, a);
    let kind = object("J8").unwrap_or_default() as usize;
    let usage = object("I6").unwrap_or_default() as usize;
    let new = matches!(kind, 1 | 6);
    let residence = matches!(usage, 2 | 3);
    let public = matches!(input(OBJECT, "J6"), Value::Bool(true) | Value::Number(1.));
    let nature = m.target == Target::Nature
        || m.target == Target::Automatic && kind == 6
        || m.legal.bonus == Bonus::Nature;
    let repair = m.target == Target::Renovation;
    let technical = scope(p, c, settings);
    let mut a = Assess {
        cfg: m,
        report: Review {
            application_scope: application::digest(&settings.application, &technical),
            scope: technical,
            intervention_kind: (1..=8).contains(&kind).then_some(kind as u8),
            timber: None,
            wood: None,
            public_building: Some(public),
            climate_group: object("I15").map(|v| v as u8),
            checks: vec![],
            preliminary: true,
            light_rooms: Vec::new(),
            flows: Vec::new(),
            sound: Vec::new(),
            pressure: None,
            sun: None,
            opaque: None,
            cladding: None,
            dimensions: dimensions::read(c, settings),
            joints: None,
            ground: ground::read(t, plan, calc),
            transfers: transfer::read(t, plan, calc),
            adjacent: plan.adjacent.clone(),
            partitions: adjacent::read(t, plan, calc),
            shafts: vec![],
            dormers: None,
            stock: plan.stock.clone(),
            district: None,
            moisture: None,
            generators: None,
            supply: None,
            mechanical: None,
            automation: None,
            mobility: None,
            renewables: None,
            solar: None,
            production: None,
            economics: None,
            materials: None,
            products: None,
            water: water::read(t, calc, m, plan, residence),
            openings: Vec::new(),
        },
        ref_id: "1265",
    };
    if let Some(q) = &a.report.dimensions {
        let open = q.open();
        let checked = q
            .rows
            .iter()
            .filter(|r| r.state.open() || r.state == dimensions::State::Model)
            .map(|r| r.elements.len())
            .sum::<usize>();
        if checked > 0 {
            a.ref_id = "1327";
            a.test(
                "plan-dimensions",
                "A.3 / A.4",
                "Planmaße und Aufbauten · interne Prüfung",
                "Quote di progetto e stratigrafie · controllo interno",
                format!("{} / {}", checked - open, checked),
                if open == 0 { Met } else { Outcome::Review },
            );
            a.ref_id = "1265";
        }
    }
    let thermal = adjacent::thermal(c, settings);
    let occupied = adjacent::occupied(c, settings);
    let adjusted = plan.voids.adjust(&occupied);
    let c = adjusted.as_ref();
    let tyrol = p.site.country.eq_ignore_ascii_case("IT")
        && (object("I15") == Some(2.) || m.has("south_tyrol"));
    neighbours::audit(&mut a, plan, kind, tyrol);
    shafts::audit(&mut a, plan, kind, usage, tyrol);
    stock_check::audit(&mut a, plan);
    a.report.district = district::read(t, plan, settings, r, calc, tyrol);
    networks::audit(&mut a);
    renewables::audit(&mut a, t, calc, object("I8"), public, tyrol);
    let mut budget = economics::read(t, calc);
    budget.linked = plan.quantities.linked.clone();
    a.report.economics = Some(budget);
    let materials = materials::read(t, calc, plan, c, settings);
    let quantified = materials.verified() && !plan.issues.iter().any(|e| e == "orphan-epd");
    let material_state = if quantified {
        Met
    } else if materials.entries.is_empty() || !materials.missing().is_empty() {
        Missing
    } else {
        Outcome::Review
    };
    let material_count = format!(
        "{} / {}",
        materials.checks.iter().filter(|v| v.equal).count(),
        materials.checks.len()
    );
    let grouped = materials.grouped();
    a.report.materials = Some(materials);
    a.report.production = Some(production::read(t, calc, a.report.renewables.as_ref()));
    a.report.solar = solar::read(
        t,
        settings,
        plan,
        r,
        calc,
        a.report.renewables.as_ref(),
        a.report.production.as_ref(),
    );
    if let Some(link) = &settings.solar.pvgis
        && let Some(s) = &mut a.report.solar
    {
        let station = methods::at_site(p,r,a.report.climate_group) == methods::Location::Same;
        let orientation = if s.pv {
            s.cell("G44").zip(s.cell("G43"))
        } else {
            None
        };
        let check = link.verify(&p.site, station, orientation, m.value("solar_yield"));
        let state = if check.report.is_none() {
            Missing
        } else if check.matches() && check.orientation == Some(true) {
            Met
        } else {
            Outcome::Review
        };
        let title = format!(
            "{} m / {} kWh/kWp",
            val(check.distance_m),
            val(check.report.as_ref().map(|d| d.specific))
        );
        s.pvgis = Some(check);
        let source = a.ref_id;
        a.ref_id = "pvgis";
        a.test(
            "pv-resource",
            "PVGIS",
            "Standort, Ausrichtung und Quelle",
            "Località, orientamento e fonte",
            title,
            state,
        );
        a.ref_id = source;
    }
    if !tyrol {
        a.test(
            "scope",
            "Art. 4",
            "Südtiroler Einreichprüfung nicht zugeordnet",
            "Verifiche Alto Adige non assegnate",
            r.climate_label(),
            Outcome::Review,
        );
        // The climate catalogue covers all of Italy. Local construction
        // metrics and shading remain available without asserting that the
        // South Tyrol filing requirements apply to the selected site.
        a.ref_id = "1327";
        sun::audit(
            &mut a, t, p, &thermal, settings, plan, r, calc, usage, false, false,
        );
        opaque::audit(&mut a, t, plan, calc, false, false);
        cladding_check(&mut a, c, settings, plan);
        dormers::audit(&mut a, settings, plan, false);
        moisture::audit(
            &mut a, &thermal, settings, t, calc, usage, new, repair, false,
        );
        joint::audit(&mut a, c, t, plan, calc, &get, false, false, false);
        supply::audit(
            &mut a, t, plan, calc, &get, new, repair, residence, None, false,
        );
        mechanical::audit(&mut a, t, c, plan, r, calc, &get, usage, new, None, false);
        automation::audit(&mut a, t, calc, usage, kind, public, false);
        mobility::audit(
            &mut a,
            t,
            plan,
            calc,
            usage,
            kind,
            public,
            &r.string("zone"),
            false,
        );
        return a.report;
    }
    let date = m.legal.date();
    let year = date.map(|d| d.year()).unwrap_or_default();
    a.test(
        "date",
        "Art. 4",
        "Stichtag und Übergangsrecht",
        "Data e disposizioni transitorie",
        m.legal.application.clone(),
        if date.is_some() {
            Outcome::Review
        } else {
            Missing
        },
    );
    if m.has("exception") {
        a.test(
            "exception",
            "Art. 4.2",
            "Ausnahme vom Anwendungsbereich",
            "Eccezione all’ambito di applicazione",
            "–".into(),
            Exception,
        );
        a.doc(
            "exception-doc",
            "Art. 4.2",
            "Begründung der Ausnahme",
            "Motivazione della deroga",
        );
    }
    let rating = r.string("rating");
    let share = r
        .num("renewable")
        .zip(r.num("primary"))
        .filter(|(x, y)| *y > 0. && *x >= 0. && *x <= *y + 1e-6)
        .map(|(x, y)| 100. * x / y);
    let area = object("F10");
    let built = get(SOLAR, "J40");
    let pv = if matches!(input(SOLAR, "L35"), Value::Bool(false) | Value::Number(0.)) {
        Some(0.)
    } else {
        get(SOLAR, "G42")
    };
    renewables::electricity::audit(&mut a, built, pv, area);
    let major = matches!(kind, 3 | 8);
    let density = parking::density(
        new,
        major,
        public,
        residence,
        m.has("roof_work"),
        year,
        area,
    );
    let credit = parking::assess(
        &mut a,
        settings.solar.parking.as_ref(),
        date.map(|d| d.year()),
        new || major,
        pv,
        built,
        density,
        share,
    );
    if let Some(min_w) = density {
        a.solar(credit.regular, built, min_w, 800., false, share);
    }
    let units = m.value("apartments").or_else(|| (usage == 2).then_some(1.));
    if new {
        let zero = automation::zero_required(m, public) == Some(true);
        let required = if zero {
            "A0"
        } else if m.has("commercial") {
            "C"
        } else {
            "A"
        };
        a.check_rating("class", "Art. 4.3", &rating, required);
        if zero {
            a.doc(
                "zero-emission",
                "Art. 4.3 c",
                "Nullemissionsgebäude",
                "Edificio a emissioni zero",
            );
        }
        renewables::national(&mut a);
        if year >= 2030 || year >= 2028 && area.is_some_and(|x| x > 1000.) {
            if year >= 2030 {
                a.limit(
                    "gwp",
                    "Art. 4.3 e",
                    "Lebenszyklus-GWP",
                    "GWP sul ciclo di vita",
                    r.num("gwp_lifecycle").filter(|_| quantified),
                    "≤",
                    1000.,
                    "kg CO₂e/m²",
                );
            }
            a.test(
                "lca-materials",
                "Anl. 3 · 5",
                "Mengen der Hülle und Ersatz über 100 Jahre",
                "Quantità dell’involucro e sostituzioni in 100 anni",
                material_count.clone(),
                material_state,
            );
            a.doc(
                "lca",
                "Art. 4.3 e",
                "Ökobilanz des Gebäudes",
                "Analisi del ciclo di vita",
            );
        }
    } else {
        if major
            || m.has("upgrade")
            || m.legal.intervention != Intervention::Unspecified
            || object("I8") == Some(1.)
            || !m.renewables.empty()
        {
            renewables::national(&mut a);
        }
        if major || m.has("upgrade") || m.legal.intervention != Intervention::Unspecified {
            a.doc(
                "system-proof",
                "Art. 4.8",
                "Energieeffizienzbericht",
                "Relazione energetica",
            );
        }
    }
    law::bonus(&mut a, &rating, new, kind, credit.bonus, built, share);
    timber::check(&mut a, p, c, plan, settings);
    a.ref_id = "1327";
    sun::audit(
        &mut a, t, p, &thermal, settings, plan, r, calc, usage, new, repair,
    );
    opaque::audit(&mut a, t, plan, calc, new, repair);
    cladding_check(&mut a, c, settings, plan);
    dormers::audit(&mut a, settings, plan, true);
    moisture::audit(
        &mut a, &thermal, settings, t, calc, usage, new, repair, true,
    );
    generator::audit(&mut a, t, plan, settings, r, new, repair);
    supply::audit(
        &mut a, t, plan, calc, &get, new, repair, residence, units, true,
    );
    mechanical::audit(&mut a, t, c, plan, r, calc, &get, usage, new, units, true);
    automation::audit(&mut a, t, calc, usage, kind, public, true);
    mobility::audit(
        &mut a,
        t,
        plan,
        calc,
        usage,
        kind,
        public,
        &r.string("zone"),
        true,
    );
    seals::audit(&mut a, &thermal, repair);
    joint::audit(
        &mut a,
        c,
        t,
        plan,
        calc,
        &get,
        new,
        repair,
        new && rank(&rating) == Some(0),
    );
    if new || repair || !m.pressure.empty() {
        pressure::audit(
            &mut a,
            c,
            pressure::Parameters {
                usage,
                new,
                repair,
                units,
                entered: object("F28"),
                effective: r.num("bdt_effective"),
                gold: rank(&r.string("winter_class")) == Some(0),
            },
        );
    }
    if new {
        a.doc(
            "opaque",
            "4.5.2",
            "Sommerlicher Wärmeschutz und Bauteile",
            "Protezione estiva ed elementi",
        );
        let gold = rank(&rating) == Some(0);
        if m.value("t_si").is_some() || plan.manual {
            a.limit(
                "temperature",
                "4.1–4.2",
                "Zusatzangabe zur Oberflächentemperatur",
                "Temperatura superficiale dichiarata",
                m.value("t_si"),
                "≥",
                if !gold && a.report.joints.as_ref().is_some_and(|v| v.ventilation) {
                    12.6
                } else {
                    17.
                },
                "°C",
            );
        }
        a.doc(
            "junctions",
            "4.1–4.2",
            "Katalogzuordnung oder FEM-Bericht",
            "Catalogo nodi o relazione FEM",
        );
        a.doc("plant", "6", "Technische Anlagen", "Impianti tecnici");
    }
    if repair {
        a.test(
            "r-scope",
            "5.1",
            "Sanierung oder Bestand",
            "Risanamento o esistente",
            r.string("dlh_action"),
            if matches!(kind, 3 | 4 | 5 | 8) {
                Met
            } else if kind == 0 {
                Missing
            } else {
                Outcome::Review
            },
        );
        if m.has("constraints") && rank(&rating).is_some_and(|x| x > 3) {
            let gain = m
                .value("before_heat")
                .zip(r.num("winter_reference"))
                .map(|(x, y)| improvement(x, y));
            a.limit(
                "r-gain",
                "5.2–5.3",
                "Verbesserung der Gebäudehülle",
                "Miglioramento involucro",
                gain,
                "≥",
                50.,
                "%",
            );
            a.ref_id = "1219";
            a.doc(
                "constraints",
                "M2",
                "Nachweis der Bauauflagen",
                "Prova dei vincoli",
            );
            a.ref_id = "1327";
        } else {
            a.check_rating("r-class", "5.3", &rating, "B");
        }
        if m.has("new_unit") && m.pressure.empty() {
            a.limit(
                "r-new-unit",
                "5.7.1",
                "n50 neuer Wohneinheit",
                "n50 nuova unità",
                m.value("new_n50"),
                "≤",
                1.5,
                "1/h",
            );
        }
        for (id, ch, de, it) in [
            (
                "r-envelope",
                "5.4.1",
                "Sanierte opake Bauteile",
                "Elementi opachi riqualificati",
            ),
            (
                "r-boxes",
                "5.4.2–3",
                "Luftdichtheit Rollladenkästen und Türen",
                "Tenuta cassonetti e porte",
            ),
            (
                "r-windows",
                "5.5",
                "Transparente Bauteile und Sonnenschutz",
                "Elementi trasparenti e schermature",
            ),
            (
                "r-bridges",
                "5.6",
                "Sanierte und verbleibende Wärmebrücken",
                "Ponti termici risolti e residui",
            ),
            (
                "r-heating",
                "7.1",
                "Wärmeerzeugung und Auslegung",
                "Generatori e dimensionamento",
            ),
            (
                "r-control",
                "7.3",
                "Regelung und Abrechnung",
                "Regolazione e contabilizzazione",
            ),
            (
                "r-network",
                "7.4",
                "Verteilung und Leitungsdämmung",
                "Distribuzione e isolamento tubi",
            ),
            (
                "r-supply",
                "7.5–6",
                "Speicher und Hilfsenergie",
                "Accumuli e ausiliari",
            ),
            (
                "r-air",
                "7.7",
                "Mechanische Lüftung",
                "Ventilazione meccanica",
            ),
        ] {
            a.doc(id, ch, de, it);
        }
        if m.supply.empty()
            && m.has("storage")
            && !(m.has("existing_storage") && m.has("warm_storage"))
        {
            a.limit(
                "r-storage",
                "7.5",
                "Dämmung des Speichers",
                "Isolamento accumulo",
                m.value("storage_r"),
                "≥",
                if m.has("existing_storage") || m.has("warm_storage") {
                    0.8
                } else {
                    1.6
                },
                "m²K/W",
            );
        }
        if m.supply.empty() && m.has("pump") && !m.has("class_a_pump") {
            a.test(
                "r-efficiency",
                "7.6",
                "Pumpen und Geltungsbereich je Gerät prüfen",
                "Verificare pompe e ambito per apparecchio",
                val(m.value("pump_eei")),
                Outcome::Review,
            );
        }
    }
    if nature {
        a.ref_id = "1367";
        a.test(
            "nature-scope",
            "1.2",
            "Nature für Neubau",
            "Nature per nuove costruzioni",
            r.string("dlh_action"),
            if m.has("rebuild") {
                Exception
            } else {
                passed(new)
            },
        );
        a.check_rating("nature-class", "1.2", &rating, "A");
        let nature_share = share
            .zip(r.num("primary"))
            .map(|(v, p)| v + 100. * m.value("waste_heat").unwrap_or(0.) / p)
            .filter(|v| *v <= 100.000001);
        if networks::nature(&mut a) {
            a.doc(
                "nature-network",
                "1.2",
                "Vollständige Versorgung durch effiziente Fernwärme",
                "Copertura totale da teleriscaldamento efficiente",
            );
        } else {
            a.limit(
                "nature-coverage",
                "1.2",
                "Deckung einschließlich Abwärme",
                "Copertura con calore di scarto",
                nature_share,
                "≥",
                60.,
                "%",
            );
        }
        a.solar(credit.nature, built, 60., 900., true, nature_share);
        a.test(
            "quantities",
            "2.3–2.5",
            "Mengen und Indikatoren der Gebäudehülle",
            "Quantità e indicatori dell’involucro",
            material_count,
            material_state,
        );
        if grouped > 0 {
            a.test(
                "cycles",
                "2.4",
                "Lebensdauer von Glas, Rahmen und Randverbund prüfen",
                "Verificare durabilità di vetro, telaio e distanziatore",
                grouped.to_string(),
                Outcome::Review,
            );
        }
        products::audit(&mut a, t, calc, plan, settings);
        let complete = m.has("eco_verified")
            && quantified
            && !plan
                .issues
                .iter()
                .any(|e| e == "missing-epd" || e == "orphan-epd")
            && r.num("penrt").is_some_and(|x| x > 0.)
            && r.num("gwp").is_some()
            && r.num("ap").is_some();
        let status = r.string("nature_state");
        let (icc, state) = nature_icc(r.num("icc"), r.num("nature_lifecycle"), complete, &status);
        a.test(
            "program",
            "2.1–2.4",
            "Materialbewertung der Vorlage",
            "Valutazione materiali del modello",
            status,
            state,
        );
        a.limit(
            "icc",
            "2.1–2.4",
            "Endwert über den Lebenszyklus",
            "ICC finale sul ciclo di vita",
            icc,
            "≤",
            250.,
            "P",
        );
        a.limit(
            "bonus",
            "2.6",
            "Bonuspunkte",
            "Punti bonus",
            r.num("nature_bonus").map(f64::abs).filter(|_| complete),
            "≤",
            100.,
            "P",
        );
        a.doc(
            "materials",
            "2.3–7",
            "Materialnachweise, EPD und Ausschlüsse",
            "Materiali, EPD ed esclusioni",
        );
        water::audit(&mut a);
        let dwelling = residence || usage == 6;
        let fans = ventilation::audit(&mut a, dwelling, &get);
        air::audit(&mut a, dwelling, units, fans);
        if dwelling {
            flow::audit(&mut a, c, &get);
        }
        radon::audit(&mut a, p, c);
        if m.light_rooms.is_empty() {
            let df = m.value("daylight");
            let daylight = if residence {
                let ratio = if m.has("open_living") { 100. / 7. } else { 20. };
                let area = m.value("glazing_net");
                let vertical = m.value("glazing_vertical");
                if df.is_some_and(|x| x >= 2.)
                    || area.is_some_and(|v| v >= ratio)
                    || vertical.is_some_and(|x| x >= 70.)
                {
                    Met
                } else if df.is_some() && area.is_some() && vertical.is_some() {
                    Failed
                } else {
                    Missing
                }
            } else if m.has("en17037") {
                Outcome::Review
            } else {
                observed(df.map(|x| x >= 2.))
            };
            a.test(
                "light",
                "6.1",
                "Tageslicht im maßgebenden Raum",
                "Luce naturale nel locale di riferimento",
                format!(
                    "FLDm {} %   /   {} %   /   {} %",
                    val(df),
                    val(m.value("glazing_net")),
                    val(m.value("glazing_vertical"))
                ),
                daylight,
            );
        } else {
            daylight::audit(&mut a, p, c, usage, &plan.voids, &settings.dormers);
        }
        a.doc(
            "light-report",
            "6.1",
            "Raumbezogene Nachweise",
            "Verifiche per locale",
        );
        sound::audit(&mut a, c, usage);
    }
    if !nature && !m.products.empty() {
        a.ref_id = "1367";
        products::audit(&mut a, t, calc, plan, settings);
    }
    if !nature && !m.sound.empty() {
        a.ref_id = "1367";
        sound::audit(&mut a, c, usage);
    }
    if !nature && !m.light_rooms.is_empty() {
        a.ref_id = "1367";
        daylight::audit(&mut a, p, c, usage, &plan.voids, &settings.dormers);
        a.doc(
            "light-report",
            "6.1",
            "Raumbezogene Nachweise",
            "Verifiche per locale",
        );
    }
    a.report
}
pub fn export(dir: &Path, audit: &Audit, r: &Review, l: Lang) -> Result<()> {
    timber::wood::write(dir, r, l)?;
    daylight::export(dir, r, l)?;
    flow::export(dir, r, l)?;
    sound::export(dir, audit, r, l)?;
    pressure::write(dir, audit, r, l)?;
    sun::write(dir, audit, r, l)?;
    opaque::write(dir, audit, r, l)?;
    cladding::export(dir, r.cladding.as_ref(), l)?;
    dimensions::export(dir, r.dimensions.as_ref(), l)?;
    seals::write(dir, audit, r, l)?;
    joint::write(dir, audit, r, l)?;
    ground::write(dir, &r.ground, l)?;
    transfer::write(dir, &r.transfers, l)?;
    adjacent::write(dir, r, l)?;
    shaft::write(dir, r, l)?;
    dormer::write(dir, r.dormers.as_ref(), l)?;
    stock::write(dir, &r.stock, l)?;
    district::write(dir, r.district.as_ref(), l)?;
    moisture::write(dir, &audit.moisture, r.moisture.as_ref(), l)?;
    generator::write(dir, &audit.generators, r.generators.as_ref(), l)?;
    supply::write(dir, &audit.supply, r.supply.as_ref(), l)?;
    mechanical::write(dir, &audit.mechanical, r.mechanical.as_ref(), l)?;
    automation::write(dir, r.automation.as_ref(), l)?;
    mobility::write(dir, &audit.mobility, r.mobility.as_ref(), l)?;
    renewables::write(dir, &audit.renewables, r.renewables.as_ref(), l)?;
    solar::write(dir, r.solar.as_ref(), l)?;
    economics::write(dir, r.economics.as_ref(), l)?;
    materials::write(dir, r.materials.as_ref(), r.products.as_ref(), l)?;
    products::write(dir, &audit.products, r.products.as_ref(), l)?;
    water::write(dir, r.water.as_ref(), l)?;
    parcel::write(dir, r.water.as_ref(), l)?;
    production::write(dir, r.production.as_ref(), l)?;
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Regelpruefung.csv"))?;
    list.write_record([
        "ID",
        l.t("Prüfung", "Verifica"),
        l.t("Wert", "Valore"),
        "Status",
        l.t("Abschnitt", "Sezione"),
        l.t("Quelle", "Fonte"),
    ])?;
    for check in &r.checks {
        let url = source_url(&check.source).context("Regelquelle / Fonte")?;
        list.write_record([
            check.id.as_str(),
            check.label(l),
            &check.value,
            check.outcome.label(l),
            &check.section,
            url,
        ])?;
    }
    list.flush()?;
    fs::write(
        dir.join("Pruefdaten.json"),
        serde_json::to_vec_pretty(audit)?,
    )?;
    let mut evidence = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Belege.csv"))?;
    evidence.write_record(["ID", l.t("Datei", "File"), "SHA256", "Status"])?;
    for (id, items) in &audit.evidence {
        for record in items {
            let state = if record.scope != application::scope(id, &r.scope, &r.application_scope) {
                l.t("Stand geändert", "Revisione diversa")
            } else if record.file().is_err() {
                l.t("Datei fehlt oder geändert", "File mancante o modificato")
            } else {
                l.t(
                    "Datei geprüft, Inhalt offen",
                    "File verificato, contenuto da verificare",
                )
            };
            let mut label = record.name.clone();
            if label.trim_start().starts_with(['=', '+', '-', '@']) {
                label.insert(0, '\'');
            }
            evidence.write_record([id.as_str(), &label, &record.sha256, state])?;
        }
    }
    evidence.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icc_uses_final_verified_result() {
        use Outcome::*;
        assert_eq!(
            nature_icc(Some(250.), Some(250.), true, "Soddisfatto"),
            (Some(250.), Met)
        );
        assert_eq!(
            nature_icc(Some(251.), Some(251.), true, "Nicht erfüllt"),
            (Some(251.), Failed)
        );
        assert_eq!(
            nature_icc(Some(251.), Some(220.), true, "Soddisfatto"),
            (None, Review)
        );
        assert_eq!(
            nature_icc(Some(190.), Some(190.), false, "Soddisfatto"),
            (None, Missing)
        );
        assert_eq!(
            nature_icc(None, Some(200.), true, "Soddisfatto"),
            (None, Missing)
        );
        assert_eq!(
            nature_icc(Some(165.), Some(165.), true, "Non soddisfatto").1,
            Review
        );
    }
    #[test]
    fn boundaries() {
        assert_eq!(
            [1, 5, 6, 10, 11, 15, 16, 22, 23].map(n50_sampling),
            [1, 1, 2, 2, 3, 3, 4, 4, 5]
        );
        assert_eq!(improvement(110., 55.), 50.);
        assert_eq!(rank("A0"), Some(1));
        assert_eq!(rank("Gold"), Some(0));
        assert_eq!(rank("–"), None);
        let mut a = Audit::default();
        a.measures.insert("apartments".into(), 2.5);
        assert!(a.validate().is_err());
        a.measures.insert("apartments".into(), 2.);
        assert!(a.validate().is_ok());
        let mut calc = Assess {
            cfg: &a,
            report: Default::default(),
            ref_id: "1367",
        };
        for (kw, area) in [(19., 400.), (19.01, 400.), (6., 100.), (5.99, 100.)] {
            calc.solar(Some(kw), Some(area), 60., 900., true, Some(0.));
        }
        use Outcome::*;
        assert_eq!(
            calc.report
                .checks
                .iter()
                .map(|x| x.outcome)
                .collect::<Vec<_>>(),
            [Failed, Met, Met, Failed]
        );
    }
    #[test]
    fn filenames() {
        let mut rec = Record {
            name: "../Name.pdf".into(),
            photo: None,
            scope: "0".repeat(64),
            sha256: "f".repeat(64),
            bytes: 6,
        };
        assert!(rec.path().is_err());
        rec.name = "Bescheid.pdf".into();
        assert!(rec.path().is_ok());
        rec.name = "test.exe".into();
        assert!(rec.path().is_err());
    }
}
