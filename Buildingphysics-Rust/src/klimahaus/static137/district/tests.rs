use super::*;
#[test]
#[ignore = "uses the official public agency table"]
fn agency_networks() -> Result<()> {
    let path = PathBuf::from(std::env::var("KIONOV_KH_NETWORK")?);
    let list = Catalogue::register(&path)?;
    let local = Catalogue::local()?.context("Quelle")?;
    assert_eq!(list.0.len(), 73);
    assert_eq!(list.0, local.0);
    assert_eq!(
        list.0.iter().map(|q| q.code).collect::<BTreeSet<_>>().len(),
        65
    );
    assert_eq!(
        list.0
            .iter()
            .map(|q| q.municipality)
            .collect::<BTreeSet<_>>()
            .len(),
        57
    );
    for (count, cond) in [(12, 0), (49, 1), (25, 2), (2, 3), (7, 4)] {
        assert_eq!(
            list.0
                .iter()
                .filter(|q| match cond {
                    0 => q.certified_co2,
                    1 => q.total.is_some(),
                    2 => q.efficient,
                    3 => !q.consistent(),
                    _ => q.consistent() && q.residual().is_some_and(|x| x.abs() > 1e-8),
                })
                .count(),
            count
        );
    }
    for q in &list.0 {
        let r: Record = serde_json::from_slice(&serde_json::to_vec(q)?)?;
        assert_eq!(q, &r);
        assert_eq!(q.consistent(), q.code != 101);
    }
    let b = list.get(72, 100)?;
    assert_eq!(
        (
            b.municipality,
            b.fuel,
            b.co2,
            b.nren,
            b.ren,
            b.total,
            b.efficient
        ),
        (8, 10, 0.0675, 0.212, 0.161, Some(0.373), true)
    );
    let g = list.get(5, 1)?;
    assert_eq!(
        (
            g.municipality,
            g.fuel,
            g.co2,
            g.nren,
            g.ren,
            g.total,
            g.efficient
        ),
        (27, 8, 0.12, 1.5, 0., None, false)
    );
    assert_ne!(
        list.get(73, 101)?.municipality,
        list.get(74, 101)?.municipality
    );
    assert!(list.get(72, 101).is_err());
    let mut q = Selection {
        network: b.clone(),
        kw: 12.,
        connected: None,
        reference: String::new(),
    };
    assert!(q.verified()?);
    let mut s = Settings::default();
    s.fields.insert(format!("{HEAT}!K189"), 0.212.into());
    assert!(q.check_manual(&s).is_err());
    q.network.ren = 0.212;
    assert!(q.verified().is_err());
    let mut raw = store::read(&path, 1)?;
    raw[201] ^= 1;
    assert!(catalogue::unwrap(&raw).is_err());
    Ok(())
}
#[test]
fn secondary_fields_do_not_allow_unverified_imports() {
    assert!(catalogue::unwrap(&[0x50, 0x4b, 3, 4]).is_err());
    assert!(catalogue::unwrap(&[]).is_err());
}

#[test]
#[ignore = "uses the user’s unmodified 1.3.7 template"]
fn provincial_station_ids() -> Result<()> {
    let t = Template::load(None)?;
    let fields = Fields::from([(format!("{OBJECT}!I15"), Input::Number(2.))]);
    let list = t.options(&fields, &format!("{OBJECT}!I17"))?;
    let mut ids = BTreeSet::new();
    assert_eq!(list.len(), 116);
    for (_, name) in list {
        let d = review::radon::climate_station(&name).with_context(|| name.clone())?;
        ensure!(ids.insert(d.0), "Mehrfach · {name}");
    }
    assert_eq!(ids, review::radon::TOWNS.iter().map(|d| d.0).collect());
    for name in ["San", "San Martino", "St.", "", "Santa"] {
        assert!(review::radon::climate_station(name).is_none());
    }
    Ok(())
}
