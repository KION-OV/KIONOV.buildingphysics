//! Physical measurement support on the accepted mesh at observation time.
//! Deliberately separate from solver iteration counts and mass balances.
use super::mesh_resolution::Support;
use super::*;
use crate::{project::Probe, tree::Leaf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Width {
    pub cells: usize,
    pub min_mm: f64,
    pub max_mm: f64,
    pub support: Support,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Epoch {
    pub end: DateTime<Utc>,
    pub cells: usize,
    pub probes: Vec<Width>,
}
fn width(axis: usize, leaves: &[Leaf], q: &Probe, weights: &[(usize, f64)]) -> Width {
    let (a, b) = weights
        .iter()
        .map(|&(i, _)| 1000. * leaves[i].width(axis))
        .fold((f64::INFINITY, 0f64), |(a, b), x| (a.min(x), b.max(x)));
    Width {
        cells: weights.len(),
        min_mm: a,
        max_mm: b,
        support: mesh_resolution::support(leaves, q, weights),
    }
}
impl Domain {
    pub(super) fn log_resolution(
        &mut self,
        probes: &[Probe],
        gauges: &observations::Gauges,
        end: DateTime<Utc>,
    ) {
        if let Some(s) = self.movement.as_mut() {
            let measures = probes
                .iter()
                .zip(&gauges.0)
                .map(|(q, w)| width(s.axis, &self.leaves, q, w))
                .collect();
            s.readouts.push(Epoch {
                end,
                cells: self.leaves.len(),
                probes: measures,
            });
        }
    }
}
impl Outcome {
    pub(super) fn check_front_log(&self, s: &moving_front::Stats) -> Result<()> {
        // Old results stored only aggregate statistics.
        if s.readouts.is_empty() {
            return Ok(());
        }
        let mut last = None;
        let p = &self.project;
        ensure!(s.axis < 3, "Ungültige Netzachse");
        for e in &s.readouts {
            ensure!(
                last.is_none_or(|t| t < e.end)
                    && e.probes.len() == p.probes.len()
                    && (s.min_cells..=s.max_cells).contains(&e.cells)
                    && self.frames.first().is_some_and(|f| f.time <= e.end)
                    && self.frames.last().is_some_and(|f| e.end <= f.time),
                "Netzprotokoll stimmt nicht mit dem Messzeitraum überein"
            );
            for w in &e.probes {
                let b = &w.support;
                ensure!(
                    (1..=e.cells).contains(&w.cells)
                        && w.max_mm >= w.min_mm
                        && w.min_mm > 0.
                        && w.max_mm.is_finite()
                        && (1. - 1e-10..=w.cells as f64 + 1e-8).contains(&b.effective_count)
                        && (0.0..=1.0).contains(&b.largest_weight)
                        && b.support_volume_m3 > 0.
                        && b.support_volume_m3.is_finite()
                        && b.outside_bounds_by_axis
                            .iter()
                            .flatten()
                            .chain(b.outside_volume_fraction.iter())
                            .all(|x| (0.0..=1.0).contains(x)),
                    "Netzprotokoll enthält unzulässige Zellmaße"
                );
            }
            last = Some(e.end);
        }
        for f in &self.frames {
            let k = s.readouts.partition_point(|v| v.end < f.time);
            ensure!(
                s.readouts
                    .get(k)
                    .is_some_and(|v| v.end == f.time && v.cells == f.moving_leaves.len()),
                "Gespeicherter Zeitpunkt fehlt im Netzprotokoll"
            );
        }
        Ok(())
    }
    #[cfg(feature = "desktop")]
    pub fn front_csv(&self, path: &std::path::Path) -> Result<()> {
        self.write_front(std::fs::File::create(path)?)
    }
    pub(super) fn write_front(&self, output: impl std::io::Write) -> Result<()> {
        let s = self
            .movement
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Keine Frontverfolgung"))?;
        self.check_front_log(s)?;
        ensure!(!s.readouts.is_empty(), "Kein zeitaufgelöstes Netzprotokoll");
        let mut w = csv::Writer::from_writer(output);
        w.write_record([
            "end_utc",
            "cells",
            "axis",
            "probe",
            "probe_cells",
            "min_mm",
            "max_mm",
            "outside_axis_fraction",
            "outside_volume_fraction",
            "effective_count",
            "largest_weight",
            "support_volume_m3",
        ])?;
        for e in &s.readouts {
            let at = e.end.to_rfc3339();
            let a = ["x", "y", "z"][s.axis];
            if e.probes.is_empty() {
                w.write_record([
                    at.as_str(),
                    &e.cells.to_string(),
                    a,
                    "",
                    "",
                    "",
                    "",
                    "",
                    "",
                    "",
                    "",
                    "",
                ])?;
            }
            for (p, l) in self.project.probes.iter().zip(&e.probes) {
                let b = &l.support;
                w.serialize((
                    &at,
                    e.cells,
                    a,
                    &p.name,
                    l.cells,
                    l.min_mm,
                    l.max_mm,
                    b.outside_bounds_by_axis[s.axis],
                    b.outside_volume_fraction,
                    b.effective_count,
                    b.largest_weight,
                    b.support_volume_m3,
                ))?;
            }
        }
        w.flush()?;
        Ok(())
    }
}
