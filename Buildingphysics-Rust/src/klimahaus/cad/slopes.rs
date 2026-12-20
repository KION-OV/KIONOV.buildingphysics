//! Editable roof volume on the linked storey drawings. In KIONOV.plan
//! the eave elevation refers to the upper face. BP uses the underside.
use super::*;
use crate::{klimahaus::geometry::atria::polygon, library::joints::Body};

fn volume(v: &Body) -> Option<Value> {
    let valid_id = (3..=72).contains(&v.id.len())
        && v.id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
    if !valid_id
        || !v.holes.is_empty()
        || !(1. ..=80.).contains(&v.pitch)
        || !(0.02..=3.).contains(&v.depth)
    {
        return None;
    }
    let ring = v
        .ring
        .iter()
        .map(|p| Pt { x: p[0], y: -p[1] })
        .collect::<Vec<_>>();
    if !polygon::simple(&ring) || ring.iter().any(|q| q.v().abs().max_element() > 100000.) {
        return None;
    }
    let mut n = DVec2::new(v.normal[0], -v.normal[1]);
    let mut ridge = v.ridge;
    if (n.length() - 1.).abs() > 1e-8 {
        return None;
    }
    // A ridge axis in Plan is undirected. Reverse the signed distance
    // together with the normal if its angle would be outside 0..180°.
    if n.x > 0. {
        n = -n;
        ridge = -ridge;
    }
    let angle = (-n.x).abs().atan2(n.y).to_degrees();
    let (a, b) = ring
        .iter()
        .map(|p| n.dot(p.v()))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), d| {
            (a.min(d), b.max(d))
        });
    let fraction = (ridge - a) / (b - a);
    let z = v.z + v.depth / v.pitch.to_radians().cos();
    if !(0.05..=0.95).contains(&fraction) || !(-500. ..=2000.).contains(&z) {
        return None;
    }
    let name = if v.name.trim().is_empty() || v.name.chars().any(|c| c.is_control()) {
        "KH Dach"
    } else {
        v.name.trim()
    };
    let label = name.chars().take(56).collect::<String>();
    Some(json!({
        "id":v.id,"label":label,"kind":"roof","level":null,"z":z,"depth":v.depth,"ring":ring,"cuts":[],
        "pitch":v.pitch,"angle":angle,"ridge":fraction,"clear":2.60,"wall":0.24
    }))
}
pub(super) fn roof(m: &Model, inv: &mut Inventory) -> Option<Value> {
    let id = m.shell.boundary.insulated_roof.as_deref()?;
    let v = m
        .shell
        .bodies
        .iter()
        .find(|q| q.id == id && q.kind == "roof")?;
    if let Some(data) = volume(v) {
        Some(json!({"bodies":[data]}))
    } else {
        inv.issues.push("plan-roof".into());
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Body {
        Body {
            id: "KH-test".into(),
            kind: "roof".into(),
            name: "Satteldach".into(),
            floor: Some(1),
            z: 6.,
            depth: 0.36,
            pitch: 35.,
            normal: [1., 0.],
            ridge: 3.,
            ring: vec![[0., 0.], [8., 0.], [8., 6.], [0., 6.]],
            holes: vec![],
            area: 48. / 35f64.to_radians().cos(),
        }
    }
    #[test]
    fn oriented_ridge_and_eave() {
        let mut v = sample();
        for (n, r) in [
            ([1., 0.], 3.),
            ([-1., 0.], -5.),
            ([0., -1.], -4.),
            ([0., 1.], 2.),
            ([0.6, 0.8], 3.7),
            ([-0.8, -0.6], -5.2),
        ] {
            v.normal = n;
            v.ridge = r;
            let data = volume(&v).unwrap();
            let pitch = v.pitch.to_radians();
            let normal = data["angle"].as_f64().unwrap().to_radians();
            let plan = DVec2::new(-normal.sin(), normal.cos());
            let ring: Vec<Pt> = serde_json::from_value(data["ring"].clone()).unwrap();
            let (lo, hi) = ring
                .iter()
                .map(|p| p.v().dot(plan))
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
                    (a.min(x), b.max(x))
                });
            let center = lo + (hi - lo) * data["ridge"].as_f64().unwrap();
            let z = data["z"].as_f64().unwrap() - v.depth / pitch.cos();
            for p in [[0., 0.], [2., 3.], [6., 5.], [8., 6.]] {
                let d = (plan.dot(DVec2::new(p[0], -p[1])) - center).abs();
                let h = z + ((hi - center).max(center - lo) - d) * pitch.tan();
                assert!((h - v.level(p)).abs() < 1e-9);
            }
        }
        v.holes.push(v.ring.clone());
        assert!(volume(&v).is_none());
        v.holes.clear();
        v.pitch = 0.;
        assert!(volume(&v).is_none());
        v.pitch = 35.;
        v.id = "bad id".into();
        assert!(volume(&v).is_none());
    }
}
