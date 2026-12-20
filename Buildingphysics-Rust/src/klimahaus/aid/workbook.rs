//! Round-trip the exported text in memory through both unmodified XLSM
//! helpers. Only cell values and formulas are read. No VBA or external links.
use super::*;
use kionov_rechenblatt::{Book, Calculation, Value};
use std::io::{Cursor, Read};
use std::path::PathBuf;

fn load(path: &Path, pin: &str) -> Result<Book> {
    let bytes = fs::read(path)?;
    ensure!(store::hash(&bytes) == pin, "ZIP");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let index = zip
        .file_names()
        .position(|v| v.ends_with(".xlsm"))
        .context("XLSM")?;
    let mut xlsm = vec![];
    zip.by_index(index)?.read_to_end(&mut xlsm)?;
    Book::read(Cursor::new(xlsm))
}

fn put(
    book: &Book,
    calc: &mut Calculation<'_>,
    tab: usize,
    path: &Path,
    cols: &str,
    rows: usize,
) -> Result<()> {
    let sheet = &book.sheets()[tab];
    let data = fs::read_to_string(path)?;
    ensure!(data.lines().count() == rows, "{sheet} · Zeilen");
    for (i, row) in data.lines().enumerate() {
        let values = row.split('\t').collect::<Vec<_>>();
        ensure!(values.len() == cols.len(), "{sheet} · Spalten");
        for (c, v) in cols.chars().zip(values) {
            let address = format!("{c}{}", i + 2);
            let key = book.key(sheet, &address)?;
            let numeric = match tab {
                1 => c != 'A',
                2 => c == 'C' || c == 'D',
                3 => c == 'D',
                4 => true,
                6 => c != 'E',
                _ => unreachable!(),
            };
            let value = if v.is_empty() {
                Value::Empty
            } else if numeric {
                Value::Number(v.replace(',', ".").parse::<f64>()?)
            } else {
                Value::from(v)
            };
            calc.set(key, value.clone())?;
            if !v.is_empty() && !numeric {
                ensure!(
                    matches!(calc.allowed(key, &value), Ok(true)),
                    "{sheet} · {address} · {v}"
                );
            }
        }
    }
    Ok(())
}

fn read(
    book: &Book,
    calc: &mut Calculation<'_>,
    tab: usize,
    coord: &str,
    expect: f64,
) -> Result<()> {
    let k = book.key(&book.sheets()[tab], coord)?;
    let v = calc.value(k);
    ensure!(
        v.number().is_some_and(|x| close(x, expect)),
        "{} · {v} / {expect}",
        book.label(k)
    );
    Ok(())
}

fn verify(book: &Book, path: &Path, a: &Aid) -> Result<()> {
    assert!(a.ready_levels() && a.levels.len() <= 5);
    assert!(
        a.ready_vertical() && a.ready_horizontal(),
        "{:?}",
        a.warnings
    );
    let mut c = book.calculation();
    put(book, &mut c, 1, &path.join("BGF-A2.tsv"), "ABCDE", 17)?;
    put(
        book,
        &mut c,
        2,
        &path.join("Horizontal-A2.tsv"),
        "ABCD",
        299,
    )?;
    put(book, &mut c, 3, &path.join("Vertikal-A2.tsv"), "ABCD", 299)?;
    for level in &a.levels {
        read(book, &mut c, 1, &format!("F{}", level.row), level.volume_m3)?;
    }
    read(
        book,
        &mut c,
        1,
        "B19",
        a.levels.iter().map(|q| q.gross_m2).sum(),
    )?;
    read(
        book,
        &mut c,
        1,
        "F19",
        a.levels.iter().map(|q| q.volume_m3).sum(),
    )?;
    for q in &a.horizontal {
        read(book, &mut c, 2, &format!("E{}", q.row), q.gross_m2)?;
    }
    for i in a.horizontal.len() + 2..=300 {
        let k = book.key(&book.sheets()[2], &format!("E{i}"))?;
        assert_eq!(c.value(k), Value::from(""), "{}", book.label(k));
    }
    for q in &a.vertical {
        read(book, &mut c, 3, &format!("D{}", q.row), q.gross_m2)?;
    }
    assert!(c.first_failure().is_none());
    println!(
        "BP-AID-BOOK {:?} {} {} {} {} OK",
        a.language,
        a.variant,
        a.levels.len(),
        a.horizontal.len(),
        a.vertical.len()
    );
    Ok(())
}

#[test]
#[ignore = "Local sample and both original 2026 planning ZIPs"]
fn planning_aid_workbooks() -> Result<()> {
    let source = PathBuf::from(std::env::var("KIONOV_KH_AID_PROJECT")?);
    let project = fs::read(&source)?;
    let study = Study::open(&source)?;
    ensure!(study.project.sample, "sample");
    let out = PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    for l in [Lang::De, Lang::It] {
        let zip = PathBuf::from(std::env::var(l.t("KIONOV_KH_AID_DE", "KIONOV_KH_AID_IT"))?);
        let root = out.join(l.t("DE", "IT"));
        export(&study, &root, l)?;
        for (i, c) in study.project.cases.iter().enumerate() {
            let settings = Settings::for_case(&study.project, c);
            let inv = derive_with(&study.project, c, &settings)?;
            let q = Sheets::new(&inv, settings.surfaces_confirmed)?;
            let a = Aid::derive(&study.project, c, &settings, &inv, &q, l);
            let book = load(&zip, a.source_sha256)?;
            verify(&book, &root.join(format!("V{:02}", i + 1)), &a)?;
            assert_eq!(store::hash(&fs::read(&zip)?), a.source_sha256);
        }
    }
    assert_eq!(fs::read(&source)?, project);
    Ok(())
}

#[test]
#[ignore = "Both local Nature-Radon workbooks · DE / IT"]
fn planning_aid_radon() -> Result<()> {
    use static137::review::radon::{self as map, Protection};
    let project = PathBuf::from(std::env::var("KIONOV_KH_AID_PROJECT")?);
    let s = Study::open(&project)?;
    let c = s.case();
    let cfg = Settings::for_case(&s.project, c);
    let inv = derive_with(&s.project, c, &cfg)?;
    let q = Sheets::new(&inv, cfg.surfaces_confirmed)?;
    let out = PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    fs::create_dir_all(&out)?;
    for l in [Lang::De, Lang::It] {
        let zip = PathBuf::from(std::env::var(l.t("KIONOV_KH_AID_DE", "KIONOV_KH_AID_IT"))?);
        let a = Aid::derive(&s.project, c, &cfg, &inv, &q, l);
        let book = load(&zip, a.source_sha256)?;
        let mut calc = book.calculation();
        let k = |i| book.key(&book.sheets()[7], &format!("D{i}")).unwrap();
        let choice = |yes: bool| {
            if yes {
                l.t("Ja", "Si")
            } else {
                l.t("Nein", "No")
            }
        };
        let mut n = 0;
        let mut pasted = 0;
        let mut keys = std::collections::BTreeMap::<String, u32>::new();
        for &d in map::TOWNS {
            *keys.entry(d.key(l)).or_default() += 1;
            let name = Value::from(d.key(l).as_str());
            assert_eq!(calc.allowed(k(3), &name), Ok(true), "{}", d.0);
            calc.set(k(3), name)?;
            for bits in 0..32_u8 {
                for i in 5..=9 {
                    calc.set(k(i), Value::from(choice(bits & (1 << (i - 5)) != 0)))?;
                }
                read(&book, &mut calc, 7, "D4", d.indicator(l).into())?;
                let answer = calc
                    .value(k(if l == Lang::De { 13 } else { 12 }))
                    .to_string();
                let text = answer
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase();
                let high = d.indicator(l) > 200;
                let contact = bits & 1 != 0;
                assert!(text.contains(l.t("basis", "base")), "{} · {answer}", d.0);
                assert_eq!(text.contains(" 1"), high && !contact, "{answer}");
                assert_eq!(text.contains(" 2"), contact, "{answer}");
                assert_eq!(
                    text.contains(l.t("bedeutende", "significativi")),
                    contact && high,
                    "{answer}"
                );
                n += 1;
            }
            for contact in [true, false] {
                let survey = Protection {
                    municipality: Some(d.0),
                    contact: Some(contact),
                    ..Default::default()
                };
                let sheet = map::kit::Sheet::new(d.1, contact, &survey, l).unwrap();
                // Use a dedicated test directory because an export must not
                // overwrite an existing destination, including on failure.
                if !matches!(d.0, 8 | 20 | 27 | 76 | 80 | 88 | 89) {
                    continue;
                }
                let dest = out.join(format!("Radon-{l:?}-{}-{contact}", sheet.code));
                fs::create_dir(&dest)?;
                sheet.write(&dest, l)?;
                let a = dest.join("Radon-D3.tsv");
                let b = dest.join("Radon-D5.tsv");
                if sheet.blocked.is_some() {
                    assert!(!a.exists() && !b.exists());
                    continue;
                }
                let place = fs::read_to_string(a)?;
                assert_eq!(place, format!("{}\r\n", d.key(l)));
                calc.set(k(3), Value::from(place.trim_end_matches(['\r', '\n'])))?;
                let answers = fs::read_to_string(b)?;
                assert_eq!(answers.lines().count(), 5);
                for (i, key) in answers.lines().enumerate() {
                    let v = if key.is_empty() {
                        Value::Empty
                    } else {
                        Value::from(key)
                    };
                    calc.set(k(i + 5), v)?;
                }
                read(&book, &mut calc, 7, "D4", d.indicator(l).into())?;
                assert_eq!(calc.value(k(5)), Value::from(choice(contact)));
                let answer = calc.value(k(sheet.official_row as usize)).to_string();
                assert!(answer.to_lowercase().contains(l.t("basis", "base")));
                pasted += 1;
            }
        }
        let mut source = std::collections::BTreeMap::<String, u32>::new();
        for i in 2..=117 {
            let key = book.key(&book.sheets()[9], &format!("M{i}"))?;
            *source.entry(book.stored(key).to_string()).or_default() += 1;
        }
        assert_eq!(keys, source);
        assert!(calc.first_failure().is_none());
        assert_eq!(n, 3712);
        assert_eq!(pasted, if l == Lang::De { 8 } else { 10 });
        assert_eq!(store::hash(&fs::read(&zip)?), a.source_sha256);
        println!("BP-AID-RADON {l:?} {n} {pasted} OK");
    }
    Ok(())
}

#[test]
#[ignore = "Nature DE / IT · actual daylight sheets and model"]
fn planning_aid_daylight() -> Result<()> {
    use static137::review::daylight::Use;
    let input = PathBuf::from(std::env::var("KIONOV_KH_AID_LIGHT")?);
    let bytes = fs::read(&input)?;
    let study = Study::open(&input)?;
    ensure!(study.project.sample && study.project.uid == "DEMO-HUELLE-6");
    let out = PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    for l in [Lang::De, Lang::It] {
        let zip = PathBuf::from(std::env::var(l.t("KIONOV_KH_AID_DE", "KIONOV_KH_AID_IT"))?);
        let root = out.join(format!("Light-{l:?}"));
        export(&study, &root, l)?;
        for (i, c) in study.project.cases.iter().enumerate() {
            let cfg = Settings::for_case(&study.project, c);
            let inv = derive_with(&study.project, c, &cfg)?;
            let q = Sheets::new(&inv, cfg.surfaces_confirmed)?;
            let a = Aid::derive(&study.project, c, &cfg, &inv, &q, l);
            let light = a.daylight.as_ref().context("Light")?;
            ensure!(light.ready(), "{:?}", light.warnings);
            assert!(light.single_from_use);
            assert_eq!(light.rooms.len(), 1);
            let r = &light.rooms[0];
            assert_eq!(
                (r.unit, r.role, r.row, r.panes.len()),
                (Some(1), Use::Living, 2, 2 + i)
            );
            assert!((r.required_m2 - 3.22672).abs() < 1e-10);
            assert!((r.glass_m2.unwrap() - [3.2539, 3.5239][i]).abs() < 1e-10);
            let book = load(&zip, a.source_sha256)?;
            let mut calc = book.calculation();
            let k =
                |col: char, i: usize| book.key(&book.sheets()[4], &format!("{col}{i}")).unwrap();
            let dir = root.join(format!("V{:02}", i + 1));
            let mut count = 0;
            for x in 2..362 {
                for col in "ABCDEFGHJ".chars() {
                    if "ABC".contains(col) && (x - 2) % 6 != 0 {
                        continue;
                    }
                    assert!(book.editable(k(col, x)));
                    calc.set(k(col, x), Value::Empty)?;
                    count += 1;
                }
            }
            assert_eq!(count, 2340);
            put(
                &book,
                &mut calc,
                4,
                &dir.join("Tageslicht-D2.tsv"),
                "DEFGH",
                360,
            )?;
            put(
                &book,
                &mut calc,
                4,
                &dir.join("Tageslicht-J2.tsv"),
                "J",
                360,
            )?;
            for pane in &r.panes {
                for col in "DGH".chars() {
                    let key = k(col, pane.row);
                    let value = calc.value(key);
                    if !value.is_empty() && (col != 'G' || l == Lang::It) {
                        assert_eq!(calc.allowed(key, &value), Ok(true));
                    }
                }
            }
            for (col, v) in [
                ('A', Value::Number(1.)),
                ('B', Value::Number(r.area_m2)),
                ('C', Value::from(r.key)),
            ] {
                if col != 'B' {
                    assert_eq!(calc.allowed(k(col, r.row), &v), Ok(true));
                }
                calc.set(k(col, r.row), v)?;
            }
            read(&book, &mut calc, 4, "M2", r.required_m2)?;
            let total = (2..=361)
                .filter_map(|row| calc.value(k('N', row)).number())
                .sum::<f64>();
            assert!((total - r.glass_m2.unwrap()).abs() < 1e-9);
            // Exercise every group, also those without a German select list.
            for j in 0..60 {
                let row = 2 + 6 * j;
                let kitchen = j % 2 == 1;
                let key = illumination::option(if kitchen { Use::Kitchen } else { Use::Living }, l)
                    .unwrap();
                let text = Value::from(key);
                if l == Lang::De && row >= 308 {
                    assert!(calc.options(k('C', row))?.is_empty());
                } else {
                    assert_eq!(calc.allowed(k('C', row), &text), Ok(true));
                }
                calc.set(k('A', row), Value::Number((j + 1) as f64))?;
                calc.set(k('B', row), Value::Number(35.))?;
                calc.set(k('C', row), text)?;
                read(
                    &book,
                    &mut calc,
                    4,
                    &format!("M{row}"),
                    if kitchen { 5. } else { 7. },
                )?;
                for offset in 0..6 {
                    let n = row + offset;
                    read(&book, &mut calc, 4, &format!("L{n}"), (j + 1) as f64)?;
                    for (col, v) in [('E', 2.), ('F', 2.2), ('G', 2.), ('H', 7.)] {
                        calc.set(k(col, n), Value::Number(v))?;
                    }
                    calc.set(k('J', n), Value::Empty)?;
                    read(&book, &mut calc, 4, &format!("N{n}"), 3.6874)?;
                    calc.set(k('J', n), Value::Number(1.25))?;
                    read(&book, &mut calc, 4, &format!("N{n}"), 1.25)?;
                }
            }
            assert!(calc.first_failure().is_none());
            assert_eq!(store::hash(&fs::read(&zip)?), a.source_sha256);
            eprintln!("BP-AID-DAYLIGHT {l:?} {} 60 780 {total:.6} OK", i + 1);
        }
    }
    assert_eq!(fs::read(&input)?, bytes);
    Ok(())
}

pub(crate) fn ventilated(study: &Study, list: &Path) -> Result<Study> {
    use static137::review::{
        air::{Route, Unit as Dwelling},
        daylight,
        mechanical::{Catalogue, Kind, Source, Unit},
    };
    let catalogue = Catalogue::register(&list)?;
    let point = |row| {
        catalogue
            .points
            .iter()
            .find(|p| p.row == row && p.kind == Kind::Central)
            .cloned()
            .context("VMC")
    };
    let mut trial = study.clone();
    for c in &mut trial.project.cases {
        let mut cfg = c.kh_static.clone().context("Nature")?;
        let zones = c
            .model
            .zones
            .iter()
            .enumerate()
            .filter(|(i, _)| daylight::heated(c, *i))
            .map(|(_, z)| z.id.clone())
            .collect();
        cfg.audit.indoor.units = vec![Dwelling {
            id: 1,
            name: "U1".into(),
            zones,
            route: Route::Mechanical,
            supply: [(1, 110.), (2, 95.)].into_iter().collect(),
            ..Default::default()
        }];
        for (number, start, flow, row) in [(1, 12, 110., 5), (2, 24, 95., 6)] {
            cfg.fields
                .insert(format!("{}!D{start}", static137::AIR), 1.0.into());
            cfg.audit.mechanical.devices.insert(
                number,
                Unit {
                    source: Source::Catalogue,
                    point: Some(point(row)?),
                    gross_flow: Some(flow),
                    ..Default::default()
                },
            );
        }
        cfg.reference = None;
        c.kh_static = Some(cfg);
    }
    // Use a clean study without any previous hourly runs. The reopened test
    // file also exercises the optional cross-platform offline guest test.
    trial.records.clear();
    Ok(trial)
}

#[test]
#[ignore = "Nature · verified model and reference catalogues"]
fn planning_aid_ventilation() -> Result<()> {
    let path = PathBuf::from(std::env::var("KIONOV_KH_AID_LIGHT")?);
    let list = PathBuf::from(std::env::var("KIONOV_KH_VMC")?);
    let bytes = fs::read(&path)?;
    let study = Study::open(&path)?;
    ensure!(study.project.sample && study.project.uid == "DEMO-HUELLE-6");
    let out = PathBuf::from(std::env::var("KIONOV_KH_TEST_DIR")?);
    let list_hash = store::file_hash(&list)?;
    let trial = ventilated(&study, &list)?;
    fs::create_dir_all(&out)?;
    let fixture = out.join("Nature-VMC.kionovbp");
    ensure!(!fixture.try_exists()?, "VMC");
    trial.save(&fixture)?;
    let trial = Study::open(&fixture)?;
    for l in [Lang::De, Lang::It] {
        let zip = PathBuf::from(std::env::var(l.t("KIONOV_KH_AID_DE", "KIONOV_KH_AID_IT"))?);
        let root = out.join(format!("VMC-{l:?}"));
        export(&trial, &root, l)?;
        let book = load(&zip, source_pin(l))?;
        let mut calc = book.calculation();
        let k = |col: char, i: usize| book.key(&book.sheets()[6], &format!("{col}{i}")).unwrap();
        let t = |col: char, i: usize| book.key(&book.sheets()[9], &format!("{col}{i}")).unwrap();
        for row in 2..=244 {
            let v = book.stored(t('J', row)).clone();
            assert_eq!(calc.allowed(k('E', 2), &v), Ok(true));
            calc.set(k('E', 2), v)?;
            assert_eq!(calc.value(k('F', 2)), book.stored(t('K', row)).clone());
        }
        for row in 2..=89 {
            for col in "ABCEG".chars() {
                assert!(book.editable(k(col, row)) && !book.is_formula(k(col, row)));
                calc.set(k(col, row), Value::Empty)?;
            }
            for col in "DFIJK".chars() {
                assert!(book.is_formula(k(col, row)));
            }
            for (col, v) in [('A', 1.), ('B', 123.76), ('C', 2.6), ('G', 2.)] {
                calc.set(k(col, row), Value::Number(v))?;
            }
            calc.set(k('E', row), book.stored(t('J', 6)).clone())?;
            for (col, v) in [
                ('D', 321.776),
                ('F', 140.),
                ('I', 1.),
                ('J', 128.7104),
                ('K', 280.),
            ] {
                read(&book, &mut calc, 6, &format!("{col}{row}"), v)?;
            }
        }
        for (i, c) in trial.project.cases.iter().enumerate() {
            let cfg = c.kh_static.as_ref().unwrap();
            let checked = static137::adjacent::thermal(c, cfg);
            let result = air::Ventilation::take(&checked, cfg, l).unwrap();
            let u = &result.units[0];
            ensure!(
                result.ready(),
                "{:?} · {:?}",
                result.warnings,
                u.devices.iter().map(|d| &d.warnings).collect::<Vec<_>>()
            );
            assert_eq!((u.design_m3h, u.reference_m3h), (Some(205.), Some(320.)));
            let dir = root.join(format!("V{:02}", i + 1));
            for (file, cols) in [("A2", "ABC"), ("E2", "E"), ("G2", "G")] {
                put(
                    &book,
                    &mut calc,
                    6,
                    &dir.join(format!("Lueftung-{file}.tsv")),
                    cols,
                    88,
                )?;
            }
            read(&book, &mut calc, 6, "D2", u.volume_m3)?;
            read(&book, &mut calc, 6, "J2", u.required_m3h)?;
            read(&book, &mut calc, 6, "K2", 140.)?;
            read(&book, &mut calc, 6, "K3", 180.)?;
            read(&book, &mut calc, 6, "I3", 1.)?;
            for row in 3..=89 {
                for col in "DJ".chars() {
                    assert_eq!(calc.value(k(col, row)).to_string(), "");
                }
                if row > 3 {
                    assert_eq!(calc.value(k('K', row)).to_string(), "");
                }
            }
            let mut bad = cfg.clone();
            bad.audit
                .mechanical
                .devices
                .get_mut(&1)
                .unwrap()
                .point
                .as_mut()
                .unwrap()
                .specific += 0.1;
            assert!(!air::Ventilation::take(&checked, &bad, l).unwrap().ready());
            // The assignment is complete but the design falls short even
            // though the two catalogue reference flows together suffice.
            assert!(
                u.design_m3h.unwrap() < u.required_m3h && u.reference_m3h.unwrap() > u.required_m3h
            );
            assert!((u.required_m3h - [246.31322977433138, 270.96053511931314][i]).abs() < 1e-8);
            if i == 0 {
                let ready = |q: &Settings| air::Ventilation::take(&checked, q, l).unwrap().ready();
                let mut missing = cfg.clone();
                missing.audit.indoor.units[0].zones.pop_first();
                assert!(!ready(&missing));
                let mut wrong = cfg.clone();
                wrong.audit.indoor.units[0].supply.insert(1, 111.);
                assert!(!ready(&wrong));
                let mut extra = cfg.clone();
                extra
                    .fields
                    .insert(format!("{}!D36", static137::AIR), 1.0.into());
                assert!(!ready(&extra));
                let mut count = cfg.clone();
                count
                    .fields
                    .insert(format!("{}!D12", static137::AIR), 1.5.into());
                assert!(!ready(&count));
                count
                    .fields
                    .insert(format!("{}!D12", static137::AIR), 2.0.into());
                let more = air::Ventilation::take(&checked, &count, l).unwrap();
                assert!(more.ready());
                assert_eq!(more.units[0].design_m3h, Some(205.));
                assert_eq!(more.units[0].reference_m3h, Some(460.));
            }
            let mut repeated = cfg.clone();
            let mut second = cfg.audit.indoor.units[0].clone();
            second.id = 2;
            repeated.audit.indoor.units.push(second);
            let second = air::Ventilation::take(&checked, &repeated, l).unwrap();
            assert!(!second.ready() && !second.units[1].devices[0].warnings.is_empty());
            let dest = out.join(format!("Mixed-{l:?}-{i}"));
            fs::create_dir(&dest)?;
            second.write(&dest, l)?;
            assert!(!dest.join("Lueftung-E2.tsv").exists() && dest.join("Lueftung.csv").is_file());
            eprintln!(
                "BP-AID-VMC {l:?} {} 88 440 243 {:.4} 320 205 OK",
                i + 1,
                u.required_m3h
            );
        }
        assert!(calc.first_failure().is_none());
        assert_eq!(store::hash(&fs::read(&zip)?), source_pin(l));
    }
    assert_eq!(store::file_hash(&list)?, list_hash);
    assert_eq!(fs::read(&path)?, bytes);
    Ok(())
}
