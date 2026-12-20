use super::*;
#[test]
fn fees_and_boundaries() {
    use Code::*;
    let rate = |code, area| Fee::calculate(code, Some(area), Some(false)).net_cents;
    for code in Code::ALL {
        let d = requirements(*code, Lang::De);
        assert_eq!(
            d.len(),
            d.iter().map(|q| &q.id).collect::<BTreeSet<_>>().len()
        );
        assert!(d.iter().all(|q| q.source().starts_with("https://")));
        assert_eq!(d.iter().any(|q| q.id == "doc-01"), code.standard());
        for letter in code.letters().chars() {
            assert!(d.iter().any(|q| q.letter == letter.to_string()))
        }
    }
    assert_eq!(Code::ALL.len(), 16);
    assert_eq!(rate(N1, 499.99), Some(90000));
    assert_eq!(rate(N2, 500.), Some(140000));
    assert_eq!(rate(N2E, 515.), Some(142700));
    assert_eq!(rate(N3H, 513.95), Some(91256));
    assert_eq!(rate(S1RE, 501.), Some(90090));
    assert_eq!(rate(S3, 600.), Some(47000));
    assert_eq!(rate(S4, 1410.), Some(19000));
    assert_eq!(rate(B4, 1490.), Some(19000));
    assert_eq!(Fee::calculate(N1, None, Some(true)).net_cents, Some(0));
    assert_eq!(Fee::calculate(N2, Some(150.), Some(true)).net_cents, None);
    assert_eq!(Fee::calculate(N2, None, None).net_cents, None);
    assert_eq!(Suap::date(date("2025-03-20").unwrap()), Some(Suap::Before));
    assert_eq!(Suap::date(date("2025-03-21").unwrap()), None);
    assert_eq!(Suap::date(date("2025-03-22").unwrap()), Some(Suap::After));
}
#[test]
fn field_rules() {
    let mut a = Application::default();
    let set = |a: &mut Application, f, v: &str| {
        a.fields.insert(f, v.to_owned());
    };
    set(&mut a, Field::Start, "2026-03-01");
    set(&mut a, Field::Finish, "2026-02-29");
    assert!(a.validate().is_err());
    set(&mut a, Field::Finish, "2026-02-28");
    assert!(a.validate().is_err());
    set(&mut a, Field::Finish, "2026-04-04");
    assert!(a.validate().is_ok());
    set(&mut a, Field::PrivateTax, "TEST");
    assert!(a.validate().is_err());
    a.recipient = Some(Recipient::Private);
    assert!(a.validate().is_ok());
    a.recipient = Some(Recipient::Company);
    a.normalize();
    assert_eq!(a.value(Field::PrivateTax), "");
    assert!(a.validate().is_ok());
    let mut fields = Fields::new();
    fields.insert(format!("{GENERAL}!E15"), Input::Text("Bozen".into()));
    assert_eq!(a.field(&fields, Field::Town), "Bozen");
    set(&mut a, Field::Town, "Meran");
    assert_eq!(a.field(&fields, Field::Town), "Meran");
    assert_eq!(Field::ALL.len(), 37);
    let mut b = a.clone();
    b.form = Some(original().unwrap().0);
    assert_eq!(digest(&b, "1"), digest(&a, "1"));
    set(&mut b, Field::Town, "Bozen");
    assert_ne!(digest(&b, "1"), digest(&a, "1"));
    assert_ne!(digest(&b, "2"), digest(&b, "1"));
}
#[test]
fn original_forms() -> Result<()> {
    let Some(path) = std::env::var_os("KIONOV_KH_FORM") else {
        return Ok(());
    };
    let mut cfg = Settings::default();
    cfg.application.form = Some(register(Path::new(&path))?);
    cfg.application
        .fields
        .insert(Field::Town, "Meran / Merano".into());
    cfg.application
        .fields
        .insert(Field::Street, "Ölweg (Süd) #25".into());
    cfg.application
        .fields
        .insert(Field::Title, "Prüfung ß Æ À È à €".into());
    cfg.application.fields.insert(Field::House, "X".repeat(150));
    cfg.application.suap = Some(Suap::After);
    cfg.application.recipient = Some(Recipient::Public);
    let mut refs = BTreeSet::new();
    for &f in Field::ALL {
        assert!(refs.insert(f.xref()));
    }
    for &c in Code::ALL {
        cfg.application.code = Some(c);
        let result = fill(&cfg, &Fields::new());
        if c == Code::B3 {
            assert!(result.is_err());
            continue;
        }
        let draft = result?;
        assert_eq!(draft.fields, 3);
        assert_eq!(draft.skipped, [Field::House]);
        let doc = lopdf::Document::load_mem(&draft.bytes)?;
        assert_eq!(doc.get_pages().len(), 5);
        let value = |id: u32| doc.get_object((id, 0))?.as_dict()?.get(b"V");
        assert_eq!(
            lopdf::decode_text_string(value(1060)?)?,
            cfg.application.value(Field::Title)
        );
        assert_eq!(
            lopdf::decode_text_string(value(1067)?)?
                .split_whitespace()
                .next(),
            Some(c.id())
        );
        assert_eq!(value(138)?.as_name()?, b"6");
        assert_eq!(value(139)?.as_name()?, b"PersGiuridica");
        for id in [134, 135, 140] {
            assert!(value(id).is_err());
        }
    }
    Ok(())
}

#[test]
fn bind_requests_to_current_scope() {
    let technical = "0".repeat(64);
    let mut a = Application {
        code: Some(Code::S4),
        ..Default::default()
    };
    let scope_a = digest(&a, &technical);
    assert_eq!(scope("doc-01", &technical, &scope_a), scope_a);
    assert_eq!(scope("app-result", &technical, &scope_a), scope_a);
    assert_eq!(scope("doc-04", &technical, &scope_a), technical);
    assert_eq!(scope("doc-18", &technical, &scope_a), technical);
    a.archive = true;
    assert_eq!(digest(&a, &technical), scope_a);
    a.fields.insert(Field::Town, "Bozen".to_owned());
    assert_ne!(digest(&a, &technical), scope_a);
    a.code = Some(Code::B3);
    assert!(a.validate().is_err());
    a.archive = false;
    assert!(a.validate().is_ok());
    assert!(valid_type("app-photo-sides", "deck.jpg"));
    assert!(!valid_type("app-photo-sides", "deck.csv"));
    assert!(!valid_type("app-b3", "deck.jpg"));
    assert!(valid_type("app-b3", "deck.pdf"));
}

#[test]
fn limit_unsigned_zip() -> Result<()> {
    use std::{fs::File, io::Write};
    let root = std::env::temp_dir().join(format!("kh-zip-{}", store::unique()));
    let dir = root.join("Belege/V01");
    fs::create_dir_all(dir.join("Ansuchen"))?;
    let result = (|| -> Result<()> {
        let mut docs = requirements(Code::S4, Lang::De);
        let x = docs.iter().position(|d| d.id == "app-result").unwrap();
        docs[x].files = vec!["Belege/V02/Wrong.pdf".into()];
        assert!(bundle::write(&dir, "V01", &docs).is_err());
        docs[x].files = vec!["Belege/V01/../Wrong.pdf".into()];
        assert!(bundle::write(&dir, "V01", &docs).is_err());
        docs[x].files = vec!["Belege/V01/Large.pdf".into()];
        let path = dir.join("Large.pdf");
        let mut handle = File::create_new(&path)?;
        let mut b = [0_u8; 8192];
        let mut state = 0x9dfa7431_cba8fe23u64;
        for _ in 0..1880 {
            for chunk in b.chunks_exact_mut(8) {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                chunk.copy_from_slice(&state.to_le_bytes());
            }
            handle.write_all(&b)?;
        }
        drop(handle);
        let r = bundle::write(&dir, "V01", &docs)?;
        assert!(r.file.is_none() && r.bytes > MAX_BYTES && !r.within_unsigned_limit);
        assert!(fs::read_dir(dir.join("Ansuchen"))?.next().is_none());
        assert_eq!(fs::metadata(&path)?.len(), 1880 * 8192);
        Ok(())
    })();
    fs::remove_dir_all(&root)?;
    result
}
