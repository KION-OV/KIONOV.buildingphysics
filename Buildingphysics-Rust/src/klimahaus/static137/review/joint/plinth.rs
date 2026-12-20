//! F2 raft against soil. An explicit assignment joins one construction
//! revision to its analytical ground row and to the finished outside level.
//! The corresponding spreadsheet inputs also control the detail drawing.
use super::{Case, Kind, Line, Survey};
use crate::{
    klimahaus::{
        geometry::Foundation,
        static137::{Settings, ground},
    },
    model::Lang,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
mod support;
pub use support::Support;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub source: String,
    pub assumed: bool,
    pub row: usize,
    /// Drop from the finished internal floor level down to the outside ground.
    pub drop_mm: f64,
    /// The edge strip replaces the outer slab band up to the finished floor.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub continuous: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_support: Option<Support>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door_support: Option<Support>,
}

pub fn validate(s: &Survey) -> Result<()> {
    let mut used = BTreeSet::new();
    for (name, q) in &s.rafts {
        ensure!(
            !name.trim().is_empty()
                && name.len() <= 256
                && !name.chars().any(char::is_control)
                && !q.source.trim().is_empty()
                && q.source.len() <= 256
                && !q.source.chars().any(char::is_control)
                && matches!(q.row, 14 | 15)
                && used.insert(q.row)
                && q.wall_support
                    .iter()
                    .chain(q.door_support.iter())
                    .all(Support::valid)
                && (0.0..=1500.).contains(&q.drop_mm),
            "Gründungsplatte / Platea · {name}"
        );
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Month {
    pub month: usize,
    pub monthly_c: [f64; 12],
    pub outside_c: f64,
    pub annual_c: f64,
    pub previous_c: f64,
    pub ground_c: f64,
    pub fi: f64,
}
impl Month {
    /// Monthly approximation for soil temperature. The average of each
    /// monthly outdoor mean and the annual mean is shifted forward one
    /// month. In a tie retain the colder of the two soil temperatures.
    pub fn coldest(v: &[f64]) -> Option<Self> {
        if v.len() != 12
            || v.iter()
                .any(|q| !q.is_finite() || !(-100.0..=100.0).contains(q))
        {
            return None;
        }
        let annual_c = v.iter().sum::<f64>() / 12.;
        let previous = |i: usize| v[(i + 11) % 12];
        let i = (0..12).min_by(|&a, &b| {
            v[a].total_cmp(&v[b])
                .then_with(|| previous(a).total_cmp(&previous(b)))
        })?;
        let outside_c = v[i];
        let previous_c = previous(i);
        let ground_c = (previous_c + annual_c) / 2.;
        if outside_c >= 19.999 || ground_c >= 20. {
            return None;
        }
        let fi = (20. - ground_c) / (20. - outside_c);
        Some(Self {
            month: i + 1,
            monthly_c: v.try_into().ok()?,
            outside_c,
            annual_c,
            previous_c,
            ground_c,
            fi,
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Rim {
    pub depth_m: f64,
    pub width_m: f64,
    pub resistance: f64,
}
impl Rim {
    pub fn lambda(self) -> f64 {
        self.width_m / self.resistance
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Joint {
    pub assembly: String,
    pub spec: Spec,
    pub foundation: Foundation,
    pub lambda: Option<f64>,
    pub rim: Option<Rim>,
    pub incomplete: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub support_build: Option<String>,
}
pub(crate) struct Cut {
    pub lambda: f64,
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}
impl Joint {
    pub fn drop_m(&self) -> f64 {
        self.spec.drop_mm / 1000.
    }
    fn check(&self, d: f64, l: Lang) -> Result<f64> {
        ensure!(
            self.foundation == Foundation::Raft,
            "{}",
            l.t(
                "Den Sockelschnitt der Gründungsplatte F2 zuordnen.",
                "Associare la sezione dello zoccolo alla platea F2."
            )
        );
        ensure!(
            self.drop_m() <= d + 1e-9,
            "{}",
            l.t(
                "Gelände liegt unter der Gründungsplatte. Auflager und Höhenlage prüfen.",
                "Terreno sotto la platea. Verificare appoggio e quota."
            )
        );
        ensure!(
            !self.incomplete,
            "{}",
            l.t(
                "Für die vertikale Randdämmung Rn, dn und D im Erdreichblatt prüfen.",
                "Verificare Rn, dn e D dell’isolamento perimetrale verticale nel foglio terreno."
            )
        );
        self.lambda
            .filter(|v| (0.01..=20.).contains(v))
            .context(l.t(
                "Wärmeleitfähigkeit des Bodens im Erdreichblatt ergänzen.",
                "Indicare la conduttività del terreno nel foglio terreno.",
            ))
    }

    /// Local coordinates in metres, origin at the exterior face of the wall
    /// on the top of the finished floor. The sheet's D always starts at grade.
    /// The flush option replaces the slab edge, never the clear frame support.
    pub(crate) fn cut(&self, slab: f64, wall: f64, frame: Option<f64>, l: Lang) -> Result<Cut> {
        let lambda = self.check(slab, l)?;
        let z = -self.drop_m();
        let width = self.rim.map_or(0., |r| r.width_m);
        let mut y0 = z - self.rim.map_or(0., |r| r.depth_m);
        if !self.spec.continuous {
            return Ok(Cut {
                lambda,
                x0: if width == 0. { 0. } else { -width },
                x1: 0.,
                y0,
                y1: z,
            });
        }
        ensure!(
            self.rim.is_some(),
            "{}",
            l.t(
                "Für den gedämmten Plattenrand Rn, dn und D im Erdreichblatt ergänzen.",
                "Per il bordo isolato della platea completare Rn, dn e D nel foglio terreno."
            )
        );
        ensure!(
            wall - width >= 0.001 && frame.is_none_or(|x| x + 1e-9 >= width),
            "{}",
            l.t(
                "Die Randdämmung muss schmaler als die Wand sein und vor dem Rahmenauflager enden.",
                "L’isolamento perimetrale deve essere più sottile della parete e lasciare libero l’appoggio del telaio."
            )
        );
        ensure!(
            y0 <= -slab + 1e-9,
            "{}",
            l.t(
                "Die durchgehende Dämmung muss mindestens bis zur Unterkante der Bodenplatte reichen. Tiefe D ab Gelände prüfen.",
                "L’isolamento continuo deve raggiungere almeno l’intradosso della platea. Verificare la profondità D dal terreno."
            )
        );
        if (y0 + slab).abs() <= 1e-9 {
            y0 = -slab;
        }
        Ok(Cut {
            lambda,
            x0: 0.,
            x1: width,
            y0,
            y1: 0.,
        })
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Site {
    pub key: String,
    pub joint: Joint,
}

/// A cut at a threshold must use the slab on both sides of that same
/// opening. No nearest-floor search or choice based only on the storey.
fn slab<'a>(line: &'a Line, neighbours: &[&'a Line]) -> Option<&'a String> {
    if line.kind == Kind::Ground {
        return line.parts.get(1);
    }
    if line.kind != Kind::Threshold || line.zones.len() != 1 {
        return None;
    }
    let mut keys = BTreeSet::new();
    let mut ends = [false; 2];
    let matches =
        |p: [f64; 3], q: [f64; 3]| p.into_iter().zip(q).all(|(x, y)| (x - y).abs() < 1e-6);
    for &v in neighbours {
        if v.floor != line.floor || v.zones != line.zones || v.parts.first() != line.parts.first() {
            continue;
        }
        for (i, p) in [line.a, line.b].into_iter().enumerate() {
            if matches(p, v.a) || matches(p, v.b) {
                ends[i] = true;
                keys.insert(v.parts.get(1)?);
            }
        }
    }
    if ends == [true, true] && keys.len() == 1 {
        keys.into_iter().next()
    } else {
        None
    }
}

/// Shared by the editor and the solver. Never identify a slab from a
/// room number alone, even for an apparently unambiguous threshold.
pub(super) fn slab_keys(lines: &[Line]) -> BTreeMap<usize, &String> {
    let mut neighbours = BTreeMap::<_, Vec<_>>::new();
    for line in lines.iter().filter(|q| q.kind == Kind::Ground) {
        neighbours.entry(line.parts.first()).or_default().push(line);
    }
    lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| {
            let keys = neighbours.get(&line.parts.first())?;
            slab(line, keys).map(|key| (i, key))
        })
        .collect()
}

pub(crate) fn bind(c: &Case, lines: &[Line], s: &Settings) -> BTreeMap<usize, Site> {
    if s.audit.joints.rafts.is_empty() {
        return BTreeMap::new();
    }
    slab_keys(lines)
        .into_iter()
        .filter_map(|(i, key)| {
            let line = &lines[i];
            let assembly = c.parts.assignments.get(key)?;
            let spec = s.audit.joints.rafts.get(assembly)?;
            let get = |cell: &str| {
                s.fields
                    .get(&format!("{}!{cell}", ground::SHEET))
                    .and_then(|v| v.number())
            };
            let val = |letter: char| get(&format!("{letter}{}", spec.row));
            let input = [val('E'), val('F'), val('G')];
            let rim = match input {
                [Some(r), Some(w), Some(d)]
                    if (0.001..=1.).contains(&w)
                        && (0.001..=5.).contains(&d)
                        && r > 0.
                        && (0.0001..=2000.).contains(&(w / r)) =>
                {
                    Some(Rim {
                        width_m: w,
                        depth_m: d,
                        resistance: r,
                    })
                }
                _ => None,
            };
            let spec = spec.for_line(line.kind);
            let support_build = spec
                .selected()
                .and_then(|_| c.parts.get(key))
                .map(Support::signature);
            let joint = Joint {
                assembly: assembly.clone(),
                spec,
                support_build,
                foundation: s.gauge.unwrap_or_default().foundation,
                lambda: get("G6"),
                rim,
                incomplete: rim.is_none() && input.iter().flatten().any(|v| *v != 0.),
            };
            Some((
                i,
                Site {
                    key: key.clone(),
                    joint,
                },
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Joint {
        Joint {
            assembly: "BP".into(),
            spec: Spec {
                source: "Beispiel".into(),
                assumed: true,
                row: 14,
                drop_mm: 150.,
                continuous: true,
                wall_support: None,
                door_support: None,
            },
            foundation: Foundation::Raft,
            lambda: Some(2.),
            rim: Some(Rim {
                width_m: 0.08,
                depth_m: 0.8,
                resistance: 2.,
            }),
            incomplete: false,
            support_build: None,
        }
    }

    #[test]
    fn flush_strip_is_measured_from_grade_and_does_not_cover_the_support() {
        let mut s = sample();
        let de = Lang::De;
        let p = s.cut(0.596, 0.36, Some(0.08), de).unwrap();
        assert_eq!((p.x0, p.x1, p.y1), (0., 0.08, 0.));
        assert!((p.y0 + 0.95).abs() < 1e-9);
        assert!(s.cut(0.596, 0.08, None, de).is_err());
        assert!(s.cut(0.596, 0.36, Some(0.079), de).is_err());
        s.rim.as_mut().unwrap().depth_m = 0.446;
        assert_eq!(s.cut(0.596, 0.36, None, de).unwrap().y0, -0.596);
        s.rim.as_mut().unwrap().depth_m = 0.445;
        assert!(s.cut(0.596, 0.36, None, de).is_err());
        s.rim = None;
        assert!(s.cut(0.596, 0.36, None, de).is_err());
    }

    #[test]
    fn separate_supports_clip_the_finish_only_above_the_bound_layer() {
        let mut slab = sample();
        let build = "a".repeat(64);
        let block = |lambda| Support {
            layer: 3,
            build: build.clone(),
            material: "Test".into(),
            lambda,
            source: "Studie".into(),
            assumed: true,
        };
        slab.spec.wall_support = Some(block(0.15));
        slab.spec.door_support = Some(block(0.08));
        slab.support_build = Some(build);
        let spec = slab.spec.clone();
        let assembly = [
            ("B1", 0.24),
            ("B2", 0.004),
            ("B3", 0.25),
            ("B4", 0.025),
            ("B5", 0.065),
            ("B6", 0.012),
        ];
        let edge = slab.cut(0.596, 0.36, Some(0.094), Lang::De).unwrap();
        slab.spec = spec.for_line(Kind::Ground);
        assert!(slab.spec.door_support.is_none());
        let q = slab.seat(&edge, 0.36, assembly, Lang::De).unwrap().unwrap();
        assert_eq!((q.x0, q.x1, q.support.lambda), (0.08, 0.36, 0.15));
        assert!((q.y0 + 0.102).abs() < 1e-10);
        assert_eq!(q.start(-0.102), 0.36);
        assert_eq!(q.start(-0.352), 0.08);
        slab.spec = spec.for_line(Kind::Threshold);
        assert!(slab.spec.wall_support.is_none());
        let q = slab
            .seat(&edge, 0.178, assembly, Lang::It)
            .unwrap()
            .unwrap();
        assert_eq!((q.x0, q.x1, q.support.lambda), (0.08, 0.178, 0.08));
        assert!(slab.seat(&edge, 0.08, assembly, Lang::It).is_err());
        let mut gap = assembly;
        gap[3].0 = "B7";
        assert!(slab.seat(&edge, 0.178, gap, Lang::De).is_err());
        assert!(
            slab.seat(&edge, 0.178, assembly.into_iter().take(3), Lang::It)
                .is_err()
        );
        slab.support_build = Some("b".repeat(64));
        assert!(slab.seat(&edge, 0.178, assembly, Lang::It).is_err());
    }

    #[test]
    fn threshold_uses_one_slab_on_both_sides_of_the_same_wall() {
        let line = |kind: Kind, name: &str, a: f64, b: f64| Line {
            kind,
            floor: 0,
            zones: vec![0],
            parts: vec!["W-1".into(), name.to_string()],
            a: [a, 0., 0.],
            b: [b, 0., 0.],
            metres: (b - a).abs(),
            angle: None,
        };
        let lines = [
            line(Kind::Ground, "B-1", 1., 0.),
            line(Kind::Threshold, "T-1", 1., 2.),
            line(Kind::Ground, "B-1", 2., 3.),
        ];
        assert_eq!(slab_keys(&lines).get(&1).map(|k| k.as_str()), Some("B-1"));
        assert!(!slab_keys(&lines[..2]).contains_key(&1));
        for change in 0..5 {
            let mut other = lines.clone();
            let q = &mut other[2];
            match change {
                0 => q.parts[1] = "B-2".into(),
                1 => q.parts[0] = "W-2".into(),
                2 => q.zones[0] = 1,
                3 => q.floor = 1,
                _ => q.a[0] += 0.01,
            }
            assert!(!slab_keys(&other).contains_key(&1));
        }
    }

    #[test]
    fn original_raft_keeps_its_identity_and_buried_insulation() {
        let mut s = sample();
        let old = r#"{"source":"Beispiel","assumed":true,"row":14,"drop_mm":150.0}"#;
        s.spec = serde_json::from_str(old).unwrap();
        assert!(!s.spec.continuous);
        assert_eq!(serde_json::to_string(&s.spec).unwrap(), old);
        let p = s.cut(0.596, 0.36, Some(0.06), Lang::De).unwrap();
        assert_eq!((p.x0, p.x1, p.y1), (-0.08, 0., -0.15));
        assert!((p.y0 + 0.95).abs() < 1e-9);
    }

    #[test]
    fn annual_mean_and_one_month_delay() {
        let t = Month::coldest(&[-3., 0., 4., 8., 12., 16., 20., 16., 12., 8., 4., -1.]).unwrap();
        assert_eq!(
            (t.month, t.previous_c, t.annual_c, t.ground_c),
            (1, -1., 8., 3.5)
        );
        assert!((20. - t.fi * (20. - t.outside_c) - 3.5).abs() < 1e-12);
        assert!(Month::coldest(&[0.; 11]).is_none());
        assert!(Month::coldest(&[20.; 12]).is_none());
        let mut v = [1.; 12];
        v[0] = f64::NAN;
        assert!(Month::coldest(&v).is_none());
    }
}
