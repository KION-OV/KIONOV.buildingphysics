use super::*;
use crate::{klimahaus as kh, study::Method};

#[test]
#[ignore = "uses the synthetic annual test study"]
fn ventilated_edge_and_detail_proof() -> Result<()> {
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let mut study = Study::open(Path::new(&source))?;
    static137::apply(
        &mut study,
        &std::fs::read("Beispiel/KlimaHaus-Verkleidungen.json")?,
    )?;
    let schedule = |s: &Study, i: usize| -> Result<Schedule> {
        let inv = kh::derive(&s.project, &s.project.cases[i])?;
        Ok(derive(s, i, &inv, Lang::De))
    };
    let before = schedule(&study, 0)?;
    let modified = "AW02@1";
    let target = before
        .lines
        .iter()
        .find(|q| {
            before.details.iter().any(|d| {
                d.code == q.detail && d.count > 1 && d.limits.iter().any(|v| v.key == modified)
            })
        })
        .unwrap();
    let mut model = study.clone();
    let case = &mut model.project.cases[0];
    let cfg = case.kh_static.as_mut().unwrap();
    let proof = |name: &str| joint::Proof {
        reference: name.to_string(),
        method: joint::Method::Fem,
        work: joint::Work::New,
        surface: Some(18.9),
        ..Default::default()
    };
    cfg.audit
        .joints
        .types
        .insert(target.type_hash.clone(), proof("TYPE"));
    cfg.audit
        .joints
        .places
        .insert(target.location_hash.clone(), proof("PLACE"));
    case.bridges.active = true;
    case.bridges.values.insert(
        target.key.clone(),
        crate::junctions::Rule {
            psi: 0.034,
            source: "reference".into(),
        },
    );
    let marked = schedule(&model, 0)?;
    let section = marked
        .details
        .iter()
        .find(|d| d.code == target.detail)
        .unwrap();
    assert_eq!(section.psi, Some(0.034));
    let evidence = &section.references;
    assert_eq!(evidence.len(), 2);
    assert_eq!(
        evidence.iter().find(|r| r.by_place).unwrap().ids,
        [target.id.clone()]
    );
    assert_eq!(
        evidence.iter().find(|r| !r.by_place).unwrap().ids.len(),
        section.count - 1
    );
    let stamp = Method::Energy.stamp(&model.project, 0, 0);
    let change = |s: &mut Study| {
        let cfg = s.project.cases[0].kh_static.as_mut().unwrap();
        cfg.cladding.get_mut(modified).unwrap().extra[0].mm += 1.;
    };
    change(&mut model);
    assert_ne!(stamp, Method::Energy.stamp(&model.project, 0, 0));
    let revised = schedule(&model, 0)?;
    let item = revised.lines.iter().find(|q| q.id == target.id).unwrap();
    let section = revised
        .details
        .iter()
        .find(|d| d.code == item.detail)
        .unwrap();
    assert_ne!(section.psi, Some(0.034));
    assert!(section.references.is_empty());
    assert_eq!(before.lines.len(), revised.lines.len());
    let mut changed = 0;
    for (old, new) in before.lines.iter().zip(&revised.lines) {
        let section = before
            .details
            .iter()
            .find(|v| v.code == old.detail)
            .unwrap();
        let touched = section.parts.iter().any(|k| k == modified);
        assert_eq!(old.key != new.key, touched);
        assert_eq!(old.type_hash != new.type_hash, touched);
        assert_eq!(old.location_hash != new.location_hash, touched);
        changed += usize::from(touched);
    }
    assert!(changed > 0 && changed < before.lines.len());
    let stamp = Method::Energy.stamp(&study.project, 0, 0);
    change(&mut study);
    assert_eq!(stamp, Method::Energy.stamp(&study.project, 0, 0));
    for i in [0, 1] {
        let d = schedule(&study, i)?;
        for q in &d.details {
            let count = |layer: &str| q.shapes.iter().filter(|x| x.layer == layer).count();
            assert_eq!(
                count("KH-THERMAL"),
                q.limits.len(),
                "{} {:?}",
                q.code,
                q.parts
            );
            assert_eq!(
                count("KH-CLADDING"),
                q.layers.iter().filter(|a| a.excluded).count()
            );
            for edge in q.shapes.iter().filter(|a| a.layer == "KH-THERMAL") {
                assert!(!edge.closed && edge.points.len() >= 2);
                for (i, p) in edge.points.iter().enumerate() {
                    assert!(
                        edge.points[..i]
                            .iter()
                            .all(|q| q.v().distance(p.v()) > 1e-8)
                    );
                }
            }
        }
    }
    Ok(())
}
