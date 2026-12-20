use super::*;
use crate::klimahaus::{
    derive_with,
    static137::{self, Preset, Settings},
};

#[test]
#[ignore = "uses the synthetic annual test study"]
fn room_ledger_and_failed_edits() -> Result<()> {
    let source = std::env::var("KIONOV_KH_REFERENCE")?;
    let mut study = Study::open(Path::new(&source))?;
    let cfg: Preset = serde_json::from_slice(include_bytes!(
        "../../../../Beispiel/KlimaHaus-Luftraum.json"
    ))?;
    let a = &cfg.variants["A"];
    let c = &study.project.cases[0];
    let room = |n: usize| c.model.zones[n - 1].id.clone();
    let inv = derive_with(&study.project, c, a)?;
    let schedule = &inv.openings;
    assert_eq!(schedule.rows.len(), 2);
    assert_eq!(schedule.rows[0].id, "ST-1");
    assert_eq!(schedule.rows[1].rooms(), "R1 / R6");
    let corrected = schedule.adjust(c);
    assert!((corrected.model.zones[5].area - 13.1336).abs() < 1e-8);
    assert!((corrected.model.zones[0].volume - 49.3908).abs() < 1e-8);
    assert!((corrected.model.zones[7].area - 31.0904).abs() < 1e-8);
    assert_eq!(c.model.zones[0].area, corrected.model.zones[0].area);
    assert!(matches!(Schedule::default().adjust(c), Cow::Borrowed(_)));
    let verify = |items: Vec<Cut>| {
        let mut settings = a.clone();
        settings.voids = items;
        derive_with(&study.project, c, &settings)
    };
    let one = a.voids[0].clone();
    assert!(verify(vec![one.clone(), one.clone()]).is_err());
    let mut two = one.clone();
    for p in &mut two.points {
        p.x += 2.;
    }
    assert!(verify(vec![one.clone(), two.clone()]).is_err()); // touches
    for p in &mut two.points {
        p.x += 0.1;
    }
    let both = verify(vec![one.clone(), two])?;
    assert!((both.totals.contour_m2 - 184.6592).abs() < 1e-7);
    assert!((both.totals.net_m3 - 441.5831).abs() < 1e-7);
    assert!((both.totals.contour_m3 - inv.totals.contour_m3).abs() < 1e-7);
    assert_eq!(both.openings.deductions.len(), 1);
    let mut missing = one.clone();
    missing.upper = room(2);
    assert!(verify(vec![missing]).is_err());
    let mut wall = one.clone();
    wall.points[0].x = 0.01;
    assert!(verify(vec![wall]).is_err());
    let mut diagonal = one.clone();
    diagonal.points.swap(0, 1);
    assert!(verify(vec![diagonal.clone()]).is_err());
    let mut stairs = Cut {
        lower: room(3),
        upper: room(8),
        points: schedule.rows[0].points.clone(),
        note: String::new(),
    };
    for p in &mut stairs.points {
        *p = Pt::from((p.v() + DVec2::new(10.65, 4.58)) * 0.5);
    }
    let err = verify(vec![stairs]).err().expect("native stair collision");
    assert!(format!("{err:#}").contains("überschneiden"), "{err:#}");
    let mut manual = a.clone();
    manual.envelope_manual = true;
    assert!(derive_with(&study.project, c, &manual).is_err());
    let mut other = c.clone();
    other.model.zones[5].inside = false;
    assert!(link(&other.model, &one).is_err());
    assert!(link(&c.model, &one).is_ok());
    let base = Settings::for_case(&study.project, c);
    let mut fail = cfg.clone();
    fail.variants.get_mut("B").unwrap().voids = vec![diagonal];
    assert!(static137::apply(&mut study, &serde_json::to_vec(&fail)?).is_err());
    assert_eq!(
        Settings::for_case(&study.project, &study.project.cases[0]),
        base
    );
    Ok(())
}
