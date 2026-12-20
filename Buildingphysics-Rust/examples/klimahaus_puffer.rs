//! Separate A.10 test. Both variants have a door and two unequal windows in
//! one partition. B also has the same declared Uw on one external window.
use anyhow::{Context, Result, ensure};
use kionov_buildingphysics::{klimahaus::static137::Settings, model::Opening, store, study::Study};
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
    study.project.name = "Haus am Hof · Pufferraum / Vano non riscaldato".into();
    study.records.clear();
    study.joint_runs.clear();
    for c in &mut study.project.cases {
        let declared = c.name == "B";
        ensure!(declared || c.name == "A", "A/B");
        let m = &mut c.model;
        let cold = m
            .zones
            .iter()
            .position(|v| v.id == "room/0/1-6-7-9/1")
            .context("R1")?;
        m.shell.levels = [("eg", 0., 3., 0.33), ("og", 3.33, 2.75, 0.33)]
            .into_iter()
            .map(
                |(id, z, clear, slab)| kionov_buildingphysics::library::joints::Storey {
                    id: id.into(),
                    name: id.into(),
                    z,
                    clear,
                    slab,
                    outline: vec![[0., 0.], [8., 0.], [8., 2.], [12., 2.], [12., 8.], [0., 8.]],
                },
            )
            .collect();
        m.shell.voids.insert(
            1,
            vec![vec![
                [10.09, 6.14],
                [11.21, 6.14],
                [11.21, 3.02],
                [10.09, 3.02],
            ]],
        );
        m.shell.boundary.unheated.insert(m.zones[cold].id.clone());
        m.zones[cold].name = "0.01 · Pufferraum / Vano non riscaldato".into();
        ensure!(!m.openings().any(|(_, o)| o.id >= 91), "IDs");
        let wall = m
            .faces
            .iter_mut()
            .find(|f| {
                f.wall == 7
                    && f.from == cold
                    && f.to.is_some()
                    && f.openings.iter().any(|o| o.id == 14)
            })
            .context("I-7 / T-14")?;
        let mut spec = c.parts.get("F-20").context("F-20")?.clone();
        if declared {
            spec.part.id = "FD01".into();
            spec.part.name = "Uw Beispiel / Uw esempio".into();
            spec.part.window.as_mut().context("F-20")?.declared_uw = Some(0.82);
            c.parts.set("F-20", &spec).map_err(anyhow::Error::msg)?;
        }
        for (id, x, width) in [(91, 0.45, 1.4), (92, 2.4, 0.8)] {
            let (mut a, mut b) = (wall.a, wall.b);
            ensure!(
                (a.x - 5.6).abs() < 1e-8 && b.x.abs() < 1e-8 && (a.y - b.y).abs() < 1e-8,
                "I-7"
            );
            a.x = x + width;
            b.x = x;
            let height = 1.2;
            let area = width * height;
            wall.openings.push(Opening {
                id,
                token: format!("item/{id}"),
                kind: "window".into(),
                a,
                b,
                sill: 0.9,
                height,
                area,
            });
            wall.opaque -= area;
            c.parts
                .set(&format!("F-{id}"), &spec)
                .map_err(anyhow::Error::msg)?;
        }
        let mut settings = Settings {
            example: true,
            north_confirmed: true,
            ..Default::default()
        };
        settings.notes="Prüffall A.10 mit R1 als unbeheiztem Raum. A verwendet Einzelwerte, B den fiktiven Uw von 0,82 für F-20, F-91 und F-92. / Prova A.10 con R1 non riscaldato, A con valori singoli e B con Uw ipotetico di 0,82 per F-20, F-91 e F-92.".into();
        m.fingerprint = store::fingerprint(&(&m.fingerprint, &m.shell.boundary, &m.faces));
        m.revision = "Puffer-1".into();
        c.kh_static = Some(settings);
    }
    // The companion CAD uses Y up. Source::check converts to the model frame.
    let book: serde_json::Value =
        serde_json::from_slice(include_bytes!("../fixtures/Haus-am-Hof-Geschosse.json"))?;
    let house = &book["house"];
    let raw = serde_json::to_vec(
        &serde_json::json!({"cad_ng":{"meta":{"uid":study.project.uid},"house":house}}),
    )?;
    kionov_buildingphysics::klimahaus::cad::attach(&mut study, &raw)?;
    study.save(&dest)
}
