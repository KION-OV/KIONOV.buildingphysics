// Compiled only in a temporary copy of the public PLAN crate.
use std::path::{Path, PathBuf};

fn check_rooms(
    path: &Path,
    doc: &kern::Doc,
    book: &detail::Book,
    data: &serde_json::Value,
) -> usize {
    use std::collections::{BTreeMap, BTreeSet};
    let house = book.house.as_ref();
    let levels = house.map_or(1, |h| h.levels.len());
    let Some(records) = data["cad_ng"]["rooms"]["records"].as_array() else {
        return 0;
    };
    let mut stamps = BTreeMap::new();
    for level in 0..levels {
        let plan = house.map_or(doc, |h| h.doc(doc, level));
        let rooms = raeume::mit_oeffnung(plan, house, level);
        let labels = raumdaten::stamps(book, level, &rooms);
        assert_eq!(rooms.len(), labels.len());
        for (room, label) in rooms.iter().zip(labels).filter(|(_, l)| l.custom) {
            assert!(stamps
                .insert(label.key, (level, label.info, room.flaeche))
                .is_none());
        }
    }
    let mut slots = BTreeSet::new();
    let mut numbers = BTreeSet::new();
    for record in records {
        let key = record["key"].as_str().unwrap();
        let slot = record["slot"].as_str().unwrap();
        assert_eq!(record["state"], "linked");
        assert!(slots.insert(slot));
        let (level, info, actual) = stamps
            .remove(key)
            .unwrap_or_else(|| panic!("{} no room for {key}", path.display()));
        assert_eq!(record["ix"], level);
        assert!(numbers.insert((level, info.number.clone())));
        assert_eq!(record["info"]["number"], info.number);
        assert_eq!(record["info"]["name"], info.name);
        assert_eq!(record["info"]["usage"], info.usage);
        let supplied = record["last_area"].as_f64().unwrap();
        if (actual - supplied).abs() > 1e-5 {
            if house.is_some() || std::env::var_os("KH_STRICT_AREA").is_some() {
                panic!(
                    "{} {} CAD {:.4} BP {:.4}",
                    path.display(),
                    info.number,
                    actual,
                    supplied
                );
            }
            println!(
                "Check area {} {} CAD {:.4} BP {:.4}",
                path.display(),
                info.number,
                actual,
                supplied
            );
        }
    }
    assert!(stamps.is_empty());
    slots.len()
}

fn geometry(files: &[PathBuf]) -> Result<(), String> {
    let mut count = 0;
    let mut phases = 0;
    for path in files {
        let raw = std::fs::read(path).map_err(|e| e.to_string())?;
        let data: serde_json::Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        let ((doc, book), legacy) =
            detail::decode_project(&raw).map_err(|e| format!("{} {e}", path.display()))?;
        // Portable dossier geometry has no project identifiers. The editable
        // working copies have both a registered format and object identities.
        if legacy {
            assert!(data.get("format_version").is_none());
            assert!(data.get("identities").is_none());
            assert!(data["cad_ng"].get("meta").is_none());
        } else {
            assert_eq!(data["format_version"], 1);
            assert!(data["identities"].is_array());
        }
        kern::validate(&doc)?;
        if !book.phases.is_empty() {
            phases += 1;
            phasen::check_quantities(&doc, &book, path)?;
        }
        for body in &book.volumes.bodies {
            body.check()?;
            assert_eq!(body.kind, baukoerper::Kind::Roof);
            let area = body
                .triangles()
                .iter()
                .map(|t| platte::flaeche(t) * body.area_factor())
                .sum::<f64>();
            assert!((area - body.net()).abs() < 1e-6);
            let lines = body.ridge_lines();
            assert!(!lines.is_empty());
            let length = lines.iter().map(|(a, b)| a.dist(*b)).sum::<f64>();
            let top = body.z + body.summit();
            println!(
                "Plan roof {} {:.7} m² ridge {:.6} m top {:.7} m",
                body.id, area, length, top
            );
        }
        count += check_rooms(path, &doc, &book, &data);
    }
    println!(
        "Plan kernel confirmed {} projects and {count} linked rooms, {phases} phase comparisons",
        files.len()
    );
    Ok(())
}

fn roundtrip(paths: &[PathBuf]) -> Result<(), String> {
    if paths.len() != 3 || paths[1].exists() || paths[2].exists() {
        return Err("Input, new .kplan and new .json required".into());
    }
    let raw = std::fs::read(&paths[0]).map_err(|e| e.to_string())?;
    let ((d, b), old) = detail::decode_project(&raw)?;
    assert!(!old);
    modellkern::migrate(&paths[0], &paths[1])?;
    let (doc, book, revision) = modellkern::load(&paths[1])?;
    assert_eq!(doc, d);
    assert_eq!(book, b);
    let bytes = detail::encode(&doc, &book);
    assert_eq!(detail::decode(bytes.as_bytes())?, (doc, book));
    use std::io::Write;
    std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&paths[2])
        .and_then(|mut f| f.write_all(bytes.as_bytes()))
        .map_err(|e| e.to_string())?;
    println!(
        "KIONOV.plan roundtrip {} {}",
        revision.number, revision.digest
    );
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next();
    let paths = args.map(PathBuf::from).collect::<Vec<_>>();
    match mode.as_deref().and_then(|x| x.to_str()) {
        Some("--geometry") if !paths.is_empty() => geometry(&paths),
        Some("--roundtrip") => roundtrip(&paths),
        _ => Err("Expected --geometry or --roundtrip".into()),
    }
}
