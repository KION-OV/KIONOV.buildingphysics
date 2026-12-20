use super::*;
fn line(index: usize) -> Line {
    Line {
        key: format!("AW01@2/1/{index}/1"),
        digest: store::fingerprint(&index),
        product: "AW01@2".into(),
        kind: Element::Wall,
        floor: 1,
        layer: index,
        path: 1,
        material: "Z".into(),
        name: "Holz".into(),
        positions: 2,
        area_m2: 36.,
        fraction: 0.25,
        thickness_m: 0.2,
        model_kg: 900.,
    }
}
fn chosen() -> Treatment {
    Treatment {
        component: 1,
        layer: 1,
        material: 2,
        checked: true,
    }
}
fn area() -> Summary {
    Summary {
        floors: vec![],
        unknown: vec![],
        open: 0,
        confirmed: true,
        above_m2: Some(100.),
        entered_m2: Some(100.),
        difference_m2: Some(0.),
    }
}
fn setup(n: usize) -> (Schedule, Audit) {
    let lines = (1..=n).map(line).collect::<Vec<_>>();
    let mut a = Audit::default();
    for q in &lines {
        a.wood.insert(q.key.clone(), q.decide(Some(chosen())));
    }
    (
        Schedule {
            lines,
            unassigned: vec![],
        },
        a,
    )
}

#[test]
fn no_credit_from_name_or_digest_alone() {
    let mut line = line(1);
    let mut map = Choices::new();
    assert_eq!(line.status(&map), State::Open);
    assert_eq!(line.treated_m2(), 9.);
    assert!((line.volume_m3() - 1.8).abs() < 1e-10);
    map.insert(line.key.clone(), line.decide(None));
    assert_eq!(line.status(&map), State::Omitted);
    map.insert(line.key.clone(), line.decide(Some(line.start())));
    assert_eq!(line.status(&map), State::Incomplete);
    let mut m = chosen();
    m.checked = false;
    map.insert(line.key.clone(), line.decide(Some(m)));
    assert_eq!(line.status(&map), State::Incomplete);
    map.insert(line.key.clone(), line.decide(Some(chosen())));
    assert_eq!(line.status(&map), State::Selected);
    line.digest = store::fingerprint(&"other");
    assert_eq!(line.status(&map), State::Stale);
    map.get_mut(&line.key)
        .unwrap()
        .treatment
        .as_mut()
        .unwrap()
        .material = 23;
    assert!(validate(&map).is_err());
}
#[test]
fn reject_coverings_and_incompatible_component_groups() {
    let mut q = line(1);
    let mut m = chosen();
    m.layer = 3;
    assert!(q.compatible(&m));
    q.kind = Element::Slab;
    m.component = 2;
    assert!(!q.compatible(&m));
    q.kind = Element::Partition;
    m.component = 3;
    m.layer = 5;
    m.material = 17;
    assert!(!q.compatible(&m));
    q.kind = Element::Wall;
    assert!(!q.compatible(&m));
    m.component = 1;
    assert!(q.compatible(&m));
    m.material = 15;
    assert!(!q.compatible(&m));
    q.kind = Element::Roof;
    assert_eq!(q.component(), 0);
    assert!(!q.component_allowed(3));
    assert!(q.component_allowed(4) && q.component_allowed(5));
}
#[test]
fn no_partial_workbook_for_overflow_stale_or_missing_area() {
    let (mut schedule, mut audit) = setup(CAPACITY + 1);
    let q = Proposal::new(schedule.clone(), &area(), &audit);
    assert_eq!(q.status, Status::Limit);
    assert!(q.totals.is_none() && q.entries.iter().all(|v| v.row.is_none()));
    let mut empty = area();
    empty.entered_m2 = None;
    empty.above_m2 = None;
    schedule.lines.pop();
    let q = Proposal::new(schedule.clone(), &empty, &audit);
    assert_eq!(q.status, Status::Area);
    assert_eq!(q.unknown.len(), 1);
    assert_eq!(q.open, 1);
    for d in audit.wood.values_mut() {
        d.digest = "a".repeat(64);
    }
    let q = Proposal::new(schedule, &area(), &audit);
    assert_eq!(q.status, Status::Pending);
    assert_eq!((q.selected, q.open), (0, CAPACITY + 1));
}

#[test]
#[ignore = "uses the pinned local Agency CO₂-Tool Wood 2.0"]
fn original_all_options_and_last_row() -> Result<()> {
    let path = PathBuf::from(std::env::var("KIONOV_KH_WOOD")?);
    let pin = store::file_hash(&path)?;
    let b = book::Tool::load(&path)?;
    let mut list = vec![];
    for i in 1..=22 {
        let mut row = line(i);
        row.area_m2 = i as f64;
        row.fraction = 1.;
        row.thickness_m = 0.02;
        let mut m = chosen();
        m.material = i as u8;
        if i >= 16 {
            m.layer = 5;
        }
        list.push((row, m));
    }
    let refs = list.iter().map(|(a, b)| (a, b)).collect::<Vec<_>>();
    for lang in [Lang::De, Lang::It] {
        let t = b.evaluate(&refs, 100., lang)?;
        assert_eq!(t.materials.len(), 22);
        assert!((t.kg - 1809.2976).abs() < 1e-6);
        assert!((t.kg_m2 - 18.092976).abs() < 1e-8);
        assert!((t.dry_kg - 1524.8508).abs() < 1e-4);
        assert!((t.co2_t - 2.795559733393508).abs() < 1e-8);
        assert!(t.kg > t.dry_kg);
        assert!((t.co2_t / 100. - t.co2_t_m2).abs() < 1e-10);
    }
    let (source, mut audit) = setup(200);
    audit.measures.insert("wood_kg".into(), 1.);
    let mut p = Proposal::new(source.clone(), &area(), &audit);
    p.evaluate(&b)?;
    assert_eq!(p.status, Status::Calculated);
    assert_eq!(p.entries.last().unwrap().row, Some(203));
    assert!((p.totals.as_ref().unwrap().materials[0].volume_m3 - 360.).abs() < 1e-6);
    assert!(p.delta_kg.unwrap() < 0.);
    let mut partial = area();
    partial.entered_m2 = None;
    partial.difference_m2 = None;
    audit.wood.remove(&line(200).key);
    let mut q = Proposal::new(source, &partial, &audit);
    q.evaluate(&b)?;
    assert_eq!(q.status, Status::Partial);
    assert_eq!(q.open, 1);
    assert_eq!(q.selected, 199);
    assert!(q.area_from_model && !q.confirmed_area);
    assert_eq!(store::file_hash(&path)?, pin);
    Ok(())
}
