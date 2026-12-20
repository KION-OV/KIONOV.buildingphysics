//! Material study for the two historical form workflows. Start only from
//! the generated annual Haus am Hof and save to a new file.
use anyhow::{Context, Result, ensure};
use kionov_buildingphysics::{
    klimahaus::static137,
    library::components::{Ply, Spec},
    study::Study,
};
use std::path::PathBuf;
fn opaque(mut original: Spec, id: &str, name: &str, layers: &[(&str, f64)]) -> Spec {
    original.part.id = id.to_owned();
    original.part.name = name.to_owned();
    original.part.layers = layers
        .iter()
        .map(|(key, mm)| Ply {
            material: (*key).into(),
            mm: *mm,
            parallel: None,
        })
        .collect();
    original
        .materials
        .retain(|key, _| layers.iter().any(|(v, _)| key == v));
    original
}
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let input = PathBuf::from(args.next().context("Haus am Hof")?);
    let target = PathBuf::from(args.next().context("Ziel / Destinazione")?);
    ensure!(
        args.next().is_none() && !target.exists(),
        "Neues Ziel / Nuovo file"
    );
    let mut study = Study::open(&input)?;
    ensure!(
        study.project.sample
            && study.project.uid == "DEMO-HUELLE-6"
            && study.project.cases.len() == 2
            && study.project.weather.hours.len() == 8760,
        "Haus am Hof"
    );
    study.records.clear();
    study.joint_runs.clear();
    study.project.name = "Haus am Hof · Bestand / Esistente".into();
    for c in &mut study.project.cases {
        ensure!(
            matches!(c.name.as_str(), "A" | "B") && c.kh_static.is_none(),
            "Unveränderte Jahresstudie / Studio annuale originale"
        );
        let mut parts = c.parts.clone();
        let old = c.name == "A";
        let get = |id: &str| {
            c.parts
                .products
                .get(id)
                .cloned()
                .with_context(|| id.to_owned())
        };
        if old {
            let mut wall = opaque(
                get("AW01@1")?,
                "AW74",
                "Ziegel 1974 / Laterizio 1974",
                &[("A", 10.), ("Z", 335.), ("I", 15.)],
            );
            let brick = wall.materials.get_mut("Z").context("Z")?;
            brick.lambda = 0.68;
            brick.rho = 1500.;
            let roof = opaque(
                get("DA01@1")?,
                "DA74",
                "Flachdach 1974 / Tetto piano 1974",
                &[("R", 45.), ("D", 5.), ("B", 295.), ("I", 15.)],
            );
            let floor = opaque(
                get("BP01@1")?,
                "BP74",
                "Bodenplatte 1974 / Platea 1974",
                &[("D", 4.), ("B", 250.), ("S", 65.), ("E", 12.)],
            );
            let slab = opaque(
                get("GD01@1")?,
                "GD74",
                "Decke 1974 / Solaio 1974",
                &[("F", 15.), ("S", 60.), ("B", 240.), ("I", 15.)],
            );
            let mut win = get("FE01@1")?;
            win.part.id = "FE74".into();
            win.part.name = "Einfachglas 1974 / Vetro singolo 1974".into();
            let w = win.part.window.as_mut().context("FE01")?;
            w.ug = 5.8;
            w.uf = 2.2;
            w.g = 0.85;
            w.tau = 0.9;
            w.frame_mm = 80.;
            w.edge_psi = 0.;
            let mut door = get("TE01@1")?;
            door.part.id = "TE74".into();
            door.part.ud = Some(3.);
            door.part.name = "Eingangstür 1974 / Portoncino 1974".into();
            for (key, source) in &c.parts.assignments {
                let value = match source.as_str() {
                    "AW01@1" | "AW02@1" | "AW03@1" => &wall,
                    "DA01@1" => &roof,
                    "BP01@1" => &floor,
                    "GD01@1" => &slab,
                    "FE01@1" | "FE02@1" => &win,
                    "TE01@1" => &door,
                    _ => continue,
                };
                parts.set(key, value).map_err(anyhow::Error::msg)?;
            }
        } else {
            let mut slab = get("GD02@1")?;
            slab.part.id = "GD09".into();
            slab.part.name = "Decke 2009 / Solaio 2009".into();
            slab.part
                .layers
                .iter_mut()
                .find(|q| q.material == "S")
                .context("S")?
                .mm = 55.;
            for (key, source) in &c.parts.assignments {
                if source == "GD02@1" {
                    parts.set(key, &slab).map_err(anyhow::Error::msg)?;
                }
            }
        }
        parts.prune();
        c.set_parts(parts)?;
        c.verify_parts()?;
    }
    static137::apply(
        &mut study,
        include_bytes!("../Beispiel/KlimaHaus-Bestand-Verfahren.json"),
    )?;
    study.save(&target)
}
