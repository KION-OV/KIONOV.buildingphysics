//! Exercise the annual station selection on the real climate page.
use super::*;

fn reveal(q: &mut Rig, label: &str) -> Result<()> {
    for _ in 0..14 {
        q.idle();
        let limit = q.height as f32 - 86.;
        let pos = q
            .labels
            .iter()
            .find(|(t, _)| t.trim() == label)
            .map(|p| p.1);
        if pos.is_some_and(|p| p.x > 0. && p.x < q.width as f32 && p.y > 112. && p.y < limit) {
            return Ok(());
        }
        let dy = if pos.is_some_and(|p| p.y <= 112.) {
            185.
        } else {
            -185.
        };
        let x = (q.width as f32 * 0.50).min(655.);
        kh_scroll(q, x, limit - 110., dy);
    }
    anyhow::bail!(
        "Control {label} · {:?}",
        q.labels.iter().map(|(v, _)| v).collect::<Vec<_>>()
    )
}

#[test]
#[ignore = "local synthetic Entwurf, original ProCasaClima 1.3.7 and Bolzano station"]
fn klimahaus_137_station_selection() -> Result<()> {
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let path = Path::new(&source);
    let pin = store::file_hash(path)?;
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    for (l, tag, w, h) in [(Lang::De, "DE", 1440, 980), (Lang::It, "IT", 720, 780)] {
        let mut study = Study::open(path)?;
        ensure!(
            study.project.sample && study.project.cases.len() == 2,
            "Entwurf A+B"
        );
        study.selected = 0;
        study.lang = Lang::De;
        let old = study.project.cases[0].kh_static.clone();
        let other = study.project.cases[1].kh_static.clone();
        ensure!(
            old.as_ref().and_then(|v| v.weather.as_ref()).is_none(),
            "Template"
        );
        let mut q = Rig::new(study);
        q.width = w;
        q.height = h;
        q.idle();
        q.nav(Page::Climate)?;
        kh_wait_for(&mut q, "Rechenklasse", 130)?;
        q.app.study.lang = l;
        q.idle();
        q.idle();
        let select = l.t(
            "Klimastation wählen · Vorlagenwerte aktiv",
            "Scegli stazione · dati del modello attivi",
        );
        let load = l.t(
            "Klimadatei der Station laden",
            "Carica il file della stazione",
        );
        let check = l.t(
            "Station und Datei erneut prüfen",
            "Verifica di nuovo stazione e file",
        );
        let reset = l.t(
            "Vorlagenwerte für Kontrollrechnung",
            "Dati del modello per il calcolo di controllo",
        );
        let apply = l.t("Übernehmen und berechnen", "Applica e calcola");
        q.save(&dir, &format!("Start-{tag}"))?;
        reveal(&mut q, select)?;
        q.click_label(select)?;
        kh_wait_for(
            &mut q,
            l.t(
                "Klimastandort in Italien suchen",
                "Cerca località climatica in Italia",
            ),
            50,
        )?;
        q.save(&dir, &format!("Ort-{tag}"))?;
        reveal(&mut q, load)?;
        q.save(&dir, &format!("Vorlage-{tag}"))?;
        q.click_label(load)?;
        kh_wait_for(&mut q, check, 35)?;
        reveal(&mut q, reset)?;
        ensure!(q.app.study.case().kh_static == old, "draft only");
        q.click_label(reset)?;
        kh_wait_for(&mut q, load, 15)?;
        reveal(&mut q, load)?;
        q.click_label(load)?;
        kh_wait_for(&mut q, check, 35)?;
        reveal(&mut q, check)?;
        q.save(&dir, &format!("Klima-{tag}"))?;
        ensure!(q.app.study.case().kh_static == old, "draft only");
        if !q.labels.iter().any(|(s, _)| s == apply) {
            q.click_label(l.t("Eigenschaften", "Proprietà"))?;
        }
        kh_wait_for(&mut q, apply, 20)?;
        q.click_label(apply)?;
        q.idle();
        q.idle();
        let s = q
            .app
            .study
            .case()
            .kh_static
            .as_ref()
            .and_then(|cfg| cfg.weather.as_ref())
            .context("Station")?;
        ensure!(s.station == "Bolzano" && s.sha256.len() == 64, "Bolzano");
        ensure!(q.app.study.project.cases[1].kh_static == other, "Variant B");
        ensure!(store::file_hash(path)? == pin, "source untouched");
        eprintln!("BP-STATION-UI {tag} {w} {h} OK");
    }
    Ok(())
}

#[test]
#[ignore = "UI · synthetic projects with both station files and a complete local weather year"]
fn klimahaus_137_design_examples_and_cooling() -> Result<()> {
    let source = std::path::PathBuf::from(std::env::var("KIONOV_KH_RESIDENTIAL_BASE")?);
    let pin = store::file_hash(&source)?;
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    for (l, tag, w, h, full) in [
        (Lang::De, "DE", 1440, 980, false),
        (Lang::It, "IT", 720, 780, true),
    ] {
        let mut study = Study::open(&source)?;
        let weather = study.project.weather.digest.clone();
        ensure!(study.project.weather.hours.len() == 8760);
        study.lang = l;
        let mut q = Rig::new(study);
        q.width = w;
        q.height = h;
        q.app.path = Some(source.clone());
        q.idle();
        q.key(Key::O, true);
        q.click_label(l.t("KlimaHaus-Beispiele", "Esempi CasaClima"))?;
        q.idle();
        q.save(&dir, &format!("Beispiele-{tag}"))?;
        q.click_label(l.t("Planungsstudien", "Studi di progetto"))?;
        q.idle();
        q.idle();
        q.save(&dir, &format!("Studien-{tag}"))?;
        let title = if full {
            l.t(
                "Fachplanung mit Nature und Wasser",
                "Progetto con Nature e acqua",
            )
        } else {
            l.t("Entwurf mit Sonnenschutz", "Progetto con schermature")
        };
        q.click_label(title)?;
        let timer = std::time::Instant::now();
        while q.app.dialog == Some(Dialog::ClimateSamples) {
            q.idle();
            ensure!(q.app.problem.is_empty(), "{}", q.app.problem);
            ensure!(timer.elapsed().as_secs() < 150, "Beispiel / Esempio");
            std::thread::sleep(std::time::Duration::from_millis(32));
        }
        ensure!(q.app.path.is_none() && q.app.study.selected == 1);
        ensure!(q.app.study.project.weather.digest == weather);
        for c in &q.app.study.project.cases {
            let cfg = c.kh_static.as_ref().context("KlimaHaus")?;
            ensure!(cfg.example && cfg.reference.is_none() && cfg.audit.facts.is_empty());
            ensure!(
                cfg.weather.as_ref().is_some_and(|s| s.station == "Bolzano"),
                "Station"
            );
            ensure!(cfg.parcel.is_some() == full);
        }
        let notice = l.t(
            "Ungedeckter Kühlbedarf · Mai · 42,58 kWh",
            "Freddo non coperto · Maggio · 42,58 kWh",
        );
        kh_wait_for(&mut q, notice, 160)?;
        q.save(&dir, &format!("Bilanz-{tag}"))?;
        if full {
            q.width = 660;
            q.height = 540;
            q.idle();
            q.idle();
            q.save(&dir, &format!("Klein-{tag}"))?;
            reveal(&mut q, l.t("Kennwert", "Indicatore"))?;
            q.save(&dir, &format!("Tabelle-{tag}"))?;
            let score = l.t(
                "Nature · ICC 514 > 250 Punkte · Vorprüfung",
                "Nature · ICC 514 > 250 punti · Verifica preliminare",
            );
            for _ in 0..6 {
                kh_scroll(&mut q, 340., 360., 215.);
            }
            q.width = w;
            q.height = h;
            q.idle();
            q.idle();
            reveal(&mut q, score)?;
            q.click_label(score)?;
            kh_wait_for(
                &mut q,
                l.t(
                    "Nature-Punkte über 100 Jahre",
                    "Punteggio Nature su 100 anni",
                ),
                30,
            )?;
            q.save(&dir, &format!("ICC-{tag}"))?;
            q.click_label(l.t("Ergebnis", "Risultati"))?;
            reveal(&mut q, notice)?;
        }
        q.click_label(notice)?;
        kh_wait_for(&mut q, l.t("Monat 05", "Mese 05"), 30)?;
        let step = l.t("Rechenprobe J42 · 1,95 kW", "Prova J42 · 1,95 kW");
        reveal(&mut q, step)?;
        let detail = l.t(
            "Bedarf 242,26 kWh · ungedeckt 42,58 kWh",
            "Fabbisogno 242,26 kWh · scoperti 42,58 kWh",
        );
        ensure!(
            q.labels.iter().any(|(t, _)| t == detail),
            "monthly values {tag}"
        );
        let case = store::fingerprint(q.app.study.case());
        q.save(&dir, &format!("Kuehlung-{tag}"))?;
        let edit = l.t(
            "Elektrische Leistung J42 prüfen",
            "Verifica la potenza elettrica J42",
        );
        reveal(&mut q, edit)?;
        q.click_label(edit)?;
        kh_wait_for(&mut q, l.t("Elektrische Leistung", "Potenza elettrica"), 15)?;
        q.save(&dir, &format!("Kuehlung-Eingabe-{tag}"))?;
        ensure!(store::fingerprint(q.app.study.case()) == case, "view only");
        ensure!(store::file_hash(&source)? == pin, "source untouched");
        eprintln!("BP-STUDY-ENTRY {tag} {w} {h} OK");
    }
    Ok(())
}
