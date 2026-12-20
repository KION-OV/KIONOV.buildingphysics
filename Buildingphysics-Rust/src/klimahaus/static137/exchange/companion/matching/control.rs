//! Single-variable checks only. The reported direct comparison and its
//! pass/fail flag never depend on these additional calculations.
use super::*;
use reference::precision::{close_atoms, windows_decimal};

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Height,
    LegacyDecimal,
}

#[derive(Serialize)]
pub struct Trial {
    pub kind: Kind,
    pub fields: Vec<String>,
    pub study_inputs_sha256: String,
    pub paired_inputs_sha256: String,
    pub metrics: Counts,
    pub results: Vec<Row>,
    pub formulas: cells::Audit,
}

impl Trial {
    pub fn summary(&self, l: Lang) -> String {
        let d = self.metrics.different;
        let f = count(self.formulas.total.differences());
        let n = self.fields.len();
        match (l, self.kind) {
            (Lang::De, Kind::Height) => format!(
                "Kontrolle mit G18 aus der Studie · Abweichende Kennwerte {d} · Abweichende Formelwerte {f}"
            ),
            (Lang::It, Kind::Height) => format!(
                "Controllo con G18 dello studio · Differenze nei risultati {d} · Differenze nei valori delle formule {f}"
            ),
            (Lang::De, Kind::LegacyDecimal) => format!(
                "Kontrolle mit früherer Zahlendarstellung für {n} Studieneingaben · Abweichende Kennwerte {d} · Abweichende Formelwerte {f}"
            ),
            (Lang::It, Kind::LegacyDecimal) => format!(
                "Controllo con la conversione precedente di {n} dati dello studio · Differenze nei risultati {d} · Differenze nei valori delle formule {f}"
            ),
        }
    }
}

fn probe(
    t: &Template,
    model: &cells::SavedResults,
    study: &Fields,
    pair: &Fields,
    kind: Kind,
    fields: Vec<String>,
    source: Option<&climate::Source>,
) -> Result<Trial> {
    let mut calc = t.evaluate(pair)?;
    climate::apply(t, &mut calc, source)?;
    let results = results(t, model, &mut calc)?;
    let metrics = Counts::from_rows(&results);
    let (formulas, _) = model.compare(&t.book, calc, false)?;
    ensure!(
        formulas.total.engine_errors == 0,
        "Kontrollrechnung / Calcolo di controllo"
    );
    Ok(Trial {
        kind,
        fields,
        study_inputs_sha256: store::fingerprint(study),
        paired_inputs_sha256: store::fingerprint(pair),
        metrics,
        results,
        formulas,
    })
}

fn common_reference(a: Elevation, b: Elevation) -> Option<f64> {
    let (ha, hb) = (a.reference_m?, b.reference_m?);
    let (x, y) = (a.offset_m?, b.offset_m?);
    (ha == hb
        && x.is_finite()
        && y.is_finite()
        && !Value::from(x).same(&Value::from(y), ABSOLUTE, RELATIVE))
    .then_some(x)
}

/// Rebuild a known legacy decimal conversion from the study only. Require
/// every effective input to agree exactly before checking the result again.
fn converted(t: &Template, study: &Fields, pair: &Fields) -> Result<Option<(Fields, Vec<String>)>> {
    let mut adjusted = study.clone();
    let mut names = vec![];
    for (name, value) in &mut adjusted {
        let Input::Number(x) = value else { continue };
        let old = windows_decimal(*x);
        if *x == old {
            continue;
        }
        if x.to_bits().abs_diff(old.to_bits()) != 1 || x.signum() != old.signum() {
            return Ok(None);
        }
        *x = old;
        names.push(name.clone());
    }
    if names.is_empty() {
        return Ok(None);
    }
    for name in adjusted.keys().chain(pair.keys()).collect::<BTreeSet<_>>() {
        let k = t.input(name)?;
        let value = |map: &Fields| {
            map.get(name)
                .map(Input::value)
                .unwrap_or_else(|| t.book.stored(k))
        };
        if value(&adjusted) != value(pair) {
            return Ok(None);
        }
    }
    Ok(Some((adjusted, names)))
}

fn only_radix(
    t: &Template,
    model: &cells::SavedResults,
    pair: &Fields,
    raw: &cells::Audit,
    source: Option<&climate::Source>,
) -> Result<bool> {
    let n = raw.total.differences();
    if n == 0 || raw.total.changed != n {
        return Ok(false);
    }
    let Some(sheet) = raw
        .sheets
        .iter()
        .find(|s| s.sheet == "Radix" && s.complete_helper)
    else {
        return Ok(false);
    };
    if n != sheet.counts.changed || n != sheet.examples.len() {
        return Ok(false);
    }
    let mut calc = t.evaluate(pair)?;
    climate::apply(t, &mut calc, source)?;
    for item in &sheet.examples {
        let k = t.book.key(&sheet.sheet, &item.address)?;
        if k.col != 3 || item.reason != cells::Reason::Value {
            return Ok(false);
        }
        let (Some(Value::Text(a)), Value::Text(b)) = (model.value(k), calc.value(k)) else {
            return Ok(false);
        };
        if !close_atoms(a, &b) {
            return Ok(false);
        }
    }
    Ok(calc.first_failure().is_none())
}

pub(super) fn check(
    t: &Template,
    plan: &Plan,
    restored: &Reconstruction,
    model: &cells::SavedResults,
    raw: &cells::Audit,
    heights: (Elevation, Elevation),
) -> Result<Vec<Trial>> {
    let mut trials = vec![];
    let mut pair = restored.fields.clone();
    let source = restored.weather.as_ref().map(|w| &w.source);
    if let Some(delta) = common_reference(heights.0, heights.1) {
        let key = format!("{OBJECT}!G18");
        pair.insert(key.clone(), Input::Number(delta));
        trials.push(probe(
            t,
            model,
            &plan.fields,
            &pair,
            Kind::Height,
            vec![key],
            source,
        )?);
    }
    let audit = trials.last().map(|p| &p.formulas).unwrap_or(raw);
    if only_radix(t, model, &pair, audit, source)?
        && let Some((adjusted, names)) = converted(t, &plan.fields, &pair)?
    {
        let mut calc = t.evaluate(&adjusted)?;
        climate::apply(t, &mut calc, source)?;
        let _ = readings(t, &mut calc)?;
        let sections = report::evaluate_sections(&t.book, &mut calc);
        ensure!(
            sections.len() == report::sections().len() + 30
                && calc.first_failure().is_none()
                && sections.iter().all(|s| s.engine_errors == 0)
                && calc.calculated() == raw.total.evaluated,
            "Kontrollrechnung / Calcolo di controllo"
        );
        let control = cells::SavedResults::from_run(&t.book, calc.into_results().collect())?;
        trials.push(probe(
            t,
            &control,
            &adjusted,
            &pair,
            Kind::LegacyDecimal,
            names,
            source,
        )?);
    }
    Ok(trials)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_proven_same_reference_allows_a_height_control() {
        let site = |r, d| Elevation::new(Some(r), Some(d));
        let base = site(262., 0.);
        assert_eq!(common_reference(base, site(262., 262.)), Some(0.));
        assert_eq!(
            common_reference(site(1520., -50.), site(1520., 100.)),
            Some(-50.)
        );
        assert_eq!(common_reference(base, site(1520., 262.)), None);
        assert_eq!(common_reference(base, site(262., 1e-10)), None);
        assert_eq!(
            common_reference(base, Elevation::new(Some(262.), None)),
            None
        );
        assert_eq!(common_reference(Elevation::default(), base), None);
    }
}
