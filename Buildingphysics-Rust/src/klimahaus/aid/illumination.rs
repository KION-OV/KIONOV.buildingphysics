//! Nature §6.1, residential ratio. The optional helper is a separate
//! calculation. A missing pane or unit must never improve its result.
use super::*;
use static137::review::daylight::{self, Use};
use std::collections::{BTreeMap, BTreeSet};

mod files;

#[derive(Serialize, Default)]
pub(crate) struct Daylight {
    pub use_code: Option<u8>,
    pub apartments: Option<u32>,
    pub single_from_use: bool,
    pub rooms: Vec<Room>,
    pub skipped: usize,
    pub manual_from_row: Option<usize>,
    pub alternate_numbers: BTreeMap<String, u32>,
    pub warnings: Vec<String>,
}
#[derive(Serialize)]
pub(crate) struct Room {
    pub unit: Option<u32>,
    pub index: usize,
    pub id: String,
    pub name: String,
    pub row: usize,
    pub role: Use,
    pub key: &'static str,
    pub area_m2: f64,
    pub required_m2: f64,
    pub glass_m2: Option<f64>,
    pub panes: Vec<Pane>,
}

#[derive(Serialize)]
pub(crate) struct Pane {
    pub aperture: String,
    pub row: usize,
    pub number: Option<u32>,
    pub width_m: Option<f64>,
    pub height_m: Option<f64>,
    pub leaves: Option<u16>,
    pub frame_cm: Option<f64>,
    pub declared_m2: Option<f64>,
    pub source: String,
    pub applied_m2: Option<f64>,
}

pub(super) fn usage(cfg: &Settings) -> Option<u8> {
    let v = match cfg.fields.get(&format!("{}!I6", static137::OBJECT)) {
        Some(v) => v.number()?,
        None if cfg.example => 2.,
        None => return None,
    };
    (v.fract() == 0. && (1.0..=16.).contains(&v)).then_some(v as u8)
}

pub(super) fn option(usage: Use, l: Lang) -> Option<&'static str> {
    // Exact validation keys, including the two spelling quirks of the German sheet.
    match usage {
        Use::Kitchen => Some(l.t(
            "offener Wohnbereicher (Wohnküche; zum Wohnen und Kochen genützt)",
            "Ambiente a destinazione mista soggiorno e cucina",
        )),
        Use::Living => Some(l.t(
            "Hauptaufenthalts- raum der Wohneinheit (Wohnzimmer)",
            "Ambiente principale dell’unità abitativa (soggiorno)",
        )),
        _ => None,
    }
}

impl Pane {
    fn dimensions(&self) -> Option<f64> {
        let (width, height) = self.width_m.zip(self.height_m)?;
        if width <= 0. || height <= 0. || !width.is_finite() || !height.is_finite() {
            return None;
        }
        if let Some(area) = self.declared_m2 {
            return (!self.source.trim().is_empty()
                && area.is_finite()
                && area > 0.
                && area <= width * height + 1e-8)
                .then_some(area);
        }
        daylight::clear_area(width, height, self.frame_cm? * 10., self.leaves?)
    }

    fn problem(&self, l: Lang) -> Option<&'static str> {
        if self.number.is_none() {
            return Some(l.t(
                "Keine freie Fensternummer von 1 bis 500.",
                "Numero finestra da 1 a 500 non disponibile.",
            ));
        }
        if self
            .leaves
            .is_none_or(|n| n == 0 || l == Lang::It && n > if self.row <= 7 { 20 } else { 10 })
        {
            return Some(l.t(
                "Flügelzahl fehlt oder liegt außerhalb der Liste.",
                "Numero di ante assente o fuori elenco.",
            ));
        }
        if self
            .frame_cm
            .is_some_and(|cm| cm.fract() != 0. || !(1.0..=100.).contains(&cm))
        {
            return Some(l.t(
                "Die Rahmenbreite steht nicht in der Liste mit ganzen Zentimetern.",
                "Larghezza del telaio fuori elenco in centimetri interi.",
            ));
        }
        if self.declared_m2.is_none() && self.frame_cm.is_none() {
            return Some(l.t(
                "Rahmenbreite oder Glasfläche laut DoP fehlt.",
                "Manca la larghezza del telaio o la superficie vetrata da DoP.",
            ));
        }
        let same = self
            .dimensions()
            .zip(self.applied_m2)
            .is_some_and(|(a, b)| (a - b).abs() < 1e-8);
        if !same {
            return Some(l.t("Glasfläche prüfen. Bei geteilten Fenstern den belegten Anteil dieses Raums angeben.","Verificare il vetro. Per le finestre condivise indicare la quota documentata del locale."));
        }
        None
    }
}

fn reserve(id: Option<u32>, used: &mut BTreeSet<u32>, l: Lang) -> Option<u32> {
    // B251 of the Italian dropdown contains a second 200 in place of 250.
    // Avoid that gap also when numbering additional dormer windows.
    if l == Lang::It {
        used.insert(250);
    }
    if let Some(v) = id.filter(|n| (1..=500).contains(n) && !(l == Lang::It && *n == 250)) {
        return Some(v);
    }
    (1..=500).find(|n| used.insert(*n))
}

impl Daylight {
    pub fn ready(&self) -> bool {
        !self.rooms.is_empty() && self.warnings.is_empty()
    }

    fn check_units(&mut self, cfg: &Settings, l: Lang) {
        let mut groups = BTreeMap::<u32, usize>::new();
        for r in &self.rooms {
            if let Some(unit) = r.unit {
                *groups.entry(unit).or_default() += 1;
            }
        }
        if self.rooms.is_empty() {
            if matches!(self.use_code, Some(2..=4)) {
                self.warnings.push(l.t(
                "Unter Tageslicht einen Hauptwohnraum je Wohnung wählen.",
                "Scegliere il soggiorno principale di ogni alloggio nella scheda Luce naturale.").into());
            }
            return;
        }
        if !matches!(self.use_code, Some(2..=4)) {
            self.warnings.push(
                l.t(
                    "Die Nutzung I6 passt nicht zur Flächenprüfung für Wohnungen.",
                    "La destinazione I6 non consente la verifica per superficie degli alloggi.",
                )
                .into(),
            );
        }
        if self.apartments != Some(groups.len() as u32)
            || self.use_code == Some(2) && self.apartments != Some(1)
        {
            self.warnings.push(l.t(
            "Anzahl der Wohnungen, Nutzung I6 und Zuordnung der Haupträume abgleichen.",
            "Verificare il numero di alloggi, la destinazione I6 e gli abbinamenti dei soggiorni.").into());
        }
        if groups.values().any(|count| *count != 1) {
            self.warnings.push(
                l.t(
                    "Je Wohnung nur einen Hauptwohnraum ansetzen.",
                    "Indicare un solo soggiorno principale per alloggio.",
                )
                .into(),
            );
        }
        if self.use_code == Some(3)
            && cfg
                .audit
                .indoor
                .units
                .iter()
                .any(|u| !groups.contains_key(&u.id))
        {
            self.warnings.push(
                l.t(
                    "Einheit ohne zugeordneten Hauptwohnraum.",
                    "Unità senza soggiorno assegnato.",
                )
                .into(),
            );
        }
        if self.rooms.len() > 60 {
            self.warnings.push(
                l.t(
                    "Mehr als 60 Räume. Die Vorlage reicht für diese Zusammenstellung nicht aus.",
                    "Oltre 60 locali. La scheda non contiene righe sufficienti.",
                )
                .into(),
            );
        } else if l == Lang::De && self.rooms.len() > 51 {
            self.manual_from_row = Some(308);
        }
    }

    pub(super) fn take(c: &Case, cfg: &Settings, l: Lang) -> Option<Self> {
        let audit = &cfg.audit;
        if !nature_input(cfg) && audit.light_rooms.is_empty() {
            return None;
        }
        let use_code = usage(cfg);
        let apartments = audit
            .value("apartments")
            .map(|x| {
                if x.fract() == 0. && x > 0. {
                    x as u32
                } else {
                    0
                }
            })
            .or_else(|| (use_code == Some(2)).then_some(1));
        let single = use_code == Some(2) && apartments == Some(1) && audit.indoor.units.is_empty();
        let mut out = Self {
            use_code,
            apartments,
            single_from_use: single,
            ..Default::default()
        };
        let mut used = c
            .model
            .faces
            .iter()
            .flat_map(|f| f.openings.iter().map(|o| o.id))
            .collect::<BTreeSet<_>>();
        let mut assigned = BTreeMap::<String, u32>::new();
        let mut matched = BTreeSet::<String>::new();
        for (i, z) in c.model.zones.iter().enumerate() {
            let Some(choice) = audit
                .light_rooms
                .get(&z.id)
                .filter(|_| daylight::heated(c, i))
            else {
                continue;
            };
            if !matched.insert(z.id.clone()) {
                out.warnings.push(
                    l.t("Raum-ID ist mehrfach vorhanden.", "ID locale ripetuto.")
                        .into(),
                );
                continue;
            }
            let Some(key) = option(choice.usage, l) else {
                out.skipped += 1;
                continue;
            };
            let space = daylight::with_dormers(c, i, choice, &cfg.dormers);
            let mut u = audit
                .indoor
                .units
                .iter()
                .filter(|u| u.zones.contains(&z.id));
            let unit = if single {
                Some(1)
            } else {
                u.next()
                    .filter(|u| (1..=100).contains(&u.id))
                    .map(|u| u.id)
                    .filter(|_| u.next().is_none())
            };
            let row = 2 + 6 * out.rooms.len();
            let mut panes: Vec<Pane> = vec![];
            for w in &space.windows {
                let aperture = format!("F-{}", w.window);
                let number = assigned
                    .get(&aperture)
                    .copied()
                    .or_else(|| reserve(Some(w.window), &mut used, l));
                if let Some(n) = number {
                    assigned.insert(aperture.clone(), n);
                    if w.window != n {
                        out.alternate_numbers.insert(aperture.clone(), n);
                    }
                }
                panes.push(Pane {
                    aperture,
                    row: row + panes.len(),
                    number,
                    width_m: Some(w.width_m),
                    height_m: Some(w.height_m),
                    leaves: Some(w.leaves),
                    frame_cm: w.frame_mm.map(|mm| mm / 10.).filter(|v| {
                        w.declared_m2.is_none() || ((1.0..=100.0).contains(v) && v.fract() == 0.)
                    }),
                    declared_m2: w.declared_m2,
                    source: w.source.clone(),
                    applied_m2: w.applied_m2,
                });
            }
            for g in &space.dormers {
                panes.push(Pane {
                    aperture: g.id.clone(),
                    row: row + panes.len(),
                    number: reserve(None, &mut used, l),
                    width_m: g.window.width,
                    height_m: g.window.height,
                    leaves: g.leaves(),
                    frame_cm: None,
                    declared_m2: g.window.declaration.as_ref().and_then(|d| d.glass_m2),
                    source: g.source().to_string(),
                    applied_m2: g.applied_m2,
                });
            }
            let mut warn = |msg: &str| out.warnings.push(format!("R{} · {msg}", i + 1));
            if unit.is_none() {
                warn(l.t(
                    "Unter Raumluft genau eine Wohnung mit Nummer 1 bis 100 zuordnen.",
                    "Assegnare una sola unità da 1 a 100 nella scheda Aria interna.",
                ));
            }
            if !(1..=6).contains(&panes.len()) {
                warn(l.t(
                    "Das Blatt sieht je Raum ein bis sechs Fenster vor.",
                    "La scheda prevede da una a sei finestre per locale.",
                ));
            }
            if space.glass_m2.is_none() || space.net_m2 <= 0. || !space.net_m2.is_finite() {
                warn(l.t(
                    "Nettofläche und sämtliche Glasflächen prüfen.",
                    "Verificare la superficie netta e tutte le superfici vetrate.",
                ));
            }
            for pane in &panes {
                if let Some(msg) = pane.problem(l) {
                    warn(&format!("{} · {msg}", pane.aperture));
                }
            }
            out.rooms.push(Room {
                unit,
                index: i + 1,
                id: z.id.clone(),
                name: space.room,
                row,
                role: choice.usage,
                key,
                area_m2: space.net_m2,
                required_m2: space.net_m2 / if choice.usage == Use::Kitchen { 7. } else { 5. },
                glass_m2: space.glass_m2,
                panes,
            });
        }
        if matched.len() != audit.light_rooms.len() {
            out.warnings.push(
                l.t(
                    "Mindestens ein gewählter Raum fehlt in der beheizten Hülle.",
                    "Almeno un locale selezionato non risulta nell’involucro riscaldato.",
                )
                .into(),
            );
        }
        if !out.rooms.is_empty()
            && c.model.zones.iter().any(|z| {
                audit
                    .indoor
                    .units
                    .iter()
                    .filter(|u| u.zones.contains(&z.id))
                    .nth(1)
                    .is_some()
            })
        {
            out.warnings.push(
                l.t(
                    "Ein Raum gehört zu mehreren Einheiten.",
                    "Un locale appartiene a più unità.",
                )
                .into(),
            );
        }
        out.check_units(cfg, l);
        if out.rooms.is_empty() && out.warnings.is_empty() && out.skipped == 0 {
            None
        } else {
            Some(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daylight_numbers_respect_the_italian_gap() {
        for lang in [Lang::De, Lang::It] {
            let mut used = (1..=249).collect::<BTreeSet<u32>>();
            used.insert(251);
            if lang == Lang::It {
                assert_eq!(reserve(Some(250), &mut used, lang), Some(252));
                assert_eq!(reserve(None, &mut used, lang), Some(253));
            } else {
                used.insert(250);
                assert_eq!(reserve(Some(250), &mut used, lang), Some(250));
                assert_eq!(reserve(None, &mut used, lang), Some(252));
            }
            used.extend(1..=500);
            assert_eq!(reserve(Some(501), &mut used, lang), None);
        }
    }
}
