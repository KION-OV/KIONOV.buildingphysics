//! Separate planning example with a measured-by-geometry water balance.
//! All product factors are hypothetical. Nothing here records evidence.
use super::super::{
    GENERAL, Input, OBJECT, Preset, VERSION,
    review::{Target, water},
};
use super::Study;
use anyhow::{Context, Result, ensure};

pub(super) fn add_inventory(study: &mut Study) -> Result<()> {
    let mut source: Preset = serde_json::from_slice(include_bytes!(
        "../../../../Beispiel/KlimaHaus-Grundstueck.json"
    ))?;
    ensure!(
        source.version == VERSION
            && source.project == study.project.uid
            && study.project.sample
            && study.project.cases.len() == 2,
        "Mustergrundstück / Lotto di esempio"
    );
    study.project.name = "Haus am Hof · Fachplanung Nature / Casa al maso · Progetto Nature".into();
    for c in &mut study.project.cases {
        let cfg = c.kh_static.as_mut().context("KlimaHaus")?;
        let data = source.variants.remove(&c.name).context("Nature")?;
        ensure!(
            cfg.example
                && data.example
                && cfg.reference.is_none()
                && cfg.audit.evidence.is_empty()
                && cfg.audit.facts.is_empty()
                && cfg.environment.is_empty()
                && cfg.parcel.is_none()
                && data.audit.target == Target::Nature
                && data.parcel.is_some(),
            "Beispiel prüfen / Verificare l'esempio"
        );
        cfg.parcel = data.parcel;
        cfg.audit.target = Target::Nature;
        cfg.audit.water = data.audit.water;
        // Never import certificates or the water_verified flag from a fixture.
        // Leave the actual building, costs, heat pump and PV layout untouched.
        for (addr, value) in data.fields {
            if addr.split_once('!').is_some_and(|(s, _)| s == water::SHEET) {
                ensure!(cfg.fields.insert(addr, value).is_none(), "Wasser / Acqua");
            }
        }
        cfg.fields.insert(format!("{OBJECT}!J8"), Input::Number(6.));
        cfg.fields.insert(
            format!("{GENERAL}!E13"),
            Input::Text(format!("KIONOV Hof Bilanz {}", c.name)),
        );
        // The B design has five revised assemblies. Only this synthetic sample
        // uses the same unit assumptions on both revisions. Quantities are
        // derived from the new layer thicknesses and the actual openings.
        for (key, mut entry) in data.environment {
            let (part, slot) = key.split_once('/').context("Produkt / Prodotto")?;
            let current = match (c.name.as_str(), part) {
                ("B", "BP01@1" | "DA02@1" | "FE01@1" | "FE02@1" | "FE03@1") => {
                    part.replace("@1", "@2")
                }
                _ => part.to_string(),
            };
            ensure!(
                c.parts.products.contains_key(&current)
                    && c.parts.assignments.values().any(|key| key == &current),
                "{current}"
            );
            entry.source = "Rechenbeispiel ohne EPD / Esempio di calcolo senza EPD".into();
            entry.validate()?;
            let id = format!("{current}/{slot}");
            ensure!(cfg.environment.insert(id.clone(), entry).is_none(), "{id}");
        }
        cfg.notes.push_str(concat!(
            " Nature · Grundstück 420 m², Dachprojektion aus dem Modell. Armaturen, Regenwasser und ",
            "Umweltwerte pro Einheit sind Rechenannahmen. Keine EPD oder Bestätigung. / ",
            "Nature · Lotto di 420 m², proiezione del tetto dal modello. Rubinetti, acqua piovana e ",
            "valori ambientali unitari ipotizzati. Nessuna EPD o attestazione."
        ));
        cfg.audit.validate()?;
    }
    Ok(())
}

/// Follow-up to the water and materials example. Keep the 14 modules in
/// place, including the clearances, and find a geometric extension
/// with the same placement algorithm used by the roof editor.
pub(super) fn revise_systems(study: &mut Study) -> Result<()> {
    use super::super::{COOL, solar};

    let [a, b] = study.project.cases.as_slice() else {
        anyhow::bail!("A / B")
    };
    ensure!(
        a.name == "A" && b.name == "B" && study.project.sample,
        "A / B"
    );
    let base = b.kh_static.as_ref().context("KlimaHaus")?;
    let unit = base.audit.mechanical.devices.get(&1).context("V1")?;
    let volume = unit.volume(b).context("V1")?;
    let layout = crate::klimahaus::derive(&study.project, b)?
        .solar
        .context("PV")?;
    let footprint = layout.footprint;
    let mut before = solar::Balance {
        pv: true,
        inputs: base
            .solar
            .inputs(footprint)?
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
        layout: Some(layout),
        ..Default::default()
    };
    before.requirement(true, 60., before.cell("G42"), footprint, false);
    let extension = before.extend(&base.solar, 0, 0, false)?;
    ensure!(
        unit.gross_flow == Some(160.)
            && unit.zones.len() == 9
            && (volume - 439.6031).abs() < 1e-6
            && extension.added == 1
            && (extension.kw - 6.).abs() < 1e-8,
        "Anlagenbeispiel / Esempio di impianti"
    );
    study.project.name = "Haus am Hof · Technik Nature / Casa al maso · Impianti Nature".into();
    for c in &mut study.project.cases {
        let cfg = c.kh_static.as_mut().context("KlimaHaus")?;
        ensure!(
            cfg.example && cfg.reference.is_none() && cfg.audit.evidence.is_empty(),
            "Beispiel / Esempio"
        );
        cfg.fields.insert(
            format!("{GENERAL}!E13"),
            Input::Text(format!("KIONOV Hof Technik {}", c.name)),
        );
        if c.name == "B" {
            // Fixed trial from the monthly balance with the Bozen station
            // and the higher airflow. This is not a sizing rule.
            cfg.audit
                .mechanical
                .devices
                .get_mut(&1)
                .context("V1")?
                .gross_flow = Some(176.);
            c.usage.air_change = 176. / volume;
            cfg.fields
                .insert(format!("{COOL}!J42"), Input::Number(2.07));
            cfg.solar = extension.survey.clone();
            cfg.solar.reference = concat!(
                "15 Module à 400 W. Bestehende Anordnung um ein Feld ergänzt. Abstände und Attika angenommen. / ",
                "15 moduli da 400 W. Un campo aggiunto alla disposizione esistente. Distanze e parapetto ipotizzati."
            ).into();
            cfg.notes = cfg
                .notes
                .replace("160 m³/h", "176 m³/h")
                .replace("5,6 kWp", "6,0 kWp");
            cfg.notes.push_str(concat!(
                " Rechenprobe mit der Station Bozen. 2,07 kW elektrisch aus der Maibilanz. ",
                "Keine Geräteauslegung. / Prova con la stazione di Bolzano. Dal bilancio di maggio si ricavano ",
                "2,07 kW elettrici. Non costituisce un dimensionamento."
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::HouseExample;
    use super::*;

    #[test]
    fn climate_examples_nature_systems_keep_the_envelope_and_extend_the_roof() -> Result<()> {
        let baseline = HouseExample::Balance.detached(None)?;
        let revised = HouseExample::NatureSystems.detached(None)?;
        assert_eq!(revised.records.len(), 10);
        assert!(revised.link.is_none());
        for (c, prior) in revised.project.cases.iter().zip(&baseline.project.cases) {
            assert_eq!(c.name, prior.name);
            let mut original = prior.clone();
            let src = original.kh_static.as_mut().unwrap();
            let cfg = c.kh_static.as_ref().unwrap();
            assert!(cfg.example && cfg.reference.is_none() && cfg.weather.is_none());
            assert!(!cfg.solar.confirmed && !cfg.surfaces_confirmed);
            assert!(cfg.audit.facts.is_empty() && cfg.audit.evidence.is_empty());
            src.fields.insert(
                format!("{GENERAL}!E13"),
                Input::Text(format!("KIONOV Hof Technik {}", c.name)),
            );
            if c.name == "A" {
                assert_eq!(
                    crate::store::fingerprint(c),
                    crate::store::fingerprint(&original)
                );
                continue;
            }
            assert_eq!(c.name, "B");
            let d = &cfg.audit.mechanical.devices[&1];
            let volume = d.volume(c).unwrap();
            assert!(d.zones.len() == 9 && (volume - 439.6031).abs() < 1e-6);
            assert!(175. / volume < 0.4 && 176. / volume >= 0.4);
            assert_eq!(d.gross_flow, Some(176.));
            assert_eq!(c.usage.air_change, 176. / volume);
            assert_eq!(c.usage.recovery, 0.7);
            assert_eq!(src.audit.mechanical.devices[&1].gross_flow, Some(160.));
            assert_eq!(
                cfg.fields["Kühlanlagen - Raffrescamento!J42"],
                Input::Number(2.07)
            );
            assert_eq!(cfg.solar.arrays.len(), 2);
            assert_eq!(cfg.solar.arrays[0], src.solar.arrays[0]);
            assert_eq!(cfg.solar.arrays[1].count(), 1);
            let layout = crate::klimahaus::derive(&revised.project, c)?
                .solar
                .unwrap();
            let old = crate::klimahaus::derive(&baseline.project, prior)?
                .solar
                .unwrap();
            assert_eq!(layout.fields[0], old.fields[0]);
            assert_eq!(layout.fields[1].kw, Some(0.4));
            assert_eq!(
                layout.fields[1].installation,
                crate::klimahaus::static137::review::Outcome::Met
            );
            assert!(cfg.notes.contains("176 m³/h") && !cfg.notes.contains("160 m³/h"));
            assert!(cfg.notes.contains("6,0 kWp") && !cfg.notes.contains("5,6 kWp"));
            assert!(cfg.notes.contains("2,07 kW"));
            // All other inputs (including ICC, water, costs and products)
            // stay at the same assumptions and keep their evidence status.
            src.audit.mechanical.devices.get_mut(&1).unwrap().gross_flow = Some(176.);
            src.fields.insert(
                "Kühlanlagen - Raffrescamento!J42".into(),
                Input::Number(2.07),
            );
            src.solar = cfg.solar.clone();
            src.notes = cfg.notes.clone();
            original.usage.air_change = 176. / volume;
            assert_eq!(
                crate::store::fingerprint(c),
                crate::store::fingerprint(&original)
            );
        }
        assert!(HouseExample::NatureSystems.from_study(revised).is_err());
        Ok(())
    }

    #[test]
    fn climate_examples_balance_keeps_the_design_and_has_no_certified_products() -> Result<()> {
        let design = HouseExample::Engineering.detached(None)?;
        let result = HouseExample::Balance.detached(None)?;
        assert_eq!(result.records.len(), 10);
        assert_eq!(result.selected, 1);
        assert_eq!(result.project.weather.hours.len(), 24);
        for (original, case) in design.project.cases.iter().zip(&result.project.cases) {
            assert_eq!(
                crate::store::fingerprint(&original.model),
                crate::store::fingerprint(&case.model)
            );
            assert_eq!(
                crate::store::fingerprint(&original.parts),
                crate::store::fingerprint(&case.parts)
            );
            let base = original.kh_static.as_ref().unwrap();
            let cfg = case.kh_static.as_ref().unwrap();
            assert!(cfg.example && cfg.reference.is_none() && cfg.weather.is_none());
            assert!(!cfg.surfaces_confirmed && !cfg.solar.confirmed);
            assert!(cfg.audit.facts.is_empty() && cfg.audit.evidence.is_empty());
            assert_eq!(cfg.audit.target, Target::Nature);
            assert_eq!(cfg.audit.water.fixtures.len(), 5);
            assert_eq!(cfg.parcel.as_ref().unwrap().auto_roof, Some(16));
            assert_eq!(cfg.solar, base.solar);
            assert_eq!(cfg.model_amounts, base.model_amounts);
            assert_eq!(
                cfg.environment.len(),
                if case.name == "A" { 34 } else { 45 }
            );
            assert!(
                cfg.environment
                    .values()
                    .all(|e| e.source.contains("ohne EPD"))
            );
            assert!(base.parcel.is_none() && base.environment.is_empty());
            for (addr, v) in &base.fields {
                if addr != &format!("{GENERAL}!E13") {
                    assert_eq!(cfg.fields.get(addr), Some(v), "{addr}");
                }
            }
            if case.name == "B" {
                assert!(cfg.environment.contains_key("DA02@2/material/M"));
                assert!(cfg.environment.contains_key("FE02@2/glass"));
                assert!(!cfg.environment.contains_key("DA02@1/material/M"));
            }
        }
        assert!(HouseExample::Balance.from_study(result).is_err());
        Ok(())
    }
}
