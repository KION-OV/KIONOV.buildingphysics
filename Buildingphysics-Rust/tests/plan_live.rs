use kionov_buildingphysics::{report, store, study::Study, ui::App};
use serde_json::json;
use std::{thread::sleep, time::Duration};
#[test]
fn live_revision() -> anyhow::Result<()> {
    let path = std::env::temp_dir().join(format!("plan-{}", store::unique()));
    std::fs::create_dir(&path)?;
    let cad = path.join("Haus.bp-plan.json");
    let mut src: serde_json::Value =
        serde_json::from_slice(include_bytes!("../fixtures/Plan-BZ-Synthetisch.json"))?;
    src["meta"] = json!({"uid":"local-test","project":"EG","code":"BP-2"});
    src["commit"] = json!({"number":1});
    std::fs::write(&cad, serde_json::to_vec(&src)?)?;
    let study = Study::open(&cad)?;
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, study, None);
    let tick = |app: &mut App| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1440., 900.),
                )),
                ..Default::default()
            },
            |ctx| app.paint(ctx),
        );
    };
    tick(&mut app);
    assert_eq!(app.study.project.name, "EG");
    app.study.project.cases[1].usage.occupancy = 7.;
    src["commit"]["number"] = json!(2);
    src["meta"]["project"] = json!("Neuer Plan");
    src["model"]["zones"][0]["name"] = json!("Leseraum");
    std::fs::write(&cad, serde_json::to_vec(&src)?)?;
    assert!(app.study.linked_ok().is_err());
    sleep(Duration::from_millis(2100));
    tick(&mut app);
    assert_eq!(app.study.project.name, "Neuer Plan");
    assert_eq!(app.study.project.cases[1].model.zones[0].name, "Leseraum");
    assert_eq!(app.study.project.cases[1].usage.occupancy, 7.);
    let bp = path.join("Pruefung.kionovbp");
    app.study.save(&bp)?;
    let original = std::fs::read(&cad)?;
    std::fs::write(&cad, b"{}")?;
    sleep(Duration::from_millis(2100));
    tick(&mut app);
    assert!(report::export(&app.study, &path.join("gesperrt"), app.study.lang).is_err());
    assert_eq!(app.study.project.name, "Neuer Plan");
    std::fs::write(&cad, original)?;
    sleep(Duration::from_millis(2100));
    tick(&mut app);
    app.study.linked_ok()?;
    assert_eq!(Study::open(&bp)?.link.unwrap().revision, 2);
    std::fs::remove_file(&cad)?;
    std::fs::remove_file(&bp)?;
    std::fs::remove_dir(&path)?;
    Ok(())
}
