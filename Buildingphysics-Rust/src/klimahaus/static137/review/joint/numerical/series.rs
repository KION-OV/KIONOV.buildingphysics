//! Evaluate each distinct 2D model once per run. Both the dossier and the
//! interactive review use exactly the same order, solver and failure rules.
use super::*;
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct Position {
    pub section: Result<usize, String>,
    // A non-converged mesh can be inspected but cannot confirm a limit.
    pub temperature: Option<f64>,
}
impl Position {
    pub fn below(&self, minimum: Option<f64>) -> Option<bool> {
        Some(self.temperature? < minimum?)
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
    let mut known = BTreeMap::<String, (usize, Option<f64>)>::new();
    let mut sections = Vec::new();
    let mut rows = Vec::with_capacity(summary.rows.len());
    for row in &summary.rows {
        stop.check()?;
        let mut calculate = || -> Result<(usize, Option<f64>)> {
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
            let min = result.temperature.fine.surface.c;
            ensure!(min.is_finite(), "FEM · θ");
            let hit = (sections.len(), result.converged.then_some(min));
            sections.push(store(hit.0, model, solution));
            known.insert(hash, hit);
            Ok(hit)
        };
        let outcome = calculate();
        stop.check()?;
        rows.push(match outcome {
            Ok((i, temperature)) => Position {
                section: Ok(i),
                temperature,
            },
            Err(e) => Position {
                section: Err(e.to_string()),
                temperature: None,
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
    fn only_a_converged_temperature_and_a_defined_limit_can_be_compared() {
        let mut p = Position {
            section: Ok(0),
            temperature: None,
        };
        assert_eq!(p.below(Some(17.)), None);
        p.temperature = Some(16.9999);
        assert_eq!(p.below(None), None);
        assert_eq!(p.below(Some(17.)), Some(true));
        assert_eq!(p.below(Some(12.6)), Some(false));
        p.temperature = Some(17.);
        assert_eq!(p.below(Some(17.)), Some(false));
    }
}
