//! Optional Nature ventilation helper for dwellings and guest rooms.
//! Retain model, design, test point, worksheet reference, and limits
//! separately. A device linked to several dwellings must not be copied.
use super::*;
use static137::{
    AIR,
    review::{
        self,
        air::Route,
        mechanical::{Kind, Point, Unit},
    },
    services,
};
use std::collections::BTreeSet;

mod files;
mod lookup;
use lookup::Lookup;
pub(crate) use lookup::register;

#[derive(Default, Serialize)]
pub(crate) struct Ventilation {
    pub units: Vec<Dwelling>,
    pub other_units: usize,
    pub missing_rooms: Vec<usize>,
    pub warnings: Vec<String>,
    pub supplied: bool,
    pub notice: Option<&'static str>,
}

#[derive(Serialize)]
pub(crate) struct Dwelling {
    pub id: u32,
    pub name: String,
    pub row: usize,
    pub zones: Vec<usize>,
    pub area_m2: f64,
    pub volume_m3: f64,
    pub height_m: Option<f64>,
    pub required_m3h: f64,
    pub design_m3h: Option<f64>,
    pub reference_m3h: Option<f64>,
    pub devices: Vec<Device>,
}

#[derive(Serialize)]
pub(crate) struct Device {
    pub number: u8,
    pub row: usize,
    pub quantity: Option<u32>,
    pub allocation_m3h: f64,
    pub design_m3h: Option<f64>,
    pub point: Option<String>,
    pub file: Option<String>,
    pub title: String,
    pub lookup_row: Option<u32>,
    pub kind: Kind,
    pub factor: f64,
    pub maximum: Option<f64>,
    pub reference: Option<f64>,
    pub effective: Option<f64>,
    pub listed: Option<f64>,
    pub table: Option<f64>,
    pub key: Option<String>,
    pub ratio: Option<f64>,
    pub warnings: Vec<String>,
}

fn input(cfg: &Settings, column: char, r: u32) -> Option<f64> {
    match cfg.fields.get(&format!("{AIR}!{column}{r}")) {
        Some(x) => x.number(),
        None if cfg.example && column == 'D' && r == 12 => Some(1.),
        None if cfg.example && column == 'G' && r == 13 => Some(140.),
        _ => None,
    }
}

impl Device {
    fn new(cfg: &Settings, n: u8, r: usize, allocation: f64) -> Self {
        let device = cfg.audit.mechanical.devices.get(&n);
        let point = device.and_then(Unit::selected);
        let index = n.saturating_sub(1) as usize;
        let start = services::VENT_ROWS.get(index).copied().filter(|_| n > 0);
        let quantity = start
            .and_then(|s| input(cfg, 'D', s))
            .filter(|n| n.fract() == 0. && (1.0..=100.0).contains(n))
            .map(|n| n as u32);
        let kind = device.map(Unit::kind).unwrap_or_default();
        let factor = if cfg.audit.alternating(index) {
            0.5
        } else {
            1.
        };
        let design = device
            .filter(|_| kind != Kind::Unknown)
            .and_then(|u| u.gross_flow)
            .map(|q| q * factor)
            .or_else(|| start.and_then(|s| input(cfg, 'G', s + 1)));
        let maximum = start
            .and_then(|_| cfg.audit.capacity(index, true))
            .filter(|x| *x > 0.);
        let reference = start
            .and_then(|_| cfg.audit.capacity(index, false))
            .filter(|x| *x > 0.);
        let effective = reference
            .zip(quantity)
            .map(|(q, k)| q * f64::from(k) * factor);
        Self {
            number: n,
            row: r,
            quantity,
            allocation_m3h: allocation,
            design_m3h: design,
            point: point.map(Point::location),
            file: point.map(|p| p.sha256.clone()),
            title: device.map(Unit::title).unwrap_or_default(),
            lookup_row: None,
            kind,
            factor,
            maximum,
            reference,
            effective,
            listed: None,
            table: None,
            key: None,
            ratio: reference.zip(maximum).map(|(q, m)| 100. * q / m),
            warnings: vec![],
        }
    }

    fn verify(
        &mut self,
        cfg: &Settings,
        table: Option<&Lookup>,
        sources: &mut review::mechanical::catalogue::Sources,
        l: Lang,
    ) {
        let Some(p) = cfg
            .audit
            .mechanical
            .devices
            .get(&self.number)
            .and_then(Unit::selected)
        else {
            self.warnings.push(
                l.t(
                    "Einen geprüften Betriebspunkt aus der Geräteliste wählen.",
                    "Selezionare un punto di prova verificato dall’elenco delle unità.",
                )
                .into(),
            );
            return;
        };
        if sources.check(p) != review::Outcome::Met {
            self.warnings.push(l.t(
                "Prüfpunkt und gespeicherte Geräteliste stimmen nicht überein oder die Quelle fehlt.",
                "Punto di prova diverso dalla lista archiviata o fonte mancante.").into());
            return;
        }
        let Some(t) = table else {
            return;
        };
        let row = match t.find(p, l) {
            Ok(row) => row,
            Err(e) => {
                self.warnings.push(e.to_string());
                return;
            }
        };
        self.lookup_row = Some(row.number);
        self.listed = row.listed;
        self.table = row.reference;
        if let Err(e) = row.compatible(p, l) {
            self.warnings.push(e.to_string());
            return;
        }
        if row.key.contains(['\n', '\r', '\t', '\0']) || csv_text(&row.key) != row.key {
            self.warnings.push(l.t(
                "Modellbezeichnung im Dropdown direkt auswählen. Sie lässt sich nicht verlustfrei als einzeiliges Feld einfügen.",
                "Selezionare la voce direttamente nell’elenco. Il testo non si può incollare in un’unica riga.").into());
            return;
        }
        self.key = Some(row.key.clone());
    }
}

impl Ventilation {
    pub fn ready(&self) -> bool {
        !self.units.is_empty()
            && self.supplied
            && self.warnings.is_empty()
            && self.units.iter().all(|u| {
                !u.devices.is_empty()
                    && u.devices
                        .iter()
                        .all(|d| d.key.is_some() && d.warnings.is_empty())
            })
    }

    pub(super) fn take(c: &Case, cfg: &Settings, l: Lang) -> Option<Self> {
        let audit = &cfg.audit;
        let has = audit
            .indoor
            .units
            .iter()
            .any(|u| u.route == Route::Mechanical);
        if !has && !nature_input(cfg) {
            return None;
        }
        let mut r = Self::default();
        r.other_units = audit
            .indoor
            .units
            .iter()
            .filter(|u| u.route != Route::Mechanical)
            .count();
        let usage = super::illumination::usage(cfg);
        if !matches!(usage, Some(2..=4 | 6)) {
            if !has {
                return None;
            }
            r.warnings.push(
                l.t(
                    "Das Hilfsblatt mit 0,4 1/h ist nur für Wohnen und Gästeräume geeignet.",
                    "La scheda con 0,4 vol/h è applicabile solo ad alloggi e camere per ospiti.",
                )
                .into(),
            );
        }
        if !has {
            if r.other_units > 0 {
                return None;
            }
            r.notice=Some(l.t(
                "Unter Raumluft die Einheiten und den Nachweisweg wählen. Eine Gerätezeile allein ordnet keinen Raum zu.",
                "Definire le unità e la modalità di verifica in Aria interna. La sola riga impianto non assegna i locali."));
            return Some(r);
        }
        if matches!(usage, Some(4 | 6)) {
            r.notice=Some(l.t("Nur Wohnungen oder Gästezimmer aufnehmen. Arbeitsbereiche separat mit mindestens 1,5 1/h prüfen.","Includere solo alloggi o camere per ospiti. Verificare a parte le zone di lavoro con almeno 1,5 vol/h."));
        }
        let table = match Lookup::read(l) {
            Ok(t) => {
                r.supplied = true;
                Some(t)
            }
            Err(e) => {
                r.warnings.push(e.to_string());
                None
            }
        };
        let mut sources = review::mechanical::catalogue::Sources::default();
        let homes = audit
            .value("apartments")
            .or_else(|| (usage == Some(2)).then_some(1.));
        if matches!(usage, Some(2 | 3))
            && (homes != Some(audit.indoor.units.len() as f64)
                || usage == Some(2) && homes != Some(1.))
        {
            r.warnings.push(
                l.t(
                    "Anzahl der Wohnungen mit den erfassten Einheiten abgleichen.",
                    "Verificare il numero di alloggi e le unità presenti.",
                )
                .into(),
            );
        }
        let mut known = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut ids = BTreeSet::new();
        let mut next = 2;
        for u in &audit.indoor.units {
            let tag = format!("U{}", u.id);
            let unique = u.zones.iter().fold(true, |ok, id| known.insert(id) && ok);
            if !ids.insert(u.id) || !unique {
                r.warnings.push(format!(
                    "{tag} · {}",
                    l.t(
                        "Doppelte Einheiten- oder Raumzuordnung.",
                        "Assegnazione duplicata di unità o locale."
                    )
                ));
            }
            if u.route != Route::Mechanical {
                if u.route == Route::Open || u.zones.is_empty() || !u.supply.is_empty() {
                    r.warnings.push(format!("{tag} · {}",l.t(
                    "Nachweisweg, Räume oder Luftmengen der weiteren Einheit sind noch offen.",
                    "Verificare modalità, locali e portate dell’altra unità.")));
                }
                continue;
            }
            let f = review::flow::unit_flow(c, u);
            let height = (f.valid && f.area_m2 > 0. && f.area_m2.is_finite())
                .then(|| f.volume_m3 / f.area_m2)
                .filter(|v| v.is_finite() && *v > 0.);
            if height.is_none() || !(1..=100).contains(&u.id) || f.devices.is_empty() {
                r.warnings.push(format!(
                    "{tag} · {}",
                    l.t(
                        "Einheit 1–100, beheizte Räume und Gerätezuordnung prüfen.",
                        "Verificare unità 1–100, locali riscaldati e abbinamento con la VMC."
                    )
                ));
            }
            let mut devices = vec![];
            for (&number, &allocation) in &f.devices {
                let mut d = Device::new(cfg, number, next + devices.len(), allocation);
                if !seen.insert(number) {
                    d.warnings.push(l.t(
                        "Diese Gerätezeile versorgt mehrere Einheiten. Die Stückzahl darf nicht mehrfach eingehen.",
                        "La riga serve più unità. Il numero di apparecchi non può essere conteggiato più volte.").into());
                }
                if d.quantity.is_none() {
                    d.warnings.push(
                        l.t(
                            "Stückzahl von 1 bis 100 angeben.",
                            "Indicare da 1 a 100 apparecchi.",
                        )
                        .into(),
                    );
                }
                if d.design_m3h.is_none_or(|x| {
                    !x.is_finite()
                        || !allocation.is_finite()
                        || (x - allocation).abs() > 1e-7
                        || x <= 0.
                        || allocation <= 0.
                }) {
                    d.warnings.push(
                        l.t(
                            "Zugeordnete und geplante Luftmenge abgleichen.",
                            "Verificare portata assegnata e di progetto.",
                        )
                        .into(),
                    );
                }
                d.verify(cfg, table.as_ref(), &mut sources, l);
                devices.push(d);
            }
            let reference_m3h = (!devices.is_empty())
                .then(|| devices.iter().map(|d| d.effective).sum::<Option<f64>>())
                .flatten();
            let current = next;
            next += devices.len().max(1);
            r.units.push(Dwelling {
                id: u.id,
                name: u.name.clone(),
                row: current,
                zones: f.zones,
                area_m2: f.area_m2,
                volume_m3: f.volume_m3,
                height_m: height,
                required_m3h: f.demand_m3h,
                design_m3h: f.design_m3h,
                reference_m3h,
                devices,
            });
        }
        if audit.mechanical.devices.keys().any(|id| !seen.contains(id))
            || services::VENT_ROWS.iter().enumerate().any(|(i, &r)| {
                !seen.contains(&((i + 1) as u8))
                    && (input(cfg, 'D', r).is_some_and(|v| v > 0.)
                        || input(cfg, 'G', r + 1).is_some_and(|v| v > 0.))
            })
        {
            r.warnings.push(
                l.t(
                    "Mindestens eine Gerätezeile ist keiner Einheit zugeordnet.",
                    "Almeno una riga di apparecchi non è abbinata ad alcuna unità.",
                )
                .into(),
            );
        }
        if next > 90 {
            r.warnings.push(
                l.t(
                    "Das Blatt enthält höchstens 88 Gerätezeilen.",
                    "Il foglio contiene al massimo 88 righe per le unità.",
                )
                .into(),
            );
        }
        r.missing_rooms = c
            .model
            .zones
            .iter()
            .enumerate()
            .filter(|(i, z)| review::daylight::heated(c, *i) && !known.contains(&z.id))
            .map(|(i, _)| i + 1)
            .collect();
        if !r.missing_rooms.is_empty() {
            r.warnings.push(
                l.t(
                    "Nicht zugeordnete beheizte Räume vor dem Übertragen abgrenzen.",
                    "Verificare i locali riscaldati non assegnati prima del trasferimento.",
                )
                .into(),
            );
        }
        Some(r)
    }
}
