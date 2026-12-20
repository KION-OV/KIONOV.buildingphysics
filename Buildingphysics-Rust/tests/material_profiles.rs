use kionov_buildingphysics::{
    engine::{Cancel, hygro, joint_hygro},
    library::components::{Bindings, Catalogue},
    model::*,
    store,
};
#[test]
fn tampere_products() -> anyhow::Result<()> {
    let lib = Catalogue::parse(include_bytes!("../fixtures/Tampere/Bibliothek.json")).unwrap();
    let mut p = Project::sample();
    let mut count = 0;
    for item in lib.iter().filter(|s| s.part.id.starts_with("HAM-") && s.part.kind.wall()) {
        let mut b = Bindings::default();
        for q in p.cases[0]
            .model
            .slots()
            .iter()
            .filter(|x| x.key.starts_with("W-"))
        {
            b.set(&q.key, item).unwrap();
        }
        p.cases[0].set_parts(b)?;
        let c = &p.cases[0];
        let (v, _) = hygro::build(&p, c)?;
        assert_eq!(v["materials"].as_array().unwrap().len(), 4);
        assert_eq!(
            v["materials"][3]["source"],
            item.materials[&item.part.layers[1].material].source
        );
        assert!(
            joint_hygro::preview(&p, 0)?
                .rows
                .iter()
                .any(|r| matches!(r.status, joint_hygro::Status::Ready))
        );
        count += 1;
    }
    assert_eq!(count, 10);
    let s = joint_hygro::calculate(
        &p,
        0,
        &store::local().join("tests").join(store::unique()),
        &Cancel::default(),
        |_, _| {},
    )?;
    assert_eq!(s.count(), 12, "{:?}", s.rows[0].status);
    Ok(())
}
