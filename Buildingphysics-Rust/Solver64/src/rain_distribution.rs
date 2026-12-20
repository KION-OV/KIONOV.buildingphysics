//! Optional within-hour distribution of an already defined facade load.
//! Fractions are additive over disjoint half-open segments [from_s,to_s).
//! The solver visits the union of the change points of *all* active faces.
//! Even rejected trial steps can never cross an intensity discontinuity.
use super::*;
use anyhow::Context;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Deserialize)]
struct Row {
    hour_end_utc: String,
    from_s: u16,
    to_s: u16,
    fraction: f64,
}
#[derive(Clone, Copy, Debug)]
struct Slice {
    until: u16,
    relative_rate: f64,
}
type Pattern = BTreeMap<i64, Vec<Slice>>;
fn parse(reader: impl std::io::Read) -> Result<Pattern> {
    let mut result = Pattern::new();
    let mut csv = csv::Reader::from_reader(reader);
    let mut total = 0.;
    let mut previous = None;
    for (i, row) in csv.deserialize::<Row>().enumerate() {
        let n = i + 2;
        let v = row.with_context(|| format!("Regenverteilung · Zeile {n}"))?;
        ensure!(
            v.hour_end_utc.ends_with('Z') || v.hour_end_utc.ends_with("+00:00"),
            "Stundenende in UTC · Zeile {n}"
        );
        let date = v
            .hour_end_utc
            .parse::<DateTime<Utc>>()
            .context("Stundenende, z. B. 2024-09-10T22:00:00Z")?;
        ensure!(
            date.timestamp_subsec_nanos() == 0 && date.timestamp().rem_euclid(3600) == 0,
            "Regenverteilung · keine volle Stunde in Zeile {n}"
        );
        let hour = date.timestamp();
        ensure!(
            previous.is_none_or(|t| t <= hour),
            "Zeitfolge der Regenverteilung in Zeile {n}"
        );
        if previous != Some(hour) {
            if let Some(t) = previous {
                ensure!(
                    result[&t].last().unwrap().until == 3600,
                    "Regenverteilung vor Zeile {n} unvollständig"
                );
            }
            previous = Some(hour);
            total = 0.;
        }
        let a = result.entry(hour).or_default();
        let start = a.last().map_or(0, |x| x.until);
        ensure!(
            v.from_s == start && v.to_s > v.from_s && v.to_s <= 3600,
            "Intervalle müssen ohne Lücken oder Überschneidungen von 0 bis 3600 s reichen · Zeile {n}"
        );
        ensure!(
            (0. ..=1.).contains(&v.fraction),
            "Ungültiger Regenanteil · Zeile {n}"
        );
        total += v.fraction;
        a.push(Slice {
            until: v.to_s,
            relative_rate: 3600. * v.fraction / f64::from(v.to_s - v.from_s),
        });
        if v.to_s == 3600 {
            ensure!(
                (total - 1.).abs() <= 1e-8,
                "Summe der Anteile weicht in Stunde {date} von 1 ab"
            );
            // Normalize only permitted CSV rounding, not missing intervals.
            for x in a.iter_mut() {
                x.relative_rate /= total;
            }
        }
    }
    ensure!(
        result
            .last_key_value()
            .is_some_and(|(_, a)| a.last().unwrap().until == 3600),
        "Leere oder unvollständige Regenverteilung"
    );
    Ok(result)
}
pub(super) struct Distribution {
    assignment: Vec<(usize, Arc<Pattern>)>,
    cuts: BTreeMap<i64, Vec<u16>>,
}
impl Distribution {
    pub(super) fn open(d: &Domain) -> Result<Self> {
        let mut files = BTreeMap::<String, Arc<Pattern>>::new();
        let mut assignment = vec![];
        let used = d.faces.iter().map(|f| f.bc).collect::<BTreeSet<_>>();
        let mut cuts = BTreeMap::<i64, Vec<u16>>::new();
        for j in used {
            let path = &d.conditions[j].rain_distribution_csv;
            if path.is_empty() {
                continue;
            }
            if !files.contains_key(path) {
                let input =
                    std::fs::File::open(path).with_context(|| format!("Regenverteilung {path}"))?;
                let series = parse(input).with_context(|| format!("Regenverteilung {path}"))?;
                for (&h, seq) in &series {
                    let edges = cuts.entry(h).or_insert_with(|| vec![0, 3600]);
                    edges.extend(seq.windows(2).filter_map(|s| {
                        (s[0].relative_rate != s[1].relative_rate).then_some(s[0].until)
                    }));
                }
                files.insert(path.clone(), Arc::new(series));
            }
            assignment.push((j, Arc::clone(&files[path])));
        }
        for edges in cuts.values_mut() {
            edges.sort_unstable();
            edges.dedup();
        }
        Ok(Self { assignment, cuts })
    }
    pub(super) fn cuts(&self, d: &Domain, end: DateTime<Utc>) -> &[u16] {
        if let Some(cuts) = self.cuts.get(&end.timestamp()) {
            let mut s = d.iterations.get();
            s.rain_profiled_hours += 1;
            s.rain_breakpoints += (cuts.len() - 2) as u64;
            d.iterations.set(s);
            cuts
        } else {
            &[0, 3600]
        }
    }
    pub(super) fn apply(&self, end: DateTime<Utc>, from: u16, loads: &mut [Load]) {
        for (i, p) in &self.assignment {
            if let Some(seq) = p.get(&end.timestamp()) {
                let r = seq[seq.partition_point(|s| s.until <= from)].relative_rate;
                loads[*i].incident *= r;
                loads[*i].available *= r;
            }
        }
    }
}

impl Domain {
    pub(super) fn integrate_hour(
        &mut self,
        project: &Project,
        profiles: &observations::Profiles,
        weather: &Weather,
        i: usize,
        count: usize,
        state: &mut Vec<f64>,
        budget: &mut Balance,
        time_hint: &mut f64,
        overshoot: &mut f64,
    ) -> Result<usize> {
        let hour = weather.hours[i].end;
        let mut steps = 0;
        // The trigger uses the full-hour incident load and is unchanged
        // by any redistribution of its mass in time.
        for segment in profiles.distribution().cuts(self, hour).windows(2) {
            let from = segment[0];
            let length = usize::from(segment[1] - from);
            let duration = length as f64;
            let before = steps;
            let substeps = self.segment_steps(hour, from, segment[1], count)?;
            let dt = duration / substeps as f64;
            let local = |d: &Domain, position: f64| {
                // Keep the old exact fraction formula for unsplit hours.
                let f = if length == 3600 {
                    position
                } else {
                    (f64::from(from) + position * duration) / 3600.
                };
                let mut loads = profiles.at(d, weather, i, f);
                profiles.distribution().apply(hour, from, &mut loads);
                std::borrow::Cow::Owned(loads)
            };
            if let Some(q) = project.time_control
                && project.moving_front.is_none()
            {
                steps += self.pairs(
                    state,
                    budget,
                    time_control::Window {
                        duration,
                        maximum: dt,
                        next: time_hint,
                        limits: Some(q),
                    },
                    |s| local(self, s / duration),
                )?;
                *overshoot = overshoot.max(
                    self.iterations
                        .get()
                        .controller
                        .unwrap()
                        .max_curve_overshoot_kg_m3,
                );
            } else {
                for step in 0..substeps {
                    if self.movement.is_some() {
                        let loads = local(self, (step as f64 + 0.5) / substeps as f64);
                        self.adapt_front(project, state, &loads, step == 0)?;
                    }
                    let at = |s: f64| local(self, (step as f64 + s / dt) / substeps as f64);
                    steps += if let Some(q) = project.time_control {
                        let n = self.pairs(
                            state,
                            budget,
                            time_control::Window {
                                duration: dt,
                                maximum: dt,
                                next: time_hint,
                                limits: Some(q),
                            },
                            at,
                        )?;
                        *overshoot = overshoot.max(
                            self.iterations
                                .get()
                                .controller
                                .unwrap()
                                .max_curve_overshoot_kg_m3,
                        );
                        n
                    } else if project.sdirk2 {
                        self.sdirk_at(state, dt, budget, at)?
                    } else if self.kinetics.is_empty() {
                        self.advance_at(state, dt, budget, at)?
                    } else {
                        let mut next = dt;
                        self.pairs(
                            state,
                            budget,
                            time_control::Window {
                                duration: dt,
                                maximum: dt,
                                next: &mut next,
                                limits: None,
                            },
                            at,
                        )?
                    };
                    *overshoot = overshoot.max(self.bounds(state));
                }
            }
            self.segment_observed(hour, from, segment[1], substeps, steps - before);
        }
        Ok(steps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const HEADER: &str = "hour_end_utc,from_s,to_s,fraction\n";
    fn make(rows: &str) -> String {
        let mut s = String::from(HEADER);
        for row in rows.lines() {
            s.push_str("2018-01-01T01:00:00Z,");
            s.push_str(row);
            s.push('\n');
        }
        s
    }
    #[test]
    fn bounded_intervals_and_normalization() -> Result<()> {
        for bad in [
            "",
            "0,100,1",
            "2,3600,1",
            "0,3601,1",
            "0,0,1",
            "0,3600,-1",
            "0,3600,NaN",
            "0,3600,0.8",
            "0,60,0.4\n59,3600,0.6",
            "0,60,0.4\n61,3600,0.6",
            "0,3600,1\n0,3600,1",
        ] {
            assert!(parse(make(bad).as_bytes()).is_err(), "{}", bad);
        }
        let y = make("0,13,0.1\n13,127,0.899999999\n127,3600,0");
        assert!(parse(y.replace("01:00:00Z", "01:15:00Z").as_bytes()).is_err());
        assert!(parse(y.replace("01:00:00Z", "02:00:00+01:00").as_bytes()).is_err());
        let p = parse(y.as_bytes())?;
        let v = p.values().next().unwrap();
        assert!((v[0].relative_rate * 13. + v[1].relative_rate * 114. - 3600.).abs() < 1e-10);
        Ok(())
    }
    #[test]
    fn union_across_two_faces_splits_before_integration() -> Result<()> {
        let (mut p, mut w) = crate::solver::rain_clock::tests::specimen()?;
        w.hours.truncate(2);
        w.hours[0].wdr_mm = Some(0.1);
        p.rain_time = None;
        p.step_minutes = 60.;
        p.boundaries[0].retained = 0.1;
        p.boundaries[0].film_capacity = 0.01;
        p.boundaries[1] = p.boundaries[0].clone();
        let mut paths = vec![];
        for (i, s) in ["0,600,1\n600,3600,0", "0,3300,0\n3300,3600,1"]
            .iter()
            .enumerate()
        {
            let path =
                std::env::temp_dir().join(format!("hygro-rain-{}-{i}.csv", std::process::id()));
            std::fs::write(&path, make(s))?;
            p.boundaries[i].rain_distribution_csv = path.to_string_lossy().to_string();
            paths.push(path)
        }
        let d = Domain::new(&p, false)?;
        let a = observations::Profiles::open(&d, &w)?;
        assert_eq!(
            a.distribution().cuts(&d, w.hours[0].end),
            &[0, 600, 3300, 3600]
        );
        assert_eq!(a.distribution().cuts(&d, w.hours[1].end), &[0, 3600]);
        for (t, left, right) in [(0, 6., 0.), (600, 0., 0.), (3300, 0., 12.)] {
            let mut l = a.at(&d, &w, 0, 0.5);
            a.distribution().apply(w.hours[0].end, t, &mut l);
            for (f, want) in l.iter().zip([left, right]) {
                assert!((f.incident * 3600. - 0.1 * want).abs() < 2e-15);
                assert!((f.available * 3600. - 0.01 * want).abs() < 2e-15);
            }
        }
        for auto in [false, true] {
            p.time_control = auto.then(Default::default);
            let r = run(p.clone(), w.clone(), &|_, _| Ok(()))?;
            assert_eq!(r.iterations.rain_profiled_hours, 1);
            assert_eq!(r.iterations.rain_breakpoints, 2);
            assert!(r.accepted_steps >= 4);
            assert!((r.boundary_totals.rain_incident - 0.4).abs() < 2e-12);
            assert!(r.water_balance_kg.abs() < 1e-7 && r.heat_balance_j.abs() < 0.5);
        }
        p.boundaries[0].kind = Kind::Indoor;
        assert!(p.validate().is_err());
        for path in paths {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }
}
