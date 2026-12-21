//! Portable CasaClima studies. Only the public component project is embedded.
//! The annual weather, product table and licensed calculator stay local.
use super::{Study, apply};
use crate as bp;
use crate::{model::Project, weather::Weather};
use anyhow::{Context, Result, ensure};
#[cfg(test)]
use chrono::{TimeZone, Utc};
use std::path::PathBuf;

// The CLI geometry example uses the same surfaces, slopes and stair opening.
mod balance;
#[path = "../../../examples/support/dach.rs"]
#[allow(dead_code)]
pub(super) mod dach;
mod nature;
#[path = "../../../examples/support/planung.rs"]
#[allow(dead_code)]
mod planung;
#[path = "../../../examples/support/wohnen.rs"]
#[allow(dead_code)]
mod wohnen;

#[derive(Clone, Debug)]
pub enum HouseExample {
    Exterior,
    Design,
    Engineering,
    Balance,
    NatureSystems,
    NatureDetails,
    Residential,
    Renovation,
    Nature,
    CasaClimaR,
    CasaClimaRA11,
    Ventilation(PathBuf),
}

fn components() -> Result<Study> {
    let study = Study::from_envelope(include_bytes!("../../../Beispiel/Bauteile.kionovbp"))?;
    ensure!(
        study.project.sample
            && study.project.uid == "DEMO-HUELLE-6"
            && study.link.is_none()
            && study.project.cases.len() == 2
            && study
                .project
                .cases
                .iter()
                .all(|c| c.kh_static.is_none() && c.model.zones.len() == 9),
        "Bauteilbeispiel / Esempio degli elementi"
    );
    Ok(study)
}

impl HouseExample {
    /// Only expose a complete local year at the site of this public sample.
    /// Weather::validate checks continuity. These records label the *end* of
    /// each hour, including midnight on the following New Year's Day.
    pub fn weather_year(p: &Project) -> Option<i32> {
        if !p.sample
            || p.uid != "DEMO-HUELLE-6"
            || p.site.country != "IT"
            || p.site.city != "Bolzano"
            || p.site.lat != 46.5
            || p.site.lon != 11.35
            || p.check_weather().is_err()
        {
            return None;
        }
        p.weather.single_year()
    }

    pub fn ventilation_list() -> Option<PathBuf> {
        nature::registered()
    }

    /// The CLI may use the component example with an assigned weather year.
    /// Ignore prior results and keep all other project content immutable.
    pub fn from_study(self, input: Study) -> Result<Study> {
        self.from_study_with_weather(input, None)
    }

    pub(crate) fn from_study_with_weather(
        self,
        input: Study,
        year: Option<Weather>,
    ) -> Result<Study> {
        let mut demo = components()?;
        let p = &input.project;
        if Self::weather_year(p).is_some() {
            demo.project.weather = p.weather.clone();
            demo.project.weather_site = demo.project.weather_key();
        }
        ensure!(
            input.link.is_none()
                && input.dossiers.is_empty()
                && input.joint_runs.is_empty()
                && crate::store::fingerprint(&demo.project) == crate::store::fingerprint(p),
            "Das unveränderte Bauteilbeispiel verwenden. / Usare l’esempio degli elementi originali."
        );
        demo.lang = input.lang;
        self.with_weather(demo, year)
    }

    /// Start a fresh example for the UI, optionally reusing only the weather.
    pub(crate) fn detached(self, year: Option<Weather>) -> Result<Study> {
        self.with_weather(components()?, year)
    }

    fn with_weather(self, mut demo: Study, year: Option<Weather>) -> Result<Study> {
        if let Some(weather) = year {
            demo.project.weather = weather;
            demo.project.weather_site = demo.project.weather_key();
            ensure!(
                Self::weather_year(&demo.project).is_some(),
                "Wetterjahr / Anno meteo"
            );
        }
        self.prepare(demo)
    }

    fn prepare(self, mut s: Study) -> Result<Study> {
        match &self {
            Self::Exterior
            | Self::Design
            | Self::Engineering
            | Self::Balance
            | Self::NatureSystems
            | Self::NatureDetails => {
                let mut study =
                    wohnen::configure(dach::slabs_from(s)?, !matches!(self, Self::Exterior))?;
                if matches!(
                    self,
                    Self::Engineering | Self::Balance | Self::NatureSystems | Self::NatureDetails
                ) {
                    study = planung::configure(study)?;
                }
                if matches!(
                    self,
                    Self::Balance | Self::NatureSystems | Self::NatureDetails
                ) {
                    balance::add_inventory(&mut study)?;
                }
                if matches!(self, Self::NatureSystems | Self::NatureDetails) {
                    balance::revise_systems(&mut study)?;
                }
                if matches!(self, Self::NatureDetails) {
                    balance::install_details(&mut study)?;
                }
                study.preset()?;
                study.validate()?;
                return Ok(study);
            }
            Self::Residential => {
                apply(
                    &mut s,
                    include_bytes!("../../../Beispiel/KlimaHaus-Wohnen.json"),
                )?;
                s.project.name = "Haus am Hof · Wohnen / Casa al maso · Abitazione".into();
            }
            Self::Renovation => {
                s.project.site.kind = "renovation".into();
                s.project.name = "Haus am Hof · Umbau / Casa al maso · Risanamento".into();
                apply(
                    &mut s,
                    include_bytes!("../../../Beispiel/KlimaHaus-Wohnen-Umbau.json"),
                )?;
            }
            Self::Nature | Self::CasaClimaR | Self::CasaClimaRA11 | Self::Ventilation(_) => {
                s = nature::build(s, &self)?
            }
        }
        for c in &mut s.project.cases {
            // The schedule is per zone, the residential static input per home.
            c.usage.occupancy = 4. / c.model.zones.len() as f64;
            let cfg = c.kh_static.as_mut().context("KlimaHaus")?;
            ensure!(
                cfg.example && cfg.reference.is_none() && cfg.audit.evidence.is_empty(),
                "Beispiel / Esempio"
            );
            cfg.notes.push_str(" Stundenmodell mit vier Personen, zu gleichen Teilen auf neun Zonen verteilt. / Modello orario con quattro persone ripartite uniformemente nelle nove zone.");
        }
        match self {
            Self::Nature | Self::CasaClimaR | Self::CasaClimaRA11 => nature::ownership(&mut s)?,
            Self::Ventilation(path) => nature::select_air(&mut s, &path)?,
            _ => {}
        }
        s.selected = 1;
        s.preset()?;
        s.validate()?;
        Ok(s)
    }
}

pub fn residential_example(s: Study) -> Result<Study> {
    HouseExample::Residential.from_study(s)
}

pub fn renovation_example(s: Study) -> Result<Study> {
    HouseExample::Renovation.from_study(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    #[test]
    fn residential_demo_is_explicit_and_never_replaces_existing_settings() -> Result<()> {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("Beispiel/Bauteile.kionovbp");
        let before = std::fs::read(&src)?;
        let base = Study::open(&src)?;
        let mut other = base.clone();
        other.project.sample = false;
        assert!(residential_example(other).is_err());
        let mut other = base.clone();
        other.project.uid = "OTHER".into();
        assert!(residential_example(other).is_err());
        let u = renovation_example(base.clone())?;
        assert_eq!(u.project.site.kind, "renovation");
        assert_eq!(u.selected, 1);
        assert!(
            u.project.cases[0]
                .kh_static
                .as_ref()
                .unwrap()
                .phase
                .is_none()
        );
        let target = &u.project.cases[1];
        let cfg = target.kh_static.as_ref().unwrap();
        let phase = cfg.phase.as_ref().unwrap();
        assert_eq!(phase.variant.as_deref(), Some("A"));
        assert!(phase.valid(&u.project, target, cfg));
        assert_eq!(
            cfg.application.code,
            Some(super::super::application::Code::S2R)
        );
        assert!(
            u.records
                .iter()
                .all(|q| q.stamp == q.result.method().stamp(&u.project, q.case, q.zone))
        );
        assert!(renovation_example(u).is_err());
        let s = residential_example(base)?;
        assert_eq!(s.project.weather.hours.len(), 24);
        assert_eq!(s.records.len(), 10);
        assert!(
            s.records
                .iter()
                .all(|q| q.stamp == q.result.method().stamp(&s.project, q.case, q.zone))
        );
        for c in &s.project.cases {
            assert!((c.model.zones.len() as f64 * c.usage.occupancy - 4.).abs() < 1e-9);
            let settings = c.kh_static.as_ref().unwrap();
            assert!(settings.example && settings.reference.is_none());
            assert_eq!(
                settings.fields[&format!("{}!G18", super::super::OBJECT)].number(),
                Some(0.)
            );
        }
        assert!(residential_example(s).is_err());
        assert_eq!(std::fs::read(&src)?, before);
        Ok(())
    }
}

#[cfg(test)]
mod example_tests {
    use super::*;
    use crate::{
        klimahaus::static137::{OBJECT, review::Target},
        store::fingerprint,
    };

    #[test]
    fn climate_examples_reject_modified_geometry_and_stale_years() -> Result<()> {
        let mut input = components()?;
        input.project.cases[0].usage.occupancy = 7.;
        assert!(HouseExample::Nature.from_study(input).is_err());
        let mut input = components()?;
        let p = &mut input.project;
        let mut hour = p.weather.hours[0];
        let first = Utc.with_ymd_and_hms(2024, 1, 1, 1, 0, 0).single().unwrap();
        p.weather.hours = (0..8784)
            .map(|i| {
                hour.time = first + chrono::Duration::hours(i);
                hour
            })
            .collect();
        p.weather_site = p.weather_key();
        assert_eq!(HouseExample::weather_year(p), Some(2024));
        p.weather_site.clear();
        assert!(HouseExample::weather_year(p).is_none());
        p.weather_site = p.weather_key();
        p.site.city = "Merano".to_owned();
        p.weather_site = p.weather_key();
        assert!(HouseExample::weather_year(p).is_none());
        p.site.city = "Bolzano".to_owned();
        p.weather_site = p.weather_key();
        p.weather.hours[45].time += chrono::Duration::hours(1);
        assert!(HouseExample::weather_year(p).is_none());
        assert!(HouseExample::Nature.from_study(input).is_err());
        Ok(())
    }

    #[test]
    fn raft_example_changes_only_the_assumed_junctions_and_ground() -> Result<()> {
        let baseline = HouseExample::CasaClimaR.detached(None)?;
        let detailed = HouseExample::CasaClimaRA11.detached(None)?;
        assert!(
            HouseExample::CasaClimaRA11
                .from_study(baseline.clone())
                .is_err()
        );
        assert_ne!(baseline.project.name, detailed.project.name);
        for (c, trial) in baseline.project.cases.iter().zip(&detailed.project.cases) {
            assert_eq!(c.name, trial.name);
            let mut original = c.kh_static.clone().unwrap();
            let mut cfg = trial.kh_static.clone().unwrap();
            let j = std::mem::take(&mut cfg.audit.joints);
            assert!(j.conservative && j.rafts["BP01@1"].assumed && j.installation.len() == 7);
            assert!(j.places.is_empty() && j.types.is_empty() && j.terminals.is_empty());
            assert_eq!(cfg.types.remove("BP01@1"), Some(11));
            let addr = format!("{}!E13", super::super::GENERAL);
            assert!(
                matches!(cfg.fields.remove(&addr),Some(super::super::Input::Text(v)) if v==format!("KIONOV Hof R A11 {}", c.name))
            );
            original.fields.remove(&addr);
            let before = cfg.fields.len();
            cfg.fields.retain(|address, _| {
                !address.starts_with(&format!("{}!", super::super::ground::SHEET))
            });
            assert_eq!(before - cfg.fields.len(), if c.name == "B" { 7 } else { 4 });
            assert!(cfg.notes.contains("ψ = 1") && cfg.notes.contains("40 m"));
            cfg.notes.clone_from(&original.notes);
            assert_eq!(serde_json::to_value(cfg)?, serde_json::to_value(original)?);
            assert_eq!(
                crate::store::fingerprint(&c.model),
                crate::store::fingerprint(&trial.model)
            );
        }
        Ok(())
    }

    #[test]
    fn climate_examples_are_detached_and_reproducible() -> Result<()> {
        for (demo, j8, target) in [
            (HouseExample::Nature, 1., Target::Nature),
            (HouseExample::CasaClimaR, 3., Target::Renovation),
            (HouseExample::CasaClimaRA11, 3., Target::Renovation),
        ] {
            let s = demo.clone().detached(None)?;
            let other = demo.from_study(components()?)?;
            // The run ID and measured computation time describe an execution,
            // not the model or any of its numerical outputs.
            let results = |mut study: Study| {
                for record in &mut study.records {
                    record.id.clear();
                    record.elapsed_ms = 0;
                }
                fingerprint(&study)
            };
            assert_eq!(results(s.clone()), results(other));
            assert_eq!(
                (s.selected, s.records.len(), s.project.weather.hours.len()),
                (1, 10, 24)
            );
            assert!(s.link.is_none() && s.joint_runs.is_empty() && s.dossiers.is_empty());
            for (i, c) in s.project.cases.iter().enumerate() {
                assert_eq!(c.usage.occupancy * 9., 4.);
                let cfg = c.kh_static.as_ref().unwrap();
                assert!(cfg.example && cfg.reference.is_none() && cfg.audit.evidence.is_empty());
                assert_eq!(cfg.audit.target, target);
                assert_eq!(cfg.fields[&format!("{OBJECT}!J8")].number(), Some(j8));
                assert!(
                    matches!(cfg.fields[&format!("{OBJECT}!J6")],super::super::Input::Flag(a) if a==(i==0))
                );
                assert!(c.model.cad_source.is_some());
                assert_eq!(cfg.solar.arrays.len(), 2);
            }
            assert!(
                s.records
                    .iter()
                    .all(|q| q.stamp == q.result.method().stamp(&s.project, q.case, q.zone))
            );
            assert!(HouseExample::Nature.from_study(s).is_err());
        }
        let wrong = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Beispiel/Bauteile.kionovbp");
        assert!(HouseExample::Ventilation(wrong).detached(None).is_err());
        Ok(())
    }
}
