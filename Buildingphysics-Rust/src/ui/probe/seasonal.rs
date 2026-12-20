//! Independent hourly controls for shading and ventilation.
use super::*;

fn reveal_profile(q: &mut Rig, label: &str) -> Result<()> {
    for _ in 0..15 {
        q.idle();
        let bottom = q.height as f32 - 132.;
        let pos = q
            .labels
            .iter()
            .find(|(t, _)| t.trim() == label)
            .map(|p| p.1);
        if pos.is_some_and(|p| p.x > 0. && p.x < q.width as f32 && p.y > 146. && p.y < bottom) {
            return Ok(());
        }
        let offset = if pos.is_some_and(|p| p.y < 146.) {
            156.
        } else {
            -156.
        };
        kh_scroll(q, q.width as f32 - 145., bottom - 94., offset);
    }
    anyhow::bail!(
        "Control {label} · {:?}",
        q.labels.iter().rev().take(17).collect::<Vec<_>>()
    )
}

#[test]
#[ignore = "renders the actual room inspector in two languages"]
fn summer_profile_in_room_inspector() -> Result<()> {
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    for (l, tag, w, h) in [(Lang::De, "DE", 1440, 980), (Lang::It, "IT", 720, 710)] {
        let mut s = Study::sample();
        s.lang = l;
        s.selected = 1;
        s.preset()?;
        let original = store::fingerprint(&s.project.cases[0]);
        let mut q = Rig::new(s);
        q.width = w;
        q.height = h;
        q.idle();
        q.nav(Page::Rooms)?;
        if w < 940 {
            q.click_label(l.t("Eigenschaften", "Proprietà"))?;
        }
        ensure!(q.app.study.output(Method::Energy).is_some(), "base");
        let night = l.t(
            "Nachtlüftung nur Mai bis September",
            "Ricambio notturno solo da maggio a settembre",
        );
        let shade = l.t(
            "Verschattung nur Mai bis September",
            "Ombreggiamento solo da maggio a settembre",
        );
        reveal_profile(&mut q, night)?;
        q.click_label(night)?;
        ensure!(
            q.app.study.case().usage.summer_night_air && !q.app.study.case().usage.summer_shade,
            "night"
        );
        ensure!(
            q.app.study.output(Method::Energy).is_none(),
            "expired energy"
        );
        reveal_profile(&mut q, shade)?;
        q.click_label(shade)?;
        ensure!(
            q.app.study.case().usage.summer_shade && q.app.study.case().usage.summer_night_air,
            "shade"
        );
        ensure!(q.app.study.output(Method::Light).is_some(), "light");
        q.save(&dir, &format!("Sommer-{tag}"))?;
        let path = dir.join(format!("Profil-{tag}.kionovbp"));
        ensure!(!path.exists(), "test file");
        q.app.study.save(&path)?;
        let back = Study::open(&path)?;
        ensure!(
            back.case().usage.summer_shade && back.case().usage.summer_night_air,
            "save"
        );
        ensure!(back.output(Method::Energy).is_none(), "saved energy");
        ensure!(store::fingerprint(&back.project.cases[0]) == original, "A");
        q.click_label(shade)?;
        reveal_profile(&mut q, night)?;
        q.click_label(night)?;
        ensure!(
            q.app.study.output(Method::Energy).is_some(),
            "previous calculation"
        );
        println!("BP-ROOM-PROFILE {tag} {w} {h} OK");
    }
    Ok(())
}

#[test]
#[ignore = "local annual synthetic study with no evidence or Excel attachments"]
fn summer_profile_residential_year() -> Result<()> {
    let path = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_STUDY")?);
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    let hash = store::file_hash(&path)?;
    let mut study = Study::open(&path)?;
    let project = &study.project;
    ensure!(
        project.sample
            && project.cases.len() == 2
            && project.site.city == "Bolzano"
            && project.weather.hours.len() == 8760
            && study.link.is_none()
            && project
                .cases
                .iter()
                .all(|c| c.kh_static.as_ref().is_some_and(|s| s.example
                    && s.audit.evidence.is_empty()
                    && s.reference.is_none())),
        "unlinked example"
    );
    study.selected = 1;
    let original = store::fingerprint(&study.project.cases[0]);
    let u = &study.case().usage;
    ensure!(
        !u.summer_shade
            && !u.summer_night_air
            && u.shade == 0.38
            && u.night_air == 1.5
            && study.case().per_zone.is_empty(),
        "year-round controls"
    );
    let Some(Output::Energy(old)) = study.output(Method::Energy) else {
        anyhow::bail!("year")
    };
    let (old_heat, old_cool) = (old.heat, old.cool);
    let mut annual = Vec::new();
    for (shade, night) in [(false, false), (true, false), (false, true), (true, true)] {
        let u = &mut study.project.cases[1].usage;
        u.summer_shade = shade;
        u.summer_night_air = night;
        ensure!(
            study.output(Method::Energy).is_some() == (!shade && !night),
            "freshness"
        );
        let record = calculate(
            &study.project,
            1,
            study.zone,
            Method::Energy,
            &dir,
            &Cancel::default(),
        )?;
        let Output::Energy(e) = &record.result else {
            unreachable!()
        };
        ensure!(
            e.hours == 8760 && e.monthly.len() == 12 && e.imbalance_wh < 1.,
            "balance"
        );
        if !shade && !night {
            ensure!(
                (e.heat - old_heat).abs() < 1e-6 && (e.cool - old_cool).abs() < 1e-6,
                "legacy"
            )
        }
        println!(
            "BP-SUMMER {shade} {night} {:.8} {:.8} {:.8}",
            e.heat, e.cool, e.imbalance_wh
        );
        annual.push(serde_json::json!({"summer_shade":shade,"summer_night_air":night,"heat":e.heat,"cool":e.cool,"monthly":e.monthly}));
        if shade && night {
            ensure!(study.insert(record), "record");
        }
    }
    let file = dir.join("Sommerbetrieb.kionovbp");
    let results = dir.join("Stunden.json");
    ensure!(!file.exists() && !results.exists(), "paths");
    study.save(&file)?;
    let saved = Study::open(&file)?;
    ensure!(
        saved.output(Method::Energy).is_some()
            && store::fingerprint(&saved.project.cases[0]) == original,
        "reopen"
    );
    ensure!(hash == store::file_hash(&path)?, "original");
    store::write(&results, &serde_json::to_vec_pretty(&annual)?)?;
    Ok(())
}

#[test]
#[ignore = "opens a synthetic study with both hourly controls and the local station file"]
fn summer_profile_in_annual_comparison() -> Result<()> {
    let source = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_STUDY")?);
    let pin = store::file_hash(&source)?;
    let dir = std::path::PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    std::fs::create_dir_all(&dir)?;
    let mut study = Study::open(&source)?;
    ensure!(
        study.project.sample
            && study.project.cases.len() == 2
            && study.project.weather.hours.len() == 8760
    );
    study.lang = Lang::De;
    study.selected = 1;
    ensure!(study.case().usage.summer_shade && study.case().usage.summer_night_air);
    let mut q = Rig::new(study);
    q.width = 1440;
    q.height = 980;
    q.idle();
    q.nav(Page::Climate)?;
    kh_wait_for(&mut q, "Rechenklasse", 160)?;
    q.click_label("Vergleich")?;
    kh_wait_for(&mut q, "Ansätze", 220)?;
    q.click_label("Ansätze")?;
    for (l, tag, w, h) in [
        (Lang::De, "DE", 1440, 980),
        (Lang::It, "IT", 720, 710),
        (Lang::De, "Klein", 660, 540),
    ] {
        q.app.study.lang = l;
        q.width = w;
        q.height = h;
        q.idle();
        q.idle();
        q.save(&dir, &format!("Profil-{tag}"))?;
        let expected = l.t("Nur Mai–Sep.", "Solo Mag–Set");
        let text = q.labels.iter().find(|(t, _)| t.starts_with(expected));
        ensure!(
            text.is_some_and(|(t, pos)| t.matches("9/9").count() == 2
                && pos.y > 105.
                && pos.y < h as f32 - 40.),
            "seasonal note {tag} · {:?}",
            q.labels.iter().map(|(t, _)| t).collect::<Vec<_>>()
        );
        let visible = |q: &Rig, name: &str| {
            q.labels
                .iter()
                .any(|(t, pos)| t == name && pos.y > 112. && pos.y + 10. <= h as f32 - 52.)
        };
        ensure!(
            visible(&q, l.t("Nettofläche", "Superficie netta")),
            "first row {tag}"
        );
        if w == 660 {
            for _ in 0..15 {
                if visible(&q, "Interne Gewinne") {
                    break;
                }
                kh_scroll(&mut q, 310., h as f32 - 85., -97.);
            }
            q.save(&dir, "Profil-Ende")?;
            ensure!(visible(&q, "Interne Gewinne"), "last row {tag}");
        }
        println!("BP-SEASON-NOTE {tag} {w} {h} OK");
    }
    q.app.choose_case(0);
    kh_wait_for(&mut q, "Ansätze", 140)?;
    ensure!(!q.labels.iter().any(|(t, _)| t.contains("Mai–Sep.")), "A");
    ensure!(store::file_hash(&source)? == pin);
    Ok(())
}
