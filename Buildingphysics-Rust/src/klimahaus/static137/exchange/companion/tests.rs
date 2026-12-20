use super::*;

fn sample() -> File {
    let mut file = File {
        weather: None,
        schema: SCHEMA.to_owned(),
        version: VERSION.to_owned(),
        layout: Layout::Launcher,
        project: "Haus B".into(),
        template_sha256: "a".repeat(64),
        original_sha256: "b".repeat(64),
        export_sha256: "c".repeat(64),
        inputs_sha256: "d".repeat(64),
        formulas: 123,
        supplements: vec![Supplement {
            xlsm: proof::SOLAR_AREA.into(),
            value: Input::Number(95.3296),
        }],
        checksum: String::new(),
    };
    file.checksum = file.seal();
    file
}

#[test]
fn station_binding_is_part_of_the_companion_seal() {
    let old = sample();
    let mut body = serde_json::to_value(&old).unwrap();
    assert!(body.get("weather").is_none());
    body["weather"] = serde_json::json!({
        "source":{"station":"Test","sha256":"e".repeat(64)},
        "correction_m":-24.5
    });
    let updated = |value: &serde_json::Value| serde_json::from_value::<File>(value.clone()).unwrap().seal();
    let seal = updated(&body);
    assert_ne!(seal, old.checksum);
    for (field, value) in [("station", "Test B".to_owned()), ("sha256","1".repeat(64))] {
        let mut data = body.clone();
        data["weather"]["source"][field] = value.into();
        assert_ne!(updated(&data), seal);
    }
    body["weather"]["correction_m"] = 0.0.into();
    assert_ne!(updated(&body), seal);
}

#[test]
fn localize_only_known_fields_and_keep_quantities_exact() {
    let mut field = Position {
        xlsm: proof::RATE.into(),
        xlsx: None,
        origin: Provider::Companion,
        value: Input::Number(0.039),
        different_from_template: true,
    };
    assert_eq!(field.display(Lang::De), "3,9 %");
    field.xlsm = proof::SOLAR_AREA.into();
    field.value = Input::Number(95.3296);
    assert_eq!(field.display(Lang::It), "95,3296 m²");
    field.xlsm = layout::PUBLIC.into();
    field.value = Input::Flag(false);
    assert_eq!(field.display(Lang::De), "Nein");
    assert_eq!(field.display(Lang::It), "No");
    assert_eq!(count(811598), "811.598");
    assert!(imported::checklist::result_code("climate", "No", Lang::De).is_none());
}
#[test]
fn seal_binds_the_files_and_the_typed_values() {
    let original = sample();
    let raw = serde_json::to_string(&original).unwrap();
    let copy: File = serde_json::from_str(&raw).unwrap();
    assert_eq!(copy.checksum, original.seal());
    assert_eq!(copy.supplements, original.supplements);
    let edit: [fn(&mut File); 12] = [
        |v| v.project = "Haus A".into(),
        |v| v.version = "1.3.8".into(),
        |v| v.layout = Layout::Excel,
        |v| v.schema.clear(),
        |v| v.original_sha256.clear(),
        |v| v.template_sha256.clear(),
        |v| v.export_sha256.clear(),
        |v| v.inputs_sha256.clear(),
        |v| v.formulas += 1,
        |v| v.supplements.clear(),
        |v| v.supplements[0].xlsm = proof::RATE.into(),
        |v| v.supplements[0].value = Input::Text("95.3296".into()),
    ];
    for f in edit {
        let mut c = original.clone();
        f(&mut c);
        assert_ne!(c.checksum, c.seal());
    }
    let bogus = raw.replacen('{', "{\"results\": [],", 1);
    assert!(serde_json::from_str::<File>(&bogus).is_err());
    let bogus = raw.replacen("\"version\":", "\"version\":\"1.3.7\",\"version\":", 1);
    assert!(serde_json::from_str::<File>(&bogus).is_err());
}
#[test]
fn companion_distinguishes_false_zero_blank_and_empty_text() {
    let mut codes = BTreeSet::new();
    for x in [
        Input::Blank,
        Input::Flag(false),
        Input::Number(0.),
        Input::Text(String::new()),
    ] {
        let v = Supplement {
            xlsm: "S!A1".into(),
            value: x,
        };
        let raw = serde_json::to_vec(&v).unwrap();
        assert_eq!(serde_json::from_slice::<Supplement>(&raw).unwrap(), v);
        codes.insert(store::hash(&raw));
    }
    assert_eq!(codes.len(), 4);
}

#[test]
#[ignore = "uses the local 1.3.7 template and the synthetic R-A export, no Office"]
fn load_only_missing_literals_from_the_companion() -> Result<()> {
    let t = Template::load(None)?;
    let path = |name: &str| std::env::var_os(name).map(PathBuf::from).context("R-A");
    let file = path("KIONOV_KH_HEAT_R_SOURCE_A")?;
    let export = open_xlsx(&path("KIONOV_KH_HEAT_R_EXPORT_A")?)?;
    assert_eq!(export.project, "KIONOV Hof R Solar A");
    let (_, a, _) = project(&t, &export, &file)?;
    let entries = a.supplements();
    let b = Reconstruction::read(&t, &export, &entries)?;
    assert_eq!(a.fields, b.fields);
    assert_eq!(a.decoded, 5);
    let inv = inventory::Inventory::read(&export.book, &a.source)?;
    assert_eq!(
        (inv.populated, inv.assigned, inv.unassigned),
        (2283, 2186, 97)
    );
    assert!(inv.supplements[proof::SOLAR_AREA].rain_area);
    assert_eq!(
        inv.supplements[proof::RATE],
        inventory::Occurrences::default()
    );
    assert_eq!(inv.by_sheet["Konstruktionen"].flags, 92);
    assert_eq!(inv.by_sheet["Costi-Benefici"].errors, 1);
    assert!(
        entries
            .iter()
            .any(|e| e.xlsm == proof::SOLAR_AREA && e.value == Input::Number(95.3296))
    );
    assert!(entries.iter().any(|e| e.xlsm == proof::RATE));
    assert!(entries.iter().any(|e| e.xlsm == layout::PUBLIC));
    let mut dup = entries.clone();
    dup.push(entries[0].clone());
    assert!(Reconstruction::read(&t, &export, &dup).is_err());
    for name in [
        format!("{GENERAL}!E13"),
        format!("{GENERAL}!K4"),
        format!("{SOLAR}!G45"),
        "DB!A1".into(),
        "X!X1".into(),
        String::new(),
    ] {
        let item = Supplement {
            xlsm: name,
            value: Input::Flag(false),
        };
        assert!(Reconstruction::read(&t, &export, &[item]).is_err());
    }
    Ok(())
}
