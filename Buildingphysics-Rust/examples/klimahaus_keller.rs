//! Separate, synthetic basement study. The input file is only read.
use anyhow::{Context, Result, ensure};
use kionov_buildingphysics::{
    klimahaus::{
        geometry::{Foundation, Gauge},
        static137::{Settings, ground::SHEET},
    },
    store,
    study::Study,
};
use std::path::PathBuf;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let source = PathBuf::from(args.next().context("Quelle / Origine")?);
    let dest = PathBuf::from(args.next().context("Neues Ziel / Nuovo file")?);
    ensure!(
        !dest.exists() && args.next().is_none(),
        "Neues Ziel / Nuovo file"
    );
    let mut study = Study::open(&source)?;
    ensure!(
        study.project.uid == "DEMO-HUELLE-6" && study.project.sample,
        "Haus am Hof"
    );
    study.project.name = "Haus am Hof · Keller / Interrato".into();
    study.records.clear();
    study.joint_runs.clear();
    for c in &mut study.project.cases {
        let warm = c.name == "A";
        ensure!(warm || c.name == "B", "A/B");
        let m = &mut c.model;
        // The modified model has no CAD stair. Close the original opening
        // in the upper room and adjust both deck surfaces and air volume.
        let lower = m
            .zones
            .iter()
            .position(|v| v.id == "room/0/3-4-5-6-7-8-10-12/1")
            .context("R3")?;
        let upper = m
            .zones
            .iter()
            .position(|v| v.id == "room/1/39-40-41-42-43-44-46-48/1")
            .context("R8")?;
        let area = m.zones[lower].area;
        ensure!(
            (area - m.zones[upper].area - 3.4944).abs() < 1e-6,
            "Treppe / Scala"
        );
        m.zones[upper].area = area;
        m.zones[upper].volume = area * m.zones[upper].height;
        for d in &mut m.horizontal {
            if d.from == upper || d.to == Some(upper) {
                d.area = area;
            }
        }
        m.shell.ground = 1;
        m.shell.levels = [("k", 0., 3., 0.33), ("eg", 3.33, 2.75, 0.36)]
            .into_iter()
            .map(
                |(id, z, clear, slab)| kionov_buildingphysics::library::joints::Storey {
                    id: id.into(),
                    name: id.into(),
                    z,
                    clear,
                    slab,
                    outline: vec![[-0.18, -0.18], [12.18, -0.18], [12.18, 8.18], [-0.18, 8.18]],
                },
            )
            .collect();
        let mut settings = Settings {
            example: true,
            gauge: Some(Gauge {
                foundation: Foundation::Raft,
                ..Default::default()
            }),
            north_confirmed: true,
            ..Default::default()
        };
        settings.audit.joints.conservative = true;
        settings.notes=if warm{
            "Prüffall mit beheiztem Untergeschoss. Geschlossene Kellerwände, geschlossene Decke und Beispielwerte für Boden, Wand und Grundwasser. / Piano interrato riscaldato. Pareti e solaio chiusi e ipotesi per terreno, parete e falda."
        }else{
            "Prüffall mit unbeheiztem Untergeschoss. Geschlossene Kellerwände, geschlossene Decke und Beispielwerte für Boden, Wand, Luftwechsel und Grundwasser. / Piano interrato non riscaldato. Pareti e solaio chiusi e ipotesi per terreno, parete, ricambio e falda."
        }.into();
        for f in &mut m.faces {
            if m.zones[f.from].floor != 0 || f.to.is_some() {
                continue;
            }
            for o in f.openings.drain(..) {
                c.parts.assignments.remove(&format!(
                    "{}-{}",
                    if o.window() { "F" } else { "T" },
                    o.id
                ));
            }
            f.opaque = f.gross;
            c.parts
                .assignments
                .insert(format!("W-{}", f.wall), "AW01@1".into());
            m.shell.boundary.buried.insert(f.wall);
        }
        c.parts.prune();
        let mut values = vec![("G6", 2.), ("G7", 2.), ("G9", 12.), ("G10", 0.)];
        if warm {
            settings.types.insert("AW01@1/Buried".into(), 9);
            settings.types.insert("BP01@1".into(), 11);
            values.extend([("E24", 3.), ("H24", 0.)]);
        } else {
            for z in m.zones.iter().filter(|z| z.floor == 0) {
                m.shell.boundary.unheated.insert(z.id.clone());
            }
            settings.types.insert("GD02@1/Below".into(), 11);
            values.extend([
                ("D29", 0.4),
                ("F29", 2.5),
                ("G29", 0.30),
                ("H29", 0.5),
                ("I29", 0.33),
                ("J29", 0.38),
            ]);
        }
        for (addr, v) in values {
            settings.fields.insert(format!("{SHEET}!{addr}"), v.into());
        }
        m.fingerprint = store::fingerprint(&(&m.fingerprint, &m.shell.boundary, &m.faces));
        m.revision = "Keller-2".into();
        c.select_part("W-1")?;
        c.kh_static = Some(settings);
    }
    study.save(&dest)
}
