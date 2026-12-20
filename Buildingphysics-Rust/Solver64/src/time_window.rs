//! Choose an interval without clipping the neighbouring samples used
//! for air temperature and humidity. Input rows carry the end time.
//! With a warm-up, start exactly that many hours before 'from'.
//! Physical state survives the cut. Only accounting is restarted.
use crate::{
    project::{Boundary, Climate, Kind, Project, WeatherMode},
    weather::{self, Weather},
};
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Duration, NaiveDateTime, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::{io::Write, ops::Range, path::Path};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Interval {
    pub from: String,
    pub until: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub warmup_hours: usize,
}
fn is_zero(x: &usize) -> bool {
    *x == 0
}

fn parse(s: &str) -> Result<DateTime<Utc>> {
    let s = s.trim();
    let raw = s.strip_suffix('Z').unwrap_or(s);
    ensure!(
        raw.is_ascii() && matches!(raw.len(), 16 | 19) && matches!(raw.as_bytes()[10], b'T' | b' '),
        "Datum und volle UTC-Stunde angeben, z. B. 2024-09-10 00:00"
    );
    let fmt = if raw.len() == 16 {
        "%Y-%m-%d %H:%M"
    } else {
        "%Y-%m-%d %H:%M:%S"
    };
    let v = NaiveDateTime::parse_from_str(&raw.replace('T', " "), fmt)
        .context("Ungültiges UTC-Datum oder ungültige Uhrzeit")?
        .and_utc();
    ensure!(
        v.minute() == 0 && v.second() == 0,
        "Zeitfenster muss an vollen Stunden beginnen und enden"
    );
    Ok(v)
}
pub(crate) fn label(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d %H:%M").to_string()
}

impl Interval {
    pub fn new(from: DateTime<Utc>, until: DateTime<Utc>) -> Self {
        Self {
            from: label(from),
            until: label(until),
            warmup_hours: 0,
        }
    }
    pub fn with_warmup(mut self, hours: usize) -> Self {
        self.warmup_hours = hours;
        self
    }
    pub fn including_warmup(&self) -> Result<Interval> {
        let (a, b) = self.dates()?;
        let n = i64::try_from(self.warmup_hours).context("Vorlauf zu lang")?;
        let d = Duration::try_hours(n).context("Vorlauf zu lang")?;
        let start = a
            .checked_sub_signed(d)
            .context("Vorlauf außerhalb des Kalenders")?;
        Ok(Interval::new(start, b))
    }
    pub fn dates(&self) -> Result<(DateTime<Utc>, DateTime<Utc>)> {
        let from = parse(&self.from).context("Beginn")?;
        let until = parse(&self.until).context("Ende")?;
        ensure!(until > from, "Das Ende muss nach dem Beginn liegen");
        Ok((from, until))
    }
    pub fn span(&self, w: &Weather) -> Result<Range<usize>> {
        let (from, until) = self.dates()?;
        let start = w.hours.partition_point(|h| h.end <= from);
        let end = w.hours.partition_point(|h| h.end <= until);
        ensure!(
            end > start
                && (end - start) as i64 == (until - from).num_hours()
                && w.hours[start].end == from + Duration::hours(1)
                && w.hours[end - 1].end == until,
            "Wetterdatei deckt {} bis {} UTC nicht vollständig ab",
            label(from),
            label(until)
        );
        Ok(start..end)
    }
}
impl Climate {
    pub fn window(&self) -> Option<&Interval> {
        (self.mode == WeatherMode::Csv)
            .then_some(self.csv_range.as_ref())
            .flatten()
    }
    pub fn inputs(&self) -> Result<Option<Interval>> {
        self.window().map(Interval::including_warmup).transpose()
    }
    pub fn span(&self, w: &Weather) -> Result<Range<usize>> {
        ensure!(!w.hours.is_empty(), "Wetterreihe ist leer");
        if let Some(q) = self.window() {
            if q.warmup_hours > 0 {
                q.including_warmup()?
                    .span(w)
                    .context("Wetterdaten im Vorlauf fehlen")?;
            }
            q.span(w)
        } else {
            Ok(0..w.hours.len())
        }
    }
    pub fn limit_hours(&mut self, w: &mut Weather, n: usize) -> Result<()> {
        let span = self.span(w)?;
        ensure!(
            n > 0 && n <= span.len(),
            "Detailrechnung braucht 1 bis {} Stunden",
            span.len()
        );
        // Retain the adjacent hour at either end of a chosen CSV span.
        if self.mode == WeatherMode::Csv {
            if n < span.len() {
                self.csv_range = Some(
                    Interval::new(
                        w.hours[span.start].end - Duration::hours(1),
                        w.hours[span.start + n - 1].end,
                    )
                    .with_warmup(self.window().map_or(0, |q| q.warmup_hours)),
                );
            }
        } else {
            w.hours.truncate(n);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Peak {
    pub start_utc: DateTime<Utc>,
    pub hours: usize,
    pub rain_mm: f64,
    pub event: Interval,
}
#[derive(Debug, Serialize)]
pub struct Overview {
    pub full: Interval,
    pub hours: usize,
    pub horizontal: Option<Peak>,
    pub facade: Option<Peak>,
    pub facade_label: String,
    pub direct_hours: usize,
}

/// Earliest maximum rolling 12-hour total. Show four UTC days with
/// the day before the peak's start, shifting only at file boundaries.
fn peak(w: &Weather, mm: impl Fn(&weather::Hour) -> f64) -> Option<Peak> {
    let n = w.hours.len();
    let duration = n.min(12);
    if duration == 0 {
        return None;
    }
    let rain = w.hours.iter().map(mm).collect::<Vec<_>>();
    let mut best = 0.;
    let mut at = 0;
    for (i, s) in rain.windows(duration).enumerate() {
        let a = s.iter().sum::<f64>();
        if a > best {
            best = a;
            at = i;
        }
    }
    if best == 0. {
        return None;
    }
    let begin = w.hours[0].end - Duration::hours(1);
    let stamp = w.hours[at].end - Duration::hours(1);
    let requested = stamp - Duration::hours(24 + stamp.hour() as i64);
    let first = (requested - begin)
        .num_hours()
        .clamp(0, n.saturating_sub(96) as i64) as usize;
    let last = n.min(first + 96);
    Some(Peak {
        start_utc: stamp,
        hours: duration,
        rain_mm: best,
        event: Interval::new(
            w.hours[first].end - Duration::hours(1),
            w.hours[last - 1].end,
        ),
    })
}
pub fn overview(p: &Project) -> Result<Overview> {
    ensure!(
        p.climate.mode == WeatherMode::Csv,
        "Zeitfenster erfordern eine Wetter-CSV"
    );
    let w = Weather::load(&p.climate, &|_, _| Ok(()))?;
    let hours = w.hours.len();
    let full = Interval::new(w.hours[0].end - Duration::hours(1), w.hours[hours - 1].end);
    let horizontal = peak(&w, |h| h.rain_mm);
    let direct_hours = w.hours.iter().filter(|h| h.wdr_mm.is_some()).count();
    let outdoor = |b: &&Boundary| b.kind == Kind::Outdoor && b.weather && b.profile_csv.is_empty();
    let (facade, facade_label) = if direct_hours == hours {
        (
            peak(&w, |h| h.wdr_mm.unwrap()),
            "Schlagregen aus der Spalte wdr_mm".to_string(),
        )
    } else if let Some((i, b)) = p.boundaries.iter().enumerate().find(|(_, b)| outdoor(b)) {
        let q = peak(&w, |h| {
            h.wdr_mm.unwrap_or_else(|| {
                weather::facade_rain(b, h.wind_ms, h.wind_from_deg, h.rain_mm, 3600.)
            })
        });
        let extra = if b.rain_panel.is_some() {
            " am Referenzpunkt"
        } else {
            ""
        };
        (
            q,
            format!(
                "Schlagregen{} für {} · {:.1}°",
                extra,
                crate::project::FACE_LABELS[i],
                b.azimuth
            ),
        )
    } else {
        (None, String::new())
    };
    Ok(Overview {
        full,
        hours,
        horizontal,
        facade,
        facade_label,
        direct_hours,
    })
}

pub fn save_new(
    source: &Path,
    start: &str,
    stop: &str,
    target: &Path,
    warmup_hours: usize,
) -> Result<()> {
    let mut p = Project::read(source)?;
    ensure!(
        p.climate.mode == WeatherMode::Csv,
        "Das Projekt braucht eine Wetter-CSV"
    );
    let window = Interval {
        from: start.into(),
        until: stop.into(),
        warmup_hours,
    };
    let (from, until) = window.dates()?;
    p.climate.csv_range = Some(Interval::new(from, until).with_warmup(warmup_hours));
    let weather = Weather::load(&p.climate, &|_, _| Ok(()))?;
    crate::solver::input_audit(&p, &weather)?;
    let data = serde_json::to_vec_pretty(&p)?;
    let mut out = std::fs::File::create_new(target)
        .context("Neuen Projektnamen wählen. Bestehende Dateien werden geschützt.")?;
    out.write_all(&data)?;
    out.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{project::AirTiming, solver};
    use std::{fmt::Write as _, fs};
    const HEAD: &str = "time_utc,temperature_c,rh_pct,rain_mm,wind_ms,wind_from_deg,wdr_mm\n";
    fn rows(r: Range<i64>, shift: f64) -> String {
        let mut s = HEAD.to_string();
        let t = parse("2024-02-28 00:00").unwrap();
        for n in r {
            let time = (t + Duration::hours(n)).to_rfc3339();
            writeln!(
                &mut s,
                "{time},{},{},{},4,180,{}",
                4. + 0.1 * n as f64 + shift,
                60 + n % 10,
                if n == 60 { 10. } else { 0. },
                if n == 47 || n == 54 { 0.25 } else { 0. }
            )
            .unwrap();
        }
        s
    }
    fn project() -> Result<Project> {
        let mut p = Project::demo()?;
        p.climate.mode = WeatherMode::Csv;
        p.climate.csv_text = Some(rows(1..151, 0.));
        p.layers.clear();
        p.cells = vec![Some(0)];
        p.is_3d = false;
        p.axes = [vec![0., 0.04], vec![0., 1.], vec![0., 1.]];
        p.boundaries = std::array::from_fn(|_| Boundary::new(Kind::Sealed));
        p.boundaries[0] = Boundary::new(Kind::Outdoor);
        p.boundaries[1] = Boundary::new(Kind::Indoor);
        p.climate.air_timing = AirTiming::LimitedMean;
        p.step_minutes = 10.;
        p.output_hours = 3;
        p.component_balance = true;
        Ok(p)
    }
    fn interval(a: i64, b: i64) -> Interval {
        let t = parse("2024-02-28T00:00:00Z").unwrap();
        Interval::new(t + Duration::hours(a), t + Duration::hours(b))
    }
    #[test]
    fn warmup_replays_reference_and_carries_film_and_rain_tail() -> Result<()> {
        use crate::project::{FluxProbe, Probe, RainTime};
        for method in 0..3 {
            let mut p = project()?;
            p.component_balance = true;
            p.physics.faces = true;
            p.physics.thermal = true;
            p.physics.kelvin = true;
            p.boundaries[0].film_capacity = 0.1;
            p.boundaries[0].retained = 1.;
            p.boundaries[0].weather = true;
            p.materials[0].liquid = vec![[0., -50.], [1000., -50.]];
            p.materials[0].vapor = Some(vec![[0., -50.], [1000., -50.]]);
            p.materials[0].adsorption.clear();
            p.rain_time = Some(RainTime {
                minutes: 5.,
                threshold_mm: 0.01,
                after_hours: 2,
            });
            p.probes = vec![Probe {
                name: "Mitte".into(),
                xyz: [0.02, 0.5, 0.5],
                size: [0.01; 3],
                material: Some(0),
                cylinder_axis: None,
            }];
            p.flux_probes = vec![FluxProbe {
                name: "Außen".into(),
                axis: 0,
                under_coating: false,
                lo: [0.; 3],
                hi: [0., 1., 1.],
            }];
            p.sdirk2 = method == 1;
            if method == 2 {
                p.time_control = Some(Default::default());
            }
            let run = |p: Project| {
                let w = Weather::load(&p.climate, &|_, _| Ok(()))?;
                solver::run(p, w, &|_, _| Ok(()))
            };
            p.climate.csv_range = Some(interval(16, 60));
            let full = run(p.clone())?;
            p.climate.csv_range = Some(interval(47, 60).with_warmup(31));
            let part = run(p.clone())?;
            let a = part.warmup.as_ref().unwrap();
            let start = &full.readings[31];
            assert_eq!(a.hours, 31);
            assert_eq!(a.until, start.end);
            assert_eq!(a.final_water_kg, start.water_kg);
            assert_eq!(a.final_film_kg, start.film_kg);
            assert_eq!(a.final_film_j, start.film_energy_j);
            assert!(start.film_kg > 0.08 && a.balance.rain_incident > 0.24);
            assert!(a.mass_error_kg.abs() < 1e-6 && a.film_error_kg.abs() < 1e-8);
            assert!(
                a.max_24h_mass_error_kg.unwrap() < 1e-6 && a.max_24h_energy_error_j.unwrap() < 1.
            );
            assert_eq!(part.weather_hours, 13);
            assert_eq!(a.accepted_steps + part.accepted_steps, full.accepted_steps);
            assert_eq!(a.iterations.rain_limited_hours, 1);
            assert_eq!(part.iterations.rain_limited_hours, 5);
            assert_eq!(part.readings[0].incident_kg, 0.);
            assert_eq!(
                part.readings[0]
                    .components
                    .as_ref()
                    .unwrap()
                    .cumulative
                    .outside
                    .incident_kg,
                0.
            );
            for (s, r) in part.readings.iter().zip(&full.readings[31..]) {
                assert_eq!(s.values, r.values);
                assert_eq!(s.face_states, r.face_states);
                assert_eq!(s.water_kg, r.water_kg);
                assert_eq!(s.enthalpy_j, r.enthalpy_j);
                assert_eq!(s.film_kg, r.film_kg);
                assert_eq!(s.film_energy_j, r.film_energy_j);
                assert!((s.incident_kg + start.incident_kg - r.incident_kg).abs() < 1e-10);
                for k in 0..2 {
                    assert!(
                        (s.flux_integrals[0][k] + start.flux_integrals[0][k]
                            - r.flux_integrals[0][k])
                            .abs()
                            < 1e-6
                    );
                }
                let storage = &s.components.as_ref().unwrap().stored;
                assert!((storage.film_j - s.film_energy_j).abs() < 1e-6);
                assert!(
                    (s.water_kg - start.water_kg + s.film_kg - start.film_kg + s.runoff_kg
                        - s.incident_kg
                        - s.vapor_net_kg)
                        .abs()
                        < 1e-6
                );
            }
            assert!(part.heat_balance_j.abs() < 1.);
            part.check_observations()?;
            let mut w = Weather::load(&p.climate, &|_, _| Ok(()))?;
            p.climate.limit_hours(&mut w, 5)?;
            assert_eq!(p.climate.csv_range, Some(interval(47, 52).with_warmup(31)));
            let cut = run(p.clone())?;
            assert_eq!(
                serde_json::to_value(cut.readings)?,
                serde_json::to_value(&part.readings[..6])?
            );
        }
        Ok(())
    }
    #[test]
    fn warmup_needs_real_prior_hours_in_both_climates() -> Result<()> {
        let mut p = project()?;
        let w = Weather::load(&p.climate, &|_, _| Ok(()))?;
        p.climate.csv_range = Some(interval(18, 30).with_warmup(19));
        assert!(p.climate.span(&w).is_err());
        assert!(
            interval(1, 2)
                .with_warmup(usize::MAX)
                .including_warmup()
                .is_err()
        );
        p.climate.csv_range = Some(interval(18, 30).with_warmup(12));
        let f = std::env::temp_dir().join(format!("hygro-{}-warmup.csv", std::process::id()));
        p.boundaries[1].profile_csv = f.to_string_lossy().to_string();
        fs::write(&f, rows(8..40, 10.))?;
        assert!(solver::input_audit(&p, &w).is_err());
        assert!(solver::run(p.clone(), w.clone(), &|_, _| Ok(())).is_err());
        fs::write(&f, rows(7..40, 10.))?;
        assert_eq!(solver::input_audit(&p, &w)?["weather"]["warmup_hours"], 12);
        let r = solver::run(p, w, &|_, _| Ok(()))?;
        assert_eq!(r.warmup.unwrap().max_24h_mass_error_kg, None);
        fs::remove_file(f)?;
        Ok(())
    }
    #[test]
    fn exact_boundaries_and_maxima() -> Result<()> {
        for s in [
            "2024-02-28 01:30",
            "2024-02-28 00:00:01",
            "2024-02-28T00:00+01:00",
            "2023-02-29 01:00",
            "2024-04-31 16:00",
            "",
            "ungültige Zeit!!",
        ] {
            assert!(parse(s).is_err(), "{s}");
        }
        let p = project()?;
        let w = Weather::load(&p.climate, &|_, _| Ok(()))?;
        let r = overview(&p)?;
        assert_eq!(r.full.span(&w)?, 0..150);
        assert_eq!(r.direct_hours, 150);
        let horizontal = r.horizontal.unwrap();
        assert_eq!(horizontal.rain_mm, 10.);
        assert_eq!(horizontal.event, interval(24, 120));
        let facade = r.facade.unwrap();
        assert_eq!(facade.rain_mm, 0.5);
        assert_eq!(facade.start_utc, parse("2024-02-29 18:00")?);
        assert_eq!(facade.event, interval(0, 96));
        assert_eq!(interval(24, 48).span(&w)?, 24..48);
        assert_eq!(interval(149, 150).span(&w)?, 149..150);
        for (a, b) in [(-1, 15), (15, 151), (0, 0), (6, 3), (151, 154)] {
            assert!(interval(a, b).span(&w).is_err());
        }
        Ok(())
    }
    #[test]
    fn aligned_profile_preserves_neighbouring_samples() -> Result<()> {
        let mut p = project()?;
        p.climate.csv_range = Some(interval(45, 50));
        p.boundaries[1].profile_timing = AirTiming::End;
        let path =
            std::env::temp_dir().join(format!("hygro-{}-clock-range.csv", std::process::id()));
        p.boundaries[1].profile_csv = path.to_string_lossy().to_string();
        let run = |p: Project| {
            let w = Weather::load(&p.climate, &|_, _| Ok(()))?;
            solver::run(p, w, &|_, _| Ok(()))
        };
        fs::write(&path, rows(1..151, 12.))?;
        let reference = run(p.clone())?;
        assert_eq!(reference.weather_hours, 5);
        assert_eq!(reference.frames.len(), 3);
        assert_eq!(reference.readings.len(), 6);
        assert_eq!(reference.readings[0].end, parse("2024-02-29 21:00")?);
        assert_eq!(reference.readings[5].end, parse("2024-03-01 02:00")?);
        assert!((reference.readings[5].incident_kg - 0.25).abs() < 1e-12);
        assert!(reference.water_balance_kg.abs() < 1e-7 && reference.heat_balance_j.abs() < 1.);
        fs::write(&path, rows(45..51, 12.))?;
        let same = run(p.clone())?;
        let mut other = p.clone();
        other.climate.csv_text = Some(rows(45..52, 0.));
        let cropped = run(other.clone())?;
        for out in [&same, &cropped] {
            assert_eq!(
                serde_json::to_value(&reference.readings)?,
                serde_json::to_value(&out.readings)?
            );
        }
        // A shorter CLI run must not change the last hour's MC slope.
        let mut w = Weather::load(&p.climate, &|_, _| Ok(()))?;
        assert!(p.climate.limit_hours(&mut w, 6).is_err());
        p.climate.limit_hours(&mut w, 4)?;
        let short = solver::run(p.clone(), w, &|_, _| Ok(()))?;
        assert_eq!(
            serde_json::to_value(&reference.readings[..5])?,
            serde_json::to_value(&short.readings)?
        );
        fs::write(&path, rows(47..51, 12.))?;
        assert!(run(p.clone()).is_err());
        fs::write(&path, rows(45..49, 12.))?;
        assert!(run(p).is_err());
        fs::write(&path, rows(46..51, 12.))?;
        other.climate.csv_text = Some(rows(46..51, 0.));
        let clipped = run(other)?;
        assert!((clipped.readings[1].enthalpy_j - reference.readings[1].enthalpy_j).abs() > 1.);
        fs::remove_file(path)?;
        Ok(())
    }
    #[test]
    fn time_window_copy_protects_sources_and_rejects_missing_coverage() -> Result<()> {
        let folder = std::env::temp_dir().join(format!("hygro-window-{}", std::process::id()));
        fs::create_dir_all(folder.join("config"))?;
        let source = folder.join("config/project.json");
        let out = folder.join("trial.json");
        let input = folder.join("klima.csv");
        let mut p = project()?;
        p.climate.csv_text = None;
        p.climate.csv = "../klima.csv".into();
        fs::write(&input, rows(1..151, 0.))?;
        p.save(&source)?;
        let hash = fs::read(&source)?;
        let window = interval(20, 23);
        assert!(save_new(&source, &window.from, &window.until, &source, 0).is_err());
        assert_eq!(fs::read(&source)?, hash);
        assert!(save_new(&source, &window.from, &interval(0, 160).until, &out, 0).is_err());
        assert!(!out.exists());
        save_new(&source, &window.from, &window.until, &out, 0)?;
        let p = Project::read(&out)?;
        assert_eq!(p.climate.csv_range, Some(window.clone()));
        let w = Weather::load(&p.climate, &|_, _| Ok(()))?;
        assert_eq!(p.climate.span(&w)?, 20..23);
        assert!(Path::new(&p.climate.csv).is_absolute());
        for f in [source, out, input] {
            fs::remove_file(f)?
        }
        fs::remove_dir(folder.join("config"))?;
        fs::remove_dir(folder)?;
        Ok(())
    }
}
