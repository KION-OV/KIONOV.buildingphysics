use kionov_buildingphysics::{model::*, store, study::*};
#[test]
fn exchange() {
    let mut s = Study::sample();
    s.preset().unwrap();
    s.lang = Lang::It;
    s.selected = 1;
    let file =
        std::path::PathBuf::from("target").join(format!("Test ä {}.kionovbp", store::unique()));
    s.save(&file).unwrap();
    let mut b = Study::open(&file).unwrap();
    assert_eq!(b.lang, Lang::It);
    assert_eq!(b.records.len(), 10);
    assert!(b.output(Method::Bridge).is_some());
    b.project.cases[1].model.resize(21, 2.1, 0.9).unwrap();
    for m in [Method::Energy, Method::Heat, Method::Light, Method::Sound] {
        assert!(b.output(m).is_none());
        assert!(b.active(m, 0, 3).is_some())
    }
    assert!(b.output(Method::Bridge).is_some());
    let broken =
        std::fs::read_to_string(&file)
            .unwrap()
            .replacen("Haus am Hof", "Alte Revision", 1);
    std::fs::write(&file, broken).unwrap();
    assert!(Study::open(&file).is_err());
    std::fs::remove_file(file).unwrap();
}
