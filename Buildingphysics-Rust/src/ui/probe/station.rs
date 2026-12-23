//! Exercise the annual station selection on the real climate page.
use super::*;

/// Use the actual export and open controls. Only the OS file launch is
/// intercepted. Modify a freshly generated file in the isolated test home.
#[test]
#[ignore = "UI · unlinked synthetic Nature A.11 study and local 1.3.7 template"]
fn klimahaus_137_dossier_index() -> Result<()> {
    use std::{fs, path::PathBuf, time::Instant};
    let file = PathBuf::from(std::env::var("KIONOV_KH_TEST_STUDY")?);
    let initial = store::file_hash(&file)?;
    let dir = PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    let home = PathBuf::from(std::env::var("KIONOV_BP_HOME")?);
    ensure!(home.is_absolute() && home == store::local());
    fs::create_dir(&dir)?;
    for (l, tag, w, h) in [(Lang::De, "DE", 1440, 900), (Lang::It, "IT", 720, 660)] {
        let mut study = Study::open(&file)?;
        ensure!(study.project.sample);
        study.lang = l;
        let before = store::fingerprint(&study.project);
        let mut q = Rig::new(study);
        q.width = w;
        q.height = h;
        q.idle();
        q.nav(Page::Climate)?;
        kh_wait_for(&mut q, l.t("Rechenklasse", "Classe di calcolo"), 150)?;
        if w < 900 {
            q.click_label(l.t("Eigenschaften", "Proprietà"))?;
        }
        let show = l.t("Prüfstand öffnen", "Apri riepilogo");
        let make = l.t("Projektmappe mit Belegen", "Dossier con allegati");
        let visible = |q: &Rig, label: &str| {
            q.labels.iter().any(|(s, at)| {
                s.trim() == label
                    && at.x > 0.
                    && at.x < w as f32
                    // Row center in the inspector, below the 60 px app bar.
                    && at.y > 80.
                    && at.y < h as f32 - 124.
            })
        };
        // Export is in the property inspector, not the annual results table.
        for _ in 0..28 {
            q.idle();
            if visible(&q, make) {
                break;
            }
            kh_scroll(&mut q, w as f32 - 160., h as f32 - 175., -140.);
        }
        q.save(&dir, &format!("Export-{tag}"))?;
        ensure!(
            visible(&q, make),
            "{tag} · {make} · {:?}",
            q.labels
                .iter()
                .filter(|(s, _)| s.trim() == make)
                .collect::<Vec<_>>()
        );
        ensure!(!q.labels.iter().any(|(s, _)| s.trim() == show));
        q.click_label(make)?;
        let start = Instant::now();
        while q.app.test_dossier_dir().is_none() {
            ensure!(
                q.app.test_dossier_error().is_none(),
                "{tag} · {:?}",
                q.app.test_dossier_error()
            );
            ensure!(start.elapsed().as_secs() < 300, "{tag} · {make}");
            std::thread::sleep(std::time::Duration::from_millis(150));
            q.idle();
        }
        let base = q.app.test_dossier_dir().unwrap().to_path_buf();
        ensure!(base.parent() == Some(home.join("KlimaHaus").as_path()));
        ensure!(
            base.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("Dossier-")
        );
        for _ in 0..30 {
            q.idle();
        }
        q.save(&dir, &format!("Pruefstand-{tag}"))?;
        ensure!(
            visible(&q, show),
            "{tag} · {show} · {:?}",
            q.labels
                .iter()
                .filter(|(s, _)| s.trim() == show)
                .collect::<Vec<_>>()
        );
        let index = base.join("Pruefstand.html");
        ensure!(
            fs::read_to_string(&index)?.contains(l.t("Variantenvergleich", "Confronto varianti"))
        );
        q.click_label(show)?;
        let start = Instant::now();
        while !q.app.test_dossier_opened() {
            ensure!(
                q.app.test_dossier_error().is_none(),
                "{tag} · {:?}",
                q.app.test_dossier_error()
            );
            ensure!(start.elapsed().as_secs() < 60, "{tag} · {show}");
            q.idle();
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        q.idle();
        q.idle();
        fs::write(&index, b"changed")?;
        q.click_label(show)?;
        let start = Instant::now();
        while q.app.test_dossier_error().is_none() {
            ensure!(start.elapsed().as_secs() < 60, "{tag} · integrity");
            q.idle();
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        ensure!(
            q.app
                .test_dossier_error()
                .unwrap()
                .contains("Pruefstand.html")
        );
        ensure!(!q.app.test_dossier_opened());
        q.idle();
        q.save(&dir, &format!("Geaendert-{tag}"))?;
        ensure!(store::fingerprint(&q.app.study.project) == before);
        ensure!(store::file_hash(&file)? == initial);
        println!("BP-DOSSIER-UI {tag} {w} {h} OK");
    }
    Ok(())
}

pub(super) fn reveal(q: &mut Rig, label: &str) -> Result<()> {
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

// Exercise the same button and comparison path used by the desktop app.
// Give this test its own writable home and only the unlinked example.
#[cfg(windows)]
#[test]
#[ignore = "Windows · Excel, ProCasaClima 1.3.7 and the synthetic Nature systems study"]
fn klimahaus_137_excel_draft_from_application() -> Result<()> {
    use crate::klimahaus::static137::Comparison;
    let source = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_STUDY")?);
    let pin = store::file_hash(&source)?;
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    let home = std::path::PathBuf::from(std::env::var("KIONOV_BP_HOME")?);
    ensure!(home.is_absolute() && home == store::local());
    for (l, tag, index, inputs, count) in [
        (Lang::De, "DE", 1, 1256, 2194),
        (Lang::It, "IT", 0, 1027, 2186),
    ] {
        let mut study = Study::open(&source)?;
        study.lang = l;
        study.selected = index;
        ensure!(study.project.sample && study.project.uid == "DEMO-HUELLE-6");
        ensure!(study.project.cases.len() == 2 && study.link.is_none());
        let cfg = study.case().kh_static.as_ref().context("KlimaHaus")?;
        ensure!(cfg.example && cfg.reference.is_none() && cfg.audit.evidence.is_empty());
        ensure!(cfg.weather.as_ref().is_some_and(|s| s.station == "Bolzano"));
        ensure!(
            cfg.audit.mechanical.devices[&1].gross_flow
                == Some(if index == 1 { 176. } else { 160. })
        );
        let original = store::fingerprint(&study.project);
        let variant = study.case().name.clone();
        let runs = || -> Result<Vec<std::path::PathBuf>> {
            let folder = home.join("KlimaHaus");
            if !folder.exists() {
                return Ok(Vec::new());
            }
            Ok(std::fs::read_dir(folder)?
                .filter_map(|e| e.ok())
                .filter(|e| e.file_name().to_string_lossy().starts_with("Excel-"))
                .map(|e| e.path())
                .collect())
        };
        let mut q = Rig::new(study);
        q.width = 1440;
        q.height = 980;
        q.idle();
        q.nav(Page::Climate)?;
        kh_wait_for(&mut q, l.t("Prüfpunkte", "Verifiche"), 160)?;
        q.click_label(l.t("Jahresbilanz", "Bilancio annuale"))?;
        q.idle();
        q.idle();
        q.click_label(l.t("Excel-Abgleich", "Confronto Excel"))?;
        let calc = l.t("Excel-Kopie berechnen", "Calcola copia Excel");
        kh_wait_for(&mut q, calc, 15)?;
        let before = runs()?;
        q.click_label(calc)?;
        let wait = std::time::Instant::now();
        let busy = l.t("Abgleich läuft", "Confronto in corso");
        kh_wait_for(&mut q, busy, 8)?;
        q.save(&dir, &format!("Berechnung-{tag}"))?;
        loop {
            q.idle();
            if !q.labels.iter().any(|(s, _)| s.trim() == busy) {
                break;
            }
            ensure!(wait.elapsed().as_secs() < 600, "Excel");
            std::thread::sleep(std::time::Duration::from_millis(330));
        }
        q.idle();
        q.idle();
        q.save(&dir, &format!("Vergleich-{tag}"))?;
        let mut new = runs()?;
        new.retain(|p| !before.contains(p));
        ensure!(new.len() == 1);
        let root = &new[0];
        let log = std::fs::read_to_string(root.join("Excel.log"))?;
        ensure!(
            log.contains(&format!("Excel 1.3.7 - {variant} - {inputs}")),
            "{log}"
        );
        let report: Comparison =
            serde_json::from_slice(&std::fs::read(root.join("ProCasaClima/Abgleich.json"))?)?;
        ensure!(report.matches() && report.variant == variant && report.fields == inputs);
        ensure!(report.results.len() == count && report.missing.is_empty());
        ensure!(
            report
                .weather
                .as_ref()
                .is_some_and(|w| w.hours == 8760 && w.changed == 0)
        );
        ensure!(report.source_sha256 == store::file_hash(&root.join("Excel/KIONOV-Entwurf.xlsm"))?);
        ensure!(
            q.labels
                .iter()
                .any(|(s, _)| s.contains(l.t("0 Abweichungen", "0 differenze")))
        );
        ensure!(
            store::fingerprint(&q.app.study.project) == original
                && store::file_hash(&source)? == pin
        );
        eprintln!("BP-EXCEL-DRAFT {tag} {variant} {inputs} {count} OK");
    }
    Ok(())
}

#[test]
#[ignore = "UI · compare the local R solar study with the 1.3.7 ESPORTA file"]
fn klimahaus_137_export_weather() -> Result<()> {
    use std::path::PathBuf;
    let folder = PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    let source = folder.join("R-Station.kionovbp");
    let file = PathBuf::from(std::env::var("KIONOV_KH_TEST_XLSX")?);
    let dir = PathBuf::from(std::env::var("KIONOV_KH_CLIMATE_PREVIEW")?);
    std::fs::create_dir(&dir)?;
    let study_pin = store::file_hash(&source)?;
    let file_pin = store::file_hash(&file)?;
    let mut study = Study::open(&source)?;
    ensure!(study.project.sample && study.project.cases.len() == 2);
    study.selected = 1;
    study.lang = Lang::De;
    let before = store::fingerprint(&study.project);
    let mut q = Rig::new(study);
    q.width = 1440;
    q.height = 1100;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "ProCasaClima und XLSX", 150)?;
    q.click_label("ProCasaClima und XLSX")?;
    let title = "XLSX mit Projektstand vergleichen";
    kh_wait_for(&mut q, title, 150)?;
    reveal(&mut q, title)?;
    q.click_label(title)?;
    q.idle();
    q.app.test_export_file(file.clone())?;
    q.idle();
    reveal(&mut q, "Export prüfen")?;
    q.click_label("Export prüfen")?;
    kh_wait_for(&mut q, "Alle verglichenen Felder", 180)?;
    q.save(&dir, "Export-Klima")?;
    let show = "Stundenklima vergleichen";
    for key in ["1300", "Bolzano", "175,86", "XLSM", show] {
        ensure!(
            q.labels.iter().any(|(s, _)| s.contains(key)),
            "Missing {key}"
        );
    }
    reveal(&mut q, show)?;
    q.click_label(show)?;
    for (l, tag, w, h) in [
        (Lang::De, "DE", 1440, 1100),
        (Lang::It, "IT", 1440, 1100),
        (Lang::De, "DE-klein", 660, 640),
        (Lang::It, "IT-piccolo", 660, 640),
    ] {
        q.app.study.lang = l;
        q.width = w;
        q.height = h;
        q.idle();
        let hide = l.t("Stundenklima ausblenden", "Nascondi clima orario");
        reveal(&mut q, hide)?;
        q.save(&dir, &format!("Klima-{tag}"))?;
        let mut visible = String::new();
        let costs = l.t("Gesamtkosten", "Costi globali");
        let cooling = l.t("Kühlung gesamt", "Raffrescamento totale");
        let pv = l.t("PV-Eigenverbrauch", "Autoconsumo FV");
        for _ in 0..10 {
            for (s, _) in &q.labels {
                visible.push_str(s);
                visible.push(' ');
            }
            if visible.contains("da933632") {
                break;
            }
            kh_scroll(&mut q, 420., 450., -155.);
        }
        for key in [
            costs,
            cooling,
            pv,
            "130599,75",
            "130775,61",
            "-3,72",
            "175,86",
            "da933632",
        ] {
            ensure!(visible.contains(key), "{tag} · {key}");
        }
        if w < 800 {
            q.save(&dir, &format!("Klima-Details-{tag}"))?;
        }
        for _ in 0..8 {
            if q.labels.iter().any(|(s, p)| s.trim() == hide && p.y > 335.) {
                break;
            }
            kh_scroll(&mut q, 420., 450., 155.);
        }
        reveal(&mut q, hide)?;
    }
    q.save(&dir, "Klima-Prima")?;
    q.click_label("Nascondi clima orario")?;
    q.idle();
    ensure!(
        q.labels
            .iter()
            .any(|(s, _)| s.trim() == "Confronta clima orario")
    );
    ensure!(!q.labels.iter().any(|(s, _)| s.contains("130775,61")));
    ensure!(store::fingerprint(&q.app.study.project) == before);
    ensure!(store::file_hash(&source)? == study_pin && store::file_hash(&file)? == file_pin);
    Ok(())
}

#[test]
#[ignore = "UI · unlinked synthetic Nature A.11 study with the 1.3.7 station climate"]
fn klimahaus_137_outgoing_preview() -> Result<()> {
    let source = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_STUDY")?);
    let pin = store::file_hash(&source)?;
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir(&dir)?;
    let mut study = Study::open(&source)?;
    ensure!(study.project.sample && study.project.cases.len() == 2);
    for c in &study.project.cases {
        let cfg = c.kh_static.as_ref().context("KlimaHaus")?;
        ensure!(cfg.reference.is_none() && cfg.audit.evidence.is_empty());
    }
    study.lang = Lang::De;
    study.selected = 0;
    let before = store::fingerprint(&study.project);
    let mut q = Rig::new(study);
    q.width = 1440;
    q.height = 1240;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "ProCasaClima und XLSX", 150)?;
    q.click_label("ProCasaClima und XLSX")?;
    kh_wait_for(&mut q, "Projekt in Excel", 150)?;
    for (l, tag, variant, fields, costs) in [
        (Lang::De, "DE", 0, "1025", "107"),
        (Lang::It, "IT", 1, "1257", "111"),
    ] {
        q.app.study.lang = l;
        q.app.study.selected = variant;
        q.idle();
        let wanted = format!("{fields} · {costs}");
        if variant == 0 {
            ensure!(
                q.labels.iter().any(|(s, _)| s.trim() == wanted),
                "A · {wanted}"
            );
        } else {
            kh_wait_for(&mut q, &wanted, 90)?;
        }
        let show = l.t("Feldzuordnung anzeigen", "Mostra corrispondenze");
        let text = q
            .labels
            .iter()
            .map(|(s, _)| s.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        for key in ["ESPORTA", "IMPORTA", "D22", "J40"] {
            ensure!(text.contains(key), "{key} · {text}");
        }
        reveal(&mut q, show)?;
        q.click_label(show)?;
        q.idle();
        q.idle();
        let hide = l.t("Feldzuordnung ausblenden", "Nascondi corrispondenze");
        reveal(&mut q, hide)?;
        for label in [
            l.t("Excel · 17 Blätter", "Excel · 17 fogli"),
            l.t("Launcher · 16 Blätter", "Launcher · 16 fogli"),
        ] {
            ensure!(q.labels.iter().any(|(s, _)| s.trim() == label), "{label}");
        }
        q.save(&dir, &format!("Uebergabe-{tag}"))?;
        q.width = 660;
        q.height = 640;
        reveal(&mut q, hide)?;
        q.save(&dir, &format!("Uebergabe-klein-{tag}"))?;
        q.click_label(hide)?;
        q.idle();
        reveal(&mut q, show)?;
        q.width = 1440;
        q.height = 1240;
        ensure!(store::fingerprint(&q.app.study.project) == before);
        println!("BP-OUTGOING {tag} {fields} {costs} OK");
    }
    ensure!(store::file_hash(&source)? == pin);
    Ok(())
}

#[test]
#[ignore = "UI · unlinked synthetic water study with the 1.3.7 station climate"]
fn klimahaus_137_nature_flow_from_check() -> Result<()> {
    let source = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_STUDY")?);
    let pin = store::file_hash(&source)?;
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    for (l, tag, w, h) in [(Lang::De, "DE", 1440, 980), (Lang::It, "IT", 720, 780)] {
        let mut study = Study::open(&source)?;
        study.lang = l;
        study.selected = 1;
        ensure!(study.project.sample && study.project.cases.len() == 2);
        let before = study.case().kh_static.clone().context("KlimaHaus")?;
        let initial = store::fingerprint(&study.project.cases[0]);
        let hours = store::fingerprint(&study.case().usage);
        ensure!(before.reference.is_none() && before.audit.evidence.is_empty());
        ensure!(before.audit.mechanical.devices[&1].gross_flow == Some(160.));
        let mut q = Rig::new(study);
        q.width = w;
        q.height = h;
        q.idle();
        q.nav(Page::Climate)?;
        let list = l.t("Prüfpunkte", "Verifiche");
        kh_wait_for(&mut q, list, 150)?;
        q.click_label(list)?;
        q.idle();
        q.idle();
        q.save(&dir, &format!("Pruefliste-{tag}"))?;
        let item = l.t("Luftwechsel · Gerät 1", "Ricambio · unità 1");
        reveal(&mut q, item)?;
        q.click_label(item)?;
        q.idle();
        q.idle();
        q.save(&dir, &format!("Pruefpunkt-{tag}"))?;
        let edit = l.t("Luftmenge bearbeiten", "Modifica portata");
        reveal(&mut q, edit)?;
        q.click_label(edit)?;
        let test = l.t(
            "176 m³/h als Entwurf einsetzen",
            "Inserisci 176 m³/h nella bozza",
        );
        reveal(&mut q, test)?;
        q.save(&dir, &format!("Luftwechsel-{tag}"))?;
        q.click_label(test)?;
        q.idle();
        q.idle();
        ensure!(q.app.study.case().kh_static.as_ref() == Some(&before));
        ensure!(!q.labels.iter().any(|(s, _)| s.trim() == test));
        q.save(&dir, &format!("Entwurf-{tag}"))?;
        let apply = l.t("Übernehmen und prüfen", "Applica e verifica");
        reveal(&mut q, apply)?;
        q.click_label(apply)?;
        let mut expected = before;
        expected
            .audit
            .mechanical
            .devices
            .get_mut(&1)
            .unwrap()
            .gross_flow = Some(176.);
        q.idle();
        q.idle();
        ensure!(q.app.study.case().kh_static.as_ref() == Some(&expected));
        ensure!(store::fingerprint(&q.app.study.case().usage) == hours);
        ensure!(store::fingerprint(&q.app.study.project.cases[0]) == initial);
        ensure!(store::file_hash(&source)? == pin);
        eprintln!("BP-NATURE-FLOW {tag} {w} {h} 160 176 OK");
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
    use crate::klimahaus::static137::HouseExample::{
        Balance, Design, NatureDetails, NatureSystems,
    };
    for (l, tag, w, h, example) in [
        (Lang::De, "DE", 1440, 980, Design),
        (Lang::It, "IT", 720, 780, Balance),
        (Lang::De, "Technik-DE", 1440, 980, NatureSystems),
        (Lang::It, "Technik-IT", 720, 780, NatureSystems),
        (Lang::De, "Detail-DE", 1440, 980, NatureDetails),
        (Lang::It, "Detail-IT", 660, 540, NatureDetails),
    ] {
        let full = !matches!(example, Design);
        let systems = matches!(example, NatureSystems | NatureDetails);
        let details = matches!(example, NatureDetails);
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
        let title = if details {
            l.t(
                "Nature · Sockel und Einbau A.11",
                "Nature · Zoccolo e posa A.11",
            )
        } else if systems {
            l.t(
                "Nature · PV, Lüftung und Kühlung",
                "Nature · FV, ventilazione e raffrescamento",
            )
        } else if full {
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
        if systems {
            let study = &q.app.study;
            let cfg = study.case().kh_static.as_ref().unwrap();
            let device = &cfg.audit.mechanical.devices[&1];
            ensure!(device.gross_flow == Some(176.));
            ensure!(cfg.solar.arrays.len() == 2 && !cfg.solar.confirmed);
            ensure!(cfg.fields["Kühlanlagen - Raffrescamento!J42"].number() == Some(2.07));
            ensure!(study.case().usage.air_change == 176. / device.volume(study.case()).unwrap());
            let score = l.t(
                "Nature · ICC 514 > 250 Punkte · Vorprüfung",
                "Nature · ICC 514 > 250 punti · Verifica preliminare",
            );
            kh_wait_for(&mut q, score, 150)?;
            q.save(&dir, &format!("Bilanz-{tag}"))?;
            if details {
                let study = &q.app.study;
                let cfg = study.case().kh_static.as_ref().unwrap();
                let j = &cfg.audit.joints;
                ensure!(j.rafts["BP01@2"].continuous && j.installation.len() == 6);
                ensure!(j.installation["sill"].cover_mm == 32. && j.conservative);
                ensure!(cfg.audit.evidence.is_empty() && !study.case().bridges.active);
                ensure!(store::file_hash(&source)? == pin);
                eprintln!("BP-STUDY-DETAILS {tag} {w} {h} OK");
                continue;
            }
            let counts = l.t(
                "0 verfehlt   ·   86 offen",
                "0 non conformi   ·   86 aperte",
            );
            ensure!(q.labels.iter().any(|(s, _)| s == counts), "Nature {tag}");
            let rating = l.t("A · Winter B", "A · Inverno B");
            ensure!(q.labels.iter().any(|(s, _)| s == rating), "{rating}");
            ensure!(!q.labels.iter().any(|(s, _)| s == notice));
            ensure!(store::file_hash(&source)? == pin);
            eprintln!("BP-STUDY-SYSTEMS {tag} {w} {h} OK");
            continue;
        }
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

#[test]
#[ignore = "UI · local ProCasaClima template and Bolzano station"]
fn klimahaus_137_mesh_limit_crossing() -> Result<()> {
    use crate::klimahaus::static137::{HouseExample, Template, climate};
    let out = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&out)?;
    let mut study = HouseExample::NatureDetails.detached(None)?;
    study.lang = Lang::De;
    let c = &mut study.project.cases[1];
    let cfg = c.kh_static.as_mut().unwrap();
    for key in ["head", "jamb", "sill"] {
        cfg.audit.joints.installation.get_mut(key).unwrap().cover_mm = 24.;
    }
    let template = Template::load(None)?;
    climate::bind(&mut study, &template)?;
    drop(template);
    let before = store::fingerprint(&study.project);
    let mut q = Rig::new(study);
    q.width = 1440;
    q.height = 980;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "A.11 · 266,604 W/K", 240)?;
    q.click_label("A.11 · 266,604 W/K")?;
    q.click_label("Alle 2D-Schnitte vorprüfen · 120")?;
    kh_wait_for(&mut q, "Offen · 16", 540)?;
    for (l, tag) in [(Lang::De, "DE"), (Lang::It, "IT")] {
        q.app.study.lang = l;
        q.idle();
        q.idle();
        let open = l.t("Offen · 16", "Aperti · 16");
        let under = l.t("Unter Grenze · 0", "Sotto il limite · 0");
        kh_wait_for(&mut q, open, 15)?;
        ensure!(q.labels.iter().any(|(s, _)| s == under));
        q.click_label(l.t("Abzug A.11", "Detrazione A.11"))?;
        kh_wait_for(&mut q, open, 10)?;
        q.save(&out, &format!("Netze-{tag}"))?;
        let first = q
            .labels
            .iter()
            .find(|(s, p)| s.starts_with("J-0") && p.y > 112. && p.y < 800.)
            .context("kritischer Anschluss / nodo critico")?
            .0
            .clone();
        q.click_label(&first)?;
        let back = l.t("Zur 2D-Übersicht", "Torna al riepilogo 2D");
        kh_wait_for(&mut q, back, 30)?;
        q.save(&out, &format!("Grenze-{tag}"))?;
        ensure!(
            q.labels
                .iter()
                .any(|(s, _)| s.contains("4.1/5.6") && s.contains("A.11"))
        );
        ensure!(
            q.labels
                .iter()
                .any(|(s, _)| s.contains("16,9895") && s.contains("17,0074"))
        );
        q.click_label(back)?;
        q.click_label(l.t("Oberfläche", "Superficie"))?;
        ensure!(store::fingerprint(&q.app.study.project) == before);
        eprintln!("BP-FEM-LIMIT {tag} 16 OK");
    }
    Ok(())
}
