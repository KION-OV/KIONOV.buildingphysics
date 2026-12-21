use super::*;

#[test]
#[ignore = "local ProCasaClima template, Bolzano station and test weather series"]
fn klimahaus_137_utc_sample_picker() -> Result<()> {
    use crate::klimahaus::static137::HouseExample;
    let series = std::path::PathBuf::from(std::env::var("KIONOV_KH_WEATHER_CSV")?);
    let pin = store::file_hash(&series)?;
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    let day = std::path::Path::new("fixtures/Bozen-24h.csv");
    for (l, tag, w, h, year, count) in [
        (Lang::De, "DE", 1440, 980, 2024, 8784),
        (Lang::It, "IT", 660, 620, 2025, 8760),
    ] {
        let mut study = Study::open(Path::new("Beispiel/Bauteile.kionovbp"))?;
        study.lang = l;
        let old = store::fingerprint(&study.project);
        let mut q = Rig::new(study);
        q.width = w;
        q.height = h;
        q.idle();
        let click = |q: &mut Rig, t: &str| -> Result<()> {
            q.click_label(t)?;
            q.idle();
            q.idle();
            Ok(())
        };
        q.key(Key::O, true);
        click(&mut q, l.t("KlimaHaus-Beispiele", "Esempi CasaClima"))?;
        click(&mut q, l.t("Planungsstudien", "Studi di progetto"))?;
        click(&mut q, l.t("Wetterjahr", "Anno meteo"))?;
        let read = l.t("CSV prüfen", "Verifica CSV");
        q.app.filename = day.display().to_string();
        click(&mut q, read)?;
        let start = std::time::Instant::now();
        while q.app.problem.is_empty() {
            q.idle();
            ensure!(start.elapsed().as_secs() < 5, "short CSV");
            std::thread::sleep(std::time::Duration::from_millis(32));
        }
        ensure!(
            q.app.dialog == Some(Dialog::ClimateSamples)
                && store::fingerprint(&q.app.study.project) == old
        );
        ensure!(
            q.app
                .problem
                .contains(l.t("Kein vollständiges UTC-Jahr", "Nessun anno UTC completo")),
            "{}",
            q.app.problem
        );
        q.idle();
        q.idle();
        q.save(&dir, &format!("Jahr-{tag}-Fehler"))?;
        q.app.filename = series.display().to_string();
        click(&mut q, read)?;
        let requested = format!("{year} · {count} h");
        kh_wait_for(&mut q, &requested, 30)?;
        ensure!(q.app.problem.is_empty(), "{}", q.app.problem);
        q.save(&dir, &format!("Jahr-{tag}-Auswahl"))?;
        click(&mut q, &requested)?;
        ensure!(store::fingerprint(&q.app.study.project) == old);
        ensure!(
            q.labels
                .iter()
                .any(|(s, _)| s.contains(&year.to_string()) && s.contains("CSV"))
        );
        q.save(&dir, &format!("Jahr-{tag}-Studien"))?;
        click(
            &mut q,
            l.t("Entwurf mit Sonnenschutz", "Progetto con schermature"),
        )?;
        let timer = std::time::Instant::now();
        while q.app.dialog == Some(Dialog::ClimateSamples) {
            q.idle();
            ensure!(q.app.problem.is_empty(), "{}", q.app.problem);
            ensure!(timer.elapsed().as_secs() < 160, "example");
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        let s = &q.app.study;
        ensure!(q.app.path.is_none() && s.selected == 1);
        ensure!(HouseExample::weather_year(&s.project) == Some(year));
        ensure!(s.project.weather.hours.len() == count);
        ensure!(s.project.weather.source == "Serie Bozen.csv");
        ensure!(
            s.project
                .weather
                .hours
                .iter()
                .all(|h| h.t == (year - 2014) as f64)
        );
        for c in &s.project.cases {
            let cfg = c.kh_static.as_ref().context("KlimaHaus")?;
            ensure!(cfg.weather.as_ref().is_some_and(|s| s.station == "Bolzano"));
        }
        let results = s
            .records
            .iter()
            .filter_map(|r| {
                if let crate::study::Output::Energy(e) = &r.result {
                    Some(e.hours)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        ensure!(results == [count, count]);
        ensure!(store::file_hash(&series)? == pin);
        kh_wait_for(&mut q, l.t("Rechenklasse", "Classe di calcolo"), 160)?;
        q.save(&dir, &format!("Jahr-{tag}-Bilanz"))?;
    }
    Ok(())
}
