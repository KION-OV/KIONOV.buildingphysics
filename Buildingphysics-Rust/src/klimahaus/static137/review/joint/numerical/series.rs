//! Evaluate each distinct 2D model once per run. Both the dossier and the
//! interactive review use exactly the same order, solver and failure rules.
use super::*;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The solver's convergence test concerns the change in the solution.
/// Even a small change can put the two meshes on opposite sides of a
/// particular limit. Keep both values when the display cache is full.
#[derive(Clone, Copy, Debug)]
pub struct MeshTemperatures {
    pub coarse: f64,
    pub fine: f64,
}

impl MeshTemperatures {
    pub fn below(self, minimum: Option<f64>) -> Option<bool> {
        let limit = minimum?;
        let below = self.fine < limit;
        (limit.is_finite() && (self.coarse < limit) == below).then_some(below)
    }

    pub fn warning(self, l: Lang, surface: Option<f64>, a11: Option<f64>) -> Option<&'static str> {
        let open = |limit: Option<f64>| limit.is_some() && self.below(limit).is_none();
        Some(match (open(surface), open(a11)) {
            (true, true) => l.t(
                "4.1/5.6 und A.11 offen. Das Ergebnis hängt vom Netz ab.",
                "4.1/5.6 e A.11 da verificare. L’esito dipende dalla griglia.",
            ),
            (true, false) => l.t(
                "4.1/5.6 offen. Das Ergebnis hängt vom Netz ab.",
                "4.1/5.6 da verificare. L’esito dipende dalla griglia.",
            ),
            (false, true) => l.t(
                "A.11 offen. Das Ergebnis hängt vom Netz ab.",
                "A.11 da verificare. L’esito dipende dalla griglia.",
            ),
            (false, false) => return None,
        })
    }

    pub fn label(self, l: Lang) -> String {
        format!(
            "{} {} °C · {} {} °C",
            l.t("Grobes Netz", "Griglia grossolana"),
            l.num(self.coarse, 5),
            l.t("feines Netz", "griglia fine"),
            l.num(self.fine, 5),
        )
    }
}

impl Result2d {
    pub fn samples(&self) -> Option<MeshTemperatures> {
        self.converged.then_some(MeshTemperatures {
            coarse: self.temperature.coarse.surface.c,
            fine: self.temperature.fine.surface.c,
        })
    }
}

pub struct Position {
    pub section: Result<usize, String>,
    pub samples: Option<MeshTemperatures>,
}
impl Position {
    pub fn below(&self, minimum: Option<f64>) -> Option<bool> {
        self.samples?.below(minimum)
    }
    pub fn temperature(&self) -> Option<f64> {
        Some(self.samples?.fine)
    }
}

pub struct Series<T> {
    pub rows: Vec<Position>,
    pub sections: Vec<T>,
}

pub(super) fn evaluate<T>(
    c: &Case,
    cfg: &Settings,
    summary: &Summary,
    floors: &[ground::Reading],
    l: Lang,
    benchmark: bool,
    stop: &Cancel,
    mut store: impl FnMut(usize, Model, Solution) -> T,
    mut progress: impl FnMut(usize),
) -> Result<Series<T>> {
    stop.check()?;
    let source = Source::new(c, cfg, l);
    let mut known = BTreeMap::<String, (usize, Option<MeshTemperatures>)>::new();
    let mut sections = Vec::new();
    let mut rows = Vec::with_capacity(summary.rows.len());
    for row in &summary.rows {
        stop.check()?;
        let mut calculate = || -> Result<(usize, Option<MeshTemperatures>)> {
            ensure!(
                benchmark,
                "{}",
                l.t("Referenzfälle prüfen.", "Verificare i casi di riferimento.")
            );
            let face = cfg.audit.joints.proof(&row.link).face;
            let model = source.prepare(summary, row, face, floors)?;
            let hash = model.fingerprint();
            if let Some(hit) = known.get(&hash) {
                return Ok(*hit);
            }
            let solution = model.solve(stop)?;
            let result = &solution.result;
            ensure!(
                result.temperature.fine.surface.c.is_finite()
                    && result.temperature.coarse.surface.c.is_finite(),
                "FEM · θ"
            );
            let hit = (sections.len(), result.samples());
            sections.push(store(hit.0, model, solution));
            known.insert(hash, hit);
            Ok(hit)
        };
        let outcome = calculate();
        stop.check()?;
        rows.push(match outcome {
            Ok((i, samples)) => Position {
                section: Ok(i),
                samples,
            },
            Err(e) => Position {
                section: Err(e.to_string()),
                samples: None,
            },
        });
        progress(rows.len());
    }
    Ok(Series { rows, sections })
}

// Keep reusable fields for direct inspection. The list of results remains
// complete even if additional large meshes exceed the display cache.
pub type Preview = Series<Option<Arc<Solution>>>;
const CACHE_BYTES: usize = 64 * 1024 * 1024;
fn field_bytes(f: &fem::Field) -> usize {
    let samples = f.x.capacity() + f.y.capacity() + f.c.capacity();
    samples * size_of::<f64>() + f.material.capacity() * size_of::<u16>()
}

pub fn preview(
    c: &Case,
    cfg: &Settings,
    summary: &Summary,
    floors: &[ground::Reading],
    l: Lang,
    stop: &Cancel,
    progress: impl FnMut(usize),
) -> Result<Preview> {
    stop.check()?;
    let benchmark = fem::validation::verify(stop)?;
    ensure!(
        benchmark.passed,
        "{}",
        l.t("Referenzfälle prüfen.", "Verificare i casi di riferimento.")
    );
    let mut remaining = CACHE_BYTES;
    evaluate(
        c,
        cfg,
        summary,
        floors,
        l,
        true,
        stop,
        |_, _, solution| {
            remaining = remaining.checked_sub(field_bytes(&solution.field))?;
            Some(Arc::new(solution))
        },
        progress,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_meshes_must_agree_at_each_temperature_limit() {
        // Haus am Hof, J-0109, a 24 mm reveal overlap.
        for (coarse, fine) in [
            (16.98950, 17.00743),
            (17.00743, 16.98950),
            (16.99999, 17.),
            (17., 16.99999),
        ] {
            let pair = MeshTemperatures { coarse, fine };
            let pos = Position {
                section: Ok(0),
                samples: Some(pair),
            };
            assert_eq!(pos.below(Some(17.)), None);
            assert_eq!(pos.below(Some(12.6)), Some(false));
            assert_eq!(pos.below(Some(18.)), Some(true));
            assert_eq!(pos.below(None), None);
            for l in [Lang::De, Lang::It] {
                assert!(pair.warning(l, None, None).is_none());
                assert!(pair.warning(l, Some(12.6), Some(18.)).is_none());
                let surface = pair.warning(l, Some(17.), Some(12.6)).unwrap();
                assert!(surface.contains("4.1") && !surface.contains("A.11"));
                let deduction = pair.warning(l, Some(12.6), Some(17.)).unwrap();
                assert!(!deduction.contains("4.1") && deduction.contains("A.11"));
                let both = pair.warning(l, Some(17.), Some(17.)).unwrap();
                assert!(both.contains("4.1") && both.contains("A.11"));
            }
        }
        let stable = MeshTemperatures {
            coarse: 17.,
            fine: 17.00001,
        };
        assert_eq!(stable.below(Some(17.)), Some(false));
        assert!(stable.warning(Lang::De, Some(17.), Some(17.)).is_none());
    }

    #[test]
    fn only_a_converged_temperature_and_a_defined_limit_can_be_compared() {
        let mut p = Position {
            section: Ok(0),
            samples: None,
        };
        assert_eq!(p.below(Some(17.)), None);
        p.samples = Some(MeshTemperatures {
            coarse: 16.9998,
            fine: 16.9999,
        });
        assert_eq!(p.below(None), None);
        assert_eq!(p.below(Some(17.)), Some(true));
        assert_eq!(p.below(Some(12.6)), Some(false));
        p.samples = Some(MeshTemperatures {
            coarse: 17.,
            fine: 17.,
        });
        assert_eq!(p.below(Some(17.)), Some(false));
    }
}
