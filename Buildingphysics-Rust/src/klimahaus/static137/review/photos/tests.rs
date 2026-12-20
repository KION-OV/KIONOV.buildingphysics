use super::*;
fn index() -> Index {
    let spot = |id: &str, detail: &str, t: &str, p: &str| Spot {
        id: id.into(),
        detail: detail.into(),
        type_hash: t.repeat(64),
        location_hash: p.repeat(64),
        surfaces: vec!["W-1".into(), "F-20".into()],
        zones: vec!["room/0/1".into()],
        rooms: vec!["R3".into()],
    };
    Index {
        lines: vec![
            spot("J-0001", "KH-11-029", "a", "b"),
            spot("J-0002", "KH-11-029", "a", "c"),
            spot("J-0003", "KH-10-031", "d", "f"),
        ],
        positions: vec![Locator {
            code: "KH-14-0-01".into(),
            ids: vec!["J-0002".into()],
        }],
    }
}
fn record(name: &str, digest: &str, b: Option<Binding>) -> Record {
    Record {
        name: name.into(),
        scope: "1".repeat(64),
        sha256: digest.repeat(64),
        bytes: 6,
        photo: b,
    }
}
#[test]
fn labels_and_formats() {
    let idx = index();
    for s in [
        "A.N1a#1",
        "A.8b1#02",
        "G.N711c#1",
        "G.N11c#1",
        "FEM-B_01#2",
        "KH-11-029#9",
    ] {
        assert!(idx.binding("KH-11-029", s).is_ok(), "{s}");
    }
    for s in [
        "#1",
        "A.N1a#0",
        "CON.1#4",
        "COM1#4",
        "A.#-1",
        "A.N1a#",
        "../a#1",
        "..#1",
        "A\\B#1",
        "A..B#9",
        "XY.#3",
        "A.N1a#1.jpg",
        "A.N1a#0000000001",
        "A#1#2",
        "KH-10-031#4",
        "J-0002#1",
        "+T#5",
        " x#3",
    ] {
        assert!(idx.binding("J-0001", s).is_err(), "{s}");
    }
    for ext in ["TIF", "tiff", "jpg", "Jpeg", "png", "PDF"] {
        assert!(supported(&format!("IMG.{ext}")))
    }
    for ext in ["xlsx", "doc", "svg", "dwg"] {
        assert!(!supported(&format!("IMG.{ext}")))
    }
    assert!(idx.binding("KH-11-009", "A.N1a#1").is_err());
    assert!(idx.binding("plant", "KH-11-029#1").is_err());
}
#[test]
fn location_follows_its_fingerprint_only() {
    let mut idx = index();
    let b = idx.binding("J-0002", "A.N1a#1").unwrap();
    assert_eq!(idx.selector(&b).unwrap(), "J-0002");
    idx.lines[1].id = "J-0082".into();
    assert_eq!(idx.selector(&b).unwrap(), "J-0082");
    idx.lines.push(idx.lines[1].clone());
    assert!(idx.selector(&b).is_none());
    idx.lines.pop();
    idx.lines[1].location_hash = "f".repeat(64);
    assert!(idx.selector(&b).is_none());
    assert!(idx.get(&record("KH-11-029#3.jpg", "a", Some(b))).is_none());
    let mut another = index();
    another.lines[0].type_hash = "f".repeat(64);
    let link = index().binding("J-0001", "A.N1a#2").unwrap();
    assert!(another.resolve(&link).is_none());
}
#[test]
fn legacy_names_and_unlinked_catalogue() {
    let idx = index();
    let rec = record("KH-11-029#4.jpg", "a", None);
    assert_eq!(idx.get(&rec).unwrap().stem(), "KH-11-029#4");
    for name in [
        "KH-11-029#0.jpg",
        "KH-11-009#4.jpg",
        "KH-11-029#.jpg",
        "../KH-11-029#1.jpg",
        "KH-11-029#20 x.jpg",
        "A.N1a#1.tif",
    ] {
        assert!(idx.get(&record(name, "a", None)).is_none());
    }
}
#[test]
fn unique_series_across_format_case_and_number_padding() {
    let idx = index();
    let mut items = vec![
        record(
            "Test.PDF",
            "a",
            Some(idx.binding("J-0002", "A.N1a#01").unwrap()),
        ),
        record(
            "Test.jpg",
            "b",
            Some(idx.binding("KH-11-029", "a.n1a#1").unwrap()),
        ),
        record(
            "Test2.pdf",
            "a",
            Some(idx.binding("plant", "Heizung#1").unwrap()),
        ),
        record(
            "Test3.png",
            "c",
            Some(idx.binding("phase", "Rohbau#2").unwrap()),
        ),
        record(
            "f.tif",
            "d",
            Some(idx.binding("KH-11-029", "A.N1a#2").unwrap()),
        ),
        record("z.doc", "e", Some(idx.binding("plant", "Pump#1").unwrap())),
    ];
    items[3].scope = "2".repeat(64);
    let checked = rows(&idx, &items, &"1".repeat(64), false);
    assert_eq!(checked[0].filename, "A.N1a#1.pdf");
    assert_eq!(checked[0].sheets, ["KH-14-0-01"]);
    assert_eq!(checked[0].position, "J-0002");
    assert_eq!(checked[0].surfaces, ["W-1", "F-20"]);
    assert_eq!(checked[1].issue, Some("duplicate"));
    assert_eq!(checked[2].issue, Some("duplicate"));
    assert_eq!(checked[3].issue, Some("revision"));
    assert!(checked[4].issue.is_none());
    assert!(
        checked[4].surfaces.is_empty()
            && checked[4].sheets.is_empty()
            && checked[4].position.is_empty()
    );
    assert_eq!(checked[5].issue, Some("photo-format"));
    let missing = rows(
        &idx,
        &[record(
            "f.tif",
            "e",
            Some(idx.binding("phase", "Bau#2").unwrap()),
        )],
        &"1".repeat(64),
        true,
    );
    assert_eq!(missing[0].issue, Some("missing-or-changed"));
}
