use super::*;
use crate::{entry::ReturnView, klimahaus::static137::exchange::imported::reconcile::Files};
use std::path::PathBuf;

fn visible(q: &mut Rig, s: &str) -> Result<()> {
    q.idle();
    q.idle();
    ensure!(
        q.labels
            .iter()
            .any(|(t, p)| t.starts_with(s) && p.y > 0. && p.y + 14. < q.height as f32 - 51.),
        "{s} · {:?}",
        q.labels.iter().map(|(s, _)| s).take(35).collect::<Vec<_>>()
    );
    Ok(())
}
fn finish(q: &mut Rig) -> Result<()> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(420);
    q.idle();
    while q.app.waiting_for_static() {
        ensure!(std::time::Instant::now() < end, "file comparison");
        std::thread::sleep(std::time::Duration::from_millis(100));
        q.idle();
    }
    Ok(())
}

fn two_returns_rig() -> Result<(Rig, PathBuf, serde_json::Value, bool)> {
    let path = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .with_context(|| name.to_owned())
    };
    let files = |v: &str| -> Result<Files> {
        Ok(Files {
            original: path(&format!("KIONOV_KH_SOURCE_{v}"))?,
            export: path(&format!("KIONOV_KH_EXPORT_{v}"))?,
            imported: path(&format!("KIONOV_KH_RETURNED_{v}"))?,
        })
    };
    let out = path("KIONOV_KH_TEST_DIR")?;
    std::fs::create_dir_all(&out)?;
    let mut study = Study::sample();
    study.preset()?;
    study.lang = Lang::De;
    let project = serde_json::to_value(&study.project)?;
    let mut q = Rig::new(Study::sample());
    q.app = App::for_start(
        &q.ctx,
        study,
        None,
        Some(ReturnView {
            files: crate::entry::ReturnSources::Two {
                a: files("A")?,
                b: files("B")?,
            },
            template: Some(path("KIONOV_KH_TEMPLATE")?),
        }),
    );
    let dirty = q.app.dirty;
    finish(&mut q)?;
    Ok((q, out, project, dirty))
}

#[test]
#[ignore = "First ESPORTA and IMPORTA pair with seven/eight missing text fields, no Excel access"]
fn klimahaus_pair_text_fields() -> Result<()> {
    let (mut q, out, project, dirty) = two_returns_rig()?;
    q.width = 1440;
    q.height = 900;
    visible(&mut q, "Abweichende Eingaben prüfen")?;
    ensure!(
        !q.labels.iter().any(|(t, _)| t == "Probe"),
        "Textvergleich ohne Ergänzungsprobe"
    );
    q.save(&out, "Texte-AB")?;
    q.click_label("Eingaben")?;
    for (tag, n) in [("A", 7), ("B", 8)] {
        q.click_label(&format!("{tag} einzeln prüfen"))?;
        visible(&mut q, &format!("{tag}   ·   Rückimport aus Dateien"))?;
        visible(
            &mut q,
            &format!("Original → Import   ·   {n} geänderte Eingaben"),
        )?;
        q.click_label("Prüfkopie vorbereiten")?;
        visible(&mut q, "Zurück zum Rückimport")?;
        q.save(&out, &format!("Texte-{tag}"))?;
        q.key(Key::Escape, false);
        visible(&mut q, &format!("{tag}   ·   Rückimport aus Dateien"))?;
        q.key(Key::Escape, false);
        visible(&mut q, "B einzeln prüfen")?;
    }
    q.app.study.lang = Lang::It;
    visible(&mut q, "Verifica solo B")?;
    q.click_label("Verifica solo B")?;
    visible(&mut q, "B   ·   Reimportazione da file")?;
    q.click_label("Torna al confronto A/B")?;
    visible(&mut q, "Verifica solo A")?;
    ensure!(
        serde_json::to_value(&q.app.study.project)? == project && q.app.dirty == dirty,
        "Studie / Studio"
    );
    Ok(())
}

#[test]
#[ignore = "Saved R Solar Launcher triplets with current caches, 109 missing costs and template weather"]
fn klimahaus_launcher_template_climate() -> Result<()> {
    let (mut q, out, project, dirty) = two_returns_rig()?;
    q.width = 1280;
    q.height = 800;
    visible(&mut q, "Die Kostenrangfolge")?;
    q.click_label("Eingaben")?;
    visible(&mut q, "A einzeln prüfen")?;
    q.click_label("A einzeln prüfen")?;
    visible(&mut q, "KIONOV Hof R Solar A   ·   Launcher · 16 Blätter")?;
    visible(&mut q, "Prüfkopie vorbereiten")?;
    visible(&mut q, "Stundenklima · 8.760 Stunden wie in der Vorlage")?;
    q.save(&out, "Zwei-A-Vorlage")?;
    q.app.study.lang = Lang::It;
    visible(&mut q, "Clima orario · 8.760 ore come nel modello")?;
    q.save(&out, "Zwei-A-Modello")?;
    q.app.study.lang = Lang::De;
    q.idle();
    q.click_label("Prüfkopie vorbereiten")?;
    visible(&mut q, "Zurück zum Rückimport")?;
    q.key(Key::Escape, false);
    visible(&mut q, "A   ·   Rückimport aus Dateien")?;
    q.click_label("Zurück zum Vergleich A/B")?;
    visible(&mut q, "B einzeln prüfen")?;
    q.click_label("Probe")?;
    visible(&mut q, "+ 108 Kostenfelder · XLSX")?;
    visible(&mut q, "XLSM D22 · Marktzins")?;
    ensure!(
        serde_json::to_value(&q.app.study.project)? == project && q.app.dirty == dirty,
        "Studie / Studio"
    );
    Ok(())
}

#[test]
#[ignore = "R Solar ESPORTA with 17 sheets, imported by Launcher with stale cached values"]
fn klimahaus_two_returns() -> Result<()> {
    let (mut q, out, project, dirty) = two_returns_rig()?;
    for (lang, code) in [(Lang::De, "DE"), (Lang::It, "IT")] {
        q.app.study.lang = lang;
        for (width, height) in [(1440, 900), (1280, 720), (720, 680), (660, 540)] {
            q.width = width;
            q.height = height;
            visible(&mut q, lang.t("Die Kostenrangfolge", "L’ordine dei costi"))?;
            visible(&mut q, lang.t("Bericht speichern", "Salva relazione"))?;
            visible(&mut q, "B − A")?;
            visible(&mut q, "+6.689,89")?;
            visible(&mut q, "-491,19")?;
            let x = |label: &str| -> Result<f32> {
                q.labels
                    .iter()
                    .find(|(t, _)| t == label)
                    .map(|(_, p)| p.x)
                    .with_context(|| label.to_owned())
            };
            for (name, amount) in [
                (lang.t("Original", "Originale"), "123.909,86 €"),
                (lang.t("Import", "Importazione"), "15.641,52 €"),
                (lang.t("Änderung", "Variazione"), "-108.268,34 €"),
            ] {
                ensure!(
                    (x(name)? - x(amount)?).abs() < 32.,
                    "{width} · {name} {} · {amount} {}",
                    x(name)?,
                    x(amount)?
                );
            }
            q.save(&out, &format!("Zwei-{code}-{width}"))?;
        }
    }
    q.app.study.lang = Lang::De;
    q.width = 1280;
    q.height = 720;
    q.idle();
    q.click_label("Kennwerte")?;
    visible(&mut q, "Gesamtkosten")?;
    q.save(&out, "Zwei-Werte")?;
    q.click_label("Kostenansätze")?;
    visible(&mut q, "D20")?;
    q.save(&out, "Zwei-Preise")?;
    q.click_label("Eingaben")?;
    visible(&mut q, "A   ·   Daten-Dati!D20")?;
    visible(&mut q, "30   →   30   →   leer")?;
    q.save(&out, "Zwei-Eingaben")?;
    q.click_label("B einzeln prüfen")?;
    visible(&mut q, "B   ·   Rückimport aus Dateien")?;
    visible(&mut q, "KIONOV Hof R Solar B")?;
    q.click_label("Zellen")?;
    visible(&mut q, "Importdatei")?;
    q.save(&out, "Zwei-B-Zellen")?;
    q.key(Key::Escape, false);
    visible(&mut q, "30   →   30   →   leer")?;
    q.click_label("A einzeln prüfen")?;
    visible(&mut q, "A   ·   Rückimport aus Dateien")?;
    visible(&mut q, "KIONOV Hof R Solar A")?;
    visible(&mut q, "Prüfkopie gesperrt")?;
    ensure!(
        !q.labels.iter().any(|(t, _)| t == "Prüfkopie vorbereiten"),
        "stale Excel values"
    );
    q.save(&out, "Zwei-A-Gesperrt")?;
    visible(&mut q, "Stundenklima · 8.760 Stunden wie in der Vorlage")?;
    q.click_label("Zurück zum Vergleich A/B")?;
    visible(&mut q, "B einzeln prüfen")?;
    q.click_label("Quellen")?;
    visible(&mut q, "SHA-256")?;
    q.save(&out, "Zwei-Quellen")?;
    q.click_label("Probe")?;
    q.height = 900;
    for (lang, code) in [(Lang::De, "DE"), (Lang::It, "IT")] {
        q.app.study.lang = lang;
        visible(
            &mut q,
            lang.t("Import ohne Ergänzung", "Importazione iniziale"),
        )?;
        visible(&mut q, lang.t("+ 109 Kostenfelder", "+ 109 dati di costo"))?;
        visible(&mut q, "146 / 154")?;
        visible(&mut q, "154 / 154")?;
        visible(&mut q, "123.909,86 €")?;
        visible(&mut q, "130.599,75 €")?;
        visible(
            &mut q,
            lang.t("C19 → J40 · PV 95,3296 m²", "C19 → J40 · FV 95,3296 m²"),
        )?;
        visible(
            &mut q,
            lang.t("E42 → J6 · Öffentlich · Ja", "E42 → J6 · Pubblico · Sì"),
        )?;
        visible(
            &mut q,
            lang.t("E42 → J6 · Öffentlich · Nein", "E42 → J6 · Pubblico · No"),
        )?;
        q.save(&out, &format!("Zwei-Probe-{code}"))?;
        q.width = 660;
        q.height = 540;
        visible(&mut q, "154 / 154")?;
        q.save(&out, &format!("Zwei-Probe-Klein-{code}"))?;
        q.width = 1280;
        q.height = 900;
    }
    q.app.study.lang = Lang::De;
    q.idle();
    q.click_label("B einzeln prüfen")?;
    visible(&mut q, "B   ·   Rückimport aus Dateien")?;
    visible(&mut q, "+ Öffentliche Nutzung · XLSX E42 → J6   Nein")?;
    visible(&mut q, "Original   130.599,75 €   ·   Import   15.150,33 €")?;
    ensure!(
        q.labels
            .iter()
            .any(|(t, _)| t.ends_with("G45 · PV · keine Anforderung")),
        "PV-Angabe auf Deutsch"
    );
    q.save(&out, "Zwei-Probe-B")?;
    q.key(Key::Escape, false);
    visible(&mut q, "E42 → J6 · Öffentlich · Nein")?;
    q.click_label("Überblick")?;
    q.click_label("Bericht speichern")?;
    finish(&mut q)?;
    visible(&mut q, "Ordner öffnen")?;
    q.key(Key::Escape, false);
    visible(&mut q, "Rückimporte vergleichen")?;
    q.save(&out, "Zwei-Auswahl")?;
    q.key(Key::Escape, false);
    visible(&mut q, "Drei Dateien vergleichen")?;
    q.click_label("Zwei Importe vergleichen")?;
    visible(&mut q, "Original und XLSX von A verwenden")?;
    q.key(Key::Escape, false);
    ensure!(
        serde_json::to_value(&q.app.study.project)? == project && q.app.dirty == dirty,
        "Studie / Studio"
    );
    Ok(())
}

#[test]
#[ignore = "two genuine ESPORTA exports for each R Solar example, no Excel access"]
fn klimahaus_compare_exports() -> Result<()> {
    let path = |key: &str| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .with_context(|| key.to_owned())
    };
    let out = path("KIONOV_KH_TEST_DIR")?;
    std::fs::create_dir_all(&out)?;
    let template = path("KIONOV_KH_TEMPLATE")?;
    for (v, cells) in [("A", "30.489"), ("B", "30.722")] {
        let first = path(&format!("KIONOV_KH_MACRO_{v}"))?;
        let second = path(&format!("KIONOV_KH_SECOND_{v}"))?;
        let hashes =
            || -> Result<_> { Ok((store::file_hash(&first)?, store::file_hash(&second)?)) };
        let before = hashes()?;
        let mut study = Study::sample();
        study.lang = Lang::De;
        study.preset()?;
        let project = serde_json::to_value(&study.project)?;
        let mut q = Rig::new(Study::sample());
        q.app = App::for_start(
            &q.ctx,
            study,
            None,
            Some(ReturnView {
                files: crate::entry::ReturnSources::Exports {
                    first: first.clone(),
                    second: second.clone(),
                },
                template: Some(template.clone()),
            }),
        );
        let dirty = q.app.dirty;
        finish(&mut q)?;
        for (l, code) in [(Lang::De, "DE"), (Lang::It, "IT")] {
            q.app.study.lang = l;
            for (width, height) in [(1440, 900), (1280, 720), (720, 680), (660, 540)] {
                q.width = width;
                q.height = height;
                visible(&mut q, l.t("Zwei Excel-Exporte", "Due esportazioni Excel"))?;
                visible(
                    &mut q,
                    l.t("Prüfbericht als PDF öffnen", "Apri rapporto PDF"),
                )?;
                if width >= 1280 {
                    visible(&mut q, "XLSX 1")?;
                    visible(&mut q, "XLSX 2")?;
                }
                visible(&mut q, cells)?;
                q.save(&out, &format!("Exporte-{v}-{code}-{width}"))?;
            }
        }
        q.width = 1440;
        q.height = 900;
        q.app.study.lang = Lang::De;
        visible(&mut q, "Daten!B403")?;
        visible(&mut q, "Daten!B404")?;
        q.key(Key::Escape, false);
        visible(&mut q, "Zwei Excel-Exporte vergleichen")?;
        q.click_label("Zwei Excel-Exporte vergleichen")?;
        visible(&mut q, "Zweite XLSX")?;
        q.key(Key::Escape, false);
        visible(&mut q, "Zwei Excel-Exporte vergleichen")?;
        ensure!(
            hashes()? == before
                && q.app.dirty == dirty
                && serde_json::to_value(&q.app.study.project)? == project,
            "project changed"
        );
        println!("BP-EXPORTS-UI {v} {cells} OK");
    }
    Ok(())
}

#[cfg(windows)]
#[test]
#[ignore = "registered R Solar import selected by the operator. Compare only. Never invoke ESPORTA."]
fn klimahaus_registered_import() -> Result<()> {
    let path = |key: &str| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .with_context(|| key.to_owned())
    };
    let out = path("KIONOV_KH_TEST_DIR")?;
    std::fs::create_dir(&out)?;
    let file = path("KIONOV_KH_OPEN_SAVED")?;
    let v = std::env::var("KIONOV_KH_OPEN_MEASUREMENT")?;
    let source = path("KIONOV_KH_STUDY_R")?;
    let mut study = Study::open(&source)?;
    ensure!(
        matches!(v.as_str(), "A" | "B")
            && study.project.sample
            && study.project.uid == "DEMO-HUELLE-6"
            && file.file_name().unwrap_or_default().to_string_lossy()
                == format!("KIONOV Hof R Abgleich {v}.xlsm"),
        "R Solar"
    );
    let hashes = || -> Result<_> { Ok((store::file_hash(&source)?, store::file_hash(&file)?)) };
    let before = hashes()?;
    study.selected = study
        .project
        .cases
        .iter()
        .position(|c| c.name == v)
        .context("A/B")?;
    study.lang = Lang::De;
    let mut q = Rig::new(study);
    q.app.path = Some(source.clone());
    q.height = 1240;
    q.width = 1440;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "ProCasaClima und XLSX", 150)?;
    q.click_label("ProCasaClima und XLSX")?;
    kh_wait_for(&mut q, "Offenes Launcher-Projekt wählen", 180)?;
    q.app.test_137_target(file.clone());
    for (l, code) in [(Lang::De, "DE"), (Lang::It, "IT")] {
        q.app.study.lang = l;
        for width in [1440, 780] {
            q.width = width;
            visible(
                &mut q,
                l.t(
                    "Prüfen und erneut exportieren",
                    "Verifica ed esporta di nuovo",
                ),
            )?;
            ensure!(
                !q.labels.iter().any(|(s, _)| matches!(
                    s.as_str(),
                    "In leeres Projekt eintragen"
                        | "Compila progetto vuoto"
                        | "Leeres Projekt prüfen"
                        | "Verifica progetto vuoto"
                )),
                "empty actions"
            );
            q.save(&out, &format!("Im-Launcher-{v}-{code}-{width}"))?;
        }
    }
    q.width = 1440;
    q.app.study.lang = Lang::De;
    visible(&mut q, "Mit geöffneter Mappe vergleichen")?;
    q.click_label("Mit geöffneter Mappe vergleichen")?;
    finish(&mut q)?;
    visible(&mut q, "Gespeicherte Eingaben")?;
    q.save(&out, &format!("Bestaetigt-{v}"))?;
    ensure!(hashes()? == before, "registered project changed");
    println!("BP-REGISTERED-UI {v} OK");
    Ok(())
}

#[cfg(windows)]
#[test]
#[ignore = "operator-selected pair, read an existing Excel session without recalculation"]
fn klimahaus_measure_opened() -> Result<()> {
    let path = |key: &str| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .with_context(|| key.to_owned())
    };
    let out = path("KIONOV_KH_TEST_DIR")?;
    let template = path("KIONOV_KH_TEMPLATE")?;
    let variant = std::env::var("KIONOV_KH_OPEN_MEASUREMENT")?;
    ensure!(matches!(variant.as_str(), "A" | "B"), "R Solar");
    let files = Files {
        original: path("KIONOV_KH_OPEN_ORIGINAL")?,
        imported: path("KIONOV_KH_OPEN_SAVED")?,
        export: path("KIONOV_KH_OPEN_EXPORT")?,
    };
    for (p, n) in [
        (
            &files.original,
            format!("KIONOV Hof R Solar {variant}.xlsm"),
        ),
        (
            &files.imported,
            format!("KIONOV Hof R Abgleich {variant}.xlsm"),
        ),
        (&files.export, format!("ESPORTA-{variant}.xlsx")),
    ] {
        ensure!(
            p.file_name().and_then(|n| n.to_str()) == Some(n.as_str()),
            "synthetic projects"
        );
    }
    let digests = || -> Result<Vec<_>> {
        [&files.original, &files.export, &files.imported, &template]
            .iter()
            .map(|p| store::file_hash(p))
            .collect()
    };
    let before = digests()?;
    std::fs::create_dir(&out)?;
    let mut study = Study::sample();
    study.lang = Lang::De;
    study.preset()?;
    let project = serde_json::to_value(&study.project)?;
    let mut q = Rig::new(Study::sample());
    q.width = 1440;
    q.height = 900;
    q.app = App::for_start(
        &q.ctx,
        study,
        None,
        Some(ReturnView {
            files: crate::entry::ReturnSources::Comparison(files.clone()),
            template: Some(template.clone()),
        }),
    );
    let dirty = q.app.dirty;
    finish(&mut q)?;
    visible(&mut q, "Rückimport aus Dateien")?;
    let labels = if variant == "A" {
        "5 Namen aus Typcodes"
    } else {
        "6 Namen aus Typcodes"
    };
    ensure!(
        q.labels
            .iter()
            .any(|(s, _)| s.contains(labels) && !s.contains("ohne Zuordnung")),
        "{labels}"
    );
    q.save(&out, "Gespeichert")?;
    q.click_label("Original und Import in Excel vergleichen")?;
    for (lang, code) in [(Lang::De, "DE"), (Lang::It, "IT")] {
        q.app.study.lang = lang;
        for (width, height) in [(1440, 900), (720, 680), (660, 540)] {
            q.width = width;
            q.height = height;
            visible(
                &mut q,
                lang.t("Geöffnete Mappen auslesen", "Leggi i file aperti"),
            )?;
            q.save(&out, &format!("Fenster-{code}-{width}"))?;
        }
    }
    q.width = 1440;
    q.height = 900;
    q.app.study.lang = Lang::De;
    visible(&mut q, "Geöffnete Mappen auslesen")?;
    q.click_label("Geöffnete Mappen auslesen")?;
    finish(&mut q)?;
    q.save(&out, "Messung-DE")?;
    visible(&mut q, "Offene Mappen ohne Neuberechnung gelesen.")?;
    visible(&mut q, "Je 29.752 Eingabewerte")?;
    ensure!(
        !q.labels
            .iter()
            .any(|(s, _)| s.contains("0 / 0") || s.contains("Keine passenden Positionen")),
        "empty count"
    );
    visible(&mut q, "Excel-Vergleich im Ordner zeigen")?;
    q.app.study.lang = Lang::It;
    visible(&mut q, "File aperti letti senza ricalcolo.")?;
    q.save(&out, "Messung-IT")?;
    ensure!(
        q.app.dirty == dirty && serde_json::to_value(&q.app.study.project)? == project,
        "model"
    );
    ensure!(digests()? == before, "source files");
    Ok(())
}

#[cfg(windows)]
#[test]
#[ignore = "Replayed IMPORTA response and the two local synthetic design exports"]
fn klimahaus_137_design_import_receipt() -> Result<()> {
    let path = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .with_context(|| name.to_owned())
    };
    let out = path("KIONOV_KH_TEST_DIR")?;
    std::fs::create_dir_all(&out)?;
    for (side, added) in [("A", 7), ("B", 8)] {
        let export = path(&format!("KIONOV_KH_EXPORT_{side}"))?;
        let original = path(&format!("KIONOV_KH_SOURCE_{side}"))?;
        let recipient = path(&format!("KIONOV_KH_RETURNED_{side}"))?;
        let hashes = || {
            [&export, &original, &recipient]
                .map(|file| store::file_hash(file))
                .into_iter()
                .collect::<Result<Vec<_>>>()
        };
        let pins = hashes()?;
        let log = std::fs::read(path(&format!("KIONOV_KH_RECEIPT_{side}"))?)?;
        let mut study = Study::sample();
        study.preset()?;
        let project = store::fingerprint(&study.project);
        let mut q = Rig::new(Study::sample());
        q.app = App::for_start(
            &q.ctx,
            study,
            None,
            Some(ReturnView {
                files: crate::entry::ReturnSources::Source(export.clone()),
                template: Some(path("KIONOV_KH_TEMPLATE")?),
            }),
        );
        let dirty = q.app.dirty;
        finish(&mut q)?;
        q.width = 1440;
        q.height = 980;
        visible(&mut q, &format!("KIONOV Hof Entwurf {side}"))?;
        q.app
            .test_import_receipt(original.clone(), recipient.clone(), &log)?;
        finish(&mut q)?;
        for (lang, code) in [(Lang::De, "DE"), (Lang::It, "IT")] {
            q.app.study.lang = lang;
            for (width, height) in [(1440, 980), (980, 720), (720, 680), (660, 540)] {
                q.width = width;
                q.height = height;
                visible(&mut q, &format!("KIONOV Hof Entwurf {side}"))?;
                visible(
                    &mut q,
                    lang.t(
                        "IMPORTA in Excel abgeschlossen",
                        "IMPORTA in Excel completato",
                    ),
                )?;
                visible(&mut q, &format!("KIONOV Hof Empfang {side}"))?;
                visible(&mut q, lang.t("Neu geladen", "Ricaricati"))?;
                if width >= 980 {
                    visible(&mut q, "154")?;
                    visible(&mut q, "145")?;
                    visible(&mut q, lang.t("Leere Ergebnisse", "Risultati vuoti"))?;
                    visible(&mut q, lang.t("Excel-Fehler", "Errori Excel"))?;
                    visible(&mut q, &added.to_string())?;
                }
                ensure!(!q.labels.iter().any(|(s, _)| {
                    s.contains("leeres Launcher-Projekt") || s.contains("un nuovo progetto vuoto")
                }));
                q.save(&out, &format!("Empfang-{side}-{code}-{width}"))?;
            }
        }
        q.width = 1440;
        q.height = 980;
        q.app.study.lang = Lang::De;
        q.idle();
        q.click_label("Betroffene Zellen")?;
        for _ in 0..15 {
            q.idle();
        }
        visible(&mut q, "Nature!B22")?;
        visible(&mut q, "#DIV/0!")?;
        visible(&mut q, "Wkw-idrico!G83")?;
        visible(&mut q, "#N/A")?;
        q.save(&out, &format!("Empfang-{side}-Zellen"))?;
        q.click_label("Betroffene Zellen")?;
        for _ in 0..15 {
            q.idle();
        }
        let (lang, check) = if side == "A" {
            (Lang::De, "Gespeicherten Import prüfen")
        } else {
            (Lang::It, "Verifica importazione salvata")
        };
        q.app.study.lang = lang;
        visible(&mut q, check)?;
        q.click_label(check)?;
        finish(&mut q)?;
        visible(
            &mut q,
            lang.t("Rückimport aus Dateien", "Reimportazione da file"),
        )?;
        q.app.test_saved_design_import(&pins)?;
        q.save(&out, &format!("Empfang-{side}-Vergleich"))?;
        q.click_label(lang.t("Zurück zur Dateiauswahl", "Torna alla selezione dei file"))?;
        visible(
            &mut q,
            lang.t(
                "Drei Dateien derselben Variante",
                "Tre file della stessa variante",
            ),
        )?;
        ensure!(pins == hashes()? && dirty == q.app.dirty);
        ensure!(project == store::fingerprint(&q.app.study.project));
        println!("BP-DESIGN-RECEIPT {side} {added} 8760 145 3 6 OK");
    }
    Ok(())
}

#[test]
#[ignore = "reads Excel and Launcher exports without invoking Office"]
fn klimahaus_import_source() -> Result<()> {
    let path = |key: &str| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .with_context(|| key.to_owned())
    };
    let out = path("KIONOV_KH_TEST_DIR")?;
    std::fs::create_dir_all(&out)?;
    let template = path("KIONOV_KH_TEMPLATE")?;
    for (name, key, project, excel) in [
        ("Excel-A", "KIONOV_KH_MACRO_A", "KIONOV Hof R Solar A", true),
        ("Excel-B", "KIONOV_KH_MACRO_B", "KIONOV Hof R Solar B", true),
        (
            "Launcher",
            "KIONOV_KH_HEAT_R_EXPORT_A",
            "KIONOV Hof R Solar A",
            false,
        ),
    ] {
        let file = path(key)?;
        let pin = store::file_hash(&file)?;
        let mut study = Study::sample();
        study.lang = Lang::De;
        study.preset()?;
        let original = serde_json::to_value(&study.project)?;
        let mut q = Rig::new(Study::sample());
        q.app = App::for_start(
            &q.ctx,
            study,
            None,
            Some(ReturnView {
                files: crate::entry::ReturnSources::Source(file.clone()),
                template: Some(template.clone()),
            }),
        );
        let dirty = q.app.dirty;
        finish(&mut q)?;
        for (lang, code) in [(Lang::De, "DE"), (Lang::It, "IT")] {
            q.app.study.lang = lang;
            for (width, height) in [(1440, 900), (1280, 720), (720, 680), (660, 540)] {
                q.width = width;
                q.height = height;
                visible(&mut q, project)?;
                visible(
                    &mut q,
                    if excel {
                        "Excel · 17"
                    } else {
                        "Launcher · 16"
                    },
                )?;
                if width == 1440 {
                    visible(&mut q, if excel { "109" } else { "108" })?;
                    if excel {
                        visible(&mut q, "95,3296")?;
                        visible(&mut q, "3,9 %")?;
                        visible(
                            &mut q,
                            if name.ends_with('B') {
                                lang.t("Nein", "No")
                            } else {
                                lang.t("Ja", "Sì")
                            },
                        )?;
                    }
                }
                ensure!(
                    !q.labels
                        .iter()
                        .any(|(s, _)| s.starts_with("IMPORTA in Excel starten")
                            || s.starts_with("Avvia IMPORTA in Excel")),
                    "no implicit target"
                );
                q.save(&out, &format!("Importweg-{name}-{code}-{width}"))?;
            }
        }
        q.width = 1440;
        q.height = 900;
        q.app.study.lang = Lang::De;
        #[cfg(windows)]
        if excel {
            visible(&mut q, "Klimastation und Texte mit dem Original abgleichen")?;
            q.click_label("Klimastation und Texte mit dem Original abgleichen")?;
            visible(&mut q, "Original zur XLSX")?;
            q.save(&out, &format!("Original-{name}-DE"))?;
            q.click_label("Zurück zu IMPORTA ohne Ergänzungen")?;
            visible(&mut q, "Offenes leeres Projekt")?;
        }
        q.key(Key::Escape, false);
        visible(&mut q, "XLSX prüfen")?;
        q.click_label("XLSX prüfen")?;
        finish(&mut q)?;
        visible(&mut q, project)?;
        q.click_label("Original und Import")?;
        visible(&mut q, "Drei Dateien derselben Variante")?;
        q.click_label("Importweg prüfen")?;
        visible(&mut q, "XLSX prüfen")?;
        ensure!(
            store::file_hash(&file)? == pin
                && q.app.dirty == dirty
                && serde_json::to_value(&q.app.study.project)? == original,
            "unchanged"
        );
    }
    Ok(())
}

#[test]
#[ignore = "synthetic R Solar ESPORTA file imported by launcher, without opening Excel"]
fn klimahaus_import_spill_results() -> Result<()> {
    let path = |key: &str| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .with_context(|| key.to_owned())
    };
    let variant = std::env::var("KIONOV_KH_DIRECT_CASE")?;
    ensure!(matches!(variant.as_str(), "A" | "B"), "A/B");
    let file = |ty: &str| path(&format!("KIONOV_KH_{ty}_{variant}"));
    let files = Files {
        original: file("HEAT_R_SOURCE")?,
        export: file("MACRO")?,
        imported: file("HEAT_MIXED")?,
    };
    let template = path("KIONOV_KH_TEMPLATE")?;
    let out = path("KIONOV_KH_TEST_DIR")?;
    std::fs::create_dir_all(&out)?;
    let digests = || -> Result<Vec<_>> {
        [&files.original, &files.export, &files.imported, &template]
            .iter()
            .map(|p| store::file_hash(p))
            .collect()
    };
    let before = digests()?;
    let mut study = Study::sample();
    study.lang = Lang::De;
    let mut q = Rig::new(Study::sample());
    q.width = 1440;
    q.height = 1100;
    q.app = App::for_start(
        &q.ctx,
        study,
        None,
        Some(ReturnView {
            files: crate::entry::ReturnSources::Comparison(files.clone()),
            template: Some(template.clone()),
        }),
    );
    finish(&mut q)?;
    visible(&mut q, "Rückimport aus Dateien")?;
    q.click_label("Zellen")?;
    q.click_label("Importdatei")?;
    for (lang, head, matrix) in [
        (Lang::De, "11 Abweichungen", "Fehlende Matrixwerte 5"),
        (Lang::It, "11 differenze", "Valori di matrice mancanti 5"),
    ] {
        q.app.study.lang = lang;
        q.width = 1440;
        q.height = 1100;
        visible(&mut q, head)?;
        visible(&mut q, matrix)?;
        ensure!(
            !q.labels
                .iter()
                .any(|(s, _)| s.contains("5 fehlende Formeln") || s.contains("5 formule mancanti")),
            "An array member was counted as an expression"
        );
        q.save(&out, lang.t("Matrix-DE", "Matrice-IT"))?;
        q.width = 720;
        q.height = 720;
        visible(&mut q, head)?;
        q.save(&out, lang.t("Matrix-klein-DE", "Matrice-piccola-IT"))?;
    }
    ensure!(before == digests()?, "sources changed");
    Ok(())
}

#[test]
#[ignore = "reads the synthetic R-A Excel files without opening Excel"]
fn klimahaus_three_files() -> Result<()> {
    fn path(name: &str) -> Result<PathBuf> {
        std::env::var_os(name)
            .map(PathBuf::from)
            .with_context(|| name.to_owned())
    }
    let out = path("KIONOV_KH_TEST_DIR")?;
    std::fs::create_dir_all(&out)?;
    let template = path("KIONOV_KH_TEMPLATE")?;
    let files = Files {
        original: path("KIONOV_KH_HEAT_R_SOURCE_A")?,
        export: path("KIONOV_KH_HEAT_R_EXPORT_A")?,
        imported: path("KIONOV_KH_HEAT_R_RETURNED_A")?,
    };
    let digests = || -> Result<Vec<_>> {
        [&files.original, &files.export, &files.imported, &template]
            .iter()
            .map(|p| store::file_hash(p))
            .collect()
    };
    let before = digests()?;
    let mut study = Study::sample();
    study.lang = Lang::De;
    study.preset()?;
    ensure!(
        study
            .case()
            .kh_static
            .as_ref()
            .is_none_or(|s| s.reference.is_none()),
        "no reference"
    );
    let project = serde_json::to_value(&study.project)?;
    let mut q = Rig::new(Study::sample());
    q.app = App::for_start(
        &q.ctx,
        study,
        None,
        Some(ReturnView {
            files: crate::entry::ReturnSources::Comparison(files.clone()),
            template: Some(template.clone()),
        }),
    );
    let dirty = q.app.dirty;
    finish(&mut q)?;
    for (lang, head, btn, code) in [
        (
            Lang::De,
            "Rückimport aus Dateien",
            "Prüfkopie vorbereiten",
            "DE",
        ),
        (
            Lang::It,
            "Reimportazione da file",
            "Prepara una copia di verifica",
            "IT",
        ),
    ] {
        q.app.study.lang = lang;
        for (width, height) in [(1440, 900), (1280, 720), (720, 680), (660, 540)] {
            q.width = width;
            q.height = height;
            visible(&mut q, head)?;
            visible(
                &mut q,
                lang.t("Original → Import", "Originale → Importazione"),
            )?;
            visible(&mut q, btn)?;
            visible(&mut q, "PROCASACLIMA 1.3.7")?;
            ensure!(
                !q.labels.iter().any(|(s, _)| matches!(
                    s.as_str(),
                    "A · Plan" | "B · Entwurf" | "A · Disegno" | "B · Proposta"
                )),
                "unrelated variants"
            );
            q.save(&out, &format!("Dateivergleich-{code}-{width}"))?;
        }
    }
    q.app.study.lang = Lang::De;
    q.width = 1440;
    q.height = 900;
    q.click_label(if cfg!(windows) {
        "Original und Import in Excel vergleichen"
    } else {
        "Excel-Messwerte prüfen"
    })?;
    visible(&mut q, "Original und Import in Excel")?;
    q.save(&out, "Messung-DE")?;
    q.app.study.lang = Lang::It;
    visible(&mut q, "Originale e importazione in Excel")?;
    q.save(&out, "Messung-IT")?;
    q.app.study.lang = Lang::De;
    #[cfg(windows)]
    if std::env::var("KIONOV_KH_MEASURE_UI_EXCEL").is_ok_and(|v| v == "R-A") {
        ensure!(
            files.original.file_name().unwrap() == "Probe-Original-R-A.xlsm"
                && files.imported.file_name().unwrap() == "Probe-R-A.xlsm"
                && files.export.file_name().unwrap() == "Haus-am-Hof-R-A.xlsx",
            "synthetic R-A only"
        );
        q.click_label("Geschlossene Dateien in Excel neu berechnen")?;
        finish(&mut q)?;
        visible(&mut q, "Excel-Vergleich im Ordner zeigen")?;
        visible(&mut q, "Abweichungen von gespeicherten Werten 0")?;
        visible(&mut q, "123.909,86   →   15.641,52")?;
        q.save(&out, "Messung-Ergebnis-DE")?;
        q.app.study.lang = Lang::It;
        visible(&mut q, "Mostra confronto nella cartella")?;
        visible(&mut q, "123.909,86")?;
        q.save(&out, "Messung-Ergebnis-IT")?;
        q.app.study.lang = Lang::De;
    }
    q.key(Key::Escape, false);
    visible(&mut q, "Rückimport aus Dateien")?;
    q.click_label("Prüfkopie vorbereiten")?;
    visible(&mut q, "120 Leerfelder ergänzen")?;
    q.key(Key::Escape, false);
    visible(&mut q, "Rückimport aus Dateien")?;
    q.click_label("Zurück zur Dateiauswahl")?;
    for (lang, button, code) in [
        (Lang::De, "Drei Dateien vergleichen", "DE"),
        (Lang::It, "Confronta tre file", "IT"),
    ] {
        q.app.study.lang = lang;
        for (width, height) in [(1440, 900), (1280, 720), (720, 680), (660, 540)] {
            q.width = width;
            q.height = height;
            visible(&mut q, button)?;
            q.save(&out, &format!("Dateiauswahl-{code}-{width}"))?;
        }
    }
    q.app.study.lang = Lang::De;
    q.width = 1440;
    q.height = 900;
    if std::env::var("KIONOV_KH_COMPANION_TEST").is_ok_and(|v| v == "R-A") {
        q.click_label("Begleitdatei sichern")?;
        for (width, height) in [(1440, 900), (1280, 720), (720, 680), (660, 540)] {
            q.width = width;
            q.height = height;
            visible(&mut q, "Prüfen und Begleitdatei erstellen")?;
            q.save(&out, &format!("Begleitdatei-{width}"))?;
        }
        q.width = 1440;
        q.height = 900;
        q.click_label("Prüfen und Begleitdatei erstellen")?;
        finish(&mut q)?;
        visible(&mut q, "Begleitdatei erstellt")?;
        visible(&mut q, "Ergebnisordner öffnen")?;
        q.save(&out, "Gesichert-DE")?;
        q.click_label("XLSX nachrechnen")?;
        visible(&mut q, "Mit Begleitdatei rechnen")?;
        q.app.study.lang = Lang::It;
        visible(&mut q, "Calcola con file integrativo")?;
        q.save(&out, "Ricalcolo-IT")?;
        q.click_label("Calcola con file integrativo")?;
        finish(&mut q)?;
        visible(&mut q, "XLSX ricalcolato in locale")?;
        visible(&mut q, "Apri cartella dei risultati")?;
        q.save(&out, "Risultato-IT")?;
        q.app.study.lang = Lang::De;
        visible(&mut q, "XLSX lokal nachgerechnet")?;
        q.save(&out, "Nachgerechnet-DE")?;
        q.height = 1300;
        q.click_label("Ergänzte Eingaben anzeigen")?;
        visible(&mut q, "2.283 belegte XLSX-Zellen")?;
        visible(&mut q, "Derselbe Wert steht in Wkw-idrico!E3")?;
        q.save(&out, "Belegung-DE")?;
        q.app.study.lang = Lang::It;
        visible(&mut q, "Lo stesso valore in Wkw-idrico!E3")?;
        q.save(&out, "Belegung-IT")?;
        q.app.study.lang = Lang::De;
        q.height = 900;
        q.idle();
        if let Some(s) = std::env::var_os("KIONOV_KH_STUDY_R") {
            let study_path = PathBuf::from(s);
            let hash = store::file_hash(&study_path)?;
            q.click_label("Mit gespeicherter Studie vergleichen")?;
            for (width, height) in [(1440, 900), (1280, 720), (660, 540)] {
                q.width = width;
                q.height = height;
                visible(&mut q, "Berechnungen vergleichen")?;
                q.save(&out, &format!("Studienauswahl-{width}"))?;
            }
            q.width = 1440;
            q.height = 900;
            q.click_label("Berechnungen vergleichen")?;
            finish(&mut q)?;
            visible(&mut q, "Studie und XLSX stimmen")?;
            visible(&mut q, "Studienvergleich im Ordner zeigen")?;
            q.save(&out, "Studie-DE")?;
            q.app.study.lang = Lang::It;
            visible(&mut q, "Studio e XLSX coincidono")?;
            q.save(&out, "Studie-IT")?;
            q.app.study.lang = Lang::De;
            q.key(Key::Escape, false);
            visible(&mut q, "Berechnungen vergleichen")?;
            q.key(Key::Escape, false);
            visible(&mut q, "XLSX lokal nachgerechnet")?;
            ensure!(store::file_hash(&study_path)? == hash, "study changed");
        }
        if let Some(path) = std::env::var_os("KIONOV_KH_TEST_PAIRED_IMPORT_R") {
            let path = PathBuf::from(path);
            let hash = store::file_hash(&path)?;
            q.click_label("Mit importierter XLSM vergleichen")?;
            for (width, height) in [(1440, 900), (1280, 720), (660, 540)] {
                q.width = width;
                q.height = height;
                visible(&mut q, "Importwerte prüfen")?;
                q.save(&out, &format!("Importauswahl-{width}"))?;
            }
            q.width = 1440;
            q.height = 1300;
            q.click_label("Importwerte prüfen")?;
            finish(&mut q)?;
            visible(&mut q, "Import und ergänzte XLSX weichen ab")?;
            visible(
                &mut q,
                "Eingabefelder 29.752 · abweichend 135\nKennwerte 154 · abweichend 8\nFormelwerte 811.598 · abweichend 464",
            )?;
            visible(&mut q, "Gesamtkosten   ·   Gesamtkosten-Costi globali!R45")?;
            visible(
                &mut q,
                "XLSX ergänzt   123.909,86    →    Import   15.641,52",
            )?;
            q.save(&out, "Importkontrolle-DE")?;
            q.app.study.lang = Lang::It;
            visible(&mut q, "Differenze tra importazione e XLSX integrato")?;
            q.save(&out, "Importkontrolle-IT")?;
            q.app.study.lang = Lang::De;
            q.click_label("Eingabeabweichungen anzeigen")?;
            visible(&mut q, "Daten-Dati!D22")?;
            q.save(&out, "Importeingaben-DE")?;
            q.key(Key::Escape, false);
            visible(&mut q, "Importwerte prüfen")?;
            q.key(Key::Escape, false);
            visible(&mut q, "XLSX lokal nachgerechnet")?;
            ensure!(store::file_hash(&path)? == hash, "import changed");
            q.height = 900;
        }
        q.key(Key::Escape, false);
        visible(&mut q, "Mit Begleitdatei rechnen")?;
        q.key(Key::Escape, false);
        visible(&mut q, "Drei Dateien vergleichen")?;
    }
    q.width = 1280;
    q.height = 720;
    q.click_label("Drei Dateien vergleichen")?;
    finish(&mut q)?;
    visible(&mut q, "Rückimport aus Dateien")?;
    q.key(Key::Escape, false);
    visible(&mut q, "Drei Dateien vergleichen")?;
    ensure!(
        project == serde_json::to_value(&q.app.study.project)? && dirty == q.app.dirty,
        "unrelated model changed"
    );
    let mut wrong = files.clone();
    wrong.original = wrong.imported.clone();
    q.app = App::for_start(
        &q.ctx,
        Study::sample(),
        None,
        Some(ReturnView {
            files: crate::entry::ReturnSources::Comparison(wrong),
            template: Some(template.clone()),
        }),
    );
    finish(&mut q)?;
    visible(&mut q, "Verschiedene Projektdateien")?;
    q.save(&out, "Doppelte-Datei")?;
    ensure!(before == digests()?, "sources changed");
    Ok(())
}
