//! Recorded room schedules and the static model use different assumptions.
//! Reuse the energy solver's definitions and show a bound for conditional
//! ventilation. A monthly water input never switches off a heating zone.
use super::*;
use crate::{engine::energy, model::Usage};

#[derive(Debug, Default)]
struct Day {
    people: [f64; 24],
    internal: [f64; 24],
    extra: [f64; 24],
    area: f64,
    volume: f64,
    base: f64,
    zones: usize,
    seasonal_night: usize,
    seasonal_shade: usize,
}

impl Day {
    fn add(&mut self, u: &Usage, area: f64, volume: f64) {
        self.zones += 1;
        self.seasonal_night += usize::from(u.summer_night_air);
        self.seasonal_shade += usize::from(u.summer_shade);
        self.area += area;
        self.volume += volume;
        self.base += energy::ventilation(volume, u.air_change, u.recovery);
        for h in 0..24 {
            if energy::operating(h as u32, u) {
                self.people[h] += u.occupancy;
                self.internal[h] += energy::internal_gain(u, area);
            } else {
                self.extra[h] += energy::ventilation(volume, u.night_air, u.recovery);
            }
        }
    }

    fn from_case(c: &Case) -> Option<Day> {
        let mut day = Day::default();
        for z in &c.model.zones {
            if !energy::controlled(c, z) {
                continue;
            }
            let u = c.usage_for(z);
            energy::validate_usage(u).ok()?;
            if ![z.area, z.volume].iter().all(|v| v.is_finite() && *v > 0.) {
                return None;
            }
            day.add(u, z.area, z.volume);
        }
        let valid = [
            day.area,
            day.volume,
            day.base,
            day.upper(),
            day.daily(),
            day.gains(),
        ]
        .iter()
        .all(|x| x.is_finite());
        (day.zones > 0 && valid).then_some(day)
    }
    fn peak(&self) -> f64 {
        self.people.iter().copied().fold(0., f64::max)
    }
    fn upper(&self) -> f64 {
        self.base + self.extra.iter().copied().fold(0., f64::max)
    }
    fn daily(&self) -> f64 {
        self.people.iter().sum()
    }
    fn gains(&self) -> f64 {
        self.internal.iter().sum::<f64>() / 1000.
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Period {
    pub start: usize,
    pub end: usize,
    pub people: f64,
    pub gains: f64,
    pub upper: f64,
}
impl Period {
    pub fn clock(&self) -> String {
        format!("{:02}–{:02}", self.start, self.end)
    }
}
impl Day {
    fn periods(&self) -> Vec<Period> {
        let mut out: Vec<Period> = Vec::new();
        for h in 0..24 {
            let people = self.people[h];
            let gains = self.internal[h];
            let upper = self.base + self.extra[h];
            if let Some(p) = out.last_mut()
                && p.people == people
                && p.gains == gains
                && p.upper == upper
            {
                p.end = h + 1;
            } else {
                out.push(Period {
                    start: h,
                    end: h + 1,
                    people,
                    gains,
                    upper,
                });
            }
        }
        out
    }
}

pub struct Assumptions {
    pub use_code: Option<usize>,
    pub people: Option<f64>,
    pub area: Option<f64>,
    pub volume: Option<f64>,
    pub winter: Option<f64>,
    pub summer: Option<f64>,
    static_bridges: Option<f64>,
    hourly_bridges: Option<f64>,
    fallback: usize,
    pub zones: usize,
    pub total: usize,
    pub paused: Vec<usize>,
    local: Option<Day>,
}

impl Assumptions {
    pub fn periods(&self) -> Vec<Period> {
        self.local.as_ref().map(Day::periods).unwrap_or_default()
    }
    pub fn peak(&self) -> Option<f64> {
        self.local.as_ref().map(Day::peak)
    }
    pub fn base(&self) -> Option<f64> {
        self.local.as_ref().map(|d| d.base)
    }
    pub fn has_extra(&self) -> bool {
        self.local
            .as_ref()
            .is_some_and(|d| d.upper() > d.base + 1e-8)
    }
    pub fn people_differ(&self) -> bool {
        self.peak()
            .zip(self.people)
            .is_some_and(|(x, y)| (x - y).abs() > 1e-6)
    }
    pub fn read(c: &Case, r: &ResultSet) -> Self {
        let static_input = |k: &str| {
            r.review
                .production
                .as_ref()?
                .num(OBJECT, k)
                .filter(|x| x.is_finite())
        };
        let local = Day::from_case(c);
        let paused = r
            .usage
            .iter()
            .flat_map(|u| &u.months)
            .filter(|m| m.complete && (m.count == Some(0.) || m.factor == Some(0.)))
            .map(|m| m.month)
            .collect();
        Self {
            use_code: static_input("I6")
                .filter(|x| x.fract() == 0. && (1.0..=16.).contains(x))
                .map(|x| x as usize),
            area: static_input("F10"),
            volume: static_input("F12"),
            people: static_input("F13"),
            winter: r.num("hv_heat"),
            summer: r.num("hv_cool"),
            // J15 is the *effective* value after ground corrections. The
            // hourly solver distributes the project's ψ lengths and χ over
            // all zones. Neither is the unweighted sum in the detail sheet.
            static_bridges: r.bridge_conductance(),
            hourly_bridges: local
                .as_ref()
                .and_then(|_| c.bridge_h().ok())
                .filter(|v| v.is_finite()),
            fallback: r
                .review
                .joints
                .as_ref()
                .and_then(|j| j.balance.as_ref())
                .map_or(0, |b| b.fallback),
            zones: local.as_ref().map_or(0, |x| x.zones),
            total: c.model.zones.len(),
            paused,
            local,
        }
    }
    pub fn bridge_note(&self, l: Lang) -> Option<String> {
        let (x, y) = self.static_bridges.zip(self.hourly_bridges)?;
        if (x - y).abs() < 0.01 {
            return None;
        }
        let (s, h) = (l.num(x, 2), l.num(y, 2));
        let n = self.fallback;
        let mut note = match l {
            Lang::De => format!(
                "Wärmebrücken im Gebäude · Statik {s} W/K nach Korrekturen, Stundenmodell {h} W/K aus ψ und χ."
            ),
            Lang::It => format!(
                "Ponti termici dell’edificio · calcolo statico {s} W/K dopo le correzioni, modello orario {h} W/K da ψ e χ."
            ),
        };
        if n > 0 {
            note.push_str(&match l {
                Lang::De => format!(" A.11 gilt für {n} Anschlusspositionen der Statik."),
                Lang::It => format!(" Il calcolo statico applica A.11 a {n} nodi."),
            });
        }
        Some(note)
    }
    pub fn lines(&self, l: Lang) -> [Line; 9] {
        let d = self.local.as_ref();
        [
            Line::new(
                "area",
                l.t("Nettofläche", "Superficie netta"),
                "m²",
                "F10",
                self.area,
                d.map(|x| x.area),
            ),
            Line::new(
                "volume",
                l.t("Nettovolumen", "Volume netto"),
                "m³",
                "F12",
                self.volume,
                d.map(|x| x.volume),
            ),
            Line::new(
                "people",
                l.t("Personen", "Persone"),
                "",
                "F13",
                self.people,
                self.peak(),
            ),
            Line::new(
                "vent_heat",
                l.t("Lüftung Winter", "Ventilazione invernale"),
                "W/K",
                "Qh · J19",
                self.winter,
                self.base(),
            ),
            Line::new(
                "vent_cool",
                l.t("Lüftung Sommer", "Ventilazione estiva"),
                "W/K",
                "Qc,s · J19",
                self.summer,
                self.base(),
            ),
            Line::new(
                "vent_max",
                l.t("Lüftung maximal", "Ventilazione massima"),
                "W/K",
                "",
                None,
                d.map(Day::upper),
            ),
            Line::new(
                "person_hours",
                l.t("Personenstunden", "Ore persona"),
                "h/d",
                "",
                None,
                d.map(Day::daily),
            ),
            Line::new(
                "internal",
                l.t("Interne Gewinne", "Apporti interni"),
                "kWh/d",
                "",
                None,
                d.map(Day::gains),
            ),
            Line::new(
                "bridges",
                l.t("Wärmebrücken", "Ponti termici"),
                "W/K",
                "Qh · J15",
                self.static_bridges,
                self.hourly_bridges,
            ),
        ]
    }
    pub fn season_note(&self, l: Lang) -> Option<String> {
        let d = self.local.as_ref()?;
        if d.seasonal_night == 0 && d.seasonal_shade == 0 {
            return None;
        }
        let (night, shade, rooms) = (d.seasonal_night, d.seasonal_shade, d.zones);
        Some(match l {
            Lang::De => format!(
                "Nur Mai–Sep. · Nachtlüftung {night}/{rooms} · Verschattung {shade}/{rooms} Zonen"
            ),
            Lang::It => format!(
                "Solo Mag–Set · Ricambio notturno {night}/{rooms} · Ombreggiamento {shade}/{rooms} zone"
            ),
        })
    }

    pub fn pause_note(&self, l: Lang) -> Option<String> {
        if self.paused.is_empty() {
            return None;
        }
        let names = l.t(
            "Jan Feb Mär Apr Mai Jun Jul Aug Sep Okt Nov Dez",
            "Gen Feb Mar Apr Mag Giu Lug Ago Set Ott Nov Dic",
        );
        let labels = self
            .paused
            .iter()
            .filter_map(|m| names.split(' ').nth(m.checked_sub(1)?))
            .collect::<Vec<_>>()
            .join(", ");
        Some(format!(
            "{} · {labels}. {}",
            l.t("Warmwasserprofil auf 0", "Profilo ACS a zero"),
            l.t(
                "Der tägliche Zeitplan der Zonen gilt weiterhin.",
                "Gli orari delle zone restano in vigore."
            )
        ))
    }
}

pub struct Line {
    pub id: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub source: &'static str,
    pub value: Option<f64>,
    pub hourly: Option<f64>,
}
impl Line {
    fn new(
        id: &'static str,
        label: &'static str,
        unit: &'static str,
        source: &'static str,
        value: Option<f64>,
        hourly: Option<f64>,
    ) -> Self {
        Self {
            id,
            label,
            unit,
            source,
            value,
            hourly,
        }
    }
    pub fn number(l: Lang, a: Option<f64>) -> String {
        a.map(|x| l.num(x, 2)).unwrap_or_else(|| "–".into())
    }
}
pub fn use_name(code: Option<usize>, l: Lang) -> &'static str {
    let labels = match l {
        Lang::De => [
            "Bürogebäude",
            "Einfamilienhaus oder Wohneinheit",
            "Mehrfamilienhaus",
            "Büro und Wohnen",
            "Schule oder Kindergarten",
            "Hotel",
            "Öffentliche Dienste",
            "Krankenhaus oder Pflegeeinrichtung",
            "Kino, Theater oder Kongresszentrum",
            "Museum, Bibliothek oder Kultgebäude",
            "Bar oder Restaurant",
            "Handel",
            "Hallenbad oder Sauna",
            "Sporthalle",
            "Industrie, Gewerbe oder Landwirtschaft",
            "Landwirtschaft",
        ],
        Lang::It => [
            "Uffici",
            "Casa unifamiliare o unità abitativa",
            "Edificio plurifamiliare",
            "Uffici e abitazioni",
            "Scuola o asilo",
            "Albergo",
            "Servizi pubblici",
            "Ospedale o casa di cura",
            "Cinema, teatro o sala congressi",
            "Museo, biblioteca o luogo di culto",
            "Bar o ristorante",
            "Commercio",
            "Piscina coperta o sauna",
            "Palestra",
            "Industria, artigianato o agricoltura",
            "Agricoltura",
        ],
    };
    code.and_then(|i| labels.get(i.checked_sub(1)?))
        .copied()
        .unwrap_or("–")
}
pub fn explanation(l: Lang) -> &'static str {
    l.t(
    "F13 ist die Personenzahl im Gebäude. Die Stundenrechnung zeigt die höchste gleichzeitige Belegung aller geregelten Zonen. Die Tageswerte gelten für den täglich wiederkehrenden Zeitplan.",
    "F13 indica il numero di persone nell’edificio. Il calcolo orario mostra il massimo di presenze simultanee nelle zone regolate. I dati giornalieri si riferiscono agli orari che si ripetono ogni giorno.")
}
pub fn ventilation_note(l: Lang) -> &'static str {
    l.t(
    "Den Werten für Winter und Sommer steht die Grundlüftung der Zonen nach Wärmerückgewinnung gegenüber. Das Maximum schließt die mögliche Zusatzlüftung außerhalb der Nutzungszeit ein. Sie hängt von der Temperatur ab.",
    "I valori invernale ed estivo sono affiancati alla ventilazione di base delle zone al netto del recupero di calore. Il massimo comprende la ventilazione aggiuntiva fuori orario, che dipende dalla temperatura.")
}
pub(super) fn export(dir: &Path, s: &Study, i: usize, r: &ResultSet, l: Lang) -> Result<()> {
    let c = &s.project.cases[i];
    let a = Assumptions::read(c, r);
    let status = if hourly(s, i).is_some() {
        "year"
    } else {
        "inputs"
    };
    let kind = a.use_code.map(|v| v.to_string()).unwrap_or_default();
    let energy_stamp = Method::Energy.stamp(&s.project, i, s.zone);
    let mut list = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Methodenansaetze.csv"))?;
    list.write_record([
        "Variante",
        "ID",
        l.t("Größe", "Grandezza"),
        l.t("Einheit", "Unità"),
        l.t("Quelle", "Fonte"),
        l.t("Statik", "Statico"),
        l.t("Stundenmodell", "Modello orario"),
        l.t("Geregelte Zonen", "Zone regolate"),
        l.t("Alle Zonen", "Tutte le zone"),
        "I6",
        l.t("Nutzung", "Uso"),
        l.t("Stundenrechnung", "Calcolo orario"),
        l.t(
            "Monate mit Warmwasserprofil 0",
            "Mesi con profilo ACS nullo",
        ),
        l.t("Eingaben SHA-256", "Dati SHA-256"),
        l.t("Modell SHA-256", "Modello SHA-256"),
        l.t("Stundenprofil SHA-256", "Profilo orario SHA-256"),
    ])?;
    let fmt = |v: Option<f64>| v.map(|x| l.num(x, 6)).unwrap_or_default();
    let paused = a
        .paused
        .iter()
        .map(|m| m.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    for line in a.lines(l) {
        list.write_record([
            safe(&r.variant).as_str(),
            line.id,
            line.label,
            line.unit,
            line.source,
            &fmt(line.value),
            &fmt(line.hourly),
            &a.zones.to_string(),
            &a.total.to_string(),
            &kind,
            use_name(a.use_code, l),
            status,
            &paused,
            &r.input_sha256,
            &r.model_sha256,
            &energy_stamp,
        ])?;
    }
    list.flush()?;
    let mut room = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_path(dir.join("Methodenzonen.csv"))?;
    room.write_record([
        "Variante",
        l.t("Zone", "Zona"),
        "ID",
        l.t("Geregelt", "Regolata"),
        "m²",
        "m³",
        l.t("Beginn", "Inizio"),
        l.t("Ende", "Fine"),
        l.t("Personen", "Persone"),
        "W/m²",
        l.t("Luftwechsel 1/h", "Ricambio 1/h"),
        l.t("Zusatz 1/h", "Aggiunta 1/h"),
        l.t("Rückgewinnung %", "Recupero %"),
        l.t("Grundlüftung W/K", "Ventilazione base W/K"),
        l.t("Heizen °C", "Riscaldamento °C"),
        l.t("Kühlen °C", "Raffrescamento °C"),
        l.t("Tagesbelegung h", "Ore di utilizzo"),
        l.t("Interne Gewinne kWh/d", "Apporti interni kWh/d"),
        l.t("Modell SHA-256", "Modello SHA-256"),
        l.t("Stundenprofil SHA-256", "Profilo orario SHA-256"),
        l.t("Verschattung %", "Ombreggiamento %"),
        l.t("Monate Nachtlüftung", "Mesi ricambio notturno"),
        l.t("Monate Verschattung", "Mesi ombreggiamento"),
    ])?;
    let months = |summer| if summer { "may_sep" } else { "all" };
    for z in &c.model.zones {
        let u = c.usage_for(z);
        let regulated = energy::controlled(c, z);
        let valid = energy::validate_usage(u).is_ok();
        let show = |v: f64| fmt((valid && v.is_finite()).then_some(v));
        let hours = (0..24).filter(|h| energy::operating(*h, u)).count();
        room.write_record([
            safe(&r.variant).as_str(),
            &safe(&z.name),
            &safe(&z.id),
            if regulated { "1" } else { "0" },
            &show(z.area),
            &show(z.volume),
            &u.start_hour.to_string(),
            &u.end_hour.to_string(),
            &show(u.occupancy),
            &show(u.watt_per_m2),
            &show(u.air_change),
            &show(u.night_air),
            &show(100. * u.recovery),
            &show(energy::ventilation(z.volume, u.air_change, u.recovery)),
            &show(u.heat),
            &show(u.cool),
            &hours.to_string(),
            &show(energy::internal_gain(u, z.area) * hours as f64 / 1000.),
            &r.model_sha256,
            &energy_stamp,
            &show(100. * u.shade),
            months(u.summer_night_air),
            months(u.summer_shade),
        ])?;
    }
    room.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disjoint_zones_do_not_add_their_peaks() {
        let mut d = Day::default();
        let am = Usage {
            occupancy: 5.,
            start_hour: 23,
            end_hour: 7,
            air_change: 0.4,
            recovery: 0.5,
            watt_per_m2: 2.,
            night_air: 1.,
            ..Default::default()
        };
        let pm = Usage {
            occupancy: 3.,
            start_hour: 7,
            end_hour: 23,
            air_change: 0.5,
            recovery: 0.,
            watt_per_m2: 0.,
            night_air: 2.,
            ..Default::default()
        };
        d.add(&am, 20., 60.);
        d.add(&pm, 30., 90.);
        assert_eq!(d.peak(), 5.);
        assert_eq!(d.daily(), 88.);
        let steps = d.periods();
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[0].clock(), "00–07");
        assert_eq!(steps[1].clock(), "07–23");
        assert_eq!(steps[2].clock(), "23–24");
        assert_eq!(steps[2].people, 5.);
        assert!((d.gains() - (415. * 8. + 225. * 16.) / 1000.).abs() < 1e-8);
        assert!((d.base - 0.335 * (60. * 0.2 + 90. * 0.5)).abs() < 1e-8);
        assert!((d.upper() - (d.base + 0.335 * 90. * 2.)).abs() < 1e-8);
    }
    #[test]
    fn coincident_occupancy_and_all_day_ventilation() {
        let mut d = Day::default();
        let mut u = Usage {
            occupancy: 1.75,
            start_hour: 7,
            end_hour: 7,
            night_air: 5.,
            ..Default::default()
        };
        d.add(&u, 12., 36.);
        assert_eq!(d.upper(), d.base);
        u.start_hour = 0;
        u.end_hour = 24;
        d.add(&u, 15., 45.);
        assert_eq!(d.peak(), 3.5);
        assert_eq!(d.daily(), 3.5 * 24.);
        assert_eq!(d.upper(), d.base);
    }
    #[test]
    fn use_labels_are_bounded_and_bilingual() {
        for n in 1..=16 {
            for l in [Lang::De, Lang::It] {
                assert_ne!(use_name(Some(n), l), "–");
            }
        }
        for k in [None, Some(0), Some(17)] {
            assert_eq!(use_name(k, Lang::De), "–");
        }
    }
}
