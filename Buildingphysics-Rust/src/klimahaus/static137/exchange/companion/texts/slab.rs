//! Optional repair for the *first* detailed ground-floor row. The same
//! omission was observed in two independent ESPORTA → IMPORTA trials.
//! Keep the export, workbook and a separate calculation of the intermediate
//! state bound together. No coordinate is inferred from a neighbouring row.
use super::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Slab {
    pub values: Fields,
    #[serde(rename = "Zahlen64")]
    bits: BTreeMap<String, String>,
    before: Fields,
}

fn name(addr: &str) -> String {
    format!("{}!{addr}", ground::SHEET)
}

fn additional(addr: &str, value: &Input) -> bool {
    match (addr, value) {
        ("G6" | "G7", Input::Number(x)) => *x > 0. && *x != 2. && value.check().is_ok(),
        ("M14", Input::Text(s)) => {
            !s.trim().is_empty()
                && !s.trim_start().starts_with('\'')
                && !s.chars().any(char::is_control)
                && value.check().is_ok()
        }
        _ => false,
    }
}

fn candidates(inputs: &Reconstruction) -> Result<Option<Fields>> {
    let mut values = Fields::new();
    for s in inputs.supplements() {
        ensure!(
            s.xlsm.split_once('!').is_some_and(|(page, addr)| {
                page == ground::SHEET && additional(addr, &s.value)
            }),
            "XLSX unvollständig. Original und Export vergleichen. / XLSX incompleto. Confrontare originale ed esportazione. · {}",
            s.xlsm
        );
        values.insert(s.xlsm, s.value);
    }
    let get = |addr: &str| inputs.fields.get(&name(addr));
    if values.is_empty() && get("K14").is_none() && get("L14").is_none() {
        return Ok(None);
    }
    // A material value on its own does not identify a floor or bridge.
    // Every anchor and both bridge numbers must be literals in the XLSX.
    for addr in ["B14", "C14", "D14", "K14", "L14"] {
        let key = name(addr);
        let x = inputs
            .source
            .iter()
            .find(|x| x.xlsm == key)
            .with_context(|| format!("F2 · {addr}"))?;
        let source = name(&format!("{}3", &addr[..1]));
        ensure!(
            x.origin == Provider::Export
                && x.xlsx.as_ref() == Some(&source)
                && get(addr) == Some(&x.value)
                && match (addr, &x.value) {
                    ("B14", Input::Text(v)) => !v.trim().is_empty(),
                    ("K14", Input::Number(v)) => v.is_finite(),
                    ("C14" | "D14" | "L14", Input::Number(v)) => *v > 0.,
                    _ => false,
                },
            "F2 · {key}"
        );
        if matches!(addr, "K14" | "L14") {
            values.insert(key, x.value.clone());
        }
    }
    Ok(Some(values))
}

pub(super) fn prepare(
    t: &Template,
    inputs: &Reconstruction,
    labels: &BTreeMap<String, String>,
    empty: &BTreeSet<String>,
    results: &Fields,
    errors: &BTreeMap<String, String>,
) -> Result<Option<Slab>> {
    let Some(values) = candidates(inputs)? else {
        return Ok(None);
    };
    let mut prior = inputs.fields.clone();
    let mut bits = BTreeMap::new();
    for (key, value) in &values {
        let k = t.input(key)?;
        let default = if key == &name("G6") || key == &name("G7") {
            Value::Number(2.)
        } else {
            Value::Empty
        };
        ensure!(
            t.book.stored(k) == default && prior.remove(key).as_ref() == Some(value),
            "F2 · {key}"
        );
        if let Some(n) = value.number() {
            bits.insert(key.clone(), format!("{:016X}", n.to_bits()));
        }
    }
    for key in labels.keys().chain(empty.iter()) {
        prior.insert(key.clone(), Input::Blank);
    }
    // The station is checked/reloaded first by ProCasaClima. Compare with
    // this intermediate state before modifying *any* of the five cells.
    let mut calc = t.evaluate(&prior)?;
    let station = climate::apply(t, &mut calc, inputs.weather.as_ref().map(|w| &w.source))?;
    ensure!(station == inputs.weather, "F2 · Klima / Clima");
    let mut before = Fields::new();
    for r in readings(t, &mut calc)? {
        let key = r.xlsm;
        if let Some(e) = r.calculated.error {
            ensure!(errors.get(&key) == Some(&e), "F2 · {key}");
            continue;
        }
        let v = r.calculated.value.context("F2")?;
        ensure!(
            results.contains_key(&key) && v != Input::Blank,
            "F2 · {key}"
        );
        ensure!(before.insert(key, v).is_none(), "F2");
    }
    ensure!(before.len() == results.len(), "F2 · 154");
    Ok(Some(Slab {
        values,
        bits,
        before,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_observed_original_only_cells_accept_literals() {
        for addr in ["G6", "G7"] {
            assert!(additional(addr, &Input::Number(1.81)));
            for v in [0., -1., 2., f64::NAN, f64::INFINITY] {
                assert!(!additional(addr, &Input::Number(v)));
            }
            assert!(!additional(addr, &Input::Text("1.81".into())));
        }
        assert!(additional("M14", &Input::Text("BP 14".into())));
        for v in ["", " ", "'Text", " =2", "+2", "@x", "a\nb"] {
            assert!(!additional("M14", &Input::Text(v.into())));
        }
        for a in ["K14", "L14", "G9", "M15", "G19", "B14"] {
            assert!(!additional(a, &Input::Number(1.)));
            assert!(!additional(a, &Input::Text("BP 14".into())));
        }
    }
}
