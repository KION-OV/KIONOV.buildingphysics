//! Standalone synthetic roof fixture. Measurements in metres.
use super::bp::{klimahaus::static137::Settings, store, study::Study};
use anyhow::{Context, Result, ensure};
use std::path::Path;
pub fn gable(source: &Path, pitch: f64) -> Result<Study> {
    build(source, pitch, false)
}

/// Only the synthetic comparison model gets a new screed thickness. A
/// measured roof gauge is not supplied in this case – the roof assembly
/// sets the normal depth and the CAD underside stays at the same elevation.
fn align(c: &mut super::bp::model::Case) -> Result<f64> {
    let (slab, roof, screed) = match c.name.as_str() {
        "A" => ("GD01@1", "DA01@1", 50.),
        "B" => ("GD02@1", "DA02@1", 55.),
        _ => anyhow::bail!("Dachtest A/B"),
    };
    let mut parts = c.parts.clone();
    let mut revised = parts.products.get(slab).context("Decke / Solaio")?.clone();
    let p = &mut revised.part;
    p.layers
        .iter_mut()
        .find(|l| l.material == "S")
        .context("Estrich / Massetto")?
        .mm = screed;
    ensure!((p.width() - 330.).abs() < 1e-6, "Decke / Solaio · 330 mm");
    p.revision += 1;
    p.source = format!("Beispiel / Esempio · Estrich / Massetto {screed} mm");
    // Acoustic evidence belongs exclusively to the original assembly.
    p.r_db = None;
    p.ln_db = None;
    p.acoustic_source = None;
    let targets = parts
        .assignments
        .iter()
        .filter(|(_, product)| product.as_str() == slab)
        .map(|(key, _)| key.to_owned())
        .collect();
    parts
        .apply(&c.model.assignment_targets(), &targets, Some(&revised))
        .map_err(anyhow::Error::msg)?;
    let normal = parts
        .products
        .get(roof)
        .context("Dach / Tetto")?
        .part
        .width()
        * 0.001;
    c.set_parts(parts)?;
    Ok(normal)
}

/// Keep the entire flat roof and CAD geometry. Revise only the assemblies
/// assigned to the intermediate floor; discard prior numerical results.
#[cfg_attr(test, allow(dead_code))]
pub fn slabs(source: &Path) -> Result<Study> {
    slabs_from(Study::open(source)?)
}

pub fn slabs_from(mut study: Study) -> Result<Study> {
    ensure!(
        study.project.uid == "DEMO-HUELLE-6"
            && study.project.sample
            && study.project.cases.len() == 2,
        "Haus am Hof · A/B"
    );
    study.project.name = "Haus am Hof · Sockel / Casa al maso · Zoccolo".into();
    study.records.clear();
    study.joint_runs.clear();
    for c in &mut study.project.cases {
        align(c)?;
    }
    Ok(study)
}

pub fn build(source: &Path, pitch: f64, aligned: bool) -> Result<Study> {
    build_from(Study::open(source)?, pitch, aligned)
}

pub fn build_from(mut study: Study, pitch: f64, aligned: bool) -> Result<Study> {
    use super::bp::{
        klimahaus::{
            cad, derive,
            geometry::{Foundation, Gauge},
        },
        library::joints::{Body, Storey},
        model::Pt,
    };
    ensure!(
        study.project.uid == "DEMO-HUELLE-6" && study.project.sample,
        "Haus am Hof"
    );
    ensure!((0.1..=70.).contains(&pitch), "0.1–70°");
    let cos = pitch.to_radians().cos();
    // The sample gets a new revision. Preserve its verified floors and
    // stair aperture before changing the geometry fingerprint.
    let p = &study.project;
    let original = &p.cases[0];
    let cfg = Settings::for_case(p, original);
    let src = cad::source(p, original, &cfg)?.context("Haus am Hof · KIONOV.plan")?;
    let house = serde_json::to_value(&src)?["house"].clone();
    let plate = |ix: usize| -> Result<Vec<[f64; 2]>> {
        let ring: Vec<Pt> =
            serde_json::from_value(house["levels"][ix]["plate"]["outline"].clone())?;
        Ok(ring.iter().map(|p| [p.x, -p.y]).collect())
    };
    let floors = [plate(0)?, plate(1)?];
    let raw =
        serde_json::to_vec(&serde_json::json!({"cad_ng":{"meta":{"uid":p.uid},"house":house}}))?;
    let openings = derive(p, original)?.openings;
    let stair = openings
        .rows
        .iter()
        .find(|q| q.floor == 1 && q.stair)
        .context("ST-1")?;
    let ring = vec![
        [-0.18, -0.18],
        [8.18, -0.18],
        [8.18, 1.82],
        [12.18, 1.82],
        [12.18, 8.18],
        [-0.18, 8.18],
    ];
    let mut body = Body {
        id: "slope".into(),
        kind: "roof".into(),
        floor: Some(1),
        name: "Dach".into(),
        z: 6.08,
        depth: 0.36,
        pitch,
        normal: [0., 1.],
        ridge: 4.,
        ring: ring.clone(),
        holes: vec![],
        area: (12.36 * 8.36 - 8.) / cos,
    };
    study.project.name = if aligned {
        "Haus am Hof Dach · Planmaße"
    } else {
        "Haus am Hof Dach · Prüffall"
    }
    .into();
    study.records.clear();
    study.joint_runs.clear();
    let gauge = Gauge {
        foundation: Foundation::Raft,
        roof_depth_mm: (!aligned).then_some(360.),
        ..Default::default()
    };
    for c in &mut study.project.cases {
        if aligned {
            body.depth = align(c)?;
        }
        let m = &mut c.model;
        let sh = &mut m.shell;
        sh.levels = vec![
            Storey {
                id: "base".into(),
                name: "0".into(),
                z: 0.,
                clear: 3.,
                slab: 0.33,
                outline: floors[0].clone(),
            },
            Storey {
                id: "upper".into(),
                name: "1".into(),
                z: 3.33,
                clear: 2.75,
                slab: 0.33,
                outline: floors[1].clone(),
            },
        ];
        body.normal = if c.name == "A" { [0., 1.] } else { [1., 0.] };
        body.ridge = if c.name == "A" { 4. } else { 6. };
        sh.voids
            .insert(1, vec![stair.points.iter().map(|p| [p.x, p.y]).collect()]);
        sh.boundary.insulated_roof = Some(body.id.clone());
        sh.bodies.push(body.clone());
        m.fingerprint = store::fingerprint(&(&m.fingerprint, &body));
        m.revision = if aligned { "Dach-2" } else { "Dach-1" }.into();
        for d in &mut m.horizontal {
            if d.top && d.to.is_none() && !d.junction && m.zones[d.from].floor == 1 {
                d.area /= cos;
            }
        }
        let xy = |p: Pt| [p.x, p.y];
        for f in &mut m.faces {
            let z = &m.zones[f.from];
            if z.floor == 1 {
                let extra = body.extra(xy(f.a), xy(f.b), z.z + z.height);
                f.gross += extra;
                f.opaque += extra;
            }
        }
        for z in m.zones.iter_mut().filter(|z| z.floor == 1) {
            let mut v = 0.;
            let a = z.contour[0].v();
            for pair in z.contour[1..].windows(2) {
                let sign = (pair[0].v() - a).perp_dot(pair[1].v() - a).signum();
                v += sign * body.volume([a.to_array(), xy(pair[0]), xy(pair[1])], z.z);
            }
            z.volume = v.abs();
        }
        c.kh_static = Some(Settings {
            example: true,
            gauge: Some(gauge),
            north_confirmed: true,
            fields: [("Heizanlagen - Riscaldamento!L7".to_owned(), 7.0.into())].into(),
            notes: "Dachtest mit Flächenheizung im Boden. Separate Beispielannahme für die höheren Räume.".into(),
            ..Default::default()
        });
    }
    let p = &study.project;
    let checked = p
        .cases
        .iter()
        .map(|c| cad::Source::from_json(&raw, p, c))
        .collect::<Result<Vec<_>>>()?;
    for (c, source) in study.project.cases.iter_mut().zip(checked) {
        c.model.cad_source = Some(source);
    }
    Ok(study)
}
