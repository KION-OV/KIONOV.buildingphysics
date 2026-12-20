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

#[cfg(test)]
mod tests {
    use super::super::HouseExample;
    use super::*;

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
