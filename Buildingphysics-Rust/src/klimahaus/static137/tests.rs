//! Integration tests on a locally installed, licensed workbook. No workbook
//! content or environmental files are part of the test suite.
use super::*;
fn matrix() -> Result<()> {
    let t = Template::load(None)?;
    let path = std::env::var("KIONOV_KH_REFERENCE")?;
    let mut study = Study::open(Path::new(&path))?;
    let p = &study.project;
    ensure!(
        p.uid == "DEMO-HUELLE-6" && p.sample && p.cases.len() == 2,
        "Haus am Hof"
    );
    let c = &p.cases[0];
    let cfg = Settings::for_case(p, c);
    let known = calculate(&t, p, c, &cfg, false)?;
    let guided = services::check_template(&t)?;
    ensure!(guided >= 5755, "Eingabefelder / Campi");
    eprintln!("{guided} · Eingabefelder / Campi");
    let mut renamed = cfg.clone();
    renamed
        .fields
        .insert(format!("{GENERAL}!E13"), "Haus Hof 17".into());
    ensure!(
        plan(&t, p, c, &renamed)?.fields[&format!("{GENERAL}!E13")].display() == "Haus Hof 17",
        "Name"
    );
    renamed
        .fields
        .insert(format!("{GENERAL}!E13"), "../Beispiel".into());
    ensure!(plan(&t, p, c, &renamed).is_err(), "Name");
    ensure!(
        known.result.num("heat").is_some_and(|x| x > 0.) && known.result.seasonal_sum_ok,
        "Monthly check"
    );
    for (field, v) in [
        ("I17", Input::Number(12000.)),
        ("I6", Input::Number(2.5)),
        ("I15", Input::Flag(true)),
        ("G18", Input::Text("x".into())),
        ("F10", 1.0.into()),
        ("I7", Input::Number(999.)),
    ] {
        let mut bad = cfg.clone();
        bad.fields.insert(format!("{OBJECT}!{field}"), v);
        ensure!(plan(&t, p, c, &bad).is_err(), "Guard {field}");
    }
    for (group, province, city) in [(1, 1, 1), (1, 67, 2), (2, 9, 83), (3, 1, 1)] {
        let mut set = cfg.clone();
        set.station(group, province, city, Some(300.))?;
        let calc = calculate(&t, p, c, &set, false)?;
        let r = &calc.result;
        eprintln!(
            "group {group}, province {province}, site {city} · {} ° {} kWh · {:?}",
            r.string("zone"),
            r.string("heat"),
            r.issues
        );
        ensure!(
            r.num("heat").is_some_and(|n| n.is_finite() && n >= 0.)
                && !r.errors.contains_key("climate"),
            "climate group {group}"
        );
        ensure!(!r.current(p, c), "model link");
    }
    let mut custom = cfg.clone();
    custom.station(4, 1, 1, Some(300.))?;
    let other = calculate(&t, p, c, &custom, false)?;
    ensure!(
        other.result.annual_complete() && other.result.num("heat").is_some_and(|x| x > 0.),
        "Eigene Klimadaten"
    );
    for (id, val) in [
        (format!("{OBJECT}!I16"), Input::from(2usize)),
        (format!("{}!P6", station::SHEET), Input::Blank),
        (format!("{}!FZ6", station::SHEET), Input::from(30usize)),
    ] {
        let mut bad = custom.clone();
        bad.fields.insert(id.clone(), val);
        ensure!(plan(&t, p, c, &bad).is_err(), "Guard {id}");
    }
    let mut second = custom.clone();
    second.station(4, 1, 2, Some(300.))?;
    for (a, b) in station::items(Lang::De, 1)
        .iter()
        .zip(station::items(Lang::It, 2))
    {
        second
            .fields
            .insert(b.id(), Input::from_value(t.book.stored(t.input(&a.id())?))?);
    }
    second
        .fields
        .insert(format!("{}!D7", station::SHEET), "Test 02".into());
    let other2 = calculate(&t, p, c, &second, false)?;
    ensure!(
        other2.result.string("climate") == "Test 02"
            && other.result.num("heat") == other2.result.num("heat"),
        "Station 02"
    );
    eprintln!(
        "Klimafeld 4 · {} · {} · {:?}",
        other.result.string("climate"),
        other.result.string("heat"),
        other.result.issues
    );
    apply(
        &mut study,
        include_bytes!("../../../Beispiel/KlimaHaus-Prueffaelle.json"),
    )?;
    let p = &study.project;
    for (i, c) in p.cases.iter().enumerate() {
        let mut cfg = Settings::for_case(p, c);
        let initial = calculate(&t, p, c, &cfg, false)?;
        if i == 1 {
            ensure!(
                initial.plan.products.len() >= 40
                    && initial
                        .plan
                        .products
                        .iter()
                        .all(|slot| slot.filled(&initial.plan.fields)),
                "Product assignment"
            );
            ensure!(
                initial.result.num("gwp_lifecycle").is_some()
                    && initial.result.num("water_fraction").is_some(),
                "Nature"
            );
            let outcome = |id: &str| {
                initial
                    .result
                    .review
                    .checks
                    .iter()
                    .find(|x| x.id == id)
                    .map(|x| x.outcome)
            };
            ensure!(
                initial.result.num("nature_score").is_some_and(|x| x < 250.)
                    && initial.result.num("icc").is_some_and(|x| x > 250.)
                    && outcome("nature-icc") == Some(review::Outcome::Failed)
                    && outcome("nature-program") == Some(review::Outcome::Failed)
                    && outcome("nature-water") == Some(review::Outcome::Review)
                    && outcome("nature-water-days") == Some(review::Outcome::Failed),
                "Nature · ICC"
            );
            let room = initial
                .result
                .review
                .light_rooms
                .first()
                .context("Nature · Tageslicht")?;
            ensure!(
                (room.net_m2 - 34.5848).abs() < 1e-5
                    && room.glass_m2.is_some_and(|x| x > 0.)
                    && room
                        .grid
                        .as_ref()
                        .is_some_and(|g| g.points > 0 && g.mean.is_finite() && g.mean > 0.),
                "Raumlicht · {:?}",
                room.notes
            );
        }
        let mut v = cfg.clone();
        v.internal_mass = true;
        let inside = calculate(&t, p, c, &v, false)?;
        ensure!(
            inside.plan.fields.contains_key("innen-int!E8"),
            "Internal mass"
        );
        cfg.gauge = Some(crate::klimahaus::geometry::Gauge {
            foundation: crate::klimahaus::geometry::Foundation::Raft,
            ..Default::default()
        });
        let exterior = calculate(&t, p, c, &cfg, true)?;
        let field = |addr: &str| {
            exterior.plan.fields[&format!("{OBJECT}!{addr}")]
                .number()
                .unwrap()
        };
        let area = 88. + 40. * 0.18 + 4. * 0.18 * 0.18;
        ensure!((field("F9") - 2. * area).abs() < 1e-6, "Exterior area");
        ensure!(
            (field("F11") - area * (3.33 + 0.496 + 2.75 + if i == 0 { 0.486 } else { 0.3302 }))
                .abs()
                < 1e-6,
            "Exterior volume"
        );
        ensure!(
            exterior
                .result
                .sections
                .iter()
                .all(|s| s.engine_errors == 0),
            "Static engine"
        );
        ensure!(
            !exterior
                .result
                .review
                .checks
                .iter()
                .any(|q| q.id == "renewable" || q.id == "ren-primary"),
            "Cancelled criteria"
        );
        let mut special = c.clone();
        let cold = special.model.zones[0].id.clone();
        special.model.shell.boundary.unheated.insert(cold);
        let altered = calculate(&t, p, &special, &cfg, false)?;
        ensure!(
            altered
                .plan
                .fields
                .iter()
                .any(|(label, v)| label.ends_with("!AG6") && v.number() == Some(23.)),
            "Unheated wall"
        );
        let mut special = c.clone();
        special.model.shell.boundary.buried.insert(1);
        let altered = calculate(&t, p, &special, &cfg, false)?;
        ensure!(
            altered
                .plan
                .fields
                .iter()
                .any(|(label, v)| label.ends_with("!AG6") && v.number() == Some(10.)),
            "Soil wall"
        );
    }
    Ok(())
}
#[test]
#[ignore = "licensed local ProCasaClima 1.3.7 and the synthetic Haus am Hof example"]
fn static_137_matrix() -> Result<()> {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(matrix)?
        .join()
        .unwrap()
}

pub(super) use super::house::dach;
fn roof_case() -> Result<()> {
    let source = PathBuf::from(std::env::var("KIONOV_KH_REFERENCE")?);
    let pitch = 35f64;
    let cos = pitch.to_radians().cos();
    let study = dach::gable(&source, pitch)?;
    let t = Template::load(None)?;
    for (index, case) in study.project.cases.iter().enumerate() {
        let p = &study.project;
        let cfg = Settings::for_case(p, case);
        let inv = crate::klimahaus::derive(p, case)?;
        let ext = inv.exterior.as_ref().unwrap();
        let band = &ext.bands[&1];
        ensure!((band.gross_m2 - 95.3296).abs() < 1e-5, "area");
        let sum = ext.roofs.values().map(|q| q.slope.roof_m2).sum::<f64>();
        ensure!((sum - band.gross_m2 / cos).abs() < 1e-5, "inclined area");
        let sections = crate::klimahaus::details::derive(&study, index, &inv, Lang::De);
        let eave = sections
            .details
            .iter()
            .find(|q| q.name == "Traufe")
            .context("Traufe")?;
        let verge = sections
            .details
            .iter()
            .find(|q| q.name == "Ortgang")
            .context("Ortgang")?;
        ensure!(eave.key != verge.key, "Dachrand");
        for (detail, expected) in [(eave, pitch.to_radians().tan()), (verge, 0.)] {
            let first = detail
                .shapes
                .iter()
                .find(|s| s.label == "B1")
                .context("Dachaufbau")?;
            let u = first.points[1].v() - first.points[0].v();
            ensure!((u.y / u.x - expected).abs() < 1e-6, "Schnittneigung");
            let mm = detail
                .layers
                .iter()
                .filter(|v| v.id.starts_with('B'))
                .map(|v| v.mm)
                .sum::<f64>();
            ensure!(
                (detail.dimensions.last().unwrap().mm - mm / cos).abs() < 1e-6,
                "Höhenmaß"
            );
        }
        ensure!(
            band.gross_m3 > band.gross_m2 * (2.75 + 0.36 / cos),
            "pitched volume"
        );
        ensure!(
            inv.views.iter().filter(|v| v.cut_y_m.is_some()).any(|v| v
                .shapes
                .iter()
                .any(|s| s.layer == "KH-OUTER" && s.points.len() == 5)),
            "section"
        );
        let run = calculate(&t, p, case, &cfg, false)?;
        let mut az = BTreeSet::new();
        let mut calc_area = 0.;
        for r in 8..=107 {
            if run
                .plan
                .fields
                .get(&format!("{OUTSIDE}!G{r}"))
                .and_then(Input::number)
                == Some(pitch)
            {
                az.insert(run.plan.fields[&format!("{OUTSIDE}!F{r}")].display());
                calc_area += run.plan.fields[&format!("{OUTSIDE}!E{r}")]
                    .number()
                    .unwrap();
            }
        }
        ensure!(
            az.len() == 2 && (calc_area - sum).abs() < 1e-6,
            "azimuth · {az:?} · {sum} / {calc_area}"
        );
        ensure!(
            run.result.seasonal_sum_ok,
            "months · {} · {:?} · {:?}",
            case.name,
            run.result.errors,
            run.result.months
        );
        ensure!(run.result.annual_complete(), "annual");
        let mut no_emitter = cfg.clone();
        no_emitter.fields.remove(&format!("{HEAT}!L7"));
        let missing = calculate(&t, p, case, &no_emitter, false)?;
        ensure!(
            !missing.result.annual_complete()
                && missing.result.issues.iter().any(|k| k == "heat-emission"),
            "Missing emitter"
        );
        eprintln!(
            "{} · {:?} · {} m² · {} m³ · {} kWh",
            case.name,
            az,
            sum,
            band.gross_m3,
            run.result.string("heat")
        );
    }
    if let Some(target) = std::env::var_os("KIONOV_KH_ROOF_CASE") {
        let path = Path::new(&target);
        ensure!(!path.exists(), "Neues Ziel / Nuovo file");
        study.save(path)?;
    }
    Ok(())
}
#[test]
#[ignore = "licensed local ProCasaClima template and Haus am Hof"]
fn static_137_roof() -> Result<()> {
    std::thread::Builder::new()
        .stack_size(96 * 1024 * 1024)
        .spawn(roof_case)?
        .join()
        .unwrap()
}
