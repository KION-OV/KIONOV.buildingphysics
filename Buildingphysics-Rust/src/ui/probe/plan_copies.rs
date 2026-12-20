//! Use the same example as the independent CLI and Plan codec check.
use super::*;
use crate::klimahaus::cad::series::{self, Format};
use std::path::PathBuf;

#[test]
#[ignore = "R Solar study and new output folder"]
fn klimahaus_137_plan_copies() -> Result<()> {
    let dir = PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    let home = PathBuf::from(std::env::var("KIONOV_BP_HOME")?);
    let input = PathBuf::from(std::env::var("KIONOV_KH_TEST_STUDY")?);
    let hash = store::file_hash(&input)?;
    let study = Study::open(&input)?;
    ensure!(
        study.project.sample && study.project.cases.len() == 2,
        "R Solar"
    );
    let before = store::fingerprint(&study.project);
    let native = series::preferred() == Format::Native;
    let title = |l: Lang| {
        if native {
            l.t(
                "Alle Pläne als .kplan speichern",
                "Salva tutte le tavole in .kplan",
            )
        } else {
            l.t(
                "Alle für KIONOV.plan speichern",
                "Salva tutto per KIONOV.plan",
            )
        }
    };
    std::fs::create_dir_all(&dir)?;
    let mut q = Rig::new(study);
    let dirty = q.app.dirty;
    q.app.study.lang = Lang::De;
    q.idle();
    q.nav(Page::Climate)?;
    q.click_label("Pläne")?;
    for l in [Lang::De, Lang::It] {
        q.app.study.lang = l;
        for (width, height) in [(1440, 900), (1280, 720), (720, 680), (660, 540)] {
            q.width = width;
            q.height = height;
            q.app.show_details = width < 900;
            q.idle();
            q.idle();
            ensure!(
                q.labels
                    .iter()
                    .any(|(t, p)| t == title(l) && p.y > 0. && p.y < height as f32 - 50.),
                "{} · {width} · {:?}",
                title(l),
                q.labels.iter().map(|(s, p)| (s, p.y)).collect::<Vec<_>>()
            );
            q.save(&dir, &format!("Arbeitskopien-{l:?}-{width}"))?;
        }
    }
    q.width = 1440;
    q.height = 900;
    q.app.show_details = false;
    q.app.study.lang = Lang::De;
    q.click_label(title(Lang::De))?;
    kh_wait_for(&mut q, "Ordner mit 185 Kopien öffnen", 150)?;
    ensure!(
        q.labels.iter().any(|(t, _)| t == "Planverzeichnis öffnen"),
        "Planverzeichnis"
    );
    q.save(&dir, "Gespeichert")?;
    q.app.study.lang = Lang::It;
    q.width = 660;
    q.height = 540;
    q.app.show_details = true;
    q.idle();
    q.idle();
    ensure!(
        q.labels
            .iter()
            .any(|(t, pos)| t == "Apri elenco tavole" && pos.y < 492.),
        "Elenco tavole"
    );
    q.save(&dir, "Salvato")?;
    let folders = std::fs::read_dir(home.join("KlimaHaus").join("Plaene"))?
        .collect::<std::io::Result<Vec<_>>>()?;
    ensure!(folders.len() == 1, "Ausgabe");
    let root = folders[0].path();
    let data: serde_json::Value =
        serde_json::from_slice(&store::read(&root.join("Planverzeichnis.json"), 16)?)?;
    ensure!(
        data["html_sha256"] == store::file_hash(&root.join("Planverzeichnis.html"))?,
        "HTML"
    );
    let pages = data["sheets"].as_array().context("Planverzeichnis")?;
    ensure!(pages.len() == 185 && data["approved"] == false, "185");
    for page in pages {
        let file = page["working_file"].as_str().context("Plan-ID")?;
        ensure!(
            file.ends_with(if native { ".kplan" } else { ".json" }) && root.join(file).is_file(),
            "{file}"
        );
    }
    ensure!(
        q.app.dirty == dirty
            && store::fingerprint(&q.app.study.project) == before
            && store::file_hash(&input)? == hash,
        "Projekt geändert"
    );
    println!("BP-WORK-PLANS-UI 185 native={native} OK");
    Ok(())
}
