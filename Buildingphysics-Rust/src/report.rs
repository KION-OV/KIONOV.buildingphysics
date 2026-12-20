//! The preview, PDF, CSV and variant table share the same data selection.
mod parts;
use crate::{model::*, rules, store, study::*};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::path::Path;
#[derive(Clone, Debug, Serialize)]
pub struct Metric {
    pub subject: Option<usize>,
    pub name: String,
    pub value: Option<f64>,
    pub precision: usize,
    pub unit: &'static str,
}
impl Metric {
    pub fn formatted(&self, l: Lang) -> String {
        self.value
            .map(|x| l.num(x, self.precision))
            .unwrap_or_else(|| "–".into())
    }
}
pub fn metrics(study: &Study, index: usize, l: Lang) -> Vec<Metric> {
    let mut data = Vec::new();
    let mut add = |subject: Option<usize>,
                   name: &str,
                   value: Option<f64>,
                   precision: usize,
                   unit: &'static str| {
        data.push(Metric {
            subject,
            name: name.into(),
            value,
            precision,
            unit,
        })
    };
    let get = |method| study.active(method, index, study.zone).map(|r| &r.result);
    let heat = if let Some(Output::Heat(q)) = get(Method::Heat) {
        Some(q)
    } else {
        None
    };
    let bridge = if let Some(Output::Bridge(q)) = get(Method::Bridge) {
        Some(q)
    } else {
        None
    };
    let hygro = if let Some(Output::Hygro(q)) = get(Method::Hygro) {
        Some(q)
    } else {
        None
    };
    let energy = if let Some(Output::Energy(q)) = get(Method::Energy) {
        Some(q)
    } else {
        None
    };
    let light = if let Some(Output::Light(q)) = get(Method::Light) {
        Some(q)
    } else {
        None
    };
    let sound = if let Some(Output::Sound(q)) = get(Method::Sound) {
        Some(q)
    } else {
        None
    };
    let c = &study.project.cases[index];
    let opening = study.opening.and_then(|id| c.model.opening(id));
    let id = study
        .opening
        .map(|v| {
            format!(
                " {}-{v:02}",
                if opening.is_some_and(|(_, o)| o.window()) {
                    "F"
                } else {
                    l.t("T", "P")
                }
            )
        })
        .unwrap_or_default();
    add(
        None,
        &format!("{}{}", l.t("Öffnungsfläche", "Area apertura"), id),
        opening.map(|q| q.1.area),
        2,
        "m²",
    );
    add(
        None,
        l.t("Restwand der Fassade", "Parete opaca di facciata"),
        opening.map(|(f, _)| c.model.wall_stats(f.wall).1),
        2,
        "m²",
    );
    add(
        None,
        l.t("Anschlusslänge aller Fenster", "Perimetro delle finestre"),
        Some(c.window_perimeter()),
        2,
        "m",
    );
    add(
        Some(0),
        if c.assigned_walls() {
            l.t("U Ø · Außenwände", "U media · pareti esterne")
        } else {
            l.t("Außenwand U", "Parete esterna U")
        },
        heat.map(|h| h.u),
        4,
        "W/(m²K)",
    );
    add(
        Some(0),
        l.t("Transmission H", "Trasmissione H"),
        heat.map(|h| h.h),
        2,
        "W/K",
    );
    add(Some(1), "ψ", bridge.map(|h| h.psi), 5, "W/(mK)");
    add(Some(1), "χ", bridge.and_then(|h| h.chi), 5, "W/K");
    add(
        Some(1),
        l.t("Innenoberfläche min.", "Superficie interna min."),
        bridge.map(|h| h.field.surface_min),
        2,
        "°C",
    );
    add(
        Some(2),
        l.t("Wasser je Außenfläche", "Acqua per superficie esterna"),
        hygro
            .filter(|v| v.result.outdoor_area_m2 > 0.)
            .and_then(|v| {
                v.result
                    .frames
                    .last()
                    .map(|x| x.water_kg / v.result.outdoor_area_m2)
            }),
        5,
        "kg/m²",
    );
    add(
        Some(2),
        l.t("Feuchte am Ende max.", "Umidità finale max."),
        hygro
            .and_then(|x| x.result.frames.last())
            .and_then(|x| x.fields.iter().flatten().map(|q| q.rh).reduce(f64::max)),
        2,
        "%",
    );
    add(
        Some(3),
        l.t("Heizwärme", "Riscaldamento"),
        energy.map(|h| h.heat),
        2,
        "kWh",
    );
    add(
        Some(3),
        l.t("Kühlenergie", "Raffrescamento"),
        energy.map(|h| h.cool),
        2,
        "kWh",
    );
    add(
        Some(3),
        l.t("Heizspitze", "Picco termico"),
        energy.map(|h| h.peak_heat),
        2,
        "kW",
    );
    add(
        Some(4),
        l.t("Übertemperatur", "Surriscaldamento"),
        energy.map(|h| h.summer_hours as f64),
        0,
        l.t("Zonen-h", "ore-zona"),
    );
    add(
        Some(4),
        l.t("Operativ max.", "Operante max."),
        energy
            .and_then(|h| h.zones.get(study.zone))
            .and_then(|q| q.iter().map(|t| t.operative).reduce(f64::max)),
        2,
        "°C",
    );
    add(
        Some(5),
        "CO₂ max.",
        energy
            .and_then(|h| h.zones.get(study.zone))
            .and_then(|q| q.iter().map(|t| t.co2).reduce(f64::max)),
        0,
        "ppm",
    );
    add(
        Some(6),
        l.t("Tageslicht · Mittel", "Luce naturale · media"),
        light.map(|h| h.total.stats().1),
        0,
        "lx",
    );
    for i in 0..6 {
        let val = sound.and_then(|s| {
            let b = &s.bands[3];
            [b.rt, b.air, b.impact, b.plant, b.outdoor, b.glass][i]
        });
        let use_label = if i == 0 {
            "T₃₀"
        } else {
            l.pair(SUBJECTS[i + 7])
        };
        add(
            Some(i + 7),
            &format!("{use_label} · 500 Hz"),
            val,
            if i == 0 { 3 } else { 2 },
            if i == 0 { "s" } else { "dB" },
        );
    }
    if study.project.component {
        data.retain(|m| m.subject.is_some_and(|k| k <= 2))
    }
    data
}
pub fn delta(s: &Study, i: usize, a: &Metric, b: &Metric) -> Option<f64> {
    if a.subject == Some(2) {
        let run = |j| match &s.active(Method::Hygro, j, s.zone)?.result {
            Output::Hygro(v) => Some(v),
            _ => None,
        };
        let (left, right) = (run(0)?, run(i)?);
        if left.weather_hash != right.weather_hash {
            return None;
        }
    }
    a.value.zip(b.value).map(|(v, t)| v - t)
}
pub fn checks(s: &Study, l: Lang) -> Vec<String> {
    calculation_checks(s, l, s.project.plan_inputs.is_some())
}

/// The review pane shows model questions first, even before any method has run.
pub(crate) fn calculation_checks(s: &Study, l: Lang, include_plan_questions: bool) -> Vec<String> {
    let mut data = Vec::new();
    let p = &s.project;
    let c = s.case();
    if let Some(survey)=s.survey(s.selected) {
        if let Some(h)=&c.ham_details {
            for id in &h.products {
                if let Some(p)=crate::engine::joint_hygro::PRODUCTS.iter().find(|p|&p.id==id){
                    data.push(format!("{} · {}",l.t("Produkt offen","Prodotto in sospeso"),p.description(l)));
                }
            }
            if h.windows && !c.model.window_details.is_empty() {
                let name=|i:Option<usize>|i.and_then(|k|crate::engine::hygro::CURVES.get(k)).and_then(|v|v["name"].as_str()).unwrap_or("–");
                data.push(format!("{} · {} / {}",l.t("Planmaße je Fenster · Ersatzstoffe Fuge / Dichtband","Misure per finestra · sostituti giunto / nastro"),name(h.gap_curve),name(h.seal_curve)));
            }
            if h.doors {data.push(l.t("Tür mit Ersatzrahmen, Schwelle auf Bodenplatte ohne Türblatt","Porta con telaio equivalente, soglia su pavimento a terra senza anta").into());}
            if h.windows || h.doors {
                let name=crate::engine::hygro::CURVES.get(h.frame).and_then(|m|m["name"].as_str()).unwrap_or("–");
                data.push(format!("{} · {} · {} / {} / {} mm",l.t("Ersatzrahmen ohne Glas · Standardmaße","Telaio equivalente senza vetro · misure standard"),name,l.num(h.offset*1000.,1),l.num(h.depth*1000.,1),l.num(h.sight*1000.,1)));
            }
            if h.base{data.push(format!("{} · {} °C · {} %",l.t("Sockel mit festem Erdrand","Basamento con terreno costante"),l.num(h.ground_t,1),l.num(h.ground_rh,1)));}
            if h.cantilever && !h.products.iter().any(|id|crate::engine::joint_hygro::PRODUCTS.iter().any(|p|&p.id==id && p.affected.contains(&crate::library::joints::Kind::Balcony))){data.push(l.t("Balkon als durchgehende Platte ohne thermische Trennung","Soletta continua senza taglio termico").into());}
        }
        if let Some(step)=survey.rows.iter().filter_map(|row|row.reading().map(|v|v.stride)).max().filter(|d|*d>0){
            data.push(format!("{} {} h · {} {} h",l.t("Dauer","Durata"),c.moisture.hours,l.t("Größtes Ausgabeintervall","Intervallo massimo"),step));
        }
        let peak=survey.rows.iter().filter_map(|row|row.reading().map(|v|v.rh)).reduce(f64::max);
        let rh=peak.map_or_else(||"–".into(),|v|format!("{} %",l.num(v,1)));
        data.push(format!("{} {}/{} · {} {} · {}",l.t("Anschlussfeuchte","Umidità nodi"),survey.count(),survey.rows.len(),l.t("max. r. F. innen","UR max interna"),rh,l.t("Randzellen, kein Schimmelnachweis","celle di bordo, nessuna verifica muffa")));
    }
    if c.detached_wall() {
        data.push(
            l.t(
                "Aufbau geändert · Fassade ohne R",
                "Parete modificata · facciata senza R",
            )
            .into(),
        );
    }
    if !c.parts.is_empty() {
        let inv = c.model.inventory();
        let missing = c.parts.missing_walls(&inv).len();
        data.push(format!(
            "{} · {} / {} · {}",
            l.t("Bauteilbibliothek", "Libreria elementi"),
            c.parts.assignments.len(),
            inv.0.len(),
            l.t(
                "Vorgaben nur auf freien Flächen prüfen",
                "Controllare i valori generali sulle superfici non assegnate"
            )
        ));
        if missing > 0 {
            data.push(format!(
                "{} · {}",
                missing,
                l.t(
                    "Außenwände ohne Aufbau. Bilanz offen.",
                    "Pareti esterne senza stratigrafia. Bilancio aperto."
                )
            ))
        } else if let Some(key) = &c.section {
            data.push(format!(
                "{} · {} · {}",
                l.t(
                    "U flächengewichtet über alle Nettoaußenwände",
                    "U media ponderata sulle superfici nette esterne"
                ),
                l.t("Wand im Detail", "Parete in dettaglio"),
                inv.0.get(key).map(|s| s.display_id()).unwrap_or_default()
            ));
        }
        if c.parts
            .products
            .values()
            .any(|e| e.part.kind == crate::library::components::Kind::Roof)
        {
            data.push(
                l.t(
                    "Dächer mit horizontaler Projektionsfläche aus dem Raummodell.",
                    "Coperture calcolate sulla proiezione orizzontale del modello dei locali.",
                )
                .into(),
            );
        }
        let synthetic = |source: &str| {
            ["demo", "synthetisch", "sintetico", "beispiel", "esempio"]
                .iter()
                .any(|s| source.to_lowercase().contains(s))
        };
        if c.parts.products.values().any(|e| {
            synthetic(&e.part.source)
                || e.part.acoustic_source.as_deref().is_some_and(synthetic)
                || e.materials.values().any(|m| synthetic(&m.source))
        }) {
            data.push(l.t("Synthetische Bibliothekswerte vor der Verwendung durch belegte Produktdaten ersetzen.","Sostituire i valori di esempio con dati di prodotto documentati.").into());
        }
    }
    if let Some(e) = c.active_wall() {
        data.push(format!(
            "{} · {} · {}",
            e.title(),
            e.wall.name,
            e.wall.source
        ));
        if let Some(source) = &e.wall.r_source {
            data.push(format!("R · {source}"))
        } else {
            data.push(l.t("Fassade · R fehlt", "Facciata · R assente").into());
        }
    }
    if include_plan_questions {
        data.extend(
            c.model
                .questions
                .iter()
                .map(|id| crate::model::question_text(id, l).to_owned()),
        );
    }
    if let (Some(Output::Hygro(a)), Some(Output::Hygro(b))) = (
        s.active(Method::Hygro, 0, s.zone).map(|r| &r.result),
        s.output(Method::Hygro),
    ) {
        if a.result.shape()[2] != b.result.shape()[2]
            || a.weather_hash != b.weather_hash
            || (a.result.outdoor_area_m2 - b.result.outdoor_area_m2).abs() > 1e-8
        {
            data.push(l.t("Hygrothermik mit abweichender Ausdehnung oder Wetterreihe. Vergleich nur bei gleicher Zeitreihe und je m² Außenfläche.","Igrotermia con geometria o serie meteo diversa. Confronto solo per periodi identici e per m² di superficie esterna.").into())
        }
    }
    if c.fabric.strip.is_some() {
        data.push(l.t("Parallelanteile liegen mittig übereinander. Das Temperaturprofil folgt dem Grundmaterial.","Le fasce parallele sono centrate e sovrapposte. Il profilo segue il materiale di base.").into())
    }
    if let Some(q) = c.finish() {
        data.push(format!(
            "{} · {}",
            l.t(
                "Wandreflexion und Schallabsorption aus der innersten Schicht",
                "Riflessione e assorbimento dallo strato interno"
            ),
            q.source
        ))
    }
    if p.sample {
        data.push(
            l.t(
                "Beispielprojekt mit angenommenen Material-, Nutzungs- und Produktdaten.",
                "Esempio con valori ipotetici per materiali, uso e prodotti.",
            )
            .into(),
        )
    }
    if let Err(e) = c.model.ready() {
        data.push(e.to_string())
    }
    if let Err(e) = p.check_weather() {
        data.push(e.to_string())
    } else if p.weather.hours.len() < 8760 {
        data.push(format!(
            "{} h · {}",
            p.weather.hours.len(),
            l.t(
                "Teilzeitraum ohne Hochrechnung.",
                "Periodo parziale senza estrapolazione."
            )
        ))
    }
    if !p.site.oriented {
        data.push(
            l.t(
                "Die Nordrichtung ist offen.",
                "Orientamento nord da confermare.",
            )
            .into(),
        )
    }
    if p.site.region.is_empty() {
        data.push(
            l.t(
                "Region für die Prüfung ergänzen.",
                "Completare l’ambito regionale.",
            )
            .into(),
        )
    }
    if !p.component && !c.sound.present.iter().all(|q| *q) {
        data.push(
            l.t(
                "Akustikdaten sind unvollständig. Betroffene Wege bleiben gesperrt.",
                "Dati acustici incompleti. I percorsi interessati restano esclusi.",
            )
            .into(),
        )
    }
    if !p.component && c.sound.provenance.trim().is_empty() {
        data.push(
            l.t(
                "Quelle der Akustikdaten fehlt.",
                "Manca la fonte dei dati acustici.",
            )
            .into(),
        )
    }
    if let Some(Output::Energy(e)) = s.output(Method::Energy) {
        if !e.solar_available {
            data.push(
                l.t(
                    "Strahlungslücken mit null angesetzt.",
                    "Dati di radiazione mancanti posti a zero.",
                )
                .into(),
            )
        }
    }
    if let Some(Output::Hygro(e)) = s.output(Method::Hygro) {
        if e.result.curve_overshoot_kg_m3 > 1e-5 {
            data.push(
                l.t(
                    "Bereich der Materialkurven überschritten.",
                    "Superato il campo delle curve dei materiali.",
                )
                .into(),
            )
        }
    }
    for method in Method::ALL {
        if !method.applies(p) {
            continue;
        }
        if s.output(method).is_none() {
            data.push(format!(
                "{} · {}",
                method.name(l),
                l.t("Aktueller Lauf fehlt.", "Manca un calcolo aggiornato.")
            ))
        }
    }
    data.push(
        l.t(
            "Alle 13 Verfahrensthemen sind fachlich offen. Der Bericht ist ein Arbeitsstand.",
            "I 13 temi sono in attesa di verifica tecnica. La relazione è una bozza.",
        )
        .into(),
    );
    data
}
/// Commit the report folder as one unit. Pre-existing destinations are rejected.
/// The compact PDF and the detailed CSV are two views of the selected
/// case. Interior contacts have a U value but never contribute to exterior H.
#[derive(Serialize)]
pub(crate) struct ComponentLine {
    pub key: String,
    pub name: String,
    pub location: String,
    pub product: String,
    pub source: String,
    pub acoustics: String,
    pub area: f64,
    pub u: Option<f64>,
    pub h: Option<f64>,
}
pub(crate) fn component_lines(s: &Study, l: Lang) -> Vec<ComponentLine> {
    use crate::library::components::Kind;
    let c = s.case();
    if c.parts.is_empty() {
        return Vec::new();
    }
    let deck_labels = c.model.deck_labels();
    let mut rows = Vec::new();
    let thermal = if let Some(Output::Heat(h)) = s.output(Method::Heat) {
        Some(h)
    } else {
        None
    };
    let map = thermal
        .into_iter()
        .flat_map(|h| &h.components)
        .map(|d| (d.key.as_str(), d))
        .collect::<std::collections::BTreeMap<_, _>>();
    for t in &c.model.slots() {
        let product = c.parts.get(&t.key);
        let row = map.get(t.key.as_str());
        let missing = t.kind == Kind::Wall && c.assigned_walls();
        let fallback = if missing {
            l.t("Fehlt", "Manca")
        } else {
            l.t("Vorgabe", "Base")
        };
        let name = if matches!(
            t.kind,
            Kind::Wall | Kind::Partition | Kind::Window | Kind::Door
        ) {
            t.display_id()
        } else {
            format!("{} · {}", deck_labels[&t.key], t.kind.name(l == Lang::It))
        };
        let u = product
            .and_then(|e| e.u(t).ok())
            .or_else(|| row.map(|d| d.u));
        rows.push(ComponentLine {
            key: t.key.clone(),
            name,
            location: format!("{} · {}", t.floor, t.label),
            product: product
                .map(|e| e.part.key())
                .unwrap_or_else(|| fallback.into()),
            source: product.map(|e| e.part.source.clone()).unwrap_or_default(),
            acoustics: product
                .and_then(|e| e.part.acoustic_source.clone())
                .unwrap_or_default(),
            area: t.area,
            u,
            h: row.map(|d| d.h),
        });
    }
    rows
}

pub fn export(s: &Study, dir: &Path, l: Lang) -> Result<()> {
    s.linked_ok()?;
    s.validate()?;
    ensure!(!dir.exists(), "Ziel existiert / Cartella esistente");
    let parent = dir.parent().context("Pfad / percorso")?;
    std::fs::create_dir_all(parent)?;
    let stage = parent.join(format!(".kionov-{}", store::unique()));
    std::fs::create_dir(&stage)?;
    let name = l.t("Arbeitsbericht-DE", "Relazione-IT");
    let path = |ext: &str| stage.join(format!("{name}.{ext}"));
    let m = metrics(s, s.selected, l);
    let a = metrics(s, 0, l);
    let active = s
        .records
        .iter()
        .filter(|r| {
            s.active(r.result.method(), r.case, r.zone)
                .is_some_and(|t| t.id == r.id)
        })
        .collect::<Vec<_>>();
    let pkg = rules::pack(&s.project.site);
    let key = s.project.site.key();
    let mut p = s.project.clone();
    p.notes.retain(|k, _| *k == key);
    for group in p.notes.values_mut() {
        group.retain(|_, v| v.include)
    }
    #[derive(Serialize)]
    struct Report<'a> {
        format: &'a str,
        version: &'a str,
        language: Lang,
        approved: bool,
        package: &'a rules::Package,
        variant: usize,
        zone: usize,
        opening: Option<u32>,
        results: &'a [Metric],
        comparison: &'a [Metric],
        open: Vec<String>,
        project: &'a Project,
        calculations: Vec<&'a Record>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        components: Vec<ComponentLine>,
        #[serde(skip_serializing_if = "Option::is_none")]
        junctions: Option<crate::junctions::Inventory>,
        #[serde(skip_serializing_if="Option::is_none")]
        junction_hygro: Option<&'a crate::engine::joint_hygro::Survey>,
    }
    let summary = Report {
        format: "KIONOV.buildingphysics/report/1",
        version: RELEASE,
        language: l,
        approved: false,
        package: pkg,
        variant: s.selected,
        zone: s.zone,
        opening: s.opening,
        results: &m,
        comparison: &a,
        open: checks(s, l),
        project: &p,
        calculations: active,
        components: component_lines(s, l),
        junctions: (!s.project.component).then(|| s.case().junctions()),
        junction_hygro: s.survey(s.selected),
    };
    let mut out = std::io::BufWriter::new(std::fs::File::create(path("json"))?);
    serde_json::to_writer(&mut out, &summary)?;
    std::io::Write::flush(&mut out)?;
    out.get_ref().sync_all()?;
    drop(out);
    let mut writer = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    let clean = |q: &str| {
        if q.trim_start().starts_with(['=', '+', '-', '@']) {
            format!("'{q}")
        } else {
            q.into()
        }
    };
    writer.write_record([
        l.t("Größe", "Grandezza"),
        l.t("Einheit", "Unità"),
        "A",
        &format!("{} {}", l.t("Auswahl", "Selezione"), s.case().name),
        "Δ",
        l.t("Land", "Paese"),
        l.t("Version", "Versione"),
        l.t("Freigabe", "Approvazione"),
    ])?;
    for (q, b) in m.iter().zip(&a) {
        writer.write_record([
            &clean(&q.name),
            q.unit,
            &b.formatted(l),
            &q.formatted(l),
            &delta(s, s.selected, q, b)
                .map(|x| l.num(x, q.precision))
                .unwrap_or_default(),
            &s.project.site.country,
            RELEASE,
            l.t("Offen", "Aperta"),
        ])?;
    }
    let bytes = writer.into_inner()?;
    store::write(&path("csv"), &[&[239u8, 187, 191][..], &bytes].concat())?;
    if !summary.components.is_empty() {
        let c = s.case();
        parts::write(&stage, c, l)?;
        let inv = c.model.inventory();
        let mut table = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        table.write_record([
            "ID",
            l.t("Bauteil", "Elemento"),
            l.t("Geschoss und Raum", "Piano e locale"),
            l.t("Aufbau und Version", "Tipo e versione"),
            "A [m²]",
            "U [W/(m²K)]",
            "H [W/K]",
            l.t("Quelle", "Fonte"),
            l.t("Quelle Akustik", "Fonte acustica"),
            l.t("Breite [m]", "Larghezza [m]"),
            l.t("Höhe [m]", "Altezza [m]"),
            l.t("Rahmen [mm]", "Telaio [mm]"),
            "Ug [W/(m²K)]",
            "Uf [W/(m²K)]",
            "Ψg [W/(mK)]",
            "g",
            "τv",
            l.t("Glas [m²]", "Vetro [m²]"),
            l.t("Uw deklariert", "Uw dichiarato"),
        ])?;
        for q in &summary.components {
            let dim = inv.0.get(&q.key).and_then(|s| s.size);
            let w = c.parts.get(&q.key).and_then(|s| s.part.window.as_ref());
            let clear = w
                .zip(dim)
                .and_then(|(w, (x, y))| w.pane(x, y).ok())
                .map(|g| g.clear);
            let num = |n: Option<f64>| n.map(|v| l.num(v, 6)).unwrap_or_default();
            table.write_record([
                clean(&q.key),
                clean(&q.name),
                clean(&q.location),
                clean(&q.product),
                l.num(q.area, 6),
                q.u.map(|v| l.num(v, 6)).unwrap_or_default(),
                q.h.map(|v| l.num(v, 6)).unwrap_or_default(),
                clean(&q.source),
                clean(&q.acoustics),
                num(dim.map(|d| d.0)),
                num(dim.map(|d| d.1)),
                num(w.map(|v| v.frame_mm)),
                num(w.map(|v| v.ug)),
                num(w.map(|v| v.uf)),
                num(w.map(|v| v.edge_psi)),
                num(w.map(|v| v.g)),
                num(w.map(|v| v.tau)),
                num(clear),
                num(w.and_then(|v| v.declared_uw)),
            ])?;
        }
        let bytes = table.into_inner()?;
        store::write(
            &stage.join(l.t("Bauteile-DE.csv", "Elementi-IT.csv")),
            &[&[239u8, 187, 191][..], &bytes].concat(),
        )?;
    }
    if let Some(inv) = &summary.junctions {
        let c = s.case();
        let mut table = csv::WriterBuilder::new()
            .delimiter(b';')
            .from_writer(Vec::new());
        table.write_record([
            "ID",
            l.t("Anschluss", "Nodo"),
            l.t("Ebene", "Piano"),
            l.t("Bauteile", "Elementi"),
            "L [m]",
            "ψ [W/(mK)]",
            "H [W/K]",
            l.t("Quelle", "Fonte"),
            l.t("Vorschau ψ", "Anteprima ψ"),
            "Δψ",
            "fRsi",
            "X1",
            "Y1",
            "Z1",
            "X2",
            "Y2",
            "Z2",
            l.t("Bilanz aktiv", "Bilancio attivo"),
        ])?;
        let mut est = std::collections::BTreeMap::new();
        for (i, q) in inv.graph.lines.iter().enumerate() {
            let k = &inv.keys[i];
            let val = c.bridges.values.get(k);
            let m = if est.len() < 128 || est.contains_key(k) {
                est.entry(k.clone())
                    .or_insert_with(|| crate::engine::thermal::junction_mesh::estimate(c, q))
                    .as_ref()
            } else {
                None
            };
            let num = |n: Option<f64>| n.map(|v| l.num(v, 6)).unwrap_or_default();
            table.write_record([
                (i + 1).to_string(),
                q.kind.name(l == Lang::It).to_string(),
                q.floor.to_string(),
                clean(&q.parts.join(" | ")),
                l.num(q.metres, 6),
                num(val.map(|v| v.psi)),
                num(val.map(|v| v.psi * q.metres)),
                val.map(|v| clean(&v.source)).unwrap_or_default(),
                num(m.map(|v| v.psi)),
                num(m.map(|v| v.delta)),
                num(m.map(|v| v.factor)),
                l.num(q.a[0], 6),
                l.num(q.a[1], 6),
                l.num(q.a[2], 6),
                l.num(q.b[0], 6),
                l.num(q.b[1], 6),
                l.num(q.b[2], 6),
                (c.bridges.active && inv.complete()).to_string(),
            ])?;
        }
        let bytes = table.into_inner()?;
        store::write(
            &stage.join(l.t("Anschluesse-DE.csv", "Nodi-IT.csv")),
            &[&[239u8, 187, 191][..], &bytes].concat(),
        )?;
    }
    if let Some(survey)=summary.junction_hygro{
        crate::engine::joint_hygro::export(survey,&stage,l)?;
    }
    let pdf = crate::pdf::render(s, l)?;
    store::write(&path("pdf"), &pdf)?;
    ensure!(!dir.exists(), "Ziel existiert / Cartella esistente");
    std::fs::rename(stage, dir)?;
    Ok(())
}
