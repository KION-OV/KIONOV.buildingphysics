use super::*;
fn example(other: bool) -> Applications {
    let raw = if other {
        include_str!("../../../../../Beispiel/KlimaHaus-Erneuerung.json")
    } else {
        include_str!("../../../../../Beispiel/KlimaHaus-Bestand-Ansuchen.json")
    };
    serde_json::from_str(raw).unwrap()
}
fn data(k: Kind) -> Application {
    if k.word() {
        let raw = include_str!("../../../../../Beispiel/KlimaHaus-Erklaerungen.json");
        let mut data: Applications = serde_json::from_str(raw).unwrap();
        return data
            .variants
            .remove(if k == Kind::M2It { "B" } else { "A" })
            .unwrap();
    }
    example(matches!(k, Kind::Renewal | Kind::Concrete))
        .variants
        .remove(if matches!(k, Kind::B3 | Kind::Renewal) {
            "A"
        } else {
            "B"
        })
        .unwrap()
}
fn check(k: Kind, a: &Application) -> Review {
    assess(k, &a.sheets[&k], a, &Fields::new())
}
#[test]
fn schema_and_examples() -> Result<()> {
    for k in Kind::ALL {
        let example = data(k);
        example.validate()?;
        let review = check(k, &example);
        assert!(review.may_fill(), "{:?}", review.checks);
        let de = fields(k, Lang::De);
        let it = fields(k, Lang::It);
        assert_eq!(de.len(), it.len());
        let mut keys = BTreeSet::new();
        let mut fields = BTreeSet::new();
        for (f, l) in de.iter().zip(it) {
            assert_eq!(&f.key, &l.key);
            assert!(f.group < k.groups(Lang::De).len());
            assert!(keys.insert(&f.key), "{}", f.key);
            for x in f
                .options
                .iter()
                .map(|c| c.widget)
                .chain([f.widget])
                .filter(|x| *x > 0)
            {
                assert!(fields.insert(x), "{x}");
            }
        }
        assert!(original(k)?.1.starts_with("https://"));
    }
    Ok(())
}
fn change(a: &mut Application, k: Kind, key: &str, v: &str) {
    let sheet = a.sheets.get_mut(&k).unwrap();
    if v.is_empty() {
        sheet.values.remove(key);
    } else {
        sheet.values.insert(key.to_owned(), v.to_owned());
    }
}
#[test]
fn legacy_and_procedure() {
    let k = Kind::B3;
    let mut a = data(k);
    let digest_a = digest(&a, "scope");
    a.sheets.get_mut(&k).unwrap().form = Some(original(k).unwrap().0);
    assert_eq!(digest_a, digest(&a, "scope"));
    assert!(
        a.subject(&Fields::new(), Lang::It)
            .starts_with("Richiesta di certificazione classe G")
    );
    a.built = Some(1991);
    assert!(!check(k, &a).may_fill());
    a.built = Some(1973);
    change(&mut a, k, "thermal", "10");
    assert_ne!(digest_a, digest(&a, "scope"));
    assert!(!check(k, &a).may_fill());
    change(&mut a, k, "no_thermal", "no");
    assert!(check(k, &a).may_fill());
    change(&mut a, k, "central", "no");
    assert!(!check(k, &a).may_fill());
    a.code = Some(Code::S4);
    assert!(a.validate().is_err());
    a.normalize();
    assert!(a.sheets.is_empty() && a.validate().is_ok());
    let k = Kind::B4;
    let mut b = data(k);
    b.existing = Some(Certificate::None);
    assert!(check(k, &b).may_fill());
    b.existing = Some(Certificate::Legacy);
    change(&mut b, k, "ventilation", "no");
    assert!(!check(k, &b).may_fill());
    change(&mut b, k, "ventilation", "yes");
    change(&mut b, k, "heat_bz", "");
    assert!(!check(k, &b).may_fill());
    change(&mut b, k, "basis", "certificate");
    assert!(!check(k, &b).may_fill());
    b.sheets
        .get_mut(&k)
        .unwrap()
        .values
        .retain(|id, _| !b4::historic(id));
    assert!(check(k, &b).may_fill());
    change(&mut b, k, "storage", "no");
    assert!(!check(k, &b).may_fill());
    change(&mut b, k, "pv_angle", "90,01");
    assert!(b.validate().is_err());
}
#[test]
fn expiry_is_distinct_from_submission() {
    let k = Kind::Renewal;
    let mut a = data(k);
    let dates = check(k, &a).dates.unwrap();
    assert_eq!(dates.earliest, "2026-11-15");
    assert_eq!(dates.expiry, "2026-12-15");
    assert_eq!(dates.over_70_kw, Some(true));
    change(&mut a, k, "cooling_kw", "70");
    change(&mut a, k, "issued", "2016-02-29");
    change(&mut a, k, "planned", "2026-01-27");
    let r = check(k, &a);
    assert!(!r.may_fill());
    let d = r.dates.unwrap();
    assert_eq!(d.expiry, "2026-02-28");
    assert_eq!(d.earliest, "2026-01-28");
    assert_eq!(d.over_70_kw, Some(false));
    change(&mut a, k, "planned", "2026-01-28");
    let r = check(k, &a);
    assert!(r.may_fill());
    assert!(
        r.checks
            .iter()
            .any(|q| q.id == "effective" && q.outcome == Outcome::Review)
    );
    change(&mut a, k, "changed", "yes");
    assert!(!check(k, &a).may_fill());
    change(&mut a, k, "issued", "2026-02-29");
    assert!(a.validate().is_err());
}
#[test]
fn concrete_mass_and_incomplete_batches() {
    let k = Kind::Concrete;
    let mut a = data(k);
    let r = check(k, &a);
    assert!(r.may_fill());
    let c = r.concrete.unwrap();
    assert_eq!(c.rows.len(), 2);
    assert_eq!(c.mass, Some(23000.));
    assert_eq!(c.recycled, Some(2300.));
    assert_eq!(c.share, Some(10.));
    change(&mut a, k, "precast", "no");
    assert!(!check(k, &a).may_fill());
    change(&mut a, k, "precast", "yes");
    change(&mut a, k, "share_2", "11.99999999999");
    assert!(!check(k, &a).may_fill());
    change(&mut a, k, "share_2", "11.99999");
    assert!(!check(k, &a).may_fill());
    change(&mut a, k, "share_2", "12");
    change(&mut a, k, "volume_12", "2.1");
    let r = check(k, &a);
    assert!(!r.may_fill());
    assert!(r.concrete.unwrap().mass.is_none());
    change(&mut a, k, "volume_12", "");
    change(&mut a, k, "all", "no");
    assert!(!check(k, &a).may_fill());
    change(&mut a, k, "all", "yes");
    change(&mut a, k, "precast_min", "4.999");
    assert!(!check(k, &a).may_fill());
    for v in ["nan", "inf", "0", "-1", "1,0.2", "3e2", "-0.1"] {
        change(&mut a, k, "density_2", v);
        assert!(a.validate().is_err());
    }
}
#[test]
fn exact_pdf_edits() -> Result<()> {
    let Some(dir) = std::env::var_os("KIONOV_KH_FORMS") else {
        return Ok(());
    };
    for k in Kind::ALL.into_iter().filter(|k| !k.word()) {
        let path = Path::new(&dir).join(format!("{}.pdf", k.source()));
        let hash = register(k, &path)?;
        let mut a = data(k);
        a.sheets.get_mut(&k).unwrap().form = Some(hash.clone());
        let draft = fill(k, &a, &Fields::new())?;
        assert!(draft.skipped.is_empty(), "{k:?} · {:?}", draft.skipped);
        assert_eq!(store::hash(&fs::read(path)?), hash);
        let doc = lopdf::Document::load_mem(&draft.bytes)?;
        assert!(draft.bytes.starts_with(b"%PDF-"));
        let read = |id: u32| doc.get_object((id, 0))?.as_dict();
        for &id in draft.widgets.keys() {
            let widget = read(id)?;
            let field = if let Ok(parent) = widget.get(b"Parent") {
                read(parent.as_reference()?.0)?
            } else {
                widget
            };
            let v = field.get(b"V")?;
            match field.get(b"FT")?.as_name()? {
                b"Tx" => {
                    assert!(!lopdf::decode_text_string(v)?.is_empty());
                    widget.get(b"AP")?.as_dict()?.get(b"N")?.as_reference()?;
                }
                b"Btn" => {
                    assert_eq!(v.as_name()?, widget.get(b"AS")?.as_name()?);
                    assert_ne!(v.as_name()?, b"Off");
                }
                _ => panic!("{id}"),
            }
        }
        if k == Kind::Concrete {
            assert_eq!(lopdf::decode_text_string(read(485)?.get(b"V")?)?, "10");
        }
    }
    Ok(())
}
#[test]
fn historical_fields_are_not_taken_from_the_current_model() {
    let mut inputs = Fields::new();
    inputs.insert(format!("{OBJECT}!J8"), Input::Number(1.));
    inputs.insert(format!("{OBJECT}!F10"), Input::Number(331.));
    inputs.insert(format!("{SOLAR}!L35"), Input::Flag(true));
    inputs.insert(format!("{SOLAR}!G42"), Input::Number(1.));
    for k in [Kind::B3, Kind::B4] {
        let a = data(k);
        let s = &a.sheets[&k];
        let model = assess(k, s, &a, &inputs);
        assert!(!model.may_fill());
        assert!(
            model
                .checks
                .iter()
                .any(|q| q.id == "model-net" && q.outcome == Outcome::Review)
                == (k == Kind::B3)
        );
        assert!(
            model
                .checks
                .iter()
                .any(|q| q.id.starts_with("model-pv") && q.outcome == Outcome::Review)
        );
        let mut aligned = inputs.clone();
        aligned.insert(format!("{OBJECT}!J8"), Input::Number(5.));
        assert!(assess(k, s, &a, &aligned).may_fill());
    }
}
#[test]
fn all_template_bindings_have_editable_pdf_fields() -> Result<()> {
    let Some(dir) = std::env::var_os("KIONOV_KH_FORMS") else {
        return Ok(());
    };
    for k in Kind::ALL.into_iter().filter(|k| !k.word()) {
        let path = Path::new(&dir).join(format!("{}.pdf", k.source()));
        let bytes = fs::read(path)?;
        ensure!(store::hash(&bytes) == original(k)?.0, "PDF");
        let doc = lopdf::IncrementalDocument::load_from(bytes.as_slice())?;
        let mut controls = std::collections::BTreeMap::new();
        let mut add = |id: u32, button: bool| {
            if id != 0 {
                assert!(controls.insert(id, button).is_none(), "{k:?} · {id}");
            }
        };
        for f in fields(k, Lang::De) {
            add(f.widget, f.control == Control::Mark);
            for opt in f.options {
                add(opt.widget, true);
            }
        }
        match k {
            Kind::B3 => {
                let mut ids = std::collections::BTreeSet::new();
                for r in [Recipient::Public, Recipient::Private] {
                    let mut a = data(k);
                    a.recipient = Some(r);
                    for (_, id) in b3::project(&a) {
                        ids.insert(id);
                    }
                }
                for id in ids {
                    add(id, false);
                }
                add(183, false);
                add(5028, true);
                add(5034, true);
                for (_, id) in b3::PREVIOUS {
                    add(id, true);
                }
            }
            Kind::B4 => {
                add(78, true);
                add(86, true);
            }
            Kind::Concrete => {
                for id in (427..=482).step_by(5).chain(483..=485) {
                    add(id, false);
                }
            }
            Kind::Renewal => {}
            Kind::CertificateData | Kind::M2 | Kind::M2It => unreachable!(),
        }
        for page in doc.get_prev_documents().get_pages().values() {
            let p = doc.get_prev_documents().get_object(*page)?.as_dict()?;
            let Ok(ann) = p.get(b"Annots") else { continue };
            let a = doc.get_prev_documents().dereference(ann)?.1.as_array()?;
            for obj in a {
                let id = obj.as_reference()?;
                let entry = doc.get_prev_documents().get_object(id)?.as_dict()?;
                if entry.get(b"Subtype")?.as_name()? != b"Widget" {
                    continue;
                }
                let exempt = match k {
                    Kind::B3 => matches!(
                        id.0,
                        2080 | 6426
                            | 6440
                            | 6434
                            | 6446
                            | 247
                            | 243
                            | 244
                            | 245
                            | 246
                            | 248
                            | 241
                            | 229
                            | 232
                            | 249
                    ),
                    Kind::B4 => false,
                    Kind::Renewal => matches!(id.0, 98..=104 | 456),
                    Kind::Concrete => id.0 == 486,
                    Kind::CertificateData | Kind::M2 | Kind::M2It => unreachable!(),
                };
                assert_eq!(controls.contains_key(&id.0), !exempt, "{k:?} · {id:?}");
            }
        }
        for (&id, &button) in &controls {
            let w = form::widget(&doc, id)?;
            let owner = if let Ok(parent) = w.get(b"Parent") {
                doc.get_prev_documents()
                    .get_object(parent.as_reference()?)?
                    .as_dict()?
            } else {
                w
            };
            let ft = owner.get(b"FT")?.as_name()?;
            if button {
                assert_eq!(ft, b"Btn", "{k:?} · {id}");
                let states = w.get(b"AP")?.as_dict()?.get(b"N")?.as_dict()?;
                assert!(states.has(b"Off") && states.len() == 2);
            } else {
                assert_eq!(ft, b"Tx", "{k:?} · {id}");
                if let Ok(kids) = owner.get(b"Kids") {
                    assert_eq!(kids.as_array()?.len(), 1);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn docx_declarations_are_never_inferred_and_do_not_disagree() -> Result<()> {
    for k in [Kind::M2, Kind::M2It] {
        let mut a = data(k);
        let alt = if k == Kind::M2 { Kind::M2It } else { Kind::M2 };
        assert!(check(k, &a).checks.iter().any(|q| q.id == "m2-opinion"));
        assert!(
            check(k, &a)
                .checks
                .iter()
                .any(|q| q.id == "m2-sign" && q.outcome == Outcome::Review)
        );
        a.sheets.insert(alt, data(alt).sheets.remove(&alt).unwrap());
        assert!(!check(k, &a).may_fill() && !check(alt, &a).may_fill());
        a.sheets.remove(&alt);
        for f in fields(k, Lang::De) {
            if f.control == Control::Choice {
                change(&mut a, k, &f.key, "no");
            }
        }
        assert!(!check(k, &a).may_fill());
        change(&mut a, k, "monument", "");
        assert!(
            check(k, &a)
                .checks
                .iter()
                .any(|q| q.id == "field-monument" && q.outcome == Outcome::Missing)
        );
        change(&mut a, k, "reason_1", "");
        assert!(check(k, &a).checks.iter().any(|q| q.id == "field-reason_1"));
        a.code = Some(Code::N2);
        assert!(a.validate().is_err());
        assert!(!check(k, &a).may_fill());
        a.normalize();
        assert!(!a.sheets.contains_key(&k) && a.sheets.contains_key(&Kind::CertificateData));
    }
    let mut a = data(Kind::CertificateData);
    change(&mut a, Kind::CertificateData, "parcel", "TEST-XYZ");
    assert!(
        check(Kind::CertificateData, &a)
            .checks
            .iter()
            .any(|q| q.id == "parcel" && q.outcome == Outcome::Review)
    );
    change(&mut a, Kind::CertificateData, "parcel", "\u{fffe}");
    assert!(!check(Kind::CertificateData, &a).may_fill());
    let mut a = data(Kind::M2It);
    change(&mut a, Kind::M2It, "element_1", &"M".repeat(90));
    assert!(!check(Kind::M2It, &a).may_fill());
    Ok(())
}

#[test]
fn bound_word_parts_and_last_table_row() -> Result<()> {
    use std::io::{Cursor, Read};
    fn parts(input: &[u8]) -> Result<BTreeMap<String, Vec<u8>>> {
        let mut d = zip::ZipArchive::new(Cursor::new(input))?;
        let mut result = BTreeMap::new();
        for i in 0..d.len() {
            let mut file = d.by_index(i)?;
            let mut content = Vec::new();
            file.read_to_end(&mut content)?;
            ensure!(
                result.insert(file.name().to_owned(), content).is_none(),
                "DOCX"
            );
        }
        Ok(result)
    }
    let Some(dir) = std::env::var_os("KIONOV_KH_FORMS") else {
        return Ok(());
    };
    for k in Kind::ALL.into_iter().filter(|k| k.word()) {
        let path = Path::new(&dir).join(format!("{}.docx", k.source()));
        let mut a = data(k);
        let plan = Fields::new();
        let other = if k == Kind::M2 { Kind::M2It } else { Kind::M2 };
        assert!(register(other, &path).is_err());
        assert!(fill(k, &a, &plan).is_err());
        let hash = register(k, &path)?;
        assert!(registered(k));
        a.sheets.get_mut(&k).unwrap().form = Some(hash);
        if k != Kind::CertificateData {
            for i in 1..=10 {
                change(&mut a, k, &format!("element_{i}"), &format!("Test {i}"));
                change(
                    &mut a,
                    k,
                    &format!("reason_{i}"),
                    &format!("A & B < {i} > D"),
                );
            }
            change(&mut a, k, "monument", "");
        }
        let draft = fill(k, &a, &plan)?;
        let mut old = parts(&fs::read(&path)?)?;
        let mut new = parts(&draft.bytes)?;
        let xml = String::from_utf8(new.remove("word/document.xml").unwrap())?;
        let old_xml = String::from_utf8(old.remove("word/document.xml").unwrap())?;
        assert!(new == old);
        assert!(draft.skipped.is_empty());
        assert_ne!(xml, old_xml);
        if k == Kind::CertificateData {
            assert!(xml.contains("Beispielhof &amp; Gästehaus A"));
            assert!(xml.contains("TEST-7/A"));
            assert_eq!(xml.matches("FORMTEXT").count(), 11);
            assert_eq!(draft.widgets.len(), 11);
        } else {
            assert!(xml.contains("A &amp; B &lt; 10 &gt; D"));
            assert_eq!(draft.widgets[&50], "reason_10");
            assert_eq!(draft.widgets.len(), 4 + 6 + 20);
            assert_eq!(xml.matches(">X</w:t>").count(), 6);
            assert!(!draft.widgets.contains_key(&11) && !draft.widgets.contains_key(&12));
        }
    }
    Ok(())
}
