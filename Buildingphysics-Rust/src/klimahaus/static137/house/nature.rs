//! Reproducible, detached CasaClima Nature and R studies. Only the two
//! demonstration variants are accepted. No private study or table is bundled.
use super::{bp, dach};
use anyhow::{Context, Result, ensure};
use bp::{
    klimahaus::static137::{
        self, AIR, GENERAL, Input, OBJECT, Preset, SOLAR,
        review::{Existing, Intervention, Legal, Target, air, generator::Stage, mechanical},
        solar,
    },
    study::Study,
};
use std::path::Path;

// New entries in the agency's list can move the same product. Bind the
// two checked operating points to each file, newest first for new examples.
const DECEMBER: &str = "df7f4e6ac2e005a703910633d18ab9695df07fcd5af9b3caa461d36ba630ab24";
const NOVEMBER: &str = "580c2562257315c70ab311d89058f4706353a3ca00e6b53166e3d78e20297911";
const LISTS: [&str; 2] = [DECEMBER, NOVEMBER];
pub(super) fn registered() -> Option<std::path::PathBuf> {
    LISTS
        .iter()
        .filter_map(|hash| mechanical::catalogue::file(hash).ok())
        .find(|p| p.is_file())
}

fn modules(b: bool) -> solar::Survey {
    let azimuth = if b { 90. } else { 0. };
    let pv = solar::Array {
        columns: 4,
        rows: if b { 2 } else { 3 },
        width: if b { 1.1 } else { 1. },
        length: if b { 2.5 } else { 1.25 },
        gap_x: 0.015,
        gap_y: 0.01,
        net_m2: if b { 2.75 } else { 1.25 },
        peak_w: Some(if b { 550. } else { 250. }),
        azimuth,
        tilt: 35.,
        flush: Some(true),
        ..Default::default()
    };
    let thermal = solar::Array {
        kind: solar::Kind::Thermal,
        columns: 2,
        rows: 1,
        width: 1.02,
        length: 2.25,
        gap_x: 0.02,
        net_m2: 2.2,
        peak_w: None,
        azimuth,
        tilt: 35.,
        flush: Some(true),
        ..Default::default()
    };
    solar::Survey{projected:true,confirmed:true,setback:0.02,
        reference:"Haus am Hof · Rechenbeispiel, Abstände und Produkte frei angenommen / Esempio con distanze e prodotti ipotizzati".into(),
        arrays:vec![pv,thermal],..Default::default()
    }
}

fn settings(renovation: bool) -> Result<Preset> {
    let mut preset: Preset = serde_json::from_slice(include_bytes!(
        "../../../../Beispiel/KlimaHaus-Wassermanagement.json"
    ))?;
    let mut prices: Preset =
        serde_json::from_slice(include_bytes!("../../../../Beispiel/KlimaHaus-Kosten.json"))?;
    let mut systems: Preset = serde_json::from_slice(include_bytes!(
        "../../../../Beispiel/KlimaHaus-Heizkessel.json"
    ))?;
    for (name, cfg) in &mut preset.variants {
        let b = name == "B";
        let mode = if renovation { "R" } else { "Nature" };
        cfg.fields.extend(
            prices
                .variants
                .remove(name)
                .context("Kosten / Costi")?
                .fields,
        );
        cfg.fields.retain(|key, _| {
            !key.starts_with(&format!("{SOLAR}!")) || key.ends_with("!L8") || key.ends_with("!L12")
        });
        cfg.solar = modules(b);
        cfg.fields.insert(format!("{OBJECT}!J8"), Input::Number(1.));
        cfg.fields.insert(format!("{OBJECT}!J6"), Input::Flag(!b));
        cfg.fields.insert(
            format!("{GENERAL}!E13"),
            Input::Text(format!("KIONOV Hof {mode} Solar {name}")),
        );
        cfg.notes
            .push_str(" Kostenannahmen für 30 Jahre. / Ipotesi economiche su 30 anni.");
        cfg.audit.legal = Legal {
            application: "2026-12-10".into(),
            intervention: if renovation {
                Intervention::First
            } else {
                Intervention::New
            },
            existing: if renovation {
                Existing::Before2005
            } else {
                Existing::Unspecified
            },
            ..Default::default()
        };
        if renovation {
            let system = systems
                .variants
                .remove(name)
                .context("Heizkessel / Caldaia")?;
            cfg.audit.target = Target::Renovation;
            cfg.audit.generators = system.audit.generators;
            cfg.fields.extend(system.fields);
            cfg.notes = format!("{} {}", system.notes, cfg.notes);
            let name = if b {
                "Pelletkessel / Caldaia a pellet"
            } else {
                "Bestandskessel / Caldaia esistente"
            };
            for sheet in ["Investition-Investimento", "Betrieb-Esercizio"] {
                cfg.fields
                    .insert(format!("{sheet}!E56"), Input::Text(name.into()));
            }
        }
        ensure!(
            cfg.example && cfg.reference.is_none() && cfg.audit.evidence.is_empty(),
            "Beispiel / Esempio"
        );
    }
    Ok(preset)
}

/// Use only rows where the reference is also a real laboratory operating point.
/// The floor area and volume are derived from the heated rooms in each variant.
pub(super) fn select_air(s: &mut Study, path: &Path) -> Result<()> {
    let list = mechanical::Catalogue::register_checked(path, Some(&LISTS))?;
    let hash = list.points.first().context("VMC")?.sha256.as_str();
    let first = match hash {
        DECEMBER => 35,
        NOVEMBER => 33,
        _ => anyhow::bail!("Geräteliste / Elenco VMC"),
    };
    for (i, c) in s.project.cases.iter_mut().enumerate() {
        let b = i == 1;
        let (row, model, flow, efficiency, reference, spi, latent) = if b {
            (first + 1, "LG 450 V", 315., 91., 450., 0.22, None)
        } else {
            (first, "LG 350 F", 245., 81., 350., 0.16, Some(69.))
        };
        let p = list
            .points
            .iter()
            .find(|p| p.row == row && p.position == 2 && p.kind == mechanical::Kind::Central)
            .context("Betriebspunkt / Punto di prova")?;
        ensure!(
            p.sha256 == hash
                && p.title.ends_with(model)
                && p.specific == spi
                && p.latent == latent
                && p.flow == Some(flow)
                && p.maximum == Some(reference)
                && p.reference == flow
                && p.recovery == Some(efficiency),
            "Geräteliste und Prüfpunkt / Elenco e punto di prova"
        );
        let ids = c
            .model
            .zones
            .iter()
            .enumerate()
            .filter(|(index, _)| static137::review::daylight::heated(c, *index))
            .map(|(_, z)| z.id.clone())
            .collect::<std::collections::BTreeSet<_>>();
        let vol = c
            .model
            .zones
            .iter()
            .filter(|z| ids.contains(&z.id))
            .map(|z| z.volume)
            .sum::<f64>();
        ensure!(
            ids.len() == 9 && vol > 0. && vol.is_finite(),
            "Beheizte Zonen / Zone riscaldate"
        );
        // Keep the comparison at the selected operating point. The base B
        // demonstration has an extra night rate of 1.5 air changes per hour.
        c.usage.night_air = 0.;
        c.usage.air_change = flow / vol;
        c.usage.recovery = efficiency / 100.;
        let cfg = c.kh_static.as_mut().context("Nature")?;
        cfg.station(2, 0, 9, Some(0.))?;
        cfg.fields
            .insert(format!("{OBJECT}!J6"), Input::Flag(false));
        cfg.fields.insert(
            format!("{GENERAL}!E13"),
            Input::Text(format!("KIONOV Hof Nature Luft {}", c.name)),
        );
        cfg.fields.insert(format!("{AIR}!D12"), Input::Number(1.));
        let a = &mut cfg.audit;
        a.radon.municipality = Some(8);
        a.radon.contact = Some(static137::review::radon::at_ground(&c.model));
        a.measures.insert("apartments".into(), 1.);
        a.indoor.units = vec![air::Unit {
            id: 1,
            name: "Wohnen / Abitazione".into(),
            zones: ids.clone(),
            route: air::Route::Mechanical,
            supply: [(1, flow)].into_iter().collect(),
            ..Default::default()
        }];
        a.mechanical.equipped = Some(1);
        a.mechanical.all_building = Some(true);
        a.mechanical.devices.insert(
            1,
            mechanical::Unit {
                kind: mechanical::Kind::Central,
                source: mechanical::Source::Catalogue,
                point: Some(p.clone()),
                stage: Stage::Installed,
                hours: mechanical::Hours::Normal,
                enthalpy: Some(!b),
                gross_flow: Some(flow),
                zones: ids,
                ..Default::default()
            },
        );
        cfg.notes.push_str(&format!(
           " Eine private Wohnung in Bozen. Zentrale Lüftung mit {flow} m³/h für neun Räume, 24 h, Wärmerückgewinnung {efficiency} %. Bozen 021008 und Erdkontakt gemäß Beispielmodell. Keine zusätzliche Nachtlüftung. Gerätewahl nur zum Rechnen. / Un alloggio privato a Bolzano. VMC centralizzata da {flow} m³/h per nove locali, 24 ore, recupero {efficiency} %. Bolzano 021008 e contatto con il terreno come nel modello. Nessuna ventilazione notturna aggiuntiva. Unità scelta solo per la prova."));
        cfg.audit.validate()?;
    }
    Ok(())
}

/// Keep the data sources identical to the separate R Solar study. Only the
/// ground row and assumed installation details come from the F2 sample.
fn with_raft(mut s: Preset) -> Result<Preset> {
    use crate::klimahaus::geometry::Foundation;
    let mut source: Preset =
        serde_json::from_slice(include_bytes!("../../../../Beispiel/KlimaHaus-Sockel.json"))?;
    ensure!(
        source.project == s.project
            && source.version == static137::VERSION
            && source.variants.keys().eq(s.variants.keys()),
        "Sockelbeispiel / Esempio del basamento"
    );
    for (name, cfg) in &mut s.variants {
        let data = source.variants.remove(name).context("F2")?;
        let mut joints = data.audit.joints;
        ensure!(
            cfg.example
                && data.example
                && cfg.reference.is_none()
                && data.reference.is_none()
                && cfg.audit.target == Target::Renovation
                && cfg.audit.joints.empty()
                && cfg.types.is_empty()
                && cfg.gauge == data.gauge
                && cfg.gauge.is_some_and(|g| g.foundation == Foundation::Raft)
                && data.types.len() == 1
                && data.types.get("BP01@1") == Some(&11)
                && joints.rafts.len() == 1
                && joints
                    .rafts
                    .get("BP01@1")
                    .is_some_and(|r| r.assumed && r.row == 14)
                && joints.installation.len() == 7
                && joints.installation.values().all(|v| v.assumed)
                && joints.types.is_empty()
                && joints.places.is_empty()
                && joints.terminals.is_empty()
                && data.audit.evidence.is_empty(),
            "Nur Einbauannahmen / Solo ipotesi di posa"
        );
        for (addr, value) in data.fields {
            ensure!(
                addr.split_once('!')
                    .is_some_and(|(sheet, _)| sheet == static137::ground::SHEET)
                    && cfg.fields.insert(addr, value).is_none(),
                "Erdreich / Terreno"
            );
        }
        cfg.fields.insert(
            format!("{GENERAL}!E13"),
            Input::Text(format!("KIONOV Hof R A11 {name}")),
        );
        cfg.types = data.types;
        joints.conservative = true;
        cfg.audit.joints = joints;
        cfg.notes.push(' ');
        cfg.notes.push_str(&data.notes);
        cfg.notes.push_str(" Erdreich mit 2 W/(mK) und 2 MJ/(m³K). Grundwasser bei 40 m. / Terreno con 2 W/(mK) e 2 MJ/(m³K). Falda a 40 m.");
        if name == "B" {
            cfg.notes.push_str(" Senkrechte Randdämmung 80 mm bis 800 mm Tiefe. / Isolamento perimetrale verticale da 80 mm fino a 800 mm di profondità.");
        }
        cfg.notes.push_str(" A.11 · ψ = 1 W/(mK) ohne Abzüge. Oberflächentemperaturen offen. / A.11 · ψ = 1 W/(mK) senza detrazioni. Temperature superficiali da verificare.");
    }
    Ok(s)
}

pub(super) fn build(base: Study, example: &super::HouseExample) -> Result<Study> {
    use super::HouseExample::*;
    let (mode, renovation) = match example {
        CasaClimaR => ("KlimaHaus R", true),
        CasaClimaRA11 => ("KlimaHaus R · F2 · A.11", true),
        Ventilation(_) => ("Nature · VMC", false),
        Nature => ("Nature", false),
        _ => anyhow::bail!("Nature / KlimaHaus R"),
    };
    let mut study = dach::build_from(base, 35., true)?;
    study.project.name = format!("Haus am Hof · {mode}");
    if renovation {
        study.project.site.kind = "renovation".into();
    }
    let mut preset = settings(renovation)?;
    if matches!(example, CasaClimaRA11) {
        preset = with_raft(preset)?;
    }
    static137::apply(&mut study, &serde_json::to_vec(&preset)?)?;
    Ok(study)
}

pub(super) fn ownership(study: &mut Study) -> Result<()> {
    for c in &mut study.project.cases {
        let s = c.kh_static.as_mut().context("KlimaHaus")?;
        s.notes.push_str(if c.name == "A" {
            " A · Öffentliche Nutzung als Annahme. / A · Uso pubblico ipotizzato."
        } else {
            " B · Private Nutzung als Annahme. / B · Uso privato ipotizzato."
        });
    }
    Ok(())
}
