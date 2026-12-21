//! Explicit residential design assumptions. No fabricated certificate,
//! measured permeability, manufacturer report or official calculation.
use super::{bp, wohnen};
use anyhow::{Context, Result, ensure};
use bp::{
    klimahaus::static137::{
        Input, Settings,
        economics::{ECON, INVEST, OPERATE},
        review::Audit,
    },
    study::Study,
};
use std::path::Path;

fn costs(cfg: &mut Settings, name: &str) -> Result<()> {
    let b = name == "B";
    // Reuse prices and service lives only from the synthetic cost study.
    // Exclude collectors, tax benefits and all solar inputs in that study.
    let samples: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../Beispiel/KlimaHaus-Kosten.json"))?;
    let prices: Settings = serde_json::from_value(samples["variants"][name].clone())?;
    cfg.model_amounts.extend([9, 12, 13, 18, 22, 154]);
    if b {
        cfg.model_amounts.insert(14);
    }
    for (addr, v) in prices.fields {
        let (sheet, cell) = addr.split_once('!').context("Kosten / Costi")?;
        if !matches!(sheet, ECON | INVEST | OPERATE) {
            continue;
        }
        let row = cell[1..].parse::<u32>()?;
        if (sheet == ECON && row == 17)
            || (sheet != ECON && (row == 140 || (row == 14 && !b)))
            || (sheet == INVEST && cell.starts_with('G') && cfg.model_amounts.contains(&row))
        {
            continue;
        }
        // Use the same operating prices for the same technical systems.
        let v = if sheet == OPERATE {
            serde_json::from_value(samples["variants"]["A"]["fields"][&addr].clone())?
        } else {
            v
        };
        cfg.fields.insert(addr, v);
    }
    // Common blended facade price per net m². Window, roof and foundation
    // prices differ because the specifications change between A and B.
    for (row, desc, price, life) in [
        (9, "Außenwand / Parete esterna", 91., 50.),
        (12, "Außentür / Porta esterna", 785., 30.),
        (
            22,
            "Bodendämmung / Isolamento pavimento",
            if b { 86. } else { 57. },
            50.,
        ),
        (56, "Wärmepumpe / Pompa di calore", 10240., 20.),
        (79, "Warmwasser / ACS", 775., 10.),
        (102, "Kühlung / Raffrescamento", 960., 25.),
        (121, "Lüftung / Ventilazione", 2985., 15.),
        (154, "PV / FV", 1200., 25.),
    ] {
        for (col, value) in [
            ("E", Input::Text(desc.into())),
            ("F", Input::Number(price)),
            ("I", Input::Number(life)),
        ] {
            cfg.fields.insert(format!("{INVEST}!{col}{row}"), value);
        }
    }
    Ok(())
}

pub fn build(source: &Path) -> Result<Study> {
    let mut study = configure(wohnen::build(source, true)?)?;
    study.preset()?;
    Ok(study)
}

pub fn configure(mut study: Study) -> Result<Study> {
    study.project.name = "Haus am Hof · Fachplanung / Casa al maso · Impianti e costi".into();
    for c in &mut study.project.cases {
        let b = c.name == "B";
        let cfg = c.kh_static.as_mut().context("KlimaHaus")?;
        let mut a: Audit = serde_json::from_str(include_str!("planung.json"))?;
        a.sun = cfg.audit.sun.clone();
        let v = a.mechanical.devices.get_mut(&1).context("VMC")?;
        v.zones = c.model.zones.iter().map(|z| z.id.clone()).collect();
        ensure!(v.zones.len() == 9, "VMC");
        let elements = &mut a.moisture.elements;
        elements.retain(|product, _| {
            c.parts
                .assignments
                .iter()
                .any(|(key, part)| key.starts_with("W-") && &**part == product.as_str())
        });
        let floor = if b { "BP01@2" } else { "BP01@1" };
        let roof = if b { "DA02@2" } else { "DA01@1" };
        elements.insert(
            floor.into(),
            serde_json::from_str(r#"{"system":"other","affected":true}"#)?,
        );
        elements.insert(
            roof.into(),
            serde_json::from_str(if b {
                r#"{"system":"timber_roof","affected":true,"calculate":true,"applicable":false}"#
            } else {
                r#"{"system":"other","affected":true,"calculate":true,"applicable":true}"#
            })?,
        );
        ensure!(
            elements.len() == (if b { 6 } else { 5 })
                && a.evidence.is_empty()
                && a.facts.is_empty(),
            "Nachweise / Attestazioni"
        );
        cfg.audit = a;
        // The modeled ventilation unit provides the four values that were
        // previously entered directly. The hourly model uses the same rate.
        for cell in ["G13", "G14", "G18", "G19"] {
            cfg.fields
                .remove(&format!("Lüftung - ventilazione!{cell}"))
                .context("VMC")?;
        }
        c.usage.recovery = 0.70;
        cfg.fields.insert(
            "Allg. Daten - dati generali!E13".into(),
            Input::Text(format!("KIONOV Hof Planung {}", c.name)),
        );
        cfg.notes = cfg
            .notes
            .replace("80 % Wärmerückgewinnung", "70 % Wärmerückgewinnung")
            .replace("recupero 80 %", "recupero 70 %");
        cfg.notes.push_str(concat!(
            " Neubau, Antragsdatum 10.12.2026 angenommen. Wärmepumpe ohne Prüfbericht, COP × 0,70. ",
            "Zentrale Lüftung nach Tabellenwerten. Anlagen, Abgleich und Ladepunkte als Planungsziele. ",
            "Beispielpreise über 30 Jahre, keine Förderung. Keine Messung. / Nuova costruzione, domanda ipotizzata al 10.12.2026. ",
            "Pompa di calore senza rapporto, COP × 0,70. VMC centrale con valori tabellari. ",
            "Impianti, bilanciamento e ricarica in progetto. Prezzi esemplificativi su 30 anni senza incentivi. Nessuna misura."
        ));
        costs(cfg, &c.name)?;
        ensure!(
            cfg.reference.is_none()
                && cfg.example
                && !cfg.surfaces_confirmed
                && !cfg.solar.confirmed,
            "Muster / Esempio"
        );
    }
    Ok(study)
}

/// Two identical sets of installed details. The second uses the A.11
/// fallback for unproven junctions. No FEM result is accepted as evidence.
pub fn details(source: &Path, conservative: bool) -> Result<Study> {
    let mut study = build(source)?;
    install_details(&mut study, conservative)?;
    study.preset()?;
    Ok(study)
}

pub(super) fn install_details(study: &mut Study, conservative: bool) -> Result<()> {
    use bp::klimahaus::static137::ground;
    let input: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../Beispiel/KlimaHaus-Sockel.json"))?;
    let name = if conservative { "A11" } else { "Einbau" };
    study.project.name = if conservative {
        "Haus am Hof · Anschlüsse A.11 / Casa al maso · Nodi A.11"
    } else {
        "Haus am Hof · Einbaudetails / Casa al maso · Dettagli di posa"
    }
    .into();
    for c in &mut study.project.cases {
        let cfg = c.kh_static.as_mut().context("KlimaHaus")?;
        let source: Settings = serde_json::from_value(input["variants"][&c.name].clone())?;
        let mut joints = source.audit.joints;
        let floor = if c.name == "B" { "BP01@2" } else { "BP01@1" };
        let origin = joints.rafts.remove("BP01@1").context("Sockel / Zoccolo")?;
        ensure!(
            origin.assumed
                && origin.row == 14
                && joints.rafts.is_empty()
                && joints.places.is_empty()
                && joints.types.is_empty()
                && joints.terminals.is_empty()
                && joints.installation.len() == 7
                && joints.installation.values().all(|p| p.assumed)
                && !c.bridges.active
                && cfg.audit.evidence.is_empty()
                && cfg.audit.moisture.elements.contains_key(floor),
            "Nur Einbauannahmen / Solo ipotesi di posa"
        );
        joints.rafts.insert(floor.into(), origin);
        joints.conservative = conservative;
        cfg.audit.joints = joints;
        cfg.types.insert(floor.into(), 11);
        for (addr, v) in source.fields {
            ensure!(
                addr.split_once('!')
                    .is_some_and(|(sheet, _)| sheet == ground::SHEET),
                "Erdreich / Terreno"
            );
            ensure!(cfg.fields.insert(addr, v).is_none(), "Konflikt / Conflitto");
        }
        cfg.fields.insert(
            "Allg. Daten - dati generali!E13".into(),
            Input::Text(format!("KIONOV Hof {name} {}", c.name)),
        );
        cfg.notes.push_str(concat!(
            " Einbaumaße angenommen. Gelände 150 mm tiefer, Boden 2 W/(mK) und 2 MJ/(m³K). ",
            "Grundwasser 40 m, ruhend. B mit Randdämmung 80 mm, Tiefe 800 mm. ",
            "FEM als Vorprüfung ohne Freigabe. / Posa ipotizzata. Terreno 150 mm sotto il pavimento, ",
            "2 W/(mK) e 2 MJ/(m³K). Falda a 40 m, ferma. B con isolamento perimetrale 80 mm fino a 800 mm. ",
            "FEM preliminare senza convalida."
        ));
        cfg.notes.push_str(if conservative{
            " A.11 · ψ = 1 W/(mK) ohne Abzüge. / A.11 · ψ = 1 W/(mK) senza detrazioni."
        }else{
            " Beispielansatz 0,035 W/(mK) außerhalb Erdreich. / Esempio 0,035 W/(mK) escluso il terreno."
        });
    }
    Ok(())
}

/// Change only the 2D placement of the specified edge insulation in B.
/// The analytic F2 inputs and the A.11 balance remain unchanged.
pub fn flush_edge(source: &Path) -> Result<Study> {
    let mut study = details(source, true)?;
    extend_edge(&mut study)?;
    study.preset()?;
    Ok(study)
}

pub(super) fn extend_edge(study: &mut Study) -> Result<()> {
    study.project.name = "Haus am Hof · Sockelrand / Casa al maso · Bordo della platea".into();
    for c in &mut study.project.cases {
        let cfg = c.kh_static.as_mut().context("KlimaHaus")?;
        if c.name == "B" {
            let edge = cfg
                .audit
                .joints
                .rafts
                .get_mut("BP01@2")
                .context("Plattenrand / Bordo della platea")?;
            ensure!(
                edge.assumed && edge.row == 14 && !edge.continuous,
                "Sockel / Zoccolo"
            );
            edge.continuous = true;
            edge.source = "B · Entwurf Sockelrand / Ipotesi bordo della platea".into();
            cfg.notes.push_str(concat!(
                " B · Die äußeren 80 mm der Bodenplatte sind im 2D-Schnitt bis zum Fertigfußboden gedämmt. ",
                "D ab Gelände, Höhe 950 mm. Auflager, Feuchteschutz und Abdichtung sind offen. / ",
                "B · Nella sezione 2D gli 80 mm esterni della platea sono isolati fino al pavimento finito. ",
                "D dal terreno, altezza 950 mm. Verificare appoggio, protezione dall’umidità e impermeabilizzazione."
            ));
        }
        cfg.fields.insert(
            "Allg. Daten - dati generali!E13".into(),
            Input::Text(format!("KIONOV Hof Rand {}", c.name)),
        );
    }
    Ok(())
}

/// Two independent hypothetical conductivities for the local comparison.
/// No actual product or verification of load-bearing capacity is implied.
pub fn supports(source: &Path) -> Result<Study> {
    let mut study = flush_edge(source)?;
    add_supports(&mut study)?;
    study.preset()?;
    Ok(study)
}

pub(super) fn add_supports(study: &mut Study) -> Result<()> {
    use bp::klimahaus::static137::review::joint::plinth::Support;
    study.project.name = "Haus am Hof · Auflager / Casa al maso · Appoggi".into();
    for c in &mut study.project.cases {
        let cfg = c.kh_static.as_mut().context("KlimaHaus")?;
        if c.name == "B" {
            let floor = "BP01@2";
            let part = c
                .parts
                .products
                .get(floor)
                .context("Bodenplatte / Platea")?;
            let layers = &part.part.layers;
            ensure!(
                layers.len() == 6
                    && layers[2].material == "B"
                    && layers[2].mm == 250.
                    && layers[3..].iter().map(|q| q.mm).sum::<f64>() == 102.,
                "Aufbau / Stratigrafia"
            );
            let spec = cfg
                .audit
                .joints
                .rafts
                .get_mut(floor)
                .context("Sockel / Zoccolo")?;
            ensure!(
                spec.assumed
                    && spec.continuous
                    && spec.wall_support.is_none()
                    && spec.door_support.is_none(),
                "F2"
            );
            let trial = |name: &str, lambda: f64| Support {
                layer: 3,
                build: Support::signature(part),
                material: name.into(),
                lambda,
                source: "B · Rechenannahme / Ipotesi di calcolo".into(),
                assumed: true,
            };
            spec.wall_support = Some(trial("Wandblock / Blocco parete", 0.15));
            spec.door_support = Some(trial("Schwellenblock / Blocco soglia", 0.08));
            cfg.notes.push_str(concat!(
                " B · Ab Oberkante Stahlbeton B3 im 2D-Schnitt 102 mm Auflager statt Trittschalllage, Estrich und Fliesen.",
                " λ Wand 0,15 und Schwelle 0,08 W/(mK). Rein thermische Annahme. Lastabtrag, Abdichtung und Feuchteschutz offen. / ",
                "B · Nella sezione 2D appoggi di 102 mm sopra B3 al posto di materassino, massetto e ceramica. ",
                "λ parete 0,15 e soglia 0,08 W/(mK). Solo ipotesi termica. Da verificare carichi, impermeabilizzazione e umidità."
            ));
        }
        cfg.fields.insert(
            "Allg. Daten - dati generali!E13".into(),
            Input::Text(format!("KIONOV Hof Auflager {}", c.name)),
        );
    }
    Ok(())
}

/// Annex 11 drawing study. The levels are assumptions for a functional test.
/// No grant, certified wood quantities or construction approval are implied.
pub fn timber(source: &Path) -> Result<Study> {
    use bp::klimahaus::{
        derive_with,
        static137::{
            application::Code,
            review::{
                Bonus,
                timber::{self, Kind},
            },
        },
    };
    let mut study = details(source, true)?;
    study.project.name =
        "Haus am Hof · Holzbau, Flächenstudie / Casa al maso · Legno, superfici".into();
    for i in 0..study.project.cases.len() {
        let c = &study.project.cases[i];
        let b = c.name == "B";
        let cfg = c.kh_static.as_ref().context("KlimaHaus")?;
        let levels = timber::levels(&derive_with(&study.project, c, cfg)?);
        ensure!(
            levels.len() == 2
                && levels
                    .iter()
                    .all(|f| (f.area_m2 - 95.3296).abs() < 1e-6 && f.exterior),
            "Geschosse / Piani"
        );
        let name = c.name.clone();
        let cfg = study.project.cases[i]
            .kh_static
            .as_mut()
            .context("KlimaHaus")?;
        cfg.fields.insert(
            "Allg. Daten - dati generali!E13".into(),
            Input::Text(format!("KIONOV Hof Holz {name}")),
        );
        cfg.application.code = Some(Code::N3H);
        cfg.audit.legal.bonus = Bonus::Timber;
        ensure!(
            cfg.audit.wood_levels.is_empty()
                && ["wood_area", "wood_kg", "wood_region"]
                    .iter()
                    .all(|k| cfg.audit.value(k).is_none()),
            "Neue Annahmen erforderlich / Servono nuove ipotesi"
        );
        for (j, f) in levels.into_iter().enumerate() {
            if b || j == 1 {
                cfg.audit.wood_levels.insert(f.floor, f.choice(Kind::Above));
            }
        }
        cfg.notes.push_str(concat!(
            " Flächenstudie N3H. In B beide Geschosse oberirdisch angenommen, in A unteres Geschoss zur Prüfung offen. ",
            "Keine anrechenbare Holzmasse belegt. Gelände, Aufbauten, Bezugsfläche, Förderung und CO₂-Tool Wood offen.",
            " / Studio N3H. Per B si ipotizzano entrambi i piani fuori terra. Per A il piano inferiore resta da verificare. ",
            "Nessuna massa di legno documentata. Verificare terreno, stratigrafie, superficie, bonus e CO₂-Tool Wood."
        ));
    }
    study.preset()?;
    Ok(study)
}

/// Independent takeoff study for the local edition of CO₂-Tool Wood. The
/// mapping below applies to these exact demonstration assemblies only.
pub fn timber_amounts(source: &Path) -> Result<Study> {
    use bp::klimahaus::{
        derive_with,
        static137::review::timber::{
            self, Kind,
            wood::{Schedule, State, Treatment},
        },
    };
    let mut study = timber(source)?;
    study.project.name = "Haus am Hof · Holzmengen / Casa al maso · Quantità di legno".into();
    for i in 0..study.project.cases.len() {
        let c = &study.project.cases[i];
        let name = c.name.clone();
        let b = name == "B";
        let cfg = c.kh_static.as_ref().context("KlimaHaus")?;
        let floors = timber::levels(&derive_with(&study.project, c, cfg)?);
        let list = Schedule::gather(&study.project, c, &floors);
        ensure!(
            list.unassigned.is_empty() && list.lines.len() == if b { 75 } else { 71 },
            "Modell / Modello"
        );
        let cfg = study.project.cases[i]
            .kh_static
            .as_mut()
            .context("KlimaHaus")?;
        ensure!(cfg.audit.wood.is_empty(), "CO₂-Tool Wood");
        for floor in floors {
            cfg.audit
                .wood_levels
                .insert(floor.floor, floor.choice(Kind::Above));
        }
        let mut selected = 0;
        let mut pending = 0;
        for q in &list.lines {
            let triple = match (q.product.as_str(), q.layer, q.path, q.material.as_str()) {
                // KVH for the framing, wood fibre boards on the outside.
                ("AW02@1" | "AW05@1", 4, 2, "T") => Some((1, 1, 2)),
                ("AW02@1" | "AW05@1", 2, 1, "H") => Some((1, 5, 17)),
                ("IW01@1", 3, 2, "T") => Some((3, 1, 2)),
                // Flat roof model. Cross-laminated timber in the intermediate floor.
                ("GD02@2", 5, 1, "C") => Some((2, 2, 6)),
                ("DA02@2", 4, 2, "T") => Some((4, 1, 2)),
                ("DA02@2", 2, 1, "H") => Some((4, 5, 17)),
                // Type of board and role of the installation zone are unknown.
                ("AW02@1" | "AW05@1", 6, _, "T") | (_, _, _, "O") => {
                    pending += 1;
                    continue;
                }
                (
                    _,
                    _,
                    _,
                    "A" | "I" | "M" | "Z" | "K" | "P" | "V" | "B" | "X" | "D" | "E" | "L" | "S"
                    | "F" | "Y" | "R",
                ) => None,
                _ => anyhow::bail!("Bauteil prüfen / Verificare elemento · {}", q.key),
            };
            let decision = q.decide(triple.map(|(component, layer, material)| Treatment {
                component,
                layer,
                material,
                checked: true,
            }));
            ensure!(
                cfg.audit.wood.insert(q.key.clone(), decision).is_none(),
                "Position / Posizione"
            );
            if triple.is_some() {
                ensure!(
                    q.status(&cfg.audit.wood) == State::Selected,
                    "Zuordnung / Associazione"
                );
                selected += 1;
            }
        }
        ensure!(
            (selected, pending) == if b { (9, 6) } else { (6, 4) },
            "Holzmengen / Quantità"
        );
        cfg.fields.insert(
            "Allg. Daten - dati generali!E13".into(),
            Input::Text(format!("KIONOV Hof Menge {name}")),
        );
        let start = cfg.notes.find(" Flächenstudie N3H.").context("N3H")?;
        cfg.notes.truncate(start);
        cfg.notes.push_str(concat!(
            " Teilmengenstudie N3H. Beide Geschosse als oberirdisch angenommen. KVH für Wandständer und Dachbalken, Holzfaserplatten für H, Brettsperrholz für C. ",
            "Flachdach nach Modell. Installationsebene und nicht spezifizierte Platten offen. Parkett, Gipsfaser und übrige Materialien ausgenommen. ",
            "Keine Nachweise zu Holzmasse, Herkunft, Bezugsfläche, Ausführung oder Zertifizierung. ",
            "/ Studio parziale N3H. Entrambi i piani fuori terra per ipotesi. KVH per montanti e travi, pannelli in fibra di legno per H, X-Lam per C. ",
            "Tetto piano da modello. Vano impianti e pannelli generici da verificare. Parquet, gessofibra e altri materiali esclusi. ",
            "Massa, provenienza, superficie, esecuzione e certificazione prive di attestazione."
        ));
    }
    study.preset()?;
    Ok(study)
}
