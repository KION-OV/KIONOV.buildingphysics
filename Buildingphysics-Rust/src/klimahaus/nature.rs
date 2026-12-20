//! Model-linked Nature and airtightness sheets. The room assignment comes from the same
//! audit as §4–6. Overlays identify the geometry that needs evidence and
//! do not assert that a device, radon barrier or certificate is installed.
use super::*;
mod collectors;
mod dormer;
mod openings;
pub(super) mod parcel;
mod shaft;
mod slab;
use static137::review::{Audit, Bonus, Target, air::Route, daylight, flow, radon};

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    Light,
    Air,
    Ground,
    Sound,
    Pressure,
    Sun,
    Slab,
    Phases,
    Facade,
    Openings,
    Voids,
    Adjacent,
    Shaft,
    Dormer,
    Collectors,
    Parcel,
}
impl Subject {
    pub fn supplement(code: &str) -> bool {
        code.strip_prefix("KH-")
            .and_then(|v| v.split_once('-'))
            .and_then(|(n, _)| n.parse::<usize>().ok())
            .is_some_and(|v| (15..=30).contains(&v))
    }
    pub fn title(self, l: Lang) -> &'static str {
        match self {
            Self::Light => l.t("Tageslicht", "Luce naturale"),
            Self::Air => l.t("Einheiten und Lüftung", "Unità e ventilazione"),
            Self::Ground => l.t("Radon und Erdkontakt", "Radon e contatto con il terreno"),
            Self::Pressure => l.t("Luftdichtheit", "Tenuta all’aria"),
            Self::Phases => l.t("Rot-Gelb-Plan", "Tavola comparativa"),
            Self::Facade => l.t("Wandabwicklung", "Sviluppo parete"),
            Self::Openings => l.t("Fenster und Türen", "Finestre e porte"),
            Self::Collectors => l.t("Solaranlagen", "Impianti solari"),
            Self::Parcel => l.t(
                "Grundstück und Befestigungen",
                "Planimetria e pavimentazioni",
            ),
            Self::Dormer => l.t("Dachgauben", "Abbaini"),
            Self::Shaft => l.t("Treppenraum", "Vano scala"),
            Self::Adjacent => l.t("Nebenräume", "Locali adiacenti"),
            Self::Voids => l.t("Lufträume und Treppen", "Doppie altezze e scale"),
            Self::Slab => l.t("Bodenplatte und Erdreich", "Solaio e terreno"),
            Self::Sun => l.t("Sonnenschutz", "Schermature solari"),
            Self::Sound => l.t("Schallmessungen", "Misure acustiche"),
        }
    }
    fn number(self) -> usize {
        match self {
            Self::Light => 15,
            Self::Air => 16,
            Self::Ground => 17,
            Self::Sound => 18,
            Self::Pressure => 19,
            Self::Sun => 20,
            Self::Slab => 21,
            Self::Phases => 22,
            Self::Facade => 23,
            Self::Openings => 24,
            Self::Voids => 25,
            Self::Adjacent => 26,
            Self::Shaft => 27,
            Self::Dormer => 28,
            Self::Collectors => 29,
            Self::Parcel => 30,
        }
    }
}
#[derive(Serialize)]
pub struct Sheet {
    pub code: String,
    pub floor: usize,
    pub subject: Subject,
    pub title: String,
    pub legend: String,
    pub info: Vec<String>,
    pub shapes: Vec<Shape>,
    pub header: [String; 5],
    pub rows: Vec<[String; 5]>,
}
impl Sheet {
    pub(super) fn new(subject: Subject, l: Lang, floor: usize, inv: &Inventory) -> Self {
        let header = match subject {
            Subject::Parcel => [
                "ID / Wkw",
                l.t("Befestigung", "Superficie"),
                l.t("Ablauf", "Deflusso"),
                "ψ",
                "m²",
            ],
            Subject::Collectors => [
                "ID",
                l.t("Raster · Anzahl", "Griglia · N."),
                l.t("Azimut / Neigung", "Azimut / Angolo"),
                l.t("Netto / Grundriss m²", "Netta / Pianta m²"),
                "kWp",
            ],
            Subject::Dormer => [
                "ID",
                l.t("Raum · Dach", "Vano · Falda"),
                l.t("Fenster", "Finestre"),
                l.t("Grundriss m²", "Pianta m²"),
                l.t("Dachanteil m²", "Quota m²"),
            ],
            Subject::Shaft => [
                "ID",
                l.t("Unten / oben", "Sotto / sopra"),
                l.t("Decke · Typ", "Solaio · Tipo"),
                l.t("Öffnung m²", "Foro m²"),
                l.t("Ansatz m²", "Superficie m²"),
            ],
            Subject::Adjacent => [
                l.t("Raum", "Vano"),
                l.t("Ansatz", "Criterio"),
                "fi",
                l.t("In VB · m³", "In VB · m³"),
                l.t("Abzug BGF m²", "Rid. lorda m²"),
            ],
            Subject::Voids => [
                "ID",
                l.t("Raum unten / oben", "Locale sotto / sopra"),
                l.t("Projektion m²", "Proiezione m²"),
                l.t("Abzug BGF m²", "Rid. lorda m²"),
                l.t("Zusatzluft m³", "Aria aggiunta m³"),
            ],
            Subject::Openings => [
                l.t("Öffnung", "Apertura"),
                l.t("Raum · Wand", "Vano · Parete"),
                l.t("B × H m", "L × H m"),
                l.t("Ansatz", "Calcolo"),
                "U W/(m²K)",
            ],
            Subject::Phases | Subject::Facade => [
                l.t("Plan-ID", "ID tavola"),
                l.t("Bauteil", "Elemento"),
                l.t("Bauphase", "Fase"),
                l.t("Fläche m²", "Area m²"),
                l.t("Wand m³", "Parete m³"),
            ],
            Subject::Slab => [
                l.t("Raum", "Vano"),
                l.t("Decke und Kanten", "Solaio e lati"),
                l.t("Aufbau", "Stratigrafia"),
                l.t("Fläche m²", "Area m²"),
                l.t("Umfang m", "Perimetro m"),
            ],
            Subject::Sun => [
                l.t("Fenster", "Finestra"),
                l.t("Raum · Lage", "Vano · Dir."),
                l.t("System", "Sistema"),
                l.t("gtot oder Maß", "gtot o misure"),
                l.t("Winter", "Inverno"),
            ],
            Subject::Pressure => [
                "BDT",
                l.t("Einheit", "Unità"),
                l.t("Räume auf Blatt", "Locali in tavola"),
                l.t("Prüfvolumen m³", "Volume prova m³"),
                "n50 1/h",
            ],
            Subject::Sound => [
                l.t("Messung", "Misura"),
                l.t("Raum", "Locale"),
                l.t("Prüfung", "Prova"),
                l.t("Aufbau oder Quelle", "Tipo o sorgente"),
                l.t("Messwert", "Valore"),
            ],
            Subject::Light => [
                l.t("Raum", "Locale"),
                l.t("Fenster", "Finestra"),
                l.t("B × H m", "L × H m"),
                l.t("Flügel · mm", "Ante · mm"),
                l.t("Glas m²", "Vetro m²"),
            ],
            Subject::Air => [
                l.t("Einheit", "Unità"),
                l.t("Räume auf Blatt", "Locali in tavola"),
                l.t("Netto m³", "Netto m³"),
                l.t("Soll m³/h", "Min. m³/h"),
                l.t("Ansatz m³/h", "Progetto m³/h"),
            ],
            Subject::Ground => [
                l.t("Raum", "Locale"),
                l.t("Bezeichnung", "Nome"),
                l.t("Fläche", "Elemento"),
                l.t("Typ", "Tipo"),
                "m²",
            ],
        }
        .map(str::to_string);
        let legend=match subject{
            Subject::Parcel=>l.t("W zeigt eine Teilfläche. Die Zahl nach dem Schrägstrich ist die Zeile in Wkw. Alle Flächen sind horizontale Projektionen. Dachüberstände und Parzellengrenze mit dem Lageplan abgleichen.","W indica una superficie. Il numero dopo la barra indica la riga Wkw. Tutte le aree sono proiezioni orizzontali. Verificare aggetti e confine sulla planimetria."),
Subject::Collectors=>l.t("PV steht für Photovoltaik, ST für Solarthermie. Die Flächen im Grundriss zeigen die Projektion der Module mit Rahmen. Für die Rechnung zählt die Nettofläche.","PV indica il fotovoltaico, ST il solare termico. La pianta rappresenta la proiezione dei moduli con telaio. Nel calcolo si usa la superficie netta."),
Subject::Dormer=>l.t("DG ist die Projektion einer Gaube. Die gestrichelte Linie zeigt den Knick im Dach. Der geneigte Flächenanteil steckt bereits im durchgehenden Dach. Die Voraussetzungen für alle Gauben gemeinsam in der Berechnung prüfen.","DG indica la proiezione dell’abbaino. La linea tratteggiata indica il cambio di falda. La quota inclinata è già inclusa nel tetto continuo. Verificare insieme i requisiti per tutti gli abbaini nel calcolo."),
            Subject::Shaft=>l.t("TR zeigt die angesetzte Fläche. Orange markiert den Lauf mit Rand, die gestrichelte Linie die Öffnung. Beide Geschosse zeigen dieselbe Position. Nur einmal zählen. T steht für eine Modelltür. Trennwirkung und Dichtung prüfen.","TR indica la superficie di calcolo. Arancio per la rampa con margine, tratteggio per il foro. I piani mostrano la stessa posizione. Contarla una sola volta. T indica una porta del modello. Verificare separazione e guarnizione."),
            Subject::Adjacent=>l.t("Orange markiert angrenzende Räume außerhalb der Bilanzgrenze. Türkis markiert unbeheizte Räume innerhalb der Hülle. Ihr Bruttovolumen und ihre Außenflächen sind enthalten, die Bruttogeschossfläche entfällt. Bauteile und Öffnungen siehe Berechnung.","Arancione per i locali esterni al volume di calcolo. Turchese per i locali non riscaldati interni all’involucro. Il volume lordo e le superfici esterne sono inclusi, la superficie lorda è esclusa. Per elementi e aperture vedere il calcolo."),
            Subject::Voids=>l.t("Orange zeigt die Öffnung im Boden, gestrichelt ist ihr Umriss von unten. Abzug nur im oberen Geschoss ab 1,50 m lichter Höhe. Treppen zählen je beheiztem Geschoss. Zusätzliche Luft im Deckenquerschnitt ist unten angesetzt.","Arancione per il foro nel pavimento, tratteggio per la proiezione dal basso. Riduzione solo al piano superiore da 1,50 m di altezza netta. Le scale contano a ogni piano riscaldato. L’aria nel foro del solaio si somma al piano inferiore."),
            Subject::Openings=>l.t("F Fenster, T Tür. W Außenwand, I Trennwand. P kennzeichnet die Eingabe als Tür zum unbeheizten Raum, bei Fenstern mit Ud = Uw. DoP kennzeichnet einen deklarierten Uw. Fertige Öffnungsmaße und Leistungsnachweise prüfen.","F finestra, T porta. W parete esterna, I divisorio. P indica l’inserimento come porta verso vano non riscaldato, per finestre con Ud = Uw. DoP indica Uw dichiarato. Verificare luce finita e documentazione."),
            Subject::Phases|Subject::Facade=>l.t("B Schwarz · Bestand. A Gelb · Abbruch. N Rot · Neubau. Wandmengen auf der Achse abzüglich Öffnungen, ohne Eckkorrektur.","E Nero · esistente. D Giallo · demolizione. N Rosso · nuovo. Quantità sulle linee d’asse al netto dei fori, senza correzioni d’angolo."),
            Subject::Slab=>l.t("P markiert den äußeren Umfang der zugeordneten Räume. Die markierten Innenkonturen dienen der Raumzuordnung. Flächen mit Außenmaßbezug enthalten die Wandstreifen. Die Sockellänge folgt den Anschlusslinien.","P individua il perimetro esterno dei locali associati. I contorni interni identificano i vani. Le aree lorde comprendono le fasce murarie. La lunghezza del basamento segue le linee dei nodi."),
            Subject::Sun=>l.t("H, L und R kennzeichnen Überstand, linken und rechten Vorsprung von innen gesehen. Maße in m als Tiefe / Abstand zur Fensterkante. Orange zeigt die Tiefe an der Öffnung. gtot ist der deklarierte Systemwert.","H, L e R indicano gli aggetti superiore, sinistro e destro visti dall’interno. Misure in m come profondità / distanza dal bordo. L’arancione mostra la profondità in corrispondenza del foro. gtot è il dato dichiarato."),
            Subject::Pressure=>l.t("B bezeichnet die Messung, R den Raum. Volumen und Unterdruckwert gelten für den gesamten Test. Je Messung nur einmal zählen. Gebläseposition im Prüfbericht dokumentieren.","B indica la prova, R il locale. Volume e misura in depressione si riferiscono all’intera prova. Contare una sola volta. Documentare la posizione del ventilatore nella relazione."),
            Subject::Sound=>l.t("Markiert sind die Empfangsräume der Messungen. Die Kennung M verweist auf die Messtabelle im Bericht. Die Raumzuordnung legt keinen Mikrofonstandort fest.","Sono evidenziati i locali riceventi. Il codice M identifica la misura nella tabella della relazione. La posizione del microfono va documentata a parte."),
            Subject::Light=>l.t("Markierte Räume sind für Nature ausgewählt. Die Tabelle enthält Flügelzahl und Rahmenbreite in mm. DoP kennzeichnet deklarierte Glasflächen.","Locali evidenziati per Nature. La tabella riporta numero di ante e telaio in mm. DoP indica le superfici dichiarate."),
            Subject::Air=>l.t("U bezeichnet die Einheit, R den Raum. Volumen und Luftströme gelten je Einheit über alle Geschosse. Wiederholte Angaben nur einmal zählen.","U indica l’unità e R il locale. Volumi e portate si riferiscono all’intera unità su tutti i piani. Conteggiare una sola volta."),
            Subject::Ground=>l.t("Markierte Räume haben erdberührte Bauteile. Die Flächen stammen aus dem Hüllflächenverzeichnis. Durchdringungen, Abdichtung und Absaugung im Fachprojekt nachweisen.","Locali evidenziati con elementi contro terra. Superfici da elenco dell’involucro. Documentare attraversamenti, tenuta e aspirazione nel progetto specifico."),
        };
        let mut shapes = Vec::new();
        for src in inv.shapes.iter().filter(|v| v.floor == floor) {
            if !matches!(
                src.layer,
                "KH-ZONE"
                    | "KH-COLD"
                    | "KH-OUTER"
                    | "KH-WALL"
                    | "KH-DOOR"
                    | "KH-WINDOW"
                    | "KH-NORTH"
                    | "KH-STAIR"
                    | "KH-VOID"
                    | "KH-ABOVE"
                    | "KH-STEP"
            ) {
                continue;
            }
            let mut sh = src.clone();
            match sh.layer {
                "KH-ZONE" | "KH-COLD" => {
                    sh.label = sh.label.split_whitespace().next().unwrap_or("").into()
                }
                "KH-NORTH" => (),
                "KH-VOID" | "KH-ABOVE" | "KH-STAIR" if subject == Subject::Voids => (),
                "KH-WINDOW" if matches!(subject, Subject::Light | Subject::Sun) => (),
                "KH-WINDOW" | "KH-DOOR" if subject == Subject::Openings => (),
                _ => sh.label.clear(),
            }
            shapes.push(sh);
        }
        Self {
            code: format!("KH-{}-{floor}", subject.number()),
            floor,
            subject,
            title: format!(
                "{} · {} {floor}",
                subject.title(l),
                l.t("Geschoss", "Piano")
            ),
            legend: legend.into(),
            info: vec![],
            shapes,
            header,
            rows: vec![],
        }
    }
    fn identify(&mut self, room: &str, layer: &'static str, label: &str) {
        for sh in self
            .shapes
            .iter_mut()
            .filter(|s| s.layer == "KH-ZONE" && s.key == room)
        {
            sh.layer = layer;
            sh.label = label.into();
        }
    }
}

fn light(c: &Case, a: &Audit, l: Lang, sheet: &mut Sheet, dormers: &static137::dormer::Survey) {
    for (i, z) in c.model.zones.iter().enumerate() {
        if z.floor != sheet.floor || !daylight::heated(c, i) {
            continue;
        }
        let Some(choice) = a.light_rooms.get(&z.id) else {
            continue;
        };
        let name = format!("R{}", i + 1);
        sheet.identify(&z.id, "KH-DAY", &name);
        let room = daylight::with_dormers(c, i, choice, dormers);
        let fmt = |v: Option<f64>| v.map(|v| l.num(v, 3)).unwrap_or_else(|| "–".into());
        let target = room
            .role
            .ratio()
            .map(|limit| format!("   /   ≥ {} m²", l.num(room.net_m2 * limit / 100., 3)))
            .unwrap_or_default();
        sheet.info.push(format!(
            "{name} · {} · {} m²  /  {} m²  ·  {} %{}",
            room.role.label(l),
            fmt(room.glass_m2),
            fmt(Some(room.net_m2)),
            fmt(room.over_floor),
            target
        ));
        for w in &room.dormers {
            sheet.rows.push([
                name.clone(),
                w.id.clone(),
                format!("{} × {}", fmt(w.window.width), fmt(w.window.height)),
                format!(
                    "{} · –",
                    w.leaves()
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "–".into())
                ),
                format!("{} DoP", fmt(w.applied_m2)),
            ]);
            sheet.info.push(format!(
                "{} · KH-28-{} · DoP · {}",
                w.id,
                sheet.floor,
                w.source()
            ));
        }
        for w in room.windows {
            let proof = if w.declared_m2.is_some() { " DoP" } else { "" };
            sheet.rows.push([
                name.clone(),
                format!("F-{}", w.window),
                format!("{} × {}", l.num(w.width_m, 3), l.num(w.height_m, 3)),
                format!(
                    "{} · {}",
                    w.leaves,
                    w.frame_mm
                        .map(|v| l.num(v, 1))
                        .unwrap_or_else(|| "–".into())
                ),
                format!("{}{proof}", fmt(w.applied_m2)),
            ]);
            if !w.source.is_empty() {
                sheet
                    .info
                    .push(format!("F-{} · DoP · {}", w.window, w.source));
            }
        }
        for issue in &room.notes {
            sheet
                .info
                .push(format!("{name} · {}", daylight::message(issue, l)));
        }
    }
    if sheet.info.is_empty() {
        sheet.info.push(
            l.t(
                "Kein Raum für die Lichtprüfung auf diesem Geschoss ausgewählt.",
                "Nessun locale selezionato per la luce naturale su questo piano.",
            )
            .into(),
        );
    }
}

fn air(c: &Case, a: &Audit, l: Lang, sheet: &mut Sheet) {
    let mut placed = BTreeSet::new();
    for u in &a.indoor.units {
        let f = flow::unit_flow(c, u);
        let mut rooms = Vec::new();
        let id = format!("U{}", u.id);
        for n in f.zones.iter().copied() {
            let z = &c.model.zones[n - 1];
            if z.floor != sheet.floor {
                continue;
            }
            let key = format!("R{n}");
            sheet.identify(&z.id, "KH-AIR", &format!("{id}-{key}"));
            rooms.push(key);
            placed.insert(n);
        }
        if rooms.is_empty() {
            continue;
        }
        let fmt = |v: Option<f64>| v.map(|v| l.num(v, 2)).unwrap_or_else(|| "–".into());
        let mech = u.route == Route::Mechanical && f.valid;
        sheet.rows.push([
            id.clone(),
            rooms.join(", "),
            fmt(f.valid.then_some(f.volume_m3)),
            fmt(mech.then_some(f.demand_m3h)),
            fmt(f.design_m3h),
        ]);
        let rate = f
            .air_change
            .map(|v| format!(" · {} 1/h", l.num(v, 3)))
            .unwrap_or_default();
        sheet
            .info
            .push(format!("{id} · {} · {}{rate}", u.name, u.route.label(l)));
        if mech {
            for (&row, &q) in &u.supply {
                sheet.info.push(format!(
                    "{id} · {} {row} · {} m³/h{}",
                    l.t("Gerätezeile", "Riga"),
                    l.num(q, 2),
                    if a.indoor.alternating.contains(&row) {
                        " · Push-Pull"
                    } else {
                        ""
                    }
                ));
            }
        }
    }
    let rest = c
        .model
        .zones
        .iter()
        .enumerate()
        .filter(|(i, z)| {
            z.floor == sheet.floor && daylight::heated(c, *i) && !placed.contains(&(i + 1))
        })
        .map(|(i, _)| format!("R{}", i + 1))
        .collect::<Vec<_>>();
    if !rest.is_empty() {
        sheet.info.push(format!(
            "{} · {}",
            l.t("Ohne Einheit", "Non assegnati"),
            rest.join(", ")
        ));
    }
}

fn ground(p: &Project, c: &Case, inv: &Inventory, a: &Audit, l: Lang, sheet: &mut Sheet) {
    let district = a
        .radon
        .municipality
        .and_then(radon::district)
        .or_else(|| radon::find(&p.site.city));
    if let Some(q) = district {
        let status = if a.radon.municipality.is_none() {
            l.t("Vorschlag", "Proposta")
        } else {
            l.t("Angabe", "Indicazione")
        };
        sheet
            .info
            .push(format!("{status} · {} · {}", q.label(l), q.3.label(l)));
    } else {
        sheet.info.push(
            l.t(
                "Gemeinde und Einstufung prüfen.",
                "Verificare comune e classificazione.",
            )
            .into(),
        );
    }
    let floor = sheet.floor;
    for v in inv
        .surfaces
        .iter()
        .filter(|s| s.floor == floor && s.boundary == "ground")
    {
        let Some((i, z)) = c
            .model
            .zones
            .iter()
            .enumerate()
            .find(|(_, z)| v.zone == z.id)
        else {
            continue;
        };
        let name = format!("R{}", i + 1);
        sheet.identify(&z.id, "KH-SOIL", &name);
        let typ = if v.id.starts_with("W-") {
            for w in sheet
                .shapes
                .iter_mut()
                .filter(|s| s.layer == "KH-WALL" && s.key == v.source)
            {
                w.layer = "KH-BURIED";
                w.label = v.id.clone();
            }
            l.t("Wand", "Parete")
        } else {
            l.t("Boden", "Pavimento")
        };
        sheet.rows.push([
            name,
            z.name.clone(),
            v.id.clone(),
            typ.into(),
            l.num(v.area_m2, 3),
        ]);
    }
    for (de, it, v) in [
        (
            "Erdkontakt laut Eingabe",
            "Contatto dichiarato",
            a.radon.contact,
        ),
        ("Basis", "Base", a.radon.basic),
        ("Typ 1", "Tipo 1", a.radon.basement),
        ("Typ 2", "Tipo 2", a.radon.slab),
        ("Absaugung", "Aspirazione", a.radon.extraction),
    ] {
        if let Some(yes) = v {
            sheet.info.push(format!(
                "{} · {}",
                l.t(de, it),
                if yes {
                    l.t("Ja", "Sì")
                } else {
                    l.t("Nein", "No")
                }
            ));
        }
    }
}

fn sound(c: &Case, a: &Audit, l: Lang, s: &mut Sheet) {
    if !a.sound.report.is_empty() {
        s.info.push(format!(
            "{} · {}",
            l.t("Bericht", "Relazione"),
            a.sound.report
        ));
    }
    for m in &a.sound.samples {
        let Some((i, z)) = c
            .model
            .zones
            .iter()
            .enumerate()
            .find(|(i, z)| z.id == m.room && daylight::heated(c, *i))
        else {
            if s.floor == c.model.zones.iter().map(|z| z.floor).min().unwrap_or(0) {
                s.info.push(format!(
                    "{} · {}",
                    m.code(),
                    l.t("Empfangsraum prüfen", "Verificare il locale ricevente")
                ));
            }
            continue;
        };
        if z.floor != s.floor {
            continue;
        }
        let id = format!("R{}", i + 1);
        s.identify(&z.id, "KH-SOUND", &id);
        s.rows.push([
            m.code(),
            id,
            m.kind.label(l).to_string(),
            m.source.clone(),
            m.db.map(|v| format!("{} {}", l.num(v, 2), m.kind.unit()))
                .unwrap_or_else(|| "–".into()),
        ]);
    }
    if s.rows.is_empty() {
        s.info.push(
            l.t(
                "Keine Messung auf diesem Geschoss zugeordnet.",
                "Nessuna misura assegnata a questo piano.",
            )
            .into(),
        );
    }
}

fn pressure(c: &Case, a: &Audit, l: Lang, s: &mut Sheet, first: bool) {
    for m in &a.pressure.tests {
        let id = format!("B{}", m.id);
        let mut keys = vec![];
        let mut known = 0;
        for (i, z) in c
            .model
            .zones
            .iter()
            .enumerate()
            .filter(|(i, z)| daylight::heated(c, *i) && m.zones.contains(&z.id))
        {
            known += 1;
            if z.floor == s.floor {
                let key = format!("R{}", i + 1);
                s.identify(&z.id, "KH-BDT", &format!("{id}-{key}"));
                keys.push(key);
            }
        }
        if first && (known == 0 || known != m.zones.len()) {
            s.info.push(format!(
                "{} · {}",
                id,
                l.t("Raumzuordnung prüfen", "Verificare i locali")
            ));
        }
        if keys.is_empty() {
            continue;
        }
        use static137::review::pressure::plan;
        match plan::derive(c, m) {
            Ok(p) => {
                if let Some(f) = p.floors.iter().find(|f| f.floor == s.floor) {
                    s.shapes.push(Shape {
                        floor: s.floor,
                        layer: "KH-BDT-IN",
                        anchor: f.outline[0],
                        points: f.outline.clone(),
                        closed: true,
                        label: String::new(),
                        key: format!("{id}-IN-{}", s.floor),
                    });
                    s.info.push(format!(
                        "{id} · {}   {} m² × {} m = {} m³   ·   {}   {} m³",
                        l.t("Innenmaß", "Misure interne"),
                        l.num(f.area_m2, 4),
                        l.num(f.height_m, 3),
                        l.num(f.volume_m3, 3),
                        l.t("Plan gesamt", "Totale disegno"),
                        l.num(p.total_m3, 3),
                    ));
                    if let Some(d) = p.difference_m3 {
                        s.info.push(format!(
                            "{id} · {}   {} m³",
                            l.t("Messbericht − Plan", "Rapporto − disegno"),
                            l.num(d, 3)
                        ));
                    }
                }
            }
            Err(reason) => s.info.push(format!("{id} · {}", reason.label(l))),
        }
        let mode = m.method.label(l);
        let status = if m.evaluable() {
            ""
        } else {
            l.t(
                " · Verfahren und Werte prüfen",
                " · Verificare metodo e dati",
            )
        };
        s.info
            .push(format!("{id} · {mode} · {}{status}", m.reference));
        s.rows.push([
            id,
            m.unit.clone(),
            keys.join(", "),
            m.internal_m3
                .map(|v| l.num(v, 2))
                .unwrap_or_else(|| "–".into()),
            m.n50()
                .filter(|_| m.evaluable())
                .map(|v| l.num(v, 3))
                .unwrap_or_else(|| "–".into()),
        ]);
    }
    if s.shapes.iter().any(|q| q.layer == "KH-BDT-IN") {
        s.info
            .push(static137::review::pressure::plan::caution(l).into());
    }
    if s.rows.is_empty() {
        s.info.push(
            l.t(
                "Keine Messung auf diesem Geschoss zugeordnet.",
                "Nessuna misura assegnata a questo piano.",
            )
            .into(),
        );
    }
}

fn solar(c: &Case, a: &Audit, inv: &Inventory, l: Lang, s: &mut Sheet) {
    use static137::review::sun;
    for w in sun::windows(c, inv.north_deg) {
        if c.model.zones[w.zone].floor != s.floor {
            continue;
        }
        let o = w.opening;
        let id = format!("F-{}", o.id);
        let d = a.sun.windows.get(&o.id).cloned().unwrap_or_default();
        let normal = w.face.outward.v().normalize_or_zero();
        let right = -normal.perp();
        let plane = w.face.thickness * if c.model.free_depth { 1. } else { 0.5 };
        let centre = s
            .shapes
            .iter()
            .find(|sh| sh.layer == "KH-WINDOW" && sh.label == id)
            .map(|sh| sh.anchor.v())
            .unwrap_or_else(|| (o.a.v() + o.b.v()) * 0.5);
        let centre = centre + normal * plane;
        let width = o.width();
        let mut data = vec![];
        if let Some(q) = d.gtot {
            data.push(format!("g {}", l.num(q, 4)));
        }
        for (pr, mark) in [(d.top, "H"), (d.left, "L"), (d.right, "R")] {
            if pr.depth <= 0. {
                continue;
            }
            data.push(format!(
                "{mark} {} / {}",
                l.num(pr.depth, 3),
                l.num(pr.gap, 3)
            ));
            // A.12 defines depth, not the overall width of the slab. Show the
            // affected span of this opening only. Draw fins at the actual gap.
            let (layer, points) = if mark == "H" {
                let p = centre - right * (width * 0.5);
                let q = centre + right * (width * 0.5);
                (
                    "KH-SUN",
                    vec![p, p + normal * pr.depth, q + normal * pr.depth, q],
                )
            } else {
                let p =
                    centre + right * ((width * 0.5 + pr.gap) * if mark == "L" { -1. } else { 1. });
                ("KH-FIN", vec![p, p + normal * pr.depth])
            };
            s.shapes.push(Shape {
                floor: s.floor,
                layer,
                points: points.into_iter().map(Into::into).collect(),
                closed: false,
                anchor: centre.into(),
                label: String::new(),
                key: format!("{id}-{mark}"),
            });
        }
        let shade = if d.kind == sun::Kind::Unknown {
            None
        } else {
            d.winter(w.direction, width, o.height)
        };
        let winter = match shade {
            Some(true) => l.t("Ja", "Sì"),
            Some(false) => l.t("Nein", "No"),
            _ => "–",
        };
        s.rows.push([
            id,
            format!("R{} · {}", w.zone + 1, sun::compass(w.direction, l)),
            d.kind.label(l).into(),
            if data.is_empty() {
                "–".into()
            } else {
                data.join(" · ")
            },
            winter.to_owned(),
        ]);
    }
}
pub fn derive(p: &Project, c: &Case, inv: &Inventory, l: Lang) -> Result<Vec<Sheet>> {
    let settings = static137::Settings::for_case(p, c);
    let thermal = static137::adjacent::thermal(c, &settings);
    let occupied = static137::adjacent::occupied(c, &settings);
    let adjusted = inv.openings.adjust(&occupied);
    let audit = &settings.audit;
    let active = audit.target == Target::Nature
        || audit.legal.bonus == Bonus::Nature
        || settings
            .fields
            .get(&format!("{}!J8", static137::OBJECT))
            .and_then(static137::Input::number)
            == Some(6.)
        || !audit.light_rooms.is_empty()
        || !audit.indoor.empty()
        || !audit.radon.empty()
        || !audit.sound.empty();
    let mut sheets = vec![];
    for subject in [
        Subject::Light,
        Subject::Air,
        Subject::Ground,
        Subject::Sound,
        Subject::Pressure,
        Subject::Sun,
        Subject::Slab,
        Subject::Openings,
        Subject::Voids,
        Subject::Adjacent,
        Subject::Shaft,
        Subject::Dormer,
        Subject::Collectors,
        Subject::Parcel,
    ] {
        let show = match subject {
            Subject::Voids => inv.openings.active(),
            Subject::Adjacent => !inv.adjacent.is_empty(),
            Subject::Shaft => !inv.shafts.is_empty(),
            Subject::Dormer => !inv.dormers.is_empty(),
            Subject::Parcel => inv.parcel.is_some(),
            Subject::Collectors => inv.solar.as_ref().is_some_and(|s| !s.fields.is_empty()),
            Subject::Openings => !settings.envelope_manual,
            Subject::Pressure => !audit.pressure.tests.is_empty(),
            Subject::Sun => !audit.sun.empty(),
            Subject::Slab => !settings.envelope_manual && settings.types.values().any(|n| *n == 11),
            Subject::Sound => !audit.sound.samples.is_empty(),
            _ => active,
        };
        if !show {
            continue;
        }
        let mut levels = inv.floors.keys().copied().collect::<BTreeSet<_>>();
        if subject == Subject::Parcel {
            levels = BTreeSet::from([c.model.shell.ground]);
        } else if subject == Subject::Adjacent {
            levels.extend(inv.adjacent.iter().map(|r| r.floor));
        } else if subject == Subject::Shaft {
            levels.extend(inv.shafts.iter().flat_map(|r| [r.floor - 1, r.floor]));
        }
        for (i, floor) in levels.into_iter().enumerate() {
            if subject == Subject::Ground
                && floor > c.model.shell.ground
                && !inv
                    .surfaces
                    .iter()
                    .any(|v| v.floor == floor && v.boundary == "ground")
            {
                continue;
            }
            let mut s = Sheet::new(subject, l, floor, inv);
            match subject {
                Subject::Parcel => parcel::draw(inv.parcel.as_ref().unwrap(), inv, l, &mut s),
                Subject::Collectors => {
                    collectors::draw(&thermal, inv, l, &mut s);
                    if s.rows.is_empty() {
                        continue;
                    }
                }
                Subject::Dormer => {
                    dormer::draw(&thermal, inv, l, &mut s, settings.dormers.total);
                    if s.rows.is_empty() {
                        continue;
                    }
                }
                Subject::Shaft => {
                    shaft::draw(&thermal, inv, l, &mut s);
                    if s.rows.is_empty() {
                        continue;
                    }
                }
                Subject::Adjacent => {
                    for q in inv.adjacent.iter().filter(|r| r.floor == floor) {
                        let tag = format!("R{}", q.room);
                        let inside = q.choice.kind == static137::adjacent::Kind::Enclosed;
                        for shape in s
                            .shapes
                            .iter_mut()
                            .filter(|v| v.layer == "KH-COLD" && v.key == q.id)
                        {
                            shape.layer = if inside { "KH-INCL" } else { "KH-ADJ" };
                            shape.label = tag.clone();
                        }
                        let take = |v: f64| if inside { l.num(v, 3) } else { "–".into() };
                        s.rows.push([
                            tag,
                            format!("{} · {}", q.choice.kind.section(), q.choice.kind.label(l)),
                            q.factor.map(|v| l.num(v, 4)).unwrap_or_else(|| "–".into()),
                            take(q.gross_m3),
                            take(q.excluded_gross_m2),
                        ]);
                    }
                    if s.rows.is_empty() {
                        continue;
                    }
                }
                Subject::Voids => {
                    for q in &inv.openings.rows {
                        let top = q.floor == s.floor;
                        if !top && (q.stair || q.floor != s.floor + 1) {
                            continue;
                        }
                        let v = |x: f64| l.num(x, 3);
                        s.rows.push([
                            q.id.clone(),
                            q.rooms(),
                            v(q.projection_m2),
                            if top {
                                v(q.gross_deduction_m2)
                            } else {
                                "–".into()
                            },
                            if !top {
                                v(q.air_added_m3)
                            } else {
                                "–".into()
                            },
                        ]);
                        if !q.stair {
                            let label = if top {
                                l.t("Abzug netto", "Riduzione netta")
                            } else {
                                l.t("Deckenhöhe im Ausschnitt", "Spessore del solaio nel foro")
                            };
                            let data = if top {
                                format!("{} m²", v(q.net_deduction_m2))
                            } else {
                                format!("{} m", v(q.gap_m))
                            };
                            s.info.push(format!("{} · {label} {data}", q.id));
                        }
                    }
                    if s.rows.is_empty() {
                        continue;
                    }
                }
                Subject::Openings => {
                    openings::draw(&thermal, &settings, l, &mut s)?;
                    if s.rows.is_empty() {
                        continue;
                    }
                }
                Subject::Light => {
                    light(&adjusted, audit, l, &mut s, &settings.dormers);
                    dormer::light(&adjusted, inv, &mut s);
                }
                Subject::Air => air(&adjusted, audit, l, &mut s),
                Subject::Ground => ground(p, &occupied, inv, audit, l, &mut s),
                Subject::Sound => sound(&occupied, audit, l, &mut s),
                Subject::Pressure => pressure(&adjusted, audit, l, &mut s, i == 0),
                Subject::Sun => solar(&thermal, audit, inv, l, &mut s),
                Subject::Phases | Subject::Facade => unreachable!(),
                Subject::Slab => {
                    slab::draw(&thermal, &settings, inv, l, &mut s);
                    if s.rows.is_empty() {
                        continue;
                    }
                }
            }
            sheets.push(s);
        }
    }
    sheets.extend(phase::sheets(p, c, &settings, inv, l)?);
    Ok(sheets)
}
pub(super) fn export(root: &Path, sheets: &[Sheet]) -> Result<()> {
    for name in [
        "Nature",
        "Luftdichtheit",
        "Sonnenschutz",
        "Erdreich",
        "Bauphasen",
        "Oeffnungen",
        "Luftraeume",
        "Nebenraeume",
        "Treppenraeume",
        "Dachgauben",
        "Solaranlagen",
        "Grundstueck",
    ] {
        let selected = sheets
            .iter()
            .filter(|s| match s.subject {
                Subject::Pressure => name == "Luftdichtheit",
                Subject::Sun => name == "Sonnenschutz",
                Subject::Slab => name == "Erdreich",
                Subject::Openings => name == "Oeffnungen",
                Subject::Voids => name == "Luftraeume",
                Subject::Adjacent => name == "Nebenraeume",
                Subject::Shaft => name == "Treppenraeume",
                Subject::Dormer => name == "Dachgauben",
                Subject::Collectors => name == "Solaranlagen",
                Subject::Parcel => name == "Grundstueck",
                Subject::Phases | Subject::Facade => name == "Bauphasen",
                _ => name == "Nature",
            })
            .collect::<Vec<_>>();
        export_group(root, name, &selected)?;
    }
    Ok(())
}
pub(super) fn drawing(dir: &Path, sheet: &Sheet) -> Result<()> {
    if sheet.subject == Subject::Parcel {
        parcel::write(dir, sheet)
    } else {
        views::files(dir, &sheet.code, &sheet.shapes.iter().collect::<Vec<_>>())
    }
}
fn export_group(root: &Path, name: &str, sheets: &[&Sheet]) -> Result<()> {
    if sheets.is_empty() {
        return Ok(());
    }
    let path = root.join(name);
    fs::create_dir(&path)?;
    fs::write(
        path.join(format!("{name}.json")),
        serde_json::to_vec_pretty(sheets)?,
    )?;
    for sheet in sheets {
        drawing(&path, sheet)?;
        let mut w = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_path(path.join(format!("{}.csv", sheet.code)))?;
        w.write_record(&sheet.header)?;
        for row in &sheet.rows {
            w.write_record(row)?;
        }
        w.flush()?;
    }
    Ok(())
}
