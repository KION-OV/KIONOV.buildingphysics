//! Reconstruct the sampling operator from the archived geometry. The audit
//! is independent of the run and its weather files. It checks consistency,
//! not the truth of material parameters, climate, or measurements.
use super::*;
use crate::tree::{Leaf, Mesh};
use anyhow::Context;
use std::path::Path;

#[derive(Default, Serialize, Debug)]
pub(crate) struct Errors {
    /// Storage in active volumes, excluding the separate surface film.
    pub storage_kg: f64,
    pub root_t_rh_w_bound: [f64; 4],
    pub probe_t_rh_w: [f64; 3],
    pub water_balance_identity_kg: f64,
}
fn check_field(q: Field) -> Result<()> {
    ensure!(
        q.t.is_finite()
            && q.t > -273.15
            && (-1e-8..=100.0000001).contains(&q.rh)
            && q.water.is_finite()
            && q.water >= -1e-7
            && q.bound.is_finite()
            && q.bound >= -1e-7
            && q.bound <= q.water + 1e-6,
        "Ergebnis enthält einen physikalisch unzulässigen Feldwert."
    );
    Ok(())
}
fn channels(s: Field) -> [f64; 4] {
    [s.t, s.rh, s.water, s.bound]
}

fn discrepancy(a: f64, b: f64, error: &mut f64, abs: f64, hint: &str) -> Result<()> {
    let v = (a - b).abs();
    *error = error.max(v);
    ensure!(
        v.is_finite() && v <= abs + 2e-11 * a.abs().max(b.abs()),
        "{hint} weicht um {v:.6e} ab."
    );
    Ok(())
}

impl Outcome {
    /// Both consumers must validate the geometry before indexing into it.
    fn parse_saved(path: &Path) -> Result<Self> {
        let mut o: Self =
            serde_json::from_reader(std::io::BufReader::new(std::fs::File::open(path)?))?;
        o.project.resolve_profiles(path)?;
        Ok(o)
    }
    pub fn open_file(path: &Path) -> Result<Self> {
        let o = Self::parse_saved(path)?;
        o.audit_saved()?;
        Ok(o)
    }
    pub(crate) fn saved_report(path: &Path) -> Result<serde_json::Value> {
        let o = Self::parse_saved(path)?;
        let errors = o.audit_saved()?;
        let a = &o.frames[0];
        let b = &o.frames[o.frames.len() - 1];
        let count = |f: &Frame| {
            if f.local.is_empty() {
                f.fields.iter().flatten().count()
            } else {
                f.local.len()
            }
        };
        Ok(serde_json::json!({
          "consistent":true, "name":o.project.name, "dimension":if o.project.is_3d{3}else{2},
          "from":a.time,"until":b.time,"hours":o.weather_hours, "accepted_steps":o.accepted_steps,
          "warmup_hours":o.warmup.as_ref().map_or(0,|q|q.hours), "dynamic":o.movement.is_some(),
          "probes":o.project.probes.len(),"readings":o.readings.len(),"frames":o.frames.len(),
          "min_active":o.frames.iter().map(count).min(),"max_active":o.frames.iter().map(count).max(),
          "water_initial_kg":a.water_kg,"water_final_kg":b.water_kg,
          "signed_mass_defect_kg":o.water_balance_kg,"signed_heat_defect_j":o.heat_balance_j,
          "checked_frames":o.frames.len(),"maximum_discrepancies":errors
        }))
    }
    pub(crate) fn audit_saved(&self) -> Result<Errors> {
        let p = &self.project;
        p.validate()?;
        self.check_observations()?;
        ensure!(
            self.frames.len() >= 2
                && self.weather_hours > 0
                && self.accepted_steps >= self.weather_hours,
            "Anfang, Ende oder Zeitschritte fehlen."
        );
        let start = &self.frames[0];
        let end = &self.frames[self.frames.len() - 1];
        ensure!(
            self.frames.windows(2).all(|s| s[1].time > s[0].time)
                && end.time - start.time
                    == Duration::try_hours(self.weather_hours.try_into()?)
                        .context("Ungültige Stundenzahl")?,
            "Felder sind zeitlich nicht konsistent."
        );
        let fixed = self.movement.is_none();
        let static_layout = if fixed {
            let expected = Mesh::build(p)?.leaves;
            if p.zones.is_empty() {
                ensure!(self.leaves.is_empty(), "Lokale Bereiche fehlen.");
            } else {
                ensure!(
                    expected.len() == self.leaves.len()
                        && expected.iter().zip(&self.leaves).all(|(a, b)| {
                            a.root == b.root
                                && a.level == b.level
                                && (0..3).all(|k| {
                                    (a.lo[k] - b.lo[k]).abs() <= 1e-10
                                        && (a.hi[k] - b.hi[k]).abs() <= 1e-10
                                })
                        }),
                    "Lokales Netz passt nicht zum Ergebnis."
                );
            }
            Some(expected)
        } else {
            None
        };
        let weights = |leaves: &[Leaf]| {
            observations::Gauges::from_cells(&p.probes, leaves, |i| {
                p.cells[leaves[i].root].expect("verified active root")
            })
        };
        let static_gauges = static_layout.as_deref().map(weights).transpose()?;
        let mut errors = Errors::default();
        for f in &self.frames {
            let delta = f.time - start.time;
            let hour = usize::try_from(delta.num_hours())?;
            ensure!(
                delta == Duration::hours(delta.num_hours()) && hour <= self.weather_hours,
                "Feld außerhalb der Stundenachse."
            );
            let leaves = static_layout.as_deref().unwrap_or(&f.moving_leaves);
            let local = !fixed || !p.zones.is_empty();
            ensure!(
                f.fields.len() == p.cells.len()
                    && f.local.len() == if local { leaves.len() } else { 0 }
                    && f.fields
                        .iter()
                        .zip(&p.cells)
                        .all(|(x, m)| x.is_some() == m.is_some()),
                "Ergebnisdatei und Zellraster passen nicht zusammen."
            );
            let get = |j: usize| {
                if local {
                    f.local[j]
                } else {
                    f.fields[leaves[j].root].unwrap()
                }
            };
            let mut averaged = vec![[0.; 4]; if local { p.cells.len() } else { 0 }];
            let mut water = 0.;
            for (j, l) in leaves.iter().enumerate() {
                let v = get(j);
                check_field(v)?;
                water += l.volume() * v.water;
                if local {
                    let frac = 2f64.powi(-(i32::from(l.level) * p.split_dimensions() as i32));
                    for (dst, s) in averaged[l.root].iter_mut().zip(channels(v)) {
                        *dst += s * frac;
                    }
                }
            }
            if local {
                for (i, v) in f.fields.iter().enumerate() {
                    if let Some(value) = *v {
                        check_field(value)?;
                        for (m, (s, t)) in averaged[i].iter().zip(channels(value)).enumerate() {
                            discrepancy(
                                *s,
                                t,
                                &mut errors.root_t_rh_w_bound[m],
                                2e-8,
                                "Mittelwert der Grundzelle",
                            )?;
                        }
                    }
                }
            }
            discrepancy(
                water,
                f.water_kg,
                &mut errors.storage_kg,
                1e-8,
                "Wasservorrat im Bauteil",
            )?;
            if !self.readings.is_empty() {
                let sample = &self.readings[hour];
                ensure!(
                    sample.end == f.time,
                    "Feld und Fühlerzeit passen nicht zusammen."
                );
                discrepancy(
                    water,
                    sample.water_kg,
                    &mut errors.storage_kg,
                    1e-8,
                    "Wasservorrat der Stundenreihe",
                )?;
                let temp;
                let gauges = if let Some(g) = static_gauges.as_ref() {
                    g
                } else {
                    temp = weights(leaves)?;
                    &temp
                };
                for ((items, actual), q) in gauges.0.iter().zip(&sample.values).zip(&p.probes) {
                    let mut predicted = [0.; 3];
                    for &(j, w) in items {
                        for (a, v) in predicted.iter_mut().zip(channels(get(j))) {
                            *a += v * w;
                        }
                    }
                    for m in 0..3 {
                        discrepancy(
                            predicted[m],
                            actual[m],
                            &mut errors.probe_t_rh_w[m],
                            2e-8,
                            "Messwert aus Feld und Stundenreihe",
                        )
                        .with_context(|| format!("{} bei {}", q.name, f.time))?;
                    }
                }
            }
        }
        let defect = end.water_kg - start.water_kg - self.boundary_totals.mass;
        discrepancy(
            defect,
            self.water_balance_kg,
            &mut errors.water_balance_identity_kg,
            1e-8,
            "Gespeicherte Massenbilanz",
        )?;
        if let Some(row) = self.readings.last() {
            discrepancy(
                defect,
                row.mass_defect_kg,
                &mut errors.water_balance_identity_kg,
                1e-8,
                "Massenbilanz der letzten Stunde",
            )?;
            ensure!(
                (row.heat_defect_j - self.heat_balance_j).abs() <= 1e-5,
                "Energiebilanz und Zeitreihe widersprechen sich."
            );
        }
        Ok(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Probe;
    use crate::solver::rain_clock::tests::specimen;
    fn trial(refined: bool) -> Result<Outcome> {
        let (mut p, w) = specimen()?;
        p.output_hours = 2;
        p.component_balance = true;
        p.is_3d = true;
        p.axes[0] = vec![0., 0.005, 0.015, 0.025];
        p.cells = vec![Some(0), Some(0), None];
        p.probes.push(Probe {
            cylinder_axis: Some(0),
            name: "Holzkern".into(),
            xyz: [0.008, 0.4, 0.6],
            size: [0.012, 0.3, 0.3],
            material: Some(0),
        });
        if refined {
            p.refinement_axes = [true, true, false];
            p.zones.push(crate::tree::Zone {
                lo: [0.; 3],
                hi: [0.004, 0.5, 1.],
                depth: 2,
            });
        }
        run(p, w, &|_, _| Ok(()))
    }
    #[test]
    fn result_consistency_does_not_depend_on_the_original_weather() -> Result<()> {
        for refined in [false, true] {
            let mut r = trial(refined)?;
            r.project.climate.csv = "Unbekannte Klimadaten.csv".into();
            let saved = serde_json::to_vec(&r)?;
            let q: Outcome = serde_json::from_slice(&saved)?;
            let audit = q.audit_saved()?;
            assert!(audit.storage_kg < 1e-10 && audit.probe_t_rh_w.iter().all(|&x| x < 1e-11));
            let broken = |f: fn(&mut Outcome)| {
                let mut b = q.clone();
                f(&mut b);
                assert!(b.audit_saved().is_err());
            };
            broken(|q| {
                q.frames[0].fields.pop();
            });
            broken(|q| q.frames[0].fields[1] = None);
            broken(|q| q.frames[0].fields[0].as_mut().unwrap().water += 1.);
            broken(|q| q.frames[1].fields[0].as_mut().unwrap().rh = 101.);
            broken(|q| q.frames[1].time += Duration::milliseconds(1));
            broken(|q| {
                q.frames.remove(0);
            });
            broken(|q| q.frames.swap(1, 2));
            broken(|q| q.frames.clear());
            broken(|q| q.boundary_totals.mass += 0.1);
            broken(|q| q.readings[2].values[0][1] += 0.01);
            broken(|q| q.readings[2].water_kg += 1.);
            broken(|q| q.readings.last_mut().unwrap().heat_defect_j += 0.5);
            if refined {
                broken(|q| q.leaves[0].root = usize::MAX);
                broken(|q| q.frames[2].local[0].t += 0.02);
                broken(|q| q.frames[1].local.clear());
            }
        }
        Ok(())
    }
    #[test]
    fn fields_without_readouts_still_need_a_consistent_interval() -> Result<()> {
        let (p, w) = specimen()?;
        let mut r = run(p, w, &|_, _| Ok(()))?;
        assert!(r.readings.is_empty());
        r.audit_saved()?;
        r.weather_hours = usize::MAX;
        assert!(r.audit_saved().is_err());
        Ok(())
    }
}
