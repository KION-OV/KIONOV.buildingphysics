//! Explicit installation assumptions. "head", "jamb" etc. apply to one
//! family in the current case. An entry such as "sill/F-20" overrides that
//! family only for this opening. CAD dimensions have priority.
use super::{Case, Kind, Line, Survey};
use crate::model::{Installation, Lang};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub source: String,
    pub assumed: bool,
    pub depth_mm: f64,
    pub recess_mm: f64,
    pub gap_mm: f64,
    pub cover_mm: f64,
    pub gap_lambda: f64,
    pub lining_lambda: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door_frame: Option<DoorFrame>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DoorFrame {
    pub visible_mm: f64,
    pub uf: f64,
}

pub const KEYS: [&str; 6] = [
    "head",
    "jamb",
    "sill",
    "door_head",
    "door_jamb",
    "threshold",
];

pub fn family(kind: Kind) -> Option<&'static str> {
    use Kind::*;
    Some(match kind {
        Head => "head",
        Jamb => "jamb",
        Sill => "sill",
        DoorHead => "door_head",
        DoorJamb => "door_jamb",
        Threshold => "threshold",
        _ => return None,
    })
}

pub fn validate(key: &str, v: &Profile) -> Result<()> {
    let (kind, target) = key
        .split_once('/')
        .map_or((key, None), |(k, v)| (k, Some(v)));
    let door = matches!(kind, "door_head" | "door_jamb" | "threshold");
    let prefix = if door { "T-" } else { "F-" };
    ensure!(
        KEYS.contains(&kind)
            && target.is_none_or(|id| id
                .strip_prefix(prefix)
                .and_then(|v| v.parse::<u32>().ok())
                .is_some_and(|n| format!("{prefix}{n}") == id))
            && v.source.len() <= 500
            && !v.source.chars().any(char::is_control)
            && (10.0..=500.).contains(&v.depth_mm)
            && (0.0..=1450.).contains(&v.recess_mm)
            && (0.1..=200.).contains(&v.gap_mm)
            && (0.0..=300.).contains(&v.cover_mm)
            && (0.005..=5.).contains(&v.gap_lambda)
            && (0.005..=5.).contains(&v.lining_lambda)
            && door == v.door_frame.is_some()
            && v.door_frame.is_none_or(
                |p| (5.0..=500.).contains(&p.visible_mm) && (0.05..=5.8).contains(&p.uf)
            ),
        "Einbauschnitt / Sezione di posa · {key}"
    );
    Ok(())
}

pub fn lookup<'a>(survey: &'a Survey, line: &Line) -> Option<&'a Profile> {
    let kind = family(line.kind)?;
    let id = line.parts.get(1)?;
    survey
        .installation
        .get(&format!("{kind}/{id}"))
        .or_else(|| survey.installation.get(kind))
}

#[derive(Clone, Debug, Serialize)]
pub struct Mount {
    pub assumed: bool,
    pub source: String,
    pub from_plan: bool,
    pub x_m: f64,
    pub depth_m: f64,
    pub gap_m: f64,
    pub cover_m: f64,
    pub visible_m: f64,
    pub gap_lambda: f64,
    pub lining_lambda: f64,
    pub uf: f64,
    pub ug: Option<f64>,
    pub edge_psi: Option<f64>,
    pub ud: Option<f64>,
}
impl Mount {
    pub fn actual_m(&self) -> f64 {
        self.visible_m + self.cover_m
    }
    pub fn label(&self, l: Lang) -> String {
        let mode = if self.assumed {
            l.t("Annahme", "Ipotesi")
        } else {
            l.t("Eingabe", "Dato")
        };
        let basis = if self.from_plan {
            " · KIONOV.plan"
        } else {
            ""
        };
        format!("{mode}{basis} · {}", self.source)
    }
}
impl Profile {
    pub fn example(door: bool) -> Self {
        Self {
            source: "Beispiel / Esempio".into(),
            assumed: true,
            depth_mm: 80.,
            recess_mm: 100.,
            gap_mm: 12.,
            cover_mm: 20.,
            gap_lambda: 0.04,
            lining_lambda: 0.036,
            door_frame: door.then_some(DoorFrame {
                visible_mm: 90.,
                uf: 1.35,
            }),
        }
    }
    pub fn dimensions(&self, pose: Option<&Installation>) -> [f64; 4] {
        if let Some(q) = pose {
            [q.recess, q.frame, q.gap, q.overlap]
        } else {
            [self.recess_mm, self.depth_mm, self.gap_mm, self.cover_mm]
        }
    }
    pub fn resolve(&self, c: &Case, line: &Line, wall_m: f64, l: Lang) -> Result<Mount> {
        let kind = family(line.kind).context("FEM · Profilo")?;
        validate(kind, self)?;
        ensure!(
            !self.source.trim().is_empty(),
            "{}",
            l.t(
                "Quelle oder Annahme für den Einbau angeben.",
                "Indicare fonte o ipotesi per la posa."
            )
        );
        let door = self.door_frame.is_some();
        let other = line.parts.get(1).context("FEM · ID")?;
        let key = other
            .strip_prefix(if door { "T-" } else { "F-" })
            .and_then(|id| id.parse::<u32>().ok())
            .context("FEM · ID")?;
        let (_, opening) = c.model.opening(key).context("FEM · ID")?;
        ensure!(opening.window() != door, "FEM · {other}");
        let pose = c.model.window_details.get(&key);
        let [x, d, g, o] = self.dimensions(pose).map(|v| v / 1000.);
        let spec = c.parts.get(other).with_context(|| {
            l.t(
                "Öffnung ein Produkt zuordnen.",
                "Assegnare un prodotto all’apertura.",
            )
        })?;
        let (w, uf, ug, edge_psi, ud) = if let Some(v) = self.door_frame {
            (v.visible_mm / 1000., v.uf, None, None, spec.part.ud)
        } else {
            let p = spec.part.window.as_ref().with_context(|| {
                l.t(
                    "Rahmenbreite und Uf ergänzen.",
                    "Inserire larghezza visibile e Uf.",
                )
            })?;
            (p.frame_mm / 1000., p.uf, Some(p.ug), Some(p.edge_psi), None)
        };
        let width: f64 = c
            .model
            .openings()
            .filter(|(_, q)| q.id == key)
            .map(|(_, q)| q.width())
            .sum();
        ensure!((0.01..=0.5).contains(&d) && x>=0.001 && x+d+0.001<=wall_m
            && (0.0001..=0.20).contains(&g) && (0.0..=0.30).contains(&o)
            && (0.005..=0.5).contains(&w) && 2.*w<width.min(opening.height)
            && (0.05..=5.8).contains(&uf),
            "{other} · {}",l.t("Einbaulage, Fuge, Ansichtsbreite und Uf prüfen. Beidseits mindestens 1 mm Laibung vorsehen.",
                "Controllare la posa, il giunto, la larghezza visibile e Uf. Il modello richiede almeno 1 mm di spalletta per lato."));
        Ok(Mount {
            source: self.source.trim().into(),
            assumed: self.assumed,
            from_plan: pose.is_some(),
            x_m: x,
            depth_m: d,
            gap_m: g,
            cover_m: o,
            visible_m: w,
            gap_lambda: self.gap_lambda,
            lining_lambda: self.lining_lambda,
            uf,
            ug,
            edge_psi,
            ud,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        klimahaus::{
            details,
            static137::{Settings, adjacent},
        },
        study::Study,
    };
    use std::path::Path;

    #[test]
    fn typed_placement_and_plan_priority() {
        let mut p = Profile::example(false);
        for good in ["head", "jamb/F-20", "sill/F-80"] {
            assert!(validate(good, &p).is_ok())
        }
        for bad in [
            "door_jamb",
            "head/T-20",
            "sill/F-02",
            "sill/F-44/5",
            "A1",
            "jamb/",
            "",
        ] {
            assert!(validate(bad, &p).is_err());
        }
        let d = Profile::example(true);
        assert!(validate("threshold/T-90", &d).is_ok());
        assert!(validate("door_head/F-21", &d).is_err());
        p.gap_lambda = 0.;
        assert!(validate("jamb", &p).is_err());
        p.gap_lambda = f64::NAN;
        assert!(validate("jamb", &p).is_err());
        let plan = Installation {
            recess: 126.,
            frame: 86.,
            gap: 8.,
            overlap: 22.,
            outside: 10.,
            insulation: 160.,
            core: 175.,
            inside: 15.,
        };
        assert_eq!(p.dimensions(Some(&plan)), [126., 86., 8., 22.]);
    }

    #[test]
    #[ignore = "requires the synthetic installation study"]
    fn only_a_changed_connection_loses_identity() -> Result<()> {
        let Ok(path) = std::env::var("KIONOV_KH_MOUNT_TEST") else {
            return Ok(());
        };
        let study = Study::open(Path::new(&path))?;
        let original = &study.project.cases[0];
        let mut settings = Settings::for_case(&study.project, original);
        let c = adjacent::thermal(original, &settings).into_owned();
        let inv = c.junctions_for(Some(&settings));
        let ids = details::identities(&c, &inv, Some(&settings));
        let other = settings
            .audit
            .joints
            .installation
            .remove("jamb/F-20")
            .context("Override")?;
        let shared = details::identities(&c, &inv, Some(&settings));
        let survey = &settings.audit.joints;
        let mut affected = 0;
        for ((a, b), line) in ids.iter().zip(&shared).zip(&inv.graph.lines) {
            let hit = line.kind == Kind::Jamb && line.parts[1] == "F-20";
            assert_eq!(hit, a.token != b.token);
            assert_eq!(hit, a.place != b.place);
            if hit {
                assert_eq!(lookup(survey, line).unwrap().recess_mm, 121.);
                assert_eq!(other.resolve(&c, line, 0.36, Lang::De)?.x_m, 0.134);
                assert!(other.resolve(&c, line, 0.15, Lang::De).is_err());
                let mut missing = other.clone();
                missing.source.clear();
                assert!(missing.resolve(&c, line, 0.36, Lang::It).is_err());
                affected += 1;
            }
        }
        assert_eq!(affected, 2);
        Ok(())
    }
}
