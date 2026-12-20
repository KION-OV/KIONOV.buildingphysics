//! Routes from the last calculation to its input editors. The selected
//! element comes from the current run, never from a translated label.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Destination<'a> {
    Assumptions(usize),
    WoodValues,
    WoodModel,
    Moisture,
    Details(usize),
    Pressure,
    Sun(Option<u32>),
    Air,
    Sound,
    Light,
    Generator(&'a str),
    Equipment(usize),
    Distribution(usize, usize),
    Ventilation(u8, usize),
    Automation(usize),
    Mobility(usize),
}

impl<'a> Destination<'a> {
    pub(super) fn find(id: &str, report: &'a review::Review) -> Option<Self> {
        use Destination::*;
        let destination = match id {
            "date" => Assumptions(0),
            "bonus-levels" => Assumptions(4),
            "bonus-model-wood" => WoodModel,
            "bonus-wood" | "bonus-region" => WoodValues,
            "national-date" | "national-scope" => Assumptions(3),
            "moisture" | "moisture-scope" | "r-moisture" => Moisture,
            "joint-temperature" | "joint-failed" => Details(3),
            "joint-heat" | "joint-balance" => Details(5),
            "junctions" | "r-bridges" => Details(2),
            "r-boxes" | "r-box-count" => Details(0),
            "r-door-count" => Details(1),
            "bdt-count" | "blower" | "n50" => Pressure,
            "sun-all" | "sun" | "summer-cooling" | "r-cool" | "sun-products" | "r-solar" => Sun(None),
            "nature-air" => Air,
            "nature-sound" => Sound,
            "mobility-parking" if report.mobility.is_some() => Mobility(2),
            "mobility" if report.mobility.is_some() => Mobility(1),
            "automation-room" if report.automation.is_some() => Automation(2),
            "gen-scope" | "gen-disconnect" if report.generators.is_some() => Equipment(3),
            "services-inventory" if report.supply.is_some() => Equipment(4),
            "services-control-scope"
            | "services-load"
            | "services-daily"
            | "services-weekly"
            | "services-humidity"
                if report.supply.is_some() =>
            {
                Distribution(1, 0)
            }
            _ if id.starts_with("nature-air-") => Air,
            _ if id.starts_with("nature-sound-") => Sound,
            _ if id.starts_with("nature-light-") => Light,
            _ if id.starts_with("sun-f") => {
                let number = id.strip_prefix("sun-f")?.parse().ok()?;
                if !report.sun.as_ref()?.entries.iter().any(|w| w.id == number) {
                    return None;
                }
                Sun(Some(number))
            }
            _ if id.starts_with("gen-") => {
                let unit = report.generators.as_ref()?.units.iter().find(|u| {
                    u.id != "R"
                        && (u.checks.iter().any(|q| q.id == id)
                            || id == format!("gen-{}-report", u.id))
                })?;
                Generator(&unit.id)
            }
            _ if id.starts_with("services-") && report.supply.is_some() => {
                let rest = id.strip_prefix("services-")?;
                let (name, code) = rest.split_once('-')?;
                let index = review::supply::Use::ALL
                    .iter()
                    .position(|v| v.code() == code.split('-').next().unwrap_or_default())?;
                match name {
                    "pipes" => Distribution(2, index),
                    "tank" if index != 1 => Distribution(3, index),
                    _ => return None,
                }
            }
            _ if id.starts_with("nature-vent-") => {
                let rows = &report.mechanical.as_ref()?.rows;
                let unit = rows.iter().find(|r| {
                    let i = usize::from(r.number);
                    i > 0 && kh::services::VENT_ROWS.get(i - 1)
                        .is_some_and(|start| id == format!("nature-vent-{}", start + 1))
                })?;
                Ventilation(unit.number, 2)
            }
            _ if id.starts_with("vmc-") => {
                let unit = report
                    .mechanical
                    .as_ref()?
                    .rows
                    .iter()
                    .find(|row| row.checks.iter().any(|q| q.id == id))?;
                if unit.number == 0 || usize::from(unit.number) > review::ventilation::UNITS {
                    return None;
                }
                let key = id.strip_prefix(&format!("vmc-{}-", unit.number))?;
                let page = match key {
                    "type" | "source" | "kind" | "humidity" | "heat" | "test-flow"
                    | "hr-contradiction" | "special" | "sfp" => 1,
                    "flow" | "hours" | "rooms" | "design" | "rate" => 2,
                    "stage" | "bypass" | "levels" | "noise" | "panel" | "balanced"
                    | "automatic" | "away" => 3,
                    _ => return None,
                };
                Ventilation(unit.number, page)
            }
            _ => return None,
        };
        Some(destination)
    }

    pub(super) fn label(self, l: Lang) -> &'static str {
        use Destination::*;
        match self {
            Assumptions(3) => l.t("Staatliche Einstufung", "Classificazione nazionale"),
            Assumptions(4) => l.t("Geschosse zuordnen", "Classifica i piani"),
            WoodValues => l.t("Holzmenge und Herkunft", "Massa e provenienza del legno"),
            WoodModel => l.t("Holzmengen prüfen", "Verifica quantità di legno"),
            Assumptions(_) => l.t("Antragsdatum", "Data della domanda"),
            Moisture => l.t("Aufbauten prüfen", "Verifica stratigrafie"),
            Details(3) => l.t("Anschlusstemperaturen", "Temperature dei nodi"),
            Details(5) => l.t("Wärmebrückenbilanz", "Bilancio dei ponti termici"),
            Details(1) => l.t("Eingangstüren", "Porte d’ingresso"),
            Details(0) => l.t("Rollladenkästen", "Cassonetti"),
            Details(_) => l.t("Anschlüsse", "Nodi"),
            Pressure => l.t("Messungen öffnen", "Apri misure"),
            Sun(_) => l.t("Sonnenschutz öffnen", "Apri schermature"),
            Air => l.t("Raumluft prüfen", "Verifica aria interna"),
            Sound => l.t("Schallschutz prüfen", "Verifica acustica"),
            Light => l.t("Tageslicht prüfen", "Verifica luce naturale"),
            Generator(_) => l.t("Gerätedaten bearbeiten", "Modifica dati apparecchio"),
            Equipment(3) => l.t("Eingriff bearbeiten", "Modifica intervento"),
            Equipment(_) => l.t("Hilfsgeräte bearbeiten", "Modifica ausiliari"),
            Distribution(1, _) => l.t("Regelung bearbeiten", "Modifica regolazione"),
            Distribution(2, _) => l.t("Leitungen bearbeiten", "Modifica tubazioni"),
            Distribution(_, _) => l.t("Speicher bearbeiten", "Modifica accumuli"),
            Ventilation(_, 1) => l.t("Lüftungsgerät bearbeiten", "Modifica unità VMC"),
            Ventilation(_, 2) => l.t("Luftmenge bearbeiten", "Modifica portata"),
            Ventilation(_, _) => l.t("Ausstattung bearbeiten", "Modifica dotazione"),
            Automation(_) => l.t("Gebäudeautomation öffnen", "Apri automazione edificio"),
            Mobility(2) => l.t("Stellplätze bearbeiten", "Modifica parcheggi"),
            Mobility(_) => l.t("Mobilität öffnen", "Apri mobilità"),
        }
    }
}

impl ReviewEditor {
    pub(super) fn follow(
        &mut self,
        location: Destination<'_>,
        s: &Study,
        cfg: &Settings,
    ) -> Option<usize> {
        use Destination::*;
        self.focus_timber = matches!(location, Assumptions(4) | WoodValues);
        self.wood.active = false;
        let page = match location {
            WoodModel => {
                self.tab = 1;
                self.group = 4;
                self.wood.start();
                10
            }
            WoodValues => {
                self.tab = 2;
                self.group = 4;
                10
            }
            Assumptions(group) => {
                self.tab = 1;
                self.group = group;
                10
            }
            Moisture => {
                self.moisture.page = 0;
                self.tab = 9;
                10
            }
            Details(index) => {
                self.details.page = index;
                self.details.start_at_top = true;
                self.tab = 8;
                10
            }
            Pressure => {
                self.pressure.page = 0;
                self.tab = 6;
                10
            }
            Air => {
                self.tab = 4;
                10
            }
            Sound => {
                self.tab = 5;
                10
            }
            Light => {
                self.tab = 3;
                10
            }
            Sun(number) => {
                if let Some(number) = number {
                    let thermal = kh::adjacent::thermal(s.case(), cfg);
                    let list = review::sun::windows(&thermal, cfg.north(&s.project, s.case()));
                    self.sun.selected = list.iter().position(|w| w.opening.id == number)?;
                }
                self.sun.page = 0;
                self.tab = 7;
                10
            }
            Generator(key) => {
                self.generator.key = key.to_owned();
                self.generator.page = 1;
                19
            }
            Equipment(index) => {
                self.generator.page = index;
                if index == 4 {
                    self.supply.page = 4;
                }
                19
            }
            Distribution(index, service) => {
                self.generator.page = 4;
                self.supply.page = index;
                self.supply.service = service;
                19
            }
            Ventilation(number, index) => {
                self.generator.page = 5;
                self.mechanical.device = number;
                self.mechanical.page = index;
                19
            }
            Automation(index) => {
                self.generator.page = 6;
                self.automation.page = index;
                19
            }
            Mobility(index) => {
                self.mobility.page = index;
                22
            }
        };
        self.return_from = Some(page);
        Some(page)
    }
}
