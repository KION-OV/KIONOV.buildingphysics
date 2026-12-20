//! Rebuild the portable, synthetic example locally. The saved study has no
//! machine-specific link and does not change an existing file.
use anyhow::{Context, Result, ensure};
use kionov_buildingphysics::{
    library::components::*,
    model::Lang,
    study::{Method, Output, Study},
};
use std::path::PathBuf;
fn main() -> Result<()> {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .context("Neuen Zielordner angeben")?,
    );
    ensure!(!dir.exists(), "Ziel existiert / Cartella esistente");
    std::fs::create_dir_all(&dir)?;
    let mut study = Study::sample();
    study.project.uid = "DEMO-HUELLE-6".into();
    study.project.name = "Haus am Hof · Bauteile / Casa al maso · Elementi".into();
    let list = Catalogue::examples();
    for (index, c) in study.project.cases.iter_mut().enumerate() {
        let variant = index == 1;
        let mut b = Bindings::default();
        for (k, t) in c.model.inventory().0 {
            let id = match t.kind {
                Kind::Wall => match k.as_str() {
                    "W-1" if variant => "AW05",
                    "W-1" | "W-38" | "W-41" => "AW02",
                    "W-5" | "W-40" => "AW03",
                    _ => "AW01",
                },
                Kind::Partition => {
                    if k == "I-7" || k == "I-43" {
                        "IW02"
                    } else {
                        "IW01"
                    }
                }
                Kind::Roof => {
                    if variant {
                        "DA02"
                    } else {
                        "DA01"
                    }
                }
                Kind::Slab => {
                    if variant {
                        "GD02"
                    } else {
                        "GD01"
                    }
                }
                Kind::Floor => "BP01",
                Kind::Window => {
                    if k == "F-21" && variant {
                        "FE03"
                    } else if t.floor == 0 {
                        "FE01"
                    } else {
                        "FE02"
                    }
                }
                Kind::Door => {
                    if c.model
                        .openings()
                        .any(|(f, o)| f.outside() && door(o.id) == k)
                    {
                        "TE01"
                    } else {
                        "TI01"
                    }
                }
            };
            let spec = list
                .iter()
                .find(|p| p.part.id == id)
                .context("Typ / Tipo")?;
            b.set(&k, spec).map_err(anyhow::Error::msg)?;
        }
        c.set_parts(b)?;
        c.select_part("W-1")?;
        c.sound.flooring_db = 0.;
        c.sound.lining_db = 0.;
        c.sound.glass_db = 0.;
        c.detail.end_insulation_mm = 0.;
        c.sound.provenance =
            "Synthetische Raum- und Quelldaten / Dati sintetici del locale e delle sorgenti".into();
        c.require_envelope()?;
    }
    study.selected = 1;
    study.preset()?;
    let file = dir.join("Bauteile.kionovbp");
    study.save(&file)?;
    let check = Study::open(&file)?;
    for (i, c) in check.project.cases.iter().enumerate() {
        ensure!(
            c.parts.assignments.len() == c.model.inventory().0.len(),
            "Unvollständig"
        );
        for m in Method::LOCAL {
            let rec = check
                .active(m, i, check.zone)
                .context("Ergebnis / Risultato")?;
            if let Output::Heat(h) = &rec.result {
                println!(
                    "{}: {} · U={} · H={}",
                    c.name,
                    c.parts.assignments.len(),
                    h.u,
                    h.h
                );
            }
            if let Output::Sound(sound) = &rec.result {
                let band = &sound.bands[3];
                ensure!(
                    band.composite.is_some() && band.impact.is_some() && band.air.is_some(),
                    "Fehlender Übertragungsweg"
                );
            }
        }
    }
    for (name, l) in [("Deutsch", Lang::De), ("Italiano", Lang::It)] {
        kionov_buildingphysics::report::export(&check, &dir.join(name), l)?;
    }
    Ok(())
}
